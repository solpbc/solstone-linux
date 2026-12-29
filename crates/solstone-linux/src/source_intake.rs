// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! How much this computer has taken in, per source, since this counter existed.
//!
//! The file is `state/source-intake.json`, beside the pause file. It stays on
//! this computer: nothing copies it, and a new journal does not clear it.
//! Totals count finished material only. A file that is not version 1 or 2, or
//! whose totals are not whole numbers, is left byte for byte untouched.
//!
//! A terminal segment or screenshot counted once is never counted again, so its
//! key is never forgotten. The newest keys stay in the file beside the total
//! they were counted with. Once a source holds `SEEN_TAIL_LIMIT` of them, the
//! next write first appends them to that source's seen log and syncs it, then
//! drops them from the file, recording the log's length in the same write, so
//! the file a count rewrites stays small. Version 1 kept every key in the file.
//!
//! `started` is the local date counting began. `started_at` is that moment.
//! A terminal segment named for an earlier moment adds nothing, even when the
//! directory was renamed later. `last` moves only when that source's total grows.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use jiff::civil::{Date, Time};
use jiff::tz::Offset;
use jiff::{Timestamp, ZonedDateTime};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::local_time;
use crate::private_file::{FileStamp, PrivateFileError, atomic_write_bytes, open_regular_readonly};

pub const FILENAME: &str = "source-intake.json";
const LOCK_NAME: &str = "source-intake.lock";
const FILE_VERSION: u64 = 2;
const SEEN_TAIL_LIMIT: usize = 32;
const SEEN_CACHE_CAPACITY: usize = 64;
/// The sources whose counted keys are only ever added.
const SEEN_SOURCES: [&str; 4] = ["terminal", "screenshots", "imports", "folders"];

pub(crate) fn path(state_dir: &Path) -> PathBuf {
    state_dir.join(FILENAME)
}

/// Create the file when it is missing, before any source starts, so a segment
/// from before this moment is not counted. A file already there is not rewritten.
pub(crate) fn ensure(state_dir: &Path) {
    ensure_at(state_dir, &ClockStamp::now());
}

pub(crate) fn add_audio_seconds(state_dir: &Path, seconds: u64) {
    add_seconds_at(state_dir, "audio", seconds, &ClockStamp::now());
}

pub(crate) fn add_screen_seconds(state_dir: &Path, seconds: u64) {
    add_seconds_at(state_dir, "screen", seconds, &ClockStamp::now());
}

/// Whole seconds of one interleaved stereo buffer. The two channels are one
/// timeline: muted capture writes them as two files and still counts once.
pub(crate) fn audio_seconds(interleaved_len: usize, sample_rate: u32) -> u64 {
    if sample_rate == 0 {
        return 0;
    }
    nearest_second(interleaved_len as f64 / 2.0 / f64::from(sample_rate))
}

pub(crate) fn nearest_second(seconds: f64) -> u64 {
    if !seconds.is_finite() || seconds < 0.5 {
        0
    } else {
        seconds.round() as u64
    }
}

/// A finished terminal segment. Activity with no terminal frames adds nothing.
/// A name with no length suffix adds nothing and does not fail the caller.
pub(crate) fn record_terminal_segment(state_dir: &Path, day: &str, segment: &str, dir: &Path) {
    record_terminal_segment_at(state_dir, day, segment, dir, &ClockStamp::now());
}

/// A screenshot taken in, by its identity. The same screenshot counts once.
pub(crate) fn add_screenshot(state_dir: &Path, id: &str) {
    add_screenshot_at(state_dir, id, &ClockStamp::now());
}

fn add_screenshot_at(state_dir: &Path, id: &str, stamp: &ClockStamp) {
    let _ = update(state_dir, stamp, |file, seen| {
        if seen.counted(file, "screenshots", id) {
            return false;
        }
        let source = &mut file["screenshots"];
        let Some(total) = source.get("screenshots").and_then(Value::as_u64) else {
            return false;
        };
        source["screenshots"] = json!(total.saturating_add(1));
        source["last"] = json!(stamp.at.clone());
        if let Some(seen) = source["seen"].as_array_mut() {
            seen.push(json!(id));
        }
        true
    });
}

/// An imported item taken in, by its custody identity. The same item counts once.
pub(crate) fn add_import(state_dir: &Path, id: &str) {
    add_import_at(state_dir, id, &ClockStamp::now());
}

/// A folder item taken in, by its event identity. The same item counts once.
pub(crate) fn add_folder_item(state_dir: &Path, id: &str) {
    add_folder_item_at(state_dir, id, &ClockStamp::now());
}

fn add_folder_item_at(state_dir: &Path, id: &str, stamp: &ClockStamp) {
    let _ = update(state_dir, stamp, |file, seen| {
        if seen.counted(file, "folders", id) {
            return false;
        }
        let source = &mut file["folders"];
        let Some(total) = source.get("items").and_then(Value::as_u64) else {
            return false;
        };
        source["items"] = json!(total.saturating_add(1));
        source["last"] = json!(stamp.at.clone());
        if let Some(seen) = source["seen"].as_array_mut() {
            seen.push(json!(id));
        }
        true
    });
}

fn add_import_at(state_dir: &Path, id: &str, stamp: &ClockStamp) {
    let _ = update(state_dir, stamp, |file, seen| {
        if seen.counted(file, "imports", id) {
            return false;
        }
        let source = &mut file["imports"];
        let Some(total) = source.get("items").and_then(Value::as_u64) else {
            return false;
        };
        source["items"] = json!(total.saturating_add(1));
        source["last"] = json!(stamp.at.clone());
        if let Some(seen) = source["seen"].as_array_mut() {
            seen.push(json!(id));
        }
        true
    });
}

pub(crate) fn note_browser_batch(state_dir: &Path, batch: &Value, accepted: bool) {
    note_browser_batch_at(state_dir, batch, accepted, &ClockStamp::now());
}

pub(crate) fn attach_vault(engine: &mut solstone_vault::Engine, state_dir: PathBuf) {
    let paths = engine.known_note_paths();
    let intakes = engine.intakes();
    if keep_notes(
        &state_dir,
        Some(paths.as_slice()),
        &intakes,
        &ClockStamp::now(),
    ) {
        let through = intakes.iter().map(|intake| intake.id).max().unwrap_or(0);
        let _ = engine.ack_intakes(through);
    }
    let hooked = state_dir;
    engine.set_intake_hook(Arc::new(move |intakes| {
        keep_notes(&hooked, None, intakes, &ClockStamp::now())
    }));
}

/// Add each solstone-tmux data root's terminal total once. A missing or
/// unreadable file adds nothing and is not marked, so a later readable file
/// still counts. A root already marked adds nothing even if its total grew.
pub(crate) fn carry_tmux_roots(state_dir: &Path, roots: &[PathBuf]) {
    carry_tmux_roots_at(state_dir, roots, &ClockStamp::now());
}

fn ensure_at(state_dir: &Path, stamp: &ClockStamp) {
    let _ = update(state_dir, stamp, |_, _| false);
}

fn add_seconds_at(state_dir: &Path, source: &str, seconds: u64, stamp: &ClockStamp) {
    if seconds == 0 {
        let _ = update(state_dir, stamp, |_, _| false);
        return;
    }
    let _ = update(state_dir, stamp, |file, _| {
        let Some(total) = total_of(file, source) else {
            return false;
        };
        file[source]["seconds"] = json!(total.saturating_add(seconds));
        file[source]["last"] = json!(stamp.at.clone());
        true
    });
}

fn record_terminal_segment_at(
    state_dir: &Path,
    day: &str,
    segment: &str,
    dir: &Path,
    stamp: &ClockStamp,
) {
    if !directory_has_terminal_frames(dir) {
        return;
    }
    let Some(length) = length_suffix(segment) else {
        return;
    };
    let identity = format!("{day}/{segment}");
    let _ = update(state_dir, stamp, |file, seen| {
        if seen.counted(file, "terminal", &identity) {
            return false;
        }
        if before_cutoff(file, "terminal", day, segment) {
            return false;
        }
        let Some(total) = total_of(file, "terminal") else {
            return false;
        };
        file["terminal"]["seconds"] = json!(total.saturating_add(length));
        file["terminal"]["last"] = json!(stamp.at.clone());
        push_seen(file, identity);
        true
    });
}

fn note_browser_batch_at(state_dir: &Path, batch: &Value, accepted: bool, stamp: &ClockStamp) {
    if !accepted {
        return;
    }
    let Some((inst, ctx, url)) = accepted_page(batch) else {
        return;
    };
    let _ = update(state_dir, stamp, |file, _| {
        if tab_url(file, inst, ctx) == Some(url) {
            return false;
        }
        let Some(total) = total_of(file, "browsers") else {
            return false;
        };
        file["browsers"]["pages"] = json!(total.saturating_add(1));
        file["browsers"]["last"] = json!(stamp.at.clone());
        set_tab_url(file, inst, ctx, url);
        true
    });
}

fn keep_notes(
    state_dir: &Path,
    known_paths: Option<&[String]>,
    intakes: &[solstone_vault::Intake],
    stamp: &ClockStamp,
) -> bool {
    match update(state_dir, stamp, |file, _| {
        apply_notes(file, known_paths, intakes, stamp)
    }) {
        Ok(Keep::Saved | Keep::Already) => true,
        Ok(Keep::Refused) | Err(_) => false,
    }
}

fn apply_notes(
    file: &mut Value,
    known_paths: Option<&[String]>,
    intakes: &[solstone_vault::Intake],
    stamp: &ClockStamp,
) -> bool {
    let needs_baseline =
        known_paths.is_some() && file["obsidian"]["baselined"].as_bool() != Some(true);
    let mut cursor = file["obsidian"]
        .get("intake")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if !needs_baseline
        && !intakes
            .iter()
            .any(|intake| intake.id == 0 || intake.id > cursor)
    {
        return false;
    }

    let mut changed = false;
    let mut paths: Option<BTreeSet<String>> = None;
    let mut paths_changed = false;

    if let Some(known_paths) = known_paths
        && needs_baseline
    {
        let fresh: BTreeSet<&str> = intakes
            .iter()
            .filter(|intake| is_fresh_place(intake))
            .map(|intake| intake.path.as_str())
            .collect();
        for path in known_paths {
            if !fresh.contains(path.as_str()) {
                let set = paths.get_or_insert_with(|| path_set(file));
                if set.insert(path_digest(path)) {
                    paths_changed = true;
                }
            }
        }
        file["obsidian"]["baselined"] = json!(true);
        changed = true;
    }

    let mut ordered: Vec<&solstone_vault::Intake> = intakes
        .iter()
        .filter(|intake| intake.id == 0 || intake.id > cursor)
        .collect();
    ordered.sort_by_key(|intake| intake.id);
    for intake in ordered {
        if apply_intake_cached(
            file,
            intake,
            stamp,
            &mut cursor,
            &mut paths,
            &mut paths_changed,
        ) {
            changed = true;
        }
    }
    if paths_changed && let Some(ref paths) = paths {
        set_path_set(file, paths);
    }
    changed
}

fn is_fresh_place(intake: &solstone_vault::Intake) -> bool {
    intake.first_sight
        && !intake.inventory
        && !intake.removed
        && intake.previous_path.is_none()
        && intake.replaced.is_empty()
}

/// `id` of 0 was assigned before ids started at 1. Apply it once, by the path
/// set, and do not store 0 as the cursor: the cursor's 0 means nothing applied.
fn apply_intake_cached(
    file: &mut Value,
    intake: &solstone_vault::Intake,
    stamp: &ClockStamp,
    cursor: &mut u64,
    paths: &mut Option<BTreeSet<String>>,
    paths_changed: &mut bool,
) -> bool {
    if intake.id != 0 {
        if intake.id <= *cursor {
            return false;
        }
        *cursor = intake.id;
        file["obsidian"]["intake"] = json!(intake.id);
    }
    let effects = apply_effects_cached(file, intake, stamp, paths, paths_changed);
    intake.id != 0 || effects
}

fn apply_effects_cached(
    file: &mut Value,
    intake: &solstone_vault::Intake,
    stamp: &ClockStamp,
    paths: &mut Option<BTreeSet<String>>,
    paths_changed: &mut bool,
) -> bool {
    let digest = path_digest(&intake.path);
    let set = paths.get_or_insert_with(|| path_set(file));
    if intake.removed {
        if !set.remove(&digest) {
            return false;
        }
        *paths_changed = true;
        return true;
    }
    if intake.inventory {
        if !set.insert(digest) {
            return false;
        }
        *paths_changed = true;
        return true;
    }
    let mut moved = false;
    if let Some(previous) = intake.previous_path.as_deref()
        && set.remove(&path_digest(previous))
    {
        moved = true;
    }
    for replaced in &intake.replaced {
        if set.remove(&path_digest(replaced)) {
            moved = true;
        }
    }
    if moved || !intake.first_sight {
        let inserted = set.insert(digest);
        if moved || inserted {
            *paths_changed = true;
            return true;
        }
        return false;
    }
    if !set.insert(digest) {
        return false;
    }
    *paths_changed = true;
    let Some(total) = total_of(file, "obsidian") else {
        return true;
    };
    file["obsidian"]["notes"] = json!(total.saturating_add(1));
    file["obsidian"]["last"] = json!(stamp.at.clone());
    file["obsidian"]["baselined"] = json!(true);
    true
}

fn carry_tmux_roots_at(state_dir: &Path, roots: &[PathBuf], stamp: &ClockStamp) {
    let _ = update(state_dir, stamp, |file, _| {
        let mut changed = false;
        for root in roots {
            let key = root_key(root);
            if carried_contains(file, &key) || carried_contains(file, &root.display().to_string()) {
                continue;
            }
            let Some(carried) = read_tmux_terminal(&root.join(FILENAME)) else {
                continue;
            };
            merge_terminal(file, &carried);
            push_carried(file, key);
            changed = true;
        }
        changed
    });
}

struct CarriedTerminal {
    seconds: u64,
    started: Option<String>,
    last: Option<String>,
    seen: Vec<String>,
}

fn read_tmux_terminal(path: &Path) -> Option<CarriedTerminal> {
    let bytes = fs::read(path).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    if value.get("version").and_then(Value::as_u64) != Some(1) {
        return None;
    }
    let terminal = value.get("terminal")?;
    let seconds = terminal.get("seconds").and_then(Value::as_u64)?;
    if !terminal.get("seconds").is_some_and(Value::is_u64) {
        return None;
    }
    let seen = match terminal.get("seen") {
        None => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?,
        Some(_) => return None,
    };
    Some(CarriedTerminal {
        seconds,
        started: terminal
            .get("started")
            .and_then(Value::as_str)
            .map(str::to_owned),
        last: terminal
            .get("last")
            .and_then(Value::as_str)
            .map(str::to_owned),
        seen,
    })
}

fn merge_terminal(file: &mut Value, carried: &CarriedTerminal) {
    let current = file["terminal"]["seconds"].as_u64().unwrap_or(0);
    file["terminal"]["seconds"] = json!(current.saturating_add(carried.seconds));
    if let Some(started) = carried.started.as_deref()
        && file["terminal"]["started"]
            .as_str()
            .is_none_or(|existing| started < existing)
    {
        file["terminal"]["started"] = json!(started);
    }
    if let Some(last) = later_last(file["terminal"]["last"].as_str(), carried.last.as_deref()) {
        file["terminal"]["last"] = json!(last);
    }
    for identity in &carried.seen {
        push_seen(file, identity.clone());
    }
}

fn later_last(current: Option<&str>, incoming: Option<&str>) -> Option<String> {
    match (current, incoming) {
        (None, None) => None,
        (Some(current), None) => Some(current.to_owned()),
        (None, Some(incoming)) => Some(incoming.to_owned()),
        (Some(current), Some(incoming)) => {
            let left = local_time::parse_rfc3339(current).map(|at| at.timestamp());
            let right = local_time::parse_rfc3339(incoming).map(|at| at.timestamp());
            match (left, right) {
                (Some(left), Some(right)) if right > left => Some(incoming.to_owned()),
                _ => Some(current.to_owned()),
            }
        }
    }
}

fn accepted_page(batch: &Value) -> Option<(&str, &str, &str)> {
    let records = batch.get("records")?.as_array()?;
    let first = records.first()?;
    if first.get("t").and_then(Value::as_str) != Some("segment_start") {
        return None;
    }
    let url = first
        .get("url")
        .and_then(Value::as_str)
        .filter(|url| !url.is_empty())?;
    let inst = batch
        .get("inst")
        .and_then(Value::as_str)
        .filter(|inst| !inst.is_empty())?;
    let ctx = first
        .get("ctx")
        .and_then(Value::as_str)
        .filter(|ctx| !ctx.is_empty())?;
    Some((inst, ctx, url))
}

fn directory_has_terminal_frames(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.filter_map(Result::ok).any(|entry| {
        entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.ends_with("_screen.jsonl"))
    })
}

/// The `_LEN` suffix of a finalized segment name. Anything else is not a length.
fn length_suffix(segment: &str) -> Option<u64> {
    let (stem, suffix) = segment.rsplit_once('_')?;
    if stem.len() != 6 || !stem.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if suffix.is_empty() || suffix.len() > 6 || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    suffix.parse().ok()
}

fn hms_of(segment: &str) -> Option<&str> {
    let stem = segment
        .rsplit_once('_')
        .map(|(stem, _)| stem)
        .unwrap_or(segment);
    (stem.len() == 6 && stem.bytes().all(|byte| byte.is_ascii_digit())).then_some(stem)
}

fn before_cutoff(file: &Value, source: &str, day: &str, segment: &str) -> bool {
    let Some(started_at) = file[source].get("started_at").and_then(Value::as_str) else {
        return true;
    };
    let Some(cutoff) = local_time::parse_rfc3339(started_at) else {
        return true;
    };
    let Some(hms) = hms_of(segment) else {
        return true;
    };
    capture_instant(day, hms, cutoff.offset()).is_none_or(|capture| capture < cutoff.timestamp())
}

