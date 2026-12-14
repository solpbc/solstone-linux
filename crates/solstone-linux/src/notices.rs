// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Notice history for the paired journal: one settings row, one local alert
//! switch, and a subscriber that posts or clears native alerts.
//!
//! The presentation crate decides. This module stores revisions, talks to the
//! journal, and shows or closes the operating-system notice.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use solstone_notice_presentation::{
    Arrival, Decision, Disposition, Effect, Fact, Revision, decide,
};

use tokio_util::sync::CancellationToken;

use crate::private_link::{NoticeHttp, NoticeRead, OpenJournalAccess, OpenJournalCapability};
use crate::upload::UploadClient;

pub const NOTICE_HISTORY_ROW: &str = "notice-history";
pub const NOTICE_ALERTS_ROW: &str = "notice-alerts";
pub const NOTICE_HISTORY_STATUS: &str = "notice-history-status";

pub const COPY_OFFLINE: &str = "linux.copy.notreachingyourjournalrightnow";
pub const COPY_UNSUPPORTED: &str = "linux.copy.noticeunsupported";
pub const COPY_API_ONLY: &str = "linux.copy.noticeapionly";
pub const COPY_LOCKED: &str = "linux.copy.noticelocked";
pub const COPY_DENIED: &str = "linux.copy.noticedenied";

const HISTORY_PATH: &str = "/app/notifications/";
const UNPAIRED_WAIT: Duration = Duration::from_secs(5);
const BACKOFF: Duration = Duration::from_secs(1);
const CHANGES_WAIT: u8 = 25;

pub fn settings_rows_before_cursor() -> [&'static str; 2] {
    [NOTICE_HISTORY_ROW, NOTICE_ALERTS_ROW]
}

/// Where the settings switch sits after the owner moves it.
///
/// GTK assigns the handle before `state-set`. Stopping that signal leaves the
/// handle on the requested side, so a failed write has to put `active` back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlertSwitch {
    pub active: bool,
    pub show_off_label: bool,
    pub save_failed: bool,
}

pub fn alert_switch_after_write(saved: bool, requested: bool, wrote: bool) -> AlertSwitch {
    let active = if wrote { requested } else { saved };
    AlertSwitch {
        active,
        show_off_label: !active,
        save_failed: !wrote,
    }
}

/// Which lines the settings card shows. Headless installs explain the missing
/// banners and do not offer a desktop click fallback. A desktop without a
/// notification service keeps history and says the service did not respond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeDesk {
    Desktop { service: bool },
    Headless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoticeCardLines {
    pub show_on: bool,
    pub show_off: bool,
    pub show_portal: bool,
    pub show_unavailable: bool,
    pub show_headless: bool,
}

pub fn notice_desk(display: bool, service: bool) -> NoticeDesk {
    if display {
        NoticeDesk::Desktop { service }
    } else {
        NoticeDesk::Headless
    }
}

pub fn notice_card_lines(alerts_on: bool, desk: NoticeDesk) -> NoticeCardLines {
    match desk {
        NoticeDesk::Headless => NoticeCardLines {
            show_on: false,
            show_off: false,
            show_portal: false,
            show_unavailable: false,
            show_headless: true,
        },
        NoticeDesk::Desktop { service: false } => NoticeCardLines {
            show_on: false,
            show_off: false,
            show_portal: false,
            show_unavailable: true,
            show_headless: false,
        },
        NoticeDesk::Desktop { service: true } => NoticeCardLines {
            show_on: alerts_on,
            show_off: !alerts_on,
            show_portal: alerts_on,
            show_unavailable: false,
            show_headless: false,
        },
    }
}

pub fn valid_notice_history_path(path: &str) -> bool {
    if path == HISTORY_PATH {
        return true;
    }
    path.strip_prefix(HISTORY_PATH)
        .is_some_and(valid_notice_item_id)
}

