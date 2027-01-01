// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use std::fs;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, SystemTime};

const GNOME: &[u8] = include_bytes!("../../fixtures/screenshot-gnome-50.png");
const SPECTACLE: &[u8] = include_bytes!("../../fixtures/screenshot-spectacle-6.png");
/// 2026-11-13 12:00:00 UTC.
const NOW: i64 = 1_794_571_200_000;
const HOUR: i64 = 3_600_000;

struct TestClock(AtomicI64);
impl Clock for TestClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
    fn offset_s_at(&self, _ms: i64) -> i32 {
        -7 * 3600
    }
}

struct Desk {
    _temp: tempfile::TempDir,
    home: PathBuf,
    shots: PathBuf,
    state: PathBuf,
    clock: Arc<TestClock>,
    taken_in: Arc<Mutex<Vec<String>>>,
}

impl Desk {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let shots = home.join("Pictures/Screenshots");
        fs::create_dir_all(&shots).unwrap();
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::create_dir_all(home.join(".local/share")).unwrap();
        Self {
            state: temp.path().join("state"),
            _temp: temp,
            home,
            shots,
            clock: Arc::new(TestClock(AtomicI64::new(NOW))),
            taken_in: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn engine(&self) -> Engine {
        let places = Places {
            config: self.home.join(".config"),
            data: self.home.join(".local/share"),
            home: self.home.clone(),
            locale_dirs: Vec::new(),
            languages: Vec::new(),
        };
        let mut engine = Engine::open(self.state.clone(), places, self.clock.clone());
        let taken_in = Arc::clone(&self.taken_in);
        engine.set_intake_hook(Arc::new(move |id| {
            taken_in.lock().unwrap().push(id.to_owned())
        }));
        engine
    }

    fn at(&self, ms: i64) {
        self.clock.0.store(ms, Ordering::SeqCst);
    }

    /// A GNOME screenshot taken at `ms`, made unique by a trailing chunk-free byte run.
    fn gnome(&self, name: &str, ms: i64) -> PathBuf {
        let mut bytes = GNOME.to_vec();
        bytes.extend_from_slice(name.as_bytes());
        self.write(name, &bytes, ms)
    }

    fn photo(&self, name: &str, ms: i64) -> PathBuf {
        let mut bytes = SPECTACLE.to_vec();
        bytes.extend_from_slice(name.as_bytes());
        self.write(name, &bytes, ms)
    }

    /// A Spectacle screenshot: nothing in the file, and the desktop's record naming it.
    fn spectacle(&self, name: &str, ms: i64) -> PathBuf {
        let path = self.photo(name, ms);
        let recents = self.home.join(".local/share/recently-used.xbel");
        let mut text = fs::read_to_string(&recents).unwrap_or_else(|_| {
            "<?xml version=\"1.0\"?>\n<xbel version=\"1.0\" xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\">\n</xbel>\n".to_owned()
        });
        let added = crate::local_time::rfc3339(
            &crate::local_time::fixed(
                jiff::Timestamp::from_millisecond(ms).unwrap(),
                jiff::tz::Offset::UTC,
            ),
            crate::local_time::Precision::AutoSi,
            false,
        );
        let href = url::Url::from_file_path(&path).unwrap();
        let entry = format!(
            "  <bookmark href=\"{href}\" added=\"{added}\"><info><metadata owner=\"http://freedesktop.org\"><bookmark:applications><bookmark:application name=\"org.kde.spectacle\" exec=\"spectacle %f\" count=\"1\"/></bookmark:applications></metadata></info></bookmark>\n"
        );
        text = text.replace("</xbel>", &format!("{entry}</xbel>"));
        fs::write(&recents, text).unwrap();
        path
    }

    fn write(&self, name: &str, bytes: &[u8], ms: i64) -> PathBuf {
        let path = self.shots.join(name);
        fs::write(&path, bytes).unwrap();
        let time = SystemTime::UNIX_EPOCH + Duration::from_millis(ms as u64);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(time)
            .unwrap();
        path
    }
}

fn names(engine: &Engine, state: ItemState) -> Vec<String> {
    let mut names = engine
        .ledger()
        .items
        .values()
        .filter(|item| item.state == state)
        .map(|item| {
            item.path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<Vec<_>>();
    names.sort();
    names
}

fn deliver_all(engine: &mut Engine) -> Vec<String> {
    let mut sent = Vec::new();
    while let Some(delivery) = engine.next_delivery() {
        sent.push(
            delivery
                .path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        );
        engine.record(&delivery.id, Outcome::Delivered).unwrap();
    }
    sent.sort();
    sent
}

#[test]
fn from_a_folder_of_photos_only_the_screenshots_are_counted_and_come_in() {
    let desk = Desk::new();
    desk.gnome("Screenshot From 2026-11-13 04-00-00.png", NOW - HOUR);
    desk.spectacle("Screenshot_20261113_040100.png", NOW - HOUR);
    desk.photo("IMG_2041.png", NOW - HOUR);
    desk.photo("Screenshot_20261113_040200.png", NOW - HOUR);
    desk.write("holiday.jpg", b"\xff\xd8\xff\xe0 photo", NOW - HOUR);
    desk.write("notes.txt", b"text", NOW - HOUR);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    assert_eq!(engine.count(Span::Last30Days), Some(2));
    assert!(
        engine.next_delivery().is_none(),
        "nothing goes before the confirm"
    );
    assert!(engine.confirm(Span::Last30Days).unwrap());
    assert_eq!(
        deliver_all(&mut engine),
        vec![
            "Screenshot From 2026-11-13 04-00-00.png",
            "Screenshot_20261113_040100.png"
        ]
    );
    assert_eq!(desk.taken_in.lock().unwrap().len(), 2);
}

#[test]
fn a_spectacle_screenshot_keeps_the_moment_the_desktop_recorded() {
    let desk = Desk::new();
    let saved = NOW - 3 * HOUR + 224;
    desk.spectacle("Screenshot_20261113_020000.png", saved);
    // The file's own time moved later, as a copy would move it.
    fs::File::options()
        .write(true)
        .open(desk.shots.join("Screenshot_20261113_020000.png"))
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_millis((NOW - HOUR) as u64))
        .unwrap();
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Today);
    engine.confirm(Span::Today).unwrap();
    let delivery = engine.next_delivery().unwrap();
    assert_eq!(delivery.captured_ms, saved);
    assert_eq!(delivery.taken_from, TakenFrom::Platform);
    assert_eq!(delivery.offset_s, -7 * 3600);
}

#[test]
fn screenshots_from_before_the_chosen_span_stay_out_after_the_confirm() {
    let desk = Desk::new();
    desk.gnome("recent.png", NOW - 2 * DAY_MS);
    desk.gnome("old.png", NOW - 40 * DAY_MS);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    assert_eq!(engine.count(Span::Last30Days), Some(1));
    assert_eq!(engine.count(Span::All), Some(2));
    assert_eq!(engine.count(Span::Last30Days), Some(1));
    engine.confirm(Span::Last30Days).unwrap();
    engine.tick().unwrap();
    assert_eq!(deliver_all(&mut engine), vec!["recent.png"]);
    desk.at(NOW + HOUR);
    desk.gnome("new.png", NOW + HOUR - 10_000);
    engine.tick().unwrap();
    assert_eq!(deliver_all(&mut engine), vec!["new.png"]);
}

#[test]
fn a_pause_skips_and_a_resume_starts_from_the_moment_of_resume() {
    let desk = Desk::new();
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Today);
    engine.confirm(Span::Today).unwrap();
    desk.at(NOW + 10 * 60_000);
    engine.set_paused(true).unwrap();
    desk.gnome("while-paused.png", NOW + 11 * 60_000);
    desk.at(NOW + 12 * 60_000);
    engine.tick().unwrap();
    engine.set_paused(false).unwrap();
    desk.gnome("after-resume.png", NOW + 12 * 60_000 + 1_000);
    desk.at(NOW + 13 * 60_000);
    engine.tick().unwrap();
    // The app quits and opens again: the paused window is still skipped.
    let mut engine = desk.engine();
    engine.tick().unwrap();
    assert_eq!(deliver_all(&mut engine), vec!["after-resume.png"]);
    assert_eq!(desk.taken_in.lock().unwrap().len(), 1);
}