fn capture_instant(day: &str, hms: &str, offset: Offset) -> Option<Timestamp> {
    if day.len() != 8 || hms.len() != 6 {
        return None;
    }
    let year: i32 = day[0..4].parse().ok()?;
    let month: u32 = day[4..6].parse().ok()?;
    let day_n: u32 = day[6..8].parse().ok()?;
    let hour: u32 = hms[0..2].parse().ok()?;
    let minute: u32 = hms[2..4].parse().ok()?;
    let second: u32 = hms[4..6].parse().ok()?;
    let date = Date::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(day_n).ok()?,
    )
    .ok()?;
    let time = Time::new(
        i8::try_from(hour).ok()?,
        i8::try_from(minute).ok()?,
        i8::try_from(second).ok()?,
        0,
    )
    .ok()?;
    offset.to_timestamp(date.to_datetime(time)).ok()
}

fn total_of(file: &Value, source: &str) -> Option<u64> {
    let field = match source {
        "browsers" => "pages",
        "obsidian" => "notes",
        _ => "seconds",
    };
    file.get(source)
        .and_then(|source| source.get(field))
        .and_then(Value::as_u64)
}

fn seen_contains(file: &Value, identity: &str) -> bool {
    file["terminal"]
        .get("seen")
        .and_then(Value::as_array)
        .is_some_and(|seen| seen.iter().any(|item| item.as_str() == Some(identity)))
}

fn push_seen(file: &mut Value, identity: String) {
    if seen_contains(file, &identity) {
        return;
    }
    if !file["terminal"]["seen"].is_array() {
        file["terminal"]["seen"] = json!([]);
    }
    file["terminal"]["seen"]
        .as_array_mut()
        .expect("seen was just made an array")
        .push(json!(identity));
}

fn tab_url<'a>(file: &'a Value, inst: &str, ctx: &str) -> Option<&'a str> {
    file["browsers"]["tabs"]
        .get(inst)
        .and_then(|tabs| tabs.get(ctx))
        .and_then(Value::as_str)
}

fn set_tab_url(file: &mut Value, inst: &str, ctx: &str, url: &str) {
    if !file["browsers"]["tabs"].is_object() {
        file["browsers"]["tabs"] = json!({});
    }
    if !file["browsers"]["tabs"][inst].is_object() {
        file["browsers"]["tabs"][inst] = json!({});
    }
    file["browsers"]["tabs"][inst][ctx] = json!(url);
}

fn path_set(file: &Value) -> BTreeSet<String> {
    #[cfg(test)]
    PATH_SET_CALLS.with(|calls| calls.set(calls.get() + 1));
    file["obsidian"]
        .get("paths")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

fn set_path_set(file: &mut Value, paths: &BTreeSet<String>) {
    #[cfg(test)]
    SET_PATH_SET_CALLS.with(|calls| calls.set(calls.get() + 1));
    file["obsidian"]["paths"] = json!(paths.iter().cloned().collect::<Vec<_>>());
}

fn path_digest(path: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(path.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn carried_contains(file: &Value, key: &str) -> bool {
    file.get("carried")
        .and_then(Value::as_array)
        .is_some_and(|carried| carried.iter().any(|item| item.as_str() == Some(key)))
}

fn push_carried(file: &mut Value, key: String) {
    if carried_contains(file, &key) {
        return;
    }
    if !file.get("carried").is_some_and(Value::is_array) {
        file["carried"] = json!([]);
    }
    file["carried"]
        .as_array_mut()
        .expect("carried was just made an array")
        .push(json!(key));
}

fn root_key(root: &Path) -> String {
    fs::canonicalize(root)
        .unwrap_or_else(|_| root.to_path_buf())
        .display()
        .to_string()
}

fn seen_log_path(state_dir: &Path, source: &str) -> PathBuf {
    state_dir.join(format!("source-intake-seen-{source}.log"))
}

fn tail_contains(file: &Value, source: &str, key: &str) -> bool {
    file[source]
        .get("seen")
        .and_then(Value::as_array)
        .is_some_and(|seen| seen.iter().any(|item| item.as_str() == Some(key)))
}

/// A log's keys and the length of its complete lines, or `None` when the log
/// cannot be trusted: unreadable, or missing or shorter than the file says it
/// committed.
type LoggedKeys = Option<(Arc<HashSet<String>>, u64)>;

struct SeenCacheEntry {
    stamp: FileStamp,
    keys: Arc<HashSet<String>>,
    complete_len: u64,
    last_touch: u64,
}

#[derive(Default)]
struct SeenLogCache {
    entries: BTreeMap<PathBuf, SeenCacheEntry>,
    touch_seq: u64,
}

enum SeenCacheLookup {
    Hit(Arc<HashSet<String>>, u64),
    ShorterThanCommitted,
    Miss,
}

impl SeenLogCache {
    fn insert_entry(
        &mut self,
        key: PathBuf,
        stamp: FileStamp,
        keys: Arc<HashSet<String>>,
        complete_len: u64,
    ) {
        self.touch_seq = self.touch_seq.wrapping_add(1);
        let touch = self.touch_seq;
        if !self.entries.contains_key(&key)
            && self.entries.len() >= SEEN_CACHE_CAPACITY
            && let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_touch)
                .map(|(path, _)| path.clone())
        {
            self.entries.remove(&oldest_key);
        }
        self.entries.insert(
            key,
            SeenCacheEntry {
                stamp,
                keys,
                complete_len,
                last_touch: touch,
            },
        );
    }

    fn lookup(&mut self, key: &Path, observed: FileStamp, committed: u64) -> SeenCacheLookup {
        let Some(entry) = self.entries.get(key) else {
            return SeenCacheLookup::Miss;
        };
        if entry.stamp != observed {
            self.entries.remove(key);
            return SeenCacheLookup::Miss;
        }
        if entry.complete_len < committed {
            self.entries.remove(key);
            return SeenCacheLookup::ShorterThanCommitted;
        }
        self.touch_seq = self.touch_seq.wrapping_add(1);
        let touch = self.touch_seq;
        let entry = self.entries.get_mut(key).expect("entry checked above");
        entry.last_touch = touch;
        SeenCacheLookup::Hit(Arc::clone(&entry.keys), entry.complete_len)
    }
}

static SEEN_LOG_CACHE: OnceLock<Mutex<SeenLogCache>> = OnceLock::new();

fn lock_seen_cache() -> MutexGuard<'static, SeenLogCache> {
    SEEN_LOG_CACHE
        .get_or_init(|| Mutex::new(SeenLogCache::default()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Canonicalize only the parent directory so symlinks on the log file itself
/// are never resolved and still fail closed on `symlink_metadata` / `O_NOFOLLOW`.
fn seen_log_cache_key(path: &Path) -> PathBuf {
    match (
        path.parent()
            .and_then(|parent| fs::canonicalize(parent).ok()),
        path.file_name(),
    ) {
        (Some(parent), Some(name)) => parent.join(name),
        _ => path.to_path_buf(),
    }
}

fn evict_seen_cache(key: &Path) {
    lock_seen_cache().entries.remove(key);
}

fn insert_seen_cache(
    key: PathBuf,
    stamp: FileStamp,
    keys: Arc<HashSet<String>>,
    complete_len: u64,
) {
    lock_seen_cache().insert_entry(key, stamp, keys, complete_len);
}

#[cfg(test)]
fn seen_cache_contains(path: &Path) -> bool {
    let key = seen_log_cache_key(path);
    lock_seen_cache().entries.contains_key(&key)
}

#[cfg(test)]
type SyncSeenHook = Box<dyn FnMut(&Path) -> io::Result<()>>;

#[cfg(test)]
thread_local! {
    static PATH_SET_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static SET_PATH_SET_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static READ_SEEN_LOG_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static SEEN_ARC_CLONES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static SYNC_SEEN_HOOK: RefCell<Option<(PathBuf, SyncSeenHook)>> = const { RefCell::new(None) };
    static APPEND_SEEN_FAULT_PATH: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// A source's counted keys for one locked pass: the file's tail and the
/// source's seen log. Each log is read at most once, and only when asked about.
struct SeenLogs {
    state_dir: PathBuf,
    committed: BTreeMap<String, u64>,
    logged: RefCell<BTreeMap<String, LoggedKeys>>,
}

impl SeenLogs {
    fn new(state_dir: &Path, file: &Value) -> Self {
        let committed = file
            .get("seen_logs")
            .and_then(Value::as_object)
            .map(|logs| {
                logs.iter()
                    .filter_map(|(source, length)| Some((source.clone(), length.as_u64()?)))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            state_dir: state_dir.to_path_buf(),
            committed,
            logged: RefCell::new(BTreeMap::new()),
        }
    }

    fn load(&self, source: &str) {
        if self.logged.borrow().contains_key(source) {
            return;
        }
        let committed = self.committed.get(source).copied().unwrap_or(0);
        let read = load_seen_log_cached(&seen_log_path(&self.state_dir, source), committed).ok();
        self.logged.borrow_mut().insert(source.to_owned(), read);
    }

    /// Whether `key` was counted. A log that cannot be trusted answers yes, so
    /// nothing is counted twice.
    fn counted(&self, file: &Value, source: &str, key: &str) -> bool {
        if tail_contains(file, source, key) {
            return true;
        }
        self.load(source);
        match self.logged.borrow().get(source) {
            Some(Some((keys, _))) => keys.contains(key),
            _ => true,
        }
    }

    /// Append every tail that reached the limit to its log, then empty it in
    /// `file`. Every key here was committed with its count by an earlier write.
    /// If the write that follows never lands, the keys are in both places,
    /// which counts nothing twice. A log that cannot take them leaves them in
    /// the file.
    fn move_full_tails(&self, file: &mut Value) {
        for source in SEEN_SOURCES {
            let tail: Vec<String> = file[source]
                .get("seen")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect();
            if tail.len() < SEEN_TAIL_LIMIT {
                continue;
            }
            self.load(source);
            let mut logged = self.logged.borrow_mut();
            let Some(Some((keys, length))) = logged.get_mut(source) else {
                continue;
            };
            let mut adding = HashSet::new();
            let fresh: Vec<String> = tail
                .iter()
                .filter(|key| !keys.contains(*key) && adding.insert((*key).clone()))
                .cloned()
                .collect();
            let log = seen_log_path(&self.state_dir, source);
            let cache_key = seen_log_cache_key(&log);
            if fresh.is_empty() {
                // Lines an earlier pass wrote may never have reached the disk if
                // its sync failed, so sync them before the file stops holding
                // these keys.
                if *length > 0 && sync_seen_log(&log).is_err() {
                    evict_seen_cache(&cache_key);
                    continue;
                }
            } else {
                // Evict before appending so any error/panic structurally leaves the
                // cache clean AND `keys` holds the sole Arc (`strong_count == 1`),
                // letting `Arc::make_mut` extend in place without cloning the set.
                evict_seen_cache(&cache_key);
                let appended_stamp = match append_seen_log(&log, &fresh, *length) {
                    Ok((appended, stamp)) => {
                        *length = appended;
                        stamp
                    }
                    Err(_) => continue,
                };
                #[cfg(test)]
                if Arc::strong_count(keys) > 1 {
                    SEEN_ARC_CLONES.with(|clones| clones.set(clones.get() + 1));
                }
                Arc::make_mut(keys).extend(adding);
                if let Some(stamp) = appended_stamp {
                    insert_seen_cache(cache_key, stamp, Arc::clone(keys), *length);
                }
            }
            file[source]["seen"] = json!([]);
            if !file.get("seen_logs").is_some_and(Value::is_object) {
                file["seen_logs"] = json!({});
            }
            file["seen_logs"][source] = json!(*length);
        }
    }
}

fn load_seen_log_cached(path: &Path, committed: u64) -> io::Result<(Arc<HashSet<String>>, u64)> {
    let key = seen_log_cache_key(path);
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            evict_seen_cache(&key);
            if committed == 0 {
                return Ok((Arc::new(HashSet::new()), 0));
            }
            return Err(error);
        }
        Err(error) => {
            evict_seen_cache(&key);
            return Err(error);
        }
        Ok(meta) if !meta.file_type().is_file() => {
            evict_seen_cache(&key);
            return Err(io::Error::other("seen log is not a regular file"));
        }
        Ok(meta) => {
            let observed = FileStamp::from_metadata(&meta);
            match lock_seen_cache().lookup(&key, observed, committed) {
                SeenCacheLookup::Hit(keys, complete_len) => return Ok((keys, complete_len)),
                SeenCacheLookup::ShorterThanCommitted => {
                    return Err(io::Error::other("seen log is shorter than committed"));
                }
                SeenCacheLookup::Miss => {}
            }
        }
    }

    match read_seen_log_with_stamp(path, committed) {
        Ok((stamp, keys, complete_len)) => {
            if let Some(stamp) = stamp {
                insert_seen_cache(key, stamp, Arc::clone(&keys), complete_len);
            }
            Ok((keys, complete_len))
        }
        Err(error) => {
            evict_seen_cache(&key);
            Err(error)
        }
    }
}

/// The keys on the log's complete lines, and their length. A last line without
/// its newline is an append that did not finish; its keys are still in the
/// file. A log shorter than the file says it committed has lost keys.
fn read_seen_log_with_stamp(
    path: &Path,
    committed: u64,
) -> io::Result<(Option<FileStamp>, Arc<HashSet<String>>, u64)> {
    #[cfg(test)]
    READ_SEEN_LOG_CALLS.with(|calls| calls.set(calls.get() + 1));

    let mut file = match open_regular_readonly(path) {
        Ok(file) => file,
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }) if committed == 0 => {
            return Ok((None, Arc::new(HashSet::new()), 0));
        }
        Err(error) => return Err(io::Error::other(error.to_string())),
    };
    let meta_before = file.metadata()?;
    if !meta_before.file_type().is_file() {
        return Err(io::Error::other("seen log is not a regular file"));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let meta_after = file.metadata()?;
    let length = bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |at| at + 1);
    if (length as u64) < committed {
        return Err(io::Error::other("seen log is shorter than committed"));
    }
    let mut keys = HashSet::new();
    if length > 0 {
        // Every line ends in a newline, so an empty line is an empty key.
        for line in bytes[..length - 1].split(|byte| *byte == b'\n') {
            keys.insert(unescape_seen_key(&String::from_utf8_lossy(line)));
        }
    }
    let stamp_before = FileStamp::from_metadata(&meta_before);
    let stamp_after = FileStamp::from_metadata(&meta_after);
    let stable_stamp = (stamp_before == stamp_after).then_some(stamp_after);
    Ok((stable_stamp, Arc::new(keys), length as u64))
}

/// Append whole lines after the last complete one and sync them, so they are
/// on disk before the write that drops the same keys from the file.
fn append_seen_log(
    path: &Path,
    keys: &[String],
    after: u64,
) -> io::Result<(u64, Option<FileStamp>)> {
    #[cfg(test)]
    {
        let key = seen_log_cache_key(path);
        let injected = APPEND_SEEN_FAULT_PATH
            .with(|slot| slot.borrow().as_ref().is_some_and(|target| *target == key));
        if injected {
            return Err(io::Error::other("injected append_seen_log fault"));
        }
    }
    use std::io::{Seek, SeekFrom, Write};
    use std::os::unix::fs::OpenOptionsExt;
    let created = !path.exists();
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(no_follow())
        .open(path)?;
    file.set_len(after)?;
    file.seek(SeekFrom::Start(after))?;
    let mut bytes = Vec::new();
    for key in keys {
        bytes.extend_from_slice(escape_seen_key(key).as_bytes());
        bytes.push(b'\n');
    }
    file.write_all(&bytes)?;
    file.sync_all()?;
    if created && let Some(directory) = path.parent() {
        File::open(directory)?.sync_all()?;
    }
    let stamp = file
        .metadata()
        .ok()
        .map(|meta| FileStamp::from_metadata(&meta));
    Ok((after + bytes.len() as u64, stamp))
}

fn sync_seen_log(path: &Path) -> io::Result<()> {
    #[cfg(test)]
    {
        let key = seen_log_cache_key(path);
        let hooked = SYNC_SEEN_HOOK.with(|slot| {
            let mut borrow = slot.borrow_mut();
            if let Some((target, hook)) = borrow.as_mut()
                && *target == key
            {
                return Some(hook(path));
            }
            None
        });
        if let Some(result) = hooked {
            return result;
        }
    }
    sync_seen_log_raw(path)
}

fn sync_seen_log_raw(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .read(true)
        .custom_flags(no_follow())
        .open(path)?
        .sync_all()
}

/// The log is opened without following a symlink, like every private file here.
fn no_follow() -> i32 {
    rustix::fs::OFlags::NOFOLLOW.bits() as i32
}

/// A line holds one key, so a backslash, newline or carriage return is escaped.
fn escape_seen_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for character in key.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_seen_key(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match characters.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

enum Keep {
    Saved,
    Already,
    /// The file is not version 1 or 2. It was not rewritten.
    Refused,
}

/// Load the whole file, apply `change`, and write it back. `change` returns
/// whether anything that must be saved happened. A file that cannot be read as
/// version 1 or 2 is left as it was, and `change` is not called.
fn update(
    state_dir: &Path,
    stamp: &ClockStamp,
    change: impl FnOnce(&mut Value, &SeenLogs) -> bool,
) -> io::Result<Keep> {
    let Some(_lock) = lock_state(state_dir) else {
        return Err(io::Error::other("could not lock source intake"));
    };
    let file_path = path(state_dir);
    let existing = match fs::read(&file_path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let mut file = match existing {
        None => fresh_file(stamp),
        Some(ref bytes) => match parse_file(bytes) {
            Some(file) => file,
            None => return Ok(Keep::Refused),
        },
    };
    ensure_sources(&mut file, stamp);
    let seen = SeenLogs::new(state_dir, &file);
    // Only keys an earlier write committed move, before this one adds its own.
    seen.move_full_tails(&mut file);
    let changed = change(&mut file, &seen);
    let creating = existing.is_none();
    if !changed && !creating {
        return Ok(Keep::Already);
    }
    file["version"] = json!(FILE_VERSION);
    let bytes = serde_json::to_vec_pretty(&file).map_err(io::Error::other)?;
    atomic_write_bytes(&file_path, &bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(Keep::Saved)
}

fn lock_state(state_dir: &Path) -> Option<File> {
    fs::create_dir_all(state_dir).ok()?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(state_dir.join(LOCK_NAME))
        .ok()?;
    rustix::fs::flock(&file, rustix::fs::FlockOperation::LockExclusive).ok()?;
    Some(file)
}

fn parse_file(bytes: &[u8]) -> Option<Value> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    if !value
        .get("version")
        .and_then(Value::as_u64)
        .is_some_and(|version| (1..=FILE_VERSION).contains(&version))
    {
        return None;
    }
    if !value.get("version").is_some_and(Value::is_u64) {
        return None;
    }
    if let Some(logs) = value.get("seen_logs")
        && !logs.as_object().is_some_and(|logs| {
            logs.values()
                .all(|length| length.as_u64().is_some() && length.is_u64())
        })
    {
        return None;
    }
    for (source, field) in [
        ("audio", "seconds"),
        ("screen", "seconds"),
        ("terminal", "seconds"),
        ("browsers", "pages"),
        ("obsidian", "notes"),
        ("screenshots", "screenshots"),
        ("imports", "items"),
        ("folders", "items"),
    ] {
        if !total_field_ok(&value, source, field) {
            return None;
        }
        if !started_at_ok(&value, source) {
            return None;
        }
    }
    if !string_array_ok(&value["terminal"], "seen")
        || !string_array_ok(&value["obsidian"], "paths")
        || !string_array_ok(&value["screenshots"], "seen")
        || !string_array_ok(&value["imports"], "seen")
        || !string_array_ok(&value["folders"], "seen")
    {
        return None;
    }
    if let Some(baselined) = value["obsidian"].get("baselined")
        && !baselined.is_boolean()
    {
        return None;
    }
    if let Some(intake) = value["obsidian"].get("intake")
        && !(intake.as_u64().is_some() && intake.is_u64())
    {
        return None;
    }
    if !tabs_ok(&value["browsers"]) {
        return None;
    }
    Some(value)
}

fn total_field_ok(file: &Value, source: &str, field: &str) -> bool {
    match file.get(source).and_then(|source| source.get(field)) {
        None => true,
        Some(value) => value.as_u64().is_some() && value.is_u64(),
    }
}

fn started_at_ok(file: &Value, source: &str) -> bool {
    match file.get(source).and_then(|source| source.get("started_at")) {
        None => true,
        Some(value) => value
            .as_str()
            .is_some_and(|text| local_time::parse_rfc3339(text).is_some()),
    }
}

fn string_array_ok(source: &Value, field: &str) -> bool {
    match source.get(field) {
        None => true,
        Some(Value::Array(items)) => items.iter().all(|item| item.as_str().is_some()),
        Some(_) => false,
    }
}

fn tabs_ok(browsers: &Value) -> bool {
    match browsers.get("tabs") {
        None => true,
        Some(Value::Object(instances)) => instances.iter().all(|(_, contexts)| {
            contexts
                .as_object()
                .is_some_and(|contexts| contexts.iter().all(|(_, url)| url.as_str().is_some()))
        }),
        Some(_) => false,
    }
}

fn fresh_file(stamp: &ClockStamp) -> Value {
    json!({
        "version": FILE_VERSION,
        "audio": source_object("seconds", stamp),
        "screen": source_object("seconds", stamp),
        "terminal": terminal_object(stamp),
        "browsers": pages_object(stamp),
        "obsidian": notes_object(stamp),
        "screenshots": screenshots_object(stamp),
        "imports": imports_object(stamp),
        "folders": imports_object(stamp),
        "carried": [],
    })
}

fn ensure_sources(file: &mut Value, stamp: &ClockStamp) {
    if !file.get("audio").is_some_and(Value::is_object) {
        file["audio"] = source_object("seconds", stamp);
    }
    if !file.get("screen").is_some_and(Value::is_object) {
        file["screen"] = source_object("seconds", stamp);
    }
    if !file.get("terminal").is_some_and(Value::is_object) {
        file["terminal"] = terminal_object(stamp);
    }
    if !file.get("browsers").is_some_and(Value::is_object) {
        file["browsers"] = pages_object(stamp);
    }
    if !file.get("obsidian").is_some_and(Value::is_object) {
        file["obsidian"] = notes_object(stamp);
    }
    fill_source(file, "audio", "seconds", stamp);
    fill_source(file, "screen", "seconds", stamp);
    fill_source(file, "terminal", "seconds", stamp);
    fill_source(file, "browsers", "pages", stamp);
    if !file.get("screenshots").is_some_and(Value::is_object) {
        file["screenshots"] = screenshots_object(stamp);
    }
    if !file.get("imports").is_some_and(Value::is_object) {
        file["imports"] = imports_object(stamp);
    }
    if !file.get("folders").is_some_and(Value::is_object) {
        file["folders"] = imports_object(stamp);
    }
    fill_source(file, "obsidian", "notes", stamp);
    fill_source(file, "screenshots", "screenshots", stamp);
    fill_source(file, "imports", "items", stamp);
    fill_source(file, "folders", "items", stamp);
    if !file["screenshots"]["seen"].is_array() {
        file["screenshots"]["seen"] = json!([]);
    }
    if !file["imports"]["seen"].is_array() {
        file["imports"]["seen"] = json!([]);
    }
    if !file["folders"]["seen"].is_array() {
        file["folders"]["seen"] = json!([]);
    }
    if !file["terminal"]["seen"].is_array() {
        file["terminal"]["seen"] = json!([]);
    }
    if !file["browsers"]["tabs"].is_object() {
        file["browsers"]["tabs"] = json!({});
    }
    if !file["obsidian"]["paths"].is_array() {
        file["obsidian"]["paths"] = json!([]);
    }
    if !file["obsidian"]["baselined"].is_boolean() {
        file["obsidian"]["baselined"] = json!(false);
    }
    if file["obsidian"]
        .get("intake")
        .and_then(Value::as_u64)
        .is_none()
    {
        file["obsidian"]["intake"] = json!(0);
    }
    if !file.get("carried").is_some_and(Value::is_array) {
        file["carried"] = json!([]);
    }
}

fn fill_source(file: &mut Value, source: &str, field: &str, stamp: &ClockStamp) {
    if file[source].get(field).and_then(Value::as_u64).is_none() {
        file[source][field] = json!(0);
    }
    if file[source]
        .get("started")
        .and_then(Value::as_str)
        .is_none()
    {
        file[source]["started"] = json!(stamp.started.clone());
    }
    if file[source]
        .get("started_at")
        .and_then(Value::as_str)
        .is_none()
    {
        file[source]["started_at"] = json!(stamp.at.clone());
    }
    if file[source].get("last").is_none() {
        file[source]["last"] = Value::Null;
    }
}

fn source_object(field: &str, stamp: &ClockStamp) -> Value {
    json!({
        field: 0,
        "started": stamp.started,
        "started_at": stamp.at,
        "last": Value::Null,
    })
}

fn terminal_object(stamp: &ClockStamp) -> Value {
    json!({
        "seconds": 0,
        "started": stamp.started,
        "started_at": stamp.at,
        "last": Value::Null,
        "seen": [],
    })
}

fn pages_object(stamp: &ClockStamp) -> Value {
    json!({
        "pages": 0,
        "started": stamp.started,
        "started_at": stamp.at,
        "last": Value::Null,
        "tabs": {},
    })
}

fn screenshots_object(stamp: &ClockStamp) -> Value {
    json!({
        "screenshots": 0,
        "started": stamp.started,
        "started_at": stamp.at,
        "last": Value::Null,
        "seen": [],
    })
}

fn imports_object(stamp: &ClockStamp) -> Value {
    json!({
        "items": 0,
        "started": stamp.started,
        "started_at": stamp.at,
        "last": Value::Null,
        "seen": [],
    })
}

fn notes_object(stamp: &ClockStamp) -> Value {
    json!({
        "notes": 0,
        "started": stamp.started,
        "started_at": stamp.at,
        "last": Value::Null,
        "paths": [],
        "baselined": false,
        "intake": 0,
    })
}

/// One source's total, as stored. `last` is absent when the field is null or missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counter {
    pub total: u64,
    pub started: Option<String>,
    pub last: Option<String>,
}

/// The counters, read and not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntakeRows {
    pub audio: Counter,
    pub screen: Counter,
    pub terminal: Counter,
    pub browsers: Counter,
    pub obsidian: Counter,
    pub screenshots: Counter,
    pub imports: Counter,
    pub folders: Counter,
}

/// A read of `source-intake.json`. Missing stays missing. A refused file is not zeros.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntakeFile {
    Missing,
    Refused,
    Rows(Box<IntakeRows>),
}

/// Fail-closed, `StampCache`-backed reader for `state/source-intake.json`.
///
/// Preserves [`IntakeFile::Missing`] on `NotFound` and [`IntakeFile::Refused`] on
/// `EACCES`, non-regular targets (symlink/directory), or corrupt JSON.
pub struct IntakeCache {
    cache: Mutex<crate::private_file::StampCache<IntakeRows>>,
}

impl Default for IntakeCache {
    fn default() -> Self {
        Self::new()
    }
}

impl IntakeCache {
    pub const fn new() -> Self {
        Self {
            cache: Mutex::new(crate::private_file::StampCache::new()),
        }
    }

    #[must_use]
    pub fn read_rows(&self, path: &Path) -> IntakeFile {
        match crate::private_file::load_cached_regular(&self.cache, path, None, parse_rows_bytes) {
            crate::private_file::CachedRead::Absent => IntakeFile::Missing,
            crate::private_file::CachedRead::Present(rows) => IntakeFile::Rows(Box::new(rows)),
            crate::private_file::CachedRead::Unusable => IntakeFile::Refused,
        }
    }

    #[cfg(test)]
    pub(crate) fn test_open_count(&self, path: &Path) -> usize {
        crate::private_file::test_cached_open_count(&self.cache, path)
    }
}

fn parse_rows_bytes(bytes: &[u8]) -> Option<IntakeRows> {
    let value = parse_file(bytes)?;
    Some(IntakeRows {
        audio: counter_of(&value, "audio", "seconds"),
        screen: counter_of(&value, "screen", "seconds"),
        terminal: counter_of(&value, "terminal", "seconds"),
        browsers: counter_of(&value, "browsers", "pages"),
        obsidian: counter_of(&value, "obsidian", "notes"),
        screenshots: counter_of(&value, "screenshots", "screenshots"),
        imports: counter_of(&value, "imports", "items"),
        folders: counter_of(&value, "folders", "items"),
    })
}

/// Parse `path` and do not create it, lock it, or rewrite it.
#[must_use]
pub fn read_rows(path: &Path) -> IntakeFile {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return IntakeFile::Missing,
        Err(_) => return IntakeFile::Refused,
    };
    let Some(rows) = parse_rows_bytes(&bytes) else {
        return IntakeFile::Refused;
    };
    IntakeFile::Rows(Box::new(rows))
}

