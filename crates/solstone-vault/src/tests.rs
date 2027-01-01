// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The engine's rules, end to end against real files and an injected clock.

use crate::{
    Answer, Change, Clock, Delivery, Engine, Line, ListedVault, Phase, ScanOutcome, Stamp, State,
    engine::{self, TurnOnError},
    table::Table,
    wire,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const OFFSET: i32 = -7 * 3600;

/// 2026-11-08T09:30:00-07:00, the morning most tests start.
const T0: i64 = 1_794_155_400_000;

#[derive(Clone)]
struct TestClock(Arc<AtomicI64>);

impl TestClock {
    fn at(ms: i64) -> Self {
        Self(Arc::new(AtomicI64::new(ms)))
    }
    fn set(&self, ms: i64) {
        self.0.store(ms, Ordering::SeqCst);
    }
    fn advance_s(&self, seconds: i64) {
        self.0.fetch_add(seconds * 1000, Ordering::SeqCst);
    }
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

impl Clock for TestClock {
    fn now_ms(&self) -> i64 {
        self.now()
    }
    fn offset_s_at(&self, _ms: i64) -> i32 {
        OFFSET
    }
}

struct Harness {
    _temp: tempfile::TempDir,
    root: PathBuf,
    vault: PathBuf,
    clock: TestClock,
    engine: Engine,
}

impl Harness {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("state");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let clock = TestClock::at(T0);
        let engine = Engine::open(root.clone(), Arc::new(clock.clone())).unwrap();
        Self {
            _temp: temp,
            root,
            vault,
            clock,
            engine,
        }
    }

    fn turned_on() -> Self {
        let mut harness = Self::new();
        harness.engine.turn_on(&harness.vault).unwrap();
        harness.engine.apply_vault_list(&[]).unwrap();
        assert_eq!(harness.engine.phase(), Some(&Phase::Active));
        harness
    }

    fn write(&self, relative: &str, text: &str, mtime_ms: i64) {
        write_with_mtime(&self.vault.join(relative), text, mtime_ms);
    }

    fn scan(&mut self) -> ScanOutcome {
        self.engine.scan(&AtomicBool::new(false)).unwrap()
    }

    fn close_due(&mut self) -> usize {
        self.engine.close_due_windows(10_000).unwrap()
    }

    /// Close every due window and deliver it all as `Delivered`, returning the
    /// lines per file in delivery order.
    fn deliver_all(&mut self) -> Vec<(Delivery, Vec<Line>)> {
        self.close_due();
        let mut delivered = Vec::new();
        while let Some(delivery) = self.engine.next_delivery() {
            let lines = read_lines(&delivery.path);
            self.engine
                .record_answer(&delivery, Answer::Delivered)
                .unwrap();
            delivered.push((delivery, lines));
        }
        delivered
    }

    fn status(&self) -> engine::Status {
        self.engine.status(false, Some(true))
    }
}

fn read_lines(path: &Path) -> Vec<Line> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn write_with_mtime(path: &Path, text: &str, mtime_ms: i64) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
    set_mtime(path, mtime_ms);
}

fn set_mtime(path: &Path, mtime_ms: i64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_millis(mtime_ms as u64))
        .unwrap();
}

fn line_for<'a>(delivered: &'a [(Delivery, Vec<Line>)], path: &str) -> Vec<&'a Line> {
    delivered
        .iter()
        .flat_map(|(_, lines)| lines.iter())
        .filter(|line| line.path == path)
        .collect()
}

fn rfc(ms: i64) -> String {
    Stamp::new(ms, OFFSET).rfc3339()
}

#[test]
fn the_engine_reproduces_the_golden_file_from_real_notes() {
    let mut h = Harness::turned_on();
    // Settle two notes first: their first sight goes in an earlier window.
    h.write("inbox/old idea.md", "an old idea\n", T0 - 600_000);
    h.write("inbox/Alex.md", "Alex.\n", T0 - 600_000);
    h.scan();
    h.clock.set(T0 + 6 * 60_000); // 09:36, the first-sight window has closed
    let first = h.deliver_all();
    assert_eq!(first.len(), 1, "first sight of two notes in one window");

    // 09:42:33: an edit, mtime 09:42:10.
    h.clock.set(T0 + 12 * 60_000 + 33_000);
    h.write(
        "daily/2026-11-08.md",
        "---\ntags: [walk]\n---\nMet Alex by the river.\n",
        T0 + 12 * 60_000 + 10_000,
    );
    h.scan();

    // 09:43:33: a move with an edit, mtime 09:43:02.
    h.clock.set(T0 + 13 * 60_000 + 33_000);
    fs::create_dir_all(h.vault.join("people")).unwrap();
    fs::rename(
        h.vault.join("inbox/Alex.md"),
        h.vault.join("people/Alex Rivera.md"),
    )
    .unwrap();
    h.write(
        "people/Alex Rivera.md",
        "Alex likes rivers.\n",
        T0 + 13 * 60_000 + 2_000,
    );
    h.scan();

    // 09:44:33: a delete first seen; confirmed by the next scan, stamped first-seen.
    h.clock.set(T0 + 14 * 60_000 + 33_000);
    fs::remove_file(h.vault.join("inbox/old idea.md")).unwrap();
    h.scan();
    h.clock.set(T0 + 15 * 60_000 + 33_000);
    h.scan();

    // 09:46:30: the 09:40 window closes.
    h.clock.set(T0 + 16 * 60_000 + 30_000);
    h.close_due();
    let delivery = h.engine.next_delivery().expect("the golden window");
    assert_eq!(delivery.window.day, "20261108");
    assert_eq!(delivery.window.segment, "094000_300");
    assert_eq!(
        delivery.name,
        "obsidian_3e100d06fb18b4f45302cb3cf2cad1881e7183360649f0543ce4acf565b9f81e.jsonl"
    );
    let expected = concat!(
        r#"{"change":"changed","changed_at":"2026-11-08T09:42:10-07:00","content_hash":"f0b347123a86bae3e1d4d8c48a7f0430bed090b37d8ed1873a63a97c0b13dfa9","observed_at":"2026-11-08T09:42:33-07:00","path":"daily/2026-11-08.md","previous_path":null,"text":"---\ntags: [walk]\n---\nMet Alex by the river.\n","v":1,"vault":"Notes"}"#,
        "\n",
        r#"{"change":"removed","changed_at":"2026-11-08T09:44:33-07:00","content_hash":null,"observed_at":"2026-11-08T09:44:33-07:00","path":"inbox/old idea.md","previous_path":null,"text":null,"v":1,"vault":"Notes"}"#,
        "\n",
        r#"{"change":"renamed","changed_at":"2026-11-08T09:43:02-07:00","content_hash":"14fece546a747b07dec10e2658310b2d224447158a8c6e1b3a65d467b9de22a3","observed_at":"2026-11-08T09:43:33-07:00","path":"people/Alex Rivera.md","previous_path":"inbox/Alex.md","text":"Alex likes rivers.\n","v":1,"vault":"Notes"}"#,
        "\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&fs::read(&delivery.path).unwrap()),
        expected
    );
}

#[test]
fn a_first_scan_brings_in_every_note_at_its_mtime_with_progress() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.write("sub/b.MD", "beta", T0 - 7_200_000);
    h.write("skip.txt", "nope", T0 - 7_200_000);
    assert_eq!(h.scan(), ScanOutcome::Done);
    let status = h.status();
    assert_eq!(status.state, State::On);
    assert_eq!(status.waiting, 2);
    let sync = status.first_sync.expect("first sync in progress");
    assert_eq!((sync.sent, sync.found), (0, 2));
    assert!(status.last_checked_ms.is_some());

    h.clock.advance_s(1);
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 2, "two windows");
    let a = line_for(&delivered, "a.md");
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].change, Change::Changed);
    assert_eq!(a[0].changed_at, rfc(T0 - 3_600_000));
    assert_eq!(a[0].observed_at, rfc(T0));
    assert_eq!(a[0].text.as_deref(), Some("alpha"));
    assert_eq!(
        a[0].content_hash.as_deref(),
        Some(wire::sha256_hex(b"alpha").as_str())
    );

    let status = h.status();
    assert_eq!(status.waiting, 0);
    assert!(
        status.first_sync.is_none(),
        "first sync completes once everything has gone"
    );
}

#[test]
fn delivery_is_oldest_window_first() {
    let mut h = Harness::turned_on();
    h.write("newer.md", "n", T0 - 900_000);
    h.write("oldest.md", "o", T0 - 9_000_000);
    h.write("middle.md", "m", T0 - 1_800_000);
    h.scan();
    h.clock.advance_s(1);
    let delivered = h.deliver_all();
    let order: Vec<&str> = delivered
        .iter()
        .map(|(_, lines)| lines[0].path.as_str())
        .collect();
    assert_eq!(order, vec!["oldest.md", "middle.md", "newer.md"]);
}

#[test]
fn an_unchanged_note_is_never_read_again() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    // Make the note unreadable: a read would fail, but matching mtime+size means no read.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(h.vault.join("a.md"), fs::Permissions::from_mode(0o000)).unwrap();
    }
    h.clock.advance_s(60);
    h.scan();
    assert_eq!(h.status().waiting, 0);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(h.vault.join("a.md"), fs::Permissions::from_mode(0o600)).unwrap();
    }
}

#[test]
fn a_new_mtime_with_the_same_content_only_updates_the_row() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.write("a.md", "alpha", T0);
    h.clock.advance_s(60);
    h.scan();
    assert_eq!(h.status().waiting, 0, "only the row moved");
    let table = Table::load(&h.root.join("tables").join(table_name(&h))).unwrap();
    assert_eq!(table.rows["a.md"].mtime_ms, T0);
}

fn table_name(h: &Harness) -> String {
    let root = h.vault.to_str().unwrap();
    format!("{}.json", &wire::sha256_hex(root.as_bytes())[..16])
}

#[cfg(unix)]
#[test]
fn a_rename_pairs_by_file_id_even_with_new_content() {
    let mut h = Harness::turned_on();
    h.write("a.md", "before", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    h.clock.advance_s(600);
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    // Same inode, different bytes.
    fs::write(h.vault.join("b.md"), "after").unwrap();
    h.scan();
    h.clock.advance_s(400);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "b.md");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Renamed);
    assert_eq!(lines[0].previous_path.as_deref(), Some("a.md"));
    assert_eq!(lines[0].text.as_deref(), Some("after"));
    assert!(
        line_for(&delivered, "a.md").is_empty(),
        "no delete for a.md"
    );
    assert_eq!(h.status().waiting, 0);
}

#[test]
fn a_rename_that_loses_the_file_id_pairs_by_content() {
    // A sync tool's delete-then-create: a different file with the same text.
    let mut h = Harness::turned_on();
    h.write("old.md", "same words", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    h.clock.advance_s(600);
    let observed_time = h.clock.now();
    let moved_mtime = T0 - 3_000_000; // an arbitrary, older time from the sync tool
    fs::remove_file(h.vault.join("old.md")).unwrap();
    h.write("moved/new.md", "same words", moved_mtime);
    h.scan();
    h.clock.advance_s(400);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "moved/new.md");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Renamed);
    assert_eq!(lines[0].previous_path.as_deref(), Some("old.md"));
    // Content unchanged: a rename is stamped at the observed time.
    assert_eq!(lines[0].changed_at, rfc(observed_time));
    assert!(line_for(&delivered, "old.md").is_empty());
}

/// One note to rename and one that links to it, settled by a scan at 09:39:30.
fn settled_for_a_rename() -> Harness {
    let mut h = Harness::turned_on();
    h.write("a.md", "stays the same", T0 - 3_600_000);
    h.write("links.md", "see [[a]]", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.clock.set(T0 + 9 * 60_000 + 30_000);
    h.scan();
    h
}

#[test]
fn a_rename_lands_at_or_before_the_edits_made_for_it() {
    let mut h = settled_for_a_rename();
    // Obsidian rewrites the link at 09:39:50, in the 09:35 window. The scan that
    // sees both comes at 09:40:20, in the 09:40 window.
    let edit = T0 + 9 * 60_000 + 50_000;
    let observed = T0 + 10 * 60_000 + 20_000;
    h.clock.set(observed);
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.write("links.md", "see [[b]]", edit);
    h.scan();

    h.clock.set(T0 + 20 * 60_000);
    let delivered = h.deliver_all();
    let renamed = line_for(&delivered, "b.md");
    let linked = line_for(&delivered, "links.md");
    assert_eq!(renamed.len(), 1);
    assert_eq!(renamed[0].change, Change::Renamed);
    assert_eq!(
        renamed[0].changed_at,
        rfc(edit),
        "at the edit, not the scan"
    );
    assert_eq!(renamed[0].observed_at, rfc(observed));
    assert!(renamed[0].changed_at <= linked[0].changed_at);
    let window = Stamp::new(edit, OFFSET).window();
    assert_eq!(window.segment, "093500_300");
    let same_file = delivered
        .iter()
        .find(|(delivery, _)| delivery.window == window)
        .expect("the earlier window");
    assert_eq!(
        same_file.1.len(),
        2,
        "rename and edit reach the journal together"
    );
}

#[test]
fn a_rename_takes_the_earliest_of_several_changed_notes() {
    let mut h = settled_for_a_rename();
    let earlier = T0 + 9 * 60_000 + 40_000;
    h.clock.set(T0 + 10 * 60_000 + 20_000);
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.write("links.md", "see [[b]]", T0 + 10 * 60_000);
    h.write("new.md", "a new note", earlier);
    h.scan();
    h.clock.set(T0 + 20 * 60_000);
    let delivered = h.deliver_all();
    assert_eq!(line_for(&delivered, "b.md")[0].changed_at, rfc(earlier));
}

#[test]
fn a_rename_ignores_mtimes_not_newer_than_the_previous_scan_or_in_the_future() {
    let mut h = settled_for_a_rename();
    let observed = T0 + 10 * 60_000 + 20_000;
    h.clock.set(observed);
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    // Older than the 09:39:30 scan, as a sync tool can leave it.
    h.write("links.md", "see [[b]]", T0 + 5 * 60_000);
    h.write("later.md", "from a fast clock", observed + 86_400_000);
    h.scan();
    h.clock.set(T0 + 20 * 60_000);
    let delivered = h.deliver_all();
    assert_eq!(
        line_for(&delivered, "b.md")[0].changed_at,
        rfc(observed),
        "no qualifying edit: the observed time"
    );
}

#[test]
fn the_previous_scan_time_survives_the_app_being_off() {
    let mut h = settled_for_a_rename();
    h.engine.turn_off().unwrap();
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();

    let edit = T0 + 60 * 60_000;
    let observed = T0 + 90 * 60_000;
    h.clock.set(observed);
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.write("links.md", "see [[b]]", edit);
    h.engine.turn_on(&h.vault).unwrap();
    h.scan();
    h.clock.set(observed + 10 * 60_000);
    let delivered = h.deliver_all();
    assert_eq!(
        line_for(&delivered, "b.md")[0].changed_at,
        rfc(edit),
        "only a remembered previous scan lets the edit qualify"
    );
}

#[test]
fn a_delete_waits_one_scan_and_is_stamped_when_first_seen_missing() {
    let mut h = Harness::turned_on();
    h.write("gone.md", "bye", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    h.clock.advance_s(600);
    fs::remove_file(h.vault.join("gone.md")).unwrap();
    let first_missing = h.clock.now();
    h.scan();
    assert_eq!(h.status().waiting, 0, "held: nothing reported yet");

    h.clock.advance_s(60);
    h.scan();
    assert_eq!(h.status().waiting, 1, "the next scan confirms it");
    h.clock.advance_s(400);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "gone.md");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].changed_at, rfc(first_missing));
    assert_eq!(lines[0].observed_at, rfc(first_missing));
    assert_eq!(lines[0].text, None);
    assert_eq!(lines[0].content_hash, None);
}

#[test]
fn a_delete_then_create_never_reads_as_a_delete() {
    let mut h = Harness::turned_on();
    h.write("note.md", "body", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    h.clock.advance_s(600);
    fs::remove_file(h.vault.join("note.md")).unwrap();
    h.scan();
    // By the next scan a new path holds the same text.
    h.clock.advance_s(60);
    h.write("elsewhere/note.md", "body", h.clock.now());
    h.scan();
    h.clock.advance_s(400);
    let delivered = h.deliver_all();
    assert!(line_for(&delivered, "note.md").is_empty());
    let lines = line_for(&delivered, "elsewhere/note.md");
    assert_eq!(lines[0].change, Change::Renamed);
    assert_eq!(lines[0].previous_path.as_deref(), Some("note.md"));
}

#[test]
fn a_held_delete_returning_means_nothing_happened() {
    let mut h = Harness::turned_on();
    h.write("back.md", "same", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    h.clock.advance_s(600);
    fs::remove_file(h.vault.join("back.md")).unwrap();
    h.scan();
    h.clock.advance_s(60);
    h.write("back.md", "same", T0 - 3_600_000);
    h.scan();
    assert_eq!(h.status().waiting, 0);
    let table = Table::load(&h.root.join("tables").join(table_name(&h))).unwrap();
    assert!(table.held.is_empty());
}

#[test]
fn an_mtime_in_the_future_takes_the_observed_time() {
    let mut h = Harness::turned_on();
    h.write("future.md", "soon", T0 + 86_400_000);
    h.scan();
    h.clock.advance_s(600);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "future.md");
    assert_eq!(lines[0].changed_at, rfc(T0));
    assert_eq!(lines[0].observed_at, rfc(T0));
}

#[test]
fn an_mtime_not_later_than_the_last_report_takes_the_observed_time() {
    let mut h = Harness::turned_on();
    h.write("a.md", "one", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    // A sync tool sets an older mtime on genuinely new content.
    h.clock.advance_s(600);
    let observed = h.clock.now();
    h.write("a.md", "two", T0 - 7_200_000);
    h.scan();
    h.clock.advance_s(400);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "a.md");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text.as_deref(), Some("two"));
    assert_eq!(lines[0].changed_at, rfc(observed));
}

#[test]
fn a_vault_gone_reports_nothing_and_needs_attention() {
    let mut h = Harness::turned_on();
    h.write("keep.md", "still here", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    let parked = h.vault.with_extension("unmounted");
    fs::rename(&h.vault, &parked).unwrap();
    for _ in 0..3 {
        h.clock.advance_s(60);
        assert_eq!(h.scan(), ScanOutcome::Unreadable);
    }
    let status = h.status();
    assert_eq!(status.state, State::NeedsAttention);
    assert_eq!(status.attention, Some(crate::Attention::VaultUnreadable));
    assert_eq!(status.waiting, 0, "the vault's absence is never a delete");

    // It comes back: nothing was concluded while it was gone.
    fs::rename(&parked, &h.vault).unwrap();
    h.clock.advance_s(60);
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().waiting, 0);

    // .obsidian alone going missing is the same as the vault being gone.
    fs::rename(h.vault.join(".obsidian"), h.vault.join(".obsidian-x")).unwrap();
    h.clock.advance_s(60);
    assert_eq!(h.scan(), ScanOutcome::Unreadable);
    assert_eq!(h.status().state, State::NeedsAttention);
}