fn valid_notice_item_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The notification body is markup. Journal text has to be stored as text.
fn notice_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Post one notice the way the panel-icon offer does. The session bus is the
/// transport. Nothing here reads the display variables.
pub(crate) async fn present_notice(
    title: &str,
    body: &str,
) -> Result<notify_rust::NotificationHandle, notify_rust::error::Error> {
    notify_rust::Notification::new()
        .appname(solstone_i18n::text!("linux.metadata.name"))
        .summary(title)
        .body(&notice_text(body))
        .action(
            "default",
            solstone_i18n::text!("linux.copy.noticehistoryopen"),
        )
        .timeout(notify_rust::Timeout::Never)
        .show_async()
        .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListClass {
    Offline,
    Locked,
    Denied,
    Unsupported,
    Transient,
    ListV1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Support {
    #[default]
    Unknown,
    Offline,
    Locked,
    Denied,
    Transient,
    Unsupported,
    PageReady,
    ApiOnly,
}

impl Support {
    fn subscribed(self) -> bool {
        matches!(self, Self::PageReady)
    }
}

pub(crate) fn classify_list(http: &NoticeHttp) -> ListClass {
    match http {
        NoticeHttp::Transport => ListClass::Offline,
        NoticeHttp::LocalRejected => ListClass::Transient,
        NoticeHttp::Answered { status, body } => classify_answered(*status, body),
    }
}

fn classify_answered(status: u16, body: &[u8]) -> ListClass {
    if status == 423 {
        return ListClass::Locked;
    }
    if reason_locked(body) {
        return ListClass::Locked;
    }
    if status == 401 || status == 403 {
        return ListClass::Denied;
    }
    if status == 404 || status == 501 {
        return ListClass::Unsupported;
    }
    if status != 200 {
        return ListClass::Transient;
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return ListClass::Transient;
    };
    let Some(object) = value.as_object() else {
        return ListClass::Transient;
    };
    let Some(version) = object.get("protocol_version") else {
        return ListClass::Transient;
    };
    if version.as_u64() == Some(1) {
        ListClass::ListV1
    } else {
        ListClass::Unsupported
    }
}

fn reason_locked(body: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .as_ref()
        .and_then(|value| value.get("reason_code"))
        .and_then(serde_json::Value::as_str)
        == Some("locked")
}

fn ready_support(http: &NoticeHttp) -> Support {
    match http {
        NoticeHttp::Transport => Support::Offline,
        NoticeHttp::LocalRejected => Support::Transient,
        NoticeHttp::Answered { status, body } => {
            if *status == 423 || reason_locked(body) {
                return Support::Locked;
            }
            if *status == 401 || *status == 403 {
                return Support::Denied;
            }
            if *status == 404 || *status == 501 {
                return Support::ApiOnly;
            }
            if *status != 200 {
                return Support::Transient;
            }
            let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
                return Support::ApiOnly;
            };
            if value
                .get("protocol_version")
                .and_then(serde_json::Value::as_u64)
                == Some(1)
            {
                Support::PageReady
            } else {
                Support::ApiOnly
            }
        }
    }
}

fn support_from_list(class: ListClass) -> Support {
    match class {
        ListClass::Offline => Support::Offline,
        ListClass::Locked => Support::Locked,
        ListClass::Denied => Support::Denied,
        ListClass::Unsupported => Support::Unsupported,
        ListClass::Transient => Support::Transient,
        ListClass::ListV1 => Support::Unknown,
    }
}

/// Ready is applied only after list v1. Any other list class ignores the ready body.
fn combine(class: ListClass, ready: Option<&NoticeHttp>) -> Support {
    if class != ListClass::ListV1 {
        return support_from_list(class);
    }
    ready.map_or(Support::ApiOnly, ready_support)
}

#[derive(Clone, Debug)]
struct ItemView {
    id: String,
    title: String,
    body: String,
    state: String,
    read: bool,
    revision: Option<u64>,
    alert: bool,
    arrival: Arrival,
}

#[derive(Clone, Debug, Default)]
struct Book {
    pairing: Option<String>,
    preference: bool,
    permission: bool,
    foreground: bool,
    support: Support,
    generation: Option<String>,
    cursor: Option<u64>,
    hold_cursor: bool,
    need_snapshot: bool,
    /// Same-generation reset: reconcile the open notices, including ones the
    /// first history page does not list.
    gap: bool,
    settled: HashSet<String>,
    revisions: HashMap<String, u64>,
    seen_read: HashSet<String>,
    outstanding: HashMap<String, u64>,
    pending: Option<String>,
}

fn clear_scope(book: &mut Book) {
    book.generation = None;
    book.cursor = None;
    book.hold_cursor = false;
    book.need_snapshot = false;
    book.gap = false;
    book.settled.clear();
    book.revisions.clear();
    book.seen_read.clear();
    book.outstanding.clear();
}

fn fact_for(book: &Book, item: &ItemView) -> Fact {
    Fact {
        scope_changed: false,
        same_scope: true,
        revision: compare_revision(book.revisions.get(&item.id).copied(), item.revision),
        arrival: item.arrival,
        disposition: disposition(&item.state),
        alert: item.alert,
        read: item.read,
        explicit_unread: book.seen_read.contains(&item.id) && !item.read,
        settled: book.settled.contains(&item.id),
        outstanding: book.outstanding.contains_key(&item.id),
        permission: book.permission,
        preference: book.preference,
        foreground: book.foreground,
    }
}

fn compare_revision(stored: Option<u64>, incoming: Option<u64>) -> Revision {
    match (stored, incoming) {
        (_, None) => Revision::Absent,
        (None, Some(_)) => Revision::Newer,
        (Some(old), Some(new)) if new > old => Revision::Newer,
        (Some(old), Some(new)) if new == old => Revision::Same,
        (Some(_), Some(_)) => Revision::Older,
    }
}

fn disposition(state: &str) -> Option<Disposition> {
    match state {
        "event" => Some(Disposition::Event),
        "active" => Some(Disposition::Active),
        "resolved" => Some(Disposition::Resolved),
        "withdrawn" => Some(Disposition::Withdrawn),
        _ => None,
    }
}

/// Reconciliation compares state at the stored feed revision. A content or
/// envelope revision must not replace it, and must not look older than it.
fn keep_feed_revision(book: &Book, item: &mut ItemView) {
    if let Some(stored) = book.revisions.get(&item.id).copied() {
        item.revision = Some(stored);
    }
}

fn decide_item(book: &Book, item: &ItemView) -> Decision {
    let decision = decide(fact_for(book, item));
    // The history view has to be ready before an alert. Listing alone is not
    // enough, and a suppressed alert is not remembered.
    if book.support != Support::PageReady
        && matches!(
            decision.effect,
            Effect::Local | Effect::Sealed | Effect::Inline
        )
    {
        return Decision {
            effect: Effect::Ignore,
            accept: false,
            remember: false,
        };
    }
    decision
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Show {
    Posted(u64),
    Refused,
    None,
}

fn commit(book: &mut Book, item: &ItemView, decision: Decision, show: Show) {
    let post = matches!(decision.effect, Effect::Local | Effect::Sealed);
    if let Show::Posted(handle) = show {
        book.outstanding.insert(item.id.clone(), handle);
    }
    if decision.effect == Effect::Clear {
        book.outstanding.remove(&item.id);
    }
    if decision.accept
        && let Some(revision) = item.revision
    {
        book.revisions.insert(item.id.clone(), revision);
    }
    let showed = matches!(show, Show::Posted(_));
    if decision.remember && (!post || showed) {
        book.settled.insert(item.id.clone());
    }
    if item.read && applies(decision) {
        book.seen_read.insert(item.id.clone());
    }
}

fn applies(decision: Decision) -> bool {
    decision.effect != Effect::Ignore || decision.accept || decision.remember
}

fn reconcile_ids(book: &Book) -> Vec<String> {
    if book.preference {
        return Vec::new();
    }
    let mut ids: Vec<String> = book.outstanding.keys().cloned().collect();
    ids.sort();
    ids
}

fn reconcile_item(id: String, read: bool) -> ItemView {
    ItemView {
        id,
        title: String::new(),
        body: String::new(),
        state: "active".into(),
        read,
        revision: None,
        alert: false,
        arrival: Arrival::Live,
    }
}

fn store_pending(book: &mut Book) {
    if book.pending.is_none() {
        book.pending.clone_from(&book.pairing);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ClickAnswer {
    Opened(&'static str),
    Copy(&'static str),
}

fn click_book(
    book: &mut Book,
    probe: &NoticeHttp,
    ready: Option<&NoticeHttp>,
) -> (ClickAnswer, bool) {
    let was_parked = matches!(book.support, Support::Unsupported | Support::ApiOnly);
    let class = classify_list(probe);
    let support = combine(class, ready);
    book.support = support;
    match support {
        Support::PageReady => {
            book.pending = None;
            (ClickAnswer::Opened(HISTORY_PATH), true)
        }
        Support::ApiOnly => (ClickAnswer::Copy(COPY_API_ONLY), false),
        Support::Unsupported => (ClickAnswer::Copy(COPY_UNSUPPORTED), false),
        Support::Locked => {
            store_pending(book);
            (ClickAnswer::Copy(COPY_LOCKED), was_parked)
        }
        Support::Denied => {
            store_pending(book);
            (ClickAnswer::Copy(COPY_DENIED), was_parked)
        }
        Support::Offline | Support::Transient | Support::Unknown => {
            store_pending(book);
            (ClickAnswer::Copy(COPY_OFFLINE), was_parked)
        }
    }
}

fn click_fetched(
    book: &mut Book,
    sent_pairing: &Option<String>,
    now_pairing: &Option<String>,
    probe: &NoticeHttp,
    ready: Option<&NoticeHttp>,
) -> (ClickAnswer, bool) {
    if sent_pairing != now_pairing || now_pairing.is_none() {
        return (ClickAnswer::Copy(COPY_OFFLINE), false);
    }
    if book.pairing.is_none() {
        book.pairing.clone_from(now_pairing);
    } else if &book.pairing != now_pairing {
        return (ClickAnswer::Copy(COPY_OFFLINE), false);
    }
    click_book(book, probe, ready)
}

enum ClickPlan {
    Open {
        path: &'static str,
        pairing: String,
        opener: Option<OpenJournalCapability>,
        wake: bool,
    },
    Copy {
        copy: &'static str,
        wake: bool,
    },
}

fn plan_cached_click(
    book: &mut Book,
    now_pairing: &Option<String>,
    opener: Option<OpenJournalCapability>,
) -> Option<ClickPlan> {
    if book.support == Support::PageReady
        && let Some(pairing) = now_pairing.as_ref()
        && book.pairing.as_deref() == Some(pairing.as_str())
    {
        book.pending = None;
        Some(ClickPlan::Open {
            path: HISTORY_PATH,
            pairing: pairing.clone(),
            opener,
            wake: false,
        })
    } else {
        None
    }
}

async fn open_path_blocking_with<F>(path: &str, open: F) -> Result<(), ()>
where
    F: FnOnce(&str) -> Result<(), ()> + Send + 'static,
{
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || open(&path))
        .await
        .unwrap_or(Err(()))
}

async fn open_path_blocking_for(
    expected_pairing: &str,
    capability: Option<OpenJournalCapability>,
    access: OpenJournalAccess,
    path: &str,
) -> Result<(), ()> {
    let Some(capability) = capability else {
        return Err(());
    };
    if capability.pairing_token().as_deref() != Some(expected_pairing) {
        return Err(());
    }
    let expected = expected_pairing.to_owned();
    open_path_blocking_with(path, move |target| {
        let still_valid = || {
            capability.pairing_token().as_deref() == Some(expected.as_str())
                && access
                    .snapshot()
                    .ok()
                    .is_some_and(|now| capability.same_target(&now))
        };
        if !still_valid() {
            return Err(());
        }
        capability.open_at_path_if(target, still_valid)
    })
    .await
}

fn click_json(answer: &ClickAnswer) -> String {
    match answer {
        ClickAnswer::Opened(path) => serde_json::json!({ "opened": path }).to_string(),
        ClickAnswer::Copy(id) => serde_json::json!({ "copy": id }).to_string(),
    }
}

fn activate_path(id: &str) -> Option<String> {
    valid_notice_item_id(id).then(|| format!("/app/notifications/{id}"))
}

/// The path a posted banner may open. The opener is the one captured when the
/// banner was posted. A later pairing, or a handle that has already closed,
/// opens nothing.
fn activation_target(
    origin: Option<&OpenJournalCapability>,
    current: Option<&OpenJournalCapability>,
    handle_open: bool,
    id: &str,
) -> Option<String> {
    if !handle_open {
        return None;
    }
    let origin = origin?;
    let current = current?;
    if !origin.same_target(current) {
        return None;
    }
    activate_path(id)
}

/// A body click arrives as [`notify_rust::NotificationResponse::Default`].
/// The zbus backend maps the `"default"` action key to that variant before
/// the handler runs. A named action with any other key is not this open.
fn open_for_response(
    response: &notify_rust::NotificationResponse,
    origin: Option<&OpenJournalCapability>,
    current: Option<&OpenJournalCapability>,
    handle_open: bool,
    id: &str,
) -> Option<String> {
    let activated = match response {
        notify_rust::NotificationResponse::Default => true,
        notify_rust::NotificationResponse::Action(action) => action == "default",
        notify_rust::NotificationResponse::Reply(_)
        | notify_rust::NotificationResponse::Closed(_) => false,
    };
    if !activated {
        return None;
    }
    activation_target(origin, current, handle_open, id)
}

struct Posted {
    sender: tokio::sync::mpsc::Sender<()>,
    alive: Arc<AtomicBool>,
}

impl Drop for Posted {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
    }
}

struct LiveFeed {
    upload: Arc<UploadClient>,
    open_journal: OpenJournalAccess,
    closers: HashMap<u64, Posted>,
    next_handle: u64,
    probe_wake: Arc<tokio::sync::Notify>,
}

impl LiveFeed {
    fn new(
        upload: Arc<UploadClient>,
        open_journal: OpenJournalAccess,
        probe_wake: Arc<tokio::sync::Notify>,
    ) -> Self {
        Self {
            upload,
            open_journal,
            closers: HashMap::new(),
            next_handle: 0,
            probe_wake,
        }
    }
}

trait NoticeFeed {
    fn pairing(&self) -> Option<String>;
    fn preference(&self) -> bool;
    fn permission(&self) -> bool;
    fn foreground(&self) -> bool;
    fn finish_when_idle(&self) -> bool;
    /// `None` ends the script. A detail miss is `Some` with a failed response.
    async fn fetch(&mut self, expected: &str, read: NoticeRead) -> Option<NoticeHttp>;
    async fn show(
        &mut self,
        expected_pairing: &str,
        id: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, ()>;
    async fn close(&mut self, handle: u64);
    async fn open_path(&mut self, expected_pairing: &str, path: &str);
    async fn idle(&mut self, duration: Duration);
    async fn wait_for_probe(&mut self);
}

impl NoticeFeed for LiveFeed {
    fn pairing(&self) -> Option<String> {
        self.upload
            .capability()
            .map(|capability| capability.pairing_token())
    }

    fn preference(&self) -> bool {
        crate::config::journal_notice_alerts_enabled(&crate::config::ConfigPaths::default())
    }

    fn permission(&self) -> bool {
        true
    }

    fn foreground(&self) -> bool {
        false
    }

    fn finish_when_idle(&self) -> bool {
        false
    }

    async fn fetch(&mut self, expected: &str, read: NoticeRead) -> Option<NoticeHttp> {
        Some(fetch_notice(&self.upload, read, Some(expected)).await)
    }

    async fn show(
        &mut self,
        expected_pairing: &str,
        id: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, ()> {
        let access = self.open_journal.clone();
        let Some(origin) = access.snapshot().ok() else {
            return Err(());
        };
        if origin.pairing_token().as_deref() != Some(expected_pairing)
            || self.pairing().as_deref() != Some(expected_pairing)
        {
            return Err(());
        }
        let handle = present_notice(title, body).await.map_err(|_| ())?;
        let still_current = self.pairing().as_deref() == Some(expected_pairing)
            && origin.pairing_token().as_deref() == Some(expected_pairing)
            && access
                .snapshot()
                .ok()
                .is_some_and(|now| origin.same_target(&now));
        if !still_current {
            handle.close_async().await;
            return Err(());
        }
        let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
        self.next_handle = self.next_handle.saturating_add(1);
        let token = self.next_handle;
        let notice_id = id.to_owned();
        let pinned_pairing = expected_pairing.to_owned();
        let alive = Arc::new(AtomicBool::new(true));
        let still_open = Arc::clone(&alive);
        let callback_open = Arc::clone(&alive);
        let daemon_closed = Arc::new(AtomicBool::new(false));
        let callback_closed = Arc::clone(&daemon_closed);
        tokio::spawn(async move {
            tokio::select! {
                _ = handle.wait_for_action_async(move |response| {
                    if matches!(response, notify_rust::NotificationResponse::Closed(_)) {
                        callback_closed.store(true, Ordering::Release);
                    }
                    let open = callback_open.load(Ordering::Acquire);
                    let current = access.snapshot().ok();
                    if let Some(path) = open_for_response(
                        response,
                        Some(&origin),
                        current.as_ref(),
                        open,
                        &notice_id,
                    ) && callback_open.load(Ordering::Acquire)
                    {
                        let pinned = origin.clone();
                        let open_flag = Arc::clone(&callback_open);
                        let access_check = access.clone();
                        let pairing_check = pinned_pairing.clone();
                        drop(tokio::task::spawn_blocking(move || {
                            let still_valid = || {
                                open_flag.load(Ordering::Acquire)
                                    && pinned.pairing_token().as_deref()
                                        == Some(pairing_check.as_str())
                                    && access_check
                                        .snapshot()
                                        .ok()
                                        .is_some_and(|now| pinned.same_target(&now))
                            };
                            if still_valid() {
                                let _ = pinned.open_at_path_if(&path, still_valid);
                            }
                        }));
                    }
                }) => {}
                _ = receiver.recv() => {
                    still_open.store(false, Ordering::Release);
                }
            }
            if !daemon_closed.load(Ordering::Acquire) {
                handle.close_async().await;
            }
        });
        self.closers.insert(token, Posted { sender, alive });
        Ok(token)
    }

    async fn close(&mut self, handle: u64) {
        if let Some(posted) = self.closers.remove(&handle) {
            posted.alive.store(false, Ordering::Release);
            let _ = posted.sender.send(()).await;
        }
    }

    async fn open_path(&mut self, expected_pairing: &str, path: &str) {
        let opener = self.open_journal.snapshot().ok();
        if self.pairing().as_deref() != Some(expected_pairing) {
            return;
        }
        let _ =
            open_path_blocking_for(expected_pairing, opener, self.open_journal.clone(), path).await;
    }

    async fn idle(&mut self, duration: Duration) {
        tokio::time::sleep(duration).await;
    }

    async fn wait_for_probe(&mut self) {
        tokio::select! {
            () = self.probe_wake.notified() => {}
            () = tokio::time::sleep(UNPAIRED_WAIT) => {}
        }
    }
}

async fn fetch_notice(
    upload: &UploadClient,
    read: NoticeRead,
    expected: Option<&str>,
) -> NoticeHttp {
    let Some(capability) = upload.capability() else {
        return NoticeHttp::LocalRejected;
    };
    if expected.is_some_and(|token| capability.pairing_token() != token) {
        return NoticeHttp::LocalRejected;
    }
    capability.notice_get(read).await
}

fn lock_book(book: &Mutex<Book>) -> std::sync::MutexGuard<'_, Book> {
    book.lock().unwrap_or_else(|error| error.into_inner())
}

async fn close_outstanding<F: NoticeFeed>(book: &Mutex<Book>, feed: &mut F) {
    let handles = {
        let mut book = lock_book(book);
        let handles: Vec<u64> = book.outstanding.values().copied().collect();
        book.outstanding.clear();
        handles
    };
    for handle in handles {
        feed.close(handle).await;
    }
}

async fn reconcile<F: NoticeFeed>(book: &Mutex<Book>, feed: &mut F) {
    let ids = reconcile_ids(&lock_book(book));
    for id in ids {
        let (item, decision, handle) = {
            let book = lock_book(book);
            let read = book.seen_read.contains(&id);
            let item = reconcile_item(id, read);
            let decision = decide_item(&book, &item);
            let handle = book.outstanding.get(&item.id).copied();
            (item, decision, handle)
        };
        if decision.effect == Effect::Clear
            && let Some(handle) = handle
        {
            feed.close(handle).await;
        }
        commit(&mut lock_book(book), &item, decision, Show::None);
    }
}

fn adopt_generation(book: &mut Book, generation: &str) {
    if book.generation.is_none() {
        book.generation = Some(generation.to_owned());
    }
}

fn take_cursor(book: &mut Book, revision: u64) {
    if book.hold_cursor {
        book.hold_cursor = false;
        return;
    }
    book.cursor = Some(revision);
}

fn generation_blocked(book: &Book, generation: &str, reset: bool) -> bool {
    book.generation
        .as_ref()
        .is_some_and(|current| current != generation && !reset)
}

fn pairing_blocked(book: &Book, pairing: Option<&str>) -> bool {
    pairing.is_some_and(|token| book.pairing.as_deref() != Some(token))
}

fn accept_reset(book: &mut Book, generation: &str, revision: u64) -> bool {
    // The journal also sets reset when the same generation drops a prefix.
    if book.generation.is_none() {
        return false;
    }
    let decision = decide(Fact {
        scope_changed: true,
        same_scope: true,
        revision: Revision::Newer,
        arrival: Arrival::Live,
        disposition: None,
        alert: false,
        read: false,
        explicit_unread: false,
        settled: false,
        outstanding: !book.outstanding.is_empty(),
        permission: book.permission,
        preference: book.preference,
        foreground: false,
    });
    if decision.effect != Effect::Reset {
        return false;
    }
    book.pending = None;
    book.settled.clear();
    book.revisions.clear();
    book.seen_read.clear();
    book.generation = Some(generation.to_owned());
    book.cursor = Some(revision);
    book.hold_cursor = true;
    book.need_snapshot = true;
    book.gap = false;
    true
}

fn same_generation(book: &Book, generation: &str) -> bool {
    book.generation.as_deref() == Some(generation)
}

/// A dropped change prefix in the current generation. Outstanding notices stay
/// up; the following snapshot reconciles them without posting.
fn accept_gap(book: &mut Book, revision: u64) {
    book.cursor = Some(revision);
    book.hold_cursor = true;
    book.need_snapshot = true;
    book.gap = true;
}

fn fail_status(http: &NoticeHttp) -> bool {
    match http {
        NoticeHttp::Transport | NoticeHttp::LocalRejected => true,
        NoticeHttp::Answered { status: 500, .. } => true,
        NoticeHttp::Answered { status, .. } if *status != 200 => true,
        NoticeHttp::Answered { .. } => false,
    }
}

async fn run<F: NoticeFeed>(stopped: &CancellationToken, book: &Mutex<Book>, feed: &mut F) {
    loop {
        if stopped.is_cancelled() {
            return;
        }
        let pairing = feed.pairing();
        let pairing_changed = pairing != lock_book(book).pairing;
        if pairing_changed {
            lock_book(book).pending = None;
            close_outstanding(book, feed).await;
            let mut current = lock_book(book);
            current.pending = None;
            clear_scope(&mut current);
            current.support = Support::Unknown;
            current.pairing = pairing.clone();
        }
        {
            let mut current = lock_book(book);
            current.preference = feed.preference();
            current.permission = feed.permission();
            current.foreground = feed.foreground();
        }
        reconcile(book, feed).await;
        if pairing.is_none() {
            if !pause(stopped, feed, UNPAIRED_WAIT).await {
                return;
            }
            if feed.finish_when_idle() {
                return;
            }
            continue;
        }
        let parked = matches!(
            lock_book(book).support,
            Support::Unsupported | Support::ApiOnly
        );
        if parked {
            if !release_unsupported_park(stopped, feed).await {
                return;
            }
            continue;
        }
        let subscribed = lock_book(book).support.subscribed();
        if !subscribed {
            if !probe(stopped, book, feed).await {
                return;
            }
            continue;
        }
        let need_snapshot = {
            let current = lock_book(book);
            current.cursor.is_none() || current.need_snapshot
        };
        if need_snapshot {
            if !snapshot(stopped, book, feed).await {
                return;
            }
            continue;
        }
        if !changes(stopped, book, feed).await {
            return;
        }
    }
}

/// A 5s return only re-reads the pairing. It does not probe.
/// `true` keeps the loop running. `false` means stop.
async fn release_unsupported_park<F: NoticeFeed>(
    stopped: &CancellationToken,
    feed: &mut F,
) -> bool {
    let woke = tokio::select! {
        () = stopped.cancelled() => false,
        () = feed.wait_for_probe() => true,
    };
    woke && !stopped.is_cancelled()
}

async fn probe<F: NoticeFeed>(
    stopped: &CancellationToken,
    book: &Mutex<Book>,
    feed: &mut F,
) -> bool {
    let sent_pairing = lock_book(book).pairing.clone();
    if sent_pairing.is_none() || feed.pairing() != sent_pairing {
        return true;
    }
    let Some(http) = wait_fetch(stopped, feed, sent_pairing.as_deref(), NoticeRead::Probe).await
    else {
        return false;
    };
    if feed.pairing() != sent_pairing {
        lock_book(book).pending = None;
        return true;
    }
    let class = classify_list(&http);
    if class != ListClass::ListV1 {
        let unsupported = {
            let mut current = lock_book(book);
            current.support = support_from_list(class);
            matches!(current.support, Support::Unsupported)
        };
        if !unsupported && !pause(stopped, feed, BACKOFF).await {
            return false;
        }
        return !stopped.is_cancelled();
    }
    let Some(ready) = wait_fetch(stopped, feed, sent_pairing.as_deref(), NoticeRead::Ready).await
    else {
        return false;
    };
    if feed.pairing() != sent_pairing {
        lock_book(book).pending = None;
        return true;
    }
    let (pending_pairing, needs_backoff) = {
        let mut current = lock_book(book);
        if current.pairing != sent_pairing {
            return true;
        }
        current.support = combine(ListClass::ListV1, Some(&ready));
        let pending = if current.support == Support::PageReady && current.pending == sent_pairing {
            current.pending.take()
        } else {
            None
        };
        let needs_backoff = matches!(
            current.support,
            Support::Offline | Support::Locked | Support::Denied | Support::Transient
        );
        (pending, needs_backoff)
    };
    if let Some(expected) = pending_pairing {
        feed.open_path(&expected, HISTORY_PATH).await;
    }
    if needs_backoff && !pause(stopped, feed, BACKOFF).await {
        return false;
    }
    !stopped.is_cancelled()
}

async fn snapshot<F: NoticeFeed>(
    stopped: &CancellationToken,
    book: &Mutex<Book>,
    feed: &mut F,
) -> bool {
    let sent_pairing = lock_book(book).pairing.clone();
    if sent_pairing.is_none() || feed.pairing() != sent_pairing {
        return true;
    }
    let Some(http) = wait_fetch(
        stopped,
        feed,
        sent_pairing.as_deref(),
        NoticeRead::Collection,
    )
    .await
    else {
        return false;
    };
    if feed.pairing() != sent_pairing {
        return true;
    }
    if fail_status(&http) {
        match classify_list(&http) {
            ListClass::Locked => lock_book(book).support = Support::Locked,
            ListClass::Denied => lock_book(book).support = Support::Denied,
            _ => {}
        }
        return pause(stopped, feed, BACKOFF).await;
    }
    let NoticeHttp::Answered { body, .. } = &http else {
        return true;
    };
    let Some(parsed) = parse_collection(body) else {
        return pause(stopped, feed, BACKOFF).await;
    };
    let CollectionDoc {
        generation,
        revision,
        items,
    } = parsed;
    let items = {
        let mut current = lock_book(book);
        if generation_blocked(&current, &generation, false) {
            current.need_snapshot = false;
            current.gap = false;
            None
        } else {
            adopt_generation(&mut current, &generation);
            Some(items)
        }
    };
    if let Some(items) = items {
        let gap = lock_book(book).gap;
        let page_ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
        let items = {
            let current = lock_book(book);
            items
                .into_iter()
                .map(|mut item| {
                    keep_feed_revision(&current, &mut item);
                    item
                })
                .collect::<Vec<_>>()
        };
        if !apply_items(stopped, book, feed, &sent_pairing, &items).await {
            return true;
        }
        if stopped.is_cancelled() {
            return false;
        }
        if gap && !reconcile_gap(stopped, book, feed, &sent_pairing, &page_ids).await {
            return false;
        }
        if feed.pairing() != sent_pairing {
            return true;
        }
        let still_open = {
            let mut current = lock_book(book);
            if current.gap {
                true
            } else {
                take_cursor(&mut current, revision);
                current.need_snapshot = false;
                false
            }
        };
        if still_open {
            return pause(stopped, feed, BACKOFF).await;
        }
    }
    true
}

/// Outstanding ids absent from the first page are read by detail. A failure
/// leaves the gap set so the snapshot runs again. Nothing here posts.
async fn reconcile_gap<F: NoticeFeed>(
    stopped: &CancellationToken,
    book: &Mutex<Book>,
    feed: &mut F,
    sent_pairing: &Option<String>,
    page_ids: &[String],
) -> bool {
    let missing = {
        let current = lock_book(book);
        let mut missing: Vec<String> = current
            .outstanding
            .keys()
            .filter(|id| !page_ids.iter().any(|page_id| page_id == *id))
            .cloned()
            .collect();
        missing.sort();
        missing
    };
    let Some(generation) = lock_book(book).generation.clone() else {
        lock_book(book).gap = false;
        return true;
    };
    for id in missing {
        if feed.pairing() != *sent_pairing {
            return true;
        }
        let Some(http) = wait_fetch(
            stopped,
            feed,
            sent_pairing.as_deref(),
            NoticeRead::Detail(id.clone()),
        )
        .await
        else {
            return false;
        };
        if feed.pairing() != *sent_pairing {
            return true;
        }
        if matches!(http, NoticeHttp::Answered { status: 404, .. }) {
            if !clear_missing(stopped, book, feed, sent_pairing, &id).await {
                return true;
            }
            if stopped.is_cancelled() {
                return false;
            }
            continue;
        }
        let NoticeHttp::Answered { status: 200, body } = &http else {
            return true;
        };
        let Some(mut item) = detail_item(body, &generation) else {
            return true;
        };
        if item.id != id {
            return true;
        }
        item.arrival = Arrival::CatchUp;
        item.alert = false;
        {
            let current = lock_book(book);
            keep_feed_revision(&current, &mut item);
        }
        if !apply_items(stopped, book, feed, sent_pairing, &[item]).await {
            return true;
        }
        if stopped.is_cancelled() {
            return false;
        }
    }
    lock_book(book).gap = false;
    true
}

async fn clear_missing<F: NoticeFeed>(
    stopped: &CancellationToken,
    book: &Mutex<Book>,
    feed: &mut F,
    expected_pairing: &Option<String>,
    id: &str,
) -> bool {
    let item = {
        let current = lock_book(book);
        ItemView {
            id: id.to_owned(),
            title: String::new(),
            body: String::new(),
            state: "withdrawn".into(),
            read: false,
            revision: current.revisions.get(id).copied(),
            alert: false,
            arrival: Arrival::CatchUp,
        }
    };
    apply_items(stopped, book, feed, expected_pairing, &[item]).await
}

async fn changes<F: NoticeFeed>(
    stopped: &CancellationToken,
    book: &Mutex<Book>,
    feed: &mut F,
) -> bool {
    let read = {
        let mut current = lock_book(book);
        let Some(generation) = current.generation.clone() else {
            current.need_snapshot = true;
            return true;
        };
        let Some(since) = current.cursor else {
            current.need_snapshot = true;
            return true;
        };
        NoticeRead::Changes {
            generation,
            since,
            wait: CHANGES_WAIT,
        }
    };
    let sent_pairing = lock_book(book).pairing.clone();
    if sent_pairing.is_none() || feed.pairing() != sent_pairing {
        return true;
    }
    let Some(http) = wait_fetch(stopped, feed, sent_pairing.as_deref(), read).await else {
        return false;
    };
    // The changes document has no pairing field. A body that arrives after
    // the pairing moved belongs to the previous scope.
    if feed.pairing() != sent_pairing {
        return true;
    }
    if fail_status(&http) {
        match classify_list(&http) {
            ListClass::Locked => lock_book(book).support = Support::Locked,
            ListClass::Denied => lock_book(book).support = Support::Denied,
            _ => {}
        }
        return pause(stopped, feed, BACKOFF).await;
    }
    let NoticeHttp::Answered { status: 200, body } = &http else {
        return pause(stopped, feed, BACKOFF).await;
    };
    let Some(parsed) = parse_changes(body) else {
        return pause(stopped, feed, BACKOFF).await;
    };
    enum Next {
        Ignore,
        Gap,
        Reset,
        Apply(Vec<ChangeRow>),
    }
    let next = {
        let mut current = lock_book(book);
        if pairing_blocked(&current, parsed.pairing.as_deref())
            || generation_blocked(&current, &parsed.generation, parsed.reset)
        {
            Next::Ignore
        } else if parsed.reset && same_generation(&current, &parsed.generation) {
            accept_gap(&mut current, parsed.revision);
            Next::Gap
        } else if parsed.reset && accept_reset(&mut current, &parsed.generation, parsed.revision) {
            Next::Reset
        } else {
            adopt_generation(&mut current, &parsed.generation);
            Next::Apply(parsed.items)
        }
    };
    match next {
        Next::Ignore => pause(stopped, feed, BACKOFF).await,
        Next::Gap => true,
        Next::Reset => {
            close_outstanding(book, feed).await;
            true
        }
        Next::Apply(items) => {
            match apply_change_rows(
                stopped,
                book,
                feed,
                &sent_pairing,
                &parsed.generation,
                &items,
            )
            .await
            {
                ChangeApply::Stop => return false,
                ChangeApply::Backoff => return pause(stopped, feed, BACKOFF).await,
                ChangeApply::Stale => return true,
                ChangeApply::Applied => {}
            }
            lock_book(book).cursor = Some(parsed.revision);
            true
        }
    }
}

async fn pause<F: NoticeFeed>(
    stopped: &CancellationToken,
    feed: &mut F,
    duration: Duration,
) -> bool {
    tokio::select! {
        biased;
        () = stopped.cancelled() => false,
        () = feed.idle(duration) => true,
    }
}

enum ChangeApply {
    Applied,
    Backoff,
    Stop,
    Stale,
}

async fn wait_fetch<F: NoticeFeed>(
    stopped: &CancellationToken,
    feed: &mut F,
    pairing: Option<&str>,
    read: NoticeRead,
) -> Option<NoticeHttp> {
    let expected = pairing?;
    tokio::select! {
        () = stopped.cancelled() => None,
        http = feed.fetch(expected, read) => http,
    }
}

/// Returns `false` when the active pairing moved away from `expected_pairing`.
async fn apply_items<F: NoticeFeed>(
    stopped: &CancellationToken,
    book: &Mutex<Book>,
    feed: &mut F,
    expected_pairing: &Option<String>,
    items: &[ItemView],
) -> bool {
    let Some(expected) = expected_pairing.as_deref() else {
        return false;
    };
    for item in items {
        if stopped.is_cancelled() {
            return true;
        }
        if feed.pairing().as_deref() != Some(expected) {
            return false;
        }
        let (decision, handle) = {
            let mut current = lock_book(book);
            if current.pairing.as_deref() != Some(expected) {
                return false;
            }
            current.preference = feed.preference();
            current.permission = feed.permission();
            current.foreground = feed.foreground();
            let decision = decide_item(&current, item);
            let handle = current.outstanding.get(&item.id).copied();
            (decision, handle)
        };
        let show = show_for(feed, expected, item, decision).await;
        if feed.pairing().as_deref() != Some(expected) {
            if let Show::Posted(handle) = show {
                feed.close(handle).await;
            }
            return false;
        }
        if decision.effect == Effect::Clear
            && let Some(handle) = handle
        {
            feed.close(handle).await;
        }
        commit(&mut lock_book(book), item, decision, show);
    }
    true
}

async fn show_for<F: NoticeFeed>(
    feed: &mut F,
    expected_pairing: &str,
    item: &ItemView,
    decision: Decision,
) -> Show {
    if !matches!(decision.effect, Effect::Local | Effect::Sealed) {
        return Show::None;
    }
    if item.title.is_empty() {
        return Show::Refused;
    }
    match feed
        .show(expected_pairing, &item.id, &item.title, &item.body)
        .await
    {
        Ok(handle) => Show::Posted(handle),
        Err(()) => Show::Refused,
    }
}

async fn apply_change_rows<F: NoticeFeed>(
    stopped: &CancellationToken,
    book: &Mutex<Book>,
    feed: &mut F,
    sent_pairing: &Option<String>,
    generation: &str,
    rows: &[ChangeRow],
) -> ChangeApply {
    let mut items = Vec::new();
    for row in rows {
        if stopped.is_cancelled() {
            return ChangeApply::Stop;
        }
        if feed.pairing() != *sent_pairing {
            return ChangeApply::Stale;
        }
        if row.op == "cancel" {
            items.push(cancel_item(row));
            continue;
        }
        if row.op != "upsert" {
            continue;
        }
        let Some(http) = wait_fetch(
            stopped,
            feed,
            sent_pairing.as_deref(),
            NoticeRead::Detail(row.id.clone()),
        )
        .await
        else {
            return ChangeApply::Stop;
        };
        if feed.pairing() != *sent_pairing {
            return ChangeApply::Stale;
        }
        if fail_status(&http) {
            return ChangeApply::Backoff;
        }
        let NoticeHttp::Answered { status: 200, body } = &http else {
            return ChangeApply::Backoff;
        };
        let Some(mut item) = detail_item(body, generation) else {
            return ChangeApply::Backoff;
        };
        if item.id != row.id {
            return ChangeApply::Backoff;
        }
        item.alert = row.alert;
        item.arrival = Arrival::Live;
        // The change row orders the notice. The item revision is its content,
        // and the envelope revision is the collection head.
        item.revision = Some(row.revision);
        items.push(item);
    }
    if stopped.is_cancelled() {
        return ChangeApply::Stop;
    }
    if feed.pairing() != *sent_pairing {
        return ChangeApply::Stale;
    }
    if !apply_items(stopped, book, feed, sent_pairing, &items).await {
        return ChangeApply::Stale;
    }
    if stopped.is_cancelled() {
        return ChangeApply::Stop;
    }
    if feed.pairing() != *sent_pairing {
        return ChangeApply::Stale;
    }
    ChangeApply::Applied
}

fn cancel_item(row: &ChangeRow) -> ItemView {
    ItemView {
        id: row.id.clone(),
        title: String::new(),
        body: String::new(),
        state: "withdrawn".into(),
        read: false,
        revision: Some(row.revision),
        alert: false,
        arrival: Arrival::Live,
    }
}

struct CollectionDoc {
    generation: String,
    revision: u64,
    items: Vec<ItemView>,
}

struct ChangesDoc {
    generation: String,
    revision: u64,
    reset: bool,
    pairing: Option<String>,
    items: Vec<ChangeRow>,
}

struct ChangeRow {
    id: String,
    revision: u64,
    op: String,
    alert: bool,
}

fn parse_collection(body: &[u8]) -> Option<CollectionDoc> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let generation = value.get("generation")?.as_str()?.to_owned();
    let revision = value.get("revision")?.as_u64()?;
    let items = value
        .get("items")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| parse_item(item, Arrival::CatchUp))
                .collect()
        })
        .unwrap_or_default();
    Some(CollectionDoc {
        generation,
        revision,
        items,
    })
}

fn parse_changes(body: &[u8]) -> Option<ChangesDoc> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let generation = value.get("generation")?.as_str()?.to_owned();
    let revision = value.get("revision")?.as_u64()?;
    let reset = value
        .get("reset")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let pairing = value
        .get("pairing")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let items = value
        .get("items")
        .and_then(serde_json::Value::as_array)
        .map(|items| items.iter().filter_map(parse_change_row).collect())
        .unwrap_or_default();
    Some(ChangesDoc {
        generation,
        revision,
        reset,
        pairing,
        items,
    })
}