fn counter_of(value: &Value, source: &str, field: &str) -> Counter {
    let Some(source) = value.get(source) else {
        return Counter {
            total: 0,
            started: None,
            last: None,
        };
    };
    Counter {
        total: source.get(field).and_then(Value::as_u64).unwrap_or(0),
        started: source
            .get("started")
            .and_then(Value::as_str)
            .map(str::to_string),
        last: source
            .get("last")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

struct ClockStamp {
    started: String,
    at: String,
}

impl ClockStamp {
    fn now() -> Self {
        Self::from_local(&local_time::now())
    }

    fn from_local(now: &ZonedDateTime) -> Self {
        Self {
            started: now.strftime("%Y-%m-%d").to_string(),
            at: local_time::rfc3339(now, local_time::Precision::AutoSi, false),
        }
    }

    #[cfg(test)]
    fn fixed(
        offset_seconds: i32,
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> Self {
        let offset = Offset::from_seconds(offset_seconds).expect("offset fits a day");
        let wall = jiff::civil::date(
            i16::try_from(year).unwrap(),
            i8::try_from(month).unwrap(),
            i8::try_from(day).unwrap(),
        )
        .at(
            i8::try_from(hour).unwrap(),
            i8::try_from(minute).unwrap(),
            i8::try_from(second).unwrap(),
            0,
        );
        let now = local_time::fixed(
            offset
                .to_timestamp(wall)
                .expect("stamp is a real local time"),
            offset,
        );
        Self::from_local(&now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    fn stamp_afternoon() -> ClockStamp {
        ClockStamp::fixed(-6 * 3600, 2020, 1, 1, 15, 0, 0)
    }

    fn stamp_later() -> ClockStamp {
        ClockStamp::fixed(-6 * 3600, 2020, 1, 1, 16, 0, 0)
    }

    fn read_file(dir: &Path) -> Value {
        serde_json::from_slice(&fs::read(path(dir)).unwrap()).unwrap()
    }

    fn write_frames(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("tmux_s1_screen.jsonl"), b"frame").unwrap();
    }

    #[test]
    fn same_day_before_the_cutoff_adds_nothing_even_when_the_directory_is_newer() {
        let temp = tempfile::tempdir().unwrap();
        let stamp = stamp_afternoon();
        ensure_at(temp.path(), &stamp);
        let morning = temp.path().join("morning");
        write_frames(&morning);
        record_terminal_segment_at(
            temp.path(),
            "20200101",
            "120000_005",
            &morning,
            &stamp_later(),
        );
        let file = read_file(temp.path());
        assert_eq!(file["terminal"]["seconds"], 0);
        assert_eq!(file["terminal"]["seen"], json!([]));
        assert!(file["terminal"]["last"].is_null());
        let kept = temp.path().join("kept");
        write_frames(&kept);
        record_terminal_segment_at(temp.path(), "20200101", "160000_005", &kept, &stamp_later());
        record_terminal_segment_at(temp.path(), "20200101", "160000_005", &kept, &stamp_later());
        let file = read_file(temp.path());
        assert_eq!(file["terminal"]["seconds"], 5);
        assert_eq!(file["terminal"]["seen"], json!(["20200101/160000_005"]));
        assert_eq!(file["terminal"]["last"], stamp_later().at);
    }

    #[test]
    fn a_name_without_a_length_adds_nothing() {
        let temp = tempfile::tempdir().unwrap();
        ensure_at(temp.path(), &stamp_afternoon());
        let before = fs::read(path(temp.path())).unwrap();
        let dir = temp.path().join("segment");
        write_frames(&dir);
        record_terminal_segment_at(temp.path(), "20200101", "160000", &dir, &stamp_afternoon());
        assert_eq!(fs::read(path(temp.path())).unwrap(), before);
    }

    #[test]
    fn activity_without_terminal_frames_adds_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("segment");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("160000_desktop_activity.jsonl"), b"row").unwrap();
        record_terminal_segment_at(
            temp.path(),
            "20200101",
            "160000_005",
            &dir,
            &stamp_afternoon(),
        );
        assert!(!path(temp.path()).exists());
    }

    #[test]
    fn audio_rounds_once_and_a_reload_keeps_every_other_source() {
        let temp = tempfile::tempdir().unwrap();
        ensure_at(temp.path(), &stamp_afternoon());
        let mut file = read_file(temp.path());
        file["terminal"]["seconds"] = json!(42);
        file["terminal"]["seen"] = json!(["20200101/010101_001"]);
        file["terminal"]["last"] = json!("2020-01-01T12:00:00-06:00");
        file["browsers"]["pages"] = json!(3);
        file["browsers"]["tabs"] = json!({"inst-a": {"ctx-1": "https://kept.example/"}});
        file["browsers"]["last"] = json!("2020-01-01T12:00:00-06:00");
        file["obsidian"]["notes"] = json!(4);
        file["obsidian"]["paths"] = json!(["abc"]);
        file["obsidian"]["baselined"] = json!(true);
        file["screen"]["seconds"] = json!(9);
        fs::write(path(temp.path()), serde_json::to_vec_pretty(&file).unwrap()).unwrap();

        assert_eq!(audio_seconds((1.6 * 16_000.0 * 2.0) as usize, 16_000), 2);
        assert_eq!(audio_seconds((0.4 * 16_000.0 * 2.0) as usize, 16_000), 0);
        add_seconds_at(temp.path(), "audio", 2, &stamp_later());
        let file = read_file(temp.path());
        assert_eq!(file["audio"]["seconds"], 2);
        assert_eq!(file["audio"]["last"], stamp_later().at);
        assert_eq!(file["terminal"]["seconds"], 42);
        assert_eq!(file["terminal"]["seen"], json!(["20200101/010101_001"]));
        assert_eq!(file["terminal"]["last"], "2020-01-01T12:00:00-06:00");
        assert_eq!(file["browsers"]["pages"], 3);
        assert_eq!(
            file["browsers"]["tabs"]["inst-a"]["ctx-1"],
            "https://kept.example/"
        );
        assert_eq!(file["obsidian"]["notes"], 4);
        assert_eq!(file["obsidian"]["paths"], json!(["abc"]));
        assert_eq!(file["screen"]["seconds"], 9);
        assert!(file["screen"]["last"].is_null());
    }

    #[test]
    fn zero_seconds_do_not_move_last() {
        let temp = tempfile::tempdir().unwrap();
        ensure_at(temp.path(), &stamp_afternoon());
        add_seconds_at(temp.path(), "audio", 0, &stamp_later());
        let file = read_file(temp.path());
        assert_eq!(file["audio"]["seconds"], 0);
        assert!(file["audio"]["last"].is_null());
    }

    #[test]
    fn two_tabs_at_the_same_url_count_separately_and_a_repeat_does_not() {
        let temp = tempfile::tempdir().unwrap();
        let batch = |ctx: &str, url: Option<&str>, kind: &str| {
            let mut record = json!({"t": kind, "ctx": ctx, "inst": "inst-a"});
            if let Some(url) = url {
                record["url"] = json!(url);
            }
            json!({"inst": "inst-a", "records": [record]})
        };
        note_browser_batch_at(
            temp.path(),
            &batch("c1", Some("https://example/"), "segment_start"),
            true,
            &stamp_afternoon(),
        );
        note_browser_batch_at(
            temp.path(),
            &batch("c2", Some("https://example/"), "segment_start"),
            true,
            &stamp_later(),
        );
        let file = read_file(temp.path());
        assert_eq!(file["browsers"]["pages"], 2);
        assert_eq!(file["browsers"]["last"], stamp_later().at);
        let before = fs::read(path(temp.path())).unwrap();
        note_browser_batch_at(
            temp.path(),
            &batch("c1", Some("https://example/"), "segment_start"),
            true,
            &stamp_later(),
        );
        note_browser_batch_at(
            temp.path(),
            &batch("c1", None, "segment_start"),
            true,
            &stamp_later(),
        );
        note_browser_batch_at(
            temp.path(),
            &batch("c1", Some("https://other.example/"), "delta"),
            true,
            &stamp_later(),
        );
        note_browser_batch_at(
            temp.path(),
            &batch("c3", Some("https://example/"), "segment_start"),
            false,
            &stamp_later(),
        );
        assert_eq!(fs::read(path(temp.path())).unwrap(), before);
        note_browser_batch_at(
            temp.path(),
            &batch("c1", Some("https://back.example/"), "segment_start"),
            true,
            &stamp_later(),
        );
        let file = read_file(temp.path());
        assert_eq!(file["browsers"]["pages"], 3);
        assert_eq!(
            file["browsers"]["tabs"]["inst-a"]["c1"],
            "https://back.example/"
        );
        assert_eq!(file["audio"]["seconds"], 0);
    }

    #[test]
    fn a_screenshot_counts_once_and_moves_last() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        add_screenshot_at(dir, "a", &stamp_afternoon());
        add_screenshot_at(dir, "a", &stamp_later());
        add_screenshot_at(dir, "b", &stamp_later());
        let IntakeFile::Rows(rows) = read_rows(&path(dir)) else {
            panic!("rows");
        };
        assert_eq!(rows.screenshots.total, 2);
        assert_eq!(rows.screenshots.last, Some(stamp_later().at));
        assert_eq!(rows.obsidian.total, 0);
    }

    #[test]
    fn local_date_is_the_offset_day_not_utc() {
        let temp = tempfile::tempdir().unwrap();
        let stamp = ClockStamp::fixed(-6 * 3600, 2020, 1, 1, 20, 30, 0);
        ensure_at(temp.path(), &stamp);
        let file = read_file(temp.path());
        assert_eq!(file["audio"]["started"], "2020-01-01");
        assert_eq!(file["audio"]["started_at"], stamp.at);
    }

    fn segment_name(index: usize) -> String {
        format!("16{:02}{:02}_005", index / 60, index % 60)
    }

    fn record_segments(dir: &Path, range: std::ops::Range<usize>) {
        let frames = dir.join("frames");
        write_frames(&frames);
        for index in range {
            record_terminal_segment_at(
                dir,
                "20200101",
                &segment_name(index),
                &frames,
                &stamp_later(),
            );
        }
    }

    fn log_lines(dir: &Path, source: &str) -> Vec<String> {
        let text = fs::read_to_string(seen_log_path(dir, source)).unwrap();
        assert!(text.ends_with('\n'));
        text.lines().map(str::to_owned).collect()
    }

    /// The file a count rewrites stays the same size however many segments and
    /// screenshots come in, and every one counted earlier counts nothing again.
    #[test]
    fn older_keys_move_to_their_log_and_a_replay_still_counts_nothing() {
        let temp = tempfile::tempdir().unwrap();
        ensure_at(temp.path(), &stamp_afternoon());
        let count = SEEN_TAIL_LIMIT * 4 + 3;
        record_segments(temp.path(), 0..count);
        for index in 0..count {
            add_screenshot_at(temp.path(), &format!("shot-{index}"), &stamp_later());
        }
        let file = read_file(temp.path());
        assert_eq!(file["version"], FILE_VERSION);
        assert_eq!(file["terminal"]["seconds"], json!(count * 5));
        assert_eq!(file["screenshots"]["screenshots"], json!(count));
        assert_eq!(file["terminal"]["seen"].as_array().unwrap().len(), 3);
        assert_eq!(
            log_lines(temp.path(), "terminal").len(),
            SEEN_TAIL_LIMIT * 4
        );
        assert_eq!(
            log_lines(temp.path(), "screenshots").len(),
            SEEN_TAIL_LIMIT * 4
        );
        assert!(fs::metadata(path(temp.path())).unwrap().len() < 6_000);
        let before = fs::read(path(temp.path())).unwrap();

        record_segments(temp.path(), 0..count);
        for index in 0..count {
            add_screenshot_at(temp.path(), &format!("shot-{index}"), &stamp_later());
        }
        assert_eq!(fs::read(path(temp.path())).unwrap(), before);
    }

    /// A version 1 file with every key inline keeps its totals and counts none
    /// of its keys again.
    #[test]
    fn a_version_one_file_with_every_key_inline_counts_no_key_again() {
        let temp = tempfile::tempdir().unwrap();
        ensure_at(temp.path(), &stamp_afternoon());
        let mut file = read_file(temp.path());
        let old: Vec<String> = (0..100)
            .map(|index| format!("20200101/{}", segment_name(index)))
            .collect();
        file["version"] = json!(1);
        file["terminal"]["seconds"] = json!(500);
        file["terminal"]["seen"] = json!(old);
        fs::write(path(temp.path()), serde_json::to_vec_pretty(&file).unwrap()).unwrap();

        record_segments(temp.path(), 0..100);
        record_segments(temp.path(), 100..101);
        let file = read_file(temp.path());
        assert_eq!(file["version"], FILE_VERSION);
        assert_eq!(file["terminal"]["seconds"], 505);
        assert_eq!(
            file["terminal"]["seen"],
            json!([format!("20200101/{}", segment_name(100))])
        );
        record_segments(temp.path(), 0..101);
        assert_eq!(read_file(temp.path())["terminal"]["seconds"], 505);
    }

    /// Keys reach the log before the write that drops them from the file. When
    /// that write never lands, the next count is still once, and the log gains
    /// no second copy.
    #[test]
    fn a_write_that_never_lands_after_the_move_counts_the_next_segment_once() {
        let temp = tempfile::tempdir().unwrap();
        ensure_at(temp.path(), &stamp_afternoon());
        record_segments(temp.path(), 0..SEEN_TAIL_LIMIT);
        let unmoved = fs::read(path(temp.path())).unwrap();
        record_segments(temp.path(), SEEN_TAIL_LIMIT..SEEN_TAIL_LIMIT + 1);
        fs::write(path(temp.path()), &unmoved).unwrap();

        record_segments(temp.path(), SEEN_TAIL_LIMIT..SEEN_TAIL_LIMIT + 1);
        record_segments(temp.path(), 0..SEEN_TAIL_LIMIT + 1);
        let file = read_file(temp.path());
        assert_eq!(
            file["terminal"]["seconds"],
            json!((SEEN_TAIL_LIMIT + 1) * 5)
        );
        let lines = log_lines(temp.path(), "terminal");
        assert_eq!(lines.len(), SEEN_TAIL_LIMIT);
        assert_eq!(lines.iter().collect::<HashSet<_>>().len(), SEEN_TAIL_LIMIT);
    }

    /// An append cut off before its newline is not a key, and the next append
    /// replaces it.
    #[test]
    fn a_torn_last_log_line_is_not_a_key_and_the_next_append_replaces_it() {
        let temp = tempfile::tempdir().unwrap();
        ensure_at(temp.path(), &stamp_afternoon());
        for index in 0..=SEEN_TAIL_LIMIT {
            add_screenshot_at(temp.path(), &format!("shot-{index}"), &stamp_later());
        }
        let mut log = OpenOptions::new()
            .append(true)
            .open(seen_log_path(temp.path(), "screenshots"))
            .unwrap();
        std::io::Write::write_all(&mut log, b"shot-torn").unwrap();
        drop(log);

        add_screenshot_at(temp.path(), "shot-torn", &stamp_later());
        for index in 0..SEEN_TAIL_LIMIT * 2 {
            add_screenshot_at(temp.path(), &format!("extra-{index}"), &stamp_later());
        }
        let lines = log_lines(temp.path(), "screenshots");
        assert_eq!(lines.iter().filter(|line| *line == "shot-torn").count(), 1);
        assert!(
            !lines
                .iter()
                .any(|line| line.starts_with("shot-torn") && line != "shot-torn")
        );
        assert_eq!(lines.iter().collect::<HashSet<_>>().len(), lines.len());
        add_screenshot_at(temp.path(), "shot-torn", &stamp_later());
        assert_eq!(
            read_file(temp.path())["screenshots"]["screenshots"],
            json!(SEEN_TAIL_LIMIT * 3 + 2)
        );
    }

    /// A log that is gone or shorter than the file says holds keys that could
    /// count again, so its source counts nothing rather than counting twice.
    #[test]
    fn a_lost_or_shortened_log_counts_nothing_on_its_source() {
        for damage in ["lost", "shortened"] {
            let temp = tempfile::tempdir().unwrap();
            ensure_at(temp.path(), &stamp_afternoon());
            record_segments(temp.path(), 0..SEEN_TAIL_LIMIT + 1);
            let log = seen_log_path(temp.path(), "terminal");
            if damage == "lost" {
                fs::remove_file(&log).unwrap();
            } else {
                let bytes = fs::read(&log).unwrap();
                fs::write(&log, &bytes[..bytes.len() / 2]).unwrap();
            }
            let before = fs::read(path(temp.path())).unwrap();
            record_segments(temp.path(), 0..1);
            record_segments(temp.path(), 100..101);
            assert_eq!(fs::read(path(temp.path())).unwrap(), before, "{damage}");
            add_screenshot_at(temp.path(), "other-source", &stamp_later());
            assert_eq!(
                read_file(temp.path())["screenshots"]["screenshots"],
                1,
                "{damage}"
            );
        }
    }

    /// A line holds one key, including an empty key or one with a line break.
    #[test]
    fn a_key_with_a_line_break_or_an_empty_key_survives_its_log() {
        let temp = tempfile::tempdir().unwrap();
        ensure_at(temp.path(), &stamp_afternoon());
        let odd = ["", "line\nbreak", "back\\slash", "cr\rkey", "\\n"];
        for id in odd {
            add_screenshot_at(temp.path(), id, &stamp_later());
        }
        for index in 0..SEEN_TAIL_LIMIT {
            add_screenshot_at(temp.path(), &format!("shot-{index}"), &stamp_later());
        }
        assert!(seen_log_path(temp.path(), "screenshots").exists());
        for id in odd {
            add_screenshot_at(temp.path(), id, &stamp_later());
        }
        assert_eq!(
            read_file(temp.path())["screenshots"]["screenshots"],
            json!(SEEN_TAIL_LIMIT + odd.len())
        );
    }

    #[test]
    fn a_file_of_an_unknown_version_or_whose_total_is_not_whole_is_left_alone() {
        let temp = tempfile::tempdir().unwrap();
        let file_path = path(temp.path());
        fs::create_dir_all(temp.path()).unwrap();
        let bad_version = br#"{"version":3,"audio":{"seconds":1,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null}}"#;
        fs::write(&file_path, bad_version).unwrap();
        add_seconds_at(temp.path(), "audio", 5, &stamp_afternoon());
        assert_eq!(fs::read(&file_path).unwrap(), bad_version);
        let bad_total = br#"{"version":1,"audio":{"seconds":1.5,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null}}"#;
        fs::write(&file_path, bad_total).unwrap();
        add_seconds_at(temp.path(), "audio", 5, &stamp_afternoon());
        assert_eq!(fs::read(&file_path).unwrap(), bad_total);
    }

    #[test]
    fn carry_is_once_per_root_and_a_missing_file_is_not_marked() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        ensure_at(&state, &stamp_afternoon());
        add_seconds_at(&state, "terminal", 3, &stamp_afternoon());
        let missing = temp.path().join("missing-tmux");
        fs::create_dir_all(&missing).unwrap();
        carry_tmux_roots_at(&state, std::slice::from_ref(&missing), &stamp_later());
        let unchanged = fs::read(path(&state)).unwrap();
        let file = read_file(&state);
        assert_eq!(file["terminal"]["seconds"], 3);
        assert_eq!(file["carried"], json!([]));

        let unreadable = temp.path().join("bad-tmux");
        fs::create_dir_all(&unreadable).unwrap();
        fs::write(unreadable.join(FILENAME), b"{").unwrap();
        carry_tmux_roots_at(&state, std::slice::from_ref(&unreadable), &stamp_later());
        assert_eq!(fs::read(path(&state)).unwrap(), unchanged);

        let first = temp.path().join("tmux-a");
        let second = temp.path().join("tmux-b");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(first.join(FILENAME), br#"{"version":1,"terminal":{"seconds":5,"started":"2019-12-01","started_at":"2019-12-01T00:00:00-06:00","last":"2019-12-02T00:00:00-06:00","seen":["20191202/120000_005"]}}"#).unwrap();
        fs::write(second.join(FILENAME), br#"{"version":1,"terminal":{"seconds":7,"started":"2020-02-01","started_at":"2020-02-01T00:00:00-06:00","last":null,"seen":["20200201/120000_007"]}}"#).unwrap();
        carry_tmux_roots_at(&state, &[first.clone(), second.clone()], &stamp_later());
        let file = read_file(&state);
        assert_eq!(file["terminal"]["seconds"], 15);
        assert_eq!(file["terminal"]["started"], "2019-12-01");
        assert_eq!(file["terminal"]["started_at"], stamp_afternoon().at);
        assert_eq!(
            file["terminal"]["seen"],
            json!(["20191202/120000_005", "20200201/120000_007"])
        );
        assert_eq!(file["carried"].as_array().unwrap().len(), 2);
        fs::write(first.join(FILENAME), br#"{"version":1,"terminal":{"seconds":50,"started":"2019-12-01","started_at":"2019-12-01T00:00:00-06:00","last":null,"seen":[]}}"#).unwrap();
        carry_tmux_roots_at(&state, &[first, second, missing], &stamp_later());
        assert_eq!(read_file(&state)["terminal"]["seconds"], 15);
    }

    #[test]
    fn opening_scan_notes_are_not_counted_and_a_later_note_is() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join("one.md"), "one").unwrap();
        fs::write(vault.join("two.md"), "two").unwrap();
        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        attach_vault(&mut engine, state.clone());
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let file = read_file(&state);
        assert_eq!(file["obsidian"]["notes"], 0);
        assert_eq!(file["obsidian"]["baselined"], true);
        assert_eq!(file["obsidian"]["paths"].as_array().unwrap().len(), 2);
        assert!(engine.status(false, Some(true)).first_sync.is_some());
        fs::write(vault.join("three.md"), "three").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let file = read_file(&state);
        assert_eq!(file["obsidian"]["notes"], 1);
        assert!(file["obsidian"]["last"].is_string());
        assert_eq!(file["obsidian"]["paths"].as_array().unwrap().len(), 3);
        assert!(engine.status(false, Some(true)).first_sync.is_some());
    }

    #[test]
    fn an_empty_vaults_first_note_counts_and_a_baseline_rename_does_not() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        attach_vault(&mut engine, state.clone());
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        assert_eq!(read_file(&state)["obsidian"]["baselined"], true);
        fs::write(vault.join("first.md"), "first").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);

        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join("old.md"), "same").unwrap();
        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        attach_vault(&mut engine, state.clone());
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        fs::rename(vault.join("old.md"), vault.join("new.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let file = read_file(&state);
        assert_eq!(file["obsidian"]["notes"], 0);
        assert!(file["obsidian"]["last"].is_null());
        let paths = file["obsidian"]["paths"].as_array().unwrap();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0], path_digest("new.md"));
    }

    fn started_engine(temp: &Path) -> (PathBuf, PathBuf, PathBuf, solstone_vault::Engine) {
        let state = temp.join("state");
        let root = temp.join("engine");
        let vault = temp.join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        (state, root, vault, engine)
    }

    #[test]
    fn an_edit_to_a_recorded_note_adds_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let (state, _, vault, mut engine) = started_engine(temp.path());
        fs::write(vault.join("one.md"), "one").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let before = read_file(&state);
        assert_eq!(before["obsidian"]["notes"], 0);
        assert!(before["obsidian"]["last"].is_null());
        fs::write(vault.join("one.md"), "one changed").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let after = read_file(&state);
        assert_eq!(after["obsidian"]["notes"], 0);
        assert!(after["obsidian"]["last"].is_null());
        assert_eq!(after["audio"]["seconds"], before["audio"]["seconds"]);
    }

    #[test]
    fn a_note_whose_save_never_landed_is_counted_once_on_reopen() {
        let temp = tempfile::tempdir().unwrap();
        let (state, root, vault, mut engine) = started_engine(temp.path());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let mut file = read_file(&state);
        file["audio"]["seconds"] = json!(99);
        fs::write(path(&state), serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        let before = fs::read(path(&state)).unwrap();
        fs::set_permissions(&state, fs::Permissions::from_mode(0o555)).unwrap();
        fs::write(vault.join("new.md"), "new").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let during = fs::read(path(&state)).unwrap();
        fs::set_permissions(&state, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(during, before);
        assert_eq!(engine.intakes().len(), 1);
        drop(engine);

        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        attach_vault(&mut engine, state.clone());
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        assert_eq!(read_file(&state)["audio"]["seconds"], 99);
        assert!(engine.intakes().is_empty());
        drop(engine);

        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        attach_vault(&mut engine, state.clone());
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        assert_eq!(read_file(&state)["audio"]["seconds"], 99);
    }

    #[test]
    fn a_landed_save_whose_acknowledgement_did_not_stays_at_one() {
        let temp = tempfile::tempdir().unwrap();
        let (state, root, vault, mut engine) = started_engine(temp.path());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let blocked = {
            let json = fs::read_dir(root.join("tables"))
                .unwrap()
                .find_map(|entry| {
                    let path = entry.unwrap().path();
                    (path.extension().is_some_and(|ext| ext == "json")).then_some(path)
                })
                .unwrap();
            json.with_file_name(format!(
                ".{}.tmp",
                json.file_name().unwrap().to_string_lossy()
            ))
        };
        let hooked = state.clone();
        let block_in_hook = blocked.clone();
        engine.set_intake_hook(Arc::new(move |intakes| {
            let kept = keep_notes(&hooked, None, intakes, &ClockStamp::now());
            let _ = fs::create_dir(&block_in_hook);
            kept
        }));
        fs::write(vault.join("new.md"), "new").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        assert_eq!(engine.intakes().len(), 1);
        let _ = fs::remove_dir_all(&blocked);
        drop(engine);

        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        attach_vault(&mut engine, state.clone());
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        drop(engine);
        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        attach_vault(&mut engine, state.clone());
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
    }

    #[test]
    fn removing_a_note_adds_nothing_and_a_later_note_at_that_path_can_count() {
        let temp = tempfile::tempdir().unwrap();
        let (state, _, vault, mut engine) = started_engine(temp.path());
        fs::write(vault.join("old.md"), "old").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        fs::remove_file(vault.join("old.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        assert!(read_file(&state)["obsidian"]["last"].is_null());
        fs::write(vault.join("old.md"), "old again").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
    }

    #[test]
    fn a_counted_note_removed_inside_the_window_lets_the_same_path_count_again() {
        let temp = tempfile::tempdir().unwrap();
        let (state, _, vault, mut engine) = started_engine(temp.path());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        fs::write(vault.join("counted.md"), "counted").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        let last = read_file(&state)["obsidian"]["last"].clone();
        fs::remove_file(vault.join("counted.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let held = read_file(&state);
        assert_eq!(held["obsidian"]["notes"], 1);
        assert_eq!(held["obsidian"]["last"], last);
        fs::write(vault.join("counted.md"), "counted again").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 2);
    }

    #[test]
    fn a_stopped_first_walk_records_every_note_and_counts_none() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        for index in 0..300 {
            fs::write(vault.join(format!("n{index:04}.md")), "n").unwrap();
        }
        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(true))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        let partial = read_file(&state)["obsidian"]["paths"]
            .as_array()
            .unwrap()
            .len();
        assert!((256..300).contains(&partial), "{partial}");
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        assert_eq!(
            read_file(&state)["obsidian"]["paths"]
                .as_array()
                .unwrap()
                .len(),
            300
        );
        fs::write(vault.join("after.md"), "after").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
    }

    #[test]
    fn a_note_written_while_the_first_walk_is_open_counts_and_an_edit_does_not() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        for index in 0..300 {
            fs::write(vault.join(format!("n{index:04}.md")), "n").unwrap();
        }
        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(true))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        fs::write(vault.join("during.md"), "during").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert_eq!(counted["obsidian"]["paths"].as_array().unwrap().len(), 301);
        let last = counted["obsidian"]["last"].clone();
        assert!(last.is_string());
        fs::write(vault.join("during.md"), "during changed").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 1);
        assert_eq!(edited["obsidian"]["last"], last);
    }

    #[test]
    fn a_version_one_file_with_no_cursor_counts_once_and_keeps_audio() {
        let temp = tempfile::tempdir().unwrap();
        let (state, _, vault, mut engine) = started_engine(temp.path());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let body = br#"{"version":1,"audio":{"seconds":99,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null},"screen":{"seconds":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null},"terminal":{"seconds":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null,"seen":[]},"browsers":{"pages":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null,"tabs":{}},"obsidian":{"notes":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null,"paths":[],"baselined":true},"carried":[]}"#;
        fs::write(path(&state), body).unwrap();
        fs::write(vault.join("one.md"), "one").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let file = read_file(&state);
        assert_eq!(file["obsidian"]["notes"], 1);
        assert!(file["obsidian"]["intake"].is_u64());
        assert_eq!(file["audio"]["seconds"], 99);
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        assert_eq!(read_file(&state)["audio"]["seconds"], 99);
    }

    #[test]
    fn a_version_one_file_with_a_bad_cursor_is_left_unchanged() {
        let temp = tempfile::tempdir().unwrap();
        let (state, _, vault, mut engine) = started_engine(temp.path());
        fs::create_dir_all(&state).unwrap();
        let body = br#"{"version":1,"audio":{"seconds":99,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null},"screen":{"seconds":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null},"terminal":{"seconds":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null,"seen":[]},"browsers":{"pages":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null,"tabs":{}},"obsidian":{"notes":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null,"paths":[],"baselined":false,"intake":"no"},"carried":[]}"#;
        fs::write(path(&state), body).unwrap();
        fs::write(vault.join("one.md"), "one").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(fs::read(path(&state)).unwrap(), body);
        assert_eq!(engine.intakes().len(), 1);
        assert_eq!(read_file(&state)["audio"]["seconds"], 99);
    }

    #[test]
    fn an_id_of_zero_counts_once_and_does_not_move_the_cursor() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let stamp = stamp_afternoon();
        let intake = solstone_vault::Intake {
            id: 0,
            path: "a.md".to_owned(),
            previous_path: None,
            replaced: Vec::new(),
            first_sight: true,
            removed: false,
            inventory: false,
            at_ms: 0,
        };
        assert!(keep_notes(&state, Some(&[]), &[], &stamp));
        assert!(keep_notes(
            &state,
            None,
            std::slice::from_ref(&intake),
            &stamp
        ));
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        assert_eq!(read_file(&state)["obsidian"]["intake"], 0);
        assert!(keep_notes(&state, None, &[intake], &stamp));
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        assert_eq!(read_file(&state)["obsidian"]["intake"], 0);
    }

    fn intake_of(
        id: u64,
        path: &str,
        replaced: Vec<String>,
        first_sight: bool,
        removed: bool,
        inventory: bool,
    ) -> solstone_vault::Intake {
        solstone_vault::Intake {
            id,
            path: path.to_owned(),
            previous_path: None,
            replaced,
            first_sight,
            removed,
            inventory,
            at_ms: 0,
        }
    }

    #[test]
    fn an_id_of_zero_that_is_inventory_records_the_path_and_does_not_count() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let stamp = stamp_afternoon();
        assert!(keep_notes(&state, Some(&[]), &[], &stamp));
        pin_audio(&state);
        let recorded = intake_of(0, "a.md", Vec::new(), true, false, true);
        assert!(keep_notes(
            &state,
            None,
            std::slice::from_ref(&recorded),
            &stamp
        ));
        let file = read_file(&state);
        assert_eq!(file["obsidian"]["notes"], 0);
        assert_eq!(file["obsidian"]["intake"], 0);
        assert!(file["obsidian"]["last"].is_null());
        assert!(path_set(&file).contains(&path_digest("a.md")));
        assert_eq!(file["audio"]["seconds"], 99);
        assert!(keep_notes(&state, None, &[recorded], &stamp));
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        let again = intake_of(1, "a.md", Vec::new(), true, false, false);
        assert!(keep_notes(&state, None, &[again], &stamp));
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        let next = intake_of(2, "b.md", Vec::new(), true, false, false);
        assert!(keep_notes(&state, None, &[next], &stamp));
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert_eq!(counted["obsidian"]["intake"], 2);
        assert_eq!(counted["audio"]["seconds"], 99);
    }

    #[test]
    fn an_id_of_zero_that_is_a_removal_drops_the_hash_and_does_not_count() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let stamp = stamp_afternoon();
        assert!(keep_notes(&state, Some(&[]), &[], &stamp));
        pin_audio(&state);
        let recorded = intake_of(0, "a.md", Vec::new(), true, false, true);
        assert!(keep_notes(&state, None, &[recorded], &stamp));
        let removal = intake_of(0, "a.md", Vec::new(), false, true, false);
        assert!(keep_notes(
            &state,
            None,
            std::slice::from_ref(&removal),
            &stamp
        ));
        let dropped = read_file(&state);
        assert_eq!(dropped["obsidian"]["notes"], 0);
        assert_eq!(dropped["obsidian"]["intake"], 0);
        assert!(dropped["obsidian"]["last"].is_null());
        assert!(!path_set(&dropped).contains(&path_digest("a.md")));
        assert_eq!(dropped["audio"]["seconds"], 99);
        assert!(keep_notes(&state, None, &[removal], &stamp));
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        let again = intake_of(1, "a.md", Vec::new(), true, false, false);
        assert!(keep_notes(&state, None, &[again], &stamp));
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert_eq!(counted["obsidian"]["intake"], 1);
        assert_eq!(counted["audio"]["seconds"], 99);
    }

    #[test]
    fn a_place_and_a_removal_in_one_batch_keep_the_count_and_drop_the_hash() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let stamp = stamp_afternoon();
        assert!(keep_notes(&state, Some(&[]), &[], &stamp));
        pin_audio(&state);
        let place = intake_of(1, "a.md", Vec::new(), true, false, false);
        let removal = intake_of(2, "a.md", Vec::new(), false, true, false);
        assert!(keep_notes(&state, None, &[place, removal], &stamp));
        let held = read_file(&state);
        assert_eq!(held["obsidian"]["notes"], 1);
        assert!(held["obsidian"]["last"].is_string());
        assert!(!path_set(&held).contains(&path_digest("a.md")));
        assert_eq!(held["audio"]["seconds"], 99);
        let later = intake_of(3, "a.md", Vec::new(), true, false, false);
        assert!(keep_notes(&state, None, &[later], &stamp));
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 2);
        assert_eq!(counted["audio"]["seconds"], 99);
    }

    #[test]
    fn a_collapsed_first_sight_moves_the_replaced_hash_and_does_not_count() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let stamp = stamp_afternoon();
        assert!(keep_notes(&state, Some(&[]), &[], &stamp));
        pin_audio(&state);
        let recorded = intake_of(0, "a.md", Vec::new(), true, false, true);
        assert!(keep_notes(&state, None, &[recorded], &stamp));
        let collapsed = intake_of(1, "d.md", vec!["a.md".to_owned()], true, false, false);
        assert!(keep_notes(&state, None, &[collapsed], &stamp));
        let moved = read_file(&state);
        assert_eq!(moved["obsidian"]["notes"], 0);
        assert!(moved["obsidian"]["last"].is_null());
        assert_eq!(moved["audio"]["seconds"], 99);
        let paths = path_set(&moved);
        assert!(!paths.contains(&path_digest("a.md")));
        assert!(paths.contains(&path_digest("d.md")));
    }

    #[test]
    fn re_pair_removes_the_paired_journal_file_and_not_the_counter() {
        let temp = tempfile::tempdir().unwrap();
        ensure_at(temp.path(), &stamp_afternoon());
        let counter = fs::read(path(temp.path())).unwrap();
        fs::write(
            crate::sync_health::paired_journal_path(temp.path()),
            b"{\"version\":1}",
        )
        .unwrap();
        crate::sync_health::forget_paired_journal(temp.path());
        assert!(!crate::sync_health::paired_journal_path(temp.path()).exists());
        assert_eq!(fs::read(path(temp.path())).unwrap(), counter);
    }

    #[test]
    fn about_and_the_support_report_do_not_carry_a_counter() {
        let about = crate::about::AboutBlock::unknown(crate::about::HostFacts {
            os: "ubuntu".into(),
            os_version: "24.04".into(),
            arch: "x86_64".into(),
        });
        let url = crate::support::report_url("recording", &about);
        assert!(!url.contains("source-intake"));
        assert!(!url.contains("started_at"));
        assert!(!url.contains("seconds="));
        let rendered = format!("{about:?}");
        assert!(!rendered.contains("source-intake"));
    }

    fn table_value(root: &Path) -> Value {
        let path = fs::read_dir(root.join("tables"))
            .unwrap()
            .find_map(|entry| {
                let path = entry.unwrap().path();
                path.extension()
                    .is_some_and(|ext| ext == "json")
                    .then_some(path)
            })
            .unwrap();
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    fn pin_audio(state: &Path) {
        let mut file = read_file(state);
        file["audio"]["seconds"] = json!(99);
        fs::write(path(state), serde_json::to_vec_pretty(&file).unwrap()).unwrap();
    }

    #[test]
    fn a_counted_note_renamed_inside_the_window_does_not_count_again() {
        let temp = tempfile::tempdir().unwrap();
        let (state, _, vault, mut engine) = started_engine(temp.path());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        pin_audio(&state);
        fs::write(vault.join("a.md"), "a").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        let last = counted["obsidian"]["last"].clone();
        fs::rename(vault.join("a.md"), vault.join("b.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let renamed = read_file(&state);
        assert_eq!(renamed["obsidian"]["notes"], 1);
        assert_eq!(renamed["obsidian"]["last"], last);
        assert_eq!(renamed["audio"]["seconds"], 99);
        let paths = renamed["obsidian"]["paths"].as_array().unwrap();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0], path_digest("b.md"));
    }

    #[test]
    fn a_renamed_note_removed_while_its_old_path_is_occupied_keeps_both_counts() {
        let temp = tempfile::tempdir().unwrap();
        let (state, root, vault, mut engine) = started_engine(temp.path());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        pin_audio(&state);
        fs::write(vault.join("live.md"), "live").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        fs::rename(vault.join("live.md"), vault.join("moved.md")).unwrap();
        fs::write(vault.join("live.md"), "fresh").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let both = read_file(&state);
        assert_eq!(both["obsidian"]["notes"], 2);
        let last = both["obsidian"]["last"].clone();
        fs::remove_file(vault.join("moved.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let held = read_file(&state);
        assert_eq!(held["obsidian"]["notes"], 2);
        assert_eq!(held["obsidian"]["last"], last);
        assert_eq!(held["audio"]["seconds"], 99);
        let held_paths = held["obsidian"]["paths"].as_array().unwrap();
        let live = json!(path_digest("live.md"));
        let moved = json!(path_digest("moved.md"));
        assert!(held_paths.iter().any(|path| path == &live));
        assert!(!held_paths.iter().any(|path| path == &moved));
        let log = fs::read_to_string(root.join("pending.log")).unwrap_or_default();
        assert!(
            !log.lines().any(|line| {
                line.contains("\"path\":\"live.md\"") && line.contains("\"change\":\"removed\"")
            }),
            "{log}"
        );
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 2);
        fs::write(vault.join("moved.md"), "again").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let added = read_file(&state);
        assert_eq!(added["obsidian"]["notes"], 3);
        assert_ne!(added["obsidian"]["last"], last);
        assert_eq!(added["audio"]["seconds"], 99);
    }

    #[test]
    fn a_missing_path_leaves_the_open_listing_and_a_later_note_there_counts() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        for index in 0..520 {
            fs::write(
                vault.join(format!("n{index:04}.md")),
                format!("n{index:04}"),
            )
            .unwrap();
        }
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        let cancel = std::sync::atomic::AtomicBool::new(true);
        engine.scan(&cancel).unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        pin_audio(&state);
        fs::remove_file(vault.join("n0000.md")).unwrap();
        engine.scan(&cancel).unwrap();
        let open = table_value(&root);
        assert_eq!(open["first_list_open"], true);
        let listed = open["listing_paths"].as_array().unwrap();
        assert!(!listed.iter().any(|path| path == "n0000.md"));
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        // The delete is held once this scan reaches it, and the next one
        // confirms it. The note the listing recorded still adds nothing.
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        fs::write(vault.join("n0000.md"), "new").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        let last = counted["obsidian"]["last"].clone();
        assert!(last.is_string());
        assert_eq!(counted["audio"]["seconds"], 99);
        fs::write(vault.join("n0000.md"), "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 1);
        assert_eq!(edited["obsidian"]["last"], last);
        assert_eq!(edited["audio"]["seconds"], 99);
    }

    #[test]
    fn an_unread_directory_is_recorded_when_a_later_walk_can_see_it() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join("seen.md"), "seen").unwrap();
        let locked = vault.join("locked");
        fs::create_dir(&locked).unwrap();
        for index in 0..300 {
            fs::write(locked.join(format!("n{index:04}.md")), "n").unwrap();
        }
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        let first = engine.scan(&std::sync::atomic::AtomicBool::new(false));
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        first.unwrap();
        pin_audio(&state);
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        let partial = table_value(&root);
        assert_eq!(partial["first_list_open"], true);
        assert!(partial["listing_paths"].is_null());
        drop(engine);

        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        attach_vault(&mut engine, state.clone());
        let reloaded = table_value(&root);
        assert!(reloaded["listing_paths"].is_null());
        assert_eq!(reloaded["first_list_open"], true);
        engine
            .scan(&std::sync::atomic::AtomicBool::new(true))
            .unwrap();
        let snapped = table_value(&root);
        assert_eq!(snapped["first_list_open"], true);
        let listed = snapped["listing_paths"].as_array().unwrap();
        assert_eq!(listed.len(), 301);
        assert!(listed.iter().any(|path| path == "locked/n0000.md"));
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        fs::write(vault.join("during.md"), "during").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert_eq!(counted["audio"]["seconds"], 99);
        assert_eq!(counted["obsidian"]["paths"].as_array().unwrap().len(), 302);
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        assert_eq!(read_file(&state)["audio"]["seconds"], 99);
    }

    #[test]
    fn a_too_large_note_is_recorded_when_it_becomes_readable() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join("small.md"), "small").unwrap();
        fs::write(
            vault.join("big.md"),
            vec![b'x'; solstone_vault::MAX_NOTE_BYTES + 1],
        )
        .unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        pin_audio(&state);
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        let listed = table_value(&root);
        assert_eq!(listed["first_list_open"], false);
        let paths = listed["listing_paths"].as_array().unwrap();
        assert!(paths.iter().any(|path| path == "big.md"));
        assert!(!paths.iter().any(|path| path == "small.md"));
        fs::write(vault.join("big.md"), "hello").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let readable = read_file(&state);
        assert_eq!(readable["obsidian"]["notes"], 0);
        assert!(readable["obsidian"]["last"].is_null());
        assert_eq!(readable["audio"]["seconds"], 99);
        fs::write(vault.join("big.md"), "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 0);
        assert!(edited["obsidian"]["last"].is_null());
        assert_eq!(edited["audio"]["seconds"], 99);
        fs::remove_file(vault.join("big.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        fs::write(vault.join("big.md"), "fresh").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert!(counted["obsidian"]["last"].is_string());
        assert_eq!(counted["audio"]["seconds"], 99);
    }

    #[test]
    fn a_too_large_note_that_disappears_does_not_block_a_new_note() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(
            vault.join("big.md"),
            vec![b'x'; solstone_vault::MAX_NOTE_BYTES + 1],
        )
        .unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        pin_audio(&state);
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        fs::remove_file(vault.join("big.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let held = table_value(&root);
        assert!(
            held["listing_paths"]
                .as_array()
                .unwrap()
                .iter()
                .any(|path| path == "big.md")
        );
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert!(table_value(&root)["listing_paths"].is_null());
        fs::write(vault.join("big.md"), "fresh").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert_eq!(counted["audio"]["seconds"], 99);
    }

    #[test]
    fn a_too_large_note_missing_for_one_walk_does_not_count_when_it_returns() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(
            vault.join("big.md"),
            vec![b'x'; solstone_vault::MAX_NOTE_BYTES + 1],
        )
        .unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        pin_audio(&state);
        fs::remove_file(vault.join("big.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        fs::write(vault.join("big.md"), "back").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let back = read_file(&state);
        assert_eq!(back["obsidian"]["notes"], 0);
        assert!(back["obsidian"]["last"].is_null());
        assert_eq!(back["audio"]["seconds"], 99);
        fs::write(vault.join("big.md"), "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 0);
        assert!(edited["obsidian"]["last"].is_null());
        assert_eq!(edited["audio"]["seconds"], 99);
    }

    #[test]
    fn an_unreadable_note_is_recorded_when_it_can_be_read() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join("plain.md"), "plain").unwrap();
        let secret = vault.join("secret.md");
        fs::write(&secret, "secret").unwrap();
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        let first = engine.scan(&std::sync::atomic::AtomicBool::new(false));
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o644)).unwrap();
        first.unwrap();
        pin_audio(&state);
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        let listed = table_value(&root);
        assert_eq!(listed["first_list_open"], false);
        assert!(
            listed["listing_paths"]
                .as_array()
                .unwrap()
                .iter()
                .any(|path| path == "secret.md")
        );
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let readable = read_file(&state);
        assert_eq!(readable["obsidian"]["notes"], 0);
        assert!(readable["obsidian"]["last"].is_null());
        assert_eq!(readable["audio"]["seconds"], 99);
        fs::write(&secret, "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 0);
        assert!(edited["obsidian"]["last"].is_null());
        assert_eq!(edited["audio"]["seconds"], 99);
    }

    #[test]
    fn an_unread_directory_after_the_set_is_stored_does_not_count() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        for index in 0..300 {
            fs::write(
                vault.join(format!("a{index:04}.md")),
                format!("a{index:04}"),
            )
            .unwrap();
        }
        let kept = vault.join("kept");
        fs::create_dir(&kept).unwrap();
        fs::write(kept.join("secret.md"), "secret").unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(true))
            .unwrap();
        pin_audio(&state);
        let open = table_value(&root);
        assert_eq!(open["first_list_open"], true);
        assert!(
            open["listing_paths"]
                .as_array()
                .unwrap()
                .iter()
                .any(|path| path == "kept/secret.md")
        );
        fs::set_permissions(&kept, fs::Permissions::from_mode(0o000)).unwrap();
        let locked = engine.scan(&std::sync::atomic::AtomicBool::new(false));
        fs::set_permissions(&kept, fs::Permissions::from_mode(0o755)).unwrap();
        locked.unwrap();
        let still = table_value(&root);
        assert_eq!(still["first_list_open"], true);
        assert!(
            still["listing_paths"]
                .as_array()
                .unwrap()
                .iter()
                .any(|path| path == "kept/secret.md")
        );
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let recorded = read_file(&state);
        assert_eq!(recorded["obsidian"]["notes"], 0);
        assert!(recorded["obsidian"]["last"].is_null());
        assert_eq!(recorded["audio"]["seconds"], 99);
        fs::write(kept.join("secret.md"), "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 0);
        assert!(edited["obsidian"]["last"].is_null());
        assert_eq!(edited["audio"]["seconds"], 99);
    }

    #[test]
    fn a_finished_listing_reloads_and_a_later_note_counts() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join("one.md"), "one").unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        pin_audio(&state);
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        let finished = table_value(&root);
        assert_eq!(finished["first_sync_started"], true);
        assert_eq!(finished["first_list_open"], false);
        assert!(finished["listing_paths"].is_null());
        drop(engine);

        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        attach_vault(&mut engine, state.clone());
        let reloaded = table_value(&temp.path().join("engine"));
        assert_eq!(reloaded["first_sync_started"], true);
        assert_eq!(reloaded["first_list_open"], false);
        fs::write(vault.join("two.md"), "two").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert!(counted["obsidian"]["last"].is_string());
        assert_eq!(counted["audio"]["seconds"], 99);
        fs::write(vault.join("one.md"), "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 1);
        assert_eq!(edited["obsidian"]["last"], counted["obsidian"]["last"]);
        assert_eq!(edited["audio"]["seconds"], 99);
    }

    #[test]
    fn an_unread_directory_after_the_listing_finished_does_not_reopen_it() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        fs::write(vault.join("one.md"), "one").unwrap();
        let kept = vault.join("kept");
        fs::create_dir(&kept).unwrap();
        fs::write(kept.join("old.md"), "old").unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        pin_audio(&state);
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        fs::set_permissions(&kept, fs::Permissions::from_mode(0o000)).unwrap();
        fs::write(vault.join("two.md"), "two").unwrap();
        let locked = engine.scan(&std::sync::atomic::AtomicBool::new(false));
        fs::set_permissions(&kept, fs::Permissions::from_mode(0o755)).unwrap();
        locked.unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert!(counted["obsidian"]["last"].is_string());
        assert_eq!(counted["audio"]["seconds"], 99);
        assert_eq!(table_value(&root)["first_list_open"], false);
    }

    #[test]
    fn a_not_yet_read_note_renamed_before_resume_does_not_count() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        for index in 0..300 {
            fs::write(
                vault.join(format!("n{index:04}.md")),
                format!("n{index:04}"),
            )
            .unwrap();
        }
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(true))
            .unwrap();
        pin_audio(&state);
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        fs::rename(vault.join("n0299.md"), vault.join("moved.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let renamed = read_file(&state);
        assert_eq!(renamed["obsidian"]["notes"], 0);
        assert!(renamed["obsidian"]["last"].is_null());
        assert_eq!(renamed["audio"]["seconds"], 99);
        fs::write(vault.join("moved.md"), "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 0);
        assert!(edited["obsidian"]["last"].is_null());
        assert_eq!(edited["audio"]["seconds"], 99);
    }

    #[test]
    fn an_empty_vault_records_nothing_and_a_later_note_counts() {
        let temp = tempfile::tempdir().unwrap();
        let (state, root, vault, mut engine) = started_engine(temp.path());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        pin_audio(&state);
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        assert!(read_file(&state)["obsidian"]["last"].is_null());
        let finished = table_value(&root);
        assert_eq!(finished["first_sync_started"], true);
        assert_eq!(finished["first_list_open"], false);
        assert!(finished["listing_paths"].is_null());
        fs::write(vault.join("one.md"), "one").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert!(counted["obsidian"]["last"].is_string());
        assert_eq!(counted["audio"]["seconds"], 99);
        fs::write(vault.join("one.md"), "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 1);
        assert_eq!(edited["obsidian"]["last"], counted["obsidian"]["last"]);
        assert_eq!(edited["audio"]["seconds"], 99);
    }

    #[test]
    fn an_existing_notes_total_survives_an_edit_a_new_note_and_a_rename() {
        let temp = tempfile::tempdir().unwrap();
        let (state, _, vault, mut engine) = started_engine(temp.path());
        fs::write(vault.join("one.md"), "one").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let mut file = read_file(&state);
        file["obsidian"]["notes"] = json!(4);
        file["obsidian"]["last"] = Value::Null;
        file["obsidian"]["started"] = json!("2019-05-05");
        file["audio"]["seconds"] = json!(99);
        file["audio"]["started"] = json!("2019-05-05");
        file["browsers"]["tabs"] = json!({"inst": {"c1": "https://example/"}});
        file["carried"] = json!(["root-a"]);
        file["obsidian"].as_object_mut().unwrap().remove("intake");
        fs::write(path(&state), serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        fs::write(vault.join("one.md"), "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 4);
        assert!(edited["obsidian"]["last"].is_null());
        assert_eq!(edited["obsidian"]["started"], "2019-05-05");
        assert_eq!(edited["audio"]["seconds"], 99);
        assert_eq!(edited["audio"]["started"], "2019-05-05");
        assert_eq!(edited["browsers"]["tabs"]["inst"]["c1"], "https://example/");
        assert_eq!(edited["carried"], json!(["root-a"]));
        fs::write(vault.join("two.md"), "two").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 5);
        assert!(counted["obsidian"]["last"].is_string());
        assert_eq!(counted["audio"]["seconds"], 99);
        assert_eq!(counted["audio"]["started"], "2019-05-05");
        assert_eq!(counted["carried"], json!(["root-a"]));
        let last = counted["obsidian"]["last"].clone();
        fs::rename(vault.join("one.md"), vault.join("moved.md")).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let renamed = read_file(&state);
        assert_eq!(renamed["obsidian"]["notes"], 5);
        assert_eq!(renamed["obsidian"]["last"], last);
        assert_eq!(renamed["audio"]["seconds"], 99);
        assert_eq!(renamed["audio"]["started"], "2019-05-05");
        assert_eq!(
            renamed["browsers"]["tabs"]["inst"]["c1"],
            "https://example/"
        );
        assert_eq!(renamed["carried"], json!(["root-a"]));
        let paths = path_set(&renamed);
        assert!(!paths.contains(&path_digest("one.md")));
        assert!(paths.contains(&path_digest("moved.md")));
    }

    #[test]
    fn an_unacked_id_of_zero_counts_and_the_next_note_counts_once() {
        let temp = tempfile::tempdir().unwrap();
        let (state, root, vault, mut engine) = started_engine(temp.path());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        pin_audio(&state);
        drop(engine);
        let table_path = fs::read_dir(root.join("tables"))
            .unwrap()
            .find_map(|entry| {
                let path = entry.unwrap().path();
                path.extension()
                    .is_some_and(|ext| ext == "json")
                    .then_some(path)
            })
            .unwrap();
        let mut table = table_value(&root);
        table["next_intake_id"] = json!(1);
        table["intakes"] = json!([{
            "id": 0,
            "path": "zero.md",
            "previous_path": null,
            "replaced": [],
            "first_sight": true,
            "removed": false,
            "inventory": false,
            "at_ms": 0
        }]);
        fs::write(&table_path, serde_json::to_vec(&table).unwrap()).unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        attach_vault(&mut engine, state.clone());
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        assert_eq!(read_file(&state)["obsidian"]["intake"], 0);
        assert!(engine.intakes().is_empty());
        fs::write(vault.join("one.md"), "one").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 2);
        assert!(counted["obsidian"]["last"].is_string());
        assert_eq!(counted["audio"]["seconds"], 99);
        assert!(engine.intakes().is_empty());
        drop(engine);
        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        attach_vault(&mut engine, state.clone());
        assert_eq!(read_file(&state)["obsidian"]["notes"], 2);
        assert_eq!(read_file(&state)["audio"]["seconds"], 99);
    }

    #[test]
    fn a_listed_note_missing_for_one_walk_does_not_count_when_it_returns() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        for index in 0..300 {
            fs::write(
                vault.join(format!("n{index:04}.md")),
                format!("n{index:04}"),
            )
            .unwrap();
        }
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(true))
            .unwrap();
        pin_audio(&state);
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        let note = vault.join("n0000.md");
        fs::remove_file(&note).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        fs::write(&note, "n0000").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let back = read_file(&state);
        assert_eq!(back["obsidian"]["notes"], 0);
        assert!(back["obsidian"]["last"].is_null());
        assert_eq!(back["audio"]["seconds"], 99);
        fs::write(&note, "edited").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let edited = read_file(&state);
        assert_eq!(edited["obsidian"]["notes"], 0);
        assert!(edited["obsidian"]["last"].is_null());
        assert_eq!(edited["audio"]["seconds"], 99);
    }

    #[test]
    fn a_failed_save_while_closing_the_listing_keeps_it_open() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        for index in 0..300 {
            fs::write(
                vault.join(format!("n{index:04}.md")),
                format!("n{index:04}"),
            )
            .unwrap();
        }
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(true))
            .unwrap();
        pin_audio(&state);
        let open = table_value(&root);
        assert_eq!(open["first_list_open"], true);
        let table_path = fs::read_dir(root.join("tables"))
            .unwrap()
            .find_map(|entry| {
                let path = entry.unwrap().path();
                path.extension()
                    .is_some_and(|ext| ext == "json")
                    .then_some(path)
            })
            .unwrap();
        let blocked = table_path.with_file_name(format!(
            ".{}.tmp",
            table_path.file_name().unwrap().to_string_lossy()
        ));
        fs::create_dir(&blocked).unwrap();
        let failed = engine.scan(&std::sync::atomic::AtomicBool::new(false));
        let _ = fs::remove_dir_all(&blocked);
        assert!(failed.is_err());
        let still = table_value(&root);
        assert_eq!(still["first_list_open"], true);
        assert!(still["listing_paths"].is_array());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let recorded = read_file(&state);
        assert_eq!(recorded["obsidian"]["notes"], 0);
        assert!(recorded["obsidian"]["last"].is_null());
        assert_eq!(recorded["audio"]["seconds"], 99);
    }

    #[test]
    fn a_refused_counter_file_stays_byte_for_byte_across_a_reopen() {
        for body in [
            br#"{"version":3,"audio":{"seconds":99}}"#.as_slice(),
            br#"{"version":1,"audio":{"seconds":99,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null},"screen":{"seconds":0,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null},"terminal":{"seconds":0,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null,"seen":[]},"browsers":{"pages":0,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null,"tabs":{}},"obsidian":{"notes":1.5,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null,"paths":[],"baselined":true},"carried":[]}"#.as_slice(),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let (state, root, vault, mut engine) = started_engine(temp.path());
            fs::write(vault.join("one.md"), "one").unwrap();
            engine
                .scan(&std::sync::atomic::AtomicBool::new(false))
                .unwrap();
            fs::write(path(&state), body).unwrap();
            fs::write(vault.join("two.md"), "two").unwrap();
            engine
                .scan(&std::sync::atomic::AtomicBool::new(false))
                .unwrap();
            assert_eq!(fs::read(path(&state)).unwrap(), body);
            assert!(!engine.intakes().is_empty());
            drop(engine);
            let mut engine =
                solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
            attach_vault(&mut engine, state.clone());
            assert_eq!(fs::read(path(&state)).unwrap(), body);
            assert!(!engine.intakes().is_empty());
        }
    }

    #[test]
    fn a_refused_file_counts_the_waiting_note_once_it_is_valid_again() {
        let temp = tempfile::tempdir().unwrap();
        let (state, root, vault, mut engine) = started_engine(temp.path());
        fs::write(vault.join("one.md"), "one").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let refused = br#"{"version":3,"audio":{"seconds":99}}"#;
        fs::write(path(&state), refused).unwrap();
        fs::write(vault.join("two.md"), "two").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        assert_eq!(fs::read(path(&state)).unwrap(), refused);
        assert!(!engine.intakes().is_empty());
        drop(engine);
        let valid = br#"{"version":1,"audio":{"seconds":99,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null},"screen":{"seconds":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null},"terminal":{"seconds":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null,"seen":[]},"browsers":{"pages":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null,"tabs":{}},"obsidian":{"notes":0,"started":"2020-01-01","started_at":"2020-01-01T15:00:00-06:00","last":null,"paths":[],"baselined":true},"carried":[]}"#;
        fs::write(path(&state), valid).unwrap();
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        attach_vault(&mut engine, state.clone());
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 1);
        assert!(counted["obsidian"]["last"].is_string());
        assert_eq!(counted["audio"]["seconds"], 99);
        assert!(engine.intakes().is_empty());
        drop(engine);
        let mut engine =
            solstone_vault::Engine::open(root, Arc::new(solstone_vault::SystemClock)).unwrap();
        attach_vault(&mut engine, state.clone());
        assert_eq!(read_file(&state)["obsidian"]["notes"], 1);
        assert_eq!(read_file(&state)["audio"]["seconds"], 99);
    }

    #[test]
    fn an_existing_total_stays_while_the_first_listing_is_still_open() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let root = temp.path().join("engine");
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        for index in 0..300 {
            fs::write(
                vault.join(format!("n{index:04}.md")),
                format!("n{index:04}"),
            )
            .unwrap();
        }
        let mut engine =
            solstone_vault::Engine::open(root.clone(), Arc::new(solstone_vault::SystemClock))
                .unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        attach_vault(&mut engine, state.clone());
        engine
            .scan(&std::sync::atomic::AtomicBool::new(true))
            .unwrap();
        assert_eq!(read_file(&state)["obsidian"]["notes"], 0);
        assert_eq!(table_value(&root)["first_list_open"], true);
        let mut file = read_file(&state);
        file["obsidian"]["notes"] = json!(4);
        file["obsidian"]["last"] = Value::Null;
        file["obsidian"]["started"] = json!("2019-05-05");
        file["audio"]["seconds"] = json!(99);
        fs::write(path(&state), serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let finished = read_file(&state);
        assert_eq!(finished["obsidian"]["notes"], 4);
        assert!(finished["obsidian"]["last"].is_null());
        assert_eq!(finished["obsidian"]["started"], "2019-05-05");
        assert_eq!(finished["audio"]["seconds"], 99);
        assert_eq!(table_value(&root)["first_list_open"], false);
        fs::write(vault.join("after.md"), "after").unwrap();
        engine
            .scan(&std::sync::atomic::AtomicBool::new(false))
            .unwrap();
        let counted = read_file(&state);
        assert_eq!(counted["obsidian"]["notes"], 5);
        assert!(counted["obsidian"]["last"].is_string());
        assert_eq!(counted["obsidian"]["started"], "2019-05-05");
        assert_eq!(counted["audio"]["seconds"], 99);
    }
}