/// Each write of the record replaces the file, so a new inode means a write.
fn record_inode(desk: &Desk) -> u64 {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(desk.state.join(LEDGER)).unwrap().ino()
}

#[test]
fn looks_that_find_nothing_new_leave_the_record_alone() {
    let desk = Desk::new();
    desk.gnome("one.png", NOW - HOUR);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Today);
    engine.confirm(Span::Today).unwrap();
    deliver_all(&mut engine);
    engine.tick().unwrap();
    let before = record_inode(&desk);
    for look in 1..=100 {
        desk.at(NOW + look * 5_000);
        engine.tick().unwrap();
    }
    assert_eq!(
        record_inode(&desk),
        before,
        "100 unchanged looks wrote the record"
    );
    assert_eq!(engine.ledger().last_checked_ms, Some(NOW + 100 * 5_000));
    // A new screenshot still lands in the record.
    desk.gnome("two.png", NOW + 400_000);
    desk.at(NOW + 101 * 5_000);
    engine.tick().unwrap();
    assert_ne!(record_inode(&desk), before);
    let reopened = desk.engine();
    assert_eq!(names(&reopened, ItemState::Waiting), vec!["two.png"]);
}

#[test]
fn what_was_taken_while_the_app_was_not_running_comes_in_once() {
    let desk = Desk::new();
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Today);
    engine.confirm(Span::Today).unwrap();
    drop(engine);
    desk.gnome("while-quit.png", NOW + 60_000);
    desk.at(NOW + 5 * 60_000);
    let mut engine = desk.engine();
    engine.tick().unwrap();
    engine.tick().unwrap();
    assert_eq!(deliver_all(&mut engine), vec!["while-quit.png"]);
    engine.tick().unwrap();
    assert!(engine.next_delivery().is_none());
}

#[test]
fn a_second_backfill_counts_only_its_own_screenshots() {
    let desk = Desk::new();
    for day in 1..=3 {
        desk.gnome(&format!("d{day}.png"), NOW - day * DAY_MS);
    }
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Last30Days);
    engine.confirm(Span::Last30Days).unwrap();
    deliver_all(&mut engine);
    assert_eq!(engine.progress(), None);
    engine.turn_off().unwrap();
    desk.gnome("d40.png", NOW - 40 * DAY_MS);
    engine.turn_on().unwrap();
    assert!(engine.ledger().returning);
    assert_eq!(engine.count(Span::All), Some(4));
    engine.confirm(Span::All).unwrap();
    assert_eq!(engine.progress(), Some((0, 4)));
    let first = engine.next_delivery().unwrap();
    engine.record(&first.id, Outcome::Delivered).unwrap();
    assert_eq!(engine.progress(), Some((1, 4)));
}

#[test]
fn a_new_pairing_asks_again_and_resends_what_the_first_journal_has() {
    let desk = Desk::new();
    desk.gnome("a.png", NOW - DAY_MS);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Last30Days);
    engine.confirm(Span::Last30Days).unwrap();
    assert_eq!(deliver_all(&mut engine), vec!["a.png"]);
    engine.restart_setup().unwrap();
    assert_eq!(engine.ledger().mode, Mode::Choosing);
    desk.gnome("b.png", NOW - 60_000);
    engine.tick().unwrap();
    assert!(
        engine.next_delivery().is_none(),
        "nothing goes until the confirm"
    );
    assert_eq!(engine.count(Span::Last30Days), Some(2));
    engine.confirm(Span::Last30Days).unwrap();
    assert_eq!(deliver_all(&mut engine), vec!["a.png", "b.png"]);
}

