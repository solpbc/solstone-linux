// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! What the screenshots source knows and decides, with no journal in it: the
//! folder, which of its images are screenshots, what the owner chose to bring in,
//! the pauses that skip, and where each screenshot stands.
//!
//! The record is `state/screenshots/ledger.json`. It names no journal: a new
//! pairing asks how far back again, and the journal answers what it already holds.

#[cfg(test)]
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use solstone_folder_sync::files::{self as folder_sync, ListingError, hash_local_file, settled};
use solstone_vault::Clock;

use super::folder::{self, Places};
use super::proof::{self, FileStamp, Proof, Recents};

/// What the journal keeps as it is.
pub(crate) const ACCEPTED: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
/// What the desktop's screenshot tools can also save, converted to PNG here.
pub(crate) const CONVERTED: [&str; 9] = [
    "avif", "heif", "heic", "jxl", "bmp", "tif", "tiff", "gif", "jp2",
];
/// A file written this recently may still be being written.
const SETTLE_MS: i64 = 2_000;
const DAY_MS: i64 = 86_400_000;
/// A screenshot ahead of the journal's day, or one the journal couldn't take right
/// now, is offered again after this long, then longer.
const RETRY_MS: [i64; 4] = [30_000, 120_000, 600_000, 1_800_000];
const LEDGER: &str = "ledger.json";
const UNREADABLE_THRESHOLD: u8 = 2;

/// How far back the owner chose to start.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Span {
    #[serde(rename = "last_30_days")]
    Last30Days,
    #[serde(rename = "last_6_months")]
    Last6Months,
    #[serde(rename = "last_year")]
    LastYear,
    #[serde(rename = "all")]
    All,
    #[serde(rename = "today")]
    Today,
}

impl Span {
    pub const ALL: [Self; 5] = [
        Self::Last30Days,
        Self::Last6Months,
        Self::LastYear,
        Self::All,
        Self::Today,
    ];