#[cfg(test)]
mod read_rows_tests {
    use super::{IntakeFile, read_rows};
    use std::fs;

    fn sample(screen: u64, audio: u64, last: &str) -> String {
        format!(
            r#"{{"version":1,"audio":{{"seconds":{audio},"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null}},"screen":{{"seconds":{screen},"started":"2025-03-03","started_at":"2025-03-03T00:00:00Z","last":{last}}},"terminal":{{"seconds":0,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null,"seen":[]}},"browsers":{{"pages":0,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null,"tabs":{{}}}},"obsidian":{{"notes":0,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null,"paths":[],"baselined":false}}}}"#
        )
    }

    #[test]
    fn a_missing_file_stays_missing() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("source-intake.json");
        assert_eq!(read_rows(&path), IntakeFile::Missing);
        assert!(!path.exists());
    }

    #[test]
    fn a_refused_file_is_not_zeros_and_is_not_rewritten() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("source-intake.json");
        let body = br#"{"version":1,"screen":{"seconds":1.5,"started":"2020-01-01","started_at":"2020-01-01T00:00:00Z","last":null}}"#;
        fs::write(&path, body).unwrap();
        assert_eq!(read_rows(&path), IntakeFile::Refused);
        assert_eq!(fs::read(&path).unwrap(), body);
    }

    #[test]
    fn screen_and_audio_are_separate_and_a_null_last_stays_absent() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("source-intake.json");
        let body = sample(3600, 0, "null");
        fs::write(&path, &body).unwrap();
        let IntakeFile::Rows(rows) = read_rows(&path) else {
            panic!("the file is readable");
        };
        assert_eq!(rows.screen.total, 3600);
        assert_eq!(rows.audio.total, 0);
        assert_eq!(rows.screen.started.as_deref(), Some("2025-03-03"));
        assert_eq!(rows.screen.last, None);
        assert_eq!(rows.imports.total, 0);
        assert_eq!(fs::read(&path).unwrap(), body.as_bytes());
    }

    #[test]
    fn imports_counter_upgrades_v1_and_counts_each_intake_id_once() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("source-intake.json");
        fs::write(&file, sample(60, 0, "null")).unwrap();
        let IntakeFile::Rows(before) = read_rows(&file) else {
            panic!("legacy v1 file without imports must decode");
        };
        assert_eq!(before.imports.total, 0);
        super::add_import(temp.path(), "item-1");
        super::add_import(temp.path(), "item-1");
        super::add_import(temp.path(), "item-2");
        let IntakeFile::Rows(after) = read_rows(&file) else {
            panic!("upgraded file must decode");
        };
        assert_eq!(after.imports.total, 2);
        assert!(after.imports.last.is_some());
        assert_eq!(after.screen.total, 60);
    }
}