#[test]
fn dot_folders_templates_and_other_files_are_never_reported() {
    let mut h = Harness::turned_on();
    h.write(".obsidian/app.md", "settings", T0 - 3_600_000);
    h.write(".trash/deleted.md", "x", T0 - 3_600_000);
    h.write("Templates/t.md", "x", T0 - 3_600_000);
    h.write("nested/_TEMPLATES/t.md", "x", T0 - 3_600_000);
    h.write("nested/.dotted/t.md", "x", T0 - 3_600_000);
    h.write("nested/keep.md", "x", T0 - 3_600_000);
    h.write("picture.png", "x", T0 - 3_600_000);
    h.write(".hidden.md", "x", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    let delivered = h.deliver_all();
    let paths: Vec<&str> = delivered
        .iter()
        .flat_map(|(_, lines)| lines.iter().map(|line| line.path.as_str()))
        .collect();
    assert_eq!(paths, vec!["nested/keep.md"]);
    // Every reported path obeys the contract's path rules.
    for path in paths {
        assert!(!path.starts_with('/'));
        assert!(path.split('/').all(|segment| !segment.starts_with('.')));
    }
}

#[test]
fn saves_in_one_window_are_one_line_with_the_latest_text() {
    let mut h = Harness::turned_on();
    h.write("a.md", "v0", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    // Inside one window (09:40-09:45), three saves, three scans.
    let base = T0 + 11 * 60_000; // 09:41
    for (index, text) in ["v1", "v2", "v3"].iter().enumerate() {
        h.clock.set(base + index as i64 * 30_000);
        h.write("a.md", text, base + index as i64 * 20_000);
        h.scan();
    }
    assert_eq!(h.status().waiting, 1, "one line, netted");
    h.clock.set(T0 + 17 * 60_000);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "a.md");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Changed);
    assert_eq!(lines[0].text.as_deref(), Some("v3"));
    assert_eq!(lines[0].changed_at, rfc(base + 2 * 20_000));
}

#[test]
fn a_rename_then_an_edit_in_a_window_nets_to_a_rename_with_the_latest_text() {
    let mut h = Harness::turned_on();
    h.write("a.md", "v0", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    let base = T0 + 11 * 60_000;
    h.clock.set(base);
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(base + 60_000);
    h.write("b.md", "v1", base + 50_000);
    h.scan();
    h.clock.set(T0 + 17 * 60_000);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "b.md");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Renamed);
    assert_eq!(lines[0].previous_path.as_deref(), Some("a.md"));
    assert_eq!(lines[0].text.as_deref(), Some("v1"));
    assert_eq!(lines[0].changed_at, rfc(base + 50_000));
}

#[test]
fn a_note_first_seen_and_removed_before_going_is_dropped() {
    let mut h = Harness::turned_on();
    let base = T0 + 11 * 60_000;
    h.clock.set(base);
    h.write("fleeting.md", "brief", base - 5_000);
    h.scan();
    assert_eq!(h.status().waiting, 1);
    assert_eq!(h.status().first_sync.unwrap().found, 1);

    h.clock.set(base + 60_000);
    fs::remove_file(h.vault.join("fleeting.md")).unwrap();
    h.scan();
    h.clock.set(base + 120_000);
    h.scan();
    assert_eq!(h.status().waiting, 0, "never reached anyone");
    assert_eq!(h.status().first_sync, None, "nothing left to bring in");
    h.clock.set(T0 + 17 * 60_000);
    assert!(h.deliver_all().is_empty());
}

#[test]
fn an_edit_then_a_delete_nets_to_the_delete_when_the_note_was_known() {
    let mut h = Harness::turned_on();
    h.write("a.md", "v0", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    let base = T0 + 11 * 60_000;
    h.clock.set(base);
    h.write("a.md", "v1", base - 5_000);
    h.scan();
    h.clock.set(base + 60_000);
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.scan();
    h.clock.set(base + 120_000);
    h.scan();
    h.clock.set(T0 + 17 * 60_000);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "a.md");
    assert_eq!(lines.len(), 1, "one line per note per window");
    assert_eq!(lines[0].change, Change::Removed);
}

#[test]
fn a_change_to_an_already_sent_window_moves_later() {
    let mut h = Harness::turned_on();
    h.write("a.md", "v0", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    let base = T0 + 11 * 60_000; // 09:41
    h.clock.set(base);
    h.write("a.md", "v1", base - 5_000);
    h.scan();
    h.clock.set(T0 + 17 * 60_000); // 09:47: 09:40 has gone
    let first = h.deliver_all();
    assert_eq!(first[0].1[0].text.as_deref(), Some("v1"));

    // A sync tool lands a second edit whose mtime falls in the window already sent.
    h.clock.set(T0 + 17 * 60_000 + 30_000);
    let observed = h.clock.now();
    h.write("a.md", "v2", base + 30_000);
    h.scan();
    let table = Table::load(&h.root.join("tables").join(table_name(&h))).unwrap();
    assert_eq!(
        table.rows["a.md"].sent_window.as_ref().unwrap().segment,
        "094000_300",
        "the row remembers the window that went"
    );
    h.clock.set(T0 + 26 * 60_000);
    let second = h.deliver_all();
    let lines = line_for(&second, "a.md");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text.as_deref(), Some("v2"));
    assert_eq!(lines[0].changed_at, rfc(observed));
    assert_ne!(
        Stamp::new(observed, OFFSET).window(),
        Stamp::new(base, OFFSET).window(),
        "it landed in a later window"
    );
}

#[test]
fn a_window_is_held_until_90_seconds_after_it_ends() {
    let mut h = Harness::turned_on();
    h.write("a.md", "v0", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    let base = T0 + 11 * 60_000; // 09:41, window ends 09:45
    h.clock.set(base);
    h.write("a.md", "v1", base - 5_000);
    h.scan();
    let closes_at = T0 + 15 * 60_000 + 90_000;
    h.clock.set(closes_at - 1);
    assert_eq!(h.close_due(), 0);
    assert!(h.engine.next_delivery().is_none());
    h.clock.set(closes_at);
    assert_eq!(h.close_due(), 1);
    assert!(h.engine.next_delivery().is_some());
}

#[test]
fn pending_changes_survive_a_restart_and_close_after_it() {
    let mut h = Harness::turned_on();
    let base = T0 + 11 * 60_000;
    h.clock.set(base);
    h.write("a.md", "v0", base - 5_000);
    h.scan();
    assert_eq!(h.status().waiting, 1);

    let root = h.root.clone();
    let clock = h.clock.clone();
    h.engine = Engine::open(root, Arc::new(clock)).unwrap();
    assert_eq!(h.status().waiting, 1, "pending survived");
    assert!(h.status().first_sync.is_some());
    h.clock.set(T0 + 17 * 60_000);
    let delivered = h.deliver_all();
    assert_eq!(line_for(&delivered, "a.md").len(), 1);
}

#[test]
fn changes_made_while_off_are_found_when_turned_back_on() {
    let mut h = Harness::turned_on();
    h.write("edit.md", "v0", T0 - 3_600_000);
    h.write("rename.md", "stay", T0 - 3_600_000);
    h.write("delete.md", "bye", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.engine.turn_off().unwrap();
    assert_eq!(h.status().state, State::Off);

    // Time passes with the app off.
    h.clock.advance_s(3_600);
    let offline_edit = h.clock.now() - 30_000;
    h.write("edit.md", "v1", offline_edit);
    fs::rename(h.vault.join("rename.md"), h.vault.join("renamed.md")).unwrap();
    fs::remove_file(h.vault.join("delete.md")).unwrap();

    h.engine.turn_on(&h.vault).unwrap();
    assert_eq!(h.engine.phase(), Some(&Phase::Active), "no second warning");
    h.scan();
    h.clock.advance_s(60);
    h.scan();
    h.clock.advance_s(500);
    let delivered = h.deliver_all();
    let edited = line_for(&delivered, "edit.md");
    assert_eq!(edited[0].text.as_deref(), Some("v1"));
    assert_eq!(edited[0].changed_at, rfc(offline_edit));
    let renamed = line_for(&delivered, "renamed.md");
    assert_eq!(renamed[0].change, Change::Renamed);
    assert_eq!(renamed[0].previous_path.as_deref(), Some("rename.md"));
    let removed = line_for(&delivered, "delete.md");
    assert_eq!(removed[0].change, Change::Removed);
}

#[test]
fn waiting_lines_stay_and_go_when_the_source_is_on_again() {
    let mut h = Harness::turned_on();
    h.write("a.md", "v0", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.close_due();
    assert_eq!(h.status().waiting, 1, "in the outbox");
    h.engine.turn_off().unwrap();
    assert_eq!(h.engine.status(false, None).waiting, 1);
    h.engine.turn_on(&h.vault).unwrap();
    assert_eq!(h.status().waiting, 1);
    let delivered = h.deliver_all();
    assert_eq!(line_for(&delivered, "a.md").len(), 1);
}

#[test]
fn a_note_over_the_size_limit_is_counted_and_never_sent() {
    let mut h = Harness::turned_on();
    h.write(
        "big.md",
        &"x".repeat(wire::MAX_NOTE_BYTES + 1),
        T0 - 3_600_000,
    );
    h.write("ok.md", "fine", T0 - 3_600_000);
    h.scan();
    assert_eq!(h.status().too_large, 1);
    assert_eq!(h.status().waiting, 1);
    h.clock.advance_s(1);
    let delivered = h.deliver_all();
    assert!(line_for(&delivered, "big.md").is_empty());
}

#[test]
fn text_is_read_as_utf8_with_replacement_characters() {
    let mut h = Harness::turned_on();
    fs::write(h.vault.join("bad.md"), b"ab\xFFcd").unwrap();
    set_mtime(&h.vault.join("bad.md"), T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    let delivered = h.deliver_all();
    let line = line_for(&delivered, "bad.md")[0];
    assert_eq!(line.text.as_deref(), Some("ab\u{FFFD}cd"));
    assert_eq!(
        line.content_hash.as_deref(),
        Some(wire::sha256_hex("ab\u{FFFD}cd".as_bytes()).as_str())
    );
}

#[test]
fn answers_delete_hold_set_aside_and_back_off() {
    let mut h = Harness::turned_on();
    h.write("a.md", "a", T0 - 3_600_000);
    h.write("b.md", "b", T0 - 7_200_000);
    h.scan();
    h.clock.advance_s(1);
    h.close_due();

    // Retry: nothing offered during backoff, then the same oldest file again.
    let first = h.engine.next_delivery().unwrap();
    assert_eq!(read_lines(&first.path)[0].path, "b.md");
    h.engine.record_answer(&first, Answer::Retry).unwrap();
    assert!(h.engine.next_delivery().is_none());
    h.clock.advance_s(31);
    assert_eq!(h.engine.next_delivery().unwrap(), first);

    // Ahead: held, then offered again after a while.
    h.engine.record_answer(&first, Answer::Ahead).unwrap();
    assert!(h.engine.next_delivery().is_none());
    h.clock.advance_s(5 * 60 + 1);
    assert_eq!(h.engine.next_delivery().unwrap(), first);

    // Invalid: kept aside quietly without alarming the owner, the rest carry on.
    h.engine.record_answer(&first, Answer::Invalid).unwrap();
    assert!(!first.path.exists());
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().attention, None);
    let second = h.engine.next_delivery().unwrap();
    assert_eq!(read_lines(&second.path)[0].path, "a.md");

    // Delivered, including what the journal says is segment_removed: deleted, not resent.
    assert_eq!(
        Answer::from_reply(Some("failed"), Some("segment_removed")),
        Answer::Delivered
    );
    h.engine.record_answer(&second, Answer::Delivered).unwrap();
    assert!(!second.path.exists());
    assert!(h.engine.next_delivery().is_none());
    assert_eq!(h.status().waiting, 0);
}

#[test]
fn a_segment_removed_answer_does_not_resend_the_change() {
    let mut h = Harness::turned_on();
    h.write("a.md", "a", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.close_due();
    let file = h.engine.next_delivery().unwrap();
    h.engine
        .record_answer(
            &file,
            Answer::from_reply(Some("failed"), Some("segment_removed")),
        )
        .unwrap();
    // Further scans of the unchanged note say nothing more.
    h.clock.advance_s(600);
    h.scan();
    h.close_due();
    assert!(h.engine.next_delivery().is_none());
    assert_eq!(h.status().waiting, 0);
}

#[test]
fn turning_on_with_a_vault_the_journal_has_waits_for_the_owner() {
    let mut h = Harness::new();
    h.engine.turn_on(&h.vault).unwrap();
    assert_eq!(h.status().state, State::Checking);
    assert!(!h.engine.should_scan(), "nothing happens until the check");
    h.engine
        .apply_vault_list(&[ListedVault {
            vault: "Notes".into(),
            device: Some("studio".into()),
            last_synced_at: Some("2026-11-08T09:44:33-07:00".into()),
        }])
        .unwrap();
    assert_eq!(h.status().state, State::Confirm);
    assert!(!h.engine.should_scan());
    let warning = h.status().warning.expect("the owner sees device and date");
    assert_eq!(warning.device.as_deref(), Some("studio"));

    h.engine.cancel_warning().unwrap();
    assert_eq!(h.status().state, State::Off);
    assert!(!h.engine.should_scan());
}

#[test]
fn continuing_past_the_warning_turns_it_on() {
    let mut h = Harness::new();
    h.engine.turn_on(&h.vault).unwrap();
    h.engine
        .apply_vault_list(&[ListedVault {
            vault: "Notes".into(),
            device: None,
            last_synced_at: Some("2026-11-08T09:44:33-07:00".into()),
        }])
        .unwrap();
    h.engine.continue_warning().unwrap();
    assert_eq!(h.engine.phase(), Some(&Phase::Active));
    assert!(h.engine.should_scan());
}

#[test]
fn a_different_vault_name_in_the_list_is_not_a_conflict() {
    let mut h = Harness::new();
    h.engine.turn_on(&h.vault).unwrap();
    h.engine
        .apply_vault_list(&[ListedVault {
            vault: "Other".into(),
            device: None,
            last_synced_at: Some("2026-11-08T09:44:33-07:00".into()),
        }])
        .unwrap();
    assert_eq!(h.engine.phase(), Some(&Phase::Active));
}

#[test]
fn a_folder_without_dot_obsidian_is_refused_and_leaves_the_source_off() {
    let mut h = Harness::new();
    let plain = h.vault.parent().unwrap().join("plain");
    fs::create_dir_all(&plain).unwrap();
    match h.engine.turn_on(&plain) {
        Err(TurnOnError::Refused(crate::Refusal::NotAVault)) => {}
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(h.status().state, State::Off);
}

#[test]
fn turning_on_is_idempotent_while_on() {
    let mut h = Harness::turned_on();
    let other = h.vault.parent().unwrap().join("Other");
    fs::create_dir_all(other.join(".obsidian")).unwrap();
    h.engine.turn_on(&other).unwrap();
    assert_eq!(
        h.status().vault.as_deref(),
        Some("Notes"),
        "still the first"
    );
}

#[test]
fn held_material_names_no_journal() {
    // The engine is never given a journal identity, so nothing it writes can carry
    // one. This pins the shape of what it holds: only vault names, paths, text and times.
    let mut h = Harness::turned_on();
    h.write("a.md", "hello", T0 - 3_600_000);
    h.write("b.md", "world", T0 + 11 * 60_000 - 5_000);
    h.clock.set(T0 + 11 * 60_000);
    h.scan(); // a.md's window is due, b.md's is still pending
    h.clock.advance_s(1);
    h.close_due();
    assert!(h.status().waiting >= 2);

    let mut held = Vec::new();
    collect_files(&h.root, &mut held);
    assert!(held.iter().any(|path| path.ends_with("pending.log")));
    assert!(
        held.iter()
            .any(|path| path.to_string_lossy().contains("outbox"))
    );
    let identity = regex_free_identity_terms();
    for path in &held {
        let bytes = fs::read(path).unwrap();
        for term in &identity {
            assert!(
                !windows_contains(&bytes, term.as_bytes()),
                "{} carries {term}",
                path.display()
            );
        }
    }
    // The outbox files carry exactly the contract's keys.
    let delivery = h.engine.next_delivery().unwrap();
    for raw in fs::read_to_string(&delivery.path).unwrap().lines() {
        let value: serde_json::Value = serde_json::from_str(raw).unwrap();
        let keys: Vec<&String> = value.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            vec![
                "change",
                "changed_at",
                "content_hash",
                "observed_at",
                "path",
                "previous_path",
                "text",
                "v",
                "vault"
            ]
        );
    }
}

fn regex_free_identity_terms() -> [&'static str; 6] {
    [
        "pairing",
        "journal_id",
        "instance",
        "cid",
        "certificate",
        "paired",
    ]
}

fn windows_contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            collect_files(&entry.path(), out);
        } else {
            out.push(entry.path());
        }
    }
}

#[test]
fn a_full_run_leaves_every_vault_file_byte_identical() {
    let mut h = Harness::turned_on();
    h.write("daily/one.md", "first\n", T0 - 3_600_000);
    h.write("daily/two.md", "second\n", T0 - 3_000_000);
    h.write("to-rename.md", "stays\n", T0 - 2_000_000);
    h.write("to-delete.md", "goes\n", T0 - 2_000_000);
    fs::write(h.vault.join(".obsidian/config.json"), b"{\"theme\":\"x\"}").unwrap();
    h.write("Templates/t.md", "template", T0 - 2_000_000);
    h.write("picture.png", "png-bytes", T0 - 2_000_000);

    let before = snapshot(&h.vault);

    // A full run: first scan, delivery, edits and renames and deletes through scans,
    // windows closing, everything delivered.
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.clock.advance_s(600);
    h.scan();

    // Vault changes the *owner* makes are outside the app; the app itself makes none.
    let during = snapshot(&h.vault);
    assert_eq!(before, during, "scanning changes nothing in the vault");

    h.clock.advance_s(400);
    h.deliver_all();
    assert_eq!(before, snapshot(&h.vault));
    assert!(h.status().waiting == 0);
}

/// Every file under a directory with its bytes and mtime, plus every directory,
/// so a created, renamed, touched or rewritten entry anywhere shows up.
fn snapshot(root: &Path) -> BTreeMap<String, (Vec<u8>, Option<SystemTime>)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let relative = entry
                .path()
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if entry.file_type().unwrap().is_dir() {
                out.insert(format!("{relative}/"), (Vec::new(), None));
                stack.push(entry.path());
            } else {
                let metadata = entry.metadata().unwrap();
                out.insert(
                    relative,
                    (fs::read(entry.path()).unwrap(), metadata.modified().ok()),
                );
            }
        }
    }
    out
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Whether permissions bind here; as root they don't and the premise can't be set up.
#[cfg(unix)]
fn permissions_bind(temp: &Path) -> bool {
    let probe = temp.join("probe");
    fs::write(&probe, "x").unwrap();
    set_mode(&probe, 0o000);
    let binds = fs::read(&probe).is_err();
    set_mode(&probe, 0o600);
    fs::remove_file(&probe).unwrap();
    binds
}