#[test]
fn a_new_pairing_leaves_a_source_that_is_off_alone() {
    let desk = Desk::new();
    let mut engine = desk.engine();
    engine.restart_setup().unwrap();
    assert_eq!(engine.ledger().mode, Mode::NotSetUp);
}

#[test]
fn a_screenshot_deleted_before_it_was_sent_never_goes_and_the_count_completes() {
    let desk = Desk::new();
    desk.gnome("kept.png", NOW - DAY_MS);
    let gone = desk.gnome("deleted.png", NOW - DAY_MS);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Last30Days);
    engine.confirm(Span::Last30Days).unwrap();
    fs::remove_file(gone).unwrap();
    engine.tick().unwrap();
    assert_eq!(engine.progress(), Some((1, 2)));
    assert_eq!(deliver_all(&mut engine), vec!["kept.png"]);
    assert_eq!(engine.progress(), None);
    assert_eq!(names(&engine, ItemState::Gone), vec!["deleted.png"]);
}

#[test]
fn turning_back_on_with_a_shorter_span_leaves_older_held_screenshots_out() {
    let desk = Desk::new();
    desk.gnome("old.png", NOW - 10 * DAY_MS);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Last30Days);
    engine.confirm(Span::Last30Days).unwrap();
    // The journal never took it, and the owner turns the source off and on.
    engine.turn_off().unwrap();
    engine.turn_on().unwrap();
    engine.count(Span::Today);
    engine.confirm(Span::Today).unwrap();
    assert!(engine.next_delivery().is_none());
    assert_eq!(names(&engine, ItemState::Left), vec!["old.png"]);
}

#[test]
fn a_file_still_being_written_waits_for_the_next_look() {
    let desk = Desk::new();
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Today);
    engine.confirm(Span::Today).unwrap();
    desk.gnome("fresh.png", NOW - 500);
    engine.tick().unwrap();
    assert!(engine.next_delivery().is_none());
    desk.at(NOW + 5_000);
    engine.tick().unwrap();
    assert!(engine.next_delivery().is_some());
}

#[test]
fn a_held_screenshot_waits_longer_each_time() {
    let desk = Desk::new();
    desk.gnome("a.png", NOW - HOUR);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Today);
    engine.confirm(Span::Today).unwrap();
    let delivery = engine.next_delivery().unwrap();
    engine.record(&delivery.id, Outcome::Hold).unwrap();
    assert!(engine.next_delivery().is_none());
    desk.at(NOW + 31_000);
    assert!(engine.next_delivery().is_some());
    engine.record(&delivery.id, Outcome::Hold).unwrap();
    desk.at(NOW + 62_000);
    assert!(engine.next_delivery().is_none());
    engine.retry().unwrap();
    assert!(engine.next_delivery().is_some());
}

#[test]
fn the_folder_going_after_it_was_there_is_a_fault_and_never_being_there_is_not() {
    let desk = Desk::new();
    fs::remove_dir(&desk.shots).unwrap();
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    assert_eq!(engine.count(Span::Today), Some(0));
    engine.confirm(Span::Today).unwrap();
    engine.tick().unwrap();
    assert!(!engine.folder_gone());
    fs::create_dir_all(&desk.shots).unwrap();
    engine.tick().unwrap();
    fs::remove_dir(&desk.shots).unwrap();
    engine.tick().unwrap();
    assert!(engine.folder_gone());
}

#[test]
fn each_span_is_named_as_the_window_names_it() {
    for span in Span::ALL {
        assert_eq!(Span::parse(span.as_str()), Some(span));
    }
}

#[test]
fn an_unreadable_record_starts_over_at_set_up() {
    let desk = Desk::new();
    fs::create_dir_all(&desk.state).unwrap();
    fs::write(desk.state.join(LEDGER), b"{not json").unwrap();
    assert_eq!(desk.engine().ledger().mode, Mode::NotSetUp);
}

#[test]
fn a_waiting_screenshot_is_held_while_its_file_is_settling() {
    let desk = Desk::new();
    let mut engine = desk.engine();
    let path = desk.gnome("still-saving.png", NOW - HOUR);
    engine.turn_on().unwrap();
    assert_eq!(engine.count(Span::All), Some(1));
    assert!(engine.confirm(Span::All).unwrap());

    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_millis(NOW as u64))
        .unwrap();
    engine.tick().unwrap();
    assert_eq!(engine.waiting(), 1);
    assert_eq!(engine.progress(), Some((0, 1)));
    assert!(engine.next_delivery().is_none());

    desk.at(NOW + SETTLE_MS);
    engine.tick().unwrap();
    assert!(engine.next_delivery().is_some());
}

#[test]
fn an_unreadable_folder_does_not_retire_waiting_screenshots() {
    let desk = Desk::new();
    let mut engine = desk.engine();
    desk.gnome("waiting.png", NOW - HOUR);
    engine.turn_on().unwrap();
    assert_eq!(engine.count(Span::All), Some(1));
    assert!(engine.confirm(Span::All).unwrap());

    let offline = desk.shots.with_file_name("offline");
    fs::rename(&desk.shots, &offline).unwrap();
    fs::write(&desk.shots, "not a folder").unwrap();
    engine.tick().unwrap();
    assert_eq!(engine.waiting(), 1);
    assert!(engine.next_delivery().is_none());

    fs::remove_file(&desk.shots).unwrap();
    fs::rename(offline, &desk.shots).unwrap();
    engine.tick().unwrap();
    assert_eq!(deliver_all(&mut engine), vec!["waiting.png"]);
}

