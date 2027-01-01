// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use crate::observer::{Mode as ObserverMode, StateSnapshot};
use crate::shell_model::StateWord;
use std::collections::VecDeque;
use std::fs;
use std::time::{Duration as StdDuration, SystemTime};

const GNOME: &[u8] = include_bytes!("../fixtures/screenshot-gnome-50.png");

/// The journal contract's golden envelopes (`x-sources.screenshots.golden`, client
/// ingest contract bundle 15.3.0), byte for byte.
const GOLDEN: [&str; 3] = [
    r#"{"day":"20261103","files":[{"submitted":"screenshot_screen.png"}],"meta":{"screenshot":{"captured_at":"2026-11-03T14:32:07-07:00","taken_from":"platform","v":1}},"segment":"143207_1","source":"screenshots"}"#,
    r#"{"day":"20261104","files":[{"submitted":"screenshot_screen.jpg"}],"meta":{"screenshot":{"captured_at":"2026-11-04T09:15:02+01:00","taken_from":"file","v":1}},"segment":"091502_1","source":"screenshots"}"#,
    r#"{"day":"20261105","files":[{"submitted":"screenshot_screen.webp"}],"meta":{"screenshot":{"captured_at":"2026-11-05T00:00:00Z","taken_from":"platform","v":1}},"segment":"000000_1","source":"screenshots"}"#,
];

fn result(success: bool, status: Option<u16>, reason: Option<&str>) -> UploadResult {
    UploadResult {
        success,
        error_type: None,
        status_code: status,
        stored_key: None,
        file_descriptors: None,
        metadata_ack: None,
        reason_code: reason.map(str::to_owned),
        is_local_failure: false,
        captured_identity_key: None,
        captured_pairing_id: None,
        association_epoch: None,
        stale_capability: false,
    }
}

#[test]
fn each_answer_does_what_the_contract_says() {
    assert_eq!(
        outcome_for(&result(true, Some(200), None)),
        Outcome::Delivered
    );
    for (status, reason) in [
        (Some(400), Some("screenshot_invalid")),
        (Some(400), Some("multipart_part_too_large")),
        (Some(400), None),
        (Some(413), None),
    ] {
        assert_eq!(
            outcome_for(&result(false, status, reason)),
            Outcome::CantComeIn
        );
    }
    for (status, reason) in [
        (Some(409), Some("screenshot_ahead")),
        (Some(503), None),
        (Some(500), None),
        (Some(409), Some("foreign_stream_binding")),
        (Some(426), None),
        (Some(403), None),
        (None, None),
    ] {
        assert_eq!(outcome_for(&result(false, status, reason)), Outcome::Hold);
    }
    let mut stale = result(true, Some(200), None);
    stale.stale_capability = true;
    assert_eq!(outcome_for(&stale), Outcome::Hold);
}

#[test]
fn the_envelope_is_the_contracts_golden_one() {
    let cases = [
        (1_793_741_527_000, -7 * 3600, "png", "platform"),
        (1_793_780_102_000, 3600, "jpg", "file"),
        (1_793_836_800_000, 0, "webp", "platform"),
    ];
    for ((ms, offset, extension, taken_from), golden) in cases.into_iter().zip(GOLDEN) {
        let (day, segment, captured_at) = capture_moment(ms, offset);
        let meta = crate::upload::ScreenshotMeta {
            v: 1,
            captured_at,
            taken_from,
        };
        let ours: serde_json::Value = serde_json::from_str(&crate::upload::screenshot_envelope(
            &day,
            &segment,
            &format!("screenshot_screen.{extension}"),
            &meta,
        ))
        .unwrap();
        let golden: serde_json::Value = serde_json::from_str(golden).unwrap();
        assert_eq!(ours, golden);
    }
}

fn delivery(path: &Path, bytes: &[u8]) -> Delivery {
    Delivery {
        id: solstone_folder_sync::files::sha256_hex(bytes),
        path: path.to_path_buf(),
        captured_ms: 1_794_571_200_000,
        offset_s: -7 * 3600,
        taken_from: TakenFrom::File,
    }
}