fn parse_change_row(value: &serde_json::Value) -> Option<ChangeRow> {
    Some(ChangeRow {
        id: value.get("id")?.as_str()?.to_owned(),
        revision: value.get("revision")?.as_u64()?,
        op: value.get("op")?.as_str()?.to_owned(),
        alert: value
            .get("alert")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
    })
}

/// A detail is version 1 only when the envelope names that version, the same
/// generation, and an `item` object. A bare item is not a detail.
fn detail_item(body: &[u8], generation: &str) -> Option<ItemView> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    if value
        .get("protocol_version")
        .and_then(serde_json::Value::as_u64)
        != Some(1)
    {
        return None;
    }
    if value.get("generation").and_then(serde_json::Value::as_str) != Some(generation) {
        return None;
    }
    let item = value.get("item").filter(|item| item.is_object())?;
    parse_item(item, Arrival::Live)
}

fn parse_item(value: &serde_json::Value, arrival: Arrival) -> Option<ItemView> {
    Some(ItemView {
        id: value.get("id")?.as_str()?.to_owned(),
        title: value
            .get("title")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned(),
        body: value
            .get("body")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned(),
        state: value.get("state")?.as_str()?.to_owned(),
        read: value
            .get("read")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        revision: value.get("revision").and_then(serde_json::Value::as_u64),
        alert: value
            .get("alert")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        arrival,
    })
}

struct Hub {
    upload: Arc<UploadClient>,
    open_journal: OpenJournalAccess,
    book: Mutex<Book>,
    probe_wake: Arc<tokio::sync::Notify>,
}

static HUB: Mutex<Option<Arc<Hub>>> = Mutex::new(None);

fn install_hub(hub: Arc<Hub>) {
    if let Ok(mut slot) = HUB.lock() {
        *slot = Some(hub);
    }
}

fn clear_hub(hub: &Arc<Hub>) {
    let Ok(mut slot) = HUB.lock() else {
        return;
    };
    if slot
        .as_ref()
        .is_some_and(|current| Arc::ptr_eq(current, hub))
    {
        *slot = None;
    }
}

/// Subscriber for the capture run. No GTK type. The task ends when `stopped` is set.
pub(crate) async fn attach(
    stopped: CancellationToken,
    upload: Arc<UploadClient>,
    open_journal: OpenJournalAccess,
) {
    let probe_wake = Arc::new(tokio::sync::Notify::new());
    let hub = Arc::new(Hub {
        upload: Arc::clone(&upload),
        open_journal: open_journal.clone(),
        book: Mutex::new(Book::default()),
        probe_wake: Arc::clone(&probe_wake),
    });
    install_hub(Arc::clone(&hub));
    let mut feed = LiveFeed::new(upload, open_journal, probe_wake);
    run(&stopped, &hub.book, &mut feed).await;
    clear_hub(&hub);
}