#[test]
fn folder_unreadable_debounces_background_ticks_fails_fast_on_retry_and_yields_to_folder_gone() {
    use std::os::unix::fs::PermissionsExt;

    let desk = Desk::new();
    let mut engine = desk.engine();
    desk.gnome("shot.png", NOW - HOUR);
    engine.turn_on().unwrap();
    assert!(engine.confirm(Span::All).unwrap());

    // Make folder unreadable (chmod 000).
    fs::set_permissions(&desk.shots, fs::Permissions::from_mode(0o000)).unwrap();

    // First background tick stays calm; second sets folder_unreadable.
    engine.tick().unwrap();
    assert!(!engine.folder_unreadable());
    engine.tick().unwrap();
    assert!(engine.folder_unreadable());
    assert!(!engine.folder_gone());

    // Restoring permissions and calling retry() clears folder_unreadable immediately.
    fs::set_permissions(&desk.shots, fs::Permissions::from_mode(0o755)).unwrap();
    engine.retry().unwrap();
    assert!(!engine.folder_unreadable());

    // Interactive retry() fails fast on attempt 1 when unreadable.
    fs::set_permissions(&desk.shots, fs::Permissions::from_mode(0o000)).unwrap();
    engine.retry().unwrap();
    assert!(engine.folder_unreadable());

    // Deleting the folder lets folder_gone take precedence and clears folder_unreadable.
    fs::set_permissions(&desk.shots, fs::Permissions::from_mode(0o755)).unwrap();
    fs::remove_dir_all(&desk.shots).unwrap();
    engine.tick().unwrap();
    assert!(engine.folder_gone());
    assert!(!engine.folder_unreadable());
}

#[cfg(feature = "glow")]
#[test]
fn glow_screenshot_window_applies_to_later_scans() {
    let desk = Desk::new();
    let root = desk.state.parent().unwrap().join("glow");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("visibility"),
        format!("[[{},{}]]", NOW - 2 * HOUR, NOW - HOUR),
    )
    .unwrap();
    desk.gnome("before.png", NOW - 3 * HOUR);
    desk.gnome("inside.png", NOW - 2 * HOUR + 3000);
    desk.spectacle("Screenshot_20261113_020000.png", NOW - HOUR - 4000);
    desk.gnome("after.png", NOW - 6000);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    assert_eq!(engine.count(Span::Last30Days), Some(2));
    drop(engine);
    let mut engine = desk.engine();
    assert_eq!(engine.count(Span::Last30Days), Some(2));
    assert!(engine.confirm(Span::Last30Days).unwrap());
    let mut sent = deliver_all(&mut engine);
    sent.sort();
    assert_eq!(sent, vec!["after.png", "before.png"]);
}

#[test]
fn sealed_waiting_excludes_off_unsupported_journal_and_glow_excluded_items() {
    let desk = Desk::new();
    desk.gnome("before.png", NOW - 3 * HOUR);
    #[cfg(feature = "glow")]
    {
        let root = desk.state.parent().unwrap().join("glow");
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("visibility"),
            format!("[[{},{}]]", NOW - 2 * HOUR, NOW - HOUR),
        )
        .unwrap();
        desk.gnome("inside.png", NOW - 2 * HOUR + 3000);
    }
    let mut engine = desk.engine();
    assert_eq!(engine.sealed_waiting(Some(true)), 0);
    engine.turn_on().unwrap();
    assert_eq!(engine.sealed_waiting(Some(true)), 0);
    assert!(engine.confirm(Span::All).unwrap());
    // Active with supported journal counts only non-excluded waiting items.
    assert_eq!(engine.sealed_waiting(Some(true)), 1);
    // Journal unsupported -> 0.
    assert_eq!(engine.sealed_waiting(Some(false)), 0);
    // Turned off -> 0.
    engine.turn_off().unwrap();
    assert_eq!(engine.sealed_waiting(Some(true)), 0);
}