#[test]
fn an_accepted_type_goes_byte_for_byte() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Screenshot From 2026-11-13 05-00-00.png");
    fs::write(&path, GNOME).unwrap();
    let staged = stage(
        &delivery(&path, GNOME),
        &temp.path().join("outbox"),
        &Converter::Fixed(Err(())),
    );
    let Staged::Ready(_, upload) = staged else {
        panic!("not staged");
    };
    assert_eq!(upload.file.file_name().unwrap(), "screenshot_screen.png");
    assert_eq!(fs::read(&upload.file).unwrap(), GNOME);
    assert_eq!(upload.day, "20261113");
    assert_eq!(upload.segment, "050000_1");
    assert_eq!(upload.meta.captured_at, "2026-11-13T05:00:00-07:00");
}

#[test]
fn a_refused_type_is_converted_and_one_that_wont_convert_reaches_its_end() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Screenshot_20261113_050000.avif");
    fs::write(&path, b"an avif").unwrap();
    let staged = stage(
        &delivery(&path, b"an avif"),
        &temp.path().join("outbox"),
        &Converter::Fixed(Ok(GNOME.to_vec())),
    );
    let Staged::Ready(_, upload) = staged else {
        panic!("not staged");
    };
    assert_eq!(upload.file.file_name().unwrap(), "screenshot_screen.png");
    assert_eq!(fs::read(&upload.file).unwrap(), GNOME);
    assert!(
        fs::read(&path).unwrap() == b"an avif",
        "the original is left as it is"
    );
    let failed = stage(
        &delivery(&path, b"an avif"),
        &temp.path().join("outbox"),
        &Converter::Fixed(Err(())),
    );
    assert!(matches!(failed, Staged::Done(_, Outcome::CantComeIn)));
}

#[test]
fn a_file_changed_or_deleted_since_it_was_found_never_goes() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("a.png");
    fs::write(&path, b"edited since").unwrap();
    let converter = Converter::Fixed(Err(()));
    let outbox = temp.path().join("outbox");
    assert!(matches!(
        stage(&delivery(&path, GNOME), &outbox, &converter),
        Staged::Done(_, Outcome::Gone)
    ));
    fs::remove_file(&path).unwrap();
    assert!(matches!(
        stage(&delivery(&path, GNOME), &outbox, &converter),
        Staged::Done(_, Outcome::Gone)
    ));
}

#[test]
fn the_tile_reads_each_condition_in_its_own_words() {
    let on = ScreenshotsDocument {
        v: 1,
        mode: Mode::On,
        folder: Some("/home/owner/Pictures/Screenshots".to_owned()),
        folder_label: Some("Pictures › Screenshots".to_owned()),
        folder_name: Some("Screenshots".to_owned()),
        ..ScreenshotsDocument::default()
    };
    assert_eq!(word(&on), StateWord::On);
    assert_eq!(
        tile_line(&on).as_deref(),
        Some("from Pictures › Screenshots")
    );
    let bringing = ScreenshotsDocument {
        progress: Some([20, 2618]),
        ..on.clone()
    };
    assert_eq!(
        tile_line(&bringing).as_deref(),
        Some("20 of 2,618 in your journal")
    );
    let paused = ScreenshotsDocument {
        paused: true,
        ..on.clone()
    };
    assert_eq!(word(&paused), StateWord::Paused);
    assert_eq!(
        tile_line(&paused).as_deref(),
        Some("screenshots you take while it's paused don't come in.")
    );
    let gone = ScreenshotsDocument {
        folder_gone: true,
        ..on.clone()
    };
    assert_eq!(word(&gone), StateWord::NeedsAttention);
    assert_eq!(
        tile_line(&gone).as_deref(),
        Some("the Screenshots folder isn't on this computer anymore.")
    );
    let setting_up = ScreenshotsDocument {
        mode: Mode::NotSetUp,
        ..on.clone()
    };
    assert_eq!(word(&setting_up), StateWord::ReadyToSetUp);
    assert_eq!(
        tile_line(&setting_up).as_deref(),
        Some("choose how far back to start, then bring them in.")
    );
    let no_folder = ScreenshotsDocument {
        mode: Mode::NotSetUp,
        ..ScreenshotsDocument::default()
    };
    assert_eq!(tile_line(&no_folder), None);
    let off = ScreenshotsDocument {
        mode: Mode::Off,
        ..on
    };
    assert_eq!(word(&off), StateWord::Off);
    assert_eq!(tile_line(&off), None);
    assert_eq!(
        folder_label(
            Path::new("/home/owner/Pictures/Screenshots"),
            Path::new("/home/owner")
        ),
        "Pictures › Screenshots"
    );
}

