// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Event-driven notification subscriber over `solstone-notice-presentation`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use solstone_notice_presentation::backoff::backoff_with_jitter_ms;
use solstone_notice_presentation::book::{Lens, NoticeBook};
use solstone_notice_presentation::protocol::{
    ProbeResult, parse_changes, parse_collection, parse_detail,
};
use solstone_notice_presentation::{Arrival, Effect};
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use zbus::Connection;

use crate::private_link::{NoticeHttp, NoticeRead, OpenJournalAccess};
use crate::upload::UploadClient;

use super::click::{
    ClickState, HandleInner, NoticesHandle, Support, active_pending_deadline, classify_list_http,
    classify_ready_http, current_support, fetch_notice, lock_state, set_support,
    take_valid_pending,
};
use super::dbus::{DbusNotifier, notification_service_available, open_path_blocking_for};
use super::store::{self, scope_key};

const CHANGES_WAIT: u8 = 25;
pub(crate) const MIN_BACKOFF_MS: u64 = 2_000;
pub(crate) const MAX_BACKOFF_MS: u64 = 300_000;
pub(crate) const BACKOFF_JITTER_PCT: u8 = 20;
pub(crate) const UPGRADE_REPROBE_INTERVAL: Duration = Duration::from_secs(3600);
const MAX_SNAPSHOT_DETAIL_CHECKS: usize = 32;
const MAX_SNAPSHOT_PASSES: usize = 8;

pub(crate) struct NoticesInputs {
    pub(crate) stopped: CancellationToken,
    pub(crate) connection: Option<Connection>,
    pub(crate) upload: Arc<UploadClient>,
    pub(crate) open_journal: OpenJournalAccess,
    pub(crate) state_dir: PathBuf,
    pub(crate) initial_alerts: bool,
}

/// Start the notification subsystem for one daemon run.
///
/// Headless hosts (`connection.is_none()`) return `(handle, None)` and spawn
/// zero background tasks. Desktop sessions reuse the single shared `Connection`.
pub(crate) fn start(
    runtime: &tokio::runtime::Runtime,
    inputs: NoticesInputs,
) -> (NoticesHandle, Option<JoinHandle<()>>) {
    let click_state = Arc::new(Mutex::new(ClickState::default()));
    let (alerts_tx, alerts_rx) = watch::channel(inputs.initial_alerts);
    let probe_wake = Arc::new(Notify::new());

    let Some(connection) = inputs.connection else {
        let handle = NoticesHandle::from_inner(HandleInner {
            upload: inputs.upload,
            open_journal: inputs.open_journal,
            click_state,
            alerts_tx,
            reset_tx: None,
            state_dir: inputs.state_dir,
            probe_wake,
        });
        return (handle, None);
    };

    let (reset_tx, reset_rx) = watch::channel(0u64);
    let pairing_rx = inputs.upload.subscribe_capability();
    let (active_tx, active_os_ids_rx) = watch::channel(Vec::new());
    let (service_tx, service_rx) = watch::channel(0u64);

    let handle = NoticesHandle::from_inner(HandleInner {
        upload: Arc::clone(&inputs.upload),
        open_journal: inputs.open_journal.clone(),
        click_state: Arc::clone(&click_state),
        alerts_tx,
        reset_tx: Some(reset_tx),
        state_dir: inputs.state_dir.clone(),
        probe_wake: Arc::clone(&probe_wake),
    });

    let channels = RunChannels {
        stopped: inputs.stopped,
        alerts_rx,
        pairing_rx,
        reset_rx,
        active_os_ids_rx,
        service_rx,
        probe_wake,
    };
    let mut feed = LiveFeed::new(
        connection,
        inputs.upload,
        inputs.open_journal,
        inputs.state_dir,
        active_tx,
        service_tx,
    );
    let task = runtime.spawn(async move {
        run(channels, click_state, &mut feed).await;
    });
    (handle, Some(task))
}