#[cfg(unix)]
#[test]
fn a_folder_that_lists_but_cant_be_examined_concludes_nothing() {
    let mut h = Harness::turned_on();
    if !permissions_bind(h.vault.parent().unwrap()) {
        return;
    }
    h.write("folder/a.md", "kept", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    // Read but not execute: names list, and every lstat fails with a permission error.
    set_mode(&h.vault.join("folder"), 0o400);
    for _ in 0..3 {
        h.clock.advance_s(60);
        assert_eq!(h.scan(), ScanOutcome::Done);
    }
    let status = h.status();
    set_mode(&h.vault.join("folder"), 0o700);
    assert_eq!(status.waiting, 0, "an unreachable folder is never a delete");
    assert_eq!(status.attention, Some(crate::Attention::PartUnreadable));
    h.clock.advance_s(60);
    h.scan();
    assert_eq!(h.status().state, State::On);
    let table = Table::load(&h.root.join("tables").join(table_name(&h))).unwrap();
    assert!(table.rows.contains_key("folder/a.md"));
    assert!(table.held.is_empty());
}

#[cfg(unix)]
#[test]
fn a_delete_waits_while_an_unknown_folder_cant_be_read() {
    let mut h = Harness::turned_on();
    if !permissions_bind(h.vault.parent().unwrap()) {
        return;
    }
    h.write("a.md", "moving", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    fs::create_dir_all(h.vault.join("new")).unwrap();
    fs::rename(h.vault.join("a.md"), h.vault.join("new/a.md")).unwrap();
    set_mode(&h.vault.join("new"), 0o000);
    for _ in 0..3 {
        h.clock.advance_s(60);
        h.scan();
    }
    assert_eq!(h.status().waiting, 0, "held, not deleted");

    set_mode(&h.vault.join("new"), 0o700);
    h.clock.advance_s(60);
    h.scan();
    h.clock.advance_s(600);
    let delivered = h.deliver_all();
    assert!(line_for(&delivered, "a.md").is_empty());
    assert_eq!(line_for(&delivered, "new/a.md")[0].change, Change::Renamed);
}

#[cfg(unix)]
#[test]
fn a_failed_read_of_a_new_path_is_never_a_delete() {
    let mut h = Harness::turned_on();
    if !permissions_bind(h.vault.parent().unwrap()) {
        return;
    }
    h.write("by-id.md", "first", T0 - 3_600_000);
    h.write("by-hash.md", "second", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    fs::rename(h.vault.join("by-id.md"), h.vault.join("moved-id.md")).unwrap();
    fs::remove_file(h.vault.join("by-hash.md")).unwrap();
    h.write("moved-hash.md", "second", T0 - 3_000_000);
    set_mode(&h.vault.join("moved-id.md"), 0o000);
    set_mode(&h.vault.join("moved-hash.md"), 0o000);
    for _ in 0..3 {
        h.clock.advance_s(60);
        h.scan();
    }
    assert_eq!(h.status().waiting, 0);
    let table = Table::load(&h.root.join("tables").join(table_name(&h))).unwrap();
    assert!(table.rows.contains_key("by-id.md"), "the old row stands");
    assert!(table.rows.contains_key("by-hash.md"));
    assert!(table.held.is_empty(), "and no hold was started");

    set_mode(&h.vault.join("moved-id.md"), 0o600);
    set_mode(&h.vault.join("moved-hash.md"), 0o600);
    h.clock.advance_s(60);
    h.scan();
    h.clock.advance_s(600);
    let delivered = h.deliver_all();
    assert_eq!(
        line_for(&delivered, "moved-id.md")[0].change,
        Change::Renamed
    );
    assert_eq!(
        line_for(&delivered, "moved-hash.md")[0].change,
        Change::Renamed
    );
    assert!(line_for(&delivered, "by-id.md").is_empty());
    assert!(line_for(&delivered, "by-hash.md").is_empty());
}

#[test]
fn a_delete_after_a_rename_never_overwrites_a_live_note_at_the_old_name() {
    let mut h = Harness::turned_on();
    h.write("a.md", "original", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    // All inside the 09:40 window: a.md to b.md, a new a.md, then b.md goes.
    let base = T0 + 11 * 60_000;
    h.clock.set(base);
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(base + 30_000);
    h.write("a.md", "a brand new note", base + 20_000);
    h.scan();
    h.clock.set(base + 60_000);
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(base + 90_000);
    h.scan();

    h.clock.set(T0 + 17 * 60_000);
    let delivered = h.deliver_all();
    assert!(
        line_for(&delivered, "b.md").is_empty(),
        "the rename netted away"
    );
    let lines = line_for(&delivered, "a.md");
    assert_eq!(lines.len(), 1, "no removed line for a.md");
    assert_eq!(lines[0].change, Change::Changed);
    assert_eq!(lines[0].text.as_deref(), Some("a brand new note"));
}

#[test]
fn a_read_failure_closing_a_window_keeps_it_and_only_bad_records_are_dropped() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.engine.flush().unwrap();
    assert_eq!(h.status().waiting, 1);
    h.clock.advance_s(1);

    // A short log is a failed read, not a bad record: nothing is dropped.
    let log = h.root.join("pending.log");
    let bytes = fs::read(&log).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&log)
        .unwrap()
        .set_len(10)
        .unwrap();
    assert!(h.engine.close_due_windows(10).is_err());
    assert_eq!(h.status().waiting, 1, "still pending");

    // The same bytes back, and the window closes.
    fs::write(&log, &bytes).unwrap();
    assert_eq!(h.close_due(), 1);
    assert!(h.engine.next_delivery().is_some());

    // A record whose bytes no longer decode can't be sent, so the next scan reports
    // the note afresh rather than losing the change.
    let mut h = Harness::turned_on();
    h.write("b.md", "beta", T0 - 3_600_000);
    h.scan();
    h.engine.flush().unwrap();
    h.clock.advance_s(1);
    let log = h.root.join("pending.log");
    let mut bytes = fs::read(&log).unwrap();
    let text_at = bytes.windows(4).position(|w| w == b"beta").unwrap();
    // Break the JSON in place, keeping the record's length.
    bytes[text_at - 1] = b'!';
    fs::write(&log, &bytes).unwrap();
    assert_eq!(h.close_due(), 1);
    assert!(h.engine.next_delivery().is_none(), "nothing to send yet");
    assert_eq!(h.status().waiting, 0);

    h.clock.advance_s(60);
    h.scan();
    h.clock.advance_s(600);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "b.md");
    assert_eq!(lines.len(), 1, "reported again");
    assert_eq!(lines[0].text.as_deref(), Some("beta"));
    assert_eq!(h.status().first_sync, None, "and the first sync can finish");
}

#[test]
fn a_note_that_grew_past_the_limit_and_moved_is_not_deleted() {
    let mut h = Harness::turned_on();
    h.write("n.md", "small", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    h.clock.advance_s(60);
    let big = "y".repeat(wire::MAX_NOTE_BYTES + 1);
    fs::write(h.vault.join("n.md"), &big).unwrap();
    h.scan();
    fs::rename(h.vault.join("n.md"), h.vault.join("moved.md")).unwrap();
    for _ in 0..3 {
        h.clock.advance_s(120);
        h.scan();
    }
    assert_eq!(h.status().too_large, 1);
    assert_eq!(h.status().waiting, 0, "not a delete");

    // Once small again it pairs up as the rename it was.
    fs::write(h.vault.join("moved.md"), "small again").unwrap();
    h.clock.advance_s(120);
    h.scan();
    h.clock.advance_s(600);
    let delivered = h.deliver_all();
    assert!(line_for(&delivered, "n.md").is_empty());
    let lines = line_for(&delivered, "moved.md");
    assert_eq!(lines[0].change, Change::Renamed);
    assert_eq!(lines[0].previous_path.as_deref(), Some("n.md"));
}

#[test]
fn a_note_that_grew_past_the_limit_and_then_went_away_is_deleted() {
    let mut h = Harness::turned_on();
    h.write("n.md", "small", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.clock.advance_s(60);
    fs::write(h.vault.join("n.md"), "y".repeat(wire::MAX_NOTE_BYTES + 1)).unwrap();
    h.scan();
    fs::remove_file(h.vault.join("n.md")).unwrap();
    h.clock.advance_s(60);
    h.scan();
    h.clock.advance_s(60);
    h.scan();
    h.clock.advance_s(600);
    let delivered = h.deliver_all();
    assert_eq!(line_for(&delivered, "n.md")[0].change, Change::Removed);
}

#[test]
fn the_same_path_waiting_in_two_vaults_both_reach_the_journal() {
    let mut h = Harness::turned_on();
    let mtime = T0 - 30_000;
    h.write("Welcome.md", "vault A words", mtime);
    h.scan();
    h.engine.turn_off().unwrap();
    let other = h.vault.parent().unwrap().join("Other");
    fs::create_dir_all(other.join(".obsidian")).unwrap();
    write_with_mtime(&other.join("Welcome.md"), "vault B words", mtime);
    h.engine.turn_on(&other).unwrap();
    h.engine.apply_vault_list(&[]).unwrap();
    h.scan();
    assert_eq!(h.status().waiting, 2);
    h.clock.advance_s(400);
    let delivered = h.deliver_all();
    let mut texts: Vec<String> = delivered
        .iter()
        .flat_map(|(_, lines)| lines.iter())
        .map(|line| format!("{}: {}", line.vault, line.text.clone().unwrap()))
        .collect();
    texts.sort();
    assert_eq!(texts, ["Notes: vault A words", "Other: vault B words"]);
}

#[test]
fn a_clock_stepped_back_does_not_hold_a_change_unseen() {
    let mut h = Harness::turned_on();
    h.write("n.md", "v1", T0 - 10_000);
    h.scan();
    h.clock.advance_s(600);
    h.deliver_all();

    h.clock.set(T0 - 6 * 3_600_000);
    h.write("n.md", "v2 longer", h.clock.now() - 1_000);
    h.clock.advance_s(70);
    let observed = h.clock.now();
    h.scan();
    assert_eq!(h.status().waiting, 1, "reported, not deferred");
    h.clock.advance_s(600);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "n.md");
    assert_eq!(lines[0].text.as_deref(), Some("v2 longer"));
    assert_eq!(lines[0].changed_at, rfc(observed));
}

#[test]
fn a_rename_is_never_stamped_before_the_notes_last_report() {
    let mut h = Harness::turned_on();
    let reported = T0 + 9 * 60_000 + 50_000;
    h.clock.set(reported + 10_000);
    h.write("a.md", "words", reported);
    h.write("links.md", "see [[a]]", T0 - 3_600_000);
    h.scan();
    // The previous scan's time is before the note's last report, and another note
    // changed between the two.
    let scan_file = h
        .root
        .join("tables")
        .join(table_name(&h))
        .with_extension("scan");
    fs::write(&scan_file, (reported - 60_000).to_string()).unwrap();
    h.clock.advance_s(20);
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.write("links.md", "see [[b]]", reported - 30_000);
    h.scan();
    h.clock.set(T0 + 20 * 60_000);
    let delivered = h.deliver_all();
    assert_eq!(line_for(&delivered, "b.md")[0].changed_at, rfc(reported));
}

#[cfg(unix)]
#[test]
fn an_unreadable_new_note_needs_attention_and_holds_only_notes_of_its_size() {
    let mut h = Harness::turned_on();
    if !permissions_bind(h.vault.parent().unwrap()) {
        return;
    }
    h.write("doomed.md", "this one is really gone", T0 - 3_600_000);
    h.write("same size.md", "12345", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();

    fs::remove_file(h.vault.join("doomed.md")).unwrap();
    fs::remove_file(h.vault.join("same size.md")).unwrap();
    h.write("locked.md", "abcde", h.clock.now() - 1_000);
    set_mode(&h.vault.join("locked.md"), 0o000);
    for _ in 0..3 {
        h.clock.advance_s(120);
        h.scan();
    }
    let status = h.status();
    set_mode(&h.vault.join("locked.md"), 0o600);
    assert_eq!(status.attention, Some(crate::Attention::PartUnreadable));
    assert_eq!(status.waiting, 1, "the other delete isn't blocked");
    let table = Table::load(&h.root.join("tables").join(table_name(&h))).unwrap();
    assert!(
        table.rows.contains_key("same size.md"),
        "still may have moved"
    );
    assert!(!table.rows.contains_key("doomed.md"));
    assert!(table.held.is_empty(), "no hold on the same-size note");
}

#[test]
fn a_set_aside_file_gets_another_try_at_startup_and_on_turn_on() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.close_due();
    let file = h.engine.next_delivery().unwrap();
    let first_lines = fs::read(&file.path).unwrap();
    h.engine.record_answer(&file, Answer::Invalid).unwrap();
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().attention, None);

    // Startup.
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    assert_eq!(h.status().state, State::On);
    let back = h.engine.next_delivery().expect("back in the outbox");
    assert_eq!(fs::read(&back.path).unwrap(), first_lines);

    // Turn-on.
    h.engine.record_answer(&back, Answer::Invalid).unwrap();
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().attention, None);
    h.engine.turn_off().unwrap();
    h.engine.turn_on(&h.vault).unwrap();
    assert_eq!(h.status().state, State::On);
    let again = h.engine.next_delivery().expect("back again");
    h.engine.record_answer(&again, Answer::Delivered).unwrap();
    assert_eq!(h.status().waiting, 0);
    assert!(h.status().first_sync.is_none(), "and first sync can finish");
}

#[test]
fn cancelling_a_warning_leaves_everything_else_waiting() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.close_due();
    h.write("b.md", "still pending", T0);
    h.clock.advance_s(60);
    h.scan();
    let waiting = h.status().waiting;
    assert_eq!(waiting, 2, "one in the outbox, one pending");
    h.engine.turn_off().unwrap();

    let other = h.vault.parent().unwrap().join("Other");
    fs::create_dir_all(other.join(".obsidian")).unwrap();
    write_with_mtime(&other.join("c.md"), "never scanned", T0 - 3_600_000);
    h.engine.turn_on(&other).unwrap();
    h.engine
        .apply_vault_list(&[ListedVault {
            vault: "Other".into(),
            device: None,
            last_synced_at: None,
        }])
        .unwrap();
    assert_eq!(h.status().state, State::Confirm);
    assert_eq!(
        h.status().waiting,
        waiting,
        "the new vault adds nothing yet"
    );
    h.engine.cancel_warning().unwrap();
    assert_eq!(h.status().state, State::Off);
    assert_eq!(
        h.status().waiting,
        waiting,
        "and cancelling takes nothing away"
    );
}

#[test]
fn scan_intervals_stay_near_one_percent_of_a_core() {
    assert_eq!(
        engine::next_scan_delay(Duration::from_millis(200)),
        Duration::from_secs(60)
    );
    assert_eq!(
        engine::next_scan_delay(Duration::from_millis(600)),
        Duration::from_secs(60)
    );
    assert_eq!(
        engine::next_scan_delay(Duration::from_millis(601)),
        Duration::from_millis(60_100)
    );
    assert_eq!(
        engine::next_scan_delay(Duration::from_secs(2)),
        Duration::from_secs(200)
    );
    assert_eq!(
        engine::next_scan_delay(Duration::from_secs(3600)),
        Duration::from_secs(15 * 60),
        "capped"
    );
}

#[test]
fn a_scan_cancelled_by_turning_off_resumes_without_duplicate_lines() {
    let mut h = Harness::turned_on();
    // Enough notes that the walk checks the flag partway through.
    for index in 0..1500 {
        h.write(
            &format!("n{index}.md"),
            &format!("note {index}"),
            T0 - 3_600_000,
        );
    }
    let cancelled = AtomicBool::new(true);
    assert_eq!(h.engine.scan(&cancelled).unwrap(), ScanOutcome::Cancelled);
    assert_eq!(h.status().waiting, 0, "cancelled before reading anything");
    assert_eq!(h.scan(), ScanOutcome::Done);
    h.clock.advance_s(1);
    let delivered = h.deliver_all();
    let lines: Vec<&Line> = delivered.iter().flat_map(|(_, l)| l.iter()).collect();
    assert_eq!(lines.len(), 1500, "one line per note");
}

#[test]
fn a_file_gone_from_the_outbox_sends_its_notes_again_and_says_so() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    assert_eq!(h.scan(), ScanOutcome::Done);
    h.clock.advance_s(10 * 60);
    assert_eq!(h.close_due(), 1);
    let delivery = h.engine.next_delivery().unwrap();
    fs::remove_file(&delivery.path).unwrap();
    h.engine.record_file_missing(&delivery).unwrap();
    assert!(h.engine.next_delivery().is_none(), "the entry is dropped");
    assert_eq!(
        h.status().attention,
        None,
        "self-healing re-queue stays calm"
    );

    h.clock.advance_s(60);
    assert_eq!(h.scan(), ScanOutcome::Done);
    h.clock.advance_s(10 * 60);
    h.close_due();
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "a.md");
    assert_eq!(lines.len(), 1, "the note is reported again");
    assert_eq!(lines[0].text.as_deref(), Some("alpha"));
    assert_eq!(lines[0].change, Change::Changed);
    assert_eq!(
        h.status().attention,
        None,
        "delivered again, so nothing to flag"
    );
}

/// Every file waiting in the outbox.
fn outbox_files(h: &Harness) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files(&h.root.join("outbox"), &mut files);
    files.sort();
    files
}

fn same_name_vault() -> ListedVault {
    ListedVault {
        vault: "Notes".into(),
        device: Some("laptop".into()),
        last_synced_at: None,
    }
}