#[test]
fn gnome_marks_cache_survives_recents_changes_prunes_on_complete_and_clears_on_choose_or_retry() {
    use std::os::unix::fs::PermissionsExt;

    let desk = Desk::new();
    let p1 = desk.photo("photo-1.png", NOW - HOUR);
    let _p2 = desk.photo("photo-2.png", NOW - HOUR);
    let _p3 = desk.photo("photo-3.png", NOW - HOUR);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    assert!(engine.confirm(Span::All).unwrap());

    // Initial look already happened during confirm -> probed the 3 non-screenshot PNGs once.
    assert_eq!(engine.test_png_probes(), 3);

    // Second unchanged look hits self.readings -> 0 new probes.
    let _ = engine.look();
    assert_eq!(engine.test_png_probes(), 3);

    // Non-Spectacle xbel edit keeps parsed Recents unchanged -> negative self.readings stay intact.
    let xbel = desk.home.join(".local/share/recently-used.xbel");
    fs::write(
        &xbel,
        r#"<?xml version="1.0"?>
<xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">
  <bookmark href="file:///tmp/other.txt" added="2026-11-13T10:00:00Z"><info><metadata owner="http://freedesktop.org"><bookmark:applications><bookmark:application name="gedit" exec="gedit %u" count="1"/></bookmark:applications></metadata></info></bookmark>
</xbel>"#,
    )
    .unwrap();
    engine.reload_recents();
    assert_eq!(
        engine.readings.len(),
        3,
        "unchanged parsed Recents must keep negative readings intact"
    );
    let _ = engine.look();
    assert_eq!(engine.test_png_probes(), 3);

    // Adding a real org.kde.spectacle bookmark for a new Spectacle PNG changes Recents
    // (evicting negative self.readings), promotes the new PNG to Proof::Recent,
    // and triggers 0 PNG header probes for the 3 unchanged non-screenshot PNGs.
    let spec_path = desk.spectacle("spec-new.png", NOW - 30_000);
    engine.reload_recents();
    assert!(
        engine.readings.is_empty(),
        "changed parsed Recents must evict negative readings"
    );
    let look = engine.look();
    assert!(
        look.found
            .iter()
            .any(|f| f.path == spec_path && f.taken_from == TakenFrom::Platform),
        "new Spectacle bookmark must prove Recents actually changed"
    );
    assert_eq!(engine.test_png_probes(), 3);

    // Removing photo-1.png and completing look() prunes its gnome_marks entry.
    let removed_stamp = proof::file_stamp(&fs::metadata(&p1).unwrap());
    assert!(engine.gnome_marks.contains_key(&removed_stamp));
    fs::remove_file(&p1).unwrap();
    let _ = engine.look();
    assert!(!engine.gnome_marks.contains_key(&removed_stamp));
    assert_eq!(engine.gnome_marks.len(), 2);

    // Incomplete look() (unreadable folder) preserves gnome_marks so recovering readability
    // performs 0 PNG header probes for the remaining 2 unchanged PNGs.
    if rustix::process::geteuid().as_raw() != 0 {
        fs::set_permissions(&desk.shots, fs::Permissions::from_mode(0o000)).unwrap();
        let bad = engine.look();
        assert!(bad.incomplete);
        assert_eq!(engine.gnome_marks.len(), 2);
        fs::set_permissions(&desk.shots, fs::Permissions::from_mode(0o755)).unwrap();
        let _ = engine.look();
        assert_eq!(engine.test_png_probes(), 3);
    }

    // retry() clears gnome_marks and immediately re-probes remaining 2 non-screenshot PNGs.
    // (spec-new.png is matched by Recents before PNG probing.)
    let before_retry = engine.test_png_probes();
    engine.retry().unwrap();
    assert_eq!(engine.test_png_probes(), before_retry + 2);

    // choose_folder() clears gnome_marks.
    assert!(!engine.gnome_marks.is_empty());
    engine.choose_folder(desk.shots.clone()).unwrap();
    assert!(engine.gnome_marks.is_empty());
}

#[test]
fn gnome_marks_promotion_inode_invalidation_and_unreadable_recovery() {
    use std::os::unix::fs::PermissionsExt;

    let desk = Desk::new();
    let p = desk.photo("candidate.png", NOW - HOUR);
    let mut engine = desk.engine();
    assert!(engine.look().found.is_empty());
    assert_eq!(engine.test_png_probes(), 1);
    let orig_stamp = proof::file_stamp(&fs::metadata(&p).unwrap());
    assert_eq!(engine.gnome_marks.get(&orig_stamp), Some(&false));

    // Later appearing in recently-used.xbel promotes candidate.png to Proof::Recent
    // without recording `true` into gnome_marks.
    let xbel = desk.home.join(".local/share/recently-used.xbel");
    let href = url::Url::from_file_path(&p).unwrap();
    fs::write(
        &xbel,
        format!(
            "<?xml version=\"1.0\"?>\n<xbel version=\"1.0\" xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\">\n  <bookmark href=\"{href}\" added=\"2026-11-13T11:00:00Z\"><info><metadata owner=\"http://freedesktop.org\"><bookmark:applications><bookmark:application name=\"org.kde.spectacle\" exec=\"spectacle %f\" count=\"1\"/></bookmark:applications></metadata></info></bookmark>\n</xbel>\n"
        ),
    )
    .unwrap();
    let promoted = engine.look();
    assert_eq!(promoted.found.len(), 1);
    assert_eq!(promoted.found[0].taken_from, TakenFrom::Platform);
    assert_ne!(engine.gnome_marks.get(&orig_stamp), Some(&true));

    // Drop xbel so candidate.png is no longer Recent, then atomically replace with a
    // GNOME-marked PNG of IDENTICAL size and IDENTICAL mtime (different inode).
    fs::remove_file(&xbel).unwrap();
    let target = desk.shots.join("swap.png");
    let gnome_bytes = GNOME.to_vec();
    let mut non_gnome = gnome_bytes.clone();
    let pos = non_gnome
        .windows(16)
        .position(|w| w == b"gnome-screenshot")
        .unwrap();
    non_gnome[pos..pos + 16].copy_from_slice(b"NotGnomeTool1234");
    assert_eq!(non_gnome.len(), gnome_bytes.len());
    let ts = SystemTime::UNIX_EPOCH + Duration::from_millis((NOW - HOUR) as u64);
    fs::write(&target, &non_gnome).unwrap();
    fs::File::options()
        .write(true)
        .open(&target)
        .unwrap()
        .set_modified(ts)
        .unwrap();
    assert!(!engine.look().found.iter().any(|f| f.path == target));
    // Keep old fd open so the OS assigns a fresh inode on atomic replace.
    let _pin = fs::File::open(&target).unwrap();
    let tmp = desk.shots.join(".swap.tmp");
    fs::write(&tmp, &gnome_bytes).unwrap();
    fs::File::options()
        .write(true)
        .open(&tmp)
        .unwrap()
        .set_modified(ts)
        .unwrap();
    fs::rename(&tmp, &target).unwrap();
    let after_swap = engine.look();
    assert!(
        after_swap
            .found
            .iter()
            .any(|f| f.path == target && f.taken_from == TakenFrom::File),
        "new inode with identical size+mtime must invalidate both readings and gnome_marks"
    );

    // Unreadable .png error is never cached and recovers once readable.
    if rustix::process::geteuid().as_raw() != 0 {
        let locked = desk.gnome("locked.png", NOW - HOUR);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let locked_stamp = proof::file_stamp(&fs::metadata(&locked).unwrap());
        let l1 = engine.look();
        assert!(l1.deferred.contains(&locked));
        assert!(!engine.gnome_marks.contains_key(&locked_stamp));
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
        let l2 = engine.look();
        assert!(l2.found.iter().any(|f| f.path == locked));
    }
}