pub(crate) struct RunChannels {
    pub(crate) stopped: CancellationToken,
    pub(crate) alerts_rx: watch::Receiver<bool>,
    pub(crate) pairing_rx: watch::Receiver<u64>,
    pub(crate) reset_rx: watch::Receiver<u64>,
    pub(crate) active_os_ids_rx: watch::Receiver<Vec<String>>,
    pub(crate) service_rx: watch::Receiver<u64>,
    pub(crate) probe_wake: Arc<Notify>,
}

pub(crate) trait NoticeFeed: Send {
    fn pairing(&self) -> Option<String>;
    async fn permission(&mut self) -> bool;
    /// `None` ends a scripted test cleanly.
    async fn fetch(&mut self, expected_pairing: &str, read: NoticeRead) -> Option<NoticeHttp>;
    async fn show(
        &mut self,
        expected_pairing: &str,
        id: &str,
        title: &str,
        body: &str,
    ) -> Result<String, ()>;
    async fn close(&mut self, os_id: &str);
    async fn close_all(&mut self);
    async fn open_path(&mut self, expected_pairing: &str, path: &str);
    async fn load_book(&mut self) -> (NoticeBook, bool);
    async fn save_book(&mut self, book: &NoticeBook);
    async fn forget_book(&mut self);
    async fn shutdown(&mut self);
    fn now(&self) -> Instant {
        Instant::now()
    }
    fn next_seed(&mut self) -> u64;
    async fn sleep(&mut self, duration: Duration);
}

struct LiveFeed {
    connection: Connection,
    upload: Arc<UploadClient>,
    open_journal: OpenJournalAccess,
    state_dir: PathBuf,
    active_tx: watch::Sender<Vec<String>>,
    service_tx: watch::Sender<u64>,
    dbus: Option<DbusNotifier>,
    jitter_seed: u64,
}

impl LiveFeed {
    fn new(
        connection: Connection,
        upload: Arc<UploadClient>,
        open_journal: OpenJournalAccess,
        state_dir: PathBuf,
        active_tx: watch::Sender<Vec<String>>,
        service_tx: watch::Sender<u64>,
    ) -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64 ^ u64::from(std::process::id()));
        Self {
            connection,
            upload,
            open_journal,
            state_dir,
            active_tx,
            service_tx,
            dbus: None,
            jitter_seed: seed,
        }
    }

    async fn ensure_dbus(&mut self) -> bool {
        if self.dbus.is_some() {
            return true;
        }
        if let Ok(notifier) = DbusNotifier::start(
            self.connection.clone(),
            self.open_journal.clone(),
            self.active_tx.clone(),
            self.service_tx.clone(),
        )
        .await
        {
            self.dbus = Some(notifier);
            return true;
        }
        false
    }
}

impl NoticeFeed for LiveFeed {
    fn pairing(&self) -> Option<String> {
        self.upload.capability().map(|c| c.pairing_token())
    }

    async fn permission(&mut self) -> bool {
        self.ensure_dbus().await && notification_service_available(&self.connection).await
    }

    async fn fetch(&mut self, expected_pairing: &str, read: NoticeRead) -> Option<NoticeHttp> {
        Some(fetch_notice(&self.upload, expected_pairing, read).await)
    }

    async fn show(
        &mut self,
        expected_pairing: &str,
        id: &str,
        title: &str,
        body: &str,
    ) -> Result<String, ()> {
        let origin = self.open_journal.snapshot().map_err(|_| ())?;
        if origin.pairing_token().as_deref() != Some(expected_pairing) || !self.ensure_dbus().await
        {
            return Err(());
        }
        self.dbus
            .as_ref()
            .ok_or(())?
            .post(
                id.to_owned(),
                title.to_owned(),
                body.to_owned(),
                origin,
                expected_pairing.to_owned(),
            )
            .await
    }

    async fn close(&mut self, os_id: &str) {
        if let Some(dbus) = self.dbus.as_ref() {
            dbus.close(os_id).await;
        }
    }