async fn click_with<P, S, F, Fut, O, OFut>(
    book: &Mutex<Book>,
    probe_wake: &tokio::sync::Notify,
    mut pairing: P,
    mut snapshot: S,
    mut fetch: F,
    mut open: O,
) -> String
where
    P: FnMut() -> Option<String>,
    S: FnMut() -> Option<OpenJournalCapability>,
    F: FnMut(NoticeRead) -> Fut,
    Fut: std::future::Future<Output = NoticeHttp>,
    O: FnMut(Option<OpenJournalCapability>, &'static str, String) -> OFut,
    OFut: std::future::Future<Output = Result<(), ()>>,
{
    // Snapshot the journal opener before reading upload pairing so a concurrent
    // install_journal -> arm(&upload) swap cannot pair an old token with a new opener.
    let initial_opener = snapshot();
    let initial_pairing = pairing();
    let cached = {
        let mut current = lock_book(book);
        plan_cached_click(&mut current, &initial_pairing, initial_opener)
    };
    let plan = match cached {
        Some(plan) => plan,
        None => {
            let sent_pairing = initial_pairing;
            if sent_pairing.is_none() {
                return click_json(&ClickAnswer::Copy(COPY_OFFLINE));
            }
            let probe = fetch(NoticeRead::Probe).await;
            let ready = if classify_list(&probe) == ListClass::ListV1 {
                Some(fetch(NoticeRead::Ready).await)
            } else {
                None
            };
            let opener = snapshot();
            let now_pairing = pairing();
            let (answer, wake) = {
                let mut current = lock_book(book);
                click_fetched(
                    &mut current,
                    &sent_pairing,
                    &now_pairing,
                    &probe,
                    ready.as_ref(),
                )
            };
            match answer {
                ClickAnswer::Opened(path) => match now_pairing {
                    Some(pairing) => ClickPlan::Open {
                        path,
                        pairing,
                        opener,
                        wake,
                    },
                    None => ClickPlan::Copy {
                        copy: COPY_OFFLINE,
                        wake: false,
                    },
                },
                ClickAnswer::Copy(copy) => ClickPlan::Copy { copy, wake },
            }
        }
    };
    match plan {
        ClickPlan::Copy { copy, wake } => {
            if wake {
                probe_wake.notify_one();
            }
            click_json(&ClickAnswer::Copy(copy))
        }
        ClickPlan::Open {
            path,
            pairing,
            opener,
            wake,
        } => {
            if wake {
                probe_wake.notify_one();
            }
            match open(opener, path, pairing).await {
                Ok(()) => click_json(&ClickAnswer::Opened(path)),
                Err(()) => click_json(&ClickAnswer::Copy(COPY_OFFLINE)),
            }
        }
    }
}

/// History click from the settings window. The owner sees a path or a catalog id.
pub(crate) async fn click() -> String {
    let hub = HUB.lock().ok().and_then(|slot| slot.clone());
    let Some(hub) = hub else {
        return click_json(&ClickAnswer::Copy(COPY_OFFLINE));
    };
    let upload_for_pair = Arc::clone(&hub.upload);
    let open_for_snap = hub.open_journal.clone();
    let open_for_check = hub.open_journal.clone();
    let upload_for_fetch = Arc::clone(&hub.upload);
    click_with(
        &hub.book,
        &hub.probe_wake,
        move || {
            upload_for_pair
                .capability()
                .map(|capability| capability.pairing_token())
        },
        move || open_for_snap.snapshot().ok(),
        move |read| {
            let upload = Arc::clone(&upload_for_fetch);
            async move { fetch_notice(&upload, read, None).await }
        },
        move |opener, path, expected_pairing| {
            let access = open_for_check.clone();
            async move { open_path_blocking_for(&expected_pairing, opener, access, path).await }
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::AtomicU64;

    async fn drive_book(stopped: &CancellationToken, book: Book, drive: &mut Drive) -> Book {
        let book = Mutex::new(book);
        run(stopped, &book, drive).await;
        book.into_inner().unwrap_or_else(|error| error.into_inner())
    }

    const ID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    struct Drive {
        pairing: Arc<Mutex<Option<String>>>,
        preference: bool,
        permission: bool,
        foreground: bool,
        replies: VecDeque<NoticeHttp>,
        reads: Vec<NoticeRead>,
        shown: Vec<(String, String)>,
        attempted: Vec<String>,
        closed: Vec<u64>,
        opened: Vec<String>,
        sleeps: Vec<Duration>,
        stamps: Vec<u64>,
        now: u64,
        fail_ids: HashSet<String>,
        park: bool,
        park_detail: bool,
        entered: Arc<AtomicBool>,
        dropped: Arc<AtomicBool>,
        release: Arc<tokio::sync::Notify>,
        wake: Arc<tokio::sync::Notify>,
        waiting: Arc<AtomicBool>,
        probes: Arc<AtomicU64>,
        samples: u8,
        finish_idle: bool,
        next_handle: u64,
        preference_off_on_changes: bool,
        pairing_after_changes: Option<String>,
        pairing_after_detail: Option<String>,
        pairing_after_collection: Option<String>,
        pairing_after_probe: Option<String>,
        pairing_after_show: Option<String>,
    }

    impl Drive {
        fn new(replies: Vec<NoticeHttp>) -> Self {
            Self {
                pairing: Arc::new(Mutex::new(Some("pair".into()))),
                preference: true,
                permission: true,
                foreground: false,
                replies: VecDeque::from(replies),
                reads: Vec::new(),
                shown: Vec::new(),
                attempted: Vec::new(),
                closed: Vec::new(),
                opened: Vec::new(),
                sleeps: Vec::new(),
                stamps: Vec::new(),
                now: 0,
                fail_ids: HashSet::new(),
                park: false,
                park_detail: false,
                entered: Arc::new(AtomicBool::new(false)),
                dropped: Arc::new(AtomicBool::new(false)),
                release: Arc::new(tokio::sync::Notify::new()),
                wake: Arc::new(tokio::sync::Notify::new()),
                waiting: Arc::new(AtomicBool::new(false)),
                probes: Arc::new(AtomicU64::new(0)),
                samples: 0,
                finish_idle: false,
                next_handle: 0,
                preference_off_on_changes: false,
                pairing_after_changes: None,
                pairing_after_detail: None,
                pairing_after_collection: None,
                pairing_after_probe: None,
                pairing_after_show: None,
            }
        }
    }

    struct ParkGuard(Arc<AtomicBool>);

    impl Drop for ParkGuard {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }

    impl NoticeFeed for Drive {
        fn pairing(&self) -> Option<String> {
            self.pairing
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone()
        }
        fn preference(&self) -> bool {
            self.preference
        }
        fn permission(&self) -> bool {
            self.permission
        }
        fn foreground(&self) -> bool {
            self.foreground
        }
        fn finish_when_idle(&self) -> bool {
            self.finish_idle
        }
        async fn fetch(&mut self, expected: &str, read: NoticeRead) -> Option<NoticeHttp> {
            assert_eq!(self.pairing().as_deref(), Some(expected));
            if self.preference_off_on_changes && matches!(read, NoticeRead::Changes { .. }) {
                self.preference = false;
            }
            if matches!(read, NoticeRead::Changes { .. })
                && let Some(next) = self.pairing_after_changes.take()
            {
                *self
                    .pairing
                    .lock()
                    .unwrap_or_else(|error| error.into_inner()) = Some(next);
            }
            if matches!(read, NoticeRead::Detail(_))
                && let Some(next) = self.pairing_after_detail.take()
            {
                *self
                    .pairing
                    .lock()
                    .unwrap_or_else(|error| error.into_inner()) = Some(next);
            }
            if matches!(read, NoticeRead::Collection)
                && let Some(next) = self.pairing_after_collection.take()
            {
                *self
                    .pairing
                    .lock()
                    .unwrap_or_else(|error| error.into_inner()) = Some(next);
            }
            if matches!(read, NoticeRead::Probe)
                && let Some(next) = self.pairing_after_probe.take()
            {
                *self
                    .pairing
                    .lock()
                    .unwrap_or_else(|error| error.into_inner()) = Some(next);
            }
            self.reads.push(read.clone());
            if matches!(read, NoticeRead::Probe) {
                self.probes.fetch_add(1, Ordering::Release);
            }
            self.stamps.push(self.now);
            if (self.park && matches!(read, NoticeRead::Changes { .. }))
                || (self.park_detail && matches!(read, NoticeRead::Detail(_)))
            {
                self.entered.store(true, Ordering::Release);
                let guard = ParkGuard(Arc::clone(&self.dropped));
                self.release.notified().await;
                drop(guard);
            }
            self.replies.pop_front()
        }
        async fn show(
            &mut self,
            expected_pairing: &str,
            id: &str,
            title: &str,
            body: &str,
        ) -> Result<u64, ()> {
            self.attempted.push(id.to_owned());
            if self.pairing().as_deref() != Some(expected_pairing) {
                return Err(());
            }
            if let Some(next) = self.pairing_after_show.take() {
                *self
                    .pairing
                    .lock()
                    .unwrap_or_else(|error| error.into_inner()) = Some(next);
                return Err(());
            }
            if self.fail_ids.remove(id) {
                return Err(());
            }
            self.shown.push((title.to_owned(), body.to_owned()));
            self.next_handle += 1;
            Ok(self.next_handle)
        }
        async fn close(&mut self, handle: u64) {
            self.closed.push(handle);
        }
        async fn open_path(&mut self, expected_pairing: &str, path: &str) {
            if self.pairing().as_deref() == Some(expected_pairing) {
                self.opened.push(path.to_owned());
            }
        }
        async fn idle(&mut self, duration: Duration) {
            self.sleeps.push(duration);
            self.now += u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
        }
        async fn wait_for_probe(&mut self) {
            self.samples += 1;
            // The first return is the 5s pairing sample. It is not a click.
            if self.samples == 1 {
                self.sleeps.push(UNPAIRED_WAIT);
                return;
            }
            self.waiting.store(true, Ordering::Release);
            self.wake.notified().await;
        }
    }

    fn answered(status: u16, body: &str) -> NoticeHttp {
        NoticeHttp::Answered {
            status,
            body: body.as_bytes().to_vec(),
        }
    }

    fn list_v1() -> NoticeHttp {
        answered(
            200,
            r#"{"protocol_version":1,"revision":1,"items":[{"id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","revision":99}]}"#,
        )
    }

    fn ready_v1() -> NoticeHttp {
        answered(200, r#"{"protocol_version":1}"#)
    }

    fn collection(revision: u64, items: &str) -> NoticeHttp {
        answered(
            200,
            &format!(
                r#"{{"protocol_version":1,"generation":"g1","revision":{revision},"items":[{items}]}}"#
            ),
        )
    }

    fn item_json(id: &str, revision: u64, state: &str, read: bool, alert: bool) -> String {
        format!(
            r#"{{"id":"{id}","title":"Hello","body":"There","target":"/app/other","state":"{state}","read":{read},"revision":{revision},"alert":{alert}}}"#
        )
    }

    fn changes(revision: u64, reset: bool, items: &str) -> NoticeHttp {
        answered(
            200,
            &format!(
                r#"{{"generation":"g1","revision":{revision},"reset":{reset},"items":[{items}]}}"#
            ),
        )
    }

    fn upsert(id: &str, revision: u64, alert: bool) -> String {
        format!(r#"{{"id":"{id}","revision":{revision},"op":"upsert","alert":{alert}}}"#)
    }

    fn detail(id: &str, revision: u64, state: &str, read: bool) -> NoticeHttp {
        detail_envelope(id, Some(revision), revision, state, read, "g1")
    }

    fn cancel(id: &str, revision: u64) -> String {
        format!(r#"{{"id":"{id}","revision":{revision},"op":"cancel","alert":false}}"#)
    }

    fn detail_envelope(
        id: &str,
        item_revision: Option<u64>,
        envelope_revision: u64,
        state: &str,
        read: bool,
        generation: &str,
    ) -> NoticeHttp {
        let item_revision = item_revision
            .map(|revision| format!(r#","revision":{revision}"#))
            .unwrap_or_default();
        answered(
            200,
            &format!(
                r#"{{"protocol_version":1,"item":{{"id":"{id}","title":"Hello","body":"There","state":"{state}","read":{read}{item_revision}}},"generation":"{generation}","revision":{envelope_revision}}}"#
            ),
        )
    }

    fn book_ready() -> Book {
        Book {
            pairing: Some("pair".into()),
            preference: true,
            permission: true,
            foreground: false,
            support: Support::PageReady,
            generation: Some("g1".into()),
            cursor: Some(10),
            ..Book::default()
        }
    }

    #[test]
    fn history_paths_match_the_two_admitted_shapes() {
        let id = "0123456789abcdef0123456789abcdef";
        assert!(valid_notice_history_path(HISTORY_PATH));
        assert!(valid_notice_history_path(&format!(
            "/app/notifications/{id}"
        )));
        assert!(!valid_notice_history_path("/app/notifications"));
        assert!(!valid_notice_history_path("/app/notifications/ready.json"));
        assert!(!valid_notice_history_path("/app/notifications/abc"));
        assert!(!valid_notice_history_path(&format!(
            "/app/notifications/{id}aa"
        )));
        assert!(!valid_notice_history_path(
            "/app/notifications/0123456789ABCDEF0123456789ABCDEF"
        ));
        assert!(!valid_notice_history_path("/app/notifications/?x=1"));
        assert!(!valid_notice_history_path(&format!(
            "/app/notifications/{id}?x=1"
        )));
        assert!(!valid_notice_history_path("/app/notifications/#x"));
        assert!(!valid_notice_history_path("/app/notifications/../settings"));
    }

    #[test]
    fn rows_stay_in_front_of_the_cursor_switch() {
        assert_eq!(
            settings_rows_before_cursor(),
            [NOTICE_HISTORY_ROW, NOTICE_ALERTS_ROW]
        );
        let deck = include_str!("../../solstone-linux-window/src/deck.rs");
        let ui = include_str!("../../solstone-linux-window/src/ui.rs");
        assert_eq!(ui.matches("set_journal_notice_alerts").count(), 0);
        assert_eq!(deck.matches("set_journal_notice_alerts").count(), 1);
        let history = deck
            .find("set_widget_name(NOTICE_HISTORY_ROW)")
            .expect("history row");
        let alerts = deck
            .find("set_widget_name(NOTICE_ALERTS_ROW)")
            .expect("alerts row");
        let cursor = deck.find("settings_cursor()").expect("cursor row");
        assert!(history < alerts && alerts < cursor);
        let computer_start = deck.find("fn computer_page()").expect("computer_page");
        let updates_start = deck.find("fn updates_page()").expect("updates_page");
        assert!(deck[computer_start..updates_start].contains("ScrolledWindow::new()"));
        assert!(deck.find("notice_section()").expect("section") < history);
        assert!(deck.find("notice_history_body()").expect("body") < history);
        assert!(deck.contains("notice_history().await"));
        assert!(deck.contains("notice_click_line"));
        assert!(deck.contains("expect_owner"));
        let writer = deck.find("alert_switch_after_write").expect("switch state");
        let handler = &deck[writer..writer + 900];
        assert!(handler.contains("set_active"));
        assert!(handler.contains("rendering.set(true)"));
        assert!(handler.contains("Propagation::Stop"));
        assert!(handler.contains("settings_save_unavailable"));
        let failed = alert_switch_after_write(false, true, false);
        assert!(!failed.active);
        assert!(failed.show_off_label);
        assert!(failed.save_failed);
        let stayed_on = alert_switch_after_write(true, false, false);
        assert!(stayed_on.active);
        assert!(!stayed_on.show_off_label);
        let written = alert_switch_after_write(false, true, true);
        assert!(written.active);
        assert!(!written.show_off_label);
        assert!(!written.save_failed);
        let off = notice_card_lines(false, notice_desk(true, true));
        assert!(off.show_off);
        assert!(!off.show_on && !off.show_portal && !off.show_unavailable && !off.show_headless);
        let on = notice_card_lines(true, notice_desk(true, true));
        assert!(on.show_on && on.show_portal);
        assert!(!on.show_off && !on.show_unavailable && !on.show_headless);
        let missing_on = notice_card_lines(true, notice_desk(true, false));
        assert!(missing_on.show_unavailable);
        assert!(
            !missing_on.show_on
                && !missing_on.show_off
                && !missing_on.show_portal
                && !missing_on.show_headless
        );
        let missing_off = notice_card_lines(false, notice_desk(true, false));
        assert!(missing_off.show_unavailable);
        assert!(
            !missing_off.show_on
                && !missing_off.show_off
                && !missing_off.show_portal
                && !missing_off.show_headless
        );
        let headless = notice_card_lines(true, notice_desk(false, false));
        assert!(headless.show_headless);
        assert!(
            !headless.show_on
                && !headless.show_off
                && !headless.show_portal
                && !headless.show_unavailable
        );
    }

    #[test]
    fn present_notice_posts_without_reading_the_display() {
        let src = include_str!("notices.rs");
        let start = src.find("async fn present_notice").expect("presenter");
        let end = src[start..]
            .find("\nfn ")
            .map(|index| start + index)
            .unwrap_or(src.len());
        let body = &src[start..end];
        assert!(body.contains("show_async"));
        assert!(!body.contains("DISPLAY"));
        assert!(!body.contains("WAYLAND_DISPLAY"));
        let title = "Tom & Jerry";
        let raw = r#"<a href="https://example">go</a>"#;
        let mut note = notify_rust::Notification::new();
        note.summary(title);
        note.body(&notice_text(raw));
        assert_eq!(note.summary, "Tom & Jerry");
        assert!(!note.summary.contains("&amp;"));
        assert_eq!(note.body, "&lt;a href=\"https://example\"&gt;go&lt;/a&gt;");
        assert!(!note.body.contains("<a"));
        assert!(body.contains(".summary(title)"));
        assert!(body.contains("notice_text(body)"));
        let fetch = src.find("async fn fetch_notice").expect("fetch");
        let fetch_end = src[fetch..]
            .find("\nasync fn ")
            .map(|index| fetch + index)
            .unwrap_or(src.len());
        let fetch_body = &src[fetch..fetch_end];
        assert!(fetch_body.contains("notice_get"));
        assert!(!fetch_body.contains("POST"));
        assert!(!fetch_body.contains("DELETE"));
    }

    #[test]
    fn list_and_ready_classification_follow_the_status_order() {
        assert_eq!(classify_list(&NoticeHttp::Transport), ListClass::Offline);
        assert_eq!(
            classify_list(&NoticeHttp::LocalRejected),
            ListClass::Transient
        );
        assert_eq!(classify_list(&answered(423, "")), ListClass::Locked);
        assert_eq!(
            classify_list(&answered(403, r#"{"reason_code":"locked"}"#)),
            ListClass::Locked
        );
        assert_eq!(classify_list(&answered(401, "")), ListClass::Denied);
        assert_eq!(classify_list(&answered(403, "")), ListClass::Denied);
        assert_eq!(classify_list(&answered(404, "")), ListClass::Unsupported);
        assert_eq!(classify_list(&answered(501, "")), ListClass::Unsupported);
        assert_eq!(classify_list(&answered(500, "")), ListClass::Transient);
        assert_eq!(classify_list(&answered(200, "[]")), ListClass::Transient);
        assert_eq!(
            classify_list(&answered(200, r#"{"protocol_version":1}"#)),
            ListClass::ListV1
        );
        assert_eq!(
            classify_list(&answered(200, r#"{"protocol_version":1.0}"#)),
            ListClass::Unsupported
        );
        assert_eq!(
            classify_list(&answered(200, r#"{"protocol_version":"1"}"#)),
            ListClass::Unsupported
        );
        assert_eq!(
            classify_list(&answered(200, r#"{"protocol_version":2}"#)),
            ListClass::Unsupported
        );
        assert_eq!(classify_list(&answered(200, "{}")), ListClass::Transient);
        let ready = answered(200, r#"{"protocol_version":1}"#);
        assert_eq!(combine(ListClass::ListV1, Some(&ready)), Support::PageReady);
        assert_eq!(
            combine(ListClass::ListV1, Some(&answered(404, ""))),
            Support::ApiOnly
        );
        assert_eq!(
            combine(ListClass::ListV1, Some(&answered(501, ""))),
            Support::ApiOnly
        );
        assert_eq!(
            combine(
                ListClass::ListV1,
                Some(&answered(200, r#"{"protocol_version":2}"#))
            ),
            Support::ApiOnly
        );
        assert_eq!(
            combine(ListClass::ListV1, Some(&NoticeHttp::Transport)),
            Support::Offline
        );
        assert_eq!(
            combine(ListClass::ListV1, Some(&NoticeHttp::LocalRejected)),
            Support::Transient
        );
        assert_eq!(
            combine(ListClass::ListV1, Some(&answered(423, ""))),
            Support::Locked
        );
        assert_eq!(
            combine(
                ListClass::ListV1,
                Some(&answered(403, r#"{"reason_code":"locked"}"#))
            ),
            Support::Locked
        );
        assert_eq!(
            combine(ListClass::ListV1, Some(&answered(401, ""))),
            Support::Denied
        );
        assert_eq!(
            combine(ListClass::ListV1, Some(&answered(403, ""))),
            Support::Denied
        );
        assert_eq!(
            combine(ListClass::ListV1, Some(&answered(500, ""))),
            Support::Transient
        );
        assert_eq!(combine(ListClass::Locked, Some(&ready)), Support::Locked);
        assert_eq!(combine(ListClass::Denied, Some(&ready)), Support::Denied);
        assert_eq!(combine(ListClass::Offline, Some(&ready)), Support::Offline);
        let refused = crate::private_link::notice_status_for_classify(502, true);
        assert_eq!(
            classify_list(&NoticeHttp::Answered {
                status: refused,
                body: Vec::new(),
            }),
            ListClass::Denied
        );
        assert_eq!(
            classify_list(&NoticeHttp::Answered {
                status: refused,
                body: br#"{"reason_code":"locked"}"#.to_vec(),
            }),
            ListClass::Locked
        );
        assert_eq!(
            classify_list(&NoticeHttp::Answered {
                status: crate::private_link::notice_status_for_classify(502, false),
                body: Vec::new(),
            }),
            ListClass::Transient
        );
        let link = include_str!("private_link.rs");
        let finish = link.find("async fn finish_notice").expect("finish");
        let finish_end = link[finish..]
            .find("async fn send_optional")
            .map(|index| finish + index)
            .expect("send");
        let finish_body = &link[finish..finish_end];
        assert!(finish_body.contains("refused_gateway"));
        assert!(finish_body.contains("notice_status_for_classify"));
    }

    #[test]
    fn clicks_open_only_a_ready_history_and_store_one_pending() {
        let mut book = book_ready();
        let ready = ready_v1();
        let list = list_v1();

        book.support = Support::ApiOnly;
        book.pending = Some("pair".into());
        assert_eq!(
            click_book(&mut book, &list, Some(&ready)),
            (ClickAnswer::Opened(HISTORY_PATH), true)
        );
        assert_eq!(book.support, Support::PageReady);
        assert!(book.pending.is_none());

        book.support = Support::ApiOnly;
        assert_eq!(
            click_book(&mut book, &list, Some(&answered(404, ""))),
            (ClickAnswer::Copy(COPY_API_ONLY), false)
        );
        assert!(book.pending.is_none());

        book.support = Support::Unsupported;
        assert_eq!(
            click_book(&mut book, &answered(404, ""), None),
            (ClickAnswer::Copy(COPY_UNSUPPORTED), false)
        );
        assert!(book.pending.is_none());

        // Leaving a parked state for Offline wakes the parked loop once; staying Offline does not.
        assert_eq!(
            click_book(&mut book, &NoticeHttp::Transport, None),
            (ClickAnswer::Copy(COPY_OFFLINE), true)
        );
        assert_eq!(book.pending.as_deref(), Some("pair"));
        assert_eq!(
            click_book(&mut book, &NoticeHttp::Transport, None),
            (ClickAnswer::Copy(COPY_OFFLINE), false)
        );
        assert_eq!(book.pending.as_deref(), Some("pair"));

        book.support = Support::Unknown;
        book.pending = None;
        let probe = answered(500, "");
        assert_eq!(
            click_book(&mut book, &probe, None),
            (ClickAnswer::Copy(COPY_OFFLINE), false)
        );
        assert_ne!(classify_list(&probe), ListClass::ListV1);
        assert_ne!(book.support, Support::Unsupported);
        assert_eq!(book.pending.as_deref(), Some("pair"));

        book.pending = None;
        assert_eq!(
            click_book(&mut book, &answered(423, ""), None),
            (ClickAnswer::Copy(COPY_LOCKED), false)
        );
        assert_eq!(book.pending.as_deref(), Some("pair"));
        book.pending = None;
        assert_eq!(
            click_book(&mut book, &answered(403, ""), None),
            (ClickAnswer::Copy(COPY_DENIED), false)
        );
        assert_eq!(book.pending.as_deref(), Some("pair"));
    }

    #[test]
    fn an_api_only_journal_does_not_decide_an_alert() {
        let mut book = book_ready();
        book.support = Support::ApiOnly;
        let item = parse_item(
            &serde_json::from_str(&item_json(ID, 8, "event", false, true)).unwrap(),
            Arrival::Live,
        )
        .unwrap();
        let decision = decide_item(&book, &item);
        assert_eq!(decision.effect, Effect::Ignore);
        assert!(!decision.accept);
        assert!(!decision.remember);
        book.support = Support::PageReady;
        let decision = decide_item(&book, &item);
        assert_eq!(decision.effect, Effect::Local);
    }

    #[test]
    fn catch_up_stores_the_revision_and_a_later_live_posts_once() {
        let mut book = book_ready();
        let snapshot = parse_item(
            &serde_json::from_str(&item_json(ID, 4, "active", false, true)).unwrap(),
            Arrival::CatchUp,
        )
        .unwrap();
        let decision = decide_item(&book, &snapshot);
        assert_eq!(decision.effect, Effect::Ignore);
        assert!(decision.accept);
        assert!(!decision.remember);
        commit(&mut book, &snapshot, decision, Show::None);
        assert!(!book.settled.contains(ID));
        assert_eq!(book.revisions.get(ID), Some(&4));
        assert!(book.outstanding.is_empty());

        let same = ItemView {
            arrival: Arrival::Live,
            ..snapshot.clone()
        };
        let decision = decide_item(&book, &same);
        commit(&mut book, &same, decision, Show::None);
        assert!(book.outstanding.is_empty());

        let newer = ItemView {
            revision: Some(5),
            ..same
        };
        let decision = decide_item(&book, &newer);
        assert_eq!(decision.effect, Effect::Local);
        commit(&mut book, &newer, decision, Show::Posted(7));
        assert_eq!(book.outstanding.get(ID), Some(&7));
        assert!(book.settled.contains(ID));
    }

    #[test]
    fn a_read_snapshot_settles_and_a_later_unread_does_not_post() {
        let mut book = book_ready();
        let read = parse_item(
            &serde_json::from_str(&item_json(ID, 4, "active", true, true)).unwrap(),
            Arrival::CatchUp,
        )
        .unwrap();
        let decision = decide_item(&book, &read);
        assert!(decision.remember);
        commit(&mut book, &read, decision, Show::None);
        assert!(book.settled.contains(ID));
        assert!(book.seen_read.contains(ID));

        let unread = ItemView {
            read: false,
            revision: Some(5),
            arrival: Arrival::Live,
            ..read
        };
        let decision = decide_item(&book, &unread);
        assert_ne!(decision.effect, Effect::Local);
        commit(&mut book, &unread, decision, Show::None);
        assert!(book.outstanding.is_empty());
        assert!(book.settled.contains(ID));
    }

    #[tokio::test]
    async fn preference_off_closes_only_the_handle_this_subscriber_posted() {
        let mut book = book_ready();
        book.outstanding.insert(ID.into(), 3);
        book.preference = false;
        let book = Mutex::new(book);
        let mut drive = Drive::new(vec![]);
        reconcile(&book, &mut drive).await;
        assert_eq!(drive.closed, vec![3]);
        let current = book.lock().unwrap_or_else(|error| error.into_inner());
        assert!(current.outstanding.is_empty());
        assert!(!current.settled.contains(ID));
    }

    #[test]
    fn permission_off_clears_an_outstanding_handle_without_settling() {
        let mut book = book_ready();
        book.permission = false;
        book.outstanding.insert(ID.into(), 3);
        let item = reconcile_item(ID.into(), false);
        let decision = decide_item(&book, &item);
        assert_eq!(decision.effect, Effect::Clear);
        assert!(!decision.remember);
        commit(&mut book, &item, decision, Show::None);
        assert!(book.outstanding.is_empty());
        assert!(!book.settled.contains(ID));
    }

    #[test]
    fn remembered_false_does_not_clear_a_settled_mark() {
        let mut book = book_ready();
        book.settled.insert(ID.into());
        let item = parse_item(
            &serde_json::from_str(&item_json(ID, 4, "active", false, true)).unwrap(),
            Arrival::Live,
        )
        .unwrap();
        book.revisions.insert(ID.into(), 4);
        let decision = decide_item(&book, &item);
        assert!(!decision.remember);
        commit(&mut book, &item, decision, Show::None);
        assert!(book.settled.contains(ID));
    }

    #[test]
    fn foreground_posts_nothing_and_writes_no_view() {
        let mut book = book_ready();
        book.foreground = true;
        let item = parse_item(
            &serde_json::from_str(&item_json(ID, 8, "event", false, true)).unwrap(),
            Arrival::Live,
        )
        .unwrap();
        let decision = decide_item(&book, &item);
        assert_eq!(decision.effect, Effect::Inline);
        commit(&mut book, &item, decision, Show::None);
        assert!(book.outstanding.is_empty());
    }

    #[test]
    fn activating_uses_the_notice_id_and_not_the_item_target() {
        let raw = item_json(ID, 1, "active", false, true);
        let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let item = parse_item(&value, Arrival::Live).unwrap();
        let path = activate_path(&item.id).unwrap();
        assert_eq!(path, format!("/app/notifications/{ID}"));
        assert_ne!(path, value["target"].as_str().unwrap());
    }

    #[test]
    fn a_late_activation_does_not_open_another_journal() {
        let (keep_origin, origin) = crate::private_link::open_journal_fixture("http://origin.test");
        let (keep_other, other) = crate::private_link::open_journal_fixture("http://other.test");
        let path = activation_target(Some(&origin), Some(&origin), true, ID).unwrap();
        assert_eq!(path, format!("/app/notifications/{ID}"));
        assert_ne!(path, "/app/other");
        assert!(activation_target(Some(&origin), Some(&other), true, ID).is_none());
        assert!(activation_target(Some(&origin), Some(&origin), false, ID).is_none());
        assert!(activation_target(None, Some(&origin), true, ID).is_none());
        assert!(activation_target(Some(&origin), None, true, ID).is_none());
        let clicked = open_for_response(
            &notify_rust::NotificationResponse::Default,
            Some(&origin),
            Some(&origin),
            true,
            ID,
        )
        .unwrap();
        assert_eq!(clicked, path);
        assert!(
            open_for_response(
                &notify_rust::NotificationResponse::Default,
                Some(&origin),
                Some(&other),
                true,
                ID,
            )
            .is_none()
        );
        assert!(
            open_for_response(
                &notify_rust::NotificationResponse::Default,
                Some(&origin),
                Some(&origin),
                false,
                ID,
            )
            .is_none()
        );
        assert!(
            open_for_response(
                &notify_rust::NotificationResponse::Action("other".to_owned()),
                Some(&origin),
                Some(&origin),
                true,
                ID,
            )
            .is_none()
        );
        assert!(
            open_for_response(
                &notify_rust::NotificationResponse::Closed(notify_rust::CloseReason::Dismissed),
                Some(&origin),
                Some(&origin),
                true,
                ID,
            )
            .is_none()
        );
        let named_default = open_for_response(
            &notify_rust::NotificationResponse::Action("default".to_owned()),
            Some(&origin),
            Some(&origin),
            true,
            ID,
        )
        .unwrap();
        assert_eq!(named_default, path);
        drop((keep_origin, keep_other));
    }

    #[test]
    fn shutdown_waits_on_the_stop_signal_and_the_action_uses_the_pinned_opener() {
        let src = include_str!("notices.rs");
        let poll = ["async fn ", "flag_watch"].concat();
        let timer = ["from_millis", "(20)"].concat();
        assert!(!src.contains(&poll), "{poll}");
        assert!(!src.contains(&timer), "{timer}");
        let feed = src.find("impl NoticeFeed for LiveFeed").expect("live feed");
        let show = src[feed..].find("async fn show(").expect("show") + feed;
        let close = src[show..].find("async fn close(").expect("close") + show;
        let body = &src[show..close];
        assert!(body.contains("open_for_response"));
        assert!(body.contains("snapshot()"));
        assert!(
            body.find("access.snapshot()").expect("snapshot")
                < body.find("present_notice(").expect("present_notice")
        );
        assert!(body.contains("handle.close_async().await"));
        assert!(body.contains("pinned.open_at_path_if"));
        assert!(body.contains("spawn_blocking"));
        assert!(!body.contains("open_journal.open_at_path"));
        let close_end = src[close..].find("\n    async fn open_path").expect("open") + close;
        assert!(src[close..close_end].contains("alive.store(false"));
        assert!(src.contains("stopped.cancelled()"));
        assert!(src.contains("CancellationToken"));
    }

    #[tokio::test]
    async fn attach_task_posts_one_live_upsert_and_uses_the_collection_revision() {
        let snapshot = item_json(ID, 4, "active", false, true);
        let mut drive = Drive::new(vec![
            list_v1(),
            ready_v1(),
            collection(10, &snapshot),
            changes(11, false, &upsert(ID, 5, true)),
            detail(ID, 5, "active", false),
        ]);
        let stopped = CancellationToken::new();
        let book = drive_book(&stopped, Book::default(), &mut drive).await;
        assert!(drive.shown.is_empty() || drive.shown.len() == 1);
        assert_eq!(drive.shown, vec![("Hello".into(), "There".into())]);
        assert_eq!(book.outstanding.get(ID).copied(), Some(1));
        match &drive.reads[3] {
            NoticeRead::Changes {
                since,
                wait,
                generation,
            } => {
                assert_eq!(*since, 10);
                assert_eq!(*wait, 25);
                assert_eq!(generation, "g1");
            }
            other => panic!("expected changes, got {other:?}"),
        }
        assert!(matches!(drive.reads[0], NoticeRead::Probe));
        assert!(matches!(drive.reads[1], NoticeRead::Ready));
        assert!(matches!(drive.reads[2], NoticeRead::Collection));
        assert!(crate::private_link::notice_changes_timeout(25) > Duration::from_secs(25));
    }

    #[tokio::test]
    async fn stopping_drops_the_changes_wait_and_posts_nothing_further() {
        let mut drive = Drive::new(vec![list_v1(), ready_v1(), collection(10, "")]);
        drive.park = true;
        let entered = Arc::clone(&drive.entered);
        let dropped = Arc::clone(&drive.dropped);
        let stopped = CancellationToken::new();
        let flag = stopped.clone();
        let task = tokio::spawn(async move {
            let book = Mutex::new(Book::default());
            run(&flag, &book, &mut drive).await;
            drive
        });
        tokio::time::timeout(Duration::from_secs(2), async {
            while !entered.load(Ordering::Acquire) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("changes wait started");
        stopped.cancel();
        let drive = tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .expect("task ended")
            .unwrap();
        assert!(dropped.load(Ordering::Acquire));
        assert!(drive.shown.is_empty());
    }

    #[tokio::test]
    async fn unsupported_does_not_poll_until_a_click() {
        let mut drive = Drive::new(vec![answered(404, ""), collection(10, "")]);
        let wake = Arc::clone(&drive.wake);
        let waiting = Arc::clone(&drive.waiting);
        let probes = Arc::clone(&drive.probes);
        let book = Arc::new(Mutex::new(Book::default()));
        let stopped = CancellationToken::new();
        let flag = stopped.clone();
        let book_task = Arc::clone(&book);
        let task = tokio::spawn(async move {
            run(&flag, &book_task, &mut drive).await;
            drive
        });
        tokio::time::timeout(Duration::from_secs(2), async {
            while !waiting.load(Ordering::Acquire) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("parked");
        assert_eq!(probes.load(Ordering::Acquire), 1);
        let mut replies = VecDeque::from(vec![list_v1(), ready_v1()]);
        let reply = super::click_with(
            &book,
            &wake,
            || Some("pair".into()),
            || None,
            |_| {
                let next = replies.pop_front().unwrap();
                async move { next }
            },
            |_, _, _| async { Ok(()) },
        )
        .await;
        assert!(reply.contains(HISTORY_PATH), "{reply}");
        let drive = tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .expect("task ended")
            .unwrap();
        assert_eq!(probes.load(Ordering::Acquire), 1);
        assert!(matches!(drive.reads[0], NoticeRead::Probe));
        assert!(matches!(drive.reads[1], NoticeRead::Collection));
        assert_eq!(
            book.lock()
                .unwrap_or_else(|error| error.into_inner())
                .support,
            Support::PageReady
        );
    }

    #[tokio::test]
    async fn an_api_only_journal_parks_until_settings_opens() {
        let mut drive = Drive::new(vec![list_v1(), ready_v1()]);
        let wake = Arc::clone(&drive.wake);
        let waiting = Arc::clone(&drive.waiting);
        let probes = Arc::clone(&drive.probes);
        let mut initial = book_ready();
        initial.support = Support::ApiOnly;
        let book = Arc::new(Mutex::new(initial));
        let stopped = CancellationToken::new();
        let flag = stopped.clone();
        let book_task = Arc::clone(&book);
        let task = tokio::spawn(async move {
            run(&flag, &book_task, &mut drive).await;
            drive
        });
        tokio::time::timeout(Duration::from_secs(2), async {
            while !waiting.load(Ordering::Acquire) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("parked");
        assert_eq!(probes.load(Ordering::Acquire), 0);
        // Click sees a transient offline failure: leaves ApiOnly park and wakes the loop to probe.
        let reply = super::click_with(
            &book,
            &wake,
            || Some("pair".into()),
            || None,
            |_| async { NoticeHttp::Transport },
            |_, _, _| async { Ok(()) },
        )
        .await;
        assert!(reply.contains(COPY_OFFLINE), "{reply}");
        let drive = tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .expect("task ended")
            .unwrap();
        assert_eq!(probes.load(Ordering::Acquire), 1);
        assert!(matches!(drive.reads[0], NoticeRead::Probe));
        assert_eq!(
            book.lock()
                .unwrap_or_else(|error| error.into_inner())
                .support,
            Support::PageReady
        );
    }

    #[tokio::test]
    async fn unsupported_probes_again_when_the_pairing_changes() {
        let mut drive = Drive::new(vec![answered(404, ""), list_v1(), ready_v1()]);
        let wake = Arc::clone(&drive.wake);
        let waiting = Arc::clone(&drive.waiting);
        let probes = Arc::clone(&drive.probes);
        let pairing = Arc::clone(&drive.pairing);
        let book = Arc::new(Mutex::new(Book::default()));
        let stopped = CancellationToken::new();
        let flag = stopped.clone();
        let book_task = Arc::clone(&book);
        let task = tokio::spawn(async move {
            run(&flag, &book_task, &mut drive).await;
            drive
        });
        tokio::time::timeout(Duration::from_secs(2), async {
            while !waiting.load(Ordering::Acquire) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("parked");
        assert_eq!(probes.load(Ordering::Acquire), 1);
        *pairing.lock().unwrap_or_else(|error| error.into_inner()) = Some("other".into());
        wake.notify_one();
        let _drive = tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .expect("task ended")
            .unwrap();
        assert_eq!(probes.load(Ordering::Acquire), 2);
        assert_eq!(
            book.lock()
                .unwrap_or_else(|error| error.into_inner())
                .pairing
                .as_deref(),
            Some("other")
        );
    }

    #[tokio::test]
    async fn failures_back_off_and_do_not_become_list_v1() {
        let mut drive = Drive::new(vec![
            list_v1(),
            ready_v1(),
            collection(10, ""),
            NoticeHttp::Transport,
            changes(12, false, &upsert(OTHER, 2, true)),
            detail(OTHER, 2, "active", false),
        ]);
        let stopped = CancellationToken::new();
        let book = drive_book(&stopped, Book::default(), &mut drive).await;
        assert!(drive.sleeps.iter().any(|sleep| *sleep >= BACKOFF));
        assert!(
            drive
                .stamps
                .windows(2)
                .any(|pair| pair[1] >= pair[0] + 1000)
        );
        assert_eq!(book.support, Support::PageReady);
        assert_ne!(classify_list(&NoticeHttp::Transport), ListClass::ListV1);
        assert_eq!(drive.shown.len(), 1);
    }

    #[tokio::test]
    async fn a_failed_upsert_detail_applies_nothing_and_the_next_response_can_post() {
        let mut drive = Drive::new(vec![
            list_v1(),
            ready_v1(),
            collection(10, ""),
            changes(11, false, &upsert(ID, 5, true)),
            NoticeHttp::Transport,
            changes(12, false, &upsert(OTHER, 2, true)),
            detail(OTHER, 2, "event", false),
        ]);
        let stopped = CancellationToken::new();
        let book = drive_book(&stopped, Book::default(), &mut drive).await;
        assert_eq!(book.outstanding.get(OTHER).copied(), Some(1));
        assert!(!book.outstanding.contains_key(ID));
        assert!(drive.sleeps.iter().any(|sleep| *sleep >= BACKOFF));
    }

    #[tokio::test]
    async fn a_refused_post_does_not_settle_and_a_newer_revision_posts() {
        let mut drive = Drive::new(vec![
            list_v1(),
            ready_v1(),
            collection(10, ""),
            changes(
                11,
                false,
                &format!("{},{}", upsert(ID, 5, true), upsert(OTHER, 2, true)),
            ),
            detail(ID, 5, "active", false),
            detail(OTHER, 2, "active", false),
            changes(13, false, &upsert(ID, 6, true)),
            detail(ID, 6, "active", false),
        ]);
        drive.fail_ids.insert(ID.into());
        let stopped = CancellationToken::new();
        let book = drive_book(&stopped, Book::default(), &mut drive).await;
        assert!(book.outstanding.contains_key(OTHER));
        assert!(book.outstanding.contains_key(ID));
        assert_eq!(book.revisions.get(ID), Some(&6));
    }

    #[tokio::test]
    async fn reset_drops_the_old_scope_and_the_following_snapshot_is_quiet() {
        let old = item_json(ID, 4, "active", false, true);
        let mut drive = Drive::new(vec![
            list_v1(),
            ready_v1(),
            collection(10, &old),
            answered(
                200,
                r#"{"generation":"g2","revision":20,"reset":true,"items":[]}"#,
            ),
            answered(
                200,
                &format!(
                    r#"{{"protocol_version":1,"generation":"g2","revision":20,"items":[{old}]}}"#
                ),
            ),
            answered(
                200,
                &format!(
                    r#"{{"generation":"g2","revision":21,"reset":false,"items":[{}]}}"#,
                    upsert(ID, 9, true)
                ),
            ),
            detail_envelope(ID, Some(9), 9, "active", false, "g2"),
        ]);
        let stopped = CancellationToken::new();
        let book = Book {
            pending: Some("pair".into()),
            ..Book::default()
        };
        let book = drive_book(&stopped, book, &mut drive).await;
        assert_eq!(book.generation.as_deref(), Some("g2"));
        assert!(book.outstanding.contains_key(ID));
        assert_eq!(drive.shown.len(), 1);
        assert!(book.pending.is_none());
    }

    #[tokio::test]
    async fn a_same_generation_gap_keeps_unread_and_closes_only_the_read_one() {
        const OLDER: &str = "cccccccccccccccccccccccccccccccc";
        let page = format!(
            "{},{}",
            item_json(ID, 1, "active", false, false),
            item_json(OTHER, 1, "active", true, false)
        );
        let mut drive = Drive::new(vec![
            changes(40, true, ""),
            collection(40, &page),
            detail_envelope(OLDER, Some(1), 50, "active", false, "g1"),
        ]);
        let stopped = CancellationToken::new();
        let mut book = book_ready();
        book.outstanding.insert(ID.into(), 1);
        book.outstanding.insert(OLDER.into(), 2);
        book.outstanding.insert(OTHER.into(), 3);
        for id in [ID, OLDER, OTHER] {
            book.revisions.insert(id.into(), 12);
            book.settled.insert(id.into());
        }
        let book = drive_book(&stopped, book, &mut drive).await;
        assert!(drive.shown.is_empty());
        assert_eq!(drive.closed, vec![3]);
        assert_eq!(book.outstanding.get(ID).copied(), Some(1));
        assert_eq!(book.outstanding.get(OLDER).copied(), Some(2));
        assert!(!book.outstanding.contains_key(OTHER));
        for id in [ID, OLDER, OTHER] {
            assert_eq!(book.revisions.get(id).copied(), Some(12));
        }
        assert_eq!(book.cursor, Some(40));
        assert_eq!(book.generation.as_deref(), Some("g1"));
        assert!(drive.reads.iter().any(|read| matches!(
            read,
            NoticeRead::Detail(id) if id == OLDER
        )));
        assert!(!drive.reads.iter().any(|read| matches!(
            read,
            NoticeRead::Detail(id) if id == ID || id == OTHER
        )));
    }

    #[tokio::test]
    async fn a_read_detail_off_the_page_closes_at_the_feed_revision() {
        const OLDER: &str = "cccccccccccccccccccccccccccccccc";
        let page = item_json(ID, 1, "active", false, false);
        let mut drive = Drive::new(vec![
            changes(40, true, ""),
            collection(40, &page),
            detail_envelope(OLDER, Some(1), 50, "active", true, "g1"),
        ]);
        let stopped = CancellationToken::new();
        let mut book = book_ready();
        book.outstanding.insert(ID.into(), 1);
        book.outstanding.insert(OLDER.into(), 2);
        book.revisions.insert(ID.into(), 12);
        book.revisions.insert(OLDER.into(), 12);
        let book = drive_book(&stopped, book, &mut drive).await;
        assert!(drive.shown.is_empty());
        assert_eq!(drive.closed, vec![2]);
        assert_eq!(book.outstanding.get(ID).copied(), Some(1));
        assert!(!book.outstanding.contains_key(OLDER));
        assert_eq!(book.revisions.get(ID).copied(), Some(12));
        assert_eq!(book.revisions.get(OLDER).copied(), Some(12));
    }

    #[tokio::test]
    async fn a_missing_detail_clears_that_handle_and_keeps_the_other() {
        const OLDER: &str = "cccccccccccccccccccccccccccccccc";
        const GONE: &str = "dddddddddddddddddddddddddddddddd";
        let page = item_json(ID, 1, "active", false, false);
        let mut drive = Drive::new(vec![
            changes(40, true, ""),
            collection(40, &page),
            detail_envelope(OLDER, Some(1), 50, "active", false, "g1"),
            answered(404, ""),
        ]);
        let stopped = CancellationToken::new();
        let mut book = book_ready();
        book.outstanding.insert(ID.into(), 1);
        book.outstanding.insert(OLDER.into(), 2);
        book.outstanding.insert(GONE.into(), 4);
        for id in [ID, OLDER, GONE] {
            book.revisions.insert(id.into(), 12);
        }
        let book = drive_book(&stopped, book, &mut drive).await;
        assert!(drive.shown.is_empty());
        assert_eq!(drive.closed, vec![4]);
        assert_eq!(book.outstanding.get(ID).copied(), Some(1));
        assert_eq!(book.outstanding.get(OLDER).copied(), Some(2));
        assert!(!book.outstanding.contains_key(GONE));
        assert_eq!(book.revisions.get(GONE).copied(), Some(12));
        assert!(!book.gap);
        assert!(drive.sleeps.iter().all(|sleep| *sleep < BACKOFF));
    }

    #[tokio::test]
    async fn a_failed_gap_detail_retries_without_closing() {
        const OLDER: &str = "cccccccccccccccccccccccccccccccc";
        let page = item_json(ID, 1, "active", false, false);
        let mut drive = Drive::new(vec![
            changes(40, true, ""),
            collection(40, &page),
            answered(500, ""),
        ]);
        let stopped = CancellationToken::new();
        let mut book = book_ready();
        book.outstanding.insert(ID.into(), 1);
        book.outstanding.insert(OLDER.into(), 2);
        book.revisions.insert(OLDER.into(), 12);
        let book = drive_book(&stopped, book, &mut drive).await;
        assert!(drive.closed.is_empty());
        assert_eq!(book.outstanding.get(OLDER).copied(), Some(2));
        assert!(book.gap);
        assert!(drive.sleeps.iter().any(|sleep| *sleep >= BACKOFF));
    }

    #[test]
    fn a_click_that_changes_pairing_does_not_open_or_mark_ready() {
        let mut book = book_ready();
        book.support = Support::Unknown;
        book.pending = None;
        let probe = list_v1();
        let ready = ready_v1();
        let (answer, wake) = super::click_fetched(
            &mut book,
            &Some("pair".into()),
            &Some("other".into()),
            &probe,
            Some(&ready),
        );
        assert_eq!(answer, ClickAnswer::Copy(COPY_OFFLINE));
        assert!(!wake);
        assert_eq!(book.support, Support::Unknown);
        assert!(book.pending.is_none());
        let (answer, wake) = super::click_fetched(
            &mut book,
            &Some("pair".into()),
            &Some("pair".into()),
            &probe,
            Some(&ready),
        );
        assert_eq!(answer, ClickAnswer::Opened(HISTORY_PATH));
        assert!(wake);
        assert_eq!(book.support, Support::PageReady);
        let source = include_str!("notices.rs");
        let start = source.find("async fn click_with<").expect("click_with");
        let end = source[start..]
            .find("\n#[cfg(test)]")
            .map(|index| start + index)
            .expect("tests");
        let body = &source[start..end];
        assert!(body.contains("click_fetched"));
        assert!(body.contains("pairing_token"));
    }

    #[tokio::test]
    async fn click_live_reprobes_upgrades_wakes_parked_subscriber_without_duplicate_probe() {
        for initial_support in [
            Support::ApiOnly,
            Support::Unsupported,
            Support::Locked,
            Support::Denied,
            Support::Offline,
        ] {
            let mut initial = book_ready();
            initial.support = initial_support;
            initial.pending = Some("pair".into());
            let book = Arc::new(Mutex::new(initial));
            let wake = Arc::new(tokio::sync::Notify::new());
            let mut replies = VecDeque::from(vec![list_v1(), ready_v1()]);
            let mut fetched = Vec::new();
            let mut opened = Vec::new();
            let reply = super::click_with(
                &book,
                &wake,
                || Some("pair".into()),
                || None,
                |read| {
                    fetched.push(read);
                    let next = replies.pop_front().unwrap();
                    async move { next }
                },
                |_, path, _| {
                    opened.push(path);
                    async { Ok(()) }
                },
            )
            .await;
            assert!(reply.contains(HISTORY_PATH), "{initial_support:?}: {reply}");
            assert_eq!(opened, vec![HISTORY_PATH]);
            assert_eq!(fetched.len(), 2);
            let current = book.lock().unwrap_or_else(|error| error.into_inner());
            assert_eq!(current.support, Support::PageReady);
            assert!(current.pending.is_none());
        }

        // Parked subscriber wakes straight into snapshot() with zero extra Probe.
        let mut drive = Drive::new(vec![collection(10, "")]);
        let wake = Arc::clone(&drive.wake);
        let waiting = Arc::clone(&drive.waiting);
        let probes = Arc::clone(&drive.probes);
        let mut initial = book_ready();
        initial.support = Support::ApiOnly;
        initial.cursor = None;
        let book = Arc::new(Mutex::new(initial));
        let stopped = CancellationToken::new();
        let flag = stopped.clone();
        let book_task = Arc::clone(&book);
        let task = tokio::spawn(async move {
            run(&flag, &book_task, &mut drive).await;
            drive
        });
        tokio::time::timeout(Duration::from_secs(2), async {
            while !waiting.load(Ordering::Acquire) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("parked");
        let mut replies = VecDeque::from(vec![list_v1(), ready_v1()]);
        let reply = super::click_with(
            &book,
            &wake,
            || Some("pair".into()),
            || None,
            |_| {
                let next = replies.pop_front().unwrap();
                async move { next }
            },
            |_, _, _| async { Ok(()) },
        )
        .await;
        assert!(reply.contains(HISTORY_PATH));
        let drive = tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .expect("subscriber woke and finished")
            .unwrap();
        assert_eq!(probes.load(Ordering::Acquire), 0);
        assert!(matches!(drive.reads.first(), Some(NoticeRead::Collection)));
    }

    #[tokio::test]
    async fn click_on_still_api_only_or_unsupported_does_not_wake() {
        for (probe_reply, ready_reply, expected_copy) in [
            (list_v1(), Some(answered(404, "")), COPY_API_ONLY),
            (answered(404, ""), None, COPY_UNSUPPORTED),
        ] {
            let mut initial = book_ready();
            initial.support = Support::ApiOnly;
            let book = Mutex::new(initial);
            let wake = tokio::sync::Notify::new();
            let mut replies = VecDeque::new();
            replies.push_back(probe_reply);
            if let Some(ready) = ready_reply {
                replies.push_back(ready);
            }
            let woke = wake.notified();
            tokio::pin!(woke);
            let reply = super::click_with(
                &book,
                &wake,
                || Some("pair".into()),
                || None,
                |_| {
                    let next = replies.pop_front().unwrap();
                    async move { next }
                },
                |_, _, _| async { Ok(()) },
            )
            .await;
            assert!(reply.contains(expected_copy), "{reply}");
            assert!(
                tokio::time::timeout(Duration::from_millis(25), woke)
                    .await
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn click_guards_pairing_mismatch_and_open_failure_without_stranding_pending() {
        // PageReady cached for "pair", live pairing moved to "other": must not open.
        let book = Mutex::new(book_ready());
        let wake = tokio::sync::Notify::new();
        let mut opened = 0usize;
        let mut replies = VecDeque::from(vec![list_v1(), ready_v1()]);
        let reply = super::click_with(
            &book,
            &wake,
            || Some("other".into()),
            || None,
            |_| {
                let next = replies.pop_front().unwrap();
                async move { next }
            },
            |_, _, _| {
                opened += 1;
                async { Ok(()) }
            },
        )
        .await;
        assert!(reply.contains(COPY_OFFLINE), "{reply}");
        assert_eq!(opened, 0);
        assert_eq!(
            book.lock()
                .unwrap_or_else(|error| error.into_inner())
                .pairing
                .as_deref(),
            Some("pair")
        );

        // PageReady cached for "pair", open fails: returns COPY_OFFLINE and stores no pending.
        let reply = super::click_with(
            &book,
            &wake,
            || Some("pair".into()),
            || None,
            |_| async { panic!("cached PageReady on same pairing must not re-probe") },
            |_, _, _| async { Err(()) },
        )
        .await;
        assert!(reply.contains(COPY_OFFLINE), "{reply}");
        let current = book.lock().unwrap_or_else(|error| error.into_inner());
        assert_eq!(current.support, Support::PageReady);
        assert!(current.pending.is_none());
    }

    #[tokio::test]
    async fn probe_backs_off_on_transient_ready_error_and_changes_clears_sticky_ready() {
        let mut drive = Drive::new(vec![list_v1(), answered(500, "")]);
        let book = Mutex::new(Book {
            pairing: Some("pair".into()),
            ..Book::default()
        });
        let stopped = CancellationToken::new();
        assert!(super::probe(&stopped, &book, &mut drive).await);
        assert_eq!(
            book.lock()
                .unwrap_or_else(|error| error.into_inner())
                .support,
            Support::Transient
        );
        assert!(drive.sleeps.contains(&BACKOFF));

        for (status, expected) in [(423, Support::Locked), (403, Support::Denied)] {
            let book = Mutex::new(book_ready());
            let mut drive = Drive::new(vec![answered(status, "")]);
            assert!(super::changes(&stopped, &book, &mut drive).await);
            assert_eq!(
                book.lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .support,
                expected
            );
            assert!(drive.sleeps.contains(&BACKOFF));
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn blocking_open_runs_off_the_tokio_worker_thread() {
        let (started_tx, started_rx) = tokio::sync::oneshot::channel::<()>();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let open_task = tokio::spawn(async move {
            super::open_path_blocking_with(HISTORY_PATH, move |path| {
                assert_eq!(path, HISTORY_PATH);
                let _ = started_tx.send(());
                let _ = release_rx.recv();
                Ok(())
            })
            .await
        });
        tokio::time::timeout(Duration::from_secs(2), started_rx)
            .await
            .expect("blocking opener entered")
            .expect("started signal");
        // While open_path_blocking_with is still blocked inside release_rx.recv(),
        // a concurrent Tokio task on this single-threaded runtime must complete.
        let progress = tokio::spawn(async {
            tokio::task::yield_now().await;
            42u8
        });
        let value = tokio::time::timeout(Duration::from_millis(500), progress)
            .await
            .expect("concurrent task ran while opener blocked")
            .unwrap();
        assert_eq!(value, 42);
        release_tx.send(()).unwrap();
        assert!(open_task.await.unwrap().is_ok());

        // Exercise open_path_blocking_for directly with None capability.
        assert!(
            super::open_path_blocking_for("pair", None, OpenJournalAccess::default(), HISTORY_PATH)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn pairing_change_during_batch_show_stops_remaining_items_and_keeps_cursor() {
        let rows = format!("{},{}", upsert(ID, 11, true), upsert(OTHER, 12, true));
        let mut drive = Drive::new(vec![
            changes(12, false, &rows),
            detail(ID, 1, "active", false),
            detail(OTHER, 1, "active", false),
        ]);
        drive.pairing_after_show = Some("pair-2".into());
        let book = Mutex::new(book_ready());
        super::changes(&CancellationToken::new(), &book, &mut drive).await;
        // Pairing moved while showing item 1: item 2 must NOT post and cursor must NOT advance to 12.
        assert!(drive.shown.is_empty(), "shown={:?}", drive.shown);
        let current = book.lock().unwrap_or_else(|error| error.into_inner());
        assert_eq!(drive.attempted, [ID]);
        assert_eq!(current.cursor, Some(10));
        assert!(current.revisions.is_empty());
    }

    #[tokio::test]
    async fn stopping_during_detail_fetch_drops_wait_and_posts_nothing() {
        let mut drive = Drive::new(vec![
            list_v1(),
            ready_v1(),
            collection(10, ""),
            changes(11, false, &upsert(ID, 11, true)),
        ]);
        drive.park_detail = true;
        let entered = Arc::clone(&drive.entered);
        let dropped = Arc::clone(&drive.dropped);
        let stopped = CancellationToken::new();
        let flag = stopped.clone();
        let task = tokio::spawn(async move {
            let book = Mutex::new(Book::default());
            run(&flag, &book, &mut drive).await;
            drive
        });
        tokio::time::timeout(Duration::from_secs(2), async {
            while !entered.load(Ordering::Acquire) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("detail fetch started");
        stopped.cancel();
        let drive = tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .expect("task ended on cancel during detail fetch")
            .unwrap();
        assert!(dropped.load(Ordering::Acquire));
        assert!(drive.shown.is_empty());
    }

    #[tokio::test]
    async fn duplicate_id_in_one_batch_posts_once_and_can_cancel_in_same_batch() {
        let item_detail = detail(ID, 1, "active", false);
        // Two upserts for the same id in one changes response must post once, not leak a handle.
        let dup_rows = format!("{},{}", upsert(ID, 11, true), upsert(ID, 12, true));
        let mut drive = Drive::new(vec![
            list_v1(),
            ready_v1(),
            collection(10, ""),
            changes(12, false, &dup_rows),
            item_detail.clone(),
            item_detail.clone(),
        ]);
        let book = Mutex::new(Book::default());
        run(&CancellationToken::new(), &book, &mut drive).await;
        assert_eq!(drive.shown.len(), 1);
        assert!(drive.closed.is_empty());
        assert_eq!(book.lock().unwrap().outstanding.len(), 1);

        // An upsert followed by a cancel for the same id in one batch posts and then closes it.
        let cancel_rows = format!("{},{}", upsert(ID, 11, true), cancel(ID, 12));
        let mut drive = Drive::new(vec![
            list_v1(),
            ready_v1(),
            collection(10, ""),
            changes(12, false, &cancel_rows),
            item_detail,
        ]);
        let book = Mutex::new(Book::default());
        run(&CancellationToken::new(), &book, &mut drive).await;
        assert_eq!(drive.shown.len(), 1);
        assert_eq!(drive.closed, vec![1]);
        assert!(book.lock().unwrap().outstanding.is_empty());
    }

    #[tokio::test]
    async fn a_different_generation_reset_drops_the_old_scope() {
        let mut initial = book_ready();
        initial.outstanding.insert(ID.into(), 7);
        initial.settled.insert(ID.into());
        initial.revisions.insert(ID.into(), 4);
        let book = Mutex::new(initial);
        let mut drive = Drive::new(vec![answered(
            200,
            r#"{"generation":"g2","revision":20,"reset":true,"items":[]}"#,
        )]);
        let stopped = CancellationToken::new();
        let keep = super::changes(&stopped, &book, &mut drive).await;
        assert!(keep);
        assert_eq!(drive.closed, vec![7]);
        let book = book.into_inner().unwrap_or_else(|error| error.into_inner());
        assert_eq!(book.generation.as_deref(), Some("g2"));
        assert!(book.outstanding.is_empty());
        assert!(book.settled.is_empty());
        assert!(book.revisions.is_empty());
        assert!(book.need_snapshot);
        assert!(!book.gap);
    }

    #[tokio::test]
    async fn a_feed_revision_orders_the_notice_and_an_older_cancel_does_not_close() {
        let book = Mutex::new(book_ready());
        let mut drive = Drive::new(vec![
            changes(12, false, &upsert(ID, 12, true)),
            detail_envelope(ID, Some(1), 50, "active", false, "g1"),
            changes(13, false, &cancel(ID, 11)),
            changes(14, false, &cancel(ID, 13)),
        ]);
        let stopped = CancellationToken::new();
        assert!(super::changes(&stopped, &book, &mut drive).await);
        {
            let current = book.lock().unwrap_or_else(|error| error.into_inner());
            assert_eq!(current.revisions.get(ID).copied(), Some(12));
            assert_eq!(current.outstanding.get(ID).copied(), Some(1));
        }
        assert_eq!(drive.shown.len(), 1);
        assert!(drive.closed.is_empty());
        assert!(super::changes(&stopped, &book, &mut drive).await);
        {
            let current = book.lock().unwrap_or_else(|error| error.into_inner());
            assert_eq!(current.revisions.get(ID).copied(), Some(12));
            assert_eq!(current.outstanding.get(ID).copied(), Some(1));
        }
        assert!(drive.closed.is_empty());
        assert!(super::changes(&stopped, &book, &mut drive).await);
        let current = book.lock().unwrap_or_else(|error| error.into_inner());
        assert!(current.outstanding.is_empty());
        assert_eq!(drive.closed, vec![1]);
        assert_eq!(current.revisions.get(ID).copied(), Some(13));
        assert!(
            !current
                .revisions
                .values()
                .any(|revision| *revision == 1 || *revision == 50)
        );
    }

    #[tokio::test]
    async fn a_bare_detail_is_not_applied() {
        let book = Mutex::new(book_ready());
        let mut drive = Drive::new(vec![
            changes(12, false, &upsert(ID, 12, true)),
            answered(200, &item_json(ID, 1, "active", false, true)),
        ]);
        let stopped = CancellationToken::new();
        let keep = super::changes(&stopped, &book, &mut drive).await;
        assert!(keep);
        let current = book.lock().unwrap_or_else(|error| error.into_inner());
        assert_eq!(current.cursor, Some(10));
        assert!(current.revisions.is_empty());
        assert!(drive.shown.is_empty());
        assert!(drive.sleeps.iter().any(|sleep| *sleep >= BACKOFF));
    }

    #[tokio::test]
    async fn a_pairing_change_during_the_wait_ignores_the_reset() {
        let mut drive = Drive::new(vec![answered(
            200,
            r#"{"generation":"g2","revision":40,"reset":true,"items":[]}"#,
        )]);
        drive.pairing_after_changes = Some("other".into());
        let mut initial = book_ready();
        initial.outstanding.insert(ID.into(), 3);
        initial.settled.insert(ID.into());
        let book = Mutex::new(initial);
        let stopped = CancellationToken::new();
        let keep = super::changes(&stopped, &book, &mut drive).await;
        assert!(keep);
        let book = book.into_inner().unwrap_or_else(|error| error.into_inner());
        assert_eq!(book.cursor, Some(10));
        assert_eq!(book.generation.as_deref(), Some("g1"));
        assert_eq!(book.outstanding.get(ID), Some(&3));
        assert!(book.settled.contains(ID));
        assert!(drive.shown.is_empty());
        assert!(drive.closed.is_empty());
    }

    #[tokio::test]
    async fn a_pairing_change_during_the_wait_does_not_post() {
        let mut drive = Drive::new(vec![
            changes(12, false, &upsert(ID, 5, true)),
            detail(ID, 5, "active", false),
        ]);
        drive.pairing_after_changes = Some("other".into());
        let book = Mutex::new(book_ready());
        let stopped = CancellationToken::new();
        let keep = super::changes(&stopped, &book, &mut drive).await;
        assert!(keep);
        let book = book.into_inner().unwrap_or_else(|error| error.into_inner());
        assert_eq!(book.cursor, Some(10));
        assert!(drive.shown.is_empty());
        assert!(
            drive
                .reads
                .iter()
                .all(|read| !matches!(read, NoticeRead::Detail(_)))
        );
    }

    #[tokio::test]
    async fn a_pairing_change_during_the_detail_does_not_post_or_advance() {
        let mut drive = Drive::new(vec![
            changes(12, false, &upsert(ID, 5, true)),
            detail(ID, 5, "active", false),
        ]);
        drive.pairing_after_detail = Some("other".into());
        let book = Mutex::new(book_ready());
        let stopped = CancellationToken::new();
        let keep = super::changes(&stopped, &book, &mut drive).await;
        assert!(keep);
        let book = book.into_inner().unwrap_or_else(|error| error.into_inner());
        assert_eq!(book.cursor, Some(10));
        assert!(drive.shown.is_empty());
        assert!(book.revisions.is_empty());
    }

    #[tokio::test]
    async fn a_pairing_change_during_the_snapshot_does_not_apply() {
        let old = item_json(ID, 4, "active", false, true);
        let mut drive = Drive::new(vec![collection(40, &old)]);
        drive.pairing_after_collection = Some("other".into());
        let book = Mutex::new(book_ready());
        let stopped = CancellationToken::new();
        let keep = super::snapshot(&stopped, &book, &mut drive).await;
        assert!(keep);
        let book = book.into_inner().unwrap_or_else(|error| error.into_inner());
        assert_eq!(book.cursor, Some(10));
        assert!(book.revisions.is_empty());
        assert!(drive.shown.is_empty());
    }

    #[test]
    fn a_previous_pairing_and_a_reset_false_generation_change_nothing() {
        let mut book = book_ready();
        book.settled.insert(ID.into());
        book.pending = Some("pair".into());
        book.outstanding.insert(ID.into(), 4);
        let foreign = ChangesDoc {
            generation: "g2".into(),
            revision: 30,
            reset: true,
            pairing: Some("old".into()),
            items: Vec::new(),
        };
        assert!(pairing_blocked(&book, foreign.pairing.as_deref()));
        assert!(generation_blocked(&book, "g2", false));
        assert!(!generation_blocked(&book, "g1", true));
        assert!(book.settled.contains(ID));
        assert_eq!(book.pending.as_deref(), Some("pair"));
        assert_eq!(book.outstanding.get(ID), Some(&4));
    }

    #[test]
    fn an_older_cancel_leaves_the_handle_and_a_resolved_notice_clears() {
        let mut book = book_ready();
        book.outstanding.insert(ID.into(), 5);
        book.outstanding.insert(OTHER.into(), 99);
        book.revisions.insert(ID.into(), 8);
        book.settled.insert(ID.into());
        let older = cancel_item(&ChangeRow {
            id: ID.into(),
            revision: 3,
            op: "cancel".into(),
            alert: false,
        });
        let decision = decide_item(&book, &older);
        assert_eq!(decision.effect, Effect::Ignore);
        commit(&mut book, &older, decision, Show::None);
        assert_eq!(book.outstanding.get(ID), Some(&5));
        assert_eq!(book.outstanding.get(OTHER), Some(&99));

        let resolved = parse_item(
            &serde_json::from_str(&item_json(ID, 9, "resolved", false, true)).unwrap(),
            Arrival::Live,
        )
        .unwrap();
        let decision = decide_item(&book, &resolved);
        assert_eq!(decision.effect, Effect::Clear);
        commit(&mut book, &resolved, decision, Show::None);
        assert_eq!(book.outstanding.get(OTHER), Some(&99));
        assert!(!book.outstanding.contains_key(ID));
    }

    #[tokio::test]
    async fn turning_alerts_off_during_the_wait_does_not_post_or_settle() {
        let mut book = book_ready();
        book.outstanding.insert(ID.into(), 3);
        book.revisions.insert(ID.into(), 4);
        let mut drive = Drive::new(vec![
            changes(11, false, &upsert(ID, 5, true)),
            detail(ID, 5, "active", false),
        ]);
        drive.preference_off_on_changes = true;
        let stopped = CancellationToken::new();
        let book = drive_book(&stopped, book, &mut drive).await;
        assert!(drive.shown.is_empty());
        assert_eq!(drive.closed, vec![3]);
        assert!(book.outstanding.is_empty());
        assert!(!book.settled.contains(ID));
    }

    #[tokio::test]
    async fn an_ignored_changes_body_backs_off_and_keeps_the_cursor() {
        let mut drive = Drive::new(vec![
            list_v1(),
            ready_v1(),
            collection(10, ""),
            answered(
                200,
                r#"{"generation":"g2","revision":11,"reset":false,"items":[]}"#,
            ),
        ]);
        let stopped = CancellationToken::new();
        let book = drive_book(&stopped, Book::default(), &mut drive).await;
        assert_eq!(book.generation.as_deref(), Some("g1"));
        assert_eq!(book.cursor, Some(10));
        assert!(drive.shown.is_empty());
        assert!(drive.sleeps.contains(&BACKOFF));
    }

    #[test]
    fn explicit_unread_leaves_the_handle() {
        let mut book = book_ready();
        book.outstanding.insert(ID.into(), 5);
        book.settled.insert(ID.into());
        book.seen_read.insert(ID.into());
        book.revisions.insert(ID.into(), 4);
        let unread = parse_item(
            &serde_json::from_str(&item_json(ID, 6, "active", false, true)).unwrap(),
            Arrival::Live,
        )
        .unwrap();
        let decision = decide_item(&book, &unread);
        assert_ne!(decision.effect, Effect::Clear);
        assert_ne!(decision.effect, Effect::Local);
        commit(&mut book, &unread, decision, Show::None);
        assert_eq!(book.outstanding.get(ID), Some(&5));
    }

    #[test]
    fn a_read_detail_with_alert_clears_and_does_not_post() {
        let mut book = book_ready();
        book.outstanding.insert(ID.into(), 5);
        let item = parse_item(
            &serde_json::from_str(&item_json(ID, 6, "active", true, true)).unwrap(),
            Arrival::Live,
        )
        .unwrap();
        let decision = decide_item(&book, &item);
        assert_eq!(decision.effect, Effect::Clear);
        commit(&mut book, &item, decision, Show::None);
        assert!(book.outstanding.is_empty());
        assert!(book.seen_read.contains(ID));
    }

    #[tokio::test]
    async fn empty_title_refuses_without_settling() {
        let mut book = book_ready();
        let mut item = parse_item(
            &serde_json::from_str(&item_json(ID, 3, "event", false, true)).unwrap(),
            Arrival::Live,
        )
        .unwrap();
        item.title.clear();
        let decision = decide_item(&book, &item);
        assert_eq!(decision.effect, Effect::Local);
        let mut drive = Drive::new(vec![]);
        let show = super::show_for(&mut drive, "pair", &item, decision).await;
        assert!(matches!(show, Show::Refused));
        assert!(drive.shown.is_empty());
        commit(&mut book, &item, decision, show);
        assert!(book.outstanding.is_empty());
        assert!(!book.settled.contains(ID));
        assert_eq!(book.revisions.get(ID).copied(), Some(3));
    }

    #[tokio::test]
    async fn click_without_a_hub_uses_the_offline_line() {
        let body = super::click().await;
        assert!(body.contains(COPY_OFFLINE));
        assert!(!body.contains("opened"));
    }

    #[tokio::test]
    async fn a_probe_for_another_pairing_cannot_consume_a_held_click() {
        let mut drive = Drive::new(vec![list_v1(), ready_v1()]);
        let mut initial = book_ready();
        initial.pairing = Some("old".into());
        initial.pending = initial.pairing.clone();
        initial.support = Support::Unknown;
        let book = Mutex::new(initial);
        assert!(super::probe(&CancellationToken::new(), &book, &mut drive).await);
        assert!(super::snapshot(&CancellationToken::new(), &book, &mut drive).await);
        assert!(super::changes(&CancellationToken::new(), &book, &mut drive).await);
        assert!(drive.reads.is_empty());
        assert!(drive.opened.is_empty());
        assert_eq!(book.into_inner().unwrap().support, Support::Unknown);
    }

    #[tokio::test]
    async fn a_probe_that_changes_pairing_does_not_open_history() {
        let mut drive = Drive::new(vec![list_v1(), ready_v1()]);
        drive.pairing_after_probe = Some("other".into());
        let mut initial = book_ready();
        initial.support = Support::Unknown;
        initial.pending = Some("pair".into());
        let book = Mutex::new(initial);
        let stopped = CancellationToken::new();
        let keep = super::probe(&stopped, &book, &mut drive).await;
        assert!(keep);
        let book = book.into_inner().unwrap_or_else(|error| error.into_inner());
        assert!(drive.opened.is_empty());
        assert!(book.pending.is_none());
        assert_eq!(book.support, Support::Unknown);
    }

    #[tokio::test]
    async fn a_detail_for_a_different_id_does_not_post_or_advance() {
        let mut drive = Drive::new(vec![
            changes(12, false, &upsert(ID, 5, true)),
            detail(OTHER, 5, "active", false),
        ]);
        let book = Mutex::new(book_ready());
        let stopped = CancellationToken::new();
        let keep = super::changes(&stopped, &book, &mut drive).await;
        assert!(keep);
        let book = book.into_inner().unwrap_or_else(|error| error.into_inner());
        assert_eq!(book.cursor, Some(10));
        assert!(drive.shown.is_empty());
        assert!(book.revisions.is_empty());
        assert!(drive.sleeps.iter().any(|sleep| *sleep >= BACKOFF));
    }

    #[tokio::test]
    async fn a_detail_from_another_generation_does_not_post_or_advance() {
        let mut drive = Drive::new(vec![
            changes(12, false, &upsert(ID, 5, true)),
            detail_envelope(ID, Some(5), 50, "active", false, "g9"),
        ]);
        let book = Mutex::new(book_ready());
        let stopped = CancellationToken::new();
        let keep = super::changes(&stopped, &book, &mut drive).await;
        assert!(keep);
        let book = book.into_inner().unwrap_or_else(|error| error.into_inner());
        assert_eq!(book.cursor, Some(10));
        assert!(drive.shown.is_empty());
    }

    #[tokio::test]
    async fn a_body_with_the_previous_pairing_changes_nothing() {
        let mut drive = Drive::new(vec![answered(
            200,
            r#"{"generation":"g2","revision":40,"reset":true,"pairing":"old","items":[]}"#,
        )]);
        let mut initial = book_ready();
        initial.outstanding.insert(ID.into(), 3);
        initial.settled.insert(ID.into());
        initial.pending = Some("pair".into());
        let book = Mutex::new(initial);
        let stopped = CancellationToken::new();
        let keep = super::changes(&stopped, &book, &mut drive).await;
        assert!(keep);
        let book = book.into_inner().unwrap_or_else(|error| error.into_inner());
        assert_eq!(book.cursor, Some(10));
        assert_eq!(book.generation.as_deref(), Some("g1"));
        assert_eq!(book.outstanding.get(ID), Some(&3));
        assert!(book.settled.contains(ID));
        assert_eq!(book.pending.as_deref(), Some("pair"));
        assert!(drive.closed.is_empty());
        assert!(drive.shown.is_empty());
    }

    #[test]
    fn attach_signature_has_no_gtk_type() {
        let src = include_str!("notices.rs");
        let start = src.find("async fn attach(").unwrap();
        let end = src[start..].find(") {").unwrap() + start;
        let signature = &src[start..=end];
        assert!(!signature.contains("gtk"));
        assert!(signature.contains("stopped"));
    }
}