struct FakeJournal {
    capability: Mutex<Capability>,
    asked: Mutex<Option<Capability>>,
    answers: Mutex<VecDeque<Outcome>>,
    sent: Mutex<Vec<(String, String, Vec<u8>)>>,
}

impl Default for FakeJournal {
    fn default() -> Self {
        Self {
            capability: Mutex::new(Capability::Unknown),
            asked: Mutex::new(None),
            answers: Mutex::new(VecDeque::new()),
            sent: Mutex::new(Vec::new()),
        }
    }
}

impl Transport for FakeJournal {
    type Upload = Upload;
    type Reply = Option<Outcome>;

    fn capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            let capability = *self.capability.lock().unwrap();
            *self.asked.lock().unwrap() = Some(capability);
            capability
        })
    }
    fn deliver<'a>(&'a self, upload: &'a Upload) -> BoxFuture<'a, Option<Outcome>> {
        Box::pin(async move {
            self.sent.lock().unwrap().push((
                upload.day.clone(),
                upload.segment.clone(),
                fs::read(&upload.file).unwrap(),
            ));
            Some(
                self.answers
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or(Outcome::Delivered),
            )
        })
    }
    /// Simulate an association change when the test switches capabilities.
    fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
        Box::pin(
            async move { *self.asked.lock().unwrap() == Some(*self.capability.lock().unwrap()) },
        )
    }
}

fn snapshot(paused: bool) -> StateSnapshot {
    StateSnapshot {
        mode: ObserverMode::Idle,
        paused,
        segment_open: false,
        captures_today: 0,
        total_size_mb: 0,
        pause_until: None,
        segment_start_mono: None,
        process_start_mono: 0.0,
        session: Default::default(),
        activity_through_pause: false,
        away: false,
        screen_starting: false,
        screen_start_failure: None,
        screen_retry_seq: 0,
        audio_available: true,
        screen_lock_unseen: None,
    }
}

async fn settle(
    handle: &ScreenshotsHandle,
    until: impl Fn(&ScreenshotsDocument) -> bool,
) -> ScreenshotsDocument {
    for _ in 0..400 {
        let doc = decode_document(&handle.state_json()).unwrap();
        if until(&doc) {
            return doc;
        }
        tokio::time::sleep(StdDuration::from_millis(10)).await;
    }
    panic!("never settled: {}", handle.state_json());
}

#[tokio::test(flavor = "multi_thread")]
async fn screenshots_wait_for_a_journal_that_lists_them_then_go_once() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let shots = home.join("Pictures/Screenshots");
    fs::create_dir_all(&shots).unwrap();
    let shot = shots.join("Screenshot From 2026-11-13 05-00-00.png");
    fs::write(&shot, GNOME).unwrap();
    fs::File::options()
        .write(true)
        .open(&shot)
        .unwrap()
        .set_modified(SystemTime::now() - StdDuration::from_secs(60))
        .unwrap();
    let places = folder::Places {
        config: home.join(".config"),
        data: home.join(".local/share"),
        home: home.clone(),
        locale_dirs: Vec::new(),
        languages: Vec::new(),
    };
    let engine = Engine::open(temp.path().join("state"), places, Arc::new(SystemClock));
    let journal = Arc::new(FakeJournal {
        capability: Mutex::new(Capability::NotListed),
        asked: Mutex::new(None),
        ..FakeJournal::default()
    });
    let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
    let (handle, worker) = spawnable(
        engine,
        Arc::clone(&journal),
        paused_rx,
        temp.path().join("outbox"),
        Converter::Fixed(Err(())),
    );
    let task = tokio::spawn(worker.run());
    let doc = decode_document(&handle.count("last_30_days".to_owned()).await).unwrap();
    assert_eq!(
        doc.count,
        Some(Count {
            span: Span::Last30Days,
            n: 1
        })
    );
    assert_eq!(word(&doc), StateWord::ReadyToSetUp);
    assert!(
        journal.sent.lock().unwrap().is_empty(),
        "nothing before the confirm"
    );
    handle.confirm("last_30_days".to_owned()).await;
    let waiting = settle(&handle, |doc| doc.journal_lists == Some(false)).await;
    assert_eq!(waiting.waiting, 1, "S21: it waits on this computer");
    assert!(journal.sent.lock().unwrap().is_empty());
    // It can't go in yet, so it isn't counted and status is told it's kept.
    assert_eq!(handle.sealed_waiting(), 0);
    assert!(handle.holds_back());
    // The journal is updated and lists the capability.
    *journal.capability.lock().unwrap() = Capability::Supported;
    handle.retry().await;
    let done = settle(&handle, |doc| doc.waiting == 0 && doc.progress.is_none()).await;
    assert_eq!(done.journal_lists, Some(true));
    let sent = journal.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].2, GNOME);
    assert!(!handle.holds_back());
    handle.shutdown(task).await;
}