#[test]
fn a_restart_while_on_sends_every_current_note_once_after_the_same_name_check() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.write("sub/b.md", "beta", T0 - 7_200_000);
    h.scan();
    h.clock.advance_s(1);
    assert_eq!(h.deliver_all().len(), 2);
    assert!(h.status().first_sync.is_none());
    h.clock.advance_s(60);
    h.scan();
    assert!(h.deliver_all().is_empty(), "nothing new to send");

    h.engine.restart_send().unwrap();
    assert_eq!(h.engine.phase(), Some(&Phase::Checking));
    assert_eq!(h.status().state, State::Checking);
    assert_eq!(h.status().vault.as_deref(), Some("Notes"), "the same vault");
    assert_eq!(
        h.scan(),
        ScanOutcome::NotActive,
        "nothing goes before the check"
    );

    h.engine.apply_vault_list(&[same_name_vault()]).unwrap();
    assert_eq!(h.status().state, State::Confirm);
    h.engine.continue_warning().unwrap();
    assert_eq!(h.scan(), ScanOutcome::Done);
    let sync = h.status().first_sync.expect("a first send again");
    assert_eq!((sync.sent, sync.found), (0, 2));

    h.clock.advance_s(1);
    let delivered = h.deliver_all();
    for (path, text) in [("a.md", "alpha"), ("sub/b.md", "beta")] {
        let lines = line_for(&delivered, path);
        assert_eq!(lines.len(), 1, "{path} once");
        assert_eq!(lines[0].change, Change::Changed);
        assert_eq!(lines[0].text.as_deref(), Some(text));
    }
    assert!(
        h.status().first_sync.is_none(),
        "progress reached every note"
    );

    h.clock.advance_s(60);
    h.scan();
    h.clock.advance_s(600);
    assert!(h.deliver_all().is_empty(), "and only once");
}

#[test]
fn a_restart_while_off_leaves_it_off_and_the_next_turn_on_is_a_first_setup() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.engine.turn_off().unwrap();

    h.engine.restart_send().unwrap();
    assert_eq!(h.status().state, State::Off);
    assert!(!h.engine.is_on());

    h.engine.turn_on(&h.vault).unwrap();
    assert_eq!(h.engine.phase(), Some(&Phase::Checking), "checks again");
    h.engine.apply_vault_list(&[same_name_vault()]).unwrap();
    assert_eq!(h.status().state, State::Confirm);
    h.engine.continue_warning().unwrap();
    h.scan();
    let sync = h.status().first_sync.expect("a first send again");
    assert_eq!((sync.sent, sync.found), (0, 1));
    h.clock.advance_s(1);
    let delivered = h.deliver_all();
    assert_eq!(line_for(&delivered, "a.md").len(), 1);
    assert!(h.status().first_sync.is_none());
}

#[test]
fn a_restart_also_starts_again_for_a_vault_not_on_now() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.engine.turn_off().unwrap();
    let other = h.vault.parent().unwrap().join("Other");
    fs::create_dir_all(other.join(".obsidian")).unwrap();
    h.engine.turn_on(&other).unwrap();
    h.engine.apply_vault_list(&[]).unwrap();

    h.engine.restart_send().unwrap();
    h.engine.turn_off().unwrap();
    h.engine.turn_on(&h.vault).unwrap();
    assert_eq!(h.engine.phase(), Some(&Phase::Checking));
}

#[test]
fn the_intake_ids_keep_counting_after_a_restart() {
    let mut h = Harness::turned_on();
    h.engine.set_intake_hook(Arc::new(|_| false));
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    let before = h.engine.intakes();
    assert_eq!(before.iter().map(|i| i.id).collect::<Vec<_>>(), vec![1]);

    h.engine.restart_send().unwrap();
    assert_eq!(h.engine.intakes(), before, "uncounted intakes stay");
    h.engine.apply_vault_list(&[]).unwrap();
    h.write("b.md", "beta", T0 - 3_600_000);
    h.scan();
    let after = h.engine.intakes();
    let mut ids: Vec<u64> = after.iter().map(|i| i.id).collect();
    ids.sort_unstable();
    assert_eq!(ids, vec![1, 2, 3], "new ids follow the old ones");
    assert!(
        after.iter().filter(|i| i.id > 1).all(|i| i.inventory),
        "the notes sent again are the vault as it was, not new notes"
    );
    let table = Table::load(&h.root.join("tables").join(table_name(&h))).unwrap();
    assert_eq!(table.next_intake_id, 4);

    h.write("c.md", "gamma", T0);
    h.clock.advance_s(60);
    h.scan();
    let added = h
        .engine
        .intakes()
        .into_iter()
        .find(|i| i.path == "c.md")
        .unwrap();
    assert_eq!(added.id, 4);
    assert!(added.first_sight && !added.inventory, "a later note counts");
}

#[test]
fn files_waiting_at_a_restart_stay_and_go_with_progress_never_past_the_notes() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.write("b.md", "beta", T0 - 7_200_000);
    h.scan();
    h.clock.advance_s(1);
    h.close_due();
    let held = outbox_files(&h);
    assert_eq!(held.len(), 2, "both windows waiting");
    let bytes: Vec<Vec<u8>> = held.iter().map(|path| fs::read(path).unwrap()).collect();

    h.engine.restart_send().unwrap();
    assert_eq!(outbox_files(&h), held, "kept");
    for (path, before) in held.iter().zip(&bytes) {
        assert_eq!(&fs::read(path).unwrap(), before, "unchanged");
    }
    assert_eq!(h.status().waiting, 2);

    h.engine.apply_vault_list(&[]).unwrap();
    h.scan();
    h.clock.advance_s(1);
    h.close_due();
    let mut delivered = Vec::new();
    while let Some(delivery) = h.engine.next_delivery() {
        delivered.push(delivery.path.clone());
        h.engine
            .record_answer(&delivery, Answer::Delivered)
            .unwrap();
        if let Some(sync) = h.status().first_sync {
            assert!(sync.sent <= sync.found, "{} of {}", sync.sent, sync.found);
            assert_eq!(sync.found, 2);
        }
    }
    for path in &held {
        assert!(delivered.contains(path), "{} went", path.display());
    }
    assert_eq!(delivered.len(), 4, "the waiting files and the first send");
    assert!(h.status().first_sync.is_none());
}

#[test]
fn a_change_waiting_at_a_restart_counts_toward_the_first_send() {
    let mut h = Harness::turned_on();
    h.write("a.md", "v0", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    let base = T0 + 11 * 60_000;
    h.clock.set(base);
    h.write("a.md", "v1", base - 5_000);
    h.scan();
    assert_eq!(h.status().waiting, 1, "the edit is pending");

    h.engine.restart_send().unwrap();
    h.engine.apply_vault_list(&[]).unwrap();
    h.scan();
    assert_eq!(h.status().waiting, 1, "one line for the note in its window");
    assert_eq!(h.status().first_sync.map(|sync| sync.found), Some(1));
    h.clock.set(T0 + 17 * 60_000);
    let delivered = h.deliver_all();
    let lines = line_for(&delivered, "a.md");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text.as_deref(), Some("v1"));
    assert!(
        h.status().first_sync.is_none(),
        "and the first send finishes"
    );
}

#[test]
fn a_stop_between_the_restarts_two_saves_still_checks_first() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    // The table is saved first; the source still says active.
    let path = h.root.join("tables").join(table_name(&h));
    let mut table = Table::load(&path).unwrap();
    table.restart_send();
    table.save(&path).unwrap();

    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    assert_eq!(h.engine.phase(), Some(&Phase::Checking));
    assert_eq!(h.scan(), ScanOutcome::NotActive);
}

#[test]
fn switch_vault_checks_brand_new_vault_and_preserves_current_vault_on_non_vault() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    assert_eq!(h.status().state, State::On);

    // Negative twin: picking a non-vault leaves Vault A enabled and untouched.
    let not_vault = h.root.join("not-a-vault");
    fs::create_dir_all(&not_vault).unwrap();
    assert!(matches!(
        h.engine.switch_vault(&not_vault),
        Err(TurnOnError::Refused(crate::Refusal::NotAVault))
    ));
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().vault.as_deref(), Some("Notes"));

    // Picking a valid brand-new Vault B preserves Phase::Checking (duplicate-vault check).
    let vault_b = h.root.join("VaultB");
    fs::create_dir_all(vault_b.join(".obsidian")).unwrap();
    h.engine.switch_vault(&vault_b).unwrap();
    assert_eq!(h.status().vault.as_deref(), Some("VaultB"));
    assert_eq!(h.engine.phase(), Some(&Phase::Checking));
}

#[cfg(unix)]
#[test]
fn part_unreadable_debounces_two_background_scans_fails_fast_interactively_and_preserves_streak_on_cancel()
 {
    use std::os::unix::fs::PermissionsExt;

    let mut h = Harness::turned_on();
    h.write("ok.md", "ok", T0 - 3_600_000);
    let sub = h.vault.join("locked");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join("secret.md"), "hidden").unwrap();
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o000)).unwrap();

    // First background scan stays calm (transient tolerance).
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().attention, None);

    // Cancelled scan leaves the unreadable streak untouched (does not escalate).
    for i in 0..1500 {
        h.write(&format!("p{i}.md"), "pending", T0 - 3_600_000);
    }
    let cancelled = AtomicBool::new(true);
    assert_eq!(h.engine.scan(&cancelled).unwrap(), ScanOutcome::Cancelled);
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().attention, None);

    // Second consecutive background unreadable scan surfaces PartUnreadable.
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.status().state, State::NeedsAttention);
    assert_eq!(h.status().attention, Some(crate::Attention::PartUnreadable));

    // Restoring permissions clears PartUnreadable and resets the streak.
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().attention, None);

    // Interactive scan_with_options(..., true) fails fast on the first unreadable scan.
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o000)).unwrap();
    let keep_going = AtomicBool::new(false);
    assert_eq!(
        h.engine.scan_with_options(&keep_going, true).unwrap(),
        ScanOutcome::Done
    );
    assert_eq!(h.status().state, State::NeedsAttention);
    assert_eq!(h.status().attention, Some(crate::Attention::PartUnreadable));

    // Restore permissions so tempdir cleanup succeeds.
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn turn_off_under_storage_fault_and_switch_vault_io_rollback_preserve_invariants() {
    use std::os::unix::fs::PermissionsExt;

    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    let vault_b = h._temp.path().join("VaultB");
    fs::create_dir_all(vault_b.join(".obsidian")).unwrap();

    // Make both state root and tables subdir read-only so save_source() AND
    // save_table() atomic_write both fail (exercising turn_off's non-early-return).
    let tables_dir = h.root.join("tables");
    fs::set_permissions(&tables_dir, fs::Permissions::from_mode(0o555)).unwrap();
    fs::set_permissions(&h.root, fs::Permissions::from_mode(0o555)).unwrap();
    assert!(matches!(
        h.engine.switch_vault(&vault_b),
        Err(TurnOnError::Io(_))
    ));
    // Vault A remains intact in memory when switch_vault fails on I/O.
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().vault.as_deref(), Some("Notes"));

    // Turning off under a storage fault still transitions in-memory state to Off
    // even when save_table() fails first (returning the I/O error without trapping the owner on).
    assert!(h.engine.turn_off().is_err());
    assert_eq!(h.status().state, State::Off);

    // Restore permissions for tempdir cleanup.
    fs::set_permissions(&h.root, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&tables_dir, fs::Permissions::from_mode(0o755)).unwrap();
}

// --- Cross-window pending deletion & crash-safety tests ---
// The first two tests use only the original Harness/Engine API so they can be
// run verbatim against an unpatched baseline to observe pre-fix failure.

#[test]
fn cross_window_first_grace_is_dropped() {
    let at = |min_past_ten: i64, sec: i64| T0 + (30 + min_past_ten) * 60_000 + sec * 1_000;
    let mut h = Harness::turned_on();

    // Created in 10:00-10:05 (grace ends 10:06:30).
    h.clock.set(at(4, 6));
    h.write("draft.md", "unsent thought", at(4, 3));
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.close_due(), 0);
    assert_eq!(h.status().waiting, 1);

    // Deleted and seen missing twice in 10:05-10:10 while 10:00 is still in grace.
    fs::remove_file(h.vault.join("draft.md")).unwrap();
    h.clock.set(at(5, 7));
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.close_due(), 0);

    h.clock.set(at(6, 8));
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.close_due(), 0);
    assert_eq!(h.status().waiting, 0, "pending draft dropped across window");
    assert_eq!(h.status().first_sync, None);

    // Past 10:00 grace and past 10:05 grace: zero outbox files/bytes.
    h.clock.set(at(7, 9));
    assert_eq!(h.close_due(), 0);
    assert!(outbox_files(&h).is_empty());

    h.clock.set(at(12, 14));
    assert!(h.deliver_all().is_empty());
    assert!(outbox_files(&h).is_empty());
}

#[test]
fn cross_window_pending_grace_emits_only_removed() {
    let at = |min_past_ten: i64, sec: i64| T0 + (30 + min_past_ten) * 60_000 + sec * 1_000;
    let mut h = Harness::turned_on();

    // Seal initial version first.
    h.write("note.md", "initial", T0 - 3_600_000);
    assert_eq!(h.scan(), ScanOutcome::Done);
    h.clock.advance_s(1);
    assert_eq!(h.deliver_all().len(), 1);

    // Edit in 10:00-10:05 (grace ends 10:06:30).
    h.clock.set(at(4, 6));
    h.write("note.md", "unsent revision", at(4, 3));
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.close_due(), 0);

    // Delete confirmed across boundary inside 10:00's grace.
    fs::remove_file(h.vault.join("note.md")).unwrap();
    let first_missing = at(5, 7);
    h.clock.set(first_missing);
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.close_due(), 0);

    h.clock.set(at(6, 8));
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.close_due(), 0);

    // 10:00 window has nothing to emit once its grace passes.
    h.clock.set(at(7, 9));
    assert_eq!(h.close_due(), 0);
    assert!(h.engine.next_delivery().is_none());

    // 10:05 window emits only the removal stamped at first_missing.
    h.clock.set(at(12, 14));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].1.len(), 1);
    let line = &delivered[0].1[0];
    assert_eq!(line.change, Change::Removed);
    assert_eq!(line.path, "note.md");
    assert_eq!(line.previous_path, None);
    assert_eq!(line.text, None);
    assert_eq!(line.content_hash, None);
    assert_eq!(line.changed_at, rfc(first_missing));
}

fn at_min(minutes: i64, seconds: i64) -> i64 {
    T0 + minutes * 60_000 + seconds * 1_000
}

fn all_lines(delivered: &[(Delivery, Vec<Line>)]) -> Vec<&Line> {
    delivered
        .iter()
        .flat_map(|(_, lines)| lines.iter())
        .collect()
}

fn table_path(h: &Harness) -> PathBuf {
    h.root.join("tables").join(table_name(h))
}

fn table_tmp_path(h: &Harness) -> PathBuf {
    h.root
        .join("tables")
        .join(format!(".{}.tmp", table_name(h)))
}

fn table_id_for_path(vault: &Path) -> String {
    wire::sha256_hex(vault.to_str().unwrap().as_bytes())[..16].to_owned()
}

fn open_pending_for(h: &Harness) -> crate::pending::Pending {
    let mut committed = BTreeMap::new();
    let tid = table_id_for_path(&h.vault);
    if let Ok(table) = Table::load(&table_path(h)) {
        committed.insert(tid, table.pending_tx);
    }
    crate::pending::Pending::open_with_tx(&h.root.join("pending.log"), &committed).unwrap()
}

#[test]
fn multi_window_paused_deletions_drop_edits_and_balance_first_sync() {
    // Case 1: never-sealed edited across W1 and W2, deleted in W3 while paused (sent == 0).
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("fleeting.md", "v1", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(36, 0));
    h.write("fleeting.md", "v2 longer", at_min(35, 30));
    h.scan();
    assert_eq!(h.status().waiting, 2);
    assert_eq!(h.status().first_sync.unwrap().found, 1);

    h.clock.set(at_min(41, 0));
    fs::remove_file(h.vault.join("fleeting.md")).unwrap();
    h.scan();
    h.clock.set(at_min(42, 0));
    h.scan();
    assert_eq!(h.status().waiting, 0);
    assert_eq!(h.status().first_sync, None);
    h.clock.set(at_min(60, 0));
    assert!(h.deliver_all().is_empty());

    // Case 2: sent > 0 during first sync when another pending first-sight note is deleted.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("settled.md", "stays", T0 - 3_600_000);
    h.write("drop.md", "goes", at_min(30, 30));
    h.scan();
    let sync = h.status().first_sync.unwrap();
    assert_eq!((sync.sent, sync.found), (0, 2));
    // Close and deliver only settled.md (drop.md is still in open 10:00 window).
    let first = h.deliver_all();
    assert_eq!(first.len(), 1);
    let sync = h.status().first_sync.unwrap();
    assert_eq!((sync.sent, sync.found), (1, 2));

    h.clock.set(at_min(35, 30));
    fs::remove_file(h.vault.join("drop.md")).unwrap();
    h.scan();
    h.clock.set(at_min(36, 0));
    h.scan();
    assert_eq!(h.status().waiting, 0);
    assert_eq!(h.status().first_sync, None);

    // Case 3: previously-sealed edited across W1 and W2, deleted in W3 -> only one removed.
    let mut h = Harness::turned_on();
    h.write("known.md", "v0", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    assert_eq!(h.deliver_all().len(), 1);

    h.clock.set(at_min(31, 0));
    h.write("known.md", "v1", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(36, 0));
    h.write("known.md", "v2", at_min(35, 30));
    h.scan();
    assert_eq!(h.status().waiting, 2);

    let first_missing = at_min(41, 0);
    h.clock.set(first_missing);
    fs::remove_file(h.vault.join("known.md")).unwrap();
    h.scan();
    h.clock.set(at_min(42, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].path, "known.md");
    assert_eq!(lines[0].changed_at, rfc(first_missing));
}

#[test]
fn cross_window_rename_deletion_and_mid_rename_seal_track_incarnation() {
    // Never-sealed A (W1) -> B (W2), then B deleted -> nothing emitted.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "unique-never-sealed", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(36, 0));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(37, 0));
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(38, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    assert!(h.deliver_all().is_empty());

    // Previously-sealed A (W0) -> B (W2), then B deleted -> only removed A.
    let mut h = Harness::turned_on();
    h.write("a.md", "unique-sealed", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.clock.set(at_min(31, 0));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(36, 0));
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(37, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].path, "a.md");

    // W1 seals A while A -> B is pending in W2 and A2 sits at A.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "original-body", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(35, 30));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(36, 0));
    h.write("a.md", "newcomer-body", at_min(35, 50));
    h.scan();
    // Close W1 only (10:00-10:05).
    h.clock.set(at_min(37, 0));
    assert_eq!(h.close_due(), 1);
    let sealed_w1 = h.deliver_all();
    assert_eq!(sealed_w1.len(), 1);
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(table.rows["b.md"].sealed_path.as_deref(), Some("a.md"));
    assert_eq!(
        table.rows["b.md"].sent_window.as_ref().unwrap().segment,
        "100000_300"
    );
    assert_eq!(table.rows["a.md"].sealed_path, None);
    assert_eq!(table.rows["a.md"].sent_window, None);

    // Deleting A2 emits nothing; deleting B emits removed a.md.
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(38, 0));
    h.scan();
    h.clock.set(at_min(39, 0));
    h.scan();
    assert_eq!(h.status().waiting, 1, "only B rename remains");

    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.clock.set(at_min(39, 30));
    h.scan();
    h.clock.set(at_min(40, 10));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].path, "a.md");
}