#[test]
fn reload_recents_handles_same_size_mtime_inode_swap_not_found_and_transient_error() {
    use std::os::unix::fs::PermissionsExt;

    let desk = Desk::new();
    let p1 = desk.photo("s1.png", NOW - HOUR);
    let p2 = desk.photo("s2.png", NOW - HOUR);
    let xbel = desk.home.join(".local/share/recently-used.xbel");
    let make_doc = |p: &Path| {
        let href = url::Url::from_file_path(p).unwrap();
        format!(
            "<?xml version=\"1.0\"?>\n<xbel version=\"1.0\" xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\">\n  <bookmark href=\"{href}\" added=\"2026-11-13T11:00:00Z\"><info><metadata owner=\"http://freedesktop.org\"><bookmark:applications><bookmark:application name=\"org.kde.spectacle\" exec=\"spectacle %f\" count=\"1\"/></bookmark:applications></metadata></info></bookmark>\n</xbel>\n"
        )
    };
    let doc1 = make_doc(&p1);
    let doc2 = make_doc(&p2);
    assert_eq!(doc1.len(), doc2.len());
    let ts = SystemTime::UNIX_EPOCH + Duration::from_millis((NOW - HOUR) as u64);
    fs::write(&xbel, &doc1).unwrap();
    fs::File::options()
        .write(true)
        .open(&xbel)
        .unwrap()
        .set_modified(ts)
        .unwrap();

    let mut engine = desk.engine();
    let l1 = engine.look();
    assert!(l1.found.iter().any(|f| f.path == p1));
    assert!(!l1.found.iter().any(|f| f.path == p2));

    // Atomic replacement with identical size + mtime (new inode) must reload.
    let _pin = fs::File::open(&xbel).unwrap();
    let tmp = desk.home.join(".local/share/.xbel.tmp");
    fs::write(&tmp, &doc2).unwrap();
    fs::File::options()
        .write(true)
        .open(&tmp)
        .unwrap()
        .set_modified(ts)
        .unwrap();
    fs::rename(&tmp, &xbel).unwrap();
    let l2 = engine.look();
    assert!(l2.found.iter().any(|f| f.path == p2));

    // Transient unreadable error does not pin empty Recents as seen; recovers cleanly
    // for a previously-unproven file `p3` (not already cached as `found: Some` in readings).
    if rustix::process::geteuid().as_raw() != 0 {
        let p3 = desk.photo("s3.png", NOW - HOUR);
        assert!(!engine.look().found.iter().any(|f| f.path == p3));
        let doc3 = make_doc(&p3);
        let _pin2 = fs::File::open(&xbel).unwrap();
        let tmp2 = desk.home.join(".local/share/.xbel2.tmp");
        fs::write(&tmp2, &doc3).unwrap();
        fs::set_permissions(&tmp2, fs::Permissions::from_mode(0o000)).unwrap();
        fs::rename(&tmp2, &xbel).unwrap();
        let while_unreadable = engine.look();
        assert!(!while_unreadable.found.iter().any(|f| f.path == p3));
        assert!(engine.recents_seen.is_none());
        fs::set_permissions(&xbel, fs::Permissions::from_mode(0o644)).unwrap();
        let l3 = engine.look();
        assert!(engine.recents.saved_ms(&p3).is_some());
        assert!(l3.found.iter().any(|f| f.path == p3));
    }

    // NotFound clears recents cleanly.
    fs::remove_file(&xbel).unwrap();
    let _ = engine.look();
    assert_eq!(engine.recents, Recents::default());
    assert!(engine.recents_seen.is_none());
}

#[test]
fn waiting_recent_screenshot_stays_waiting_after_xbel_rotates_out() {
    let desk = Desk::new();
    let path = desk.spectacle("spec-keep.png", NOW - HOUR);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    assert!(engine.confirm(Span::All).unwrap());
    assert_eq!(names(&engine, ItemState::Waiting), vec!["spec-keep.png"]);

    // xbel drops the bookmark while the file remains untouched on disk.
    let xbel = desk.home.join(".local/share/recently-used.xbel");
    fs::write(
        &xbel,
        "<?xml version=\"1.0\"?>\n<xbel version=\"1.0\" xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\"></xbel>\n",
    )
    .unwrap();
    engine.tick().unwrap();
    assert!(path.exists());
    assert_eq!(names(&engine, ItemState::Waiting), vec!["spec-keep.png"]);
}