#[test]
fn a_returning_source_waiting_for_its_start_date_is_kept_back() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(home.join("Pictures/Screenshots")).unwrap();
    let places = folder::Places {
        config: home.join(".config"),
        data: home.join(".local/share"),
        home: home.clone(),
        locale_dirs: Vec::new(),
        languages: Vec::new(),
    };
    let mut engine = Engine::open(temp.path().join("state"), places, Arc::new(SystemClock));
    let held =
        |engine: &Engine| engine.holds_back_with_folder(Some(true), engine.folder().as_deref());
    engine.turn_on().unwrap();
    assert!(!held(&engine), "first setup has promised nothing");
    engine.confirm(Span::Last30Days).unwrap();
    assert!(!held(&engine));
    // Paired again with nothing queued: nothing new is seen until the confirm.
    engine.restart_setup().unwrap();
    assert!(held(&engine));
    engine.turn_off().unwrap();
    assert!(!held(&engine));
    engine.turn_on().unwrap();
    assert!(held(&engine));
    engine.confirm(Span::Last30Days).unwrap();
    assert!(!held(&engine));
}

#[tokio::test]
async fn an_off_that_cant_be_saved_counts_at_once_and_is_saved_later() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(home.join("Pictures/Screenshots")).unwrap();
    let state = temp.path().join("state");
    let open = || {
        let places = folder::Places {
            config: home.join(".config"),
            data: home.join(".local/share"),
            home: home.clone(),
            locale_dirs: Vec::new(),
            languages: Vec::new(),
        };
        Engine::open(state.clone(), places, Arc::new(SystemClock))
    };
    let mut engine = open();
    engine.confirm(Span::Last30Days).unwrap();
    assert!(engine.is_on());
    let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
    let (handle, mut worker) = spawnable(
        engine,
        Arc::new(FakeJournal::default()),
        paused_rx,
        temp.path().join("outbox"),
        Converter::Fixed(Err(())),
    );
    // A folder with something in it can't be replaced by a file.
    let saved = state.join("ledger.json");
    let aside = temp.path().join("aside.json");
    fs::rename(&saved, &aside).unwrap();
    fs::create_dir_all(saved.join("in-the-way")).unwrap();

    let (reply, answer) = tokio::sync::oneshot::channel();
    worker.handle(super::Command::TurnOff, reply).await;
    let off = answer.await.unwrap();
    assert_eq!(off.mode, Mode::Off);
    assert!(off.choice_unsaved);

    fs::remove_dir_all(&saved).unwrap();
    fs::rename(&aside, &saved).unwrap();
    assert!(open().is_on(), "the old choice is what is saved");
    worker.save_what_is_owed().await;
    worker.publish();
    let doc = decode_document(&handle.state_json()).unwrap();
    assert!(!doc.choice_unsaved);
    assert!(!open().is_on());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_off_still_waiting_at_quit_is_saved() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(home.join("Pictures/Screenshots")).unwrap();
    let state = temp.path().join("state");
    let open = || {
        let places = folder::Places {
            config: home.join(".config"),
            data: home.join(".local/share"),
            home: home.clone(),
            locale_dirs: Vec::new(),
            languages: Vec::new(),
        };
        Engine::open(state.clone(), places, Arc::new(SystemClock))
    };
    let mut engine = open();
    engine.confirm(Span::Last30Days).unwrap();
    let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
    let (handle, mut worker) = spawnable(
        engine,
        Arc::new(FakeJournal::default()),
        paused_rx,
        temp.path().join("outbox"),
        Converter::Fixed(Err(())),
    );
    let (reply, _answer) = tokio::sync::oneshot::channel();
    let commands = &handle.inner.as_ref().unwrap().commands;
    commands.try_send((super::Command::TurnOff, reply)).unwrap();
    worker.finish().await;
    assert!(!open().is_on());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_source_that_is_off_rests_between_looks() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let places = folder::Places {
        config: home.join(".config"),
        data: home.join(".local/share"),
        home: home.clone(),
        locale_dirs: Vec::new(),
        languages: Vec::new(),
    };
    let engine = Engine::open(temp.path().join("state"), places, Arc::new(SystemClock));
    assert!(!engine.is_on());
    let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
    let (handle, worker) = spawnable(
        engine,
        Arc::new(FakeJournal::default()),
        paused_rx,
        temp.path().join("outbox"),
        Converter::Fixed(Err(())),
    );
    let turn_count = worker.turn_count();
    let task = tokio::spawn(worker.run());
    tokio::time::sleep(StdDuration::from_millis(500)).await;
    let turns = turn_count.load(std::sync::atomic::Ordering::Acquire);
    assert!(turns <= 2, "{turns} turns in half a second");
    handle.shutdown(task).await;
}