    async fn close_all(&mut self) {
        if let Some(dbus) = self.dbus.as_ref() {
            dbus.close_all().await;
        }
    }

    async fn open_path(&mut self, expected_pairing: &str, path: &str) {
        let cap = self.open_journal.snapshot().ok();
        let _ =
            open_path_blocking_for(expected_pairing, cap, self.open_journal.clone(), path).await;
    }

    async fn load_book(&mut self) -> (NoticeBook, bool) {
        let dir = self.state_dir.clone();
        tokio::task::spawn_blocking(move || store::load_blocking(&dir))
            .await
            .unwrap_or_else(|_| (NoticeBook::new(), false))
    }

    async fn save_book(&mut self, book: &NoticeBook) {
        let dir = self.state_dir.clone();
        let snapshot = book.clone();
        if let Err(error) =
            tokio::task::spawn_blocking(move || store::save_blocking(&dir, &snapshot))
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
        {
            tracing::warn!(%error, "could not persist notice book");
        }
    }

    async fn forget_book(&mut self) {
        let dir = self.state_dir.clone();
        let _ = tokio::task::spawn_blocking(move || store::forget(&dir)).await;
    }

    async fn shutdown(&mut self) {
        if let Some(dbus) = self.dbus.take() {
            dbus.shutdown().await;
        }
    }

    fn next_seed(&mut self) -> u64 {
        self.jitter_seed = self.jitter_seed.wrapping_add(1);
        self.jitter_seed
    }

    async fn sleep(&mut self, duration: Duration) {
        tokio::time::sleep(duration).await;
    }
}

async fn watch_changed<T>(rx: &mut watch::Receiver<T>) {
    if rx.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
}

enum FetchOutcome {
    Done(NoticeHttp),
    Interrupted,
    ScriptEnd,
}

#[derive(Clone, Copy)]
struct FetchGuard {
    allow_without_alerts: bool,
    interrupt_on_service: bool,
}

enum LoopFlow {
    Continue,
    ScriptEnd,
}

struct Runner<'a, F: NoticeFeed> {
    ch: RunChannels,
    click: Arc<Mutex<ClickState>>,
    feed: &'a mut F,
    book: NoticeBook,
    book_loaded: bool,
    book_dirty: bool,
    last_pairing: Option<String>,
    last_reset_seq: u64,
    last_service_seq: u64,
    active_update_pending: bool,
    prev_alerts: bool,
    permission: bool,
    permission_checked: bool,
    caught_up: bool,
    consecutive_errors: u32,
}

impl<'a, F: NoticeFeed> Runner<'a, F> {
    fn new(mut ch: RunChannels, click: Arc<Mutex<ClickState>>, feed: &'a mut F) -> Self {
        let _ = ch.pairing_rx.borrow_and_update();
        let _ = ch.active_os_ids_rx.borrow_and_update();
        Self {
            ch,
            click,
            feed,
            book: NoticeBook::new(),
            book_loaded: false,
            book_dirty: false,
            last_pairing: None,
            last_reset_seq: 0,
            last_service_seq: 0,
            active_update_pending: false,
            prev_alerts: false,
            permission: false,
            permission_checked: false,
            caught_up: false,
            consecutive_errors: 0,
        }
    }

    async fn flush_book(&mut self) {
        if self.book_loaded && self.book_dirty {
            self.feed.save_book(&self.book).await;
            self.book_dirty = false;
        }
    }

    async fn close_ids(&mut self, os_ids: &[String]) {
        for os_id in os_ids {
            self.feed.close(os_id).await;
        }
    }