#[cfg(feature = "glow")]
#[test]
fn glow_visibility_is_loaded_lazily_and_at_most_once_per_look_sealed_waiting_and_next_delivery() {
    let desk = Desk::new();
    let root = desk.state.parent().unwrap().join("glow");
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("visibility"),
        format!("[[{},{}]]", NOW - 2 * HOUR, NOW - HOUR),
    )
    .unwrap();

    // 1. Folder of only non-screenshots: Engine::look performs 0 visibility reads.
    desk.photo("plain-1.png", NOW - 3 * HOUR);
    desk.photo("plain-2.png", NOW - 3 * HOUR);
    let mut engine = desk.engine();
    crate::glow::visibility::reset_test_read_count(&desk.state);
    assert!(engine.look().found.is_empty());
    assert_eq!(crate::glow::visibility::test_read_count(&desk.state), 0);

    // 2. Multiple proven screenshots (one excluded, two kept):
    //    cold look() performs EXACTLY 1 read, and readings-hit look() performs EXACTLY 1 read.
    desk.gnome("kept-1.png", NOW - 3 * HOUR);
    desk.gnome("excluded.png", NOW - 2 * HOUR + 5_000);
    desk.gnome("kept-2.png", NOW - 10_000);
    crate::glow::visibility::reset_test_read_count(&desk.state);
    let cold = engine.look();
    assert_eq!(cold.found.len(), 2);
    assert!(!cold.found.iter().any(|f| f.path.ends_with("excluded.png")));
    assert_eq!(crate::glow::visibility::test_read_count(&desk.state), 1);

    crate::glow::visibility::reset_test_read_count(&desk.state);
    let warm = engine.look();
    assert_eq!(warm.found.len(), 2);
    assert_eq!(crate::glow::visibility::test_read_count(&desk.state), 1);

    // 3. sealed_waiting() and next_delivery():
    //    Start with visibility clear to admit all 3 screenshots as Waiting, then write visibility
    //    covering excluded.png so sealed_waiting and next_delivery filter one out and keep two.
    fs::remove_file(root.join("visibility")).unwrap();
    engine.turn_on().unwrap();
    assert!(engine.confirm(Span::All).unwrap());
    assert_eq!(engine.waiting(), 3);

    fs::write(
        root.join("visibility"),
        format!("[[{},{}]]", NOW - 2 * HOUR, NOW - HOUR),
    )
    .unwrap();
    crate::glow::visibility::reset_test_read_count(&desk.state);
    assert_eq!(engine.sealed_waiting(Some(true)), 2);
    assert_eq!(crate::glow::visibility::test_read_count(&desk.state), 1);

    crate::glow::visibility::reset_test_read_count(&desk.state);
    let next = engine.next_delivery().unwrap();
    assert!(next.path.ends_with("kept-2.png"));
    assert_eq!(crate::glow::visibility::test_read_count(&desk.state), 1);

    // Defer all waiting items -> next_delivery performs 0 reads.
    let waiting_paths: Vec<PathBuf> = engine
        .ledger()
        .items
        .values()
        .map(|it| it.path.clone())
        .collect();
    engine.deferred = waiting_paths.into_iter().collect();
    crate::glow::visibility::reset_test_read_count(&desk.state);
    assert!(engine.next_delivery().is_none());
    assert_eq!(crate::glow::visibility::test_read_count(&desk.state), 0);
    engine.deferred.clear();

    // Hold all waiting items into future retry_at_ms -> next_delivery performs 0 reads.
    let ids: Vec<String> = engine.ledger().items.keys().cloned().collect();
    for id in &ids {
        engine.record(id, Outcome::Hold).unwrap();
    }
    crate::glow::visibility::reset_test_read_count(&desk.state);
    assert!(engine.next_delivery().is_none());
    assert_eq!(crate::glow::visibility::test_read_count(&desk.state), 0);

    // Mark all items Delivered -> sealed_waiting and next_delivery both perform 0 reads.
    for id in &ids {
        engine.record(id, Outcome::Delivered).unwrap();
    }
    crate::glow::visibility::reset_test_read_count(&desk.state);
    assert_eq!(engine.sealed_waiting(Some(true)), 0);
    assert!(engine.next_delivery().is_none());
    assert_eq!(crate::glow::visibility::test_read_count(&desk.state), 0);
}

#[test]
fn ledger_dirty_gate_skips_noop_ticks_and_persists_every_mutation_across_reopen() {
    use std::os::unix::fs::MetadataExt;

    let desk = Desk::new();
    let shot_a = desk.gnome("a.png", NOW - HOUR);
    let shot_b = desk.gnome("b.png", NOW - 30_000);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    assert!(engine.confirm(Span::All).unwrap());
    // Deliver a.png, leave b.png Waiting with retry_at_ms set.
    let id_a = engine
        .ledger()
        .items
        .iter()
        .find(|(_, it)| it.path == shot_a)
        .unwrap()
        .0
        .clone();
    let id_b = engine
        .ledger()
        .items
        .iter()
        .find(|(_, it)| it.path == shot_b)
        .unwrap()
        .0
        .clone();
    engine.record(&id_a, Outcome::Delivered).unwrap();
    engine.record(&id_b, Outcome::Hold).unwrap();
    drop(engine);

    // Reopen valid v == 1 ledger: no-op tick performs 0 serializations and 0 writes (inode unchanged).
    let ledger_path = desk.state.join(LEDGER);
    let _pin = fs::File::open(&ledger_path).unwrap();
    let ino_before = fs::metadata(&ledger_path).unwrap().ino();
    let mut engine = desk.engine();
    engine.tick().unwrap();
    assert_eq!(engine.test_ledger_serializations(), 0);
    assert_eq!(fs::metadata(&ledger_path).unwrap().ino(), ino_before);

    // Engine::retry() clears retry_at_ms -> persists across reopen.
    engine.retry().unwrap();
    assert!(engine.test_ledger_serializations() >= 1);
    let reopened = desk.engine();
    assert_eq!(reopened.ledger().items[&id_b].retry_at_ms, None);

    // Idempotent retry() (no retry_at_ms set) followed by no-op tick() -> 0 serializations.
    let mut engine = desk.engine();
    engine.retry().unwrap();
    assert_eq!(engine.test_ledger_serializations(), 0);
    engine.tick().unwrap();
    assert_eq!(engine.test_ledger_serializations(), 0);

    // Renaming a tracked screenshot persists item.path across reopen.
    let renamed = desk.shots.join("a-renamed.png");
    fs::rename(&shot_a, &renamed).unwrap();
    engine.tick().unwrap();
    let reopened = desk.engine();
    assert_eq!(reopened.ledger().items[&id_a].path, renamed);

    // Deleting a Waiting screenshot persists ItemState::Gone across reopen.
    fs::remove_file(&shot_b).unwrap();
    engine.tick().unwrap();
    let reopened = desk.engine();
    assert_eq!(reopened.ledger().items[&id_b].state, ItemState::Gone);

    // Simulated save() failure keeps ledger_dirty == true so the next tick retries and persists.
    let mut engine = desk.engine();
    engine.fail_next_save.set(true);
    assert!(engine.set_paused(true).is_err());
    assert!(engine.ledger_dirty);
    engine.tick().unwrap();
    assert!(!engine.ledger_dirty);
    let reopened = desk.engine();
    assert!(reopened.ledger().paused_since_ms.is_some());

    // Flipping folder_seen false -> true persists across reopen.
    let mut raw: Ledger = serde_json::from_slice(&fs::read(&ledger_path).unwrap()).unwrap();
    raw.folder_seen = false;
    fs::write(&ledger_path, serde_json::to_vec(&raw).unwrap()).unwrap();
    let mut engine = desk.engine();
    assert!(!engine.ledger().folder_seen);
    engine.tick().unwrap();
    let reopened = desk.engine();
    assert!(reopened.ledger().folder_seen);

    // Idempotent turn_off() when already Off leaves ledger_dirty == false.
    let mut engine = desk.engine();
    engine.turn_off().unwrap();
    let mut engine = desk.engine();
    engine.turn_off().unwrap();
    assert_eq!(engine.test_ledger_serializations(), 0);
}