#[cfg(test)]
mod scaling_and_cache_tests {
    use super::*;
    use std::cell::Cell;
    use std::os::unix::fs::PermissionsExt;
    use std::rc::Rc;

    fn test_stamp() -> ClockStamp {
        ClockStamp {
            started: "2026-12-22".to_owned(),
            at: "2026-12-22T12:00:00Z".to_owned(),
        }
    }

    fn reset_counters() {
        PATH_SET_CALLS.with(|c| c.set(0));
        SET_PATH_SET_CALLS.with(|c| c.set(0));
        READ_SEEN_LOG_CALLS.with(|c| c.set(0));
        SEEN_ARC_CLONES.with(|c| c.set(0));
    }

    fn intake(
        id: u64,
        path: &str,
        previous_path: Option<&str>,
        replaced: &[&str],
        first_sight: bool,
        removed: bool,
        inventory: bool,
    ) -> solstone_vault::Intake {
        solstone_vault::Intake {
            id,
            path: path.to_owned(),
            previous_path: previous_path.map(str::to_owned),
            replaced: replaced.iter().map(|s| (*s).to_owned()).collect(),
            first_sight,
            removed,
            inventory,
            at_ms: 1_700_000_000_000,
        }
    }

    // Self-contained pre-change reference oracle for apply_notes parity verification.
    fn ref_path_set(file: &Value) -> BTreeSet<String> {
        file["obsidian"]
            .get("paths")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect()
    }