#[test]
fn slot_transfer_same_scan_both_orders_same_window_rename_and_older_mtime_restamp() {
    // 1. A (sealed) -> B (pending) -> live A2 -> B deleted keeps A2; deleting A2 emits removed A.
    let mut h = Harness::turned_on();
    h.write("a.md", "orig-a", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.clock.set(at_min(31, 0));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(31, 30));
    h.write("a.md", "fresh-a2", at_min(31, 20));
    h.scan();
    h.clock.set(at_min(32, 0));
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(33, 0));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(table.rows["a.md"].sealed_path.as_deref(), Some("a.md"));
    assert_eq!(h.status().waiting, 1, "only A2 pending");

    h.clock.set(at_min(33, 30));
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.scan();
    h.clock.set(at_min(34, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].path, "a.md");

    // 2. Same-scan deletion of both in both lexical orders.
    for (orig, moved) in [("a.md", "b.md"), ("z.md", "a.md")] {
        let mut h = Harness::turned_on();
        h.write(orig, "orig-body", T0 - 3_600_000);
        h.scan();
        h.clock.advance_s(1);
        h.deliver_all();
        h.clock.set(at_min(31, 0));
        fs::rename(h.vault.join(orig), h.vault.join(moved)).unwrap();
        h.scan();
        h.clock.set(at_min(31, 30));
        h.write(orig, "new-occupant", at_min(31, 20));
        h.scan();
        fs::remove_file(h.vault.join(orig)).unwrap();
        fs::remove_file(h.vault.join(moved)).unwrap();
        h.clock.set(at_min(32, 0));
        h.scan();
        h.clock.set(at_min(33, 0));
        h.scan();
        h.clock.set(at_min(60, 0));
        let delivered = h.deliver_all();
        let lines = all_lines(&delivered);
        assert_eq!(lines.len(), 1, "{orig} -> {moved}: {lines:?}");
        assert_eq!(lines[0].change, Change::Removed);
        assert_eq!(lines[0].path, orig);
    }

    // 3a. Slot-transferred A2 renamed A -> D in same window emits Renamed A -> D and balances found.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "orig-a", T0 - 3_600_000);
    h.write("hold.md", "keeps-first-sync-open", at_min(30, 30));
    h.scan();
    // Deliver only a.md (hold.md stays pending so first_sync remains active).
    assert_eq!(h.deliver_all().len(), 1);
    assert_eq!(h.status().first_sync.unwrap().found, 2);
    h.clock.set(at_min(31, 30));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(32, 0));
    h.write("a.md", "fresh-a2", at_min(31, 50));
    h.scan();
    assert_eq!(h.status().first_sync.unwrap().found, 3);
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.clock.set(at_min(32, 30));
    h.scan();
    h.clock.set(at_min(33, 0));
    h.scan();
    fs::rename(h.vault.join("a.md"), h.vault.join("d.md")).unwrap();
    h.clock.set(at_min(33, 30));
    h.scan();
    assert_eq!(h.status().first_sync.unwrap().found, 2);
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let d_lines = line_for(&delivered, "d.md");
    assert_eq!(d_lines.len(), 1);
    assert_eq!(d_lines[0].change, Change::Renamed);
    assert_eq!(d_lines[0].previous_path.as_deref(), Some("a.md"));
    assert_eq!(h.status().first_sync, None);

    // 3b. Slot-transferred A2 with mtime <= A.sent_window is re-stamped past sent_window.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "sealed-in-w1", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(37, 0));
    assert_eq!(h.deliver_all().len(), 1);
    // In W2 (10:05-10:10): rename A -> B, create A2 with mtime in W0 (09:40), delete B.
    h.clock.set(at_min(37, 30));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(38, 0));
    h.write("a.md", "backdated-a2", at_min(11, 0));
    h.scan();
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.clock.set(at_min(38, 30));
    h.scan();
    h.clock.set(at_min(39, 0));
    h.scan();
    // Reopen before W2 closes and verify A2 was re-stamped past 10:00 (into 10:05).
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    assert_eq!(h.close_due(), 0, "W0 entry moved to open W2");
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].0.window.segment, "100500_300");
    assert_eq!(delivered[0].1[0].path, "a.md");
    assert_eq!(delivered[0].1[0].text.as_deref(), Some("backdated-a2"));
}

#[test]
fn double_sealed_displacement_seal_delete_and_same_window_collapse() {
    let setup = || {
        let mut h = Harness::turned_on();
        h.write("a.md", "sealed-a", T0 - 3_600_000);
        h.write("c.md", "sealed-c", T0 - 3_600_000);
        h.scan();
        h.clock.advance_s(1);
        h.deliver_all();
        h.clock.set(at_min(31, 0));
        fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
        h.scan();
        h.clock.set(at_min(31, 30));
        fs::rename(h.vault.join("c.md"), h.vault.join("a.md")).unwrap();
        h.scan();
        fs::remove_file(h.vault.join("b.md")).unwrap();
        h.clock.set(at_min(32, 0));
        h.scan();
        h.clock.set(at_min(32, 30));
        h.scan();
        let table = Table::load(&table_path(&h)).unwrap();
        assert_eq!(table.rows["a.md"].sealed_path.as_deref(), Some("c.md"));
        assert_eq!(
            table.rows["a.md"].displaced_sealed_paths,
            vec!["a.md".to_owned()]
        );
        h
    };

    // (i) C seals at A, then deleting A emits only removed a.md.
    let mut h = setup();
    h.clock.set(at_min(40, 0));
    h.deliver_all();
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(table.rows["a.md"].sealed_path.as_deref(), Some("a.md"));
    assert!(table.rows["a.md"].displaced_sealed_paths.is_empty());
    assert_eq!(table.rows["a.md"].displaced_sent_window, None);
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(41, 0));
    h.scan();
    h.clock.set(at_min(42, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].path, "a.md");

    // (ii) C deleted before packing emits both removed a.md and removed c.md.
    let mut h = setup();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(33, 0));
    h.scan();
    h.clock.set(at_min(33, 30));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let mut paths: Vec<&str> = all_lines(&delivered)
        .into_iter()
        .map(|l| {
            assert_eq!(l.change, Change::Removed);
            l.path.as_str()
        })
        .collect();
    paths.sort_unstable();
    assert_eq!(paths, vec!["a.md", "c.md"]);

    // (iii) Same-window collapse C -> A -> D emits removed a.md and clears displaced.
    let mut h = setup();
    fs::rename(h.vault.join("a.md"), h.vault.join("d.md")).unwrap();
    h.clock.set(at_min(33, 0));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert!(table.rows["d.md"].displaced_sealed_paths.is_empty());
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(line_for(&delivered, "a.md")[0].change, Change::Removed);
    let d = line_for(&delivered, "d.md");
    assert_eq!(d[0].change, Change::Renamed);
    assert_eq!(d[0].previous_path.as_deref(), Some("c.md"));

    // (iv) Same-window away-and-back collapse C -> A -> C emits removed a.md and clears displaced.
    let mut h = setup();
    fs::rename(h.vault.join("a.md"), h.vault.join("c.md")).unwrap();
    h.clock.set(at_min(33, 0));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert!(table.rows["c.md"].displaced_sealed_paths.is_empty());
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(line_for(&delivered, "a.md")[0].change, Change::Removed);
    let c = line_for(&delivered, "c.md");
    assert_eq!(c[0].change, Change::Changed);
    assert_eq!(c[0].previous_path, None);
}

#[test]
fn delete_recreate_and_rename_over_pending_removed() {
    // A (sealed W0) -> deleted W1 -> A2 created W2 -> A2 deleted W3 keeps W1 removed A.
    let mut h = Harness::turned_on();
    h.write("a.md", "orig", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(31, 0));
    h.scan();
    h.clock.set(at_min(32, 0));
    h.scan();
    h.clock.set(at_min(36, 0));
    h.write("a.md", "recreated", at_min(35, 30));
    h.scan();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(41, 0));
    h.scan();
    h.clock.set(at_min(42, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].0.window.segment, "100000_300");
    assert_eq!(delivered[0].1[0].change, Change::Removed);

    // Same-window A (sealed W0) -> deleted W1 -> A2 created W1 does not over-increment found.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "orig", T0 - 3_600_000);
    h.write("keep.md", "keeps-sync", at_min(30, 30));
    h.scan();
    assert_eq!(h.deliver_all().len(), 1);
    assert_eq!(h.status().first_sync.unwrap().found, 2);
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(31, 30));
    h.scan();
    h.clock.set(at_min(32, 0));
    h.scan();
    h.clock.set(at_min(32, 30));
    h.write("a.md", "same-win-recreate", at_min(32, 20));
    h.scan();
    assert_eq!(h.status().first_sync.unwrap().found, 2);
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(33, 0));
    h.scan();
    h.clock.set(at_min(33, 30));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let a = line_for(&delivered, "a.md");
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].change, Change::Removed);
    assert_eq!(h.status().first_sync, None);

    // Renamed old -> A onto pending Removed A in W1 (same-window unsealed -> Changed A, found - 1).
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "orig-a", T0 - 3_600_000);
    h.write("old.md", "unsealed-old", at_min(30, 30));
    h.scan();
    assert_eq!(h.deliver_all().len(), 1);
    assert_eq!(h.status().first_sync.unwrap().found, 2);
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(31, 30));
    h.scan();
    h.clock.set(at_min(32, 0));
    h.scan();
    fs::rename(h.vault.join("old.md"), h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(32, 30));
    h.scan();
    assert_eq!(h.status().first_sync, None);
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change, Change::Changed);
    assert_eq!(lines[0].path, "a.md");
    assert_eq!(lines[0].text.as_deref(), Some("unsealed-old"));

    // Cross-window unsealed old (pending W0/old) onto pending Removed A in W1 defers, then moves to W2.
    let mut h = Harness::turned_on();
    h.write("a.md", "orig-a", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.clock.set(at_min(26, 0));
    h.write("old.md", "cross-win-old", at_min(25, 30));
    h.scan();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(31, 0));
    h.scan();
    h.clock.set(at_min(32, 0));
    h.scan();
    fs::rename(h.vault.join("old.md"), h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(33, 0));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert!(table.rows.contains_key("old.md"), "deferred in W1");
    assert!(!table.rows.contains_key("a.md"));
    // Next window W2: places rename without dropping W0/old or W1/Removed A.
    h.clock.set(at_min(36, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 3);
    assert_eq!(delivered[0].1[0].change, Change::Changed);
    assert_eq!(delivered[0].1[0].path, "old.md");
    assert_eq!(delivered[1].1[0].change, Change::Removed);
    assert_eq!(delivered[1].1[0].path, "a.md");
    assert_eq!(delivered[2].1[0].change, Change::Renamed);
    assert_eq!(delivered[2].1[0].path, "a.md");
    assert_eq!(delivered[2].1[0].previous_path.as_deref(), Some("old.md"));

    // Sealed old != A onto pending Removed A in W1 also defers until W2.
    let mut h = Harness::turned_on();
    h.write("a.md", "orig-a", T0 - 3_600_000);
    h.write("old.md", "sealed-old", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(31, 0));
    h.scan();
    h.clock.set(at_min(32, 0));
    h.scan();
    fs::rename(h.vault.join("old.md"), h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(33, 0));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert!(table.rows.contains_key("old.md"), "sealed rename deferred");
    h.clock.set(at_min(36, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 2);
    assert_eq!(delivered[0].1[0].change, Change::Removed);
    assert_eq!(delivered[1].1[0].change, Change::Renamed);
}

#[test]
fn deletion_collision_defers_atomically_coalesces_and_survives_clock_rollback() {
    use crate::pending::Meta;

    // Multi-target deletion: target 1 ("c.md") free, target 2 ("a.md") blocked in W2 -> atomic defer.
    let mut h = Harness::turned_on();
    h.engine.set_intake_hook(Arc::new(|_| false));
    h.write("a.md", "sealed-a", T0 - 3_600_000);
    h.write("c.md", "sealed-c", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.clock.set(at_min(31, 0));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(31, 30));
    fs::rename(h.vault.join("c.md"), h.vault.join("a.md")).unwrap();
    h.scan();
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.clock.set(at_min(32, 0));
    h.scan();
    h.clock.set(at_min(32, 30));
    h.scan();
    // Move C (at a.md) to d.md in W2 so a.md is free to host a colliding pending entry.
    h.clock.set(at_min(36, 0));
    fs::rename(h.vault.join("a.md"), h.vault.join("d.md")).unwrap();
    h.scan();
    // Inject a non-dropped non-removed entry at (W2, Notes, a.md).
    let w2 = Stamp::new(at_min(36, 0), OFFSET).window();
    {
        let mut pending = open_pending_for(&h);
        let blocker = Meta {
            change: Change::Changed,
            vault: "Notes".into(),
            path: "a.md".into(),
            previous_path: None,
            changed_at: Stamp::new(at_min(36, 0), OFFSET),
            observed_at: Stamp::new(at_min(36, 0), OFFSET),
            content_hash: Some(wire::sha256_hex(b"blocker")),
            first_sight: false,
            incarnation: Some(999),
            replaces_sealed_window: None,
        };
        pending
            .put(&[], Some((&w2, &blocker, Some("blocker"))))
            .unwrap();
        pending.sync().unwrap();
    }
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    h.engine.set_intake_hook(Arc::new(|_| false));
    fs::remove_file(h.vault.join("d.md")).unwrap();
    h.clock.set(at_min(37, 0));
    h.scan();
    let intakes_before = h.engine.intakes().len();
    let waiting_before = h.status().waiting;
    // 2nd miss in W2: must defer atomically.
    h.clock.set(at_min(38, 0));
    h.scan();
    assert_eq!(h.status().waiting, waiting_before);
    assert_eq!(h.engine.intakes().len(), intakes_before);
    assert_eq!(h.engine.intake_buf_len(), 0);
    let table = Table::load(&table_path(&h)).unwrap();
    assert!(table.rows.contains_key("d.md"));
    assert!(table.held.contains_key("d.md"));

    // Advance to W3: deletion now succeeds.
    h.clock.set(at_min(41, 0));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert!(!table.rows.contains_key("d.md"));
    assert!(!table.held.contains_key("d.md"));
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert!(
        all_lines(&delivered)
            .iter()
            .any(|l| l.change == Change::Removed && l.path == "c.md")
    );
    assert!(
        all_lines(&delivered)
            .iter()
            .any(|l| l.change == Change::Removed && l.path == "a.md")
    );

    // Colliding with a non-dropped Removed coalesces keeping max(replaces_sealed_window).
    let mut h = Harness::turned_on();
    h.write("a.md", "orig", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    let w1 = Stamp::new(at_min(31, 0), OFFSET).window();
    let later_sw = Stamp::new(at_min(10, 0), OFFSET).window();
    {
        let mut pending = open_pending_for(&h);
        let existing_rem = Meta {
            change: Change::Removed,
            vault: "Notes".into(),
            path: "a.md".into(),
            previous_path: None,
            changed_at: Stamp::new(at_min(30, 10), OFFSET),
            observed_at: Stamp::new(at_min(30, 10), OFFSET),
            content_hash: None,
            first_sight: false,
            incarnation: None,
            replaces_sealed_window: Some(later_sw.clone()),
        };
        pending.put(&[], Some((&w1, &existing_rem, None))).unwrap();
        pending.sync().unwrap();
    }
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(31, 0));
    h.scan();
    h.clock.set(at_min(32, 0));
    h.scan();
    assert_eq!(h.status().waiting, 1, "coalesced into one Removed");
    let log = open_pending_for(&h);
    let key = (w1, "Notes".to_owned(), "a.md".to_owned());
    assert_eq!(
        log.get(&key).unwrap().replaces_sealed_window,
        Some(later_sw)
    );

    // Legacy None-vs-None collision triggers deferral until the next window.
    let mut h = Harness::turned_on();
    h.engine.turn_off().unwrap();
    let w0 = Stamp::new(at_min(26, 0), OFFSET).window();
    let w1 = Stamp::new(at_min(31, 0), OFFSET).window();
    let legacy_table = serde_json::json!({
        "rows": {
            "b.md": {
                "mtime_ms": at_min(31, 0),
                "size": 4,
                "file_id": null,
                "content_hash": wire::sha256_hex(b"body"),
                "last_reported_ms": at_min(31, 0),
                "sent_window": w0
            }
        },
        "held": {
            "b.md": { "ms": at_min(31, 10), "offset_s": OFFSET }
        },
        "first_send_done": true,
        "first_sync": null,
        "first_sync_started": true
    });
    fs::write(table_path(&h), serde_json::to_vec(&legacy_table).unwrap()).unwrap();
    let rec_b = serde_json::json!({
        "replace": [],
        "entry": {
            "window": w1,
            "change": "renamed",
            "vault": "Notes",
            "path": "b.md",
            "previous_path": "a.md",
            "changed_at": { "ms": at_min(31, 0), "offset_s": OFFSET },
            "observed_at": { "ms": at_min(31, 0), "offset_s": OFFSET },
            "content_hash": wire::sha256_hex(b"body"),
            "first_sight": false,
            "text": "body"
        }
    });
    let rec_a = serde_json::json!({
        "replace": [],
        "entry": {
            "window": w1,
            "change": "changed",
            "vault": "Notes",
            "path": "a.md",
            "previous_path": null,
            "changed_at": { "ms": at_min(31, 5), "offset_s": OFFSET },
            "observed_at": { "ms": at_min(31, 5), "offset_s": OFFSET },
            "content_hash": wire::sha256_hex(b"other"),
            "first_sight": true,
            "text": "other"
        }
    });
    fs::write(h.root.join("pending.log"), format!("{rec_b}\n{rec_a}\n")).unwrap();
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    h.engine.turn_on(&h.vault).unwrap();
    h.clock.set(at_min(32, 0));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert!(table.rows.contains_key("b.md"), "legacy collision deferred");
    h.clock.set(at_min(36, 0));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert!(!table.rows.contains_key("b.md"));

    // Clock rollback (observed < sent_window) does not stall indefinitely.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "sealed", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(37, 0));
    h.deliver_all();
    h.clock.set(at_min(21, 0));
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.scan();
    h.clock.set(at_min(22, 0));
    h.scan();
    assert_eq!(h.status().waiting, 1, "not stalled under rollback");
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(all_lines(&delivered)[0].change, Change::Removed);
}

#[test]
fn one_miss_hold_does_not_delay_closing_due_windows_and_preserves_pending() {
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "pending-note", at_min(30, 30));
    h.scan();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(37, 0)); // past 10:00-10:05 grace
    h.scan(); // 1st miss: held
    assert_eq!(h.status().waiting, 1);
    assert_eq!(h.close_due(), 1, "1-miss hold must not delay close");
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].1[0].change, Change::Changed);
}