    async fn fetch(&mut self, pairing: &str, read: NoticeRead, guard: FetchGuard) -> FetchOutcome {
        let fut = self.feed.fetch(pairing, read);
        tokio::pin!(fut);
        loop {
            tokio::select! {
                res = &mut fut => return match res {
                    Some(http) => FetchOutcome::Done(http),
                    None => FetchOutcome::ScriptEnd,
                },
                _ = self.ch.stopped.cancelled() => return FetchOutcome::Interrupted,
                _ = watch_changed(&mut self.ch.pairing_rx) => return FetchOutcome::Interrupted,
                _ = watch_changed(&mut self.ch.reset_rx) => return FetchOutcome::Interrupted,
                _ = watch_changed(&mut self.ch.alerts_rx) => {
                    let on = *self.ch.alerts_rx.borrow_and_update();
                    if !on && !guard.allow_without_alerts {
                        return FetchOutcome::Interrupted;
                    }
                }
                _ = watch_changed(&mut self.ch.active_os_ids_rx) => {
                    let active = self.ch.active_os_ids_rx.borrow_and_update().clone();
                    if self.book_loaded && self.book.reconcile_active_os_ids(&active) {
                        self.book_dirty = true;
                    }
                }
                _ = watch_changed(&mut self.ch.service_rx), if guard.interrupt_on_service => {
                    return FetchOutcome::Interrupted;
                }
            }
        }
    }

    async fn sleep_cancellable(&mut self, duration: Duration) -> bool {
        let sleep_fut = self.feed.sleep(duration);
        tokio::pin!(sleep_fut);
        tokio::select! {
            _ = &mut sleep_fut => true,
            _ = self.ch.stopped.cancelled() => false,
            _ = watch_changed(&mut self.ch.alerts_rx) => false,
            _ = watch_changed(&mut self.ch.pairing_rx) => false,
            _ = watch_changed(&mut self.ch.reset_rx) => false,
            _ = watch_changed(&mut self.ch.active_os_ids_rx) => {
                self.active_update_pending = true;
                false
            }
            _ = watch_changed(&mut self.ch.service_rx) => false,
            _ = self.ch.probe_wake.notified() => false,
        }
    }

    async fn wait_for_wake(&mut self) {
        tokio::select! {
            _ = self.ch.stopped.cancelled() => {}
            _ = watch_changed(&mut self.ch.alerts_rx) => {}
            _ = watch_changed(&mut self.ch.pairing_rx) => {}
            _ = watch_changed(&mut self.ch.reset_rx) => {}
            _ = watch_changed(&mut self.ch.active_os_ids_rx) => {
                self.active_update_pending = true;
            }
            _ = watch_changed(&mut self.ch.service_rx) => {}
            _ = self.ch.probe_wake.notified() => {}
        }
    }

    async fn backoff(&mut self, cap: Option<Duration>) {
        self.consecutive_errors = self.consecutive_errors.saturating_add(1);
        let seed = self.feed.next_seed();
        let ms = backoff_with_jitter_ms(
            self.consecutive_errors,
            MIN_BACKOFF_MS,
            MAX_BACKOFF_MS,
            seed,
            BACKOFF_JITTER_PCT,
        );
        let mut delay = Duration::from_millis(ms);
        if let Some(limit) = cap {
            if limit.is_zero() {
                return;
            }
            delay = delay.min(limit);
        }
        let _ = self.sleep_cancellable(delay).await;
    }

    /// Updates shared `ClickState.support` on lock/denial/offline/older errors.
    /// Returns `true` when the caller should back off (not parked for upgrade).
    fn record_http_error(&mut self, pairing: &str, http: &NoticeHttp) -> bool {
        let (_, support) = classify_list_http(http);
        if matches!(
            support,
            Support::Offline | Support::Locked | Support::Denied | Support::Unsupported
        ) {
            set_support(&self.click, pairing, support);
        }
        !support.parked_for_upgrade()
    }

    fn live_valid(&self, pairing: &str) -> bool {
        self.feed.pairing().as_deref() == Some(pairing)
            && *self.ch.alerts_rx.borrow()
            && !self.ch.stopped.is_cancelled()
    }