    fn ref_set_path_set(file: &mut Value, paths: &BTreeSet<String>) {
        file["obsidian"]["paths"] = json!(paths.iter().cloned().collect::<Vec<_>>());
    }

    fn ref_apply_effects(
        file: &mut Value,
        intake: &solstone_vault::Intake,
        stamp: &ClockStamp,
    ) -> bool {
        let digest = path_digest(&intake.path);
        if intake.removed {
            let mut paths = ref_path_set(file);
            if !paths.remove(&digest) {
                return false;
            }
            ref_set_path_set(file, &paths);
            return true;
        }
        if intake.inventory {
            let mut paths = ref_path_set(file);
            if !paths.insert(digest) {
                return false;
            }
            ref_set_path_set(file, &paths);
            return true;
        }
        let mut paths = ref_path_set(file);
        let mut moved = false;
        if let Some(previous) = intake.previous_path.as_deref()
            && paths.remove(&path_digest(previous))
        {
            moved = true;
        }
        for replaced in &intake.replaced {
            if paths.remove(&path_digest(replaced)) {
                moved = true;
            }
        }
        if moved || !intake.first_sight {
            let inserted = paths.insert(digest);
            if moved || inserted {
                ref_set_path_set(file, &paths);
                return true;
            }
            return false;
        }
        if !paths.insert(digest) {
            return false;
        }
        ref_set_path_set(file, &paths);
        let Some(total) = total_of(file, "obsidian") else {
            return true;
        };
        file["obsidian"]["notes"] = json!(total.saturating_add(1));
        file["obsidian"]["last"] = json!(stamp.at.clone());
        file["obsidian"]["baselined"] = json!(true);
        true
    }