#[test]
fn unrelated_sibling_notes_stay_intact_on_cross_window_delete() {
    let mut h = Harness::turned_on();
    h.clock.set(at_min(34, 6));
    h.write("keep.md", "stays untouched\n", at_min(34, 1));
    h.write("drop.md", "goes away\n", at_min(34, 3));
    h.scan();
    fs::remove_file(h.vault.join("drop.md")).unwrap();
    h.clock.set(at_min(35, 7));
    h.scan();
    h.clock.set(at_min(36, 8));
    h.scan();
    h.clock.set(at_min(45, 0));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].1.len(), 1);
    assert_eq!(delivered[0].1[0].path, "keep.md");
    assert_eq!(delivered[0].1[0].text.as_deref(), Some("stays untouched\n"));
}

#[test]
fn already_packed_batches_and_aside_stay_byte_identical_and_file_missing_clears_sealed_fields() {
    // firstFrozen / aside stays byte-identical on delete.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "v0", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(37, 0));
    assert_eq!(h.close_due(), 1);
    let delivery = h.engine.next_delivery().unwrap();
    let frozen_bytes = fs::read(&delivery.path).unwrap();

    // Add a pending edit in W2, then delete A across boundary: edit drops, packed batch unchanged.
    h.write("a.md", "v1-unsent", at_min(36, 30));
    h.scan();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(38, 0));
    h.scan();
    h.clock.set(at_min(39, 0));
    h.scan();
    assert_eq!(fs::read(&delivery.path).unwrap(), frozen_bytes);

    // Move to aside and verify byte-identical across another delete cycle.
    h.engine.record_answer(&delivery, Answer::Invalid).unwrap();
    let mut aside_files = Vec::new();
    collect_files(&h.root.join("aside"), &mut aside_files);
    assert_eq!(aside_files.len(), 1);
    assert_eq!(fs::read(&aside_files[0]).unwrap(), frozen_bytes);

    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].1[0].change, Change::Removed);
    assert_eq!(delivered[0].1[0].path, "a.md");

    // record_file_missing clears sealed_path and displaced_sealed_paths alongside sent_window.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "v0", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(37, 0));
    assert_eq!(h.close_due(), 1);
    let delivery = h.engine.next_delivery().unwrap();
    let mut table = Table::load(&table_path(&h)).unwrap();
    let row = table.rows.get_mut("a.md").unwrap();
    row.displaced_sealed_paths = vec!["old.md".into()];
    row.displaced_sent_window = Some(delivery.window.clone());
    table.save(&table_path(&h)).unwrap();
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    fs::remove_file(&delivery.path).unwrap();
    h.engine.record_file_missing(&delivery).unwrap();
    let table = Table::load(&table_path(&h)).unwrap();
    let row = &table.rows["a.md"];
    assert_eq!(row.sent_window, None);
    assert_eq!(row.sealed_path, None);
    assert!(row.displaced_sealed_paths.is_empty());
    assert_eq!(row.displaced_sent_window, None);
}

#[test]
fn checkpoint_uncommitted_tx_rollback_on_reopen_and_in_process_error() {
    let mut h = Harness::turned_on();
    h.engine.set_intake_hook(Arc::new(|_| false));
    h.clock.set(at_min(31, 0));
    h.write("keep.md", "committed", at_min(30, 30));
    h.scan();
    let tid = table_id_for_path(&h.vault);
    let committed_tx = Table::load(&table_path(&h)).unwrap().pending_tx;
    assert!(committed_tx >= 1);
    let w1 = Stamp::new(at_min(31, 0), OFFSET).window();

    // Append uncommitted Changed and uncommitted Removed drop past committed_tx.
    let bad_change = serde_json::json!({
        "replace": [],
        "entry": {
            "window": w1,
            "change": "changed",
            "vault": "Notes",
            "path": "ghost.md",
            "previous_path": null,
            "changed_at": { "ms": at_min(31, 0), "offset_s": OFFSET },
            "observed_at": { "ms": at_min(31, 0), "offset_s": OFFSET },
            "content_hash": wire::sha256_hex(b"ghost"),
            "first_sight": true,
            "text": "ghost",
            "incarnation": 50
        },
        "tx": { "table": tid, "seq": committed_tx + 1 }
    });
    let bad_drop = serde_json::json!({
        "replace": [[w1, "Notes", "keep.md"]],
        "entry": null,
        "tx": { "table": tid, "seq": committed_tx + 2 }
    });
    {
        use std::io::Write;
        let mut f = fs::OpenOptions::new()
            .append(true)
            .open(h.root.join("pending.log"))
            .unwrap();
        writeln!(f, "{bad_change}").unwrap();
        writeln!(f, "{bad_drop}").unwrap();
    }
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    assert_eq!(h.status().waiting, 1, "keep.md survived, ghost discarded");

    // In-process apply_walk error via blocked .tmp rolls back pending, intake_buf, and self.table.
    h.engine.set_intake_hook(Arc::new(|_| false));
    let intakes_before = h.engine.intakes().len();
    let table_before = h.engine.table_snapshot().unwrap();
    fs::create_dir(table_tmp_path(&h)).unwrap();
    h.write("fail.md", "should-rollback", at_min(31, 10));
    assert!(h.engine.scan(&AtomicBool::new(false)).is_err());
    assert_eq!(h.engine.intake_buf_len(), 0);
    assert_eq!(h.status().waiting, 1);
    let snap = h.engine.table_snapshot().unwrap();
    assert_eq!(snap.rows, table_before.rows);
    assert!(snap.next_incarnation > h.engine.pending_max_incarnation());

    // Remove blocker and fail.md; next scan must not leak intakes from the failed scan.
    fs::remove_dir(table_tmp_path(&h)).unwrap();
    fs::remove_file(h.vault.join("fail.md")).unwrap();
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert_eq!(h.engine.intakes().len(), intakes_before);

    // If Table::load fails during rollback, scan_with_options retries and does not wedge in NotActive.
    let saved_table_bytes = fs::read(table_path(&h)).unwrap();
    fs::create_dir(table_tmp_path(&h)).unwrap();
    fs::write(table_path(&h), b"{corrupt").unwrap();
    h.write("retry.md", "later", at_min(31, 20));
    assert!(h.engine.scan(&AtomicBool::new(false)).is_err());
    assert!(h.engine.table_snapshot().is_none());
    assert!(h.engine.scan(&AtomicBool::new(false)).is_err());
    fs::write(table_path(&h), &saved_table_bytes).unwrap();
    fs::remove_dir(table_tmp_path(&h)).unwrap();
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert!(
        h.engine
            .table_snapshot()
            .unwrap()
            .rows
            .contains_key("retry.md")
    );

    // Unreadable unreferenced inactive table does NOT fail open; corrupt referenced table DOES.
    let unreferenced = h.root.join("tables").join("deadbeefdeadbeef.json");
    fs::write(&unreferenced, b"{not json").unwrap();
    assert!(Engine::open(h.root.clone(), Arc::new(h.clock.clone())).is_ok());

    let corrupt_ref = h.root.join("tables").join("cafebabecafebabe.json");
    fs::write(&corrupt_ref, b"{not json").unwrap();
    {
        use std::io::Write;
        let mut f = fs::OpenOptions::new()
            .append(true)
            .open(h.root.join("pending.log"))
            .unwrap();
        let rec = serde_json::json!({
            "replace": [],
            "entry": null,
            "tx": { "table": "cafebabecafebabe", "seq": 1 }
        });
        writeln!(f, "{rec}").unwrap();
    }
    assert!(Engine::open(h.root.clone(), Arc::new(h.clock.clone())).is_err());
}

#[test]
fn uncommitted_tx_does_not_resurrect_across_two_reopens() {
    use std::io::Write;
    for interleaved in [false, true] {
        let mut h = Harness::turned_on();
        h.clock.set(at_min(31, 0));
        h.write("a.md", "alpha", at_min(30, 30));
        h.scan();
        let tid = table_id_for_path(&h.vault);
        let committed_tx = Table::load(&table_path(&h)).unwrap().pending_tx;
        let w1 = Stamp::new(at_min(31, 0), OFFSET).window();

        let aborted = serde_json::json!({
            "replace": [],
            "entry": {
                "window": w1,
                "change": "changed",
                "vault": "Notes",
                "path": "aborted.md",
                "previous_path": null,
                "changed_at": { "ms": at_min(31, 1), "offset_s": OFFSET },
                "observed_at": { "ms": at_min(31, 1), "offset_s": OFFSET },
                "content_hash": wire::sha256_hex(b"aborted"),
                "first_sight": true,
                "text": "aborted",
                "incarnation": 99
            },
            "tx": { "table": tid, "seq": committed_tx + 1 }
        });
        {
            let mut f = fs::OpenOptions::new()
                .append(true)
                .open(h.root.join("pending.log"))
                .unwrap();
            writeln!(f, "{aborted}").unwrap();
            if interleaved {
                let tail = serde_json::json!({
                    "replace": [],
                    "entry": {
                        "window": w1,
                        "change": "changed",
                        "vault": "Notes",
                        "path": "kept.md",
                        "previous_path": null,
                        "changed_at": { "ms": at_min(31, 2), "offset_s": OFFSET },
                        "observed_at": { "ms": at_min(31, 2), "offset_s": OFFSET },
                        "content_hash": wire::sha256_hex(b"kept"),
                        "first_sight": false,
                        "text": "kept"
                    }
                });
                writeln!(f, "{tail}").unwrap();
            }
        }
        // Reopen 1: physically strips aborted record.
        h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
        let expected_after_first = if interleaved { 2 } else { 1 };
        assert_eq!(h.status().waiting, expected_after_first);
        let raw_log = fs::read_to_string(h.root.join("pending.log")).unwrap();
        assert!(!raw_log.contains("aborted.md"), "interleaved={interleaved}");

        // Write a new note reusing seq = committed_tx + 1.
        h.write("fresh.md", "fresh", at_min(31, 10));
        h.scan();
        assert_eq!(
            Table::load(&table_path(&h)).unwrap().pending_tx,
            committed_tx + 1
        );

        // Reopen 2: aborted.md must not resurrect.
        h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
        assert_eq!(h.status().waiting, expected_after_first + 1);
        let log_after = open_pending_for(&h);
        assert!(
            log_after
                .get(&(w1, "Notes".to_owned(), "aborted.md".to_owned()))
                .is_none()
        );
    }
}

#[test]
fn close_crash_recovery_rolls_forward_idempotently_and_handles_damaged_and_none_table() {
    // 1. Pre-commit leftover close-staging is removed leaving pending intact.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "alpha", at_min(30, 30));
    h.scan();
    let stray = h.root.join("close-staging/20261108/100000_300/1-1");
    fs::create_dir_all(&stray).unwrap();
    fs::write(stray.join("obsidian_stray.jsonl"), b"{}\n").unwrap();
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    assert!(!h.root.join("close-staging").exists());
    assert_eq!(h.status().waiting, 1);

    // 2. Post-commit staged-only recovery via scan() before mutating, plus immediate next_delivery().
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 7_200_000);
    h.scan();
    let tid = table_id_for_path(&h.vault);
    let w = Stamp::new(T0 - 7_200_000, OFFSET).window();
    let line = Line {
        change: Change::Changed,
        changed_at: rfc(T0 - 7_200_000),
        content_hash: Some(wire::sha256_hex(b"alpha")),
        observed_at: rfc(T0),
        path: "a.md".into(),
        previous_path: None,
        text: Some("alpha".into()),
        v: 1,
        vault: "Notes".into(),
    };
    let mut bytes = line.to_json();
    bytes.push(b'\n');
    let name = format!("obsidian_{}.jsonl", wire::sha256_hex(&bytes));
    let rel = format!("{}/{}/1-1/{name}", w.day, w.segment);
    let staged = h
        .root
        .join("close-staging")
        .join(&w.day)
        .join(&w.segment)
        .join("1-1")
        .join(&name);
    fs::create_dir_all(staged.parent().unwrap()).unwrap();
    fs::write(&staged, &bytes).unwrap();
    let commit = serde_json::json!({
        "close_tx": 1,
        "table_id": tid,
        "vault_name": "Notes",
        "files": [{
            "window": w,
            "name": name,
            "lines": 1,
            "first_sight": 1,
            "relative_path": rel
        }],
        "sent": [{
            "incarnation": 1,
            "path": "a.md",
            "window": w,
            "is_removed": false
        }],
        "damaged": [],
        "closed_keys": [[w, "Notes", "a.md"]]
    });
    fs::write(
        h.root.join("close-commit.json"),
        serde_json::to_vec(&commit).unwrap(),
    )
    .unwrap();
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert!(!h.root.join("close-commit.json").exists());
    assert!(!h.root.join("close-staging").exists());
    assert!(h.engine.next_delivery().is_some());
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(table.close_tx, 1);
    assert_eq!(table.rows["a.md"].sealed_path.as_deref(), Some("a.md"));

    // 3. Post-table.save() replay with damaged first_sight decrements found once only,
    //    and partial move (dest exists, staged still exists) cleans up cleanly.
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 7_200_000);
    h.write("b.md", "beta", T0 - 3_600_000);
    h.scan();
    assert_eq!(h.status().first_sync.unwrap().found, 2);
    let tid = table_id_for_path(&h.vault);
    let mut table = Table::load(&table_path(&h)).unwrap();
    table.close_tx = 1;
    table.first_sync.as_mut().unwrap().found = 1;
    table.save(&table_path(&h)).unwrap();
    let dest = h
        .root
        .join("outbox")
        .join(&w.day)
        .join(&w.segment)
        .join("1-1")
        .join(&name);
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    fs::write(&dest, &bytes).unwrap();
    let staged2 = h
        .root
        .join("close-staging")
        .join(&w.day)
        .join(&w.segment)
        .join("1-1")
        .join(&name);
    fs::create_dir_all(staged2.parent().unwrap()).unwrap();
    fs::write(&staged2, &bytes).unwrap();
    let commit_damaged = serde_json::json!({
        "close_tx": 1,
        "table_id": tid,
        "vault_name": "Notes",
        "files": [{
            "window": w,
            "name": name,
            "lines": 1,
            "first_sight": 1,
            "relative_path": rel
        }],
        "sent": [],
        "damaged": [{
            "change": "changed",
            "vault": "Notes",
            "path": "a.md",
            "previous_path": null,
            "changed_at": { "ms": T0 - 7_200_000, "offset_s": OFFSET },
            "observed_at": { "ms": T0, "offset_s": OFFSET },
            "content_hash": wire::sha256_hex(b"alpha"),
            "first_sight": true,
            "incarnation": 1
        }],
        "closed_keys": [[w, "Notes", "a.md"]]
    });
    fs::write(
        h.root.join("close-commit.json"),
        serde_json::to_vec(&commit_damaged).unwrap(),
    )
    .unwrap();
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    assert_eq!(
        h.status().first_sync.unwrap().found,
        1,
        "not decremented twice"
    );
    assert!(!staged2.exists());
    assert!(dest.exists());
    assert!(!h.root.join("close-commit.json").exists());

    // 4. Post-remove_keys (keys already gone) before deleting close-commit.json is idempotent.
    fs::write(
        h.root.join("close-commit.json"),
        serde_json::to_vec(&commit_damaged).unwrap(),
    )
    .unwrap();
    h.engine.recover_close_commit().unwrap();
    assert!(!h.root.join("close-commit.json").exists());
    assert_eq!(h.status().first_sync.unwrap().found, 1);

    // 5. close_due_windows works when self.table is None (turned off).
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 7_200_000);
    h.scan();
    h.engine.turn_off().unwrap();
    assert!(h.engine.table_snapshot().is_none());
    assert_eq!(h.close_due(), 1);
    assert!(h.engine.next_delivery().is_some());

    // 6. Damaged pending record resets renamed row by incarnation.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "alpha-unique-payload", T0 - 7_200_000);
    h.scan();
    h.clock.set(at_min(32, 0));
    fs::rename(h.vault.join("a.md"), h.vault.join("a-moved.md")).unwrap();
    h.scan();
    let log_path = h.root.join("pending.log");
    let mut raw = fs::read(&log_path).unwrap();
    let pos = raw
        .windows(b"alpha-unique-payload".len())
        .position(|w| w == b"alpha-unique-payload")
        .unwrap();
    raw[pos - 1] = b'!';
    fs::write(&log_path, &raw).unwrap();
    assert_eq!(h.engine.close_due_windows(1).unwrap(), 1);
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(table.rows["a-moved.md"].mtime_ms, i64::MIN);
    assert!(table.rows["a-moved.md"].content_hash.is_empty());
}

#[test]
fn apply_close_commit_table_save_failure_retries_and_survives_reopen() {
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "alpha", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(37, 0));
    let before = h.engine.table_snapshot().unwrap();

    fs::create_dir(table_tmp_path(&h)).unwrap();
    assert!(h.engine.close_due_windows(10).is_err());
    // self.table was NOT mutated in place before save() succeeded.
    assert_eq!(h.engine.table_snapshot().unwrap(), before);
    assert!(h.root.join("close-commit.json").exists());

    fs::remove_dir(table_tmp_path(&h)).unwrap();
    h.engine.recover_close_commit().unwrap();
    assert!(!h.root.join("close-commit.json").exists());
    assert!(!h.root.join("close-staging").exists());
    let after = h.engine.table_snapshot().unwrap();
    assert_eq!(after.close_tx, 1);
    assert_eq!(after.rows["a.md"].sealed_path.as_deref(), Some("a.md"));
    assert!(h.engine.next_delivery().is_some());

    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    let reopened = Table::load(&table_path(&h)).unwrap();
    assert_eq!(reopened.close_tx, 1);
    assert_eq!(reopened.rows["a.md"].sealed_path.as_deref(), Some("a.md"));
    assert!(h.engine.next_delivery().is_some());
}