#[tokio::test(start_paused = true)]
async fn off_screenshots_worker_parks_at_idle_wait_wakes_on_enable_and_retries_save_failed() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::Ordering;

    struct RestorePerm(PathBuf);
    impl Drop for RestorePerm {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }

    async fn wait_for_turns(counter: &std::sync::atomic::AtomicUsize, target: usize) {
        let deadline = std::time::Instant::now() + StdDuration::from_secs(5);
        while counter.load(Ordering::Acquire) < target {
            assert!(
                std::time::Instant::now() < deadline,
                "timed out waiting for worker turn {target}, saw {}",
                counter.load(Ordering::Acquire)
            );
            tokio::task::yield_now().await;
            std::thread::sleep(StdDuration::from_millis(5));
        }
        // `turn_count` increments right before `tokio::select!` with zero `.await`s
        // in between; yielding lets the single-threaded runtime register the timer.
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
    }

    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let shots_folder = home.join("Pictures/Screenshots");
    fs::create_dir_all(&shots_folder).unwrap();
    let state_dir = temp.path().join("state");
    let places = folder::Places {
        config: home.join(".config"),
        data: home.join(".local/share"),
        home: home.clone(),
        locale_dirs: Vec::new(),
        languages: Vec::new(),
    };
    let engine = Engine::open(state_dir.clone(), places, Arc::new(SystemClock));
    assert_eq!(engine.ledger().mode, Mode::NotSetUp);
    let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
    let (handle, worker) = spawnable(
        engine,
        Arc::new(FakeJournal::default()),
        paused_rx,
        temp.path().join("outbox"),
        Converter::Fixed(Err(())),
    );
    let turn_count = worker.turn_count();
    let task = tokio::spawn(worker.run());

    // (a1) Mode::NotSetUp executes 0 extra turns across 60 s of paused time.
    wait_for_turns(&turn_count, 1).await;
    let base_not_set_up = turn_count.load(Ordering::Acquire);
    for _ in 0..12 {
        tokio::time::advance(StdDuration::from_secs(5)).await;
        tokio::task::yield_now().await;
    }
    assert_eq!(
        turn_count.load(Ordering::Acquire),
        base_not_set_up,
        "Mode::NotSetUp must execute 0 extra turns across 60 s"
    );

    // (b) TurnOn wakes immediately (Mode::Choosing); Confirm transitions to Mode::On
    //     and advancing 15 s executes LOOK_EVERY (5 s) polling turns (>= 2 turns).
    let choosing = decode_document(&handle.turn_on().await).unwrap();
    assert_eq!(choosing.mode, Mode::Choosing);
    let chosen = decode_document(
        &handle
            .choose_folder(shots_folder.display().to_string())
            .await,
    )
    .unwrap();
    assert_eq!(chosen.mode, Mode::Choosing);
    let before_confirm = turn_count.load(Ordering::Acquire);
    let on_doc = decode_document(&handle.confirm("last_30_days".to_owned()).await).unwrap();
    assert_eq!(on_doc.mode, Mode::On);
    wait_for_turns(&turn_count, before_confirm + 1).await;
    let before_on_advance = turn_count.load(Ordering::Acquire);
    for step in 1..=3 {
        tokio::time::advance(StdDuration::from_secs(5)).await;
        wait_for_turns(&turn_count, before_on_advance + step).await;
    }
    let on_turns = turn_count.load(Ordering::Acquire) - before_on_advance;
    assert!(
        on_turns >= 2,
        "Mode::On must poll on LOOK_EVERY (5 s) across 15 s, saw {on_turns} extra turns"
    );

    // (a2) Mode::Off executes 0 extra turns across 60 s of paused time.
    let before_off = turn_count.load(Ordering::Acquire);
    let off_doc = decode_document(&handle.turn_off().await).unwrap();
    assert_eq!(off_doc.mode, Mode::Off);
    wait_for_turns(&turn_count, before_off + 1).await;
    let base_off = turn_count.load(Ordering::Acquire);
    for _ in 0..12 {
        tokio::time::advance(StdDuration::from_secs(5)).await;
        tokio::task::yield_now().await;
    }
    assert_eq!(
        turn_count.load(Ordering::Acquire),
        base_off,
        "Mode::Off must execute 0 extra turns across 60 s"
    );

    // (c) With save_failed == true while Mode::Off, advancing 10 s retries within 5 s;
    //     once writable and save succeeds, advancing another 60 s executes 0 extra turns.
    if rustix::process::geteuid().as_raw() != 0 {
        let _ = handle.turn_on().await;
        let _ = handle.confirm("last_30_days".to_owned()).await;
        // Make state_dir read-only so TurnOff cannot save ledger.json -> save_failed == true.
        let restore_guard = RestorePerm(state_dir.clone());
        fs::set_permissions(&state_dir, fs::Permissions::from_mode(0o555)).unwrap();
        let before_failed_off = turn_count.load(Ordering::Acquire);
        let failed_off = decode_document(&handle.turn_off().await).unwrap();
        assert_eq!(failed_off.mode, Mode::Off);
        assert!(
            failed_off.choice_unsaved,
            "read-only state_dir must fail save and set choice_unsaved"
        );
        wait_for_turns(&turn_count, before_failed_off + 1).await;
        let before_retry = turn_count.load(Ordering::Acquire);
        tokio::time::advance(StdDuration::from_secs(5)).await;
        wait_for_turns(&turn_count, before_retry + 1).await;
        assert!(
            turn_count.load(Ordering::Acquire) > before_retry,
            "save_failed while Mode::Off must retry within 5 s"
        );

        // Restore permissions so the next 5 s retry saves cleanly and returns to IDLE_WAIT.
        drop(restore_guard);
        let before_recover = turn_count.load(Ordering::Acquire);
        tokio::time::advance(StdDuration::from_secs(5)).await;
        wait_for_turns(&turn_count, before_recover + 1).await;
        let recovered = decode_document(&handle.state_json()).unwrap();
        assert!(
            !recovered.choice_unsaved,
            "recovery turn must clear save_failed / choice_unsaved"
        );
        let after_recover = turn_count.load(Ordering::Acquire);
        for _ in 0..12 {
            tokio::time::advance(StdDuration::from_secs(5)).await;
            tokio::task::yield_now().await;
        }
        assert_eq!(
            turn_count.load(Ordering::Acquire),
            after_recover,
            "after save_failed recovers while Mode::Off, worker must return to IDLE_WAIT (0 turns in 60 s)"
        );
    }

    handle.shutdown(task).await;
}