    async fn sync_signals(&mut self) -> (Option<String>, Lens) {
        let reset_seq = *self.ch.reset_rx.borrow_and_update();
        if reset_seq != self.last_reset_seq {
            self.last_reset_seq = reset_seq;
            self.feed.close_all().await;
            let _ = self.book.apply_pairing_change("");
            self.book_dirty = false;
            self.feed.forget_book().await;
            self.last_pairing = None;
            self.caught_up = false;
            self.consecutive_errors = 0;
            *lock_state(&self.click) = ClickState::default();
        }

        if self.active_update_pending || self.ch.active_os_ids_rx.has_changed().unwrap_or(false) {
            self.active_update_pending = false;
            let active = self.ch.active_os_ids_rx.borrow_and_update().clone();
            if self.book_loaded && self.book.reconcile_active_os_ids(&active) {
                self.book_dirty = true;
            }
        }

        let _ = self.ch.pairing_rx.borrow_and_update();
        let current_pairing = self.feed.pairing();
        if current_pairing != self.last_pairing {
            self.last_pairing = current_pairing.clone();
            self.caught_up = false;
            self.consecutive_errors = 0;
            {
                let mut state = lock_state(&self.click);
                // Preserve fresh click state already recorded for `current_pairing`
                // before `sync_signals` first observed that pairing.
                if state.pairing != current_pairing {
                    state.pairing = current_pairing.clone();
                    state.support = Support::Unknown;
                    state.pending = None;
                }
            }
            // `None` on cold boot or failed re-pair rollback preserves persisted scope.
            if current_pairing.is_none() {
                self.feed.close_all().await;
                if self.book_loaded && self.book.reconcile_active_os_ids(&[]) {
                    self.book_dirty = true;
                }
            }
        }

        let alerts_enabled = *self.ch.alerts_rx.borrow_and_update();
        let alerts_flipped_on = alerts_enabled && !self.prev_alerts;
        self.prev_alerts = alerts_enabled;

        if alerts_enabled && !self.book_loaded {
            let (loaded, dirty) = self.feed.load_book().await;
            self.book = loaded;
            self.book_loaded = true;
            self.book_dirty = dirty;
        }
        if self.book_loaded
            && let Some(token) = current_pairing.as_deref()
        {
            let step = self.book.apply_pairing_change(&scope_key(token));
            self.close_ids(&step.clear_os_ids).await;
            self.book_dirty |= step.dirty;
        }

        let service_seq = *self.ch.service_rx.borrow_and_update();
        let service_changed = service_seq != self.last_service_seq;
        self.last_service_seq = service_seq;
        if alerts_enabled && (!self.permission_checked || alerts_flipped_on || service_changed) {
            self.permission = self.feed.permission().await;
            self.permission_checked = true;
        }
        if alerts_flipped_on && let Some(token) = current_pairing.as_deref() {
            let mut state = lock_state(&self.click);
            if state.pairing.as_deref() == Some(token) && state.support != Support::PageReady {
                state.support = Support::Unknown;
            }
            self.consecutive_errors = 0;
        }

        let lens = Lens {
            permission: self.permission,
            preference: alerts_enabled,
            foreground_notice_id: None,
            history_visible: false,
        };
        if !lens.permission || !lens.preference {
            if self.book_loaded {
                let step = self.book.apply_lens(&lens);
                self.close_ids(&step.clear_os_ids).await;
                self.book_dirty |= step.dirty;
            }
            self.caught_up = false;
        }
        self.flush_book().await;
        (current_pairing, lens)
    }