#[test]
fn legacy_json_compatibility_split_rename_and_outbox_overlap_reconciliation() {
    // 1. Literal pre-change JSON bytes load cleanly; never-sealed cross-window drops.
    let mut h = Harness::new();
    let w1 = Stamp::new(at_min(31, 0), OFFSET).window();
    let w2 = Stamp::new(at_min(36, 0), OFFSET).window();
    let source_json = serde_json::json!({
        "enabled": true,
        "vault_root": h.vault.to_str().unwrap(),
        "vault_name": "Notes",
        "phase": { "kind": "active" }
    });
    fs::write(
        h.root.join("source.json"),
        serde_json::to_vec(&source_json).unwrap(),
    )
    .unwrap();
    let legacy_table = serde_json::json!({
        "rows": {
            "b.md": {
                "mtime_ms": at_min(36, 0),
                "size": 5,
                "file_id": null,
                "content_hash": wire::sha256_hex(b"hello"),
                "last_reported_ms": at_min(36, 0),
                "sent_window": null
            },
            "split-b.md": {
                "mtime_ms": at_min(36, 0),
                "size": 5,
                "file_id": null,
                "content_hash": wire::sha256_hex(b"world"),
                "last_reported_ms": at_min(36, 0),
                "sent_window": w1
            }
        },
        "held": {
            "b.md": { "ms": at_min(36, 10), "offset_s": OFFSET },
            "split-b.md": { "ms": at_min(36, 10), "offset_s": OFFSET }
        },
        "first_send_done": true,
        "first_sync": { "found": 2, "sent": 1 },
        "first_sync_started": true
    });
    fs::write(table_path(&h), serde_json::to_vec(&legacy_table).unwrap()).unwrap();
    let rec1 = serde_json::json!({
        "replace": [],
        "entry": {
            "window": w1,
            "change": "changed",
            "vault": "Notes",
            "path": "a.md",
            "previous_path": null,
            "changed_at": { "ms": at_min(31, 0), "offset_s": OFFSET },
            "observed_at": { "ms": at_min(31, 0), "offset_s": OFFSET },
            "content_hash": wire::sha256_hex(b"hello"),
            "first_sight": true,
            "text": "hello"
        }
    });
    let rec2 = serde_json::json!({
        "replace": [],
        "entry": {
            "window": w2,
            "change": "renamed",
            "vault": "Notes",
            "path": "b.md",
            "previous_path": "a.md",
            "changed_at": { "ms": at_min(36, 0), "offset_s": OFFSET },
            "observed_at": { "ms": at_min(36, 0), "offset_s": OFFSET },
            "content_hash": wire::sha256_hex(b"hello"),
            "first_sight": false,
            "text": "hello"
        }
    });
    let rec3 = serde_json::json!({
        "replace": [],
        "entry": {
            "window": w2,
            "change": "renamed",
            "vault": "Notes",
            "path": "split-b.md",
            "previous_path": "split-a.md",
            "changed_at": { "ms": at_min(36, 0), "offset_s": OFFSET },
            "observed_at": { "ms": at_min(36, 0), "offset_s": OFFSET },
            "content_hash": wire::sha256_hex(b"world"),
            "first_sight": false,
            "text": "world"
        }
    });
    fs::write(
        h.root.join("pending.log"),
        format!("{rec1}\n{rec2}\n{rec3}\n"),
    )
    .unwrap();
    h.clock.set(at_min(37, 0));
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    assert_eq!(h.scan(), ScanOutcome::Done);
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(
        lines.len(),
        1,
        "b.md dropped, split-b.md emits removed split-a.md"
    );
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].path, "split-a.md");

    // 2. Legacy outbox + pending overlap reconciles exact lines and skips corrupt outbox files.
    let mut h = Harness::turned_on();
    h.write("match.md", "exact", T0 - 7_200_000);
    h.write("corrupt.md", "keep-pending", T0 - 3_600_000);
    h.scan();
    let wm = Stamp::new(T0 - 7_200_000, OFFSET).window();
    let wc = Stamp::new(T0 - 3_600_000, OFFSET).window();
    let outbox_line = Line {
        change: Change::Changed,
        changed_at: rfc(T0 - 7_200_000),
        content_hash: Some(wire::sha256_hex(b"exact")),
        observed_at: rfc(T0),
        path: "match.md".into(),
        previous_path: None,
        text: Some("exact".into()),
        v: 1,
        vault: "Notes".into(),
    };
    let mut m_bytes = outbox_line.to_json();
    m_bytes.push(b'\n');
    let m_dir = h
        .root
        .join("outbox")
        .join(&wm.day)
        .join(&wm.segment)
        .join("1-1");
    fs::create_dir_all(&m_dir).unwrap();
    fs::write(
        m_dir.join(format!("obsidian_{}.jsonl", wire::sha256_hex(&m_bytes))),
        &m_bytes,
    )
    .unwrap();
    let c_dir = h
        .root
        .join("outbox")
        .join(&wc.day)
        .join(&wc.segment)
        .join("1-1");
    fs::create_dir_all(&c_dir).unwrap();
    fs::write(c_dir.join("obsidian_bad.jsonl"), b"{corrupt\n").unwrap();

    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    let log = open_pending_for(&h);
    assert!(
        log.get(&(wm.clone(), "Notes".into(), "match.md".into()))
            .is_none()
    );
    assert!(
        log.get(&(wc, "Notes".into(), "corrupt.md".into()))
            .is_some()
    );
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(table.rows["match.md"].sent_window, Some(wm));
    assert_eq!(
        table.rows["match.md"].sealed_path.as_deref(),
        Some("match.md")
    );
}

#[test]
fn intake_removal_emits_for_renamed_path_and_never_for_live_occupant() {
    // Deleting a renamed note emits removal intake for change.path.
    let mut h = Harness::turned_on();
    h.engine.set_intake_hook(Arc::new(|_| false));
    h.write("a.md", "orig-a", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.clock.set(at_min(31, 0));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    let ack = h.engine.intakes().last().unwrap().id;
    h.engine.ack_intakes(ack).unwrap();
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.clock.set(at_min(32, 0));
    h.scan();
    h.clock.set(at_min(33, 0));
    h.scan();
    let removed_paths: Vec<String> = h
        .engine
        .intakes()
        .into_iter()
        .filter(|i| i.removed)
        .map(|i| i.path)
        .collect();
    assert!(
        removed_paths.contains(&"b.md".to_owned()),
        "{removed_paths:?}"
    );

    // When origin is occupied by live A2, A2 gets no removal intake; B gets one.
    let mut h = Harness::turned_on();
    h.engine.set_intake_hook(Arc::new(|_| false));
    h.write("a.md", "orig-a", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.deliver_all();
    h.clock.set(at_min(31, 0));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(31, 30));
    h.write("a.md", "live-occupant", at_min(31, 20));
    h.scan();
    let ack = h.engine.intakes().last().unwrap().id;
    h.engine.ack_intakes(ack).unwrap();
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.clock.set(at_min(32, 0));
    h.scan();
    h.clock.set(at_min(33, 0));
    h.scan();
    let removed_paths: Vec<String> = h
        .engine
        .intakes()
        .into_iter()
        .filter(|i| i.removed)
        .map(|i| i.path)
        .collect();
    assert_eq!(removed_paths, vec!["b.md".to_owned()]);
}

#[test]
fn multi_vault_switch_closes_window_and_isolates_same_path() {
    // V1 creates A in W1, switches to V2, W1 closes, switches back to V1, deletes A -> removed A.
    let mut h = Harness::turned_on();
    let v2 = h._temp.path().join("Other");
    fs::create_dir_all(v2.join(".obsidian")).unwrap();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "v1-note", at_min(30, 30));
    h.scan();
    h.engine.switch_vault(&v2).unwrap();
    h.engine.apply_vault_list(&[]).unwrap();
    h.clock.set(at_min(37, 0));
    assert_eq!(h.close_due(), 1);
    h.engine.switch_vault(&h.vault).unwrap();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(38, 0));
    h.scan();
    h.clock.set(at_min(39, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert!(
        lines
            .iter()
            .any(|l| l.vault == "Notes" && l.change == Change::Changed)
    );
    assert!(
        lines
            .iter()
            .any(|l| l.vault == "Notes" && l.change == Change::Removed)
    );

    // Negative twin: V2 also has a.md in W1; deleting V1's a.md does not touch V2's pending a.md.
    let mut h = Harness::turned_on();
    let v2 = h._temp.path().join("Other");
    fs::create_dir_all(v2.join(".obsidian")).unwrap();
    h.clock.set(at_min(34, 6));
    h.write("a.md", "v1-draft", at_min(34, 3));
    h.scan();
    h.engine.switch_vault(&v2).unwrap();
    h.engine.apply_vault_list(&[]).unwrap();
    write_with_mtime(&v2.join("a.md"), "v2-draft", at_min(34, 4));
    h.scan();
    assert_eq!(h.status().waiting, 2);
    h.engine.switch_vault(&h.vault).unwrap();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(35, 7));
    h.scan();
    h.clock.set(at_min(36, 8));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].vault, "Other");
    assert_eq!(lines[0].change, Change::Changed);
    assert_eq!(lines[0].text.as_deref(), Some("v2-draft"));
}

#[cfg(unix)]
#[test]
fn turn_off_under_pending_close_commit_and_readonly_root() {
    let mut h = Harness::turned_on();
    if !permissions_bind(h._temp.path()) {
        return;
    }
    h.clock.set(at_min(31, 0));
    h.write("a.md", "alpha", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(37, 0));

    // Create a pending close-commit.json by blocking table.save() once.
    fs::create_dir(table_tmp_path(&h)).unwrap();
    assert!(h.engine.close_due_windows(10).is_err());
    fs::remove_dir(table_tmp_path(&h)).unwrap();
    let table_bytes_before = fs::read(table_path(&h)).unwrap();
    assert!(h.root.join("close-commit.json").exists());

    // Make state root and tables read-only so recover_close_commit() fails during turn_off().
    let tables_dir = h.root.join("tables");
    set_mode(&tables_dir, 0o555);
    set_mode(&h.root, 0o555);
    let result = h.engine.turn_off();
    let state_after = h.status().state;
    let table_after_is_none = h.engine.table_snapshot().is_none();
    set_mode(&h.root, 0o700);
    set_mode(&tables_dir, 0o700);

    assert!(result.is_err());
    assert_eq!(state_after, State::Off);
    assert!(table_after_is_none);
    assert_eq!(
        fs::read(table_path(&h)).unwrap(),
        table_bytes_before,
        "save_table skipped when close-commit recovery failed"
    );
    assert!(h.root.join("close-commit.json").exists());

    // Once writable again, reopen rolls forward cleanly.
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();
    assert!(!h.root.join("close-commit.json").exists());
    assert!(h.engine.next_delivery().is_some());
}

fn setup_unsealed_cross_window_transfer() -> Harness {
    let mut h = Harness::turned_on();
    h.write("a.md", "sealed-a", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    assert_eq!(h.deliver_all().len(), 1);
    h.clock.set(at_min(31, 0));
    h.write("c.md", "unsealed-c", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(35, 10));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(35, 20));
    fs::rename(h.vault.join("c.md"), h.vault.join("a.md")).unwrap();
    h.scan();
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.clock.set(at_min(35, 30));
    h.scan();
    h.clock.set(at_min(35, 40));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(table.rows["a.md"].sent_window, None);
    assert_eq!(table.rows["a.md"].sealed_path, None);
    assert_eq!(
        table.rows["a.md"].displaced_sealed_paths,
        vec!["a.md".to_owned()]
    );
    assert_eq!(
        table.rows["a.md"].displaced_sent_window,
        Some(Stamp::new(T0 - 3_600_000, OFFSET).window())
    );
    h
}

#[test]
fn slot_transfer_unsealed_cross_window_w1_closes_before_w2_and_deletes() {
    let close_w1 = || {
        let mut h = setup_unsealed_cross_window_transfer();
        h.clock.set(at_min(37, 0));
        let closed_w1 = h.deliver_all();
        assert_eq!(closed_w1.len(), 1);
        assert_eq!(closed_w1[0].0.window.segment, "100000_300");
        assert_eq!(closed_w1[0].1.len(), 1);
        assert_eq!(closed_w1[0].1[0].change, Change::Changed);
        assert_eq!(closed_w1[0].1[0].path, "c.md");
        let table = Table::load(&table_path(&h)).unwrap();
        assert_eq!(table.rows["a.md"].sealed_path.as_deref(), Some("c.md"));
        assert_eq!(
            table.rows["a.md"].sent_window.as_ref().unwrap().segment,
            "100000_300"
        );
        assert_eq!(
            table.rows["a.md"].displaced_sealed_paths,
            vec!["a.md".to_owned()]
        );
        h
    };

    // Deleting a.md before W2 closes emits both removed a.md and removed c.md.
    let mut h = close_w1();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(38, 0));
    h.scan();
    h.clock.set(at_min(39, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let mut paths: Vec<&str> = all_lines(&delivered)
        .into_iter()
        .map(|l| {
            assert_eq!(l.change, Change::Removed);
            l.path.as_str()
        })
        .collect();
    paths.sort_unstable();
    assert_eq!(paths, vec!["a.md", "c.md"]);

    // Letting W2 close Renamed c -> a clears displaced_sealed_paths; later delete emits only a.md.
    let mut h = close_w1();
    h.clock.set(at_min(42, 0));
    let closed_w2 = h.deliver_all();
    let w2_lines = all_lines(&closed_w2);
    assert_eq!(w2_lines.len(), 1);
    assert_eq!(w2_lines[0].change, Change::Renamed);
    assert_eq!(w2_lines[0].path, "a.md");
    assert_eq!(w2_lines[0].previous_path.as_deref(), Some("c.md"));
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(table.rows["a.md"].sealed_path.as_deref(), Some("a.md"));
    assert!(table.rows["a.md"].displaced_sealed_paths.is_empty());
    assert_eq!(table.rows["a.md"].displaced_sent_window, None);

    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(43, 0));
    h.scan();
    h.clock.set(at_min(44, 0));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].path, "a.md");
}

#[test]
fn slot_transfer_unsealed_cross_window_backdated_w0_closes_before_w2() {
    let mut h = Harness::turned_on();
    h.clock.set(at_min(36, 0));
    h.write("a.md", "sealed-a-w1", at_min(35, 30));
    h.scan();
    h.clock.set(at_min(41, 40));
    assert_eq!(h.deliver_all().len(), 1);

    h.clock.set(at_min(42, 0));
    h.write("c.md", "backdated-c-w0", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(42, 20));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(42, 40));
    fs::rename(h.vault.join("c.md"), h.vault.join("a.md")).unwrap();
    h.scan();
    fs::remove_file(h.vault.join("b.md")).unwrap();
    h.clock.set(at_min(43, 0));
    h.scan();
    h.clock.set(at_min(43, 20));
    h.scan();

    let closed_w0 = h.deliver_all();
    assert_eq!(closed_w0.len(), 1);
    assert_eq!(closed_w0[0].0.window.segment, "100000_300");
    assert_eq!(closed_w0[0].1.len(), 1);
    assert_eq!(closed_w0[0].1[0].change, Change::Changed);
    assert_eq!(closed_w0[0].1[0].path, "c.md");

    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(44, 0));
    h.scan();
    h.clock.set(at_min(44, 20));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let mut paths: Vec<&str> = all_lines(&delivered)
        .into_iter()
        .map(|l| {
            assert_eq!(l.change, Change::Removed);
            l.path.as_str()
        })
        .collect();
    paths.sort_unstable();
    assert_eq!(paths, vec!["a.md", "c.md"]);
}

#[test]
fn slot_transfer_unsealed_cross_window_rename_collapse_emits_removed() {
    let w0 = Stamp::new(T0 - 3_600_000, OFFSET).window();
    let w2 = Stamp::new(at_min(35, 0), OFFSET).window();
    for dest in ["d.md", "c.md"] {
        let mut h = setup_unsealed_cross_window_transfer();
        h.clock.set(at_min(35, 50));
        fs::rename(h.vault.join("a.md"), h.vault.join(dest)).unwrap();
        h.scan();
        let table = Table::load(&table_path(&h)).unwrap();
        assert!(table.rows[dest].displaced_sealed_paths.is_empty());
        assert_eq!(table.rows[dest].displaced_sent_window, None);
        let log = open_pending_for(&h);
        let removed = log
            .get(&(w2.clone(), "Notes".into(), "a.md".into()))
            .expect("displaced removal queued");
        assert_eq!(removed.change, Change::Removed);
        assert_eq!(removed.replaces_sealed_window.as_ref(), Some(&w0));
        drop(log);

        fs::remove_file(h.vault.join(dest)).unwrap();
        h.clock.set(at_min(36, 0));
        h.scan();
        h.clock.set(at_min(36, 10));
        h.scan();
        h.clock.set(at_min(60, 0));
        let delivered = h.deliver_all();
        let lines = all_lines(&delivered);
        assert_eq!(lines.len(), 1, "dest={dest}: {lines:?}");
        assert_eq!(lines[0].change, Change::Removed);
        assert_eq!(lines[0].path, "a.md");
    }

    // Normal sealed a -> b (W1) -> b -> a (W2) -> a -> d (W2) emits no spurious removed a.md,
    // and deleting d before W1 closes still emits removed a.md.
    let mut h = Harness::turned_on();
    h.write("a.md", "sealed-a", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    assert_eq!(h.deliver_all().len(), 1);
    h.clock.set(at_min(31, 0));
    fs::rename(h.vault.join("a.md"), h.vault.join("b.md")).unwrap();
    h.scan();
    h.clock.set(at_min(35, 20));
    fs::rename(h.vault.join("b.md"), h.vault.join("a.md")).unwrap();
    h.scan();
    h.clock.set(at_min(35, 40));
    fs::rename(h.vault.join("a.md"), h.vault.join("d.md")).unwrap();
    h.scan();
    let log = open_pending_for(&h);
    assert!(
        log.get(&(w2, "Notes".into(), "a.md".into())).is_none(),
        "no spurious removed a.md on round-trip rename"
    );
    drop(log);

    fs::remove_file(h.vault.join("d.md")).unwrap();
    h.clock.set(at_min(36, 0));
    h.scan();
    h.clock.set(at_min(36, 15));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].path, "a.md");
}

#[test]
fn slot_transfer_unsealed_cross_window_delete_before_w1_closes_no_spurious_c() {
    let mut h = setup_unsealed_cross_window_transfer();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(36, 0));
    h.scan();
    h.clock.set(at_min(36, 15));
    h.scan();
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].change, Change::Removed);
    assert_eq!(lines[0].path, "a.md");
}

