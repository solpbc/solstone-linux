// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use solstone_notice_presentation::book::NoticeBook;
use solstone_notice_presentation::protocol::{ListProbeResult, ProbeResult};
use tokio::sync::{Notify, mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::config::Config;
use crate::private_link::{
    NoticeHttp, NoticeRead, OpenJournalAccess, notice_status_for_classify, open_journal_fixture,
};
use crate::upload::UploadClient;

use super::click::{
    ClickState, PENDING_OPEN_TTL, PendingOpen, Support, classify_list_http, classify_ready_http,
    click_with,
};
use super::dbus::notice_text;
use super::engine::{
    MIN_BACKOFF_MS, NoticeFeed, NoticesInputs, RunChannels, UPGRADE_REPROBE_INTERVAL, run, start,
};
use super::store::{self, scope_key};
use super::{
    COPY_API_ONLY, COPY_DENIED, COPY_LOCKED, COPY_OFFLINE, COPY_UNSUPPORTED, HISTORY_PATH,
    alert_switch_after_write, notice_card_lines, notice_desk, notification_service_present,
    valid_notice_history_path,
};

const ID_A: &str = "0123456789abcdef0123456789abcdef";
const ID_B: &str = "fedcba9876543210fedcba9876543210";
const ID_C: &str = "11111111111111111111111111111111";

fn ok(v: Value) -> NoticeHttp {
    NoticeHttp::Answered {
        status: 200,
        body: v.to_string().into_bytes(),
    }
}

fn ans(status: u16, body: &str) -> NoticeHttp {
    NoticeHttp::Answered {
        status,
        body: body.as_bytes().to_vec(),
    }
}

fn probe_v1(generation: &str, rev: u64) -> NoticeHttp {
    ok(
        json!({ "protocol_version": 1, "generation": generation, "revision": rev, "unread_total": 0, "items": [] }),
    )
}

fn ready_v1() -> NoticeHttp {
    ok(json!({ "protocol_version": 1 }))
}

fn col_v1(generation: &str, rev: u64, items: Vec<Value>) -> NoticeHttp {
    ok(
        json!({ "protocol_version": 1, "generation": generation, "revision": rev, "unread_total": items.len(), "items": items }),
    )
}

fn chg_v1(generation: &str, rev: u64, reset: bool, items: Vec<Value>) -> NoticeHttp {
    ok(
        json!({ "protocol_version": 1, "generation": generation, "revision": rev, "unread_total": items.len(), "reset": reset, "items": items }),
    )
}

fn upsert(id: &str, rev: u64, alert: bool) -> Value {
    json!({ "id": id, "revision": rev, "op": "upsert", "alert": alert })
}

fn detail_v1(
    generation: &str,
    id: &str,
    title: &str,
    state: &str,
    read: bool,
    alert: bool,
) -> NoticeHttp {
    ok(json!({
        "protocol_version": 1,
        "generation": generation,
        "item": { "id": id, "kind": "system", "title": title, "body": "Body", "created_at": "2026-12-14T00:00:00Z", "state": state, "read": read, "alert": alert }
    }))
}

enum Step {
    Reply(NoticeHttp),
    WaitThen(Arc<Notify>, NoticeHttp),
    Hold,
    End,
}

struct ScriptedFeed {
    pairing: Arc<Mutex<Option<String>>>,
    permission: Arc<Mutex<bool>>,
    fetches: VecDeque<Step>,
    recorded: Vec<(String, NoticeRead)>,
    shown: Vec<(String, String)>,
    closed: Vec<String>,
    close_all_count: usize,
    sleeps: Vec<Duration>,
    initial_book: NoticeBook,
    saved_books: Vec<NoticeBook>,
    forget_count: usize,
    shutdown_count: usize,
    now: Instant,
    next_os_id: u32,
    seed: u64,
    flip_pairing_during_show: Option<Option<String>>,
    on_fetch: Option<mpsc::UnboundedSender<NoticeRead>>,
    advance_clock_on_sleep: bool,
}

impl ScriptedFeed {
    fn new(pairing: Option<&str>, permission: bool) -> Self {
        Self {
            pairing: Arc::new(Mutex::new(pairing.map(str::to_owned))),
            permission: Arc::new(Mutex::new(permission)),
            fetches: VecDeque::new(),
            recorded: Vec::new(),
            shown: Vec::new(),
            closed: Vec::new(),
            close_all_count: 0,
            sleeps: Vec::new(),
            initial_book: NoticeBook::new(),
            saved_books: Vec::new(),
            forget_count: 0,
            shutdown_count: 0,
            now: Instant::now(),
            next_os_id: 1,
            seed: 7,
            flip_pairing_during_show: None,
            on_fetch: None,
            advance_clock_on_sleep: false,
        }
    }

    fn push(&mut self, http: NoticeHttp) {
        self.fetches.push_back(Step::Reply(http));
    }

    fn prime_ready(&mut self, generation: &str, rev: u64) {
        self.push(probe_v1(generation, rev));
        self.push(ready_v1());
        self.push(col_v1(generation, rev, vec![]));
    }
}

impl NoticeFeed for ScriptedFeed {
    fn pairing(&self) -> Option<String> {
        self.pairing.lock().unwrap().clone()
    }
    async fn permission(&mut self) -> bool {
        *self.permission.lock().unwrap()
    }
    async fn fetch(&mut self, expected: &str, read: NoticeRead) -> Option<NoticeHttp> {
        self.recorded.push((expected.to_owned(), read.clone()));
        if let Some(tx) = &self.on_fetch {
            let _ = tx.send(read);
        }
        match self.fetches.pop_front() {
            Some(Step::Reply(http)) => Some(http),
            Some(Step::WaitThen(gate, http)) => {
                gate.notified().await;
                Some(http)
            }
            Some(Step::Hold) => std::future::pending().await,
            Some(Step::End) | None => None,
        }
    }
    async fn show(&mut self, expected: &str, id: &str, _: &str, _: &str) -> Result<String, ()> {
        let os_id = self.next_os_id.to_string();
        self.next_os_id += 1;
        self.shown.push((expected.to_owned(), id.to_owned()));
        if let Some(next) = self.flip_pairing_during_show.take() {
            *self.pairing.lock().unwrap() = next;
        }
        Ok(os_id)
    }
    async fn close(&mut self, os_id: &str) {
        self.closed.push(os_id.to_owned());
    }
    async fn close_all(&mut self) {
        self.close_all_count += 1;
    }
    async fn open_path(&mut self, _: &str, _: &str) {}
    async fn load_book(&mut self) -> (NoticeBook, bool) {
        (self.initial_book.clone(), false)
    }
    async fn save_book(&mut self, book: &NoticeBook) {
        self.saved_books.push(book.clone());
    }
    async fn forget_book(&mut self) {
        self.forget_count += 1;
    }
    async fn shutdown(&mut self) {
        self.shutdown_count += 1;
    }
    fn now(&self) -> Instant {
        self.now
    }
    fn next_seed(&mut self) -> u64 {
        self.seed += 1;
        self.seed
    }
    async fn sleep(&mut self, duration: Duration) {
        self.sleeps.push(duration);
        if self.advance_clock_on_sleep {
            self.now += duration;
        }
    }
}

struct Harness {
    stopped: CancellationToken,
    alerts_tx: watch::Sender<bool>,
    pairing_tx: watch::Sender<u64>,
    reset_tx: watch::Sender<u64>,
    active_tx: watch::Sender<Vec<String>>,
    service_tx: watch::Sender<u64>,
    probe_wake: Arc<Notify>,
    click_state: Arc<Mutex<ClickState>>,
    ch: Option<RunChannels>,
}

impl Harness {
    fn new(initial_alerts: bool) -> Self {
        let stopped = CancellationToken::new();
        let (alerts_tx, alerts_rx) = watch::channel(initial_alerts);
        let (pairing_tx, pairing_rx) = watch::channel(0u64);
        let (reset_tx, reset_rx) = watch::channel(0u64);
        let (active_tx, active_os_ids_rx) = watch::channel(Vec::new());
        let (service_tx, service_rx) = watch::channel(0u64);
        let probe_wake = Arc::new(Notify::new());
        Self {
            stopped: stopped.clone(),
            alerts_tx,
            pairing_tx,
            reset_tx,
            active_tx,
            service_tx,
            probe_wake: Arc::clone(&probe_wake),
            click_state: Arc::new(Mutex::new(ClickState::default())),
            ch: Some(RunChannels {
                stopped,
                alerts_rx,
                pairing_rx,
                reset_rx,
                active_os_ids_rx,
                service_rx,
                probe_wake,
            }),
        }
    }

    fn spawn(&mut self, mut feed: ScriptedFeed) -> tokio::task::JoinHandle<ScriptedFeed> {
        let ch = self.ch.take().expect("channels");
        let st = Arc::clone(&self.click_state);
        tokio::spawn(async move {
            run(ch, st, &mut feed).await;
            feed
        })
    }
}

#[test]
fn valid_notice_history_path_accepts_only_root_and_32_hex_ids() {
    assert!(valid_notice_history_path(HISTORY_PATH));
    assert!(valid_notice_history_path(&format!(
        "/app/notifications/{ID_A}"
    )));
    for bad in [
        "/app/notifications",
        "/app/notifications/ready.json",
        "/app/notifications/abc",
        "/app/notifications/0123456789ABCDEF0123456789ABCDEF",
        &format!("/app/notifications/{ID_A}/"),
        &format!("/app/notifications/{ID_A}?x=1"),
        "/app/notifications/?x=1",
        "/app/notifications/#x",
        "/app/notifications/../settings",
        "/app/settings",
    ] {
        assert!(!valid_notice_history_path(bad), "{bad}");
    }
}

#[test]
fn notice_card_lines_switch_sensitivity_and_service_detection() {
    assert!(!notification_service_present(false, false));
    assert!(notification_service_present(true, false));
    assert!(notification_service_present(false, true));

    let failed = alert_switch_after_write(false, true, false);
    assert!(!failed.active && failed.show_off_label && failed.save_failed);
    let kept = alert_switch_after_write(true, false, false);
    assert!(kept.active && !kept.show_off_label && kept.save_failed);
    let saved = alert_switch_after_write(false, true, true);
    assert!(saved.active && !saved.show_off_label && !saved.save_failed);

    let off = notice_card_lines(false, notice_desk(true, true));
    assert!(off.show_off && !off.show_on && !off.show_portal && off.switch_sensitive);
    let on = notice_card_lines(true, notice_desk(true, true));
    assert!(on.show_on && !on.show_off && on.show_portal && on.switch_sensitive);
    let missing = notice_card_lines(true, notice_desk(true, false));
    assert!(missing.show_unavailable && !missing.show_on && !missing.switch_sensitive);
    let headless = notice_card_lines(true, notice_desk(false, false));
    assert!(headless.show_headless && !headless.show_unavailable && !headless.switch_sensitive);
}

#[test]
fn notice_text_escapes_freedesktop_markup() {
    assert_eq!(
        notice_text("a & <b>c</b> > d"),
        "a &amp; &lt;b&gt;c&lt;/b&gt; &gt; d"
    );
    assert_eq!(notice_text("plain text"), "plain text");
}

#[test]
fn list_and_ready_classification_follow_the_status_order() {
    assert_eq!(
        classify_list_http(&NoticeHttp::Transport),
        (ListProbeResult::Retry, Support::Offline)
    );
    assert_eq!(
        classify_list_http(&NoticeHttp::LocalRejected),
        (ListProbeResult::Retry, Support::Transient)
    );
    for (http, expected) in [
        (ans(404, ""), Support::Unsupported),
        (ans(501, ""), Support::Unsupported),
        (ans(423, ""), Support::Locked),
        (ans(401, ""), Support::Denied),
        (ans(403, ""), Support::Denied),
        (ans(418, ""), Support::Denied),
        (ans(200, "{}"), Support::Unsupported),
        (ans(200, "[]"), Support::Unsupported),
        (ans(200, "<html>old</html>"), Support::Unsupported),
        (ans(200, r#"{"protocol_version":1}"#), Support::Transient),
    ] {
        assert_eq!(classify_list_http(&http).1, expected, "{http:?}");
    }
    for code in [
        "locked",
        "dashboard_locked",
        "journal_locked",
        "mark_locked",
    ] {
        let body = format!(r#"{{"reason_code":"{code}"}}"#);
        assert_eq!(classify_list_http(&ans(401, &body)).1, Support::Locked);
        assert_eq!(classify_list_http(&ans(403, &body)).1, Support::Locked);
    }
    assert_eq!(notice_status_for_classify(502, true), 403);
    assert_eq!(notice_status_for_classify(502, false), 502);
    assert_eq!(
        classify_list_http(&ans(
            notice_status_for_classify(502, true),
            r#"{"reason_code":"locked"}"#
        ))
        .1,
        Support::Locked
    );

    let meta = classify_list_http(&probe_v1("g1", 12))
        .0
        .list_meta()
        .unwrap();
    assert_eq!(
        classify_ready_http(meta.clone(), &ready_v1()),
        (
            ProbeResult::Ready {
                generation: "g1".into(),
                revision: 12,
                unread_total: 0
            },
            Support::PageReady
        )
    );
    assert_eq!(
        classify_ready_http(meta.clone(), &ans(404, "")).1,
        Support::ApiOnly
    );
    assert_eq!(
        classify_ready_http(meta.clone(), &ans(423, "")).1,
        Support::Locked
    );
    assert_eq!(
        classify_ready_http(meta.clone(), &ans(403, "")).1,
        Support::Denied
    );
    assert_eq!(
        classify_ready_http(meta, &NoticeHttp::Transport).1,
        Support::Offline
    );
}

#[test]
fn book_store_persists_atomically_reconciles_outstanding_and_handles_corruption() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(store::load_blocking(dir.path()), (NoticeBook::new(), false));

    let mut book = NoticeBook::new();
    let scope = scope_key("raw-secret-pairing-token");
    assert_eq!(scope.len(), 64);
    let _ = book.apply_pairing_change(&scope);
    book.generation = "gen-1".into();
    book.feed_revision = 42;
    assert!(book.mark_posted(ID_A, "17", Some(42)));
    store::save_blocking(dir.path(), &book).unwrap();

    let raw = std::fs::read_to_string(store::book_path(dir.path())).unwrap();
    assert!(!raw.contains("raw-secret-pairing-token"));

    let (loaded, dirty) = store::load_blocking(dir.path());
    assert!(dirty);
    assert_eq!(loaded.pairing_scope, scope);
    assert_eq!(loaded.feed_revision, 42);
    let e = &loaded.entries[ID_A];
    assert!(e.settled && !e.outstanding && e.os_id.is_none() && e.revision == Some(42));

    std::fs::write(store::book_path(dir.path()), b"{not json").unwrap();
    assert_eq!(store::load_blocking(dir.path()), (NoticeBook::new(), true));

    store::forget(dir.path());
    assert!(!store::book_path(dir.path()).exists());
}

#[test]
fn headless_start_spawns_no_task() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let upload = Arc::new(UploadClient::new(
        &Config::default(),
        None,
        Arc::new(crate::run::SystemClock::new()),
    ));
    let (handle, task) = start(
        &rt,
        NoticesInputs {
            stopped: CancellationToken::new(),
            connection: None,
            upload,
            open_journal: OpenJournalAccess::default(),
            state_dir: dir.path().to_path_buf(),
            initial_alerts: true,
        },
    );
    assert!(task.is_none());
    assert!(rt.block_on(handle.click()).contains(COPY_OFFLINE));
}

#[tokio::test]
async fn startup_with_initial_alerts_probes_permission_and_wakes_on_service_owner() {
    let mut h1 = Harness::new(true);
    let mut f1 = ScriptedFeed::new(Some("pair-a"), true);
    f1.prime_ready("g1", 1);
    f1.fetches.push_back(Step::End);
    run(h1.ch.take().unwrap(), Arc::clone(&h1.click_state), &mut f1).await;
    assert_eq!(f1.recorded.len(), 4);

    let mut h2 = Harness::new(true);
    let mut f2 = ScriptedFeed::new(Some("pair-a"), false);
    let perm = Arc::clone(&f2.permission);
    f2.prime_ready("g1", 1);
    f2.fetches.push_back(Step::End);
    let task = h2.spawn(f2);
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    assert!(!task.is_finished(), "must stay parked without service");
    *perm.lock().unwrap() = true;
    let _ = h2.service_tx.send(1);
    let f2 = task.await.unwrap();
    assert_eq!(f2.recorded.len(), 4);
}

#[tokio::test]
async fn cold_boot_none_to_some_pairing_preserves_persisted_book_once_per_identity() {
    let mut h = Harness::new(true);
    let mut persisted = NoticeBook::new();
    let scope_a = scope_key("pair-a");
    let _ = persisted.apply_pairing_change(&scope_a);
    persisted.generation = "g1".into();
    persisted.feed_revision = 10;
    assert!(persisted.mark_posted(ID_A, "7", Some(10)));
    assert!(persisted.reconcile_active_os_ids(&[]));

    let mut feed = ScriptedFeed::new(None, true);
    let pairing_slot = Arc::clone(&feed.pairing);
    feed.initial_book = persisted;
    feed.push(probe_v1("g1", 10));
    feed.push(ready_v1());
    feed.push(chg_v1("g1", 11, false, vec![upsert(ID_A, 11, true)]));
    feed.push(detail_v1("g1", ID_A, "Seen", "event", false, true));
    feed.fetches.push_back(Step::End);

    let task = h.spawn(feed);
    tokio::task::yield_now().await;
    *pairing_slot.lock().unwrap() = Some("pair-a".into());
    let _ = h.pairing_tx.send(1);
    let feed = task.await.unwrap();

    assert!(feed.shown.is_empty());
    let saved = feed.saved_books.last().unwrap();
    assert_eq!(saved.pairing_scope, scope_a);
    assert_eq!(saved.feed_revision, 11);
    assert!(saved.entries[ID_A].settled);
}

#[tokio::test]
async fn snapshot_stamps_feed_revision_not_item_content_revision() {
    let mut h = Harness::new(true);
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.push(probe_v1("g1", 50));
    feed.push(ready_v1());
    feed.push(col_v1(
        "g1",
        50,
        vec![json!({
            "id": ID_A, "kind": "system", "title": "Old", "body": "B",
            "created_at": "2026-12-14T00:00:00Z", "state": "event",
            "read": false, "alert": true, "revision": 1
        })],
    ));
    feed.push(chg_v1("g1", 50, false, vec![upsert(ID_A, 10, true)]));
    feed.fetches.push_back(Step::End);

    run(h.ch.take().unwrap(), Arc::clone(&h.click_state), &mut feed).await;
    assert!(feed.shown.is_empty());
    assert!(
        !feed
            .recorded
            .iter()
            .any(|(_, r)| matches!(r, NoticeRead::Detail(_)))
    );
    assert_eq!(
        feed.saved_books.last().unwrap().entries[ID_A].revision,
        Some(50)
    );
}

#[tokio::test]
async fn idle_park_and_immediate_toggle_off_clears_banner_during_long_poll() {
    let mut h = Harness::new(false);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.on_fetch = Some(tx);
    feed.prime_ready("g1", 1);
    feed.push(chg_v1("g1", 2, false, vec![upsert(ID_A, 2, true)]));
    feed.push(detail_v1("g1", ID_A, "Live", "event", false, true));
    feed.fetches.push_back(Step::Hold);

    let task = h.spawn(feed);
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    assert!(
        rx.try_recv().is_err(),
        "must not issue SPL requests while parked with alerts off"
    );
    let _ = h.alerts_tx.send(true);
    for _ in 0..6 {
        rx.recv().await.unwrap();
    }
    let _ = h.alerts_tx.send(false);
    tokio::task::yield_now().await;
    tokio::task::yield_now().await;
    h.stopped.cancel();

    let feed = task.await.unwrap();
    assert_eq!(feed.shown.len(), 1);
    assert_eq!(feed.closed, vec!["1".to_owned()]);
}

#[tokio::test]
async fn empty_changes_poll_does_not_rewrite_book_on_disk() {
    let mut h = Harness::new(true);
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.prime_ready("g1", 5);
    for _ in 0..3 {
        feed.push(chg_v1("g1", 5, false, vec![]));
    }
    feed.fetches.push_back(Step::End);

    run(h.ch.take().unwrap(), Arc::clone(&h.click_state), &mut feed).await;
    assert_eq!(feed.saved_books.len(), 2);
    assert_eq!(feed.saved_books[1].feed_revision, 5);
}

#[tokio::test]
async fn exponential_backoff_replaces_fixed_one_second_retry_and_resets_on_success() {
    let mut h = Harness::new(true);
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.push(NoticeHttp::Transport);
    feed.push(ans(423, ""));
    feed.push(ans(503, ""));
    feed.prime_ready("g1", 1);
    feed.push(ans(503, ""));
    feed.fetches.push_back(Step::End);

    run(h.ch.take().unwrap(), Arc::clone(&h.click_state), &mut feed).await;
    assert_eq!(feed.sleeps.len(), 4);
    assert!(feed.sleeps[0] >= Duration::from_millis(MIN_BACKOFF_MS));
    assert!(feed.sleeps[1] > feed.sleeps[0]);
    assert!(feed.sleeps[2] > feed.sleeps[1]);
    assert!(feed.sleeps[3] <= Duration::from_millis(2_400));

    // Repeated detail failures after 200 OK /changes must progress exponentially (not stall at ~2s).
    let mut hd = Harness::new(true);
    let mut fd = ScriptedFeed::new(Some("pair-a"), true);
    fd.prime_ready("g1", 1);
    for _ in 0..3 {
        fd.push(chg_v1("g1", 2, false, vec![upsert(ID_A, 2, true)]));
        fd.push(ans(503, ""));
    }
    fd.fetches.push_back(Step::End);
    run(hd.ch.take().unwrap(), Arc::clone(&hd.click_state), &mut fd).await;
    assert_eq!(fd.sleeps.len(), 3, "{:?}", fd.sleeps);
    assert!(fd.sleeps[1] > fd.sleeps[0], "{:?}", fd.sleeps);
    assert!(fd.sleeps[2] > fd.sleeps[1], "{:?}", fd.sleeps);
}

#[tokio::test]
async fn unsupported_journal_reprobes_on_upgrade_timer_and_on_alerts_toggle() {
    let mut h1 = Harness::new(true);
    let mut f1 = ScriptedFeed::new(Some("pair-a"), true);
    f1.push(ans(404, ""));
    f1.prime_ready("g1", 1);
    f1.fetches.push_back(Step::End);
    run(h1.ch.take().unwrap(), Arc::clone(&h1.click_state), &mut f1).await;
    assert_eq!(f1.sleeps, vec![UPGRADE_REPROBE_INTERVAL]);
    assert_eq!(h1.click_state.lock().unwrap().support, Support::PageReady);

    let mut h2 = Harness::new(false);
    {
        let mut st = h2.click_state.lock().unwrap();
        st.pairing = Some("pair-a".into());
        st.support = Support::Unsupported;
    }
    let mut f2 = ScriptedFeed::new(Some("pair-a"), true);
    f2.prime_ready("g1", 1);
    f2.fetches.push_back(Step::End);
    let task = h2.spawn(f2);
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    assert_eq!(
        h2.click_state.lock().unwrap().support,
        Support::Unsupported,
        "initial idle sync_signals must preserve Support::Unsupported until alerts flip ON"
    );
    let _ = h2.alerts_tx.send(true);
    let f2 = task.await.unwrap();
    assert!(f2.sleeps.is_empty());
    assert_eq!(h2.click_state.lock().unwrap().support, Support::PageReady);
}

#[tokio::test]
async fn a_click_that_changes_pairing_does_not_open_or_mark_ready() {
    let state = Mutex::new(ClickState::default());
    let wake = Notify::new();
    let pairing = Arc::new(Mutex::new(Some("pair-a".to_owned())));
    let fetched = Arc::new(Mutex::new(Vec::new()));
    let opened = Arc::new(Mutex::new(Vec::new()));
    let (_target, cap) = open_journal_fixture("https://journal.example");

    let (pr, pf, fc, op) = (
        Arc::clone(&pairing),
        Arc::clone(&pairing),
        Arc::clone(&fetched),
        Arc::clone(&opened),
    );
    let answer = click_with(
        &state,
        &wake,
        Instant::now(),
        move || pr.lock().unwrap().clone(),
        move || Some(cap.clone()),
        move |expected, read| {
            fc.lock().unwrap().push((expected.to_owned(), read.clone()));
            if matches!(read, NoticeRead::Ready) {
                *pf.lock().unwrap() = Some("pair-b".to_owned());
            }
            async move {
                match read {
                    NoticeRead::Probe => probe_v1("g1", 1),
                    NoticeRead::Ready => ready_v1(),
                    _ => NoticeHttp::Transport,
                }
            }
        },
        move |_, path, tok| {
            op.lock().unwrap().push((tok, path.to_owned()));
            async { Ok(()) }
        },
    )
    .await;

    assert!(answer.contains(COPY_OFFLINE));
    assert!(opened.lock().unwrap().is_empty());
    assert_ne!(state.lock().unwrap().support, Support::PageReady);
    assert_eq!(
        *fetched.lock().unwrap(),
        vec![
            ("pair-a".into(), NoticeRead::Probe),
            ("pair-a".into(), NoticeRead::Ready),
        ]
    );

    let state2 = Mutex::new(ClickState::default());
    for (http, copy) in [
        (ans(404, ""), COPY_UNSUPPORTED),
        (ans(403, ""), COPY_DENIED),
        (ans(423, ""), COPY_LOCKED),
    ] {
        let out = click_with(
            &state2,
            &wake,
            Instant::now(),
            || Some("pair-a".into()),
            || None,
            |_, _| {
                let h = http.clone();
                async move { h }
            },
            |_, _, _| async { Ok(()) },
        )
        .await;
        assert!(out.contains(copy), "{out}");
    }
    let api = click_with(
        &state2,
        &wake,
        Instant::now(),
        || Some("pair-a".into()),
        || None,
        |_, r| async move {
            if matches!(r, NoticeRead::Probe) {
                probe_v1("g1", 1)
            } else {
                ans(404, "")
            }
        },
        |_, _, _| async { Ok(()) },
    )
    .await;
    assert!(api.contains(COPY_API_ONLY));

    // Clicking into PageReady from Locked backoff wakes probe_wake immediately.
    let wake_ready = Notify::new();
    let state3 = Mutex::new(ClickState {
        pairing: Some("pair-a".into()),
        support: Support::Locked,
        pending: None,
    });
    let opened_ready = click_with(
        &state3,
        &wake_ready,
        Instant::now(),
        || Some("pair-a".into()),
        || Some(open_journal_fixture("https://journal.example").1),
        |_, r| async move {
            if matches!(r, NoticeRead::Probe) {
                probe_v1("g1", 1)
            } else {
                ready_v1()
            }
        },
        |_, _, _| async { Ok(()) },
    )
    .await;
    assert!(opened_ready.contains(HISTORY_PATH), "{opened_ready}");
    assert!(
        tokio::time::timeout(Duration::from_millis(50), wake_ready.notified())
            .await
            .is_ok(),
        "transitioning Locked -> PageReady via click must wake subscriber from backoff"
    );
}

#[tokio::test]
async fn pending_click_expires_after_ttl_and_returns_to_idle_park() {
    let mut h = Harness::new(false);
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.advance_clock_on_sleep = true;
    {
        let mut st = h.click_state.lock().unwrap();
        st.pairing = Some("pair-a".into());
        st.support = Support::Locked;
        st.pending = Some(PendingOpen {
            pairing: "pair-a".into(),
            path: HISTORY_PATH,
            expires_at: feed.now + Duration::from_secs(5),
        });
    }
    for _ in 0..6 {
        feed.push(ans(423, ""));
    }
    let task = h.spawn(feed);
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    h.stopped.cancel();
    let feed = task.await.unwrap();
    assert!(h.click_state.lock().unwrap().pending.is_none());
    assert!(
        !feed.recorded.is_empty() && feed.recorded.len() <= 4,
        "pending click must actively probe before TTL expiry and stop once expired: {}",
        feed.recorded.len()
    );
    assert!(
        !feed.sleeps.is_empty(),
        "pending click must back off while waiting for TTL expiry"
    );
    assert_eq!(PENDING_OPEN_TTL, Duration::from_secs(300));
    // A second PendingOpen after prior TTL expiry starts fresh at MIN_BACKOFF_MS (not saturated).
    let mut h2 = Harness::new(false);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut f2 = ScriptedFeed::new(Some("pair-a"), true);
    f2.advance_clock_on_sleep = true;
    f2.on_fetch = Some(tx);
    let t0 = f2.now;
    {
        let mut st = h2.click_state.lock().unwrap();
        st.pairing = Some("pair-a".into());
        st.support = Support::Locked;
        st.pending = Some(PendingOpen {
            pairing: "pair-a".into(),
            path: HISTORY_PATH,
            expires_at: t0 + Duration::from_secs(40),
        });
    }
    for _ in 0..20 {
        f2.push(ans(423, ""));
    }
    let f2_task = h2.spawn(f2);
    let mut c1 = 0usize;
    for _ in 0..100 {
        while rx.try_recv().is_ok() {
            c1 += 1;
        }
        if h2.click_state.lock().unwrap().pending.is_none() {
            break;
        }
        tokio::task::yield_now().await;
    }
    while rx.try_recv().is_ok() {
        c1 += 1;
    }
    tokio::task::yield_now().await;
    assert!(
        h2.click_state.lock().unwrap().pending.is_none() && c1 >= 2,
        "first pending window should have backed off and expired (c1={c1})"
    );
    // Queue a second PendingOpen with a fresh 360s window and wake subscriber.
    {
        let mut st = h2.click_state.lock().unwrap();
        st.pending = Some(PendingOpen {
            pairing: "pair-a".into(),
            path: HISTORY_PATH,
            expires_at: t0 + Duration::from_secs(400),
        });
    }
    h2.probe_wake.notify_one();
    rx.recv().await.unwrap();
    rx.recv().await.unwrap();
    h2.stopped.cancel();
    let f2 = f2_task.await.unwrap();
    assert!(
        f2.sleeps[..c1]
            .iter()
            .any(|d| *d > Duration::from_millis(2_400)),
        "first cycle must back off past MIN_BACKOFF_MS: {:?}",
        &f2.sleeps[..c1]
    );
    assert!(
        f2.sleeps[c1] <= Duration::from_millis(2_400),
        "second PendingOpen after idle park must reset backoff to MIN_BACKOFF_MS: {:?}",
        f2.sleeps
    );
}

#[tokio::test]
async fn changes_locked_invalidates_cached_page_ready_for_click() {
    let mut h = Harness::new(true);
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.prime_ready("g1", 1);
    feed.push(ans(423, ""));
    feed.fetches.push_back(Step::End);

    run(h.ch.take().unwrap(), Arc::clone(&h.click_state), &mut feed).await;
    assert_eq!(h.click_state.lock().unwrap().support, Support::Locked);

    let probed = Arc::new(Mutex::new(false));
    let probed_cb = Arc::clone(&probed);
    let out = click_with(
        &h.click_state,
        &h.probe_wake,
        Instant::now(),
        || Some("pair-a".into()),
        || None,
        move |_, _| {
            *probed_cb.lock().unwrap() = true;
            async { ans(423, "") }
        },
        |_, _, _| async { Ok(()) },
    )
    .await;
    assert!(*probed.lock().unwrap());
    assert!(out.contains(COPY_LOCKED));
}

#[tokio::test]
async fn notification_closed_clears_outstanding_and_avoids_off_page_refetch() {
    let mut h = Harness::new(true);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let release_reset = Arc::new(Notify::new());
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.on_fetch = Some(tx);
    feed.prime_ready("g1", 1);
    feed.push(chg_v1("g1", 2, false, vec![upsert(ID_A, 2, true)]));
    feed.push(detail_v1("g1", ID_A, "Dismiss", "event", false, true));
    feed.fetches.push_back(Step::WaitThen(
        Arc::clone(&release_reset),
        chg_v1("g1", 3, true, vec![]),
    ));
    feed.push(col_v1("g1", 3, vec![]));
    feed.fetches.push_back(Step::End);

    let task = h.spawn(feed);
    for _ in 0..6 {
        rx.recv().await.unwrap();
    }
    let _ = h.active_tx.send(vec![]);
    tokio::task::yield_now().await;
    tokio::task::yield_now().await;
    release_reset.notify_one();
    let feed = task.await.unwrap();

    let e = &feed.saved_books.last().unwrap().entries[ID_A];
    assert!(e.settled && !e.outstanding && e.os_id.is_none());
    assert_eq!(
        feed.recorded
            .iter()
            .filter(|(_, r)| matches!(r, NoticeRead::Detail(id) if id == ID_A))
            .count(),
        1
    );
}

#[tokio::test]
async fn same_generation_gap_reconciles_off_page_active_and_missing_notices() {
    let mut h = Harness::new(true);
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.prime_ready("g1", 1);
    feed.push(chg_v1(
        "g1",
        2,
        false,
        vec![upsert(ID_A, 2, true), upsert(ID_B, 2, true)],
    ));
    feed.push(detail_v1("g1", ID_A, "Keep", "active", false, true));
    feed.push(detail_v1("g1", ID_B, "Gone", "active", false, true));
    feed.push(chg_v1("g1", 10, true, vec![]));
    feed.push(col_v1("g1", 10, vec![]));
    feed.push(detail_v1("g1", ID_A, "Keep", "active", false, true));
    feed.push(ans(404, ""));
    feed.fetches.push_back(Step::End);

    run(h.ch.take().unwrap(), Arc::clone(&h.click_state), &mut feed).await;
    assert_eq!(feed.closed, vec!["2".to_owned()]);
    let saved = feed.saved_books.last().unwrap();
    assert_eq!(saved.feed_revision, 10);
    assert!(saved.entries[ID_A].outstanding && saved.entries[ID_A].revision == Some(10));
    assert!(!saved.entries[ID_B].outstanding && saved.entries[ID_B].settled);
}

#[tokio::test]
async fn pairing_change_mid_show_closes_stale_banner_and_explicit_reset_forgets_book() {
    let mut h = Harness::new(true);
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.flip_pairing_during_show = Some(Some("pair-b".into()));
    feed.prime_ready("g1", 1);
    feed.push(chg_v1("g1", 2, false, vec![upsert(ID_A, 2, true)]));
    feed.push(detail_v1("g1", ID_A, "T", "event", false, true));
    feed.fetches.push_back(Step::End);

    run(h.ch.take().unwrap(), Arc::clone(&h.click_state), &mut feed).await;
    assert_eq!(feed.closed, vec!["1".to_owned()]);
    assert!(!feed.saved_books.last().unwrap().entries.contains_key(ID_A));

    let mut h2 = Harness::new(false);
    let _ = h2.reset_tx.send(1);
    let task = h2.spawn(ScriptedFeed::new(None, true));
    tokio::task::yield_now().await;
    h2.stopped.cancel();
    let f2 = task.await.unwrap();
    assert!(f2.forget_count >= 1 && f2.close_all_count >= 1);
}

#[tokio::test]
async fn clean_shutdown_closes_outstanding_banners_and_persists_book() {
    let mut h = Harness::new(true);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut feed = ScriptedFeed::new(Some("pair-a"), true);
    feed.on_fetch = Some(tx);
    feed.prime_ready("g1", 1);
    feed.push(chg_v1("g1", 2, false, vec![upsert(ID_C, 2, true)]));
    feed.push(detail_v1("g1", ID_C, "Active", "active", false, true));
    feed.fetches.push_back(Step::Hold);

    let task = h.spawn(feed);
    for _ in 0..6 {
        rx.recv().await.unwrap();
    }
    h.stopped.cancel();
    let feed = task.await.unwrap();

    assert_eq!(feed.close_all_count, 1);
    assert_eq!(feed.shutdown_count, 1);
    let e = &feed.saved_books.last().unwrap().entries[ID_C];
    assert!(e.settled && !e.outstanding && e.os_id.is_none());
}

#[cfg(feature = "full-tests")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p2p_dbus_notifier_posts_invokes_closes_replaces_owner_and_shuts_down() {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU32, Ordering};
    use zbus::object_server::SignalEmitter;

    use super::dbus::{ActionOpener, DbusNotifier, NOTIFICATIONS_PATH};

    type SentNotify = (String, String, Vec<String>, i32);

    struct MockNotifications {
        next_id: AtomicU32,
        notifies: Arc<Mutex<Vec<SentNotify>>>,
        closed: Arc<Mutex<Vec<u32>>>,
    }

    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl MockNotifications {
        #[allow(clippy::too_many_arguments)]
        async fn notify(
            &self,
            _app_name: &str,
            _replaces_id: u32,
            _app_icon: &str,
            summary: &str,
            body: &str,
            actions: Vec<String>,
            _hints: HashMap<String, zbus::zvariant::OwnedValue>,
            timeout: i32,
        ) -> u32 {
            self.notifies.lock().unwrap().push((
                summary.to_owned(),
                body.to_owned(),
                actions,
                timeout,
            ));
            self.next_id.fetch_add(1, Ordering::Relaxed)
        }
        async fn close_notification(&self, id: u32) {
            self.closed.lock().unwrap().push(id);
        }
        #[zbus(signal)]
        async fn action_invoked(e: &SignalEmitter<'_>, id: u32, key: &str) -> zbus::Result<()>;
        #[zbus(signal)]
        async fn notification_closed(e: &SignalEmitter<'_>, id: u32, r: u32) -> zbus::Result<()>;
    }

    struct MockDBus;
    #[zbus::interface(name = "org.freedesktop.DBus")]
    impl MockDBus {
        #[zbus(signal)]
        async fn name_owner_changed(
            e: &SignalEmitter<'_>,
            name: &str,
            old: &str,
            new: &str,
        ) -> zbus::Result<()>;
    }

    let notifies = Arc::new(Mutex::new(Vec::new()));
    let closed = Arc::new(Mutex::new(Vec::new()));
    let (s_sock, c_sock) = tokio::net::UnixStream::pair().unwrap();
    let (server, client) = tokio::join!(
        zbus::connection::Builder::unix_stream(s_sock)
            .server(zbus::Guid::generate())
            .unwrap()
            .p2p()
            .serve_at(
                NOTIFICATIONS_PATH,
                MockNotifications {
                    next_id: AtomicU32::new(10),
                    notifies: Arc::clone(&notifies),
                    closed: Arc::clone(&closed),
                },
            )
            .unwrap()
            .serve_at("/org/freedesktop/DBus", MockDBus)
            .unwrap()
            .build(),
        zbus::connection::Builder::unix_stream(c_sock).p2p().build(),
    );
    let (server, client) = (server.unwrap(), client.unwrap());

    let (active_tx, mut active_rx) = watch::channel(Vec::new());
    let (service_tx, mut service_rx) = watch::channel(0u64);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let opened_wake = Arc::new(Notify::new());
    let (op_cb, wake_cb) = (Arc::clone(&opened), Arc::clone(&opened_wake));
    let opener: ActionOpener = Arc::new(move |pairing, _, _, path| {
        let (op_cb, wake_cb) = (Arc::clone(&op_cb), Arc::clone(&wake_cb));
        Box::pin(async move {
            op_cb.lock().unwrap().push((pairing, path));
            wake_cb.notify_one();
        })
    });

    let notifier = DbusNotifier::start_with_opener(
        client,
        OpenJournalAccess::default(),
        active_tx,
        service_tx,
        opener,
    )
    .await
    .unwrap();
    let (_target, cap) = open_journal_fixture("https://journal.example");

    let id1 = notifier
        .post(
            ID_A.into(),
            "A1".into(),
            "a & <b>tag</b>".into(),
            cap.clone(),
            "pair-a".into(),
        )
        .await
        .unwrap();
    assert_eq!(id1, "10");
    assert_eq!(*active_rx.borrow_and_update(), vec!["10".to_owned()]);
    {
        let sent = &notifies.lock().unwrap()[0];
        assert_eq!(sent.1, "a &amp; &lt;b&gt;tag&lt;/b&gt;");
        assert_eq!(sent.2[0], "default");
        assert_eq!(sent.3, 0);
    }

    let iface = server
        .object_server()
        .interface::<_, MockNotifications>(NOTIFICATIONS_PATH)
        .await
        .unwrap();
    MockNotifications::action_invoked(iface.signal_emitter(), 10, "other")
        .await
        .unwrap();
    MockNotifications::action_invoked(iface.signal_emitter(), 10, "default")
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), opened_wake.notified())
        .await
        .unwrap();
    assert_eq!(
        *opened.lock().unwrap(),
        vec![("pair-a".to_owned(), format!("/app/notifications/{ID_A}"))]
    );

    MockNotifications::notification_closed(iface.signal_emitter(), 10, 2)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(2), active_rx.changed())
        .await
        .unwrap()
        .unwrap();
    assert!(active_rx.borrow_and_update().is_empty());

    let _ = notifier
        .post(
            ID_B.into(),
            "A2".into(),
            "B".into(),
            cap.clone(),
            "pair-a".into(),
        )
        .await
        .unwrap();
    let dbus_iface = server
        .object_server()
        .interface::<_, MockDBus>("/org/freedesktop/DBus")
        .await
        .unwrap();
    MockDBus::name_owner_changed(
        dbus_iface.signal_emitter(),
        "org.freedesktop.Notifications",
        ":1.10",
        ":1.20",
    )
    .await
    .unwrap();
    tokio::time::timeout(Duration::from_secs(2), service_rx.changed())
        .await
        .unwrap()
        .unwrap();
    assert!(active_rx.borrow_and_update().is_empty());

    let _ = notifier
        .post(ID_C.into(), "A3".into(), "B".into(), cap, "pair-a".into())
        .await
        .unwrap();
    notifier.close_all().await;
    assert_eq!(*closed.lock().unwrap(), vec![12]);
    notifier.shutdown().await;
}