    async fn step_probe(&mut self, pairing: &str, wants_live: bool, has_pending: bool) -> LoopFlow {
        let guard = FetchGuard {
            allow_without_alerts: has_pending,
            interrupt_on_service: wants_live,
        };
        let list_http = match self.fetch(pairing, NoticeRead::Probe, guard).await {
            FetchOutcome::Done(http) => http,
            FetchOutcome::Interrupted => return LoopFlow::Continue,
            FetchOutcome::ScriptEnd => return LoopFlow::ScriptEnd,
        };
        if self.feed.pairing().as_deref() != Some(pairing) {
            return LoopFlow::Continue;
        }
        let (list_res, list_support) = classify_list_http(&list_http);
        let outcome = if let Some(meta) = list_res.list_meta() {
            let ready_http = match self.fetch(pairing, NoticeRead::Ready, guard).await {
                FetchOutcome::Done(http) => http,
                FetchOutcome::Interrupted => return LoopFlow::Continue,
                FetchOutcome::ScriptEnd => return LoopFlow::ScriptEnd,
            };
            if self.feed.pairing().as_deref() != Some(pairing) {
                return LoopFlow::Continue;
            }
            classify_ready_http(meta, &ready_http)
        } else {
            (ProbeResult::Retry, list_support)
        };

        match outcome {
            (
                ProbeResult::Ready {
                    generation,
                    revision,
                    ..
                },
                Support::PageReady,
            ) => {
                set_support(&self.click, pairing, Support::PageReady);
                self.consecutive_errors = 0;
                if let Some(path) = take_valid_pending(&self.click, pairing, self.feed.now()) {
                    self.feed.open_path(pairing, path).await;
                }
                if wants_live {
                    let has_outstanding = self.book.entries.values().any(|e| e.outstanding);
                    self.caught_up = self.book_loaded
                        && self.book.generation == generation
                        && self.book.feed_revision == revision
                        && !has_outstanding;
                }
            }
            (_, next) if next.parked_for_upgrade() => {
                set_support(&self.click, pairing, next);
                self.consecutive_errors = 0;
            }
            (_, next) => {
                set_support(&self.click, pairing, next);
                if wants_live {
                    self.backoff(None).await;
                } else {
                    let now = self.feed.now();
                    if let Some(deadline) = active_pending_deadline(&self.click, pairing, now) {
                        self.backoff(Some(deadline.saturating_duration_since(now)))
                            .await;
                    }
                }
            }
        }
        LoopFlow::Continue
    }

    async fn step_snapshot(&mut self, pairing: &str, lens: &Lens) -> LoopFlow {
        let guard = FetchGuard {
            allow_without_alerts: false,
            interrupt_on_service: true,
        };
        let http = match self.fetch(pairing, NoticeRead::Collection, guard).await {
            FetchOutcome::Done(http) => http,
            FetchOutcome::Interrupted => return LoopFlow::Continue,
            FetchOutcome::ScriptEnd => return LoopFlow::ScriptEnd,
        };
        if self.feed.pairing().as_deref() != Some(pairing) {
            return LoopFlow::Continue;
        }
        let page = match &http {
            NoticeHttp::Answered { status: 200, body } => match parse_collection(body) {
                Ok(page) => page,
                Err(_) => {
                    self.backoff(None).await;
                    return LoopFlow::Continue;
                }
            },
            other => {
                if self.record_http_error(pairing, other) {
                    self.backoff(None).await;
                }
                return LoopFlow::Continue;
            }
        };

        let mut complete = false;
        let mut backoff_needed = false;
        'passes: for pass in 0..MAX_SNAPSHOT_PASSES {
            let step = self
                .book
                .apply_snapshot(&page, lens, MAX_SNAPSHOT_DETAIL_CHECKS);
            self.close_ids(&step.clear_os_ids).await;
            self.book_dirty |= step.dirty;

            for id in &step.need_detail_ids {
                let detail_http = match self
                    .fetch(pairing, NoticeRead::Detail(id.clone()), guard)
                    .await
                {
                    FetchOutcome::Done(http) => http,
                    FetchOutcome::Interrupted => break 'passes,
                    FetchOutcome::ScriptEnd => {
                        self.flush_book().await;
                        return LoopFlow::ScriptEnd;
                    }
                };
                if self.feed.pairing().as_deref() != Some(pairing) {
                    break 'passes;
                }
                match &detail_http {
                    NoticeHttp::Answered { status: 404, .. } => {
                        let s = self
                            .book
                            .apply_missing(id, &page.generation, page.revision, lens);
                        if let Some(os_id) = s.clear_os_id.as_deref() {
                            self.feed.close(os_id).await;
                        }
                        self.book_dirty |= s.dirty;
                    }
                    NoticeHttp::Answered { status: 200, body } => match parse_detail(body, id) {
                        Ok(detail) if detail.generation == page.generation => {
                            let s = self.book.apply_detail(
                                &detail,
                                Arrival::CatchUp,
                                false,
                                page.revision,
                                lens,
                            );
                            if let Some(os_id) = s.clear_os_id.as_deref() {
                                self.feed.close(os_id).await;
                            }
                            self.book_dirty |= s.dirty;
                        }
                        Ok(_) => break 'passes,
                        Err(_) => {
                            backoff_needed = true;
                            break 'passes;
                        }
                    },
                    other => {
                        backoff_needed = self.record_http_error(pairing, other);
                        break 'passes;
                    }
                }
            }
            if !step.more_detail_checks_pending {
                if let Some(rev) = step.advance_cursor {
                    self.book_dirty |= self.book.advance_cursor(rev);
                }
                complete = true;
                break;
            }
            if pass + 1 == MAX_SNAPSHOT_PASSES {
                backoff_needed = true;
            }
        }