#[cfg(unix)]
#[test]
fn failed_rollback_blocks_close_of_uncommitted_removed_and_recovers() {
    struct RestoreMode(PathBuf);
    impl Drop for RestoreMode {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
        }
    }

    let mut h = Harness::turned_on();
    if !permissions_bind(h._temp.path()) {
        return;
    }
    h.write("a.md", "orig-a", T0 - 7_200_000);
    h.scan();
    h.clock.advance_s(1);
    assert_eq!(h.deliver_all().len(), 1);
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(31, 0));
    h.scan();

    let tables_dir = h.root.join("tables");
    let guard = RestoreMode(tables_dir.clone());
    set_mode(&tables_dir, 0o000);
    h.clock.set(at_min(32, 0));
    assert!(h.engine.scan(&AtomicBool::new(false)).is_err());
    assert!(h.engine.pending_needs_rollback());

    h.clock.set(at_min(37, 0));
    assert!(h.engine.close_due_windows(10).is_err());
    assert!(!h.root.join("close-commit.json").exists());
    assert!(outbox_files(&h).is_empty());
    assert_eq!(h.status().attention, Some(crate::Attention::Storage));

    h.write("a.md", "orig-a", T0 - 7_200_000);
    drop(guard);
    assert_eq!(h.scan(), ScanOutcome::Done);
    assert!(!h.engine.pending_needs_rollback());
    assert_eq!(h.close_due(), 0);
    assert!(outbox_files(&h).is_empty());

    // A pending close-commit.json alongside needs_rollback() rolls back first once readable.
    let mut h = Harness::turned_on();
    h.write("a.md", "orig-a", T0 - 7_200_000);
    h.scan();
    h.clock.advance_s(1);
    assert_eq!(h.deliver_all().len(), 1);
    h.write("b.md", "committed-b", T0 - 3_600_000);
    h.scan();
    let snap = h.engine.table_snapshot().unwrap();
    let b_inc = snap.rows["b.md"].incarnation;
    let next_close_tx = snap.close_tx + 1;
    let wb = Stamp::new(T0 - 3_600_000, OFFSET).window();
    let tid = table_id_for_path(&h.vault);

    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(31, 0));
    h.scan();

    let tables_dir = h.root.join("tables");
    let guard = RestoreMode(tables_dir.clone());
    set_mode(&tables_dir, 0o000);
    h.clock.set(at_min(32, 0));
    assert!(h.engine.scan(&AtomicBool::new(false)).is_err());
    assert!(h.engine.pending_needs_rollback());

    let line = Line {
        change: Change::Changed,
        changed_at: rfc(T0 - 3_600_000),
        content_hash: Some(wire::sha256_hex(b"committed-b")),
        observed_at: rfc(T0 + 1_000),
        path: "b.md".into(),
        previous_path: None,
        text: Some("committed-b".into()),
        v: 1,
        vault: "Notes".into(),
    };
    let mut bytes = line.to_json();
    bytes.push(b'\n');
    let name = format!("obsidian_{}.jsonl", wire::sha256_hex(&bytes));
    let rel = format!("{}/{}/1-1/{name}", wb.day, wb.segment);
    let staged = h
        .root
        .join("close-staging")
        .join(&wb.day)
        .join(&wb.segment)
        .join("1-1")
        .join(&name);
    fs::create_dir_all(staged.parent().unwrap()).unwrap();
    fs::write(&staged, &bytes).unwrap();
    let commit = serde_json::json!({
        "close_tx": next_close_tx,
        "table_id": tid,
        "vault_name": "Notes",
        "files": [{
            "window": wb,
            "name": name,
            "lines": 1,
            "first_sight": 1,
            "relative_path": rel
        }],
        "sent": [{
            "incarnation": b_inc,
            "path": "b.md",
            "window": wb,
            "is_removed": false
        }],
        "damaged": [],
        "closed_keys": [[wb, "Notes", "b.md"]]
    });
    fs::write(
        h.root.join("close-commit.json"),
        serde_json::to_vec(&commit).unwrap(),
    )
    .unwrap();

    h.clock.set(at_min(37, 0));
    assert!(h.engine.close_due_windows(10).is_err());
    assert!(h.root.join("close-commit.json").exists());
    assert!(outbox_files(&h).is_empty());

    h.write("a.md", "orig-a", T0 - 7_200_000);
    drop(guard);
    assert_eq!(h.close_due(), 0);
    assert!(!h.engine.pending_needs_rollback());
    assert!(!h.root.join("close-commit.json").exists());
    assert!(!h.root.join("close-staging").exists());
    assert_eq!(h.scan(), ScanOutcome::Done);
    let delivered = h.deliver_all();
    let lines = all_lines(&delivered);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].change, Change::Changed);
    assert_eq!(lines[0].path, "b.md");
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(table.rows["b.md"].sealed_path.as_deref(), Some("b.md"));
    assert_eq!(h.status().state, State::On);
    assert_eq!(h.status().attention, None);
}

#[test]
fn compact_preserves_causal_order_for_cross_window_replace_and_recreate() {
    let mut h = Harness::turned_on();
    h.write("a.md", "v0-sealed", T0 - 7_200_000);
    h.scan();
    h.clock.advance_s(1);
    assert_eq!(h.deliver_all().len(), 1);

    h.clock.set(at_min(31, 0));
    h.write("a.md", "v1-edited", at_min(30, 30));
    h.scan();

    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(at_min(35, 30));
    h.scan();
    h.clock.set(at_min(35, 50));
    h.scan();

    h.clock.set(at_min(36, 0));
    h.write("a.md", "v2-recreated-in-w1", at_min(30, 40));
    h.scan();

    h.engine.compact_pending().unwrap();
    h.engine = Engine::open(h.root.clone(), Arc::new(h.clock.clone())).unwrap();

    let w1 = Stamp::new(at_min(30, 30), OFFSET).window();
    let log = open_pending_for(&h);
    let meta = log
        .get(&(w1.clone(), "Notes".into(), "a.md".into()))
        .expect("recreated W1 entry survived compaction");
    assert_eq!(meta.change, Change::Changed);
    drop(log);

    h.clock.set(at_min(37, 0));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].0.window, w1);
    assert_eq!(delivered[0].1.len(), 1);
    assert_eq!(delivered[0].1[0].change, Change::Changed);
    assert_eq!(delivered[0].1[0].path, "a.md");
    assert_eq!(
        delivered[0].1[0].text.as_deref(),
        Some("v2-recreated-in-w1")
    );
}

#[test]
fn displaced_sent_window_survives_chained_transfer_and_clock_rollback() {
    let w0_ms = T0 - 3_600_000;
    let w0 = Stamp::new(w0_ms, OFFSET).window();
    let w3 = Stamp::new(at_min(40, 0), OFFSET).window();

    // (a) 3-hop chain: A sealed W0, C created W1, A->B / C->A / B deleted in W2,
    // then C renamed A->D in W3, backdated A3 created at A (<= W0), and D deleted in W3.
    let mut h = setup_unsealed_cross_window_transfer();
    h.clock.set(at_min(40, 10));
    fs::rename(h.vault.join("a.md"), h.vault.join("d.md")).unwrap();
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert_eq!(
        table.rows["d.md"].displaced_sealed_paths,
        vec!["a.md".to_owned()]
    );
    assert_eq!(table.rows["d.md"].displaced_sent_window.as_ref(), Some(&w0));

    h.clock.set(at_min(40, 20));
    h.write("a.md", "backdated-a3", w0_ms - 3_600_000);
    h.scan();
    fs::remove_file(h.vault.join("d.md")).unwrap();
    h.clock.set(at_min(40, 30));
    h.scan();
    h.clock.set(at_min(40, 40));
    h.scan();

    let table = Table::load(&table_path(&h)).unwrap();
    assert!(!table.rows.contains_key("d.md"));
    assert_eq!(table.rows["a.md"].sent_window.as_ref(), Some(&w0));
    assert!(table.rows["a.md"].displaced_sealed_paths.is_empty());
    assert_eq!(table.rows["a.md"].displaced_sent_window, None);
    assert_eq!(h.close_due(), 0, "backdated A3 re-stamped into open W3");
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].0.window, w3);
    assert_eq!(delivered[0].1.len(), 1);
    assert_eq!(delivered[0].1[0].change, Change::Changed);
    assert_eq!(delivered[0].1[0].path, "a.md");
    assert_eq!(delivered[0].1[0].text.as_deref(), Some("backdated-a3"));

    // (b) Clock rollback into W0 defers deleting A instead of emitting Removed inside W0.
    let mut h = setup_unsealed_cross_window_transfer();
    fs::remove_file(h.vault.join("a.md")).unwrap();
    h.clock.set(w0_ms + 60_000);
    h.scan();
    h.clock.set(w0_ms + 120_000);
    h.scan();

    let table = Table::load(&table_path(&h)).unwrap();
    assert!(table.rows.contains_key("a.md"), "removal deferred in W0");
    let log = open_pending_for(&h);
    assert!(
        log.get(&(w0.clone(), "Notes".into(), "a.md".into()))
            .is_none(),
        "must not emit Removed a.md inside sealed W0"
    );
    drop(log);

    h.clock.set(at_min(40, 10));
    h.scan();
    let table = Table::load(&table_path(&h)).unwrap();
    assert!(!table.rows.contains_key("a.md"));
    let log = open_pending_for(&h);
    let removed = log
        .get(&(w3.clone(), "Notes".into(), "a.md".into()))
        .expect("Removed a.md queued once past W0");
    assert_eq!(removed.change, Change::Removed);
    assert_eq!(removed.replaces_sealed_window.as_ref(), Some(&w0));
    drop(log);
    h.clock.set(at_min(60, 0));
    let delivered = h.deliver_all();
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].0.window, w3);
    assert_eq!(delivered[0].1[0].change, Change::Removed);
    assert_eq!(delivered[0].1[0].path, "a.md");
}

#[cfg(unix)]
#[test]
fn reconcile_legacy_outbox_overlap_orders_aside_before_later_outbox() {
    let mut h = Harness::turned_on();
    if !permissions_bind(h._temp.path()) {
        return;
    }
    h.clock.set(at_min(31, 0));
    h.write("c.md", "note-c", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(36, 0));
    fs::rename(h.vault.join("c.md"), h.vault.join("a.md")).unwrap();
    h.scan();

    let w1 = Stamp::new(at_min(30, 30), OFFSET).window();
    let w2 = Stamp::new(at_min(36, 0), OFFSET).window();
    let mut log = open_pending_for(&h);
    let (w1_line, _) = log
        .read_line(&(w1.clone(), "Notes".into(), "c.md".into()))
        .unwrap();
    let (w2_line, _) = log
        .read_line(&(w2.clone(), "Notes".into(), "a.md".into()))
        .unwrap();
    drop(log);

    let mut w1_bytes = w1_line.to_json();
    w1_bytes.push(b'\n');
    let aside_dir = h
        .root
        .join("aside")
        .join(&w1.day)
        .join(&w1.segment)
        .join("1-1");
    fs::create_dir_all(&aside_dir).unwrap();
    fs::write(
        aside_dir.join(format!("obsidian_{}.jsonl", wire::sha256_hex(&w1_bytes))),
        &w1_bytes,
    )
    .unwrap();

    let mut w2_bytes = w2_line.to_json();
    w2_bytes.push(b'\n');
    let outbox_dir = h
        .root
        .join("outbox")
        .join(&w2.day)
        .join(&w2.segment)
        .join("1-0");
    fs::create_dir_all(&outbox_dir).unwrap();
    fs::write(
        outbox_dir.join(format!("obsidian_{}.jsonl", wire::sha256_hex(&w2_bytes))),
        &w2_bytes,
    )
    .unwrap();

    // Keep W1 in aside across restore_aside() so reconciliation visits outbox W2 first unless sorted.
    set_mode(&aside_dir, 0o555);
    let reopened = Engine::open(h.root.clone(), Arc::new(h.clock.clone()));
    set_mode(&aside_dir, 0o700);
    h.engine = reopened.unwrap();

    let log = open_pending_for(&h);
    assert!(log.get(&(w1, "Notes".into(), "c.md".into())).is_none());
    assert!(
        log.get(&(w2.clone(), "Notes".into(), "a.md".into()))
            .is_none()
    );
    let table = Table::load(&table_path(&h)).unwrap();
    let row = &table.rows["a.md"];
    assert_eq!(row.sent_window, Some(w2));
    assert_eq!(row.sealed_path.as_deref(), Some("a.md"));
    assert!(row.displaced_sealed_paths.is_empty());
    assert_eq!(row.displaced_sent_window, None);
}

#[test]
fn close_due_windows_skips_recovery_when_clean_and_recovers_after_pre_and_post_remove_faults() {
    // (a) Clean open leaves needs_recovery == false; 10 idle close_due_windows calls never
    // run recover_close_commit (a sentinel close-commit.json planted after open stays untouched).
    let mut h = Harness::turned_on();
    assert!(!h.engine.has_pending_windows());
    assert!(!h.engine.needs_recovery());
    let sentinel = h.root.join("close-commit.json");
    fs::write(&sentinel, b"not-json-sentinel").unwrap();
    for _ in 0..10 {
        assert_eq!(h.engine.close_due_windows(10).unwrap(), 0);
    }
    assert_eq!(fs::read(&sentinel).unwrap(), b"not-json-sentinel");
    // Full scan_with_options still checks recovery, surfaces the out-of-band sentinel,
    // and arms needs_recovery() fail-closed until recovery succeeds.
    assert!(h.engine.scan(&AtomicBool::new(false)).is_err());
    assert!(h.engine.needs_recovery());
    fs::remove_file(&sentinel).unwrap();
    assert_eq!(h.engine.close_due_windows(0).unwrap(), 0);
    assert!(!h.engine.needs_recovery());

    // (b1) Fault BEFORE remove_keys (table save failure): both has_pending_windows and
    // needs_recovery stay true; next close_due_windows rolls forward and clears needs_recovery.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("a.md", "alpha", at_min(30, 30));
    h.scan();
    assert!(h.engine.has_pending_windows());
    h.clock.set(at_min(37, 0));
    fs::create_dir(table_tmp_path(&h)).unwrap();
    assert!(h.engine.close_due_windows(10).is_err());
    assert!(h.engine.has_pending_windows());
    assert!(h.engine.needs_recovery());
    assert!(h.root.join("close-commit.json").exists());

    fs::remove_dir(table_tmp_path(&h)).unwrap();
    assert_eq!(h.engine.close_due_windows(10).unwrap(), 0);
    assert!(!h.engine.has_pending_windows());
    assert!(!h.engine.needs_recovery());
    assert!(!h.root.join("close-commit.json").exists());
    assert!(!h.root.join("close-staging").exists());
    assert!(h.engine.next_delivery().is_some());

    // (b2) Fault AFTER remove_keys: has_pending_windows == false while needs_recovery == true;
    // next close_due_windows still runs recovery and cleans up close-commit.json & close-staging.
    let mut h = Harness::turned_on();
    h.clock.set(at_min(31, 0));
    h.write("b.md", "beta", at_min(30, 30));
    h.scan();
    h.clock.set(at_min(37, 0));
    h.engine.set_fail_after_remove_keys(true);
    assert!(h.engine.close_due_windows(10).is_err());
    assert!(
        !h.engine.has_pending_windows(),
        "keys were already removed before post-remove fault"
    );
    assert!(
        h.engine.needs_recovery(),
        "needs_recovery must remain true after post-remove fault"
    );
    assert!(h.root.join("close-commit.json").exists());

    h.engine.set_fail_after_remove_keys(false);
    assert_eq!(h.engine.close_due_windows(10).unwrap(), 0);
    assert!(!h.engine.needs_recovery());
    assert!(!h.root.join("close-commit.json").exists());
    assert!(!h.root.join("close-staging").exists());
    assert!(h.engine.next_delivery().is_some());
}

#[cfg(unix)]
#[test]
fn close_due_windows_double_fault_keeps_needs_recovery_armed_after_rollback() {
    struct RestoreMode(PathBuf);
    impl Drop for RestoreMode {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
        }
    }

    let mut h = Harness::turned_on();
    if !permissions_bind(h._temp.path()) {
        return;
    }
    h.write("a.md", "orig-a", T0 - 7_200_000);
    h.clock.set(at_min(31, 0));
    h.scan();

    // Force pending.needs_rollback() == true by writing a change and blocking tables dir
    // so scan() appends an uncommitted pending tx before failing on table.save().
    h.write("b.md", "uncommitted-b", at_min(31, 30));
    let tables_dir = h.root.join("tables");
    let guard = RestoreMode(tables_dir.clone());
    set_mode(&tables_dir, 0o000);
    h.clock.set(at_min(32, 0));
    assert!(h.engine.scan(&AtomicBool::new(false)).is_err());
    assert!(h.engine.pending_needs_rollback());
    assert!(h.engine.needs_recovery());
    drop(guard);

    // Plant corrupt close-commit.json so rollback_pending() succeeds while
    // recover_close_commit() fails.
    let commit_path = h.root.join("close-commit.json");
    let staging_dir = h.root.join("close-staging");
    fs::create_dir_all(&staging_dir).unwrap();
    fs::write(&commit_path, b"{corrupt").unwrap();

    assert!(h.engine.close_due_windows(10).is_err());
    assert!(
        !h.engine.pending_needs_rollback(),
        "rollback_pending() succeeded before close recovery failed"
    );
    assert!(
        h.engine.needs_recovery(),
        "close_recovery_needed must remain armed after double-fault"
    );

    // Clear the corrupt close-commit.json; next close_due_windows(0) runs ONLY recovery,
    // removes close-staging, and clears needs_recovery only on Ok(()).
    fs::remove_file(&commit_path).unwrap();
    assert_eq!(h.engine.close_due_windows(0).unwrap(), 0);
    assert!(!h.engine.needs_recovery());
    assert!(!staging_dir.exists());
}

#[test]
fn aside_count_tracks_refused_files_refreshes_on_scan_and_clears_on_restart_send() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.close_due();
    let file = h.engine.next_delivery().unwrap();
    assert_eq!(h.status().aside_count, 0);

    h.engine.record_answer(&file, Answer::Invalid).unwrap();
    assert_eq!(h.status().aside_count, 1);

    // Removing the file from aside/ on disk clears aside_count on the next scan without restart.
    let mut aside_files = Vec::new();
    collect_files(&h.root.join("aside"), &mut aside_files);
    assert_eq!(aside_files.len(), 1);
    fs::remove_file(&aside_files[0]).unwrap();
    h.scan();
    assert_eq!(h.status().aside_count, 0);

    // Setting another file aside and calling restart_send restores it into outbox and clears aside_count.
    h.write("b.md", "beta", T0);
    h.clock.advance_s(600);
    h.scan();
    h.clock.advance_s(600);
    h.close_due();
    let second = h.engine.next_delivery().unwrap();
    h.engine.record_answer(&second, Answer::Invalid).unwrap();
    assert_eq!(h.status().aside_count, 1);

    h.engine.restart_send().unwrap();
    assert_eq!(h.status().aside_count, 0);
    assert!(h.engine.next_delivery().is_some());
}

#[test]
fn restart_send_succeeds_after_aside_directory_is_removed() {
    let mut h = Harness::turned_on();
    h.write("a.md", "alpha", T0 - 3_600_000);
    h.scan();
    h.clock.advance_s(1);
    h.close_due();
    let file = h.engine.next_delivery().unwrap();
    h.engine.record_answer(&file, Answer::Invalid).unwrap();
    assert_eq!(h.status().aside_count, 1);

    // Removing the entire aside/ directory while running must not abort restart_send().
    fs::remove_dir_all(h.root.join("aside")).unwrap();
    h.engine.restart_send().unwrap();
    assert_eq!(h.status().aside_count, 0);
}