#[test]
fn configured_on_disk_reads_screenshots_ledger_under_state_dir() {
    let temp = tempfile::tempdir().unwrap();
    let state_dir = temp.path().join("state");
    assert!(!configured_on_disk(&state_dir));

    let shots_dir = state_dir.join("screenshots");
    std::fs::create_dir_all(&shots_dir).unwrap();
    for (mode, expected) in [
        ("not_set_up", false),
        ("off", false),
        ("choosing", true),
        ("on", true),
    ] {
        std::fs::write(
            shots_dir.join("ledger.json"),
            format!(r#"{{"mode":"{mode}"}}"#),
        )
        .unwrap();
        assert_eq!(configured_on_disk(&state_dir), expected, "mode={mode}");
    }
}

#[tokio::test]
async fn worker_publish_and_handle_resolve_default_folder_once_per_operation() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let shots = home.join("Pictures/Screenshots");
    fs::create_dir_all(&shots).unwrap();
    fs::create_dir_all(home.join(".config")).unwrap();
    fs::create_dir_all(home.join(".local/share")).unwrap();

    let places = folder::Places {
        config: home.join(".config"),
        data: home.join(".local/share"),
        home: home.clone(),
        locale_dirs: Vec::new(),
        languages: Vec::new(),
    };
    let engine = Engine::open(temp.path().join("state"), places, Arc::new(SystemClock));
    assert!(engine.ledger().chosen_folder.is_none());
    let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
    let (_handle, mut worker) = spawnable(
        engine,
        Arc::new(FakeJournal::default()),
        paused_rx,
        temp.path().join("outbox"),
        Converter::Fixed(Err(())),
    );

    // Worker::publish() resolves engine.folder() exactly once.
    worker.engine.as_ref().unwrap().reset_test_folder_resolves();
    let _doc = worker.publish();
    assert_eq!(worker.engine.as_ref().unwrap().test_folder_resolves(), 1);

    // TurnOn: note_folder (1) + publish (1) = 2 (0 extra resolves from handle()).
    worker.engine.as_ref().unwrap().reset_test_folder_resolves();
    let (tx, rx) = oneshot::channel();
    worker.handle(Command::TurnOn, tx).await;
    let doc = rx.await.unwrap();
    assert_eq!(doc.mode, Mode::Choosing);
    assert_eq!(worker.engine.as_ref().unwrap().test_folder_resolves(), 2);

    // Count: look() (1) + publish() (1) = 2 (0 extra resolves from handle()).
    worker.engine.as_ref().unwrap().reset_test_folder_resolves();
    let (tx, rx) = oneshot::channel();
    worker.handle(Command::Count(Span::All), tx).await;
    let _ = rx.await.unwrap();
    assert_eq!(worker.engine.as_ref().unwrap().test_folder_resolves(), 2);

    // TurnOff: 0 command resolves + publish() (1) = 1.
    worker.engine.as_ref().unwrap().reset_test_folder_resolves();
    let (tx, rx) = oneshot::channel();
    worker.handle(Command::TurnOff, tx).await;
    let doc = rx.await.unwrap();
    assert_eq!(doc.mode, Mode::Off);
    assert_eq!(worker.engine.as_ref().unwrap().test_folder_resolves(), 1);

    // Publish with folder_unreadable == true still resolves engine.folder() exactly once.
    worker.engine.as_mut().unwrap().turn_on().unwrap();
    worker.engine.as_mut().unwrap().confirm(Span::All).unwrap();
    #[cfg(unix)]
    if rustix::process::geteuid().as_raw() != 0 {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&shots, fs::Permissions::from_mode(0o000)).unwrap();
        let _ = worker.engine.as_mut().unwrap().tick_with_options(true);
        worker.engine.as_ref().unwrap().reset_test_folder_resolves();
        let doc = worker.publish();
        fs::set_permissions(&shots, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(doc.folder_unreadable);
        assert_eq!(worker.engine.as_ref().unwrap().test_folder_resolves(), 1);
    }
}