        self.flush_book().await;
        if complete {
            self.caught_up = true;
            self.consecutive_errors = 0;
        } else if backoff_needed {
            self.backoff(None).await;
        }
        LoopFlow::Continue
    }

    async fn step_changes(&mut self, pairing: &str, lens: &Lens) -> LoopFlow {
        let guard = FetchGuard {
            allow_without_alerts: false,
            interrupt_on_service: true,
        };
        let read = NoticeRead::Changes {
            generation: self.book.generation.clone(),
            since: self.book.feed_revision,
            wait: CHANGES_WAIT,
        };
        let http = match self.fetch(pairing, read, guard).await {
            FetchOutcome::Done(http) => http,
            FetchOutcome::Interrupted => {
                self.flush_book().await;
                return LoopFlow::Continue;
            }
            FetchOutcome::ScriptEnd => {
                self.flush_book().await;
                return LoopFlow::ScriptEnd;
            }
        };
        if self.feed.pairing().as_deref() != Some(pairing) {
            return LoopFlow::Continue;
        }
        let batch = match &http {
            NoticeHttp::Answered { status: 200, body } => match parse_changes(body) {
                Ok(batch) => batch,
                Err(_) => {
                    self.flush_book().await;
                    self.backoff(None).await;
                    return LoopFlow::Continue;
                }
            },
            other => {
                self.flush_book().await;
                if self.record_http_error(pairing, other) {
                    self.backoff(None).await;
                }
                return LoopFlow::Continue;
            }
        };

        let step = self.book.apply_changes(&batch, lens);
        self.close_ids(&step.clear_os_ids).await;
        self.book_dirty |= step.dirty;
        if step.need_resnapshot {
            self.consecutive_errors = 0;
            self.flush_book().await;
            self.caught_up = false;
            return LoopFlow::Continue;
        }

        let mut all_ok = true;
        let mut backoff_needed = false;
        for item in &step.fetch_details {
            let detail_http = match self
                .fetch(pairing, NoticeRead::Detail(item.id.clone()), guard)
                .await
            {
                FetchOutcome::Done(http) => http,
                FetchOutcome::Interrupted => {
                    all_ok = false;
                    break;
                }
                FetchOutcome::ScriptEnd => {
                    self.flush_book().await;
                    return LoopFlow::ScriptEnd;
                }
            };
            if !self.live_valid(pairing) {
                all_ok = false;
                break;
            }
            match &detail_http {
                NoticeHttp::Answered { status: 404, .. } => {
                    let s =
                        self.book
                            .apply_missing(&item.id, &batch.generation, item.revision, lens);
                    if let Some(os_id) = s.clear_os_id.as_deref() {
                        self.feed.close(os_id).await;
                    }
                    self.book_dirty |= s.dirty;
                }
                NoticeHttp::Answered { status: 200, body } => match parse_detail(body, &item.id) {
                    Ok(detail) if detail.generation == batch.generation => {
                        let s = self.book.apply_detail(
                            &detail,
                            Arrival::Live,
                            item.alert,
                            item.revision,
                            lens,
                        );
                        if let Some(os_id) = s.clear_os_id.as_deref() {
                            self.feed.close(os_id).await;
                        }
                        self.book_dirty |= s.dirty;
                        if s.should_post {
                            if !self.live_valid(pairing) {
                                all_ok = false;
                                break;
                            }
                            match self
                                .feed
                                .show(pairing, &detail.id, &detail.title, &detail.body)
                                .await
                            {
                                Ok(os_id) => {
                                    if !self.live_valid(pairing) {
                                        self.feed.close(&os_id).await;
                                        all_ok = false;
                                        break;
                                    }
                                    let rev = (s.effect == Effect::Local).then_some(item.revision);
                                    self.book_dirty |=
                                        self.book.mark_posted(&detail.id, &os_id, rev);
                                }
                                Err(()) => {
                                    all_ok = false;
                                    backoff_needed = true;
                                    self.permission = self.feed.permission().await;
                                    break;
                                }
                            }
                        }
                    }
                    Ok(_) => {
                        all_ok = false;
                        self.caught_up = false;
                        break;
                    }
                    Err(_) => {
                        all_ok = false;
                        backoff_needed = true;
                        break;
                    }
                },
                other => {
                    all_ok = false;
                    backoff_needed = self.record_http_error(pairing, other);
                    break;
                }
            }
        }

        if all_ok {
            self.consecutive_errors = 0;
            if let Some(rev) = step.advance_cursor {
                self.book_dirty |= self.book.advance_cursor(rev);
            }
        }
        self.flush_book().await;
        if backoff_needed {
            self.backoff(None).await;
        }
        LoopFlow::Continue
    }
}