    fn ref_apply_intake(
        file: &mut Value,
        intake: &solstone_vault::Intake,
        stamp: &ClockStamp,
    ) -> bool {
        if intake.id != 0 {
            let cursor = file["obsidian"]
                .get("intake")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            if intake.id <= cursor {
                return false;
            }
            file["obsidian"]["intake"] = json!(intake.id);
        }
        let effects = ref_apply_effects(file, intake, stamp);
        intake.id != 0 || effects
    }

    fn ref_apply_notes(
        file: &mut Value,
        known_paths: Option<&[String]>,
        intakes: &[solstone_vault::Intake],
        stamp: &ClockStamp,
    ) -> bool {
        let mut changed = false;
        if let Some(known_paths) = known_paths
            && file["obsidian"]["baselined"].as_bool() != Some(true)
        {
            let fresh: BTreeSet<&str> = intakes
                .iter()
                .filter(|intake| is_fresh_place(intake))
                .map(|intake| intake.path.as_str())
                .collect();
            let mut paths = ref_path_set(file);
            for path in known_paths {
                if !fresh.contains(path.as_str()) && paths.insert(path_digest(path)) {
                    changed = true;
                }
            }
            if changed {
                ref_set_path_set(file, &paths);
            }
            file["obsidian"]["baselined"] = json!(true);
            changed = true;
        }
        let mut ordered: Vec<&solstone_vault::Intake> = intakes.iter().collect();
        ordered.sort_by_key(|intake| intake.id);
        for intake in ordered {
            if ref_apply_intake(file, intake, stamp) {
                changed = true;
            }
        }
        changed
    }

    #[test]
    fn apply_notes_parity_and_call_counts_against_reference_oracle() {
        let stamp = test_stamp();

        // (a) Mixed path-mutating batch: first_sight, moved, replaced, duplicate ids, out-of-order.
        {
            let mut actual = fresh_file(&stamp);
            actual["obsidian"]["baselined"] = json!(true);
            actual["obsidian"]["paths"] = json!([path_digest("old.md"), path_digest("rep.md")]);
            actual["obsidian"]["intake"] = json!(2);
            let mut expected = actual.clone();
            let batch = vec![
                intake(
                    5,
                    "moved.md",
                    Some("old.md"),
                    &["rep.md"],
                    true,
                    false,
                    false,
                ),
                intake(3, "new1.md", None, &[], true, false, false),
                intake(3, "dup-id-ignored.md", None, &[], true, false, false),
                intake(4, "inv.md", None, &[], false, false, true),
                intake(6, "new2.md", None, &[], true, false, false),
                intake(2, "stale-cursor.md", None, &[], true, false, false),
                intake(7, "inv.md", None, &[], false, true, false),
            ];
            reset_counters();
            let actual_changed = apply_notes(&mut actual, None, &batch, &stamp);
            let ps = PATH_SET_CALLS.with(Cell::get);
            let sps = SET_PATH_SET_CALLS.with(Cell::get);
            let expected_changed = ref_apply_notes(&mut expected, None, &batch, &stamp);
            assert_eq!(actual_changed, expected_changed);
            assert!(actual_changed);
            assert_eq!(
                serde_json::to_vec(&actual).unwrap(),
                serde_json::to_vec(&expected).unwrap()
            );
            assert_eq!(ps, 1);
            assert_eq!(sps, 1);
        }

        // (b) first_sight when obsidian.notes is absent (total_of == None).
        {
            let mut actual = fresh_file(&stamp);
            actual["obsidian"].as_object_mut().unwrap().remove("notes");
            actual["obsidian"]["baselined"] = json!(true);
            let mut expected = actual.clone();
            let batch = vec![intake(1, "orphan.md", None, &[], true, false, false)];
            reset_counters();
            let actual_changed = apply_notes(&mut actual, None, &batch, &stamp);
            let sps = SET_PATH_SET_CALLS.with(Cell::get);
            let expected_changed = ref_apply_notes(&mut expected, None, &batch, &stamp);
            assert_eq!(actual_changed, expected_changed);
            assert!(actual_changed);
            assert_eq!(
                serde_json::to_vec(&actual).unwrap(),
                serde_json::to_vec(&expected).unwrap()
            );
            assert_eq!(sps, 1);
        }

        // (c) Cursor-only update AND id == 0 no-op over unsorted/duplicate obsidian.paths.
        {
            let unsorted = json!(["zzz", "aaa", "zzz"]);
            // c1: cursor advance with no path mutation preserves obsidian.paths verbatim.
            let mut actual = fresh_file(&stamp);
            actual["obsidian"]["baselined"] = json!(true);
            actual["obsidian"]["intake"] = json!(4);
            actual["obsidian"]["paths"] = unsorted.clone();
            let mut expected = actual.clone();
            let batch = vec![intake(5, "absent.md", None, &[], false, true, false)];
            reset_counters();
            let actual_changed = apply_notes(&mut actual, None, &batch, &stamp);
            let sps = SET_PATH_SET_CALLS.with(Cell::get);
            let expected_changed = ref_apply_notes(&mut expected, None, &batch, &stamp);
            assert_eq!(actual_changed, expected_changed);
            assert!(actual_changed);
            assert_eq!(actual["obsidian"]["paths"], unsorted);
            assert_eq!(
                serde_json::to_vec(&actual).unwrap(),
                serde_json::to_vec(&expected).unwrap()
            );
            assert_eq!(sps, 0);

            // c2: id == 0 no-op preserves obsidian.paths verbatim and returns false.
            let mut actual0 = fresh_file(&stamp);
            actual0["obsidian"]["baselined"] = json!(true);
            actual0["obsidian"]["paths"] = unsorted.clone();
            let mut expected0 = actual0.clone();
            let batch0 = vec![intake(0, "absent.md", None, &[], false, true, false)];
            reset_counters();
            let actual0_changed = apply_notes(&mut actual0, None, &batch0, &stamp);
            let sps0 = SET_PATH_SET_CALLS.with(Cell::get);
            let expected0_changed = ref_apply_notes(&mut expected0, None, &batch0, &stamp);
            assert_eq!(actual0_changed, expected0_changed);
            assert!(!actual0_changed);
            assert_eq!(actual0["obsidian"]["paths"], unsorted);
            assert_eq!(
                serde_json::to_vec(&actual0).unwrap(),
                serde_json::to_vec(&expected0).unwrap()
            );
            assert_eq!(sps0, 0);
        }

        // (d) No-op (baselined == true, empty or all id <= cursor): 0 path_set / 0 set_path_set.
        {
            let mut actual = fresh_file(&stamp);
            actual["obsidian"]["baselined"] = json!(true);
            actual["obsidian"]["intake"] = json!(10);
            actual["obsidian"]["paths"] = json!(["bbb", "aaa"]);
            let mut expected = actual.clone();

            for batch in [
                Vec::new(),
                vec![
                    intake(5, "x.md", None, &[], true, false, false),
                    intake(10, "y.md", None, &[], true, false, false),
                ],
            ] {
                reset_counters();
                let actual_changed = apply_notes(&mut actual, None, &batch, &stamp);
                let ps = PATH_SET_CALLS.with(Cell::get);
                let sps = SET_PATH_SET_CALLS.with(Cell::get);
                let expected_changed = ref_apply_notes(&mut expected, None, &batch, &stamp);
                assert_eq!(actual_changed, expected_changed);
                assert!(!actual_changed);
                assert_eq!(ps, 0);
                assert_eq!(sps, 0);
                assert_eq!(
                    serde_json::to_vec(&actual).unwrap(),
                    serde_json::to_vec(&expected).unwrap()
                );
            }
        }
    }

    fn seed_seen_log_dir(dir: &Path, count: usize, stamp: &ClockStamp) -> PathBuf {
        fs::create_dir_all(dir).unwrap();
        let log = seen_log_path(dir, "screenshots");
        let mut lines = String::new();
        for i in 0..count {
            lines.push_str(&format!("seed-item-{i:04}\n"));
        }
        fs::write(&log, lines.as_bytes()).unwrap();
        let mut file = fresh_file(stamp);
        file["screenshots"]["screenshots"] = json!(count as u64);
        file["seen_logs"] = json!({ "screenshots": lines.len() as u64 });
        atomic_write_bytes(&path(dir), &serde_json::to_vec_pretty(&file).unwrap()).unwrap();
        log
    }

    #[test]
    fn seen_logs_warm_cache_zero_clones_and_byte_parity_across_rotations() {
        let stamp = test_stamp();
        let temp_cached = tempfile::tempdir().unwrap();
        let temp_uncached = tempfile::tempdir().unwrap();
        let log_cached = seed_seen_log_dir(temp_cached.path(), 100, &stamp);
        let log_uncached = seed_seen_log_dir(temp_uncached.path(), 100, &stamp);

        // Cached run across 100 new items (triggering 3 rotations at SEEN_TAIL_LIMIT = 32).
        reset_counters();
        for i in 0..100 {
            add_screenshot_at(temp_cached.path(), &format!("new-item-{i:04}"), &stamp);
        }
        assert_eq!(
            READ_SEEN_LOG_CALLS.with(Cell::get),
            1,
            "100 warm calls + 3 rotations must read the seen log from disk exactly once"
        );
        assert_eq!(
            SEEN_ARC_CLONES.with(Cell::get),
            0,
            "all 3 rotations must extend HashSet in place with zero Arc::make_mut clones"
        );

        // Consecutive warm cache hits share the exact same Arc allocation (Arc::ptr_eq).
        let committed = fs::metadata(&log_cached).unwrap().len();
        let (arc1, len1) = load_seen_log_cached(&log_cached, committed).unwrap();
        let (arc2, len2) = load_seen_log_cached(&log_cached, committed).unwrap();
        assert_eq!(len1, len2);
        assert!(
            Arc::ptr_eq(&arc1, &arc2),
            "consecutive cache hits must share the same Arc without cloning HashSet"
        );
        assert_eq!(READ_SEEN_LOG_CALLS.with(Cell::get), 1);

        // Reference uncached run (evicting before every call) produces byte-identical files.
        let uncached_key = seen_log_cache_key(&log_uncached);
        for i in 0..100 {
            evict_seen_cache(&uncached_key);
            add_screenshot_at(temp_uncached.path(), &format!("new-item-{i:04}"), &stamp);
        }
        assert_eq!(
            fs::read(path(temp_cached.path())).unwrap(),
            fs::read(path(temp_uncached.path())).unwrap(),
            "source-intake.json must be byte-identical to uncached behavior"
        );
        assert_eq!(
            fs::read(&log_cached).unwrap(),
            fs::read(&log_uncached).unwrap(),
            "seen log must be byte-identical to uncached behavior"
        );
    }