#[test]
fn cant_come_in_survives_recents_rotation_and_clears_on_delete_replace_or_restart_setup() {
    let desk = Desk::new();
    let shot = desk.spectacle("kde.png", NOW - HOUR);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.count(Span::Last30Days);
    engine.confirm(Span::Last30Days).unwrap();

    let delivery = engine.next_delivery().unwrap();
    engine.record(&delivery.id, Outcome::CantComeIn).unwrap();
    assert!(engine.has_refused());
    assert_eq!(engine.cant_come_in(), 1);

    // Simulate KDE recently-used.xbel rotation + daemon reopen: file is still on
    // disk unchanged, so CantComeIn MUST remain instead of false-clearing.
    fs::remove_file(desk.home.join(".local/share/recently-used.xbel")).unwrap();
    let mut engine = desk.engine();
    engine.tick().unwrap();
    assert!(engine.has_refused());
    assert_eq!(engine.cant_come_in(), 1);
    assert_eq!(
        engine.ledger().items[&delivery.id].state,
        ItemState::CantComeIn
    );

    // Deleting the refused screenshot transitions CantComeIn -> Gone and clears has_refused.
    fs::remove_file(&shot).unwrap();
    engine.tick().unwrap();
    assert!(!engine.has_refused());
    assert_eq!(engine.cant_come_in(), 0);
    assert_eq!(engine.ledger().items[&delivery.id].state, ItemState::Gone);

    // Replacing a CantComeIn file's bytes on disk transitions the old entry to Gone.
    let shot2 = desk.spectacle("kde2.png", NOW - 30 * 60_000);
    engine.tick().unwrap();
    let delivery2 = engine.next_delivery().unwrap();
    engine.record(&delivery2.id, Outcome::CantComeIn).unwrap();
    assert!(engine.has_refused());
    fs::remove_file(desk.home.join(".local/share/recently-used.xbel")).unwrap();
    desk.write("kde2.png", b"replaced-bytes", NOW - 20 * 60_000);
    engine.tick().unwrap();
    assert!(!engine.has_refused());
    assert_eq!(engine.ledger().items[&delivery2.id].state, ItemState::Gone);

    // Re-pairing via restart_setup clears prior journal's CantComeIn even while the file remains.
    let _shot3 = desk.gnome("gnome3.png", NOW - 10 * 60_000);
    engine.tick().unwrap();
    let delivery3 = engine.next_delivery().unwrap();
    engine.record(&delivery3.id, Outcome::CantComeIn).unwrap();
    assert!(engine.has_refused());
    engine.restart_setup().unwrap();
    assert!(!engine.has_refused());
    assert_eq!(engine.cant_come_in(), 0);
    assert!(shot2.exists());
}

#[cfg(unix)]
#[test]
fn unreadable_screenshot_sets_has_refused_and_clears_when_removed_or_off() {
    use std::os::unix::fs::PermissionsExt;

    let desk = Desk::new();
    let probe = desk.shots.join("perm-probe");
    fs::write(&probe, b"x").unwrap();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o000)).unwrap();
    let enforced = fs::read(&probe).is_err();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o600)).unwrap();
    fs::remove_file(&probe).unwrap();
    if !enforced {
        return;
    }

    let shot = desk.spectacle("locked.png", NOW - HOUR);
    let mut engine = desk.engine();
    engine.turn_on().unwrap();
    engine.confirm(Span::Last30Days).unwrap();
    assert_eq!(deliver_all(&mut engine), vec!["locked.png"]);
    assert!(!engine.has_refused());

    // Make a new Spectacle screenshot unreadable on disk.
    let unreadable = desk.spectacle("unreadable.png", NOW - 10 * 60_000);
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
    engine.tick().unwrap();
    assert_eq!(engine.unreadable(), 1);
    assert!(engine.has_refused());

    // Turning off clears has_refused immediately.
    engine.turn_off().unwrap();
    assert!(!engine.has_refused());

    // Turning back on and removing the unreadable file clears has_refused.
    engine.turn_on().unwrap();
    engine.confirm(Span::Last30Days).unwrap();
    engine.tick().unwrap();
    assert!(engine.has_refused());
    fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o600)).unwrap();
    fs::remove_file(&unreadable).unwrap();
    engine.tick().unwrap();
    assert_eq!(engine.unreadable(), 0);
    assert!(!engine.has_refused());
    assert!(shot.exists());
}