/// Main event-driven subscriber loop.
pub(crate) async fn run<F: NoticeFeed>(
    channels: RunChannels,
    click_state: Arc<Mutex<ClickState>>,
    feed: &mut F,
) {
    let mut r = Runner::new(channels, click_state, feed);
    loop {
        if r.ch.stopped.is_cancelled() {
            break;
        }
        let (current_pairing, lens) = r.sync_signals().await;
        let Some(pairing) = current_pairing else {
            r.wait_for_wake().await;
            continue;
        };
        let wants_live = lens.preference && lens.permission;
        let has_pending = active_pending_deadline(&r.click, &pairing, r.feed.now()).is_some();
        if !wants_live && !has_pending {
            r.consecutive_errors = 0;
            r.wait_for_wake().await;
            continue;
        }

        let support = current_support(&r.click, &pairing);
        if support.parked_for_upgrade() {
            if !wants_live {
                r.wait_for_wake().await;
            } else if r.sleep_cancellable(UPGRADE_REPROBE_INTERVAL).await
                && !r.ch.stopped.is_cancelled()
            {
                set_support(&r.click, &pairing, Support::Unknown);
                r.consecutive_errors = 0;
            }
            continue;
        }

        if !support.subscribed() {
            if matches!(
                r.step_probe(&pairing, wants_live, has_pending).await,
                LoopFlow::ScriptEnd
            ) {
                return;
            }
            continue;
        }

        if let Some(path) = take_valid_pending(&r.click, &pairing, r.feed.now()) {
            r.feed.open_path(&pairing, path).await;
        }
        if !wants_live {
            continue;
        }

        let flow = if !r.caught_up {
            r.step_snapshot(&pairing, &lens).await
        } else {
            r.step_changes(&pairing, &lens).await
        };
        if matches!(flow, LoopFlow::ScriptEnd) {
            return;
        }
    }

    r.feed.close_all().await;
    if r.book_loaded && r.book.reconcile_active_os_ids(&[]) {
        r.book_dirty = true;
    }
    r.flush_book().await;
    r.feed.shutdown().await;
}