    #[test]
    fn seen_logs_invalidation_and_direct_eviction_cases() {
        let stamp = test_stamp();

        // (a) Unchanged FileStamp while source-intake.json bumps seen_logs[source] > cached_len.
        {
            let temp = tempfile::tempdir().unwrap();
            let log = seed_seen_log_dir(temp.path(), 5, &stamp);
            let orig_len = fs::metadata(&log).unwrap().len();
            add_screenshot_at(temp.path(), "warm-a", &stamp);
            assert!(seen_cache_contains(&log));

            let mut file: Value =
                serde_json::from_slice(&fs::read(path(temp.path())).unwrap()).unwrap();
            file["seen_logs"]["screenshots"] = json!(orig_len + 10);
            let seen = SeenLogs::new(temp.path(), &file);
            assert!(
                seen.counted(&file, "screenshots", "never-seen"),
                "must fail closed when committed > cached_len"
            );
            assert!(!seen_cache_contains(&log));
        }

        // (b) External append reloads newly appended key.
        {
            let temp = tempfile::tempdir().unwrap();
            let log = seed_seen_log_dir(temp.path(), 5, &stamp);
            add_screenshot_at(temp.path(), "warm-b", &stamp);
            assert!(seen_cache_contains(&log));

            let mut existing = fs::read_to_string(&log).unwrap();
            existing.push_str("external-key\n");
            fs::write(&log, existing).unwrap();

            reset_counters();
            let file: Value =
                serde_json::from_slice(&fs::read(path(temp.path())).unwrap()).unwrap();
            let seen = SeenLogs::new(temp.path(), &file);
            assert!(seen.counted(&file, "screenshots", "external-key"));
            assert!(!seen.counted(&file, "screenshots", "truly-missing"));
            assert_eq!(READ_SEEN_LOG_CALLS.with(Cell::get), 1);
            assert!(seen_cache_contains(&log));
        }

        // (c) External truncation below committed fails closed and evicts.
        {
            let temp = tempfile::tempdir().unwrap();
            let log = seed_seen_log_dir(temp.path(), 5, &stamp);
            add_screenshot_at(temp.path(), "warm-c", &stamp);
            assert!(seen_cache_contains(&log));

            fs::write(&log, b"short\n").unwrap();
            let file: Value =
                serde_json::from_slice(&fs::read(path(temp.path())).unwrap()).unwrap();
            let seen = SeenLogs::new(temp.path(), &file);
            assert!(seen.counted(&file, "screenshots", "never-seen"));
            assert!(!seen_cache_contains(&log));
        }

        // (d) Deletion (NotFound): committed > 0 fails closed & evicts; committed == 0 returns empty & evicts.
        {
            let temp = tempfile::tempdir().unwrap();
            let log = seed_seen_log_dir(temp.path(), 5, &stamp);
            add_screenshot_at(temp.path(), "warm-d", &stamp);
            assert!(seen_cache_contains(&log));

            fs::remove_file(&log).unwrap();
            let file: Value =
                serde_json::from_slice(&fs::read(path(temp.path())).unwrap()).unwrap();
            let seen = SeenLogs::new(temp.path(), &file);
            assert!(seen.counted(&file, "screenshots", "never-seen"));
            assert!(!seen_cache_contains(&log));

            // Re-seed & warm, then delete with committed == 0 -> empty with 0 opens & evicted.
            let _ = seed_seen_log_dir(temp.path(), 5, &stamp);
            add_screenshot_at(temp.path(), "warm-d2", &stamp);
            assert!(seen_cache_contains(&log));
            fs::remove_file(&log).unwrap();
            let mut file0 = fresh_file(&stamp);
            file0["seen_logs"] = json!({});
            reset_counters();
            let seen0 = SeenLogs::new(temp.path(), &file0);
            assert!(!seen0.counted(&file0, "screenshots", "never-seen"));
            assert_eq!(READ_SEEN_LOG_CALLS.with(Cell::get), 0);
            assert!(!seen_cache_contains(&log));
        }

        // (e) chmod 0o000 fails closed and evicts (when non-root).
        if !rustix::process::geteuid().is_root() {
            let temp = tempfile::tempdir().unwrap();
            let log = seed_seen_log_dir(temp.path(), 5, &stamp);
            add_screenshot_at(temp.path(), "warm-e", &stamp);
            assert!(seen_cache_contains(&log));

            fs::set_permissions(&log, fs::Permissions::from_mode(0o000)).unwrap();
            let file: Value =
                serde_json::from_slice(&fs::read(path(temp.path())).unwrap()).unwrap();
            let seen = SeenLogs::new(temp.path(), &file);
            assert!(seen.counted(&file, "screenshots", "never-seen"));
            assert!(!seen_cache_contains(&log));
            fs::set_permissions(&log, fs::Permissions::from_mode(0o600)).unwrap();
        }

        // (f) Symlink swap fails closed and evicts.
        {
            let temp = tempfile::tempdir().unwrap();
            let log = seed_seen_log_dir(temp.path(), 5, &stamp);
            add_screenshot_at(temp.path(), "warm-f", &stamp);
            assert!(seen_cache_contains(&log));

            let target = temp.path().join("other.log");
            fs::rename(&log, &target).unwrap();
            std::os::unix::fs::symlink(&target, &log).unwrap();

            let file: Value =
                serde_json::from_slice(&fs::read(path(temp.path())).unwrap()).unwrap();
            let seen = SeenLogs::new(temp.path(), &file);
            assert!(seen.counted(&file, "screenshots", "never-seen"));
            assert!(!seen_cache_contains(&log));
        }

        // (g) Simulated append_seen_log error during rotation keeps tail intact and evicts.
        {
            let temp = tempfile::tempdir().unwrap();
            let log = seed_seen_log_dir(temp.path(), 5, &stamp);
            for i in 0..SEEN_TAIL_LIMIT {
                add_screenshot_at(temp.path(), &format!("fill-{i:02}"), &stamp);
            }
            assert!(seen_cache_contains(&log));

            APPEND_SEEN_FAULT_PATH.with(|slot| *slot.borrow_mut() = Some(seen_log_cache_key(&log)));
            add_screenshot_at(temp.path(), "triggers-rotation", &stamp);
            APPEND_SEEN_FAULT_PATH.with(|slot| *slot.borrow_mut() = None);

            assert!(!seen_cache_contains(&log));
            let file: Value =
                serde_json::from_slice(&fs::read(path(temp.path())).unwrap()).unwrap();
            assert_eq!(
                file["screenshots"]["seen"].as_array().unwrap().len(),
                SEEN_TAIL_LIMIT + 1
            );
        }

        // (h) Bounded 64-entry LRU cache on an isolated instance verifies both capacity
        // capping and touch-refresh LRU eviction (evicting entry 1 after re-touching entry 0)
        // without overflowing the shared process-wide cache during parallel tests.
        {
            let temp = tempfile::tempdir().unwrap();
            let sample = temp.path().join("stamp-sample.log");
            fs::write(&sample, b"k\n").unwrap();
            let stamp = FileStamp::from_metadata(&fs::symlink_metadata(&sample).unwrap());
            let mut cache = SeenLogCache::default();
            for i in 0..SEEN_CACHE_CAPACITY {
                cache.insert_entry(
                    PathBuf::from(format!("/synthetic/log-{i:03}")),
                    stamp,
                    Arc::new(HashSet::new()),
                    2,
                );
            }
            assert_eq!(cache.entries.len(), SEEN_CACHE_CAPACITY);
            // Re-touch entry 0 so entry 1 becomes least-recently-used.
            assert!(matches!(
                cache.lookup(Path::new("/synthetic/log-000"), stamp, 2),
                SeenCacheLookup::Hit(_, 2)
            ));
            cache.insert_entry(
                PathBuf::from("/synthetic/log-overflow"),
                stamp,
                Arc::new(HashSet::new()),
                2,
            );
            assert_eq!(cache.entries.len(), SEEN_CACHE_CAPACITY);
            assert!(
                cache.entries.contains_key(Path::new("/synthetic/log-000")),
                "re-touched entry 0 must stay cached under LRU eviction"
            );
            assert!(
                !cache.entries.contains_key(Path::new("/synthetic/log-001")),
                "least-recently-used entry 1 must be evicted on overflow"
            );
            assert!(
                cache
                    .entries
                    .contains_key(Path::new("/synthetic/log-overflow"))
            );
        }
    }

    #[test]
    fn move_full_tails_warm_cache_sync_ordering_and_fault_eviction() {
        let stamp = test_stamp();

        // Helper: create a directory whose seen log ALREADY contains SEEN_TAIL_LIMIT keys AND
        // whose source-intake.json still holds those same SEEN_TAIL_LIMIT keys in its tail
        // (simulating a crash between append_seen_log and source-intake.json atomic write).
        let setup_crash_state = |dir: &Path| -> PathBuf {
            fs::create_dir_all(dir).unwrap();
            let log = seen_log_path(dir, "screenshots");
            let mut lines = String::new();
            let mut tail = Vec::new();
            for i in 0..SEEN_TAIL_LIMIT {
                let key = format!("crash-key-{i:02}");
                lines.push_str(&key);
                lines.push('\n');
                tail.push(json!(key));
            }
            fs::write(&log, lines.as_bytes()).unwrap();
            let mut file = fresh_file(&stamp);
            file["screenshots"]["screenshots"] = json!(SEEN_TAIL_LIMIT as u64);
            file["screenshots"]["seen"] = Value::Array(tail);
            file["seen_logs"] = json!({ "screenshots": lines.len() as u64 });
            atomic_write_bytes(&path(dir), &serde_json::to_vec_pretty(&file).unwrap()).unwrap();
            // Warm the cache cleanly without rotating.
            let _ = load_seen_log_cached(&log, lines.len() as u64).unwrap();
            assert!(seen_cache_contains(&log));
            log
        };

        // (a) Positive twin: warm cache hit still calls sync_seen_log BEFORE clearing
        // source-intake.json tail, with read_seen_log == 0.
        {
            let temp = tempfile::tempdir().unwrap();
            let log = setup_crash_state(temp.path());
            let file_path = path(temp.path());
            let sync_calls = Rc::new(Cell::new(0usize));
            let sync_calls_cb = Rc::clone(&sync_calls);
            let file_path_cb = file_path.clone();

            SYNC_SEEN_HOOK.with(|slot| {
                *slot.borrow_mut() = Some((
                    seen_log_cache_key(&log),
                    Box::new(move |p: &Path| {
                        sync_calls_cb.set(sync_calls_cb.get() + 1);
                        let on_disk: Value =
                            serde_json::from_slice(&fs::read(&file_path_cb).unwrap()).unwrap();
                        assert_eq!(
                            on_disk["screenshots"]["seen"].as_array().unwrap().len(),
                            SEEN_TAIL_LIMIT,
                            "sync_seen_log must run while on-disk source-intake.json still holds the full tail"
                        );
                        sync_seen_log_raw(p)
                    }),
                ));
            });

            reset_counters();
            add_screenshot_at(temp.path(), "post-crash-item", &stamp);
            SYNC_SEEN_HOOK.with(|slot| *slot.borrow_mut() = None);

            assert_eq!(sync_calls.get(), 1);
            assert_eq!(READ_SEEN_LOG_CALLS.with(Cell::get), 0);
            let after: Value = serde_json::from_slice(&fs::read(&file_path).unwrap()).unwrap();
            assert_eq!(after["screenshots"]["seen"], json!(["post-crash-item"]));
        }

        // (b) Negative twin: sync_seen_log error keeps file[source]["seen"] intact and evicts
        // cache so the next update() reloads from disk despite unchanged FileStamp.
        {
            let temp = tempfile::tempdir().unwrap();
            let log = setup_crash_state(temp.path());
            let file_path = path(temp.path());
            let stamp_before = FileStamp::from_metadata(&fs::symlink_metadata(&log).unwrap());

            SYNC_SEEN_HOOK.with(|slot| {
                *slot.borrow_mut() = Some((
                    seen_log_cache_key(&log),
                    Box::new(|_: &Path| Err(io::Error::other("injected sync fault"))),
                ));
            });

            reset_counters();
            add_screenshot_at(temp.path(), "during-sync-fault", &stamp);
            SYNC_SEEN_HOOK.with(|slot| *slot.borrow_mut() = None);

            assert!(!seen_cache_contains(&log));
            let mid: Value = serde_json::from_slice(&fs::read(&file_path).unwrap()).unwrap();
            assert_eq!(
                mid["screenshots"]["seen"].as_array().unwrap().len(),
                SEEN_TAIL_LIMIT + 1,
                "failed sync_seen_log must keep seen tail intact"
            );

            // FileStamp on disk is unchanged; next update must still reload from disk (+1 read).
            let stamp_after = FileStamp::from_metadata(&fs::symlink_metadata(&log).unwrap());
            assert_eq!(stamp_before, stamp_after);

            reset_counters();
            add_screenshot_at(temp.path(), "after-fault-cleared", &stamp);
            assert_eq!(
                READ_SEEN_LOG_CALLS.with(Cell::get),
                1,
                "post-fault update must reload from disk despite unchanged FileStamp"
            );
            let final_doc: Value = serde_json::from_slice(&fs::read(&file_path).unwrap()).unwrap();
            assert_eq!(
                final_doc["screenshots"]["seen"],
                json!(["after-fault-cleared"])
            );
        }
    }

    #[test]
    #[ignore = "manual release-mode microbenchmark probe"]
    fn perf_probe_source_intake_scaling() {
        let stamp = test_stamp();

        // 1. apply_notes: V = 2_000 existing notes, K = 500 intakes.
        let mut base_doc = fresh_file(&stamp);
        base_doc["obsidian"]["baselined"] = json!(true);
        let existing: Vec<String> = (0..2_000)
            .map(|i| path_digest(&format!("vault/note-{i:04}.md")))
            .collect();
        base_doc["obsidian"]["paths"] = json!(existing);
        let batch: Vec<solstone_vault::Intake> = (1..=500)
            .map(|id| {
                intake(
                    id,
                    &format!("vault/new-{id:04}.md"),
                    None,
                    &[],
                    true,
                    false,
                    false,
                )
            })
            .collect();

        let mut doc_ref = base_doc.clone();
        let t_ref = std::time::Instant::now();
        let changed_ref = ref_apply_notes(&mut doc_ref, None, &batch, &stamp);
        let d_ref = t_ref.elapsed();

        let mut doc_opt = base_doc;
        let t_opt = std::time::Instant::now();
        let changed_opt = apply_notes(&mut doc_opt, None, &batch, &stamp);
        let d_opt = t_opt.elapsed();

        let bytes_ref = serde_json::to_vec(&doc_ref).unwrap();
        let bytes_opt = serde_json::to_vec(&doc_opt).unwrap();
        assert_eq!(changed_ref, changed_opt);
        assert_eq!(bytes_ref, bytes_opt);
        let sha_apply = format!("{:x}", Sha256::digest(&bytes_opt));
        println!(
            "apply_notes(V=2000,K=500): ref={:?} opt={:?} speedup={:.1}x sha256={sha_apply}",
            d_ref,
            d_opt,
            d_ref.as_secs_f64() / d_opt.as_secs_f64().max(1e-9)
        );

        // 2. SeenLogs load/lookup phase: 1_000 calls against a 5_000-line seen log.
        let temp = tempfile::tempdir().unwrap();
        let log = seed_seen_log_dir(temp.path(), 5_000, &stamp);
        let file: Value = serde_json::from_slice(&fs::read(path(temp.path())).unwrap()).unwrap();
        let key = seen_log_cache_key(&log);

        reset_counters();
        let t_uncached = std::time::Instant::now();
        for i in 0..1_000 {
            evict_seen_cache(&key);
            let seen = SeenLogs::new(temp.path(), &file);
            assert!(seen.counted(&file, "screenshots", &format!("seed-item-{:04}", i % 5_000)));
            assert!(!seen.counted(&file, "screenshots", &format!("absent-{i:04}")));
        }
        let d_uncached = t_uncached.elapsed();
        let reads_uncached = READ_SEEN_LOG_CALLS.with(Cell::get);

        evict_seen_cache(&key);
        reset_counters();
        let t_cached = std::time::Instant::now();
        for i in 0..1_000 {
            let seen = SeenLogs::new(temp.path(), &file);
            assert!(seen.counted(&file, "screenshots", &format!("seed-item-{:04}", i % 5_000)));
            assert!(!seen.counted(&file, "screenshots", &format!("absent-{i:04}")));
        }
        let d_cached = t_cached.elapsed();
        let reads_cached = READ_SEEN_LOG_CALLS.with(Cell::get);
        assert_eq!(reads_uncached, 1_000);
        assert_eq!(reads_cached, 1);
        println!(
            "seen_logs(N=5000,calls=1000): uncached={:?} (reads={}) cached={:?} (reads={}) speedup={:.1}x",
            d_uncached,
            reads_uncached,
            d_cached,
            reads_cached,
            d_uncached.as_secs_f64() / d_cached.as_secs_f64().max(1e-9)
        );
    }

    #[test]
    fn intake_cache_avoids_rereads_and_preserves_missing_vs_refused() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().unwrap();
        let state_dir = temp.path().join("state");
        fs::create_dir_all(&state_dir).unwrap();
        let file_path = path(&state_dir);
        let cache = IntakeCache::new();

        // NotFound -> Missing with 0 opens.
        assert_eq!(cache.read_rows(&file_path), IntakeFile::Missing);
        assert_eq!(cache.test_open_count(&file_path), 0);

        // Valid file -> 1 open across consecutive reads.
        add_screen_seconds(&state_dir, 12);
        let IntakeFile::Rows(r1) = cache.read_rows(&file_path) else {
            panic!("expected Rows");
        };
        assert_eq!(r1.screen.total, 12);
        let IntakeFile::Rows(r2) = cache.read_rows(&file_path) else {
            panic!("expected cached Rows");
        };
        assert_eq!(r2.screen.total, 12);
        assert_eq!(cache.test_open_count(&file_path), 1);

        // Atomic update -> reloads on next call.
        add_screen_seconds(&state_dir, 8);
        let IntakeFile::Rows(r3) = cache.read_rows(&file_path) else {
            panic!("expected updated Rows");
        };
        assert_eq!(r3.screen.total, 20);
        assert_eq!(cache.test_open_count(&file_path), 2);

        // chmod 000 (non-root) -> Refused on next call.
        if rustix::process::geteuid().as_raw() != 0 {
            struct RestoreMode(PathBuf);
            impl Drop for RestoreMode {
                fn drop(&mut self) {
                    let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o600));
                }
            }
            fs::set_permissions(&file_path, fs::Permissions::from_mode(0o000)).unwrap();
            let _restore = RestoreMode(file_path.clone());
            assert_eq!(cache.read_rows(&file_path), IntakeFile::Refused);
            drop(_restore);
        }

        // Corrupt JSON -> Refused.
        fs::write(&file_path, b"not-json").unwrap();
        assert_eq!(cache.read_rows(&file_path), IntakeFile::Refused);

        // Symlink -> Refused (fail closed).
        let target = temp.path().join("other-intake.json");
        fs::write(&target, b"{}").unwrap();
        fs::remove_file(&file_path).unwrap();
        std::os::unix::fs::symlink(&target, &file_path).unwrap();
        assert_eq!(cache.read_rows(&file_path), IntakeFile::Refused);

        // Directory -> Refused.
        fs::remove_file(&file_path).unwrap();
        fs::create_dir(&file_path).unwrap();
        assert_eq!(cache.read_rows(&file_path), IntakeFile::Refused);

        // Removed -> Missing again.
        fs::remove_dir(&file_path).unwrap();
        assert_eq!(cache.read_rows(&file_path), IntakeFile::Missing);
    }
}