    pub fn parse(text: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(text.to_owned())).ok()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Last30Days => "last_30_days",
            Self::Last6Months => "last_6_months",
            Self::LastYear => "last_year",
            Self::All => "all",
            Self::Today => "today",
        }
    }

    /// Where this span begins, for a choice made at `now_ms`.
    fn start_ms(self, now_ms: i64, offset_s: i32) -> i64 {
        match self {
            Self::Last30Days => now_ms - 30 * DAY_MS,
            Self::Last6Months => now_ms - 183 * DAY_MS,
            Self::LastYear => now_ms - 365 * DAY_MS,
            Self::All => i64::MIN,
            Self::Today => {
                let local = now_ms + i64::from(offset_s) * 1000;
                local - local.rem_euclid(DAY_MS) - i64::from(offset_s) * 1000
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Never turned on.
    #[default]
    NotSetUp,
    /// Choosing how far back. Nothing is sent until the confirm.
    Choosing,
    On,
    /// Turned off by the owner.
    Off,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TakenFrom {
    Platform,
    File,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ItemState {
    /// Waiting to go to the journal.
    Waiting,
    /// In the journal: kept, or already there.
    Delivered,
    /// Deleted or changed in the folder before it was sent. It never goes.
    Gone,
    /// Final: a file that couldn't be converted, too big, or refused by the journal.
    CantComeIn,
    /// Held from an earlier choice, and outside the span the owner chose since.
    Left,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Item {
    pub path: PathBuf,
    pub captured_ms: i64,
    pub offset_s: i32,
    pub taken_from: TakenFrom,
    pub state: ItemState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<i64>,
    #[serde(default)]
    pub tries: u32,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Ledger {
    pub v: u32,
    pub mode: Mode,
    /// The source has been on before, so turning it on says S17.
    #[serde(default)]
    pub returning: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_folder: Option<PathBuf>,
    /// The folder was there while the source was set up, so its going is a fault.
    #[serde(default)]
    pub folder_seen: bool,
    /// Where the chosen span begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_from_ms: Option<i64>,
    /// Pauses in this on period, as `[start, end)`.
    #[serde(default)]
    pub pauses: Vec<[i64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_since_ms: Option<i64>,
    /// Keyed by the SHA-256 of the file in the folder.
    #[serde(default)]
    pub items: BTreeMap<String, Item>,
    /// What the last confirm brought in, so its count completes on its own.
    #[serde(default)]
    pub backfill: BTreeSet<String>,
    /// When the folder was last looked at. Kept in memory only: a look that finds
    /// nothing new must not rewrite the record.
    #[serde(skip)]
    pub last_checked_ms: Option<i64>,
}

/// One proven screenshot in the folder.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Found {
    pub id: String,
    pub path: PathBuf,
    pub captured_ms: i64,
    pub offset_s: i32,
    pub taken_from: TakenFrom,
}

/// What a look at the folder found.
#[derive(Clone, Debug, Default)]
pub(crate) struct Look {
    pub found: Vec<Found>,
    /// Proven screenshots whose bytes couldn't be read, with when they were taken.
    pub unreadable: Vec<(PathBuf, i64)>,
    /// The folder is there.
    pub present: bool,
    pub incomplete: bool,
    /// Whether the resolved folder existed as a directory during this look.
    folder_dir_present: bool,
    deferred: BTreeSet<PathBuf>,
}

/// A screenshot ready to send.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Delivery {
    pub id: String,
    pub path: PathBuf,
    pub captured_ms: i64,
    pub offset_s: i32,
    pub taken_from: TakenFrom,
}

/// How one send ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    Delivered,
    CantComeIn,
    /// Hold it and offer it again later.
    Hold,
    /// The file is no longer the one that was found.
    Gone,
}

/// The chooser's count, frozen for the confirm.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Counted {
    span: Span,
    from_ms: i64,
    ids: BTreeSet<String>,
    unreadable: usize,
}

/// A file's last reading. Only a proven one has an id.
#[derive(Clone, Debug)]
struct Reading {
    seen: FileStamp,
    found: Option<Found>,
}

/// Told each screenshot's identity the first time it is taken in.
pub(crate) type IntakeHook = Arc<dyn Fn(&str) + Send + Sync>;

pub(crate) struct Engine {
    dir: PathBuf,
    places: Places,
    clock: Arc<dyn Clock>,
    ledger: Ledger,
    ledger_dirty: bool,
    readings: HashMap<PathBuf, Reading>,
    gnome_marks: HashMap<FileStamp, bool>,
    /// Last verified `(path, stamp)` for `ItemState::CantComeIn` files outside `here`,
    /// avoiding repeated full-file hashing on every tick while still catching deletes/edits.
    cant_come_in_stamps: HashMap<String, (PathBuf, FileStamp)>,
    recents_seen: Option<FileStamp>,
    recents: Recents,
    counted: Option<Counted>,
    /// The last look's unreadable screenshots.
    unreadable: Vec<(PathBuf, i64)>,
    deferred: BTreeSet<PathBuf>,
    listing_incomplete: bool,
    unreadable_streak: u8,
    folder_unreadable: bool,
    on_intake: Option<IntakeHook>,
    /// The record as last written, so an unchanged one isn't written again.
    saved: Option<Vec<u8>>,
    /// The last save didn't work.
    save_failed: bool,
    #[cfg(test)]
    png_probes: Cell<usize>,
    #[cfg(test)]
    ledger_serializations: Cell<usize>,
    #[cfg(test)]
    folder_resolves: Cell<usize>,
    #[cfg(test)]
    fail_next_save: Cell<bool>,
}

impl Engine {
    /// Open the record. One that can't be read starts over, set up again from the
    /// chooser: nothing in it names a journal, and the journal answers a resend.
    pub(crate) fn open(dir: PathBuf, places: Places, clock: Arc<dyn Clock>) -> Self {
        let loaded = std::fs::read(dir.join(LEDGER))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Ledger>(&bytes).ok())
            .filter(|ledger| ledger.v == 1);
        let (ledger, saved, ledger_dirty) = match loaded {
            Some(ledger) => {
                let canonical = serde_json::to_vec(&ledger).ok();
                let dirty = canonical.is_none();
                (ledger, canonical, dirty)
            }
            None => (
                Ledger {
                    v: 1,
                    ..Ledger::default()
                },
                None,
                true,
            ),
        };
        Self {
            dir,
            places,
            clock,
            ledger,
            ledger_dirty,
            readings: HashMap::new(),
            gnome_marks: HashMap::new(),
            cant_come_in_stamps: HashMap::new(),
            recents_seen: None,
            recents: Recents::default(),
            counted: None,
            unreadable: Vec::new(),
            deferred: BTreeSet::new(),
            listing_incomplete: false,
            unreadable_streak: 0,
            folder_unreadable: false,
            on_intake: None,
            saved,
            save_failed: false,
            #[cfg(test)]
            png_probes: Cell::new(0),
            #[cfg(test)]
            ledger_serializations: Cell::new(0),
            #[cfg(test)]
            folder_resolves: Cell::new(0),
            #[cfg(test)]
            fail_next_save: Cell::new(false),
        }
    }

    /// Structural gate for persisted `Ledger` mutations. Non-persisted fields
    /// (`last_checked_ms`) bypass this helper so no-op scans never mark dirty.
    fn ledger_mut(&mut self) -> &mut Ledger {
        self.ledger_dirty = true;
        &mut self.ledger
    }

    fn set_last_checked_ms(&mut self, ms: i64) {
        self.ledger.last_checked_ms = Some(ms);
    }

    #[cfg(test)]
    pub(crate) fn test_png_probes(&self) -> usize {
        self.png_probes.get()
    }

    #[cfg(test)]
    pub(crate) fn test_ledger_serializations(&self) -> usize {
        self.ledger_serializations.get()
    }

    #[cfg(test)]
    pub(crate) fn test_folder_resolves(&self) -> usize {
        self.folder_resolves.get()
    }

    #[cfg(test)]
    pub(crate) fn reset_test_folder_resolves(&self) {
        self.folder_resolves.set(0);
    }

    /// Called once for each screenshot the first time it is taken in.
    pub(crate) fn set_intake_hook(&mut self, hook: IntakeHook) {
        self.on_intake = Some(hook);
    }

    pub(crate) fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub(crate) fn unreadable(&self) -> usize {
        self.unreadable.len()
    }

    pub(crate) fn counted(&self) -> Option<(Span, usize)> {
        self.counted
            .as_ref()
            .map(|counted| (counted.span, counted.ids.len() + counted.unreadable))
    }

    pub(crate) fn save_failed(&self) -> bool {
        self.save_failed
    }

    /// Save what has changed.
    pub(crate) fn save(&mut self) -> std::io::Result<()> {
        let saved = self.write_ledger();
        self.save_failed = saved.is_err();
        saved
    }

    fn write_ledger(&mut self) -> std::io::Result<()> {
        if !self.ledger_dirty {
            return Ok(());
        }
        #[cfg(test)]
        self.ledger_serializations
            .set(self.ledger_serializations.get() + 1);
        let bytes = serde_json::to_vec(&self.ledger).map_err(std::io::Error::other)?;
        if self.saved.as_ref() == Some(&bytes) {
            self.ledger_dirty = false;
            return Ok(());
        }
        #[cfg(test)]
        if self.fail_next_save.replace(false) {
            return Err(std::io::Error::other("injected save failure"));
        }
        std::fs::create_dir_all(&self.dir)?;
        crate::private_file::atomic_write_bytes(&self.dir.join(LEDGER), &bytes)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        self.saved = Some(bytes);
        self.ledger_dirty = false;
        Ok(())
    }

    /// The folder screenshots come from: the owner's choice, or the one resolved.
    pub(crate) fn folder(&self) -> Option<PathBuf> {
        if let Some(chosen) = &self.ledger.chosen_folder {
            return Some(chosen.clone());
        }
        #[cfg(test)]
        self.folder_resolves.set(self.folder_resolves.get() + 1);
        folder::resolve(&self.places)
    }

    pub(crate) fn home(&self) -> &Path {
        &self.places.home
    }

    /// The folder was there and isn't now, given an already-resolved folder path.
    pub(crate) fn folder_gone_for(&self, folder: Option<&Path>) -> bool {
        self.ledger.folder_seen && folder.is_none_or(|folder| !folder.is_dir())
    }

    /// The confirmed folder is still present, but repeated scans failed to read it.
    pub(crate) fn folder_unreadable_for(&self, folder: Option<&Path>) -> bool {
        self.folder_unreadable && !self.folder_gone_for(folder)
    }

    /// The folder was there and isn't now.
    #[cfg(test)]
    pub(crate) fn folder_gone(&self) -> bool {
        let folder = self.folder();
        self.folder_gone_for(folder.as_deref())
    }

    /// The confirmed folder is still present, but repeated scans failed to read it.
    #[cfg(test)]
    pub(crate) fn folder_unreadable(&self) -> bool {
        let folder = self.folder();
        self.folder_unreadable_for(folder.as_deref())
    }

    pub(crate) fn is_on(&self) -> bool {
        self.ledger.mode == Mode::On
    }

    /// Turn on from off or never set up: the chooser comes next.
    pub(crate) fn turn_on(&mut self) -> std::io::Result<()> {
        if matches!(self.ledger.mode, Mode::NotSetUp | Mode::Off) {
            self.ledger_mut().mode = Mode::Choosing;
            self.counted = None;
            self.note_folder();
            self.save()?;
        }
        Ok(())
    }

    pub(crate) fn turn_off(&mut self) -> std::io::Result<()> {
        if self.ledger.mode == Mode::NotSetUp {
            return Ok(());
        }
        let changed = self.ledger.mode != Mode::Off
            || !self.ledger.backfill.is_empty()
            || !self.ledger.pauses.is_empty()
            || self.ledger.paused_since_ms.is_some();
        if changed {
            let was_on = self.ledger.mode == Mode::On;
            let ledger = self.ledger_mut();
            if was_on {
                ledger.returning = true;
            }
            ledger.mode = Mode::Off;
            ledger.backfill.clear();
            ledger.pauses.clear();
            ledger.paused_since_ms = None;
        }
        self.counted = None;
        self.unreadable.clear();
        self.cant_come_in_stamps.clear();
        self.unreadable_streak = 0;
        self.folder_unreadable = false;
        self.save()
    }

    /// The owner chose a folder. How far back is asked again for it.
    pub(crate) fn choose_folder(&mut self, folder: PathBuf) -> std::io::Result<()> {
        let was_on = self.ledger.mode == Mode::On;
        let ledger = self.ledger_mut();
        if was_on {
            ledger.returning = true;
        }
        ledger.items.retain(|_, item| {
            item.state != ItemState::CantComeIn || item.path.starts_with(&folder)
        });
        ledger.chosen_folder = Some(folder);
        ledger.mode = Mode::Choosing;
        ledger.backfill.clear();
        ledger.folder_seen = false;
        self.counted = None;
        self.readings.clear();
        self.gnome_marks.clear();
        self.unreadable.clear();
        self.cant_come_in_stamps.clear();
        self.unreadable_streak = 0;
        self.folder_unreadable = false;
        self.note_folder();
        self.save()
    }

    /// The owner paired a journal: the source asks how far back again, and sends
    /// nothing until the confirm. What it holds stays; prior journal refusals are
    /// cleared so the new journal evaluates them fresh.
    pub(crate) fn restart_setup(&mut self) -> std::io::Result<()> {
        let has_cant_come_in = self
            .ledger
            .items
            .values()
            .any(|item| item.state == ItemState::CantComeIn);
        if has_cant_come_in {
            self.ledger_mut()
                .items
                .retain(|_, item| item.state != ItemState::CantComeIn);
        }
        self.unreadable.clear();
        self.cant_come_in_stamps.clear();
        if !matches!(self.ledger.mode, Mode::On | Mode::Choosing) {
            if has_cant_come_in {
                return self.save();
            }
            return Ok(());
        }
        let was_on = self.ledger.mode == Mode::On;
        let ledger = self.ledger_mut();
        if was_on {
            ledger.returning = true;
        }
        ledger.mode = Mode::Choosing;
        ledger.backfill.clear();
        self.counted = None;
        self.unreadable_streak = 0;
        self.folder_unreadable = false;
        self.save()
    }

    fn note_folder(&mut self) {
        if !self.ledger.folder_seen && self.folder().is_some_and(|folder| folder.is_dir()) {
            self.ledger_mut().folder_seen = true;
        }
    }

    /// The computer paused or resumed. A screenshot taken while paused never comes in.
    pub(crate) fn set_paused(&mut self, paused: bool) -> std::io::Result<()> {
        let now = self.clock.now_ms();
        match (paused, self.ledger.paused_since_ms) {
            (true, None) => self.ledger_mut().paused_since_ms = Some(now),
            (false, Some(since)) => {
                let is_on = self.ledger.mode == Mode::On;
                let ledger = self.ledger_mut();
                ledger.paused_since_ms = None;
                if is_on {
                    ledger.pauses.push([since, now]);
                }
            }
            _ => return Ok(()),
        }
        self.save()
    }

    fn taken_while_paused(&self, at_ms: i64) -> bool {
        self.ledger
            .paused_since_ms
            .is_some_and(|since| at_ms >= since)
            || self
                .ledger
                .pauses
                .iter()
                .any(|[start, end]| (*start..*end).contains(&at_ms))
    }

    fn reload_recents(&mut self) {
        let path = self.places.data.join("recently-used.xbel");
        let meta = match std::fs::metadata(&path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.recents_seen = None;
                let empty = Recents::default();
                if self.recents != empty {
                    self.recents = empty;
                    self.readings.retain(|_, reading| reading.found.is_some());
                }
                return;
            }
            Err(_) => {
                self.recents_seen = None;
                self.recents = Recents::default();
                return;
            }
        };
        let stamp = proof::file_stamp(&meta);
        if self.recents_seen == Some(stamp) {
            return;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            self.recents_seen = None;
            self.recents = Recents::default();
            return;
        };
        self.recents_seen = Some(stamp);
        let parsed = Recents::parse(&text);
        if parsed != self.recents {
            self.recents = parsed;
            // What wasn't proven before may be now.
            self.readings.retain(|_, reading| reading.found.is_some());
        }
    }

    /// Look at the folder: every image in it the app can tell is a screenshot.
    pub(crate) fn look(&mut self) -> Look {
        let now = self.clock.now_ms();
        let Some(folder) = self.folder() else {
            return Look::default();
        };
        let mut look = Look::default();
        let mut present = BTreeSet::new();
        let mut seen_png_stamps = HashSet::new();
        #[cfg(feature = "glow")]
        let mut visibility: Option<crate::glow::visibility::VisibilitySnapshot> = None;
        self.reload_recents();
        let listing = folder_sync::visit_directory(&folder, |entry| {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                return Ok(());
            };
            if name.starts_with('.') {
                return Ok(());
            }
            let Some(extension) = extension_of(&path) else {
                return Ok(());
            };
            // Preserve files reached through links in a chosen screenshots folder.
            let meta = match std::fs::metadata(&path) {
                Ok(meta) => meta,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    // A broken symlink was never a screenshot. A listed file
                    // that just disappeared makes this scan incomplete.
                    if entry.file_type()?.is_symlink() {
                        return Ok(());
                    }
                    return Err(error);
                }
                Err(error) => return Err(error),
            };
            if !meta.is_file() {
                return Ok(());
            }
            let stamp = proof::file_stamp(&meta);
            let mtime_ms = (stamp.3 / 1_000_000) as i64;
            if !settled(now, mtime_ms, SETTLE_MS) {
                look.deferred.insert(path);
                return Ok(());
            }
            present.insert(path.clone());
            if extension == "png" {
                seen_png_stamps.insert(stamp);
            }
            if let Some(reading) = self.readings.get(&path)
                && reading.seen == stamp
            {
                if let Some(found) = &reading.found {
                    #[cfg(feature = "glow")]
                    {
                        let vis = visibility.get_or_insert_with(|| {
                            crate::glow::visibility::VisibilitySnapshot::load(&self.dir)
                        });
                        if vis.is_excluded(found.captured_ms) || vis.is_excluded(mtime_ms) {
                            return Ok(());
                        }
                    }
                    look.found.push(found.clone());
                }
                return Ok(());
            }
            let proof = match proof::prove_with_png_probe(&path, &extension, &self.recents, || {
                if let Some(&marked) = self.gnome_marks.get(&stamp) {
                    return Ok(marked);
                }
                #[cfg(test)]
                self.png_probes.set(self.png_probes.get() + 1);
                let marked = proof::file_has_gnome_mark(&path)?;
                self.gnome_marks.insert(stamp, marked);
                Ok(marked)
            }) {
                Ok(proof) => proof,
                Err(_) => {
                    look.deferred.insert(path);
                    return Ok(());
                }
            };
            let Some(proof) = proof else {
                self.readings.insert(
                    path,
                    Reading {
                        seen: stamp,
                        found: None,
                    },
                );
                return Ok(());
            };
            let (captured_ms, taken_from) = match proof {
                Proof::Recent { saved_ms } => (saved_ms, TakenFrom::Platform),
                Proof::Gnome => (mtime_ms, TakenFrom::File),
            };
            #[cfg(feature = "glow")]
            {
                let vis = visibility.get_or_insert_with(|| {
                    crate::glow::visibility::VisibilitySnapshot::load(&self.dir)
                });
                if vis.is_excluded(captured_ms) || vis.is_excluded(mtime_ms) {
                    return Ok(());
                }
            }
            match hash_local_file(&path) {
                Ok(id) => {
                    let found = Found {
                        id,
                        path: path.clone(),
                        captured_ms,
                        offset_s: self.clock.offset_s_at(captured_ms),
                        taken_from,
                    };
                    look.found.push(found.clone());
                    self.readings.insert(
                        path,
                        Reading {
                            seen: stamp,
                            found: Some(found),
                        },
                    );
                }
                Err(_) => look.unreadable.push((path, captured_ms)),
            }
            Ok(())
        });
        match listing {
            Ok(()) => {
                look.present = true;
                look.folder_dir_present = true;
                self.readings.retain(|path, _| present.contains(path));
                self.gnome_marks
                    .retain(|stamp, _| seen_png_stamps.contains(stamp));
                look
            }
            Err(ListingError::Missing) => Look::default(),
            Err(ListingError::Incomplete(error)) => {
                tracing::debug!(%error, "Couldn't finish listing screenshots");
                Look {
                    incomplete: true,
                    folder_dir_present: folder.is_dir(),
                    ..Look::default()
                }
            }
        }
    }

    /// Count what the owner would bring in from `span`, and freeze it for the confirm.
    pub(crate) fn count(&mut self, span: Span) -> Option<usize> {
        let now = self.clock.now_ms();
        let look = self.look();
        self.listing_incomplete = look.incomplete;
        if look.incomplete {
            self.counted = None;
            return None;
        }
        let from_ms = span.start_ms(now, self.clock.offset_s_at(now));
        let in_span = |at: i64| at >= from_ms && at <= now;
        let ids = look
            .found
            .iter()
            .filter(|found| in_span(found.captured_ms))
            .map(|found| found.id.clone())
            .collect::<BTreeSet<_>>();
        let unreadable = look
            .unreadable
            .iter()
            .filter(|(_, at)| in_span(*at))
            .count();
        self.unreadable = look.unreadable;
        self.counted = Some(Counted {
            span,
            from_ms,
            ids,
            unreadable,
        });
        self.set_last_checked_ms(now);
        self.counted().map(|(_, count)| count)
    }

    /// The owner pressed the confirm for `span`: exactly the counted screenshots come
    /// in, then each new one.
    pub(crate) fn confirm(&mut self, span: Span) -> std::io::Result<bool> {
        if !matches!(self.ledger.mode, Mode::NotSetUp | Mode::Choosing) {
            return Ok(false);
        }
        if self
            .counted
            .as_ref()
            .is_none_or(|counted| counted.span != span)
            && self.count(span).is_none()
        {
            return Ok(false);
        }
        let Some(counted) = self.counted.take() else {
            return Ok(false);
        };
        let found = self
            .readings
            .values()
            .filter_map(|reading| reading.found.clone())
            .filter(|found| counted.ids.contains(&found.id))
            .collect::<Vec<_>>();
        let now = self.clock.now_ms();
        let ledger = self.ledger_mut();
        ledger.mode = Mode::On;
        ledger.span_from_ms = Some(counted.from_ms);
        ledger.pauses.clear();
        if ledger.paused_since_ms.is_some() {
            ledger.paused_since_ms = Some(now);
        }
        ledger.backfill = counted.ids.clone();
        for item in ledger.items.values_mut() {
            if item.state == ItemState::Waiting && item.captured_ms < counted.from_ms {
                item.state = ItemState::Left;
            }
        }
        for found in found {
            // A screenshot the first journal has goes to this one too; the journal
            // answers what it already holds.
            self.admit(found, true);
        }
        self.note_folder();
        self.save()?;
        Ok(true)
    }

    fn admit(&mut self, found: Found, reset: bool) {
        let first = !self.ledger.items.contains_key(&found.id);
        let item = self
            .ledger_mut()
            .items
            .entry(found.id.clone())
            .or_insert_with(|| Item {
                path: found.path.clone(),
                captured_ms: found.captured_ms,
                offset_s: found.offset_s,
                taken_from: found.taken_from,
                state: ItemState::Waiting,
                retry_at_ms: None,
                tries: 0,
            });
        item.path = found.path.clone();
        if reset {
            item.state = ItemState::Waiting;
            item.retry_at_ms = None;
            item.tries = 0;
        }
        if first && let Some(hook) = &self.on_intake {
            hook(&found.id);
        }
    }

    /// One look while on: take in each new screenshot, and settle what left the folder.
    pub(crate) fn tick(&mut self) -> std::io::Result<()> {
        self.tick_with_options(false)
    }

    /// One look while on. When `interactive` is true (explicit owner retry), an
    /// unreadable folder surfaces immediately; background ticks require
    /// `UNREADABLE_THRESHOLD` consecutive unreadable scans.
    pub(crate) fn tick_with_options(&mut self, interactive: bool) -> std::io::Result<()> {
        if self.ledger.mode != Mode::On {
            return Ok(());
        }
        let look = self.look();
        self.listing_incomplete = !look.present;
        let now = self.clock.now_ms();
        self.set_last_checked_ms(now);
        self.unreadable = look.unreadable;
        if !look.present {
            let folder_gone = self.ledger.folder_seen && !look.folder_dir_present;
            if look.incomplete && !folder_gone {
                self.unreadable_streak = if interactive {
                    UNREADABLE_THRESHOLD
                } else {
                    self.unreadable_streak.saturating_add(1)
                };
                self.folder_unreadable = self.unreadable_streak >= UNREADABLE_THRESHOLD;
            } else {
                self.unreadable_streak = 0;
                self.folder_unreadable = false;
            }
            return self.save();
        }
        self.unreadable_streak = 0;
        self.folder_unreadable = false;
        if !self.ledger.folder_seen {
            self.ledger_mut().folder_seen = true;
        }
        self.deferred = look.deferred;
        let from = self.ledger.span_from_ms.unwrap_or(i64::MAX);
        let unreadable = self
            .unreadable
            .iter()
            .map(|(path, _)| path.clone())
            .collect::<BTreeSet<_>>();
        let mut here = BTreeSet::new();
        for found in look.found {
            here.insert(found.id.clone());
            if let Some(existing) = self.ledger.items.get(&found.id) {
                if existing.path != found.path
                    && let Some(item) = self.ledger_mut().items.get_mut(&found.id)
                {
                    item.path = found.path;
                }
                continue;
            }
            if found.captured_ms < from || self.taken_while_paused(found.captured_ms) {
                continue;
            }
            self.admit(found, false);
        }
        let gone_ids: Vec<String> = self
            .ledger
            .items
            .iter()
            .filter(|(id, item)| {
                item.state == ItemState::Waiting
                    && !here.contains(*id)
                    && !unreadable.contains(&item.path)
                    && !self.deferred.contains(&item.path)
            })
            .map(|(id, _)| id.clone())
            .collect();
        // A refused (`CantComeIn`) screenshot may drop out of `here` without leaving
        // disk (for example after KDE `recently-used.xbel` rotation or visibility
        // exclusion). Clear it to `Gone` only when the file is missing or its bytes
        // changed on disk.
        let cant_come_in_candidates: Vec<(String, PathBuf)> = self
            .ledger
            .items
            .iter()
            .filter(|(id, item)| {
                item.state == ItemState::CantComeIn
                    && !here.contains(*id)
                    && !unreadable.contains(&item.path)
                    && !self.deferred.contains(&item.path)
            })
            .map(|(id, item)| (id.clone(), item.path.clone()))
            .collect();
        let mut cant_come_in_gone = Vec::new();
        for (id, path) in cant_come_in_candidates {
            let gone = match std::fs::symlink_metadata(&path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
                Err(_) => false,
                Ok(_) => match std::fs::metadata(&path) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
                    Err(_) => false,
                    Ok(meta) if !meta.is_file() => true,
                    Ok(meta) => {
                        let stamp = proof::file_stamp(&meta);
                        if self.cant_come_in_stamps.get(&id).is_some_and(
                            |(cached_path, cached_stamp)| {
                                cached_path == &path && *cached_stamp == stamp
                            },
                        ) {
                            false
                        } else {
                            match hash_local_file(&path) {
                                Ok(hash) if hash == id => {
                                    self.cant_come_in_stamps.insert(id.clone(), (path, stamp));
                                    false
                                }
                                Ok(_) => true,
                                Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
                                Err(_) => false,
                            }
                        }
                    }
                },
            };
            if gone {
                self.cant_come_in_stamps.remove(&id);
                cant_come_in_gone.push(id);
            }
        }
        if !gone_ids.is_empty() || !cant_come_in_gone.is_empty() {
            let ledger = self.ledger_mut();
            for id in gone_ids.into_iter().chain(cant_come_in_gone) {
                if let Some(item) = ledger.items.get_mut(&id) {
                    item.state = ItemState::Gone;
                }
            }
        }
        self.settle_backfill();
        self.save()
    }

    fn settle_backfill(&mut self) {
        let (done, total) = self.progress_counts();
        if total > 0 && done >= total && !self.ledger.backfill.is_empty() {
            self.ledger_mut().backfill.clear();
        }
    }

    fn progress_counts(&self) -> (usize, usize) {
        let done = self
            .ledger
            .backfill
            .iter()
            .filter(|id| {
                self.ledger
                    .items
                    .get(*id)
                    .is_none_or(|item| item.state != ItemState::Waiting)
            })
            .count();
        (done, self.ledger.backfill.len())
    }

    /// `{d} of {N}` while what the owner chose is still going in.
    pub(crate) fn progress(&self) -> Option<(usize, usize)> {
        let (done, total) = self.progress_counts();
        (self.ledger.mode == Mode::On && total > 0 && done < total).then_some((done, total))
    }

    pub(crate) fn waiting(&self) -> usize {
        self.count_state(ItemState::Waiting)
    }

    /// Sealed waiting screenshots genuinely queued to sync (active mode,
    /// journal capability not false, folder reachable/readable, excluding any
    /// screenshot hidden by Glow visibility).
    pub(crate) fn sealed_waiting_with_folder(
        &self,
        journal_lists: Option<bool>,
        folder: Option<&Path>,
    ) -> u64 {
        if self.ledger.mode != Mode::On
            || journal_lists == Some(false)
            || self.folder_gone_for(folder)
            || self.folder_unreadable_for(folder)
        {
            return 0;
        }
        self.queued()
    }

    /// Screenshots are kept here that [`Self::sealed_waiting_with_folder`]
    /// leaves out, because they can't go in yet.
    pub(crate) fn holds_back_with_folder(
        &self,
        journal_lists: Option<bool>,
        folder: Option<&Path>,
    ) -> bool {
        // On before and asking how far back again: nothing new is seen until the confirm.
        if self.ledger.mode == Mode::Choosing && self.ledger.returning {
            return true;
        }
        matches!(self.ledger.mode, Mode::On | Mode::Choosing)
            && self.sealed_waiting_with_folder(journal_lists, folder) == 0
            && self.queued() > 0
    }

    /// Screenshots still to go in.
    fn queued(&self) -> u64 {
        #[cfg(feature = "glow")]
        let mut visibility: Option<crate::glow::visibility::VisibilitySnapshot> = None;
        self.ledger
            .items
            .values()
            .filter(|item| {
                if item.state != ItemState::Waiting {
                    return false;
                }
                #[cfg(feature = "glow")]
                {
                    let vis = visibility.get_or_insert_with(|| {
                        crate::glow::visibility::VisibilitySnapshot::load(&self.dir)
                    });
                    if vis.is_excluded(item.captured_ms) {
                        return false;
                    }
                }
                true
            })
            .count() as u64
    }

    #[cfg(test)]
    pub(crate) fn sealed_waiting(&self, journal_lists: Option<bool>) -> u64 {
        let folder = self.folder();
        self.sealed_waiting_with_folder(journal_lists, folder.as_deref())
    }

    pub(crate) fn cant_come_in(&self) -> usize {
        self.count_state(ItemState::CantComeIn)
    }

    /// Refused or unreadable screenshots remain on this computer while the source is not off.
    pub(crate) fn has_refused(&self) -> bool {
        self.ledger.mode != Mode::Off && (self.cant_come_in() > 0 || self.unreadable() > 0)
    }

    fn count_state(&self, state: ItemState) -> usize {
        self.ledger
            .items
            .values()
            .filter(|item| item.state == state)
            .count()
    }

    /// The newest screenshot waiting whose turn has come.
    pub(crate) fn next_delivery(&self) -> Option<Delivery> {
        if self.ledger.mode != Mode::On || self.listing_incomplete {
            return None;
        }
        let now = self.clock.now_ms();
        #[cfg(feature = "glow")]
        let mut visibility: Option<crate::glow::visibility::VisibilitySnapshot> = None;
        self.ledger
            .items
            .iter()
            .filter(|(_, item)| {
                if item.state != ItemState::Waiting
                    || self.deferred.contains(&item.path)
                    || !item.retry_at_ms.is_none_or(|at| at <= now)
                {
                    return false;
                }
                #[cfg(feature = "glow")]
                {
                    let vis = visibility.get_or_insert_with(|| {
                        crate::glow::visibility::VisibilitySnapshot::load(&self.dir)
                    });
                    if vis.is_excluded(item.captured_ms) {
                        return false;
                    }
                }
                true
            })
            .max_by_key(|(_, item)| item.captured_ms)
            .map(|(id, item)| Delivery {
                id: id.clone(),
                path: item.path.clone(),
                captured_ms: item.captured_ms,
                offset_s: item.offset_s,
                taken_from: item.taken_from,
            })
    }

    pub(crate) fn record(&mut self, id: &str, outcome: Outcome) -> std::io::Result<()> {
        let now = self.clock.now_ms();
        if !self.ledger.items.contains_key(id) {
            return Ok(());
        }
        let Some(item) = self.ledger_mut().items.get_mut(id) else {
            return Ok(());
        };
        match outcome {
            Outcome::Delivered => item.state = ItemState::Delivered,
            Outcome::CantComeIn => item.state = ItemState::CantComeIn,
            Outcome::Gone => item.state = ItemState::Gone,
            Outcome::Hold => {
                let wait = RETRY_MS[(item.tries as usize).min(RETRY_MS.len() - 1)];
                item.tries = item.tries.saturating_add(1);
                item.retry_at_ms = Some(now + wait);
            }
        }
        if outcome != Outcome::Hold {
            item.retry_at_ms = None;
        }
        self.settle_backfill();
        self.save()
    }

    /// `try again` on a screenshot that couldn't be read: look at once, and offer
    /// whatever is held now.
    pub(crate) fn retry(&mut self) -> std::io::Result<()> {
        let has_retry_at = self
            .ledger
            .items
            .values()
            .any(|item| item.state == ItemState::Waiting && item.retry_at_ms.is_some());
        if has_retry_at {
            for item in self.ledger_mut().items.values_mut() {
                if item.state == ItemState::Waiting {
                    item.retry_at_ms = None;
                }
            }
        }
        self.readings.clear();
        self.gnome_marks.clear();
        self.cant_come_in_stamps.clear();
        self.tick_with_options(true)
    }
}

pub(crate) fn extension_of(path: &Path) -> Option<String> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    (ACCEPTED.contains(&extension.as_str()) || CONVERTED.contains(&extension.as_str()))
        .then_some(extension)
}

#[cfg(test)]
mod tests;
