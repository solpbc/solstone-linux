// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Background segment reconciliation and sync-health persistence.
//! Later D-Bus work hooks health-change emission beside `save_health`.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use solstone_i18n::{message, text};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, FileTimes},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};
use tokio::{sync::Notify, task::JoinHandle};

mod takeover_pass;

use crate::{
    config::Config,
    observer::Clock,
    private_link::{LinkFactState, LinkFacts},
    sync_health::{
        ErrorType, Presenter, ProcessEpoch, STATUS_CHECK_INTERVAL, SyncFacts, SyncHealth,
        derive_state, health_for_state, load_facts, save_facts,
    },
    upload::{CapturedAssociation, FileDescriptor, ListingEntry, ListingFile, UploadClient},
};

pub const CIRCUIT_THRESHOLD_AUTH: u32 = 1;
pub const CIRCUIT_THRESHOLD_TRANSIENT: u32 = 5;
pub const CIRCUIT_COOLDOWN_INITIAL: f64 = 30.0;
pub const CIRCUIT_COOLDOWN_FACTOR: f64 = 2.0;
pub const CIRCUIT_COOLDOWN_MAX: f64 = 300.0;
pub const CONTACT_FLUSH_INTERVAL: f64 = 30.0;
/// A reconciliation pass runs this often when nothing triggers one sooner.
const PASS_INTERVAL: f64 = 60.0;
/// Periodic check for staged imports awaiting owner confirmation or unresolved recent receipts.
const REVIEW_RECONCILE_INTERVAL: f64 = 10.0;
/// The shortest sleep between worker turns, so no state can make the loop spin.
const MIN_WAKE: f64 = 0.5;
pub const METADATA_FILENAME: &str = ".metadata";
pub const SERVER_KEY_FILENAME: &str = ".server_key";
pub const INGEST_ACK_FILENAME: &str = ".ingest_ack.json";
pub const INGEST_RETRY_FILENAME: &str = ".ingest_retry.json";
pub const INGEST_CUTOVER_FILENAME: &str = "ingest_cutover.json";

#[cfg(test)]
pub(crate) static SHA256_CALL_COUNT: AtomicUsize = AtomicUsize::new(0);
#[cfg(test)]
pub(crate) static INGEST_ACK_WRITE_FAULT: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
pub(crate) static INGEST_ACK_WRITE_FAULT_DIR: std::sync::Mutex<Option<PathBuf>> =
    std::sync::Mutex::new(None);

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct IngestAckFileStamp {
    pub dev: u64,
    pub ino: u64,
    pub size: u64,
    pub mtime_ns: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct IngestAckFile {
    pub submitted: String,
    pub written: String,
    pub size: u64,
    pub sha256: String,
    pub disposition: String,
    pub stamp: IngestAckFileStamp,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct IngestAck {
    pub day: String,
    pub stream: String,
    pub local_key: String,
    pub identity_key: String,
    pub pairing_id: String,
    pub proof: String,
    #[serde(default)]
    pub physical_stream: Option<String>,
    #[serde(default)]
    pub physical_segment: Option<String>,
    pub files: Vec<IngestAckFile>,
}

fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + serde::Deserialize<'de>,
{
    let opt = Option::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub(crate) struct IngestRetry {
    #[serde(default)]
    pub retry_version: u32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub next_attempt_after: f64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub last_attempt_at: f64,
    #[serde(default)]
    pub identical_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_code: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairing_id: Option<String>,
    #[serde(default)]
    pub refused: bool,
}

/// Pairing identity match for retry/refusal scoping. Requires both sides to be
/// present so an unpaired or unattributed record never matches another.
pub(crate) fn same_pairing(
    retry_identity: Option<&str>,
    retry_pairing: Option<&str>,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> bool {
    matches!(
        (
            retry_identity,
            retry_pairing,
            current_identity,
            current_pairing
        ),
        (Some(ri), Some(rp), Some(ci), Some(cp)) if ri == ci && rp == cp
    )
}

/// Whether a persisted `.ingest_retry.json` record represents a segment refusal
/// (excluded from waiting counts and surfaced only in technical details) rather
/// than a transient or post-200 local IO retry.
pub(crate) fn is_refused_retry(retry: &IngestRetry) -> bool {
    if retry.refused {
        return true;
    }
    if matches!(
        retry.reason_code.as_deref(),
        Some("received_not_written" | "receipt_invalid")
    ) {
        return true;
    }
    if matches!(
        retry.reason_code.as_deref(),
        Some(
            "journal_write_failed"
                | "retryable"
                | "pairing_identity_unavailable"
                | "foreign_stream_binding"
        )
    ) {
        return false;
    }
    match retry.status_code {
        Some(200) => false,
        Some(code) if code >= 500 => false,
        Some(401 | 403 | 408 | 425 | 429) => false,
        Some(400..=425) => true,
        None if retry.reason_code.is_none() => true,
        _ => false,
    }
}

pub(crate) fn is_segment_acked_for_pairing(
    segment_dir: &Path,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> bool {
    let ack = read_ack(segment_dir);
    is_ack_valid(segment_dir, ack, current_identity, current_pairing)
}

pub(crate) fn is_segment_refused_for_pairing(
    segment_dir: &Path,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> bool {
    let Some(retry) = read_retry(segment_dir) else {
        return false;
    };
    same_pairing(
        retry.identity_key.as_deref(),
        retry.pairing_id.as_deref(),
        current_identity,
        current_pairing,
    ) && is_refused_retry(&retry)
}

pub(crate) fn is_segment_waiting_for_pairing(
    segment_dir: &Path,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> bool {
    let Some(name) = segment_dir.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if name.ends_with(".incomplete") || name.ends_with(".failed") {
        return false;
    }
    if crate::terminal::is_terminal_segment(segment_dir)
        && crate::terminal::layout::awaiting_capture_time(segment_dir)
    {
        return false;
    }
    if is_segment_acked_for_pairing(segment_dir, current_identity, current_pairing) {
        return false;
    }
    if is_segment_refused_for_pairing(segment_dir, current_identity, current_pairing) {
        return false;
    }
    eligible_files(segment_dir).is_ok_and(|files| !files.is_empty())
}

/// Primary origin slug for a single sealed segment directory. Multi-source
/// capture segments attribute once to the single primary origin the owner
/// recognizes (`screen` > `audio` > `activity`, with `"screen"` fallback).
pub(crate) fn primary_origin_for_segment(segment_dir: &Path, files: &[PathBuf]) -> &'static str {
    if crate::terminal::is_terminal_segment(segment_dir) {
        return "terminal";
    }
    if crate::browser::is_browser_segment(segment_dir) {
        return "browsers";
    }
    let mut has_screen = false;
    let mut has_audio = false;
    let mut has_activity = false;
    for file in files {
        let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == "screen.webm" || name.ends_with("_screen.webm") {
            has_screen = true;
        } else if name.ends_with(".flac") {
            has_audio = true;
        } else if name.ends_with("_desktop_activity.jsonl") {
            has_activity = true;
        }
    }
    if has_screen {
        "screen"
    } else if has_audio {
        "audio"
    } else if has_activity {
        "activity"
    } else {
        "screen"
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WaitingSegments {
    pub total: u64,
    pub sources: Vec<String>,
}

/// Counts sealed, unacknowledged, non-refused segments under `captures_dir`
/// and collects their deduplicated primary origin slugs.
///
/// Treats a missing `captures_dir` (`NotFound`) as empty, while propagating
/// permission or I/O errors (`EACCES`, etc.) on `captures_dir` or any nested
/// day/stream/segment directory so sync health fails closed.
pub(crate) fn collect_waiting_segments(
    captures_dir: &Path,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> io::Result<WaitingSegments> {
    let day_entries = match fs::read_dir(captures_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(WaitingSegments::default());
        }
        Err(error) => return Err(error),
    };
    let mut day_dirs = Vec::new();
    for entry in day_entries {
        let entry = match entry {
            Ok(e) => e,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let path = entry.path();
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => day_dirs.push(path),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        }
    }
    day_dirs.sort();
    let mut total = 0_u64;
    let mut sources: Vec<String> = Vec::new();
    for day_dir in day_dirs {
        let stream_entries = match fs::read_dir(&day_dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let mut stream_dirs = Vec::new();
        for entry in stream_entries {
            let entry = match entry {
                Ok(e) => e,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            let path = entry.path();
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_dir() => stream_dirs.push(path),
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            }
        }
        stream_dirs.sort();
        for stream_dir in stream_dirs {
            let seg_entries = match fs::read_dir(&stream_dir) {
                Ok(entries) => entries,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            let mut seg_dirs = Vec::new();
            for entry in seg_entries {
                let entry = match entry {
                    Ok(e) => e,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => return Err(error),
                };
                let path = entry.path();
                match fs::symlink_metadata(&path) {
                    Ok(meta) if meta.is_dir() => seg_dirs.push(path),
                    Ok(_) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => return Err(error),
                }
            }
            seg_dirs.sort();
            for segment_dir in seg_dirs {
                let Some(name) = segment_dir.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if name.ends_with(".incomplete") || name.ends_with(".failed") {
                    continue;
                }
                if crate::terminal::is_terminal_segment(&segment_dir)
                    && crate::terminal::layout::awaiting_capture_time(&segment_dir)
                {
                    continue;
                }
                let ack = read_ack(&segment_dir);
                if is_ack_valid(&segment_dir, ack, current_identity, current_pairing) {
                    continue;
                }
                let files = match eligible_files(&segment_dir) {
                    Ok(files) => files,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => return Err(error),
                };
                if files.is_empty() {
                    continue;
                }
                if is_segment_refused_for_pairing(&segment_dir, current_identity, current_pairing) {
                    continue;
                }
                total = total.saturating_add(1);
                let origin = primary_origin_for_segment(&segment_dir, &files);
                if !sources.iter().any(|s| s == origin) {
                    sources.push(origin.to_owned());
                }
            }
        }
    }
    Ok(WaitingSegments { total, sources })
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct HeldSegmentDocument {
    pub segment_key: String,
    pub day: String,
    pub source: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<String>,
    pub bytes: u64,
}

fn dir_payload_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|e| fs::symlink_metadata(e.path()).ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// Lists quarantined (`.failed`) and pairing-matched refused segments held on
/// this computer for inspection and confirmation-gated removal inside technical
/// details. Never includes live waiting, `.incomplete`, acked, or transient-5xx
/// retry directories.
pub(crate) fn collect_held_segments(
    captures_dir: &Path,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> Vec<HeldSegmentDocument> {
    let mut held = Vec::new();
    let Ok(days) = sorted_dirs(captures_dir) else {
        return held;
    };
    for day_dir in days.into_iter().rev() {
        if !fs::symlink_metadata(&day_dir)
            .map(|m| m.is_dir())
            .unwrap_or(false)
        {
            continue;
        }
        let Some(day) = day_dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Ok(streams) = sorted_dirs(&day_dir) else {
            continue;
        };
        for stream_dir in streams {
            if !fs::symlink_metadata(&stream_dir)
                .map(|m| m.is_dir())
                .unwrap_or(false)
            {
                continue;
            }
            let Some(stream) = stream_dir.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Ok(segs) = sorted_dirs(&stream_dir) else {
                continue;
            };
            for seg_dir in segs.into_iter().rev() {
                if !fs::symlink_metadata(&seg_dir)
                    .map(|m| m.is_dir())
                    .unwrap_or(false)
                {
                    continue;
                }
                let Some(name) = seg_dir.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if name.ends_with(".incomplete") {
                    continue;
                }
                let segment_key = format!("{day}/{stream}/{name}");
                let files = eligible_files(&seg_dir).unwrap_or_default();
                let source = primary_origin_for_segment(&seg_dir, &files).to_owned();
                if name.ends_with(".failed") {
                    held.push(HeldSegmentDocument {
                        segment_key,
                        day: day.to_owned(),
                        source,
                        kind: "failed".to_owned(),
                        reason_code: None,
                        bytes: dir_payload_bytes(&seg_dir),
                    });
                    continue;
                }
                if is_segment_acked_for_pairing(&seg_dir, current_identity, current_pairing) {
                    continue;
                }
                if let Some(retry) = read_retry(&seg_dir)
                    && same_pairing(
                        retry.identity_key.as_deref(),
                        retry.pairing_id.as_deref(),
                        current_identity,
                        current_pairing,
                    )
                    && is_refused_retry(&retry)
                {
                    held.push(HeldSegmentDocument {
                        segment_key,
                        day: day.to_owned(),
                        source,
                        kind: "refused".to_owned(),
                        reason_code: retry.reason_code,
                        bytes: dir_payload_bytes(&seg_dir),
                    });
                }
            }
        }
    }
    held
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RemoveHeldError {
    InvalidKey,
    NotFound,
    Busy,
    NotHeld,
    Io(String),
}

impl RemoveHeldError {
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Self::InvalidKey => "invalid-key",
            Self::NotFound => "not-found",
            Self::Busy => "busy",
            Self::NotHeld => "not-held",
            Self::Io(_) => "io-error",
        }
    }
}

fn validate_key_component(component: &str) -> bool {
    !component.is_empty()
        && component != "."
        && component != ".."
        && !component.contains('/')
        && !component.contains('\\')
        && !component.contains('\0')
}

fn ensure_real_directory(path: &Path) -> Result<(), RemoveHeldError> {
    let meta = fs::symlink_metadata(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            RemoveHeldError::NotFound
        } else {
            RemoveHeldError::Io(error.to_string())
        }
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return Err(RemoveHeldError::InvalidKey);
    }
    Ok(())
}

fn remove_dir_tree_no_symlinks(dir: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(dir)?;
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "refused to remove symlink or non-directory",
        ));
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let entry_meta = fs::symlink_metadata(&path)?;
        if entry_meta.file_type().is_symlink() {
            fs::remove_file(&path)?;
        } else if entry_meta.file_type().is_dir() {
            remove_dir_tree_no_symlinks(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    fs::remove_dir(dir)
}

/// Safely removes a single held (`.failed` or pairing-matched refused) segment
/// under `captures_dir`.
///
/// Order of checks:
/// 1. Component + `symlink_metadata` validation on every path segment.
/// 2. Non-blocking acquisition of `segment_mutation_lock` (returns `Busy` on
///    contention with `SyncWorker::upload_segment`).
/// 3. Re-validation of `symlink_metadata` and held eligibility inside the lock
///    (prevents TOCTOU races with concurrent ack or live segments).
/// 4. Browser custody reservation + durable tombstone before unlink; terminal
///    `.zone.json` / `.failed.meta` sidecar cleanup.
/// 5. Directory removal without following symlinks, followed by browser custody
///    refresh and `SyncFacts` recalculation + persistence.
#[allow(clippy::too_many_arguments)]
pub(crate) fn remove_held_segment(
    captures_dir: &Path,
    state_dir: &Path,
    segment_key: &str,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
    segment_mutation_lock: &Arc<tokio::sync::Mutex<()>>,
    browser_custody: Option<&Arc<Mutex<crate::browser::custody::Custody>>>,
    facts: Option<&Arc<Mutex<SyncFacts>>>,
    segment_sources: Option<&Arc<Mutex<Vec<String>>>>,
) -> Result<(), RemoveHeldError> {
    let parts: Vec<&str> = segment_key.split('/').collect();
    if parts.len() != 3 || !parts.iter().all(|part| validate_key_component(part)) {
        return Err(RemoveHeldError::InvalidKey);
    }
    let (day, stream, name) = (parts[0], parts[1], parts[2]);
    if name.ends_with(".incomplete") {
        return Err(RemoveHeldError::NotHeld);
    }

    ensure_real_directory(captures_dir)?;
    let day_dir = captures_dir.join(day);
    ensure_real_directory(&day_dir)?;
    let stream_dir = day_dir.join(stream);
    ensure_real_directory(&stream_dir)?;
    let seg_dir = stream_dir.join(name);
    ensure_real_directory(&seg_dir)?;

    let canonical_root =
        fs::canonicalize(captures_dir).map_err(|e| RemoveHeldError::Io(e.to_string()))?;
    let canonical_seg =
        fs::canonicalize(&seg_dir).map_err(|e| RemoveHeldError::Io(e.to_string()))?;
    if !canonical_seg.starts_with(&canonical_root) || canonical_seg == canonical_root {
        return Err(RemoveHeldError::InvalidKey);
    }

    let _seg_lock = segment_mutation_lock
        .try_lock()
        .map_err(|_| RemoveHeldError::Busy)?;

    // Re-verify existence and symlink safety inside the lock.
    ensure_real_directory(&seg_dir)?;

    let is_failed = name.ends_with(".failed");
    if !is_failed {
        if is_segment_acked_for_pairing(&seg_dir, current_identity, current_pairing) {
            return Err(RemoveHeldError::NotHeld);
        }
        if !is_segment_refused_for_pairing(&seg_dir, current_identity, current_pairing) {
            return Err(RemoveHeldError::NotHeld);
        }
    }

    let browser_segment = crate::browser::is_browser_segment(&seg_dir);
    let mut browser_reservation: Option<BrowserUploadReservation> = None;
    if browser_segment {
        let Some(custody) = browser_custody else {
            return Err(RemoveHeldError::Io(
                "browser custody is unavailable".to_owned(),
            ));
        };
        {
            let mut guard = custody
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if !guard.reserve_upload(&seg_dir) {
                return Err(RemoveHeldError::Busy);
            }
        }
        browser_reservation = Some(BrowserUploadReservation {
            custody: Arc::clone(custody),
            path: seg_dir.clone(),
        });
        let mut guard = custody
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .remove_confirmed_segment(&seg_dir)
            .map_err(|e| RemoveHeldError::Io(e.to_string()))?;
    }

    let terminal_segment = crate::terminal::is_terminal_segment(&seg_dir);
    if !browser_segment {
        remove_dir_tree_no_symlinks(&seg_dir).map_err(|e| RemoveHeldError::Io(e.to_string()))?;
    }

    if terminal_segment {
        crate::terminal::layout::remove_held_sidecars(&seg_dir)
            .map_err(|e| RemoveHeldError::Io(e.to_string()))?;
    }

    drop(browser_reservation);
    if let Some(facts_lock) = facts {
        let has_held_segments =
            !collect_held_segments(captures_dir, current_identity, current_pairing).is_empty();
        match collect_waiting_segments(captures_dir, current_identity, current_pairing) {
            Ok(waiting) => {
                if let Some(sources_lock) = segment_sources {
                    *sources_lock
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = waiting.sources.clone();
                }
                let mut f = facts_lock
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                f.pending_confirmed = Some(i64::try_from(waiting.total).unwrap_or(i64::MAX));
                f.has_held_segments = has_held_segments;
                let _ = save_facts(state_dir, &f);
            }
            Err(_) => {
                let mut f = facts_lock
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                f.pending_confirmed = None;
                f.has_held_segments = has_held_segments;
                let _ = save_facts(state_dir, &f);
            }
        }
    }

    Ok(())
}

/// Shared handle handed to D-Bus `Observer1::RemoveHeldSegment` so manual
/// held-segment removal shares `SyncWorker`'s segment-mutation lock, browser
/// custody handle, and live `SyncFacts` / `segment_sources` state.
#[derive(Clone, Default)]
pub struct HeldSegmentRemover {
    pub(crate) segment_mutation_lock: Arc<tokio::sync::Mutex<()>>,
    pub(crate) browser_custody: Option<Arc<Mutex<crate::browser::custody::Custody>>>,
    pub(crate) facts: Option<Arc<Mutex<SyncFacts>>>,
    pub(crate) segment_sources: Option<Arc<Mutex<Vec<String>>>>,
}

impl HeldSegmentRemover {
    pub(crate) fn new(
        segment_mutation_lock: Arc<tokio::sync::Mutex<()>>,
        browser_custody: Option<Arc<Mutex<crate::browser::custody::Custody>>>,
        facts: Arc<Mutex<SyncFacts>>,
        segment_sources: Arc<Mutex<Vec<String>>>,
    ) -> Self {
        Self {
            segment_mutation_lock,
            browser_custody,
            facts: Some(facts),
            segment_sources: Some(segment_sources),
        }
    }

    pub(crate) fn remove(&self, config: &Config, segment_key: &str) -> Result<(), RemoveHeldError> {
        let (current_identity, current_pairing) =
            crate::private_link::current_identity_and_pairing_from_config(&config.config_dir);
        remove_held_segment(
            &config.captures_dir(),
            &config.state_dir(),
            segment_key,
            current_identity.as_deref(),
            current_pairing.as_deref(),
            &self.segment_mutation_lock,
            self.browser_custody.as_ref(),
            self.facts.as_ref(),
            self.segment_sources.as_ref(),
        )
    }
}

/// Late-bound registry of non-segment, non-ordinary-import local waiting
/// sources populated once `run.rs` constructs the optional source engines.
///
/// Ordinary `ImportHandle` (`imports.waiting`) is folded by
/// `SyncFacts::with_import_counts()` and must NOT be included here.
#[derive(Clone, Default)]
pub(crate) struct WaitingSourcesRegistry {
    inner: Arc<std::sync::RwLock<WaitingSourcesInner>>,
}

#[derive(Default)]
struct WaitingSourcesInner {
    attached: bool,
    obsidian: Option<crate::obsidian::ObsidianHandle>,
    screenshots: Option<crate::screenshots::ScreenshotsHandle>,
    folders: Option<crate::folders::FoldersHandle>,
    discovery: Option<Arc<crate::import_discovery::Service>>,
    #[cfg(feature = "glow")]
    glow_enabled: bool,
    #[cfg(test)]
    sample_calls: AtomicUsize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WaitingSample {
    pub(crate) other_waiting: u64,
    pub(crate) other_sources: Vec<String>,
    pub(crate) holds_uncounted: bool,
    pub(crate) has_refused: bool,
}

pub(crate) fn agent_sessions_has_refused(
    declarations: &[(&str, &str)],
    waiting: &[(&str, u64)],
) -> bool {
    declarations.iter().any(|(name, state)| {
        *state == "needs_attention"
            && waiting
                .iter()
                .find(|(w_name, _)| w_name == name)
                .is_none_or(|(_, count)| *count == 0)
    })
}

impl WaitingSourcesRegistry {
    #[cfg(test)]
    pub(crate) fn test_sample_count(&self) -> usize {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .sample_calls
            .load(Ordering::Acquire)
    }

    pub(crate) fn is_attached(&self) -> bool {
        self.inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .attached
    }

    pub(crate) fn attach_sources(
        &self,
        obsidian: crate::obsidian::ObsidianHandle,
        screenshots: crate::screenshots::ScreenshotsHandle,
        folders: crate::folders::FoldersHandle,
        discovery: Option<Arc<crate::import_discovery::Service>>,
    ) {
        let mut inner = self
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        inner.attached = true;
        inner.obsidian = Some(obsidian);
        inner.screenshots = Some(screenshots);
        inner.folders = Some(folders);
        inner.discovery = discovery;
        #[cfg(feature = "glow")]
        {
            inner.glow_enabled = true;
        }
    }

    /// Samples sealed waiting counts, distinct origin slugs, kept-back state,
    /// and refused state across all registered non-segment, non-ordinary-import
    /// sources in a single pass.
    pub(crate) fn sample_with_refused(
        &self,
        now_ms: i64,
        state_dir: Option<&Path>,
        legacy_refused: &Arc<Mutex<HashSet<PathBuf>>>,
    ) -> WaitingSample {
        let agent_waiting = solstone_agent_sessions::waiting();
        let agent_declarations = solstone_agent_sessions::declarations(false);
        self.sample_with_agent_sessions(
            now_ms,
            state_dir,
            legacy_refused,
            &agent_waiting,
            &agent_declarations,
        )
    }

    pub(crate) fn sample_with_agent_sessions(
        &self,
        now_ms: i64,
        state_dir: Option<&Path>,
        legacy_refused: &Arc<Mutex<HashSet<PathBuf>>>,
        agent_waiting: &[(&str, u64)],
        agent_declarations: &[(&str, &str)],
    ) -> WaitingSample {
        let inner = self
            .inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        #[cfg(test)]
        inner.sample_calls.fetch_add(1, Ordering::AcqRel);
        let mut total = 0_u64;
        let mut sources = Vec::new();
        let mut holds_uncounted = false;
        let mut has_refused = false;
        let mut add = |count: u64, slug: &str| {
            if count > 0 {
                total = total.saturating_add(count);
                if !sources.iter().any(|s| s == slug) {
                    sources.push(slug.to_owned());
                }
            }
        };

        if let Some(dir) = state_dir
            && let crate::terminal::takeover_state::Stored::Present(state) =
                crate::terminal::takeover_state::load(dir)
        {
            let refused = legacy_refused
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut legacy_waiting = 0_u64;
            for root in &state.data_roots {
                let refused_in_root = refused.iter().filter(|p| p.starts_with(root)).count();
                if refused_in_root > 0 {
                    has_refused = true;
                }
                if let Some(record) = state.roots.get(root) {
                    legacy_waiting = legacy_waiting
                        .saturating_add(record.waiting.saturating_sub(refused_in_root) as u64);
                    if record.held > 0
                        || !record.problem_paths.is_empty()
                        || record.problem.is_some()
                    {
                        has_refused = true;
                    }
                }
            }
            add(legacy_waiting, "terminal");
        }

        if let Some(ref discovery) = inner.discovery {
            let parsed = crate::takeout_photos_model::parse_state(&discovery.photos_state());
            add(parsed.phase.sealed_waiting(), "import");
            holds_uncounted |= parsed.phase.holds_back();
            has_refused |= parsed.phase.has_refused();
        }
        if let Some(ref obsidian) = inner.obsidian {
            add(obsidian.sealed_waiting(), "obsidian");
            holds_uncounted |= obsidian.holds_back();
            has_refused |= obsidian.has_refused();
        }
        for &(name, count) in agent_waiting {
            add(count, name);
        }
        has_refused |= agent_sessions_has_refused(agent_declarations, agent_waiting);
        if let Some(ref screenshots) = inner.screenshots {
            add(screenshots.sealed_waiting(), "screenshots");
            holds_uncounted |= screenshots.holds_back();
            has_refused |= screenshots.has_refused();
        }
        if let Some(ref folders) = inner.folders {
            let (waiting, held, refused) = folders.sample_waiting(now_ms);
            add(waiting, "folders");
            holds_uncounted |= held;
            has_refused |= refused;
        }
        #[cfg(feature = "glow")]
        if inner.glow_enabled {
            add(crate::glow::sealed_waiting(), "glow");
            holds_uncounted |= crate::glow::holds_back();
            has_refused |= crate::glow::has_refused();
        }

        WaitingSample {
            other_waiting: total,
            other_sources: sources,
            holds_uncounted,
            has_refused,
        }
    }
}

fn merge_waiting_sources(segment_sources: &[String], other_sources: &[String]) -> Vec<String> {
    let mut merged = Vec::with_capacity(segment_sources.len() + other_sources.len());
    for slug in segment_sources.iter().chain(other_sources.iter()) {
        if !merged.iter().any(|existing| existing == slug) {
            merged.push(slug.clone());
        }
    }
    merged
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct IngestCutover {
    pub segments: Vec<String>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum UploadOutcome {
    Acked,
    Bounded,
    Stop,
    Stale,
}

#[derive(Default)]
struct PassStatus {
    stopped: bool,
    error_type: Option<ErrorType>,
    error_code: Option<i64>,
    bounded_type: Option<ErrorType>,
    bounded_code: Option<i64>,
}

impl PassStatus {
    fn stop(&mut self, error_type: Option<ErrorType>, code: Option<i64>) {
        self.stopped = true;
        self.error_type = error_type;
        self.error_code = code;
    }

    async fn upload(&mut self, worker: &mut SyncWorker, day: &str, dir: &Path) -> UploadOutcome {
        let outcome = worker.upload_segment(day, dir).await;
        match outcome {
            UploadOutcome::Stop => self.stop(worker.last_error_type, worker.last_error_code),
            UploadOutcome::Bounded => {
                let error = worker.last_error_type;
                if error == Some(ErrorType::Transient)
                    || (error == Some(ErrorType::Client)
                        && self.bounded_type != Some(ErrorType::Transient))
                {
                    self.bounded_type = error;
                    self.bounded_code = worker.last_error_code;
                }
            }
            UploadOutcome::Acked => worker.one_fewer_waiting(),
            UploadOutcome::Stale => {}
        }
        outcome
    }
}

struct LinkFactPersistence {
    state_dir: PathBuf,
    facts: Arc<Mutex<SyncFacts>>,
    last_persisted: Mutex<Option<LinkFactState>>,
    failures: Arc<AtomicUsize>,
}

impl LinkFactPersistence {
    fn persist(&self, link_facts: &LinkFacts) {
        // Lock order: persistence serialization, SyncFacts, then LinkFactState.
        // The memo is sink-owned because samplers replace facts.link on every sample; comparing
        // against facts.link could let an interleaved sample suppress a needed write indefinitely.
        let mut last_persisted = self
            .last_persisted
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut facts = self
            .facts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let snapshot = link_facts.snapshot();
        if last_persisted.as_ref() == Some(&snapshot) {
            return;
        }
        if snapshot.terminal_revocation {
            crate::shared_sources::forget(&self.state_dir);
            crate::tiles::forget(&self.state_dir);
            #[cfg(feature = "glow")]
            crate::glow::forget(&self.state_dir);
        }
        facts.link = Some(snapshot.clone());
        if let Err(error) = save_facts(&self.state_dir, &facts) {
            if self.failures.fetch_add(1, Ordering::AcqRel) == 0 {
                tracing::error!(%error, path = %self.state_dir.display(), "Failed to persist link health");
            }
            return;
        }
        *last_persisted = Some(snapshot);
    }
}

pub struct SyncService {
    imports: crate::import::ImportHandle,
    notify: Arc<Notify>,
    pending_trigger: Arc<AtomicBool>,
    check_requested: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    facts: Arc<Mutex<SyncFacts>>,
    presenter: Arc<Mutex<Presenter>>,
    stale_threshold: f64,
    clock: Arc<dyn Clock + Send + Sync>,
    link_facts: LinkFacts,
    link_persistence_failures: Arc<AtomicUsize>,
    abort: tokio::task::AbortHandle,
    task: JoinHandle<()>,
    #[allow(dead_code)]
    optional_jobs: Arc<crate::private_link_optional::OptionalJobs>,
    state_dir: PathBuf,
    captures_dir: PathBuf,
    config_dir: PathBuf,
    shared_circuit_open_permanent: Arc<AtomicBool>,
    circuit_unblock_requested: Arc<AtomicBool>,
    transfer_activity: Arc<crate::transfer_activity::TransferActivityTracker>,
    waiting_sources: WaitingSourcesRegistry,
    segment_sources: Arc<Mutex<Vec<String>>>,
    legacy_refused: Arc<Mutex<HashSet<PathBuf>>>,
    segment_mutation_lock: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Clone)]
pub struct SyncSampler {
    pub(crate) imports: crate::import::ImportHandle,
    pub(crate) facts: Arc<Mutex<SyncFacts>>,
    pub(crate) clock: Arc<dyn Clock + Send + Sync>,
    pub(crate) stale_threshold: f64,
    pub(crate) poison_reports: Arc<AtomicUsize>,
    pub(crate) link_facts: LinkFacts,
    pub(crate) presenter: Arc<Mutex<Presenter>>,
    pub(crate) fresh_check: FreshCheck,
    pub(crate) state_dir: Option<PathBuf>,
    pub(crate) transfer_activity: Option<Arc<crate::transfer_activity::TransferActivityTracker>>,
    pub(crate) waiting_sources: WaitingSourcesRegistry,
    pub(crate) segment_sources: Arc<Mutex<Vec<String>>>,
    pub(crate) legacy_refused: Arc<Mutex<HashSet<PathBuf>>>,
}

impl SyncSampler {
    fn sync_live_fields(&self, facts: &mut SyncFacts) {
        facts.imports = Some(self.imports.document().into());
        let now_ms = (self.clock.wall_seconds() * 1000.0).round() as i64;
        let attached = self.waiting_sources.is_attached();
        let sampled = self.waiting_sources.sample_with_refused(
            now_ms,
            self.state_dir.as_deref(),
            &self.legacy_refused,
        );
        let seg_sources = self
            .segment_sources
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let merged_sources = merge_waiting_sources(&seg_sources, &sampled.other_sources);
        let imports_refused = facts
            .imports
            .as_ref()
            .is_some_and(|i| i.needs_attention > 0 || i.store_error);
        let has_refused = facts.has_held_segments || sampled.has_refused || imports_refused;
        let mut changed = false;
        if attached {
            if facts.other_waiting != sampled.other_waiting {
                facts.other_waiting = sampled.other_waiting;
                changed = true;
            }
            if facts.waiting_sources != merged_sources {
                facts.waiting_sources = merged_sources;
                changed = true;
            }
        } else if facts.waiting_sources.is_empty() && !merged_sources.is_empty() {
            facts.waiting_sources = merged_sources;
            changed = true;
        }
        if facts.holds_uncounted != sampled.holds_uncounted {
            facts.holds_uncounted = sampled.holds_uncounted;
            changed = true;
        }
        if facts.has_refused != has_refused {
            facts.has_refused = has_refused;
            changed = true;
        }
        if let Some(ref tracker) = self.transfer_activity {
            let in_flight = tracker.in_flight() > 0;
            let active_until = tracker.active_transfer_until();
            facts.in_progress = in_flight;
            if facts.active_transfer_until != active_until {
                facts.active_transfer_until = active_until;
                changed = true;
            }
        }
        if changed
            && let Some(ref state_dir) = self.state_dir
            && facts.link_epoch.is_some()
        {
            let _ = save_facts(state_dir, facts);
        }
    }

    fn with_facts<R>(&self, read: impl FnOnce(&mut SyncFacts) -> R) -> R {
        match self.facts.lock() {
            Ok(mut facts) => {
                facts.link = Some(self.link_facts.snapshot());
                self.sync_live_fields(&mut facts);
                read(&mut facts)
            }
            Err(error) => {
                if self
                    .poison_reports
                    .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    tracing::warn!("sync facts lock poisoned; recovering sampler state");
                }
                let mut facts = error.into_inner();
                facts.link = Some(self.link_facts.snapshot());
                self.sync_live_fields(&mut facts);
                read(&mut facts)
            }
        }
    }

    /// The presented status every live surface reads. A wake found here starts a new
    /// attempt and asks the journal at once.
    pub fn sample(&self) -> (SyncHealth, String) {
        let wall = self.clock.wall_seconds();
        let mono = self.clock.monotonic_seconds();
        let mut presenter = self
            .presenter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let woke = presenter.woke(wall, mono);
        if woke {
            presenter.hold_for_fresh_check(mono);
        }
        let sample = self.with_facts(|facts| {
            if woke {
                facts.episode_started = Some(wall);
            }
            let combined = facts.with_import_counts();
            let state =
                presenter.present(derive_state(&combined, wall, self.stale_threshold), mono);
            let mut health = health_for_state(state, &combined, wall);
            crate::sync_health::apply_import_health(&mut health, facts);
            health.delivery_confirmed = self.delivery_confirmed();
            health.holds_uncounted = facts.holds_uncounted;
            health.has_refused = facts.has_refused;
            crate::sync_health::apply_held(&mut health);
            (health, facts.progress.clone())
        });
        drop(presenter);
        if woke {
            self.fresh_check.request();
        }
        sample
    }

    pub fn health(&self) -> SyncHealth {
        self.sample().0
    }

    /// The installed journal has accepted a recorded memory or an imported item.
    fn delivery_confirmed(&self) -> bool {
        self.transfer_activity.as_ref().is_some_and(|tracker| {
            tracker
                .deliveries()
                .confirmed(self.imports.delivered_journal().as_deref())
        })
    }

    /// Samples both presented health and the public `SyncFacts` snapshot in one
    /// pass so `sync_live_fields` and waiting-source probes only run once.
    pub fn health_and_facts(&self) -> (SyncHealth, SyncFacts) {
        let wall = self.clock.wall_seconds();
        let mono = self.clock.monotonic_seconds();
        let mut presenter = self
            .presenter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let woke = presenter.woke(wall, mono);
        if woke {
            presenter.hold_for_fresh_check(mono);
        }
        let result = self.with_facts(|facts| {
            if woke {
                facts.episode_started = Some(wall);
            }
            let mut combined = facts.with_import_counts();
            let state =
                presenter.present(derive_state(&combined, wall, self.stale_threshold), mono);
            let mut health = health_for_state(state, &combined, wall);
            crate::sync_health::apply_import_health(&mut health, facts);
            health.delivery_confirmed = self.delivery_confirmed();
            health.holds_uncounted = facts.holds_uncounted;
            health.has_refused = facts.has_refused;
            crate::sync_health::apply_held(&mut health);
            if facts.imports.as_ref().is_some_and(|i| i.store_error) {
                combined.pending_confirmed = None;
            }
            // This public snapshot already includes imports in pending_confirmed.
            combined.imports = None;
            (health, combined)
        });
        drop(presenter);
        if woke {
            self.fresh_check.request();
        }
        result
    }

    pub fn progress(&self) -> String {
        self.sample().1
    }

    pub fn facts(&self) -> SyncFacts {
        self.with_facts(|facts| {
            let mut combined = facts.with_import_counts();
            if facts.imports.as_ref().is_some_and(|i| i.store_error) {
                combined.pending_confirmed = None;
            }
            // This public snapshot already includes imports in pending_confirmed.
            combined.imports = None;
            combined
        })
    }
}

/// Asks the sync worker for a status check now, ahead of its cadence and past any
/// cooldown: the machine woke, or the network came back.
#[derive(Clone, Default)]
pub(crate) struct FreshCheck {
    notify: Arc<Notify>,
    requested: Arc<AtomicBool>,
}

impl FreshCheck {
    pub(crate) fn request(&self) {
        self.requested.store(true, Ordering::Release);
        self.notify.notify_one();
    }
}

/// Starts a new attempt to reach the journal from outside the sampler, as when the network
/// comes back.
#[derive(Clone)]
pub(crate) struct NewEpisode {
    imports: crate::import::ImportHandle,
    facts: Arc<Mutex<SyncFacts>>,
    presenter: Arc<Mutex<Presenter>>,
    clock: Arc<dyn Clock + Send + Sync>,
    fresh_check: FreshCheck,
}

impl NewEpisode {
    /// The OS reports no network. Ask the journal at once, so a link that is really down
    /// shows offline without waiting out the lease.
    pub(crate) fn network_lost(&self) {
        self.facts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .no_network = true;
        self.fresh_check.request();
    }

    pub(crate) fn begin(&self) {
        self.presenter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .hold_for_fresh_check(self.clock.monotonic_seconds());
        self.facts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .episode_started = Some(self.clock.wall_seconds());
        self.facts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .no_network = false;
        self.imports.on_network_or_wake();
        self.fresh_check.request();
    }
}

#[derive(Clone)]
struct SyncControl {
    notify: Arc<Notify>,
    pending_trigger: Arc<AtomicBool>,
    check_requested: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    circuit_open_permanent: Arc<AtomicBool>,
    circuit_unblock_requested: Arc<AtomicBool>,
}

impl SyncControl {
    pub(crate) fn new(
        notify: Arc<Notify>,
        pending_trigger: Arc<AtomicBool>,
        check_requested: Arc<AtomicBool>,
        running: Arc<AtomicBool>,
        circuit_open_permanent: Arc<AtomicBool>,
        circuit_unblock_requested: Arc<AtomicBool>,
    ) -> Self {
        Self {
            notify,
            pending_trigger,
            check_requested,
            running,
            circuit_open_permanent,
            circuit_unblock_requested,
        }
    }
}

#[cfg(test)]
impl SyncControl {
    pub(crate) fn test_new(
        notify: Arc<Notify>,
        pending_trigger: Arc<AtomicBool>,
        running: Arc<AtomicBool>,
    ) -> Self {
        Self {
            notify,
            pending_trigger,
            check_requested: Arc::new(AtomicBool::new(false)),
            running,
            circuit_open_permanent: Arc::new(AtomicBool::new(false)),
            circuit_unblock_requested: Arc::new(AtomicBool::new(false)),
        }
    }
}

fn import_custody(
    config: &Config,
    client: &Arc<UploadClient>,
    trigger: SyncTrigger,
    facts: Arc<Mutex<SyncFacts>>,
    sleep_inhibit: crate::sleep_inhibit::SleepInhibit,
) -> crate::import::ImportHandle {
    let state_dir = config.state_dir();
    let imports = crate::import::ImportHandle::new(config.base_dir.join("import"), client, trigger)
        .with_state_dir(state_dir.clone())
        .with_sleep_inhibit(sleep_inhibit)
        .with_status_sink(Arc::new(move |summary| {
            let mut facts = facts.lock().unwrap_or_else(|p| p.into_inner());
            if facts.imports.as_ref() == Some(&summary) {
                return;
            }
            facts.imports = Some(summary);
            if let Err(error) = save_facts(&state_dir, &facts) {
                tracing::warn!(%error, "could not persist import status");
            }
        }));
    if let Err(error) = imports.restore() {
        tracing::warn!(%error, "import recovery could not read the store");
    }
    imports
}

impl SyncService {
    #[cfg(test)]
    pub(crate) fn start_with_epoch(
        config: Config,
        client: Arc<UploadClient>,
        clock: Arc<dyn Clock + Send + Sync>,
        process_epoch: Option<ProcessEpoch>,
    ) -> Self {
        Self::start_with_browser_custody(config, client, clock, process_epoch, None)
    }

    #[cfg(test)]
    pub fn start(
        config: Config,
        client: Arc<UploadClient>,
        clock: Arc<dyn Clock + Send + Sync>,
    ) -> Self {
        Self::start_with_browser_custody(config, client, clock, ProcessEpoch::generate().ok(), None)
    }

    #[cfg(test)]
    pub(crate) fn start_with_browser_custody(
        config: Config,
        client: Arc<UploadClient>,
        clock: Arc<dyn Clock + Send + Sync>,
        process_epoch: Option<ProcessEpoch>,
        browser_custody: Option<Arc<Mutex<crate::browser::custody::Custody>>>,
    ) -> Self {
        Self::start_with_sources(
            config,
            client,
            clock,
            process_epoch,
            browser_custody,
            crate::terminal::TerminalSync::default(),
            crate::sleep_inhibit::SleepInhibit::disabled(),
        )
    }

    /// Starts sync with every source's custody hooks.
    pub(crate) fn start_with_sources(
        config: Config,
        client: Arc<UploadClient>,
        clock: Arc<dyn Clock + Send + Sync>,
        process_epoch: Option<ProcessEpoch>,
        browser_custody: Option<Arc<Mutex<crate::browser::custody::Custody>>>,
        terminal: crate::terminal::TerminalSync,
        sleep_inhibit: crate::sleep_inhibit::SleepInhibit,
    ) -> Self {
        let notify = Arc::new(Notify::new());
        let pending_trigger = Arc::new(AtomicBool::new(false));
        let check_requested = Arc::new(AtomicBool::new(false));
        let running = Arc::new(AtomicBool::new(true));
        let shared_circuit_open_permanent = Arc::new(AtomicBool::new(false));
        let circuit_unblock_requested = Arc::new(AtomicBool::new(false));
        let link_facts = client.link_facts();
        let mut facts = load_facts(&config.state_dir());
        facts.in_progress = false;
        facts.active_transfer_until = None;
        facts.progress.clear();
        facts.episode_started = Some(clock.wall_seconds());
        // Network state belongs to this run: the watcher reports it afresh.
        facts.no_network = false;
        facts.last_check_failed = false;
        facts.link = Some(link_facts.snapshot());
        facts.link_epoch = process_epoch;
        let (seed_identity, seed_pairing) =
            crate::private_link::current_identity_and_pairing_from_config(&config.config_dir);
        let initial_segments = collect_waiting_segments(
            &config.captures_dir(),
            seed_identity.as_deref(),
            seed_pairing.as_deref(),
        );
        facts.has_held_segments = !collect_held_segments(
            &config.captures_dir(),
            seed_identity.as_deref(),
            seed_pairing.as_deref(),
        )
        .is_empty();
        facts.holds_uncounted = false;
        facts.has_refused = facts.has_held_segments;
        if !client.has_capability() {
            // Until pairing there is no upload pass to refresh the local count.
            facts.pending_confirmed = initial_segments
                .as_ref()
                .ok()
                .and_then(|s| i64::try_from(s.total).ok());
        }
        let initial_segment_sources = initial_segments.map(|w| w.sources).unwrap_or_default();
        let facts = Arc::new(Mutex::new(facts));
        let transfer_activity = client.transfer_activity();
        let waiting_sources = WaitingSourcesRegistry::default();
        let segment_sources = Arc::new(Mutex::new(initial_segment_sources));
        // Recovery ran before the startup count. Later seals need no journal generation.
        if let Some(custody) = &browser_custody {
            let seals = LocalSeals {
                client: Arc::clone(&client),
                facts: Arc::clone(&facts),
                sources: Arc::clone(&segment_sources),
            };
            custody.lock().unwrap_or_else(|p| p.into_inner()).on_sealed =
                Some(Box::new(move || seals.note("browsers")));
        }
        let legacy_refused = Arc::new(Mutex::new(HashSet::new()));
        let segment_mutation_lock = Arc::new(tokio::sync::Mutex::new(()));
        {
            let wake_facts = Arc::clone(&facts);
            let wake_tracker = Arc::clone(&transfer_activity);
            let wake_state_dir = config.state_dir();
            let wake_link_facts = link_facts.clone();
            transfer_activity.register_wake(Arc::new(move || {
                let in_flight = wake_tracker.in_flight() > 0;
                let active_until = wake_tracker.active_transfer_until();
                let mut f = wake_facts
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let changed = f.in_progress != in_flight || f.active_transfer_until != active_until;
                if changed {
                    f.in_progress = in_flight;
                    f.active_transfer_until = active_until;
                    f.link = Some(wake_link_facts.snapshot());
                    if f.link_epoch.is_some() {
                        let _ = save_facts(&wake_state_dir, &f);
                    }
                }
            }));
        }
        let link_persistence_failures = Arc::new(AtomicUsize::new(0));
        let persistence = Arc::new(LinkFactPersistence {
            state_dir: config.state_dir(),
            facts: Arc::clone(&facts),
            last_persisted: Mutex::new(None),
            failures: Arc::clone(&link_persistence_failures),
        });
        let optional_jobs = Arc::new(crate::private_link_optional::OptionalJobs::default());
        let optional_jobs_sink = Arc::clone(&optional_jobs);
        let sink_client = Arc::downgrade(&client);
        let sink_config = config.clone();
        link_facts.install_sink(Arc::new(move |facts| {
            persistence.persist(facts);
            let snapshot = facts.snapshot();
            if snapshot.carrier_proven
                && !snapshot.transport_unavailable
                && !snapshot.terminal_revocation
                && let Some(client) = sink_client.upgrade()
                && let Some(capability) = client.capability()
            {
                let state_dir = sink_config.state_dir();
                optional_jobs_sink.trigger(&capability, &state_dir, &snapshot);
            }
        }));
        let recent_error_count = Arc::new(AtomicU8::new(0));
        let mut worker = SyncWorker::new(
            config.clone(),
            Arc::clone(&client),
            Arc::clone(&clock),
            SyncControl::new(
                Arc::clone(&notify),
                Arc::clone(&pending_trigger),
                Arc::clone(&check_requested),
                Arc::clone(&running),
                Arc::clone(&shared_circuit_open_permanent),
                Arc::clone(&circuit_unblock_requested),
            ),
            Arc::clone(&facts),
            Arc::clone(&recent_error_count),
            browser_custody,
        );
        worker.terminal = terminal;
        worker.waiting_sources = waiting_sources.clone();
        worker.segment_sources = Arc::clone(&segment_sources);
        worker.legacy_refused = Arc::clone(&legacy_refused);
        worker.segment_mutation_lock = Arc::clone(&segment_mutation_lock);
        let imports = import_custody(
            &config,
            &client,
            SyncTrigger {
                notify: notify.clone(),
                pending_trigger: pending_trigger.clone(),
            },
            facts.clone(),
            sleep_inhibit,
        );
        worker.imports = imports.clone();
        let task = tokio::spawn(async move { worker.run().await });
        let abort = task.abort_handle();
        Self {
            imports,
            notify,
            pending_trigger,
            check_requested,
            running,
            facts,
            presenter: Arc::new(Mutex::new(Presenter::default())),
            stale_threshold: config.sync_stale_threshold as f64,
            clock,
            link_facts,
            link_persistence_failures,
            abort,
            task,
            optional_jobs,
            state_dir: config.state_dir(),
            captures_dir: config.captures_dir(),
            config_dir: config.config_dir.clone(),
            shared_circuit_open_permanent,
            circuit_unblock_requested,
            transfer_activity,
            waiting_sources,
            segment_sources,
            legacy_refused,
            segment_mutation_lock,
        }
    }

    pub(crate) fn waiting_sources_registry(&self) -> WaitingSourcesRegistry {
        self.waiting_sources.clone()
    }

    pub(crate) fn segment_mutation_lock(&self) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(&self.segment_mutation_lock)
    }

    pub(crate) fn facts_handle(&self) -> Arc<Mutex<SyncFacts>> {
        Arc::clone(&self.facts)
    }

    pub(crate) fn segment_sources_handle(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.segment_sources)
    }

    pub fn trigger(&self) {
        self.pending_trigger.store(true, Ordering::Release);
        self.notify.notify_one();
    }

    pub fn import_handle(&self) -> crate::import::ImportHandle {
        self.imports.clone()
    }

    /// Only actual source notifications enter here. The generic wake can be
    /// coalesced, replayed, or unrelated to a segment.
    pub(crate) fn local_seals(&self, client: Arc<UploadClient>) -> LocalSeals {
        LocalSeals {
            client,
            facts: Arc::clone(&self.facts),
            sources: Arc::clone(&self.segment_sources),
        }
    }

    pub fn trigger_handle(&self) -> SyncTrigger {
        SyncTrigger {
            notify: Arc::clone(&self.notify),
            pending_trigger: Arc::clone(&self.pending_trigger),
        }
    }

    fn fresh_check(&self) -> FreshCheck {
        FreshCheck {
            notify: Arc::clone(&self.notify),
            requested: Arc::clone(&self.check_requested),
        }
    }

    pub(crate) fn new_episode_handle(&self) -> NewEpisode {
        NewEpisode {
            imports: self.imports.clone(),
            facts: Arc::clone(&self.facts),
            presenter: Arc::clone(&self.presenter),
            clock: Arc::clone(&self.clock),
            fresh_check: self.fresh_check(),
        }
    }

    pub(crate) fn reset_handle(&self) -> SyncResetHandle {
        SyncResetHandle {
            imports: self.imports.clone(),
            presenter: Arc::clone(&self.presenter),
            fresh_check: self.fresh_check(),
            facts: Arc::clone(&self.facts),
            link_facts: self.link_facts.clone(),
            state_dir: self.state_dir.clone(),
            captures_dir: Some(self.captures_dir.clone()),
            config_dir: Some(self.config_dir.clone()),
            shared_circuit_open_permanent: Arc::clone(&self.shared_circuit_open_permanent),
            circuit_unblock_requested: Arc::clone(&self.circuit_unblock_requested),
            clock: Arc::clone(&self.clock),
            stale_threshold: self.stale_threshold,
            transfer_activity: Some(Arc::clone(&self.transfer_activity)),
            waiting_sources: self.waiting_sources.clone(),
            segment_sources: Arc::clone(&self.segment_sources),
            legacy_refused: Arc::clone(&self.legacy_refused),
        }
    }

    pub fn sampler_handle(&self) -> SyncSampler {
        SyncSampler {
            imports: self.imports.clone(),
            facts: Arc::clone(&self.facts),
            clock: Arc::clone(&self.clock),
            stale_threshold: self.stale_threshold,
            poison_reports: Arc::new(AtomicUsize::new(0)),
            link_facts: self.link_facts.clone(),
            presenter: Arc::clone(&self.presenter),
            fresh_check: self.fresh_check(),
            state_dir: Some(self.state_dir.clone()),
            transfer_activity: Some(Arc::clone(&self.transfer_activity)),
            waiting_sources: self.waiting_sources.clone(),
            segment_sources: Arc::clone(&self.segment_sources),
            legacy_refused: Arc::clone(&self.legacy_refused),
        }
    }

    pub async fn shutdown(mut self, timeout: Duration) -> Result<(), tokio::task::JoinError> {
        self.optional_jobs.shutdown();
        self.running.store(false, Ordering::Release);
        self.notify.notify_one();
        // Never cancel the shared UploadClient here: the walker may still complete its pass.
        match tokio::time::timeout(timeout, &mut self.task).await {
            Ok(result) => result,
            Err(_) => {
                self.abort.abort();
                match self.task.await {
                    Err(error) if error.is_cancelled() => Ok(()),
                    result => result,
                }
            }
        }
    }

    pub fn health(&self) -> SyncHealth {
        self.sampler_handle().health()
    }

    pub fn progress(&self) -> String {
        self.sampler_handle().progress()
    }

    pub fn link_persistence_failure_count(&self) -> usize {
        self.link_persistence_failures.load(Ordering::Acquire)
    }
}

#[derive(Clone)]
pub(crate) struct SyncResetHandle {
    imports: crate::import::ImportHandle,
    presenter: Arc<Mutex<Presenter>>,
    fresh_check: FreshCheck,
    clock: Arc<dyn Clock + Send + Sync>,
    stale_threshold: f64,
    facts: Arc<Mutex<SyncFacts>>,
    link_facts: LinkFacts,
    state_dir: PathBuf,
    captures_dir: Option<PathBuf>,
    config_dir: Option<PathBuf>,
    shared_circuit_open_permanent: Arc<AtomicBool>,
    circuit_unblock_requested: Arc<AtomicBool>,
    transfer_activity: Option<Arc<crate::transfer_activity::TransferActivityTracker>>,
    waiting_sources: WaitingSourcesRegistry,
    segment_sources: Arc<Mutex<Vec<String>>>,
    legacy_refused: Arc<Mutex<HashSet<PathBuf>>>,
}

impl SyncResetHandle {
    pub(crate) fn sampler_handle(&self) -> SyncSampler {
        SyncSampler {
            imports: self.imports.clone(),
            facts: self.facts.clone(),
            clock: self.clock.clone(),
            stale_threshold: self.stale_threshold,
            poison_reports: Arc::new(AtomicUsize::new(0)),
            link_facts: self.link_facts.clone(),
            presenter: self.presenter.clone(),
            fresh_check: self.fresh_check.clone(),
            state_dir: Some(self.state_dir.clone()),
            transfer_activity: self.transfer_activity.clone(),
            waiting_sources: self.waiting_sources.clone(),
            segment_sources: Arc::clone(&self.segment_sources),
            legacy_refused: Arc::clone(&self.legacy_refused),
        }
    }

    pub(crate) fn reset_association_blockers(&self) {
        self.reset(false);
    }

    #[cfg(feature = "spl2")]
    pub(crate) fn stage_from_vacant_slot(&self) {
        // There was no previous owner. Only the local segment sample carries
        // through to the question. All association facts are still cleared.
        self.reset(true);
    }

    /// The owner said yes. The time spent on the question isn't time spent failing
    /// to reach the journal.
    pub(crate) fn pairing_confirmed(&self) {
        self.facts
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .episode_started = Some(self.clock.wall_seconds());
    }

    fn reset(&self, keep_local_segments: bool) {
        self.shared_circuit_open_permanent
            .store(false, Ordering::Release);
        self.circuit_unblock_requested
            .store(true, Ordering::Release);
        self.link_facts.clear_terminal_revocation();
        self.legacy_refused
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
        {
            let mut facts = self.facts.lock().unwrap_or_else(|p| p.into_inner());
            if !keep_local_segments {
                self.segment_sources
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clear();
                facts.pending_confirmed = None;
            }
            facts.link = Some(self.link_facts.snapshot());
            facts.last_error_class = None;
            facts.last_error_code = None;
            facts.last_successful_contact = None;
            facts.last_successful_sync = None;
            facts.imports = None;
            facts.in_progress = false;
            facts.other_waiting = 0;
            facts.waiting_sources.clear();
            facts.active_transfer_until = None;
            facts.progress.clear();
            facts.episode_started = Some(self.clock.wall_seconds());
            facts.last_check_failed = false;
            facts.has_held_segments = match (&self.captures_dir, &self.config_dir) {
                (Some(captures_dir), Some(config_dir)) => {
                    let (cur_id, cur_pair) =
                        crate::private_link::current_identity_and_pairing_from_config(config_dir);
                    !collect_held_segments(captures_dir, cur_id.as_deref(), cur_pair.as_deref())
                        .is_empty()
                }
                _ => false,
            };
            facts.holds_uncounted = false;
            facts.has_refused = facts.has_held_segments;
            if let Err(error) = crate::sync_health::save_facts(&self.state_dir, &facts) {
                tracing::warn!(%error, "Failed to persist cleared sync facts during association reset");
            }
        }
        self.imports.publish_status();
    }

    #[cfg(test)]
    pub(crate) fn new_for_test(
        facts: Arc<Mutex<SyncFacts>>,
        link_facts: LinkFacts,
        state_dir: PathBuf,
    ) -> Self {
        Self {
            imports: crate::import::ImportHandle::default(),
            presenter: Arc::default(),
            fresh_check: FreshCheck::default(),
            clock: Arc::new(crate::run::SystemClock::new()),
            stale_threshold: 600.0,
            facts,
            link_facts,
            state_dir,
            captures_dir: None,
            config_dir: None,
            shared_circuit_open_permanent: Arc::new(AtomicBool::new(false)),
            circuit_unblock_requested: Arc::new(AtomicBool::new(false)),
            transfer_activity: None,
            waiting_sources: WaitingSourcesRegistry::default(),
            segment_sources: Arc::new(Mutex::new(Vec::new())),
            legacy_refused: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_imports_for_test(mut self, imports: crate::import::ImportHandle) -> Self {
        self.imports = imports;
        self
    }

    #[cfg(test)]
    pub(crate) fn waiting_sources_for_test(&self) -> &WaitingSourcesRegistry {
        &self.waiting_sources
    }

    #[cfg(test)]
    pub(crate) fn circuit_unblock_requested(&self) -> &Arc<AtomicBool> {
        &self.circuit_unblock_requested
    }

    #[cfg(test)]
    pub(crate) fn shared_circuit_open_permanent(&self) -> &Arc<AtomicBool> {
        &self.shared_circuit_open_permanent
    }
}

#[derive(Clone)]
pub(crate) struct LocalSeals {
    client: Arc<UploadClient>,
    facts: Arc<Mutex<SyncFacts>>,
    sources: Arc<Mutex<Vec<String>>>,
}

impl LocalSeals {
    pub(crate) fn note(&self, origin: &'static str) {
        let mut facts = self.facts.lock().unwrap_or_else(|p| p.into_inner());
        if self.client.has_capability() {
            return;
        }
        facts.pending_confirmed = facts.pending_confirmed.and_then(|n| n.checked_add(1));
        let mut sources = self.sources.lock().unwrap_or_else(|p| p.into_inner());
        if !sources.iter().any(|s| s == origin) {
            sources.push(origin.to_owned());
        }
    }

    pub(crate) fn terminal(&self, closed: &solstone_terminal::ClosedSegment) {
        if !closed.replayed {
            self.note("terminal");
        }
    }

    pub(crate) fn discard_browsers(&self) {
        let mut facts = self.facts.lock().unwrap_or_else(|p| p.into_inner());
        if self.client.has_capability() {
            return;
        }
        // A discard can remove part of the queue before failing. The old
        // count and browser row are no longer evidence of what is left.
        let mut sources = self.sources.lock().unwrap_or_else(|p| p.into_inner());
        if sources.iter().any(|s| s == "browsers") {
            sources.retain(|s| s != "browsers");
            facts.pending_confirmed = None;
        }
    }
}

#[derive(Clone, Default)]
pub struct SyncTrigger {
    notify: Arc<Notify>,
    pending_trigger: Arc<AtomicBool>,
}

impl SyncTrigger {
    pub fn trigger(&self) {
        self.pending_trigger.store(true, Ordering::Release);
        self.notify.notify_one();
    }
}

struct SyncWorker {
    imports: crate::import::ImportHandle,
    config: Config,
    client: Arc<UploadClient>,
    clock: Arc<dyn Clock + Send + Sync>,
    notify: Arc<Notify>,
    pending_trigger: Arc<AtomicBool>,
    check_requested: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    shared_circuit_open_permanent: Arc<AtomicBool>,
    circuit_unblock_requested: Arc<AtomicBool>,
    facts: Arc<Mutex<SyncFacts>>,
    recent_error_count: Arc<AtomicU8>,
    last_pass: f64,
    last_check: f64,
    started: f64,
    browser_custody: Option<Arc<Mutex<crate::browser::custody::Custody>>>,
    terminal: crate::terminal::TerminalSync,
    link_facts: LinkFacts,
    association: CapturedAssociation,
    consecutive_failures: u32,
    last_error_type: Option<ErrorType>,
    last_error_code: Option<i64>,
    circuit_open: bool,
    circuit_open_permanent: bool,
    circuit_open_since: f64,
    circuit_cooldown: f64,
    last_contact_flush: f64,
    last_review_reconcile: f64,
    revoked_logged: bool,
    draining_shutdown: bool,
    retry_floors: HashMap<PathBuf, f64>,
    /// When a refused segment of the old terminal spool may be sent again.
    legacy_retry: HashMap<PathBuf, f64>,
    legacy_refused: Arc<Mutex<HashSet<PathBuf>>>,
    waiting_sources: WaitingSourcesRegistry,
    segment_sources: Arc<Mutex<Vec<String>>>,
    segment_mutation_lock: Arc<tokio::sync::Mutex<()>>,
    migration_next_at: f64,
    migration_backoff: f64,
    #[cfg(test)]
    fail_next_pass: bool,
}

struct BrowserUploadReservation {
    custody: Arc<Mutex<crate::browser::custody::Custody>>,
    path: PathBuf,
}

impl Drop for BrowserUploadReservation {
    fn drop(&mut self) {
        self.custody
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .release_upload(&self.path);
    }
}

impl SyncWorker {
    fn new(
        config: Config,
        client: Arc<UploadClient>,
        clock: Arc<dyn Clock + Send + Sync>,
        control: SyncControl,
        facts: Arc<Mutex<SyncFacts>>,
        recent_error_count: Arc<AtomicU8>,
        browser_custody: Option<Arc<Mutex<crate::browser::custody::Custody>>>,
    ) -> Self {
        let link_facts = client.link_facts();
        let association = client.capture_association();
        let (last_pass, started) = (clock.monotonic_seconds(), clock.wall_seconds());
        Self {
            imports: crate::import::ImportHandle::default(),
            config,
            client,
            clock,
            notify: control.notify,
            pending_trigger: control.pending_trigger,
            check_requested: control.check_requested,
            running: control.running,
            shared_circuit_open_permanent: control.circuit_open_permanent,
            circuit_unblock_requested: control.circuit_unblock_requested,
            facts,
            recent_error_count,
            last_pass,
            last_check: f64::NEG_INFINITY,
            started,
            browser_custody,
            terminal: crate::terminal::TerminalSync::default(),
            link_facts,
            association,
            consecutive_failures: 0,
            last_error_type: None,
            last_error_code: None,
            circuit_open: false,
            circuit_open_permanent: false,
            circuit_open_since: 0.0,
            circuit_cooldown: CIRCUIT_COOLDOWN_INITIAL,
            last_contact_flush: 0.0,
            last_review_reconcile: f64::NEG_INFINITY,
            revoked_logged: false,
            draining_shutdown: false,
            retry_floors: HashMap::new(),
            legacy_retry: HashMap::new(),
            legacy_refused: Arc::new(Mutex::new(HashSet::new())),
            waiting_sources: WaitingSourcesRegistry::default(),
            segment_sources: Arc::new(Mutex::new(Vec::new())),
            segment_mutation_lock: Arc::new(tokio::sync::Mutex::new(())),
            migration_next_at: f64::NEG_INFINITY,
            migration_backoff: 5.0,
            #[cfg(test)]
            fail_next_pass: false,
        }
    }

    async fn run(&mut self) {
        ensure_cutover(&self.config.state_dir(), &self.config.captures_dir());
        loop {
            let notified = tokio::time::timeout(self.next_wake(), self.notify.notified())
                .await
                .is_ok();
            let completion_pending = self.pending_trigger.swap(false, Ordering::AcqRel);
            let fresh_check = self.check_requested.swap(false, Ordering::AcqRel);
            self.refresh_association();
            if self.circuit_unblock_requested.swap(false, Ordering::AcqRel) {
                self.circuit_open_permanent = false;
                self.shared_circuit_open_permanent
                    .store(false, Ordering::Release);
            }
            if !self.is_running() {
                // A completion can race shutdown. Give the final local segment one bounded
                // reconciliation pass before the walker exits. A paired keyless observer uses
                // v3 ingest normally; an unpaired worker still has no transport to drain.
                if completion_pending && self.client.has_capability() {
                    self.draining_shutdown = true;
                    let _ = self.execute_pass().await;
                    self.draining_shutdown = false;
                }
                break;
            }
            // The pass finishes confirmed segments itself; when the pass is skipped the
            // local finish still runs here, so it runs exactly once per iteration.
            if self.client.is_revoked() {
                if self.client.has_capability() {
                    self.finish_confirmed_locally();
                }
                if !self.revoked_logged {
                    tracing::warn!("Sync refused: observer credential is revoked");
                    self.revoked_logged = true;
                }
                continue;
            }
            self.revoked_logged = false;
            // Pairing is a hard transport prerequisite. Do not turn an
            // unpaired notification into a repeated transient-error log or retry loop.
            if !self.client.has_capability() {
                if completion_pending {
                    self.pending_trigger.store(true, Ordering::Release);
                }
                continue;
            }
            let resumable_due =
                !self.circuit_open_permanent && self.imports.has_resumable_retry_due();
            let probed = self.circuit_open;
            if self.circuit_open && !self.try_probe(fresh_check || resumable_due).await {
                if resumable_due && !self.circuit_open_permanent {
                    self.imports.note_transient_offline();
                }
                self.finish_confirmed_locally();
                continue;
            }
            // A wake from anything but a fresh-check request asks for a pass, as does the
            // pass cadence; otherwise the wake is only for a status check.
            let pass_due = probed
                || completion_pending
                || (notified && !fresh_check)
                || self.clock.monotonic_seconds() - self.last_pass >= PASS_INTERVAL;
            if !pass_due {
                let mut delivered_imports = false;
                if fresh_check || self.check_due() {
                    let err = self.check_journal().await;
                    if fresh_check
                        && err.is_none()
                        && self.association_is_current()
                        && self.is_running()
                        && self.imports.has_deliverable_items()
                    {
                        self.imports.deliver(&self.client, &self.running).await;
                        delivered_imports = true;
                        if let Some(status) = self.imports.take_auth_status() {
                            self.record_failure(Some(ErrorType::Auth), Some(i64::from(status)));
                        }
                    }
                }
                if !delivered_imports
                    && resumable_due
                    && !self.circuit_open_permanent
                    && self.association_is_current()
                    && self.is_running()
                    && self.imports.has_deliverable_items()
                {
                    self.imports.deliver(&self.client, &self.running).await;
                    if let Some(status) = self.imports.take_auth_status() {
                        self.record_failure(Some(ErrorType::Auth), Some(i64::from(status)));
                    }
                }
                if (self.imports.has_review_items()
                    || self.imports.has_unresolved_recent_receipts())
                    && self.clock.monotonic_seconds() - self.last_review_reconcile
                        >= REVIEW_RECONCILE_INTERVAL
                {
                    self.last_review_reconcile = self.clock.monotonic_seconds();
                    self.imports
                        .reconcile_reviews(&self.client, &self.running)
                        .await;
                    if let Some(status) = self.imports.take_auth_status() {
                        self.record_failure(Some(ErrorType::Auth), Some(i64::from(status)));
                    }
                }
                continue;
            }
            if completion_pending {
                self.draining_shutdown = true;
            }
            self.last_pass = self.clock.monotonic_seconds();
            let pass_res = self.execute_pass().await;
            self.draining_shutdown = false;
            if let Err(error) = pass_res {
                tracing::error!(error, "Sync error");
                continue;
            }
        }
    }

    fn association_is_current(&self) -> bool {
        self.client.association_is_current(&self.association)
    }

    /// Seconds since the journal last answered; unbounded when it never has, or when the
    /// recorded answer is ahead of the clock.
    fn since_heard(&self) -> f64 {
        let contact = self.facts.lock().unwrap().last_successful_contact;
        match contact.map(|contact| self.clock.wall_seconds() - contact) {
            Some(age) if age >= 0.0 => age,
            _ => f64::INFINITY,
        }
    }

    fn since_checked(&self) -> f64 {
        self.clock.monotonic_seconds() - self.last_check
    }

    /// Nothing has been heard from the journal, and nothing asked of it, for a check
    /// interval. An unanswered check waits out a full interval before the next.
    fn check_due(&self) -> bool {
        self.since_heard() >= STATUS_CHECK_INTERVAL && self.since_checked() >= STATUS_CHECK_INTERVAL
    }

    /// Sleep until the next pass or the next status check, whichever comes first. With the
    /// circuit open, the probe's cooldown takes the status check's place. When unpaired,
    /// revoked, or permanently circuit-open, rest for a full pass interval (explicit triggers
    /// still wake immediately via `notify`).
    /// A worker that has heard nothing yet counts from its own start, so starting up never
    /// sends a request by itself: the startup trigger's pass makes the first one.
    fn next_wake(&self) -> Duration {
        if !self.client.has_capability() || self.client.is_revoked() || self.circuit_open_permanent
        {
            return Duration::from_secs_f64(PASS_INTERVAL);
        }
        if self.circuit_open {
            let until_probe =
                self.circuit_cooldown - (self.clock.monotonic_seconds() - self.circuit_open_since);
            if let Some(retry_delay) = self.imports.next_retry_delay() {
                return Duration::from_secs_f64(
                    until_probe
                        .min(retry_delay.as_secs_f64())
                        .clamp(0.05, CIRCUIT_COOLDOWN_MAX),
                );
            }
            return Duration::from_secs_f64(until_probe.clamp(MIN_WAKE, CIRCUIT_COOLDOWN_MAX));
        }
        let until_pass = PASS_INTERVAL - (self.clock.monotonic_seconds() - self.last_pass);
        let quiet_for = self
            .since_heard()
            .min(self.clock.wall_seconds() - self.started)
            .min(self.since_checked());
        let until_check = STATUS_CHECK_INTERVAL - quiet_for;
        let mut wake = until_pass.min(until_check);
        if self.imports.has_review_items() || self.imports.has_unresolved_recent_receipts() {
            let until_review = REVIEW_RECONCILE_INTERVAL
                - (self.clock.monotonic_seconds() - self.last_review_reconcile);
            wake = wake.min(until_review);
        }
        if let Some(retry_delay) = self.imports.next_retry_delay() {
            return Duration::from_secs_f64(
                wake.min(retry_delay.as_secs_f64())
                    .clamp(0.05, PASS_INTERVAL),
            );
        }
        Duration::from_secs_f64(wake.clamp(MIN_WAKE, PASS_INTERVAL))
    }

    /// Asks the journal whether it is there. An answer is heard evidence. A transient failure
    /// only counts toward the circuit: the connection status leaves it to the lease, or to the
    /// link facts when the dial itself failed. A refusal shows at once.
    async fn check_journal(&mut self) -> Option<ErrorType> {
        if !self.association_is_current() {
            return None;
        }
        let captured = self.association.clone();
        let capability = captured.capability.as_ref()?.clone();
        self.last_check = self.clock.monotonic_seconds();
        let outcome = capability.system_status().await;
        if !self.association_is_current() {
            return None;
        }
        match outcome {
            Ok(_) => {
                self.reset_failures();
                self.record_contact(true);
                None
            }
            Err(outcome) => {
                if matches!(outcome, crate::private_link::LinkOutcome::Forbidden)
                    && !self.keyed_http_refusal(Some(403))
                    && !self.client.record_terminal_revocation(&captured, &outcome)
                {
                    return None;
                }
                let err = UploadClient::classify_error(
                    outcome.status_code(),
                    outcome.is_transport_unavailable()
                        || self.keyed_http_refusal(outcome.status_code().map(i64::from)),
                );
                let code = outcome.status_code().map(i64::from);
                if err == ErrorType::Transient {
                    self.last_error_type = Some(err);
                    self.last_error_code = code;
                    self.count_failure(err);
                    // Kept for the no-network rule only: on its own, inside the lease, an
                    // unanswered check still changes nothing.
                    self.facts.lock().unwrap().last_check_failed = true;
                    self.save_health();
                } else {
                    self.record_failure(Some(err), code);
                }
                Some(err)
            }
        }
    }

    fn refresh_association(&mut self) {
        if !self.association_is_current() {
            self.association = self.client.capture_association();
            self.link_facts = self.client.link_facts();
            self.reset_failures();
            self.circuit_open = false;
            self.circuit_open_permanent = false;
            self.circuit_open_since = 0.0;
            self.circuit_cooldown = CIRCUIT_COOLDOWN_INITIAL;
            self.last_contact_flush = 0.0;
            self.last_review_reconcile = f64::NEG_INFINITY;
            self.revoked_logged = false;
            self.retry_floors.clear();
            self.legacy_retry.clear();
            self.legacy_refused
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clear();
            let (current_identity, current_pairing) = self.current_identity_and_pairing();
            let has_held = !collect_held_segments(
                &self.config.captures_dir(),
                current_identity.as_deref(),
                current_pairing.as_deref(),
            )
            .is_empty();
            let mut facts = self.facts.lock().unwrap_or_else(|p| p.into_inner());
            if self.association_is_current() {
                facts.has_held_segments = has_held;
            }
        }
    }

    async fn execute_pass(&mut self) -> Result<(), &'static str> {
        #[cfg(test)]
        if std::mem::take(&mut self.fail_next_pass) {
            return Err("injected pass failure");
        }
        self.sync_pass().await;
        self.takeover_drain().await;
        if self.is_running() {
            self.last_review_reconcile = self.clock.monotonic_seconds();
            self.imports.deliver(&self.client, &self.running).await;
            if let Some(status) = self.imports.take_auth_status() {
                self.record_failure(Some(ErrorType::Auth), Some(i64::from(status)));
            }
        }
        Ok(())
    }

    fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    fn is_active(&self) -> bool {
        self.is_running() || self.draining_shutdown
    }

    fn reserve_browser_segment(&self, path: &Path) -> io::Result<Option<BrowserUploadReservation>> {
        if !crate::browser::is_browser_segment(path) {
            return Ok(None);
        }
        let custody = self
            .browser_custody
            .as_ref()
            .cloned()
            .ok_or_else(|| io::Error::other("browser custody is unavailable"))?;
        if !custody
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .reserve_upload(path)
        {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "browser segment is already reserved",
            ));
        }
        Ok(Some(BrowserUploadReservation {
            custody,
            path: path.to_path_buf(),
        }))
    }

    fn current_identity_and_pairing(&self) -> (Option<String>, Option<String>) {
        self.association
            .capability
            .as_ref()
            .map(|cap| {
                let writer = cap.writer();
                (
                    Some(writer.identity_key().to_string()),
                    Some(writer.pairing_id().to_string()),
                )
            })
            .unwrap_or((None, None))
    }

    fn is_retry_blocked(
        &self,
        segment_dir: &Path,
        current_identity: Option<&str>,
        current_pairing: Option<&str>,
        now: f64,
    ) -> bool {
        if let Some(&floor) = self.retry_floors.get(segment_dir)
            && now < floor
        {
            return true;
        }
        if let Some(retry) = read_retry(segment_dir) {
            let matching = same_pairing(
                retry.identity_key.as_deref(),
                retry.pairing_id.as_deref(),
                current_identity,
                current_pairing,
            );
            if matching && now < retry.next_attempt_after {
                return true;
            }
        }
        false
    }

    async fn try_probe(&mut self, fresh: bool) -> bool {
        self.refresh_association();
        if self.circuit_unblock_requested.swap(false, Ordering::AcqRel) {
            self.circuit_open_permanent = false;
            self.shared_circuit_open_permanent
                .store(false, Ordering::Release);
        }
        if self.circuit_open_permanent {
            self.clear_progress();
            return false;
        }
        let elapsed = self.clock.monotonic_seconds() - self.circuit_open_since;
        if !fresh && elapsed < self.circuit_cooldown {
            self.set_progress(
                solstone_i18n::cardinal(
                    "linux.sync.xsuntilprobe",
                    i64::from((self.circuit_cooldown - elapsed).round_ties_even() as i32),
                    &[],
                ),
                false,
            );
            return false;
        }
        self.set_progress(text!("linux.sync.probingjournal").to_owned(), false);
        if !self.association_is_current() {
            return false;
        }
        let captured = self.association.clone();
        let outcome = if let Some(capability) = captured.capability.as_ref() {
            capability.system_status().await
        } else {
            Err(crate::private_link::LinkOutcome::TransportUnavailable)
        };
        if !self.association_is_current() {
            return false;
        }
        match outcome {
            Ok(_) => {
                let mut facts = self.facts.lock().unwrap();
                if !self.association_is_current() {
                    return false;
                }
                facts.last_successful_contact = Some(self.clock.wall_seconds());
                facts.last_check_failed = false;
                facts.last_error_class = None;
                facts.last_error_code = None;
                self.circuit_open = false;
                self.circuit_open_permanent = false;
                self.shared_circuit_open_permanent
                    .store(false, Ordering::Release);
                self.circuit_open_since = 0.0;
                self.circuit_cooldown = CIRCUIT_COOLDOWN_INITIAL;
                self.consecutive_failures = 0;
                self.recent_error_count.store(0, Ordering::Release);
                self.last_error_type = None;
                self.last_error_code = None;
                drop(facts);
                self.set_progress(text!("linux.sync.syncing").to_owned(), false);
                true
            }
            Err(outcome) => {
                if matches!(outcome, crate::private_link::LinkOutcome::Forbidden)
                    && !self.keyed_http_refusal(Some(403))
                    && !self.client.record_terminal_revocation(&captured, &outcome)
                {
                    return false;
                }
                let previous_cooldown = self.circuit_cooldown;
                let err = UploadClient::classify_error(
                    outcome.status_code(),
                    outcome.is_transport_unavailable()
                        || self.keyed_http_refusal(outcome.status_code().map(i64::from)),
                );
                self.record_failure(Some(err), outcome.status_code().map(i64::from));
                if !self.association_is_current() {
                    return false;
                }
                if self.circuit_open_permanent {
                    self.clear_progress();
                    return false;
                }
                self.circuit_cooldown =
                    (previous_cooldown * CIRCUIT_COOLDOWN_FACTOR).min(CIRCUIT_COOLDOWN_MAX);
                self.circuit_open_since = self.clock.monotonic_seconds();
                self.set_progress(
                    solstone_i18n::cardinal(
                        "linux.sync.probefailednextinxs",
                        i64::from(self.circuit_cooldown.round_ties_even() as i32),
                        &[],
                    ),
                    false,
                );
                false
            }
        }
    }

    async fn sync_pass(&mut self) {
        self.refresh_association();
        self.facts.lock().unwrap().link = self.client.link_fact_state();
        self.finish_confirmed_locally();
        let now = self.clock.wall_seconds();
        ensure_cutover(&self.config.state_dir(), &self.config.captures_dir());
        self.takeover_settle().await;
        if !self.association_is_current() {
            return;
        }
        let (current_identity, current_pairing) = self.current_identity_and_pairing();
        let cutover_segments = load_cutover_segments(&self.config.state_dir());
        let mut segments_by_day = collect_segments(&self.config.captures_dir());
        // Terminal uploads wait until the old install's history has a home.
        if crate::terminal::takeover_state::load(&self.config.state_dir()).uploads_gated() {
            for segments in segments_by_day.values_mut() {
                segments.retain(|segment| !crate::terminal::is_terminal_segment(segment));
            }
            segments_by_day.retain(|_, segments| !segments.is_empty());
        }
        let mut days: Vec<String> = segments_by_day.keys().cloned().collect();
        days.sort_by(|a, b| b.cmp(a));

        self.set_progress(text!("linux.sync.checkingjournal").to_owned(), false);
        let mut pass = PassStatus::default();
        let needs_listing = |dir: &Path, ack: Option<&IngestAck>| {
            segment_rel(dir).is_some_and(|rel| cutover_segments.contains(&rel))
                || ack.is_some_and(|a| {
                    a.identity_key != current_identity.as_deref().unwrap_or_default()
                        || a.pairing_id != current_pairing.as_deref().unwrap_or_default()
                })
        };
        let mut uploaded_in_phase1 = HashSet::new();

        // Phase 1: Direct non-legacy uploads for due segments
        'phase1: for day in &days {
            if !self.is_active() || self.circuit_open {
                pass.stopped = true;
                break 'phase1;
            }
            let segments = segments_by_day.get(day).into_iter().flatten();
            for segment_dir in segments {
                if !self.is_active() || self.circuit_open {
                    pass.stopped = true;
                    break 'phase1;
                }
                if self.is_retry_blocked(
                    segment_dir,
                    current_identity.as_deref(),
                    current_pairing.as_deref(),
                    now,
                ) {
                    continue;
                }
                let ack = read_ack(segment_dir);
                if is_ack_valid(
                    segment_dir,
                    ack.clone(),
                    current_identity.as_deref(),
                    current_pairing.as_deref(),
                ) {
                    continue;
                }
                if needs_listing(segment_dir, ack.as_ref()) {
                    continue;
                }
                if let Ok(files) = eligible_files(segment_dir) {
                    if files.is_empty() {
                        continue;
                    }
                    if files
                        .iter()
                        .all(|file| file.metadata().is_ok_and(|meta| meta.len() == 0))
                    {
                        if quarantine_segment(
                            self.clock.wall_seconds(),
                            segment_dir,
                            "all files zero-byte",
                        ) {
                            let mut facts = self.facts.lock().unwrap_or_else(|p| p.into_inner());
                            if self.association_is_current() {
                                facts.has_held_segments = true;
                            }
                        }
                        continue;
                    }
                }
                let segment_key = segment_dir.file_name().unwrap().to_string_lossy();
                self.set_progress(
                    message!("linux.sync.uploadingx", "segment-key" => segment_key),
                    false,
                );
                match pass.upload(self, day, segment_dir).await {
                    UploadOutcome::Acked => {
                        uploaded_in_phase1.insert(segment_dir.to_path_buf());
                    }
                    UploadOutcome::Bounded => {}
                    UploadOutcome::Stop => break 'phase1,
                    UploadOutcome::Stale => return,
                }
            }
        }

        // Preflight all groups before making the first listing request. One readable,
        // nonempty segment qualifies the group. Recheck each segment after the request.
        if !pass.stopped && !self.circuit_open && self.is_active() {
            let identity = current_identity.as_deref();
            let pairing = current_pairing.as_deref();
            let mut groups = Vec::new();
            for (day, segments) in &segments_by_day {
                for source in [
                    None,
                    Some(crate::browser::SOURCE),
                    Some(crate::terminal::SOURCE),
                ] {
                    let group: Vec<_> = segments
                        .iter()
                        .filter(|dir| segment_source(dir) == source)
                        .collect();
                    if group.iter().any(|&dir| {
                        if uploaded_in_phase1.contains(dir) {
                            return false;
                        }
                        let ack = read_ack(dir);
                        !is_ack_valid(dir, ack.clone(), identity, pairing)
                            && !self.is_retry_blocked(dir, identity, pairing, now)
                            && eligible_files(dir).is_ok_and(|files| !files.is_empty())
                            && needs_listing(dir, ack.as_ref())
                    }) {
                        groups.push((day, source, group));
                    }
                }
            }
            groups.sort_by_key(|(day, source, _)| std::cmp::Reverse((*day, *source)));

            for (day, source, group) in groups {
                if !self.is_active() || self.circuit_open {
                    pass.stopped = true;
                    break;
                }
                self.set_progress(message!("linux.sync.checkingx", "day" => day), false);
                let custody = self.client.fetch_source_day_custody(day, source).await;
                if !self.association_is_current() {
                    return;
                }
                if custody.error_type == Some(ErrorType::Auth) {
                    let code = custody.status_code.map(i64::from);
                    self.record_failure(custody.error_type, code);
                    pass.stop(self.last_error_type, code);
                    break;
                }
                let listing = if custody.error_type.is_none()
                    && custody.proof_available
                    && custody.day_present
                {
                    self.record_contact(false);
                    Some(custody.items)
                } else {
                    None
                };

                for dir in group {
                    if listing.is_some() && uploaded_in_phase1.contains(dir) {
                        continue;
                    }
                    let ack = read_ack(dir);
                    if is_ack_valid(dir, ack.clone(), identity, pairing)
                        || self.is_retry_blocked(dir, identity, pairing, now)
                        || !needs_listing(dir, ack.as_ref())
                    {
                        continue;
                    }

                    if let Some(items) = &listing {
                        match lookup_physical_entries(items, dir).as_slice() {
                            [] => {}
                            [entry] => match segment_custody_proven(dir, entry) {
                                Err(_) => continue,
                                Ok(false) => {}
                                Ok(true) => {
                                    let Ok(_reservation) = self.reserve_browser_segment(dir) else {
                                        continue;
                                    };
                                    match self.client.with_association_current(
                                        &self.association,
                                        || {
                                            self.finish_listed_segment(
                                                day, dir, entry, identity, pairing,
                                            )
                                        },
                                    ) {
                                        None => return,
                                        Some(Ok(())) => self.one_fewer_waiting(),
                                        Some(Err(_)) => {}
                                    }
                                    continue;
                                }
                            },
                            // Multiple physical rows cannot identify the journal's copy.
                            _ => continue,
                        }
                    }

                    // A stopped upload ends this group only. A listing auth failure ends all groups.
                    match pass.upload(self, day, dir).await {
                        UploadOutcome::Acked | UploadOutcome::Bounded => {}
                        UploadOutcome::Stop => break,
                        UploadOutcome::Stale => return,
                    }
                }
            }
        }

        // Phase 3: a status check when nothing was heard from the journal for a check interval.
        // A listing that went unanswered still leaves one due; a transient failed send has
        // already been counted, while a local/client-only refusal pass still needs fresh contact
        // so CONNECTED_LEASE does not age into false Offline.
        if !pass.stopped
            && pass.bounded_type != Some(ErrorType::Transient)
            && !self.circuit_open
            && self.is_active()
            && self.check_due()
        {
            self.check_journal().await;
            if !self.association_is_current() {
                return;
            }
        }

        // An empty pass, including one during the retry interval, cannot
        // turn an unanswered status check into a successful sync.
        if !pass.stopped && self.keyed_association() && self.facts.lock().unwrap().last_check_failed
        {
            pass.stop(self.last_error_type, self.last_error_code);
        }

        let keep_terminal_day = self
            .terminal
            .is_enabled()
            .then(|| crate::segment::timestamp_parts(self.clock.wall_seconds()).0);
        cleanup_empty_capture_dirs(&self.config.captures_dir(), keep_terminal_day.as_deref());

        let waiting_result = collect_waiting_segments(
            &self.config.captures_dir(),
            current_identity.as_deref(),
            current_pairing.as_deref(),
        );
        let has_held_segments = !collect_held_segments(
            &self.config.captures_dir(),
            current_identity.as_deref(),
            current_pairing.as_deref(),
        )
        .is_empty();
        if let Ok(ref waiting) = waiting_result {
            *self
                .segment_sources
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = waiting.sources.clone();
        }
        if !pass.stopped && !self.circuit_open && self.is_active() {
            let pending_count = match waiting_result {
                Ok(waiting) => Some(i64::try_from(waiting.total).unwrap_or(i64::MAX)),
                Err(error) => {
                    tracing::warn!(%error, "Failed to scan captures directory for waiting segments");
                    None
                }
            };
            self.commit_pass_result(
                true,
                pass.bounded_type,
                pass.bounded_code,
                pending_count,
                has_held_segments,
            );
        } else {
            let facts = self.facts.lock().unwrap().clone();
            self.commit_pass_result(
                false,
                pass.error_type.or(facts.last_error_class),
                pass.error_code.or(facts.last_error_code),
                None,
                has_held_segments,
            );
        }
    }

    fn finish_listed_segment(
        &self,
        day: &str,
        dir: &Path,
        entry: &ListingEntry,
        identity: Option<&str>,
        pairing: Option<&str>,
    ) -> io::Result<()> {
        let files = eligible_files(dir)?
            .iter()
            .map(|file| listing_ack_file(file, entry))
            .collect::<io::Result<_>>()?;
        let ack = IngestAck {
            day: day.to_owned(),
            stream: dir
                .parent()
                .and_then(Path::file_name)
                .and_then(|n| n.to_str())
                .unwrap_or("default")
                .to_owned(),
            local_key: dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned(),
            identity_key: identity.unwrap_or_default().to_owned(),
            pairing_id: pairing.unwrap_or_default().to_owned(),
            proof: "listing".to_owned(),
            physical_stream: entry.stream.clone(),
            physical_segment: entry.segment.clone(),
            files,
        };
        write_ack(dir, &ack)?;
        // No upload was sent: the journal's list is what shows it holds this.
        if let Some(journal) = identity {
            self.client.note_delivery(journal);
        }
        remove_retry(dir);
        remove_confirmed_segment(dir, self.browser_custody.as_ref())
    }

    async fn upload_segment(&mut self, day: &str, segment_dir: &Path) -> UploadOutcome {
        if !self.association_is_current() {
            return UploadOutcome::Stale;
        }
        let _seg_lock = Arc::clone(&self.segment_mutation_lock).lock_owned().await;
        let _reservation = match self.reserve_browser_segment(segment_dir) {
            Ok(reservation) => reservation,
            Err(error) => {
                tracing::warn!(%error,"Browser pages are still held");
                self.record_bounded(
                    Some(ErrorType::Client),
                    segment_dir,
                    3600.0,
                    None,
                    None,
                    true,
                );
                return UploadOutcome::Bounded;
            }
        };
        let files = match eligible_files(segment_dir) {
            Ok(files) => files,
            Err(error) => {
                tracing::warn!(%error, path = %segment_dir.display(), "Failed to enumerate segment files");
                self.record_bounded(
                    Some(ErrorType::Client),
                    segment_dir,
                    86400.0,
                    None,
                    None,
                    true,
                );
                return UploadOutcome::Bounded;
            }
        };
        if files.is_empty() {
            return UploadOutcome::Bounded;
        }

        let mut precomputed = Vec::with_capacity(files.len());
        for f in &files {
            let Some(fname) = f.file_name().and_then(|n| n.to_str()) else {
                self.record_bounded(
                    Some(ErrorType::Client),
                    segment_dir,
                    86400.0,
                    None,
                    None,
                    true,
                );
                return UploadOutcome::Bounded;
            };
            let Ok(meta) = f.metadata() else {
                self.record_bounded(
                    Some(ErrorType::Client),
                    segment_dir,
                    86400.0,
                    None,
                    None,
                    true,
                );
                return UploadOutcome::Bounded;
            };
            let Ok(sha) = sha256_file(f) else {
                self.record_bounded(
                    Some(ErrorType::Client),
                    segment_dir,
                    86400.0,
                    None,
                    None,
                    true,
                );
                return UploadOutcome::Bounded;
            };
            precomputed.push((fname.to_string(), meta.len(), sha));
        }

        let key = segment_dir.file_name().unwrap().to_string_lossy();
        let zone = segment_capture_zone(segment_dir);
        let terminal_segment = crate::terminal::is_terminal_segment(segment_dir);
        if terminal_segment {
            self.terminal
                .set_activity(crate::terminal::SyncActivity::Working);
        }
        if crate::browser::is_browser_segment(segment_dir)
            && (files != [segment_dir.join(crate::browser::PAGES_FILENAME)]
                || !fs::symlink_metadata(&files[0]).is_ok_and(|m| m.is_file()))
        {
            return UploadOutcome::Bounded;
        }
        let result = self
            .keep_hearing(self.client.upload_source_segment(
                day,
                &key,
                &files,
                zone.as_ref(),
                segment_source(segment_dir),
            ))
            .await;
        if terminal_segment {
            self.terminal
                .set_activity(crate::terminal::SyncActivity::Idle);
        }
        if result.stale_capability || !self.association_is_current() {
            return UploadOutcome::Stale;
        }

        if result.success {
            if let Some(ref descriptors) = result.file_descriptors {
                let has_received_not_written = descriptors
                    .iter()
                    .any(|d| d.disposition == "received_not_written");
                if verify_receipt(&files, &precomputed, descriptors) {
                    let mut ack_files = Vec::with_capacity(descriptors.len());
                    for desc in descriptors {
                        let file_path = segment_dir.join(&desc.submitted);
                        let Ok(stamp) = file_stamp(&file_path) else {
                            self.record_contact(false);
                            self.record_bounded(
                                None,
                                segment_dir,
                                3600.0,
                                result.status_code,
                                None,
                                false,
                            );
                            return UploadOutcome::Bounded;
                        };
                        ack_files.push(IngestAckFile {
                            submitted: desc.submitted.clone(),
                            written: desc.written.clone(),
                            size: desc.size,
                            sha256: desc.sha256.clone(),
                            disposition: desc.disposition.clone(),
                            stamp,
                        });
                    }
                    let stream = segment_dir
                        .parent()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())
                        .unwrap_or("default")
                        .to_string();
                    let ack = IngestAck {
                        day: day.to_string(),
                        stream,
                        local_key: key.to_string(),
                        identity_key: result.captured_identity_key.clone().unwrap_or_default(),
                        pairing_id: result.captured_pairing_id.clone().unwrap_or_default(),
                        proof: "upload".to_string(),
                        physical_stream: None,
                        physical_segment: None,
                        files: ack_files,
                    };
                    let write_ack_res = self.client.with_association_current(
                        &self.association,
                        || -> io::Result<()> {
                            #[cfg(test)]
                            let write_ack_res = {
                                let mut fault_dir = INGEST_ACK_WRITE_FAULT_DIR.lock().unwrap();
                                if fault_dir.as_ref().is_some_and(|p| p == segment_dir)
                                    || INGEST_ACK_WRITE_FAULT.swap(false, Ordering::SeqCst)
                                {
                                    *fault_dir = None;
                                    Err(io::Error::other("injected ack write fault"))
                                } else {
                                    write_ack(segment_dir, &ack)
                                }
                            };
                            #[cfg(not(test))]
                            let write_ack_res = write_ack(segment_dir, &ack);

                            write_ack_res?;
                            let _ = remove_confirmed_segment(
                                segment_dir,
                                self.browser_custody.as_ref(),
                            );
                            remove_retry(segment_dir);
                            Ok(())
                        },
                    );
                    let Some(write_ack_res) = write_ack_res else {
                        return UploadOutcome::Stale;
                    };
                    if let Err(error) = write_ack_res {
                        tracing::warn!(%error, "Failed to write ingest ack marker");
                        self.retry_floors.insert(
                            segment_dir.to_path_buf(),
                            self.clock.wall_seconds() + 3600.0,
                        );
                        self.record_contact(false);
                        self.record_bounded(
                            None,
                            segment_dir,
                            3600.0,
                            result.status_code,
                            None,
                            false,
                        );
                        return UploadOutcome::Bounded;
                    }
                    self.record_contact(false);
                    self.reset_failures();
                    return UploadOutcome::Acked;
                } else if has_received_not_written {
                    self.record_contact(false);
                    self.record_bounded(
                        None,
                        segment_dir,
                        86400.0,
                        result.status_code,
                        Some("received_not_written".to_string()),
                        true,
                    );
                    return UploadOutcome::Bounded;
                }
            }
            self.record_contact(false);
            self.record_bounded(
                None,
                segment_dir,
                86400.0,
                result.status_code,
                Some("receipt_invalid".to_string()),
                true,
            );
            UploadOutcome::Bounded
        } else {
            if result.status_code == Some(500)
                && result.reason_code.as_deref() == Some("segment_removed")
            {
                let removed = self.client.with_association_current(&self.association, || {
                    if crate::browser::is_browser_segment(segment_dir) {
                        let storage = self
                            .browser_custody
                            .as_ref()
                            .ok_or_else(|| io::Error::other("browser custody is unavailable"))?;
                        storage
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .remove_confirmed_segment(segment_dir)
                    } else {
                        remove_segment_removed(segment_dir)
                    }
                });
                let Some(removed) = removed else {
                    return UploadOutcome::Stale;
                };
                if removed.is_err() {
                    self.retry_floors.insert(
                        segment_dir.to_path_buf(),
                        self.clock.wall_seconds() + 3600.0,
                    );
                }
                self.record_contact(false);
                self.reset_failures();
                return UploadOutcome::Acked;
            }
            if result.is_local_failure && result.status_code == Some(413) {
                self.record_bounded(
                    Some(ErrorType::Client),
                    segment_dir,
                    86400.0,
                    Some(413),
                    result.reason_code,
                    true,
                );
                return UploadOutcome::Bounded;
            }
            self.last_error_type = result.error_type;
            self.last_error_code = result.status_code.map(i64::from);
            if self.client.is_revoked() {
                self.record_failure(result.error_type, result.status_code.map(i64::from));
                return UploadOutcome::Stop;
            }
            if result.status_code == Some(409)
                && let Some(ref code) = result.reason_code
                && (code == "pairing_identity_unavailable" || code == "foreign_stream_binding")
            {
                self.consecutive_failures += 1;
                self.recent_error_count
                    .store(self.consecutive_failures.min(99) as u8, Ordering::Release);
                if self.consecutive_failures >= CIRCUIT_THRESHOLD_TRANSIENT {
                    self.circuit_open = true;
                    self.circuit_open_since = self.clock.monotonic_seconds();
                    self.circuit_cooldown = CIRCUIT_COOLDOWN_INITIAL;
                }
                return UploadOutcome::Stop;
            }
            if matches!(
                result.error_type,
                Some(ErrorType::Auth | ErrorType::Incompatible)
            ) {
                self.record_failure(result.error_type, result.status_code.map(i64::from));
                return UploadOutcome::Stop;
            }
            if result.status_code == Some(413) {
                self.record_contact(false);
                self.record_bounded(
                    Some(ErrorType::Client),
                    segment_dir,
                    86400.0,
                    Some(413),
                    result.reason_code,
                    true,
                );
                return UploadOutcome::Bounded;
            }
            if matches!(result.status_code, Some(400..=425)) {
                let refused = !matches!(result.status_code, Some(401 | 403 | 408 | 425 | 429));
                self.record_contact(false);
                self.record_bounded(
                    Some(ErrorType::Client),
                    segment_dir,
                    86400.0,
                    result.status_code,
                    result.reason_code,
                    refused,
                );
                return UploadOutcome::Bounded;
            }
            if result.status_code.is_some_and(|s| s >= 500) && result.reason_code.is_some() {
                let bound = 3600.0;
                self.record_bounded(
                    Some(ErrorType::Transient),
                    segment_dir,
                    bound,
                    result.status_code,
                    result.reason_code,
                    false,
                );
                return UploadOutcome::Bounded;
            }
            self.record_failure(result.error_type, result.status_code.map(i64::from));
            if self.circuit_open {
                UploadOutcome::Stop
            } else {
                UploadOutcome::Bounded
            }
        }
    }

    fn record_bounded(
        &mut self,
        error_type: Option<ErrorType>,
        segment_dir: &Path,
        bound_seconds: f64,
        status_code: Option<u16>,
        reason_code: Option<String>,
        refused: bool,
    ) {
        if !self.association_is_current() {
            return;
        }
        let now = self.clock.wall_seconds();
        let current_retry = read_retry(segment_dir);
        let (current_identity, current_pairing) = self.current_identity_and_pairing();
        let same_failure = current_retry.as_ref().is_some_and(|r| {
            r.status_code == status_code
                && r.reason_code == reason_code
                && r.identity_key == current_identity
                && r.pairing_id == current_pairing
        });
        let identical_count = if same_failure {
            current_retry.as_ref().map_or(1, |r| r.identical_count + 1)
        } else {
            1
        };

        let actual_bound =
            if bound_seconds == 86400.0 || reason_code.as_deref() == Some("received_not_written") {
                86400.0
            } else if reason_code.as_deref() == Some("retryable")
                || reason_code.as_deref() == Some("journal_write_failed")
            {
                3600.0
            } else if identical_count >= 3 {
                86400.0
            } else {
                bound_seconds
            };

        let retry = IngestRetry {
            retry_version: 1,
            next_attempt_after: now + actual_bound,
            last_attempt_at: now,
            identical_count,
            status_code,
            reason_code,
            identity_key: current_identity,
            pairing_id: current_pairing,
            refused,
        };
        let mut held_changed = false;
        if let Err(error) = write_retry(segment_dir, &retry) {
            tracing::warn!(%error, path = %segment_dir.display(), "Failed to write ingest retry marker");
            self.retry_floors
                .insert(segment_dir.to_path_buf(), now + actual_bound);
        } else if is_refused_retry(&retry) {
            let mut facts = self.facts.lock().unwrap();
            if self.association_is_current() && !facts.has_held_segments {
                facts.has_held_segments = true;
                held_changed = true;
            }
        }

        if let Some(err) = error_type {
            self.last_error_type = Some(err);
            self.last_error_code = status_code.map(i64::from);
            let mut facts = self.facts.lock().unwrap();
            if !self.association_is_current() {
                return;
            }
            facts.last_error_class = Some(err);
            facts.last_error_code = status_code.map(i64::from);
            drop(facts);
            self.save_health();
        } else if held_changed {
            self.save_health();
        }
    }

    fn finish_confirmed_locally(&self) {
        // Scanning a large held backlog must not pin the owner/health locks.
        let segments_by_day = collect_segments(&self.config.captures_dir());
        let (current_identity, current_pairing) = self.current_identity_and_pairing();
        for segments in segments_by_day.values() {
            for segment_dir in segments {
                let finish = || {
                    let _reservation = match self.reserve_browser_segment(segment_dir) {
                        Ok(reservation) => reservation,
                        Err(_) => return,
                    };
                    let ack = read_ack(segment_dir);
                    if is_ack_valid(
                        segment_dir,
                        ack,
                        current_identity.as_deref(),
                        current_pairing.as_deref(),
                    ) {
                        let _ =
                            remove_confirmed_segment(segment_dir, self.browser_custody.as_ref());
                    } else {
                        let Ok(entries) = fs::read_dir(segment_dir) else {
                            return;
                        };
                        let mut all_bookkeeping = true;
                        for entry in entries {
                            let Ok(entry) = entry else {
                                all_bookkeeping = false;
                                break;
                            };
                            let Ok(meta) = entry.metadata() else {
                                all_bookkeeping = false;
                                break;
                            };
                            if meta.is_dir() {
                                all_bookkeeping = false;
                                break;
                            }
                            let name = entry.file_name();
                            if !is_bookkeeping_file(&name.to_string_lossy()) {
                                all_bookkeeping = false;
                                break;
                            }
                        }
                        if all_bookkeeping {
                            let _ = remove_confirmed_segment(
                                segment_dir,
                                self.browser_custody.as_ref(),
                            );
                        }
                    }
                };
                if self
                    .client
                    .with_association_current(&self.association, finish)
                    .is_none()
                {
                    return;
                }
            }
        }
    }

    /// Runs a long send while still checking on the journal, so a large upload is never
    /// mistaken for a silent journal. Only answers are recorded here; the send's own
    /// outcome carries any failure.
    async fn keep_hearing<F: std::future::Future>(&self, work: F) -> F::Output {
        tokio::pin!(work);
        let interval = Duration::from_secs_f64(STATUS_CHECK_INTERVAL);
        loop {
            tokio::select! {
                output = &mut work => return output,
                () = tokio::time::sleep(interval) => {}
            }
            let Some(capability) = self.client.capability() else {
                return work.await;
            };
            let check = capability.system_status();
            tokio::pin!(check);
            let answered = tokio::select! {
                output = &mut work => return output,
                outcome = &mut check => outcome.is_ok(),
            };
            if answered {
                let mut facts = self.facts.lock().unwrap();
                if self.association_is_current() {
                    facts.last_successful_contact = Some(self.clock.wall_seconds());
                    facts.last_check_failed = false;
                }
                drop(facts);
                self.save_health();
            }
        }
    }

    fn record_contact(&mut self, force: bool) {
        {
            let mut facts = self.facts.lock().unwrap();
            if !self.association_is_current() {
                return;
            }
            facts.last_successful_contact = Some(self.clock.wall_seconds());
            facts.last_check_failed = false;
        }
        let mono = self.clock.monotonic_seconds();
        if force || mono - self.last_contact_flush >= CONTACT_FLUSH_INTERVAL {
            self.last_contact_flush = mono;
            self.save_health();
        }
    }

    /// Walks the count down as each segment goes in. Only the recount at the end of the
    /// pass can say none are left, since new ones may have sealed since the last.
    fn one_fewer_waiting(&self) {
        let mut facts = self.facts.lock().unwrap();
        if self.association_is_current() {
            facts.pending_confirmed = facts
                .pending_confirmed
                .map(|n| if n > 1 { n - 1 } else { n });
        }
    }

    // A protected endpoint may refuse one request while the pairing
    // remains valid. Keep the HTTP status and use the retry cooldown.
    fn keyed_http_refusal(&self, status: Option<i64>) -> bool {
        status == Some(403) && self.keyed_association()
    }

    fn keyed_association(&self) -> bool {
        self.association
            .capability
            .as_ref()
            .is_some_and(|cap| cap.keyed())
    }

    fn record_failure(&mut self, error_type: Option<ErrorType>, status_code: Option<i64>) {
        let Some(error_type) = error_type else { return };
        let error_type = if error_type == ErrorType::Auth && self.keyed_http_refusal(status_code) {
            ErrorType::Transient
        } else {
            error_type
        };
        let mut facts = self.facts.lock().unwrap();
        if !self.association_is_current() {
            return;
        }
        self.last_error_type = Some(error_type);
        self.last_error_code = status_code;
        facts.last_error_class = Some(error_type);
        facts.last_error_code = status_code;
        facts.pending_confirmed = None;
        drop(facts);
        self.count_failure(error_type);
        self.save_health();
    }

    fn count_failure(&mut self, error_type: ErrorType) {
        if error_type == ErrorType::Client {
            return;
        }
        self.consecutive_failures += 1;
        self.recent_error_count
            .store(self.consecutive_failures.min(99) as u8, Ordering::Release);
        if self.consecutive_failures >= self.circuit_threshold() {
            self.circuit_open = true;
            let is_perm = error_type == ErrorType::Auth && self.client.is_revoked();
            self.circuit_open_permanent = is_perm;
            if is_perm {
                self.shared_circuit_open_permanent
                    .store(true, Ordering::Release);
            }
            self.circuit_open_since = self.clock.monotonic_seconds();
            self.circuit_cooldown = CIRCUIT_COOLDOWN_INITIAL;
        }
    }

    fn reset_failures(&mut self) {
        self.consecutive_failures = 0;
        self.last_error_type = None;
        self.last_error_code = None;
        self.recent_error_count.store(0, Ordering::Release);
    }

    fn commit_pass_result(
        &mut self,
        success: bool,
        error_type: Option<ErrorType>,
        status_code: Option<i64>,
        pending_count: Option<i64>,
        has_held_segments: bool,
    ) {
        let mut facts = self.facts.lock().unwrap();
        if !self.association_is_current() {
            return;
        }
        let tracker = self.client.transfer_activity();
        facts.in_progress = tracker.in_flight() > 0;
        facts.active_transfer_until = tracker.active_transfer_until();
        facts.has_held_segments = has_held_segments;
        facts.progress.clear();
        if success && error_type.is_none() {
            let now = self.clock.wall_seconds();
            // A pass that heard nothing from the journal has nothing new to date, so the
            // sync time ("last delivery", "up to date at") is the journal's last answer.
            let contact = *facts.last_successful_contact.get_or_insert(now);
            facts.last_successful_sync = Some(contact);
            facts.last_error_class = None;
            facts.last_error_code = None;
            facts.pending_confirmed = pending_count;
            self.consecutive_failures = 0;
            self.recent_error_count.store(0, Ordering::Release);
            self.last_error_type = None;
            self.last_error_code = None;
        } else if success {
            // Bounded refusal or bounded transient 5xx without stopping the pass:
            // keep the freshly recounted waiting total instead of forcing unconfirmed.
            facts.pending_confirmed = pending_count;
            facts.last_error_class = error_type;
            facts.last_error_code = status_code;
            self.last_error_type = error_type;
            self.last_error_code = status_code;
        } else {
            facts.pending_confirmed = None;
            facts.last_error_class = error_type;
            facts.last_error_code = status_code;
            self.last_error_type = error_type;
            self.last_error_code = status_code;
        }
        self.last_contact_flush = self.clock.monotonic_seconds();
        drop(facts);
        self.save_health();
    }

    fn circuit_threshold(&self) -> u32 {
        match self.last_error_type {
            Some(ErrorType::Auth | ErrorType::Incompatible) => CIRCUIT_THRESHOLD_AUTH,
            Some(ErrorType::Client) => 0,
            _ => CIRCUIT_THRESHOLD_TRANSIENT,
        }
    }

    fn set_progress(&self, progress: String, in_progress: bool) {
        let mut facts = self.facts.lock().unwrap();
        if !self.association_is_current() {
            return;
        }
        facts.progress = progress;
        facts.in_progress = in_progress;
        drop(facts);
        self.save_health();
    }

    fn clear_progress(&self) {
        self.set_progress(String::new(), false);
    }

    fn save_health(&self) {
        let state_dir = self.config.state_dir();
        let now_ms = (self.clock.wall_seconds() * 1000.0).round() as i64;
        let sampled = self.waiting_sources.sample_with_refused(
            now_ms,
            Some(&state_dir),
            &self.legacy_refused,
        );
        let seg_sources = self
            .segment_sources
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let merged_sources = merge_waiting_sources(&seg_sources, &sampled.other_sources);
        let tracker = self.client.transfer_activity();
        let in_flight = tracker.in_flight() > 0;
        let active_until = tracker.active_transfer_until();

        let mut facts = self.facts.lock().unwrap();
        if !self.association_is_current() {
            return;
        }
        facts.link = Some(self.link_facts.snapshot());
        facts.other_waiting = sampled.other_waiting;
        facts.waiting_sources = merged_sources;
        facts.holds_uncounted = sampled.holds_uncounted;
        let imports_refused = facts
            .imports
            .as_ref()
            .is_some_and(|i| i.needs_attention > 0 || i.store_error);
        facts.has_refused = facts.has_held_segments || sampled.has_refused || imports_refused;
        facts.in_progress = in_flight;
        facts.active_transfer_until = active_until;
        if let Err(error) = save_facts(&state_dir, &facts) {
            tracing::warn!(%error, "Failed to save sync health");
        }
    }

    #[cfg(test)]
    pub(crate) async fn cleanup_synced_segments(&mut self) {
        self.sync_pass().await;
    }
}

fn file_stamp(path: &Path) -> io::Result<IngestAckFileStamp> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(path)?;
    Ok(IngestAckFileStamp {
        dev: meta.dev(),
        ino: meta.ino(),
        size: meta.len(),
        mtime_ns: meta
            .mtime()
            .saturating_mul(1_000_000_000)
            .saturating_add(meta.mtime_nsec()),
    })
}

pub(crate) fn is_bookkeeping_file(name: &str) -> bool {
    name == METADATA_FILENAME
        || name == crate::recovery::CAPTURE_ZONE_FILENAME
        || name == INGEST_ACK_FILENAME
        || name == INGEST_RETRY_FILENAME
        || name == SERVER_KEY_FILENAME
        || name == crate::browser::custody::PERIOD_FILE
        || name == crate::browser::custody::RECEIPTS_FILE
        || (name.starts_with('.') && name.ends_with(".tmp"))
        || name.starts_with(".ingest_retry.json.tmp.")
}

fn listing_ack_file(file: &Path, entry: &ListingEntry) -> io::Result<IngestAckFile> {
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::other("non-utf8 file name"))?;
    let remote = unique_listing_file(entry, name)
        .ok_or_else(|| io::Error::other("file absent from custody listing"))?;
    // Keep the journal's identity: local bytes can change after the listing check.
    Ok(IngestAckFile {
        submitted: name.to_owned(),
        written: remote.name.clone().unwrap_or_else(|| name.to_owned()),
        size: remote
            .size
            .ok_or_else(|| io::Error::other("size absent from custody listing"))?,
        sha256: remote
            .sha256
            .as_ref()
            .ok_or_else(|| io::Error::other("hash absent from custody listing"))?
            .to_ascii_lowercase(),
        disposition: remote
            .status
            .clone()
            .ok_or_else(|| io::Error::other("disposition absent from custody listing"))?,
        stamp: file_stamp(file)?,
    })
}

fn remove_confirmed_segment(
    dir: &Path,
    browser_custody: Option<&Arc<Mutex<crate::browser::custody::Custody>>>,
) -> io::Result<()> {
    let result = (|| -> io::Result<()> {
        let browser_segment = crate::browser::is_browser_segment(dir);
        let files = eligible_files(dir)?;
        let ack = read_ack(dir);
        if let Some(ack) = ack.as_ref()
            && ack.proof == "listing"
            && !ack_physical_coordinates_match(dir, ack)
        {
            let _ = fs::remove_file(dir.join(INGEST_ACK_FILENAME));
            return Err(io::Error::other(
                "listing acknowledgment physical identity changed",
            ));
        }
        let matches = |file: &Path| {
            let Some(ack) = ack.as_ref() else {
                return false;
            };
            let name = file.file_name().and_then(|name| name.to_str());
            ack.local_key == dir.file_name().unwrap_or_default().to_string_lossy()
                && ack.files.iter().any(|proof| {
                    Some(proof.submitted.as_str()) == name
                        && if ack.proof == "listing" {
                            proof.disposition == "present" || proof.disposition == "processed"
                        } else {
                            proof.disposition == "written" || proof.disposition == "already_held"
                        }
                        && file.metadata().is_ok_and(|meta| meta.len() == proof.size)
                        && sha256_file(file).is_ok_and(|sha| sha == proof.sha256)
                })
        };
        // A fresh stamp can belong to bytes replaced during upload. Rehash every
        // payload before removing any, and again directly before each unlink.
        if !files.iter().all(|file| matches(file)) {
            let _ = fs::remove_file(dir.join(INGEST_ACK_FILENAME));
            return Err(io::Error::other(
                "local payload no longer matches ingest acknowledgment",
            ));
        }
        if browser_segment {
            let Some(custody) = browser_custody else {
                return Err(io::Error::other("browser custody is unavailable"));
            };
            let mut custody = custody
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if files != [dir.join(crate::browser::PAGES_FILENAME)] || !matches(&files[0]) {
                return Err(io::Error::other("browser payload changed before removal"));
            }
            return custody.remove_confirmed_segment(dir);
        }
        for file in files {
            if !matches(&file) {
                let _ = fs::remove_file(dir.join(INGEST_ACK_FILENAME));
                return Err(io::Error::other("local payload changed before removal"));
            }
            fs::remove_file(file)?;
        }
        let period_path = dir.join(crate::browser::custody::PERIOD_FILE);
        let receipts_path = dir.join(crate::browser::custody::RECEIPTS_FILE);
        let ack_path = dir.join(INGEST_ACK_FILENAME);
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path != ack_path
                && path != period_path
                && path != receipts_path
                && fs::metadata(&path)?.is_file()
            {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if is_bookkeeping_file(&name_str) {
                    fs::remove_file(&path)?;
                }
            }
        }
        for path in [&period_path, &ack_path, &receipts_path] {
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        // A terminal segment's capture time sits beside it: the zone file goes
        // first, then the directory.
        if crate::terminal::is_terminal_segment(dir) {
            crate::terminal::layout::remove_zone(dir)?;
        }
        fs::remove_dir(dir)?;
        Ok(())
    })();
    if let Err(ref error) = result {
        tracing::error!(%error, path = %dir.display(), "Cleanup failed");
    }
    result
}

fn remove_segment_removed(dir: &Path) -> io::Result<()> {
    let result = (|| -> io::Result<()> {
        if crate::terminal::is_terminal_segment(dir) {
            crate::terminal::layout::remove_zone(dir)?;
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if fs::metadata(&path)?.is_file() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if is_bookkeeping_file(&name_str) {
                    fs::remove_file(&path)?;
                }
            }
        }
        let files = eligible_files(dir)?;
        for file in files {
            fs::remove_file(file)?;
        }
        fs::remove_dir(dir)?;
        Ok(())
    })();
    if let Err(ref error) = result {
        tracing::error!(%error, path = %dir.display(), "Cleanup failed");
    }
    result
}

fn is_ack_valid(
    segment_dir: &Path,
    ack: Option<IngestAck>,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> bool {
    let Some(mut ack) = ack else { return false };
    if let (Some(cur_id), Some(cur_pair)) = (current_identity, current_pairing)
        && (ack.identity_key != cur_id || ack.pairing_id != cur_pair)
    {
        return false;
    }
    let local_name = match segment_dir.file_name().and_then(|n| n.to_str()) {
        Some(name) => name,
        None => return false,
    };
    if ack.local_key != local_name {
        return false;
    }
    if ack.proof == "listing" && !ack_physical_coordinates_match(segment_dir, &ack) {
        return false;
    }
    let Ok(files) = eligible_files(segment_dir) else {
        return false;
    };
    if files.is_empty() {
        return true;
    }
    let mut modified = false;
    for file in &files {
        let Some(fname) = file.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        let Some(ack_file) = ack.files.iter_mut().find(|f| f.submitted == fname) else {
            let _ = fs::remove_file(segment_dir.join(INGEST_ACK_FILENAME));
            return false;
        };
        if ack.proof == "listing" {
            if ack_file.disposition != "present" && ack_file.disposition != "processed" {
                return false;
            }
        } else {
            if ack_file.disposition != "written" && ack_file.disposition != "already_held" {
                return false;
            }
        }
        let Ok(current_stamp) = file_stamp(file) else {
            return false;
        };
        if ack_file.stamp == current_stamp {
            continue;
        }
        let Ok(sha) = sha256_file(file) else {
            return false;
        };
        if sha == ack_file.sha256 && current_stamp.size == ack_file.size {
            ack_file.stamp = current_stamp;
            modified = true;
        } else {
            let _ = fs::remove_file(segment_dir.join(INGEST_ACK_FILENAME));
            return false;
        }
    }
    if modified {
        let _ = write_ack(segment_dir, &ack);
    }
    true
}

fn verify_receipt(
    files: &[PathBuf],
    precomputed: &[(String, u64, String)],
    descriptors: &[FileDescriptor],
) -> bool {
    if files.is_empty()
        || files.len() != descriptors.len()
        || descriptors.len() != precomputed.len()
    {
        return false;
    }
    let mut seen_submitted = HashSet::new();
    for desc in descriptors {
        if !seen_submitted.insert(&desc.submitted) {
            return false;
        }
        let Some((_, expected_size, expected_sha)) = precomputed
            .iter()
            .find(|(name, _, _)| name == &desc.submitted)
        else {
            return false;
        };
        if desc.size != *expected_size {
            return false;
        }
        if &desc.sha256 != expected_sha {
            return false;
        }
        if desc.disposition != "written" && desc.disposition != "already_held" {
            return false;
        }
    }
    true
}

fn write_ack(segment_dir: &Path, ack: &IngestAck) -> io::Result<()> {
    let target = segment_dir.join(INGEST_ACK_FILENAME);
    let text = serde_json::to_string_pretty(ack).map_err(io::Error::other)?;
    let mut bytes = text.into_bytes();
    bytes.push(b'\n');
    crate::private_file::atomic_write_bytes(&target, &bytes)
        .map_err(|err| io::Error::other(err.to_string()))
}

fn read_ack(segment_dir: &Path) -> Option<IngestAck> {
    let path = segment_dir.join(INGEST_ACK_FILENAME);
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
}

fn write_retry(segment_dir: &Path, retry: &IngestRetry) -> io::Result<()> {
    let target = segment_dir.join(INGEST_RETRY_FILENAME);
    let tmp = segment_dir.join(format!(
        "{}.tmp.{}",
        INGEST_RETRY_FILENAME,
        std::process::id()
    ));
    let text = serde_json::to_string_pretty(retry).map_err(io::Error::other)?;
    {
        let mut file = File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    fs::rename(tmp, target)
}

fn read_retry(segment_dir: &Path) -> Option<IngestRetry> {
    let path = segment_dir.join(INGEST_RETRY_FILENAME);
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
}

fn remove_retry(segment_dir: &Path) {
    let path = segment_dir.join(INGEST_RETRY_FILENAME);
    let _ = fs::remove_file(path);
}

fn segment_rel(segment_dir: &Path) -> Option<String> {
    let name = segment_dir.file_name()?.to_str()?;
    let stream_dir = segment_dir.parent()?;
    let stream = stream_dir.file_name()?.to_str()?;
    let day_dir = stream_dir.parent()?;
    let day = day_dir.file_name()?.to_str()?;
    Some(format!("{day}/{stream}/{name}"))
}

fn ensure_cutover(state_dir: &Path, captures_dir: &Path) {
    let synced_days = state_dir.join("synced_days.json");
    let _ = fs::remove_file(synced_days);

    let cutover_path = state_dir.join(INGEST_CUTOVER_FILENAME);
    if !cutover_path.exists() {
        let _ = fs::create_dir_all(state_dir);
        let mut segments = Vec::new();
        let segments_by_day = collect_segments(captures_dir);
        for day_segs in segments_by_day.values() {
            for seg in day_segs {
                if !seg.join(INGEST_ACK_FILENAME).exists()
                    && let Some(rel) = segment_rel(seg)
                {
                    segments.push(rel);
                }
            }
        }
        segments.sort();
        let cutover = IngestCutover { segments };
        if let Ok(text) = serde_json::to_string_pretty(&cutover) {
            let mut bytes = text.into_bytes();
            bytes.push(b'\n');
            let _ = crate::private_file::atomic_write_bytes(&cutover_path, &bytes);
        }
    }
}

fn load_cutover_segments(state_dir: &Path) -> HashSet<String> {
    let cutover_path = state_dir.join(INGEST_CUTOVER_FILENAME);
    fs::read_to_string(cutover_path)
        .ok()
        .and_then(|text| serde_json::from_str::<IngestCutover>(&text).ok())
        .map(|c| c.segments.into_iter().collect())
        .unwrap_or_default()
}

#[cfg(test)]
fn count_unacked_segments(
    captures_dir: &Path,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> u64 {
    collect_waiting_segments(captures_dir, current_identity, current_pairing).map_or(0, |w| w.total)
}

pub(crate) fn eligible_files(segment_dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(segment_dir)? {
        let entry = entry?;
        let path = entry.path();
        if fs::metadata(&path)?.is_file() && !entry.file_name().to_string_lossy().starts_with('.') {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod activity_file_eligibility {
    use super::eligible_files;
    use std::fs;

    #[test]
    fn both_activity_files_stay_eligible_under_their_names() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("120000_1_desktop_activity.jsonl");
        let second = dir.path().join("120000_2_desktop_activity.jsonl");
        fs::write(&first, b"{\"app\":\"A\"}\n").unwrap();
        fs::write(&second, b"{\"app\":\"B\"}\n").unwrap();
        fs::write(
            dir.path().join(".ingest_ack.json"),
            b"{\"pairing_id\":\"nope\"}",
        )
        .unwrap();
        let files = eligible_files(dir.path()).unwrap();
        let names: Vec<_> = files
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![
                "120000_1_desktop_activity.jsonl".to_string(),
                "120000_2_desktop_activity.jsonl".to_string()
            ]
        );
        let blob = fs::read_to_string(&first).unwrap() + &fs::read_to_string(&second).unwrap();
        assert!(!blob.contains("pairing_id"));
        assert!(!blob.contains("identity_key"));
    }
}

fn sha256_file(path: &Path) -> io::Result<String> {
    #[cfg(test)]
    SHA256_CALL_COUNT.fetch_add(1, Ordering::Relaxed);
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 1024 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn segment_custody_proven(segment_dir: &Path, entry: &ListingEntry) -> io::Result<bool> {
    let files = eligible_files(segment_dir)?;
    if files.is_empty() {
        return Ok(false);
    }
    for local in &files {
        let Some(local_name) = local.file_name().and_then(|name| name.to_str()) else {
            return Err(io::Error::other("non-utf8 file name"));
        };
        let Some(remote) = unique_listing_file(entry, local_name) else {
            return Ok(false);
        };
        if !matches!(remote.status.as_deref(), Some("present" | "processed")) {
            return Ok(false);
        }
        let Some(size) = remote.size else {
            return Ok(false);
        };
        let meta = local.metadata()?;
        if meta.len() != size {
            return Ok(false);
        }
        let Some(remote_sha256) = remote.sha256.as_deref() else {
            return Ok(false);
        };
        let local_sha256 = sha256_file(local)?;
        if !local_sha256.eq_ignore_ascii_case(remote_sha256) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn unique_listing_file<'a>(entry: &'a ListingEntry, name: &str) -> Option<&'a ListingFile> {
    let mut matches = entry.files.as_deref()?.iter().filter(|remote| {
        remote.submitted_name.as_deref() == Some(name) || remote.name.as_deref() == Some(name)
    });
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn segment_coordinates(segment_dir: &Path) -> Option<(&str, &str, &str)> {
    let segment = segment_dir.file_name()?.to_str()?;
    let stream_dir = segment_dir.parent()?;
    let stream = stream_dir.file_name()?.to_str()?;
    let day = stream_dir.parent()?.file_name()?.to_str()?;
    Some((day, stream, segment))
}

// A listing acknowledgment stays bound to the day and stream folder it proved.
// Physical fields are recorded only from collided entries, so their absence
// (including every acknowledgment written before they existed) is ordinary.
fn ack_physical_coordinates_match(segment_dir: &Path, ack: &IngestAck) -> bool {
    let Some((day, stream, segment)) = segment_coordinates(segment_dir) else {
        return false;
    };
    ack.day == day
        && ack.stream == stream
        && match (
            ack.physical_stream.as_deref(),
            ack.physical_segment.as_deref(),
        ) {
            (None, None) => true,
            (Some(physical_stream), Some(physical_segment)) => {
                physical_stream == stream && physical_segment == segment
            }
            _ => false,
        }
}

// Collided entries name their physical stream and segment; an ordinary entry's
// key is the physical basename within this day/source listing.
fn physical_entry_matches(segment_dir: &Path, entry: &ListingEntry) -> bool {
    let Some((_, stream, segment)) = segment_coordinates(segment_dir) else {
        return false;
    };
    match (entry.stream.as_deref(), entry.segment.as_deref()) {
        (Some(physical_stream), Some(physical_segment)) => {
            physical_stream == stream && physical_segment == segment
        }
        _ => entry.key.as_deref() == Some(segment),
    }
}

fn lookup_physical_entries<'a>(
    items: &'a [ListingEntry],
    segment_dir: &Path,
) -> Vec<&'a ListingEntry> {
    items
        .iter()
        .filter(|entry| physical_entry_matches(segment_dir, entry))
        .collect()
}

fn quarantine_segment(now: f64, segment_dir: &Path, reason: &str) -> bool {
    let failed = segment_dir.with_file_name(format!(
        "{}.failed",
        segment_dir.file_name().unwrap().to_string_lossy()
    ));
    if let Err(error) = fs::rename(segment_dir, &failed) {
        tracing::error!(%error, path = %segment_dir.display(), "Failed to quarantine");
        return false;
    }
    let stamp = SystemTime::UNIX_EPOCH + Duration::from_secs_f64(now.max(0.0));
    if let Err(error) = File::open(&failed)
        .and_then(|directory| directory.set_times(FileTimes::new().set_modified(stamp)))
    {
        tracing::warn!(%error, path = %failed.display(), "Failed to stamp quarantine time");
    }
    tracing::warn!(path = %failed.display(), reason, "Quarantined segment");
    true
}

#[cfg(test)]
pub(crate) async fn cleanup_synced_day_for_composition(
    config: Config,
    client: Arc<UploadClient>,
    clock: Arc<dyn Clock + Send + Sync>,
    _day: &str,
) -> SyncFacts {
    let facts = Arc::new(Mutex::new(SyncFacts::default()));
    let mut worker = SyncWorker::new(
        config,
        client,
        clock,
        SyncControl::test_new(
            Arc::new(Notify::new()),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(true)),
        ),
        Arc::clone(&facts),
        Arc::new(AtomicU8::new(0)),
        None,
    );
    worker.sync_pass().await;
    facts
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn sorted_dirs(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut paths: Vec<_> = fs::read_dir(root)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    paths.sort();
    Ok(paths)
}

/// Removes empty stream and day folders. While terminal capture is on, today's
/// `_tmux` folder stays: the engine owns it.
fn cleanup_empty_capture_dirs(captures_dir: &Path, keep_terminal_day: Option<&str>) {
    let Ok(day_entries) = sorted_dirs(captures_dir) else {
        return;
    };
    for day_dir in day_entries {
        let keeps_terminal = keep_terminal_day
            .is_some_and(|day| day_dir.file_name().and_then(|name| name.to_str()) == Some(day));
        if let Ok(streams) = sorted_dirs(&day_dir) {
            for stream in streams {
                if keeps_terminal
                    && stream.file_name().and_then(|name| name.to_str())
                        == Some(crate::terminal::STREAM_DIR)
                {
                    continue;
                }
                remove_if_empty(&stream);
            }
        }
        remove_if_empty(&day_dir);
    }
}

fn collect_segments(root: &Path) -> HashMap<String, Vec<PathBuf>> {
    let mut result = HashMap::new();
    for day in sorted_dirs(root).unwrap_or_default().into_iter().rev() {
        let Some(day_name) = day.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        for stream in sorted_dirs(&day).unwrap_or_default() {
            let segments: Vec<_> = sorted_dirs(&stream)
                .unwrap_or_default()
                .into_iter()
                .rev()
                .filter(|path| {
                    let name = path.file_name().unwrap().to_string_lossy();
                    !name.ends_with(".incomplete") && !name.ends_with(".failed")
                })
                // A terminal segment is deliverable once its finalize has
                // completed, so it never goes without its capture time.
                .filter(|path| {
                    !crate::terminal::is_terminal_segment(path)
                        || !crate::terminal::layout::awaiting_capture_time(path)
                })
                .collect();
            if !segments.is_empty() {
                result
                    .entry(day_name.to_owned())
                    .or_insert_with(Vec::new)
                    .extend(segments);
            }
        }
    }
    result
}

/// The journal source a capture segment goes in as: browser periods under their own
/// stream folder are the `browser` source, terminal segments under theirs the
/// `tmux` source; every other stream folder is this device's primary capture.
fn segment_source(segment_dir: &Path) -> Option<&'static str> {
    if crate::browser::is_browser_segment(segment_dir) {
        Some(crate::browser::SOURCE)
    } else if crate::terminal::is_terminal_segment(segment_dir) {
        Some(crate::terminal::SOURCE)
    } else {
        None
    }
}

/// A segment's capture time: terminal segments keep it in the engine's sibling
/// zone file, every other stream inside the segment.
fn segment_capture_zone(segment_dir: &Path) -> Option<crate::recovery::CaptureZone> {
    if crate::terminal::is_terminal_segment(segment_dir) {
        crate::terminal::layout::read_zone(segment_dir)
    } else {
        crate::recovery::read_capture_zone(segment_dir)
    }
}

fn remove_if_empty(path: &Path) {
    if path.is_dir() && fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none()) {
        let _ = fs::remove_dir(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync_health::derive_health;

    use crate::segment::timestamp_parts;
    use crate::{
        private_link::{LinkFactState, start_private_link_session},
        private_link_test_peer::PrivateLinkPeer,
        sync_health::{HealthState, load_facts_with_liveness},
        test_support::{
            DayCustodyFixture, LinkedMockServer, MockServer, MutableClock, day_custody_fixture,
            wait_for_requests,
        },
        upload::ListingFile,
    };
    use serde_json::{Value, json};
    use tracing::instrument::WithSubscriber;

    struct FixedClock {
        wall: f64,
        mono: f64,
    }

    impl Clock for FixedClock {
        fn wall_seconds(&self) -> f64 {
            self.wall
        }

        fn monotonic_seconds(&self) -> f64 {
            self.mono
        }
    }

    #[test]
    fn health_reports_a_delivery_once_the_journal_has_one() {
        let tracker = Arc::new(crate::transfer_activity::TransferActivityTracker::new());
        tracker.deliveries().connected_to("journal");
        let sampler = SyncSampler {
            imports: crate::import::ImportHandle::default(),
            facts: Arc::default(),
            clock: Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
            stale_threshold: 600.0,
            poison_reports: Arc::new(AtomicUsize::new(0)),
            link_facts: LinkFacts::default(),
            presenter: Arc::default(),
            fresh_check: FreshCheck::default(),
            state_dir: None,
            transfer_activity: Some(Arc::clone(&tracker)),
            waiting_sources: WaitingSourcesRegistry::default(),
            segment_sources: Arc::new(Mutex::new(Vec::new())),
            legacy_refused: Arc::new(Mutex::new(HashSet::new())),
        };
        assert!(!sampler.health().delivery_confirmed);
        tracker.deliveries().note("journal");
        assert!(sampler.health().delivery_confirmed);
        assert!(sampler.health_and_facts().0.delivery_confirmed);

        // Screenshots the journal can't take yet are kept back, not counted.
        assert!(!sampler.health().holds_uncounted);
        sampler.waiting_sources.attach_sources(
            crate::obsidian::ObsidianHandle::default(),
            crate::screenshots::ScreenshotsHandle::with_document(
                crate::screenshots::ScreenshotsDocument {
                    mode: crate::screenshots::Mode::On,
                    journal_lists: Some(false),
                    waiting: 3,
                    ..Default::default()
                },
            ),
            crate::folders::FoldersHandle::default(),
            None,
        );
        assert!(sampler.health().holds_uncounted);
        assert!(sampler.health_and_facts().0.holds_uncounted);
    }

    // poisoned sync facts are recovered instead of killing the shell or tick loop.
    #[test]
    fn sampler_recovers_poisoned_facts_lock() {
        let facts = Arc::new(Mutex::new(SyncFacts {
            in_progress: true,
            progress: "1/2".into(),
            last_successful_contact: Some(0.0),
            ..Default::default()
        }));
        let poison = Arc::clone(&facts);
        let _ = std::panic::catch_unwind(move || {
            let _guard = poison.lock().unwrap();
            panic!("poison sampler facts");
        });
        let link_facts = LinkFacts::default();
        link_facts.publish(crate::private_link::LinkFact::CarrierProven);
        link_facts.publish(crate::private_link::LinkFact::ObserverRegistered);
        let sampler = SyncSampler {
            imports: crate::import::ImportHandle::default(),
            facts,
            clock: Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
            stale_threshold: 600.0,
            poison_reports: Arc::new(AtomicUsize::new(0)),
            link_facts,
            presenter: Arc::default(),
            fresh_check: FreshCheck::default(),
            state_dir: None,
            transfer_activity: None,
            waiting_sources: WaitingSourcesRegistry::default(),
            segment_sources: Arc::new(Mutex::new(Vec::new())),
            legacy_refused: Arc::new(Mutex::new(HashSet::new())),
        };
        assert_eq!(sampler.health().dbus, "syncing");
        assert_eq!(sampler.progress(), "1/2");
        assert_eq!(sampler.poison_reports.load(Ordering::Acquire), 1);
    }

    fn entry(name: &str, status: &str, sha: &str) -> ListingEntry {
        ListingEntry {
            key: Some("120000_300".to_owned()),
            stream: None,
            segment: None,
            files: Some(vec![ListingFile {
                submitted_name: None,
                name: Some(name.to_owned()),
                status: Some(status.to_owned()),
                sha256: Some(sha.to_owned()),
                size: Some(6),
            }]),
        }
    }

    fn create_segment(temp: &tempfile::TempDir, name: &str, body: &[u8]) -> PathBuf {
        let segment = temp.path().join("captures/20260101/archon").join(name);
        fs::create_dir_all(&segment).unwrap();
        fs::write(segment.join("screen.webm"), body).unwrap();
        segment
    }

    fn create_test_ack(segment: &Path, key: &str, cur_id: &str, cur_pair: &str) -> IngestAck {
        let files = eligible_files(segment).unwrap_or_default();
        let mut ack_files = Vec::new();
        for f in &files {
            let fname = f.file_name().unwrap().to_str().unwrap();
            let meta = f.metadata().unwrap();
            let sha = sha256_file(f).unwrap();
            let stamp = file_stamp(f).unwrap();
            ack_files.push(IngestAckFile {
                submitted: fname.to_owned(),
                written: fname.to_owned(),
                size: meta.len(),
                sha256: sha,
                disposition: "written".to_owned(),
                stamp,
            });
        }
        IngestAck {
            day: "20260101".to_string(),
            stream: "archon".to_string(),
            local_key: key.to_string(),
            identity_key: cur_id.to_string(),
            pairing_id: cur_pair.to_string(),
            proof: "upload".to_string(),
            physical_stream: None,
            physical_segment: None,
            files: ack_files,
        }
    }

    #[test]
    fn legacy_ingest_ack_stored_key_is_ignored_when_reading() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let ack = create_test_ack(&segment, "120000_300", "identity", "pairing");
        let mut legacy_json = serde_json::to_value(ack).unwrap();
        legacy_json["stored_key"] = serde_json::json!("server-alias");
        fs::write(
            segment.join(INGEST_ACK_FILENAME),
            serde_json::to_vec(&legacy_json).unwrap(),
        )
        .unwrap();

        let restored = read_ack(&segment).unwrap();
        assert_eq!(restored.local_key, "120000_300");
        assert!(
            serde_json::to_value(restored)
                .unwrap()
                .get("stored_key")
                .is_none()
        );
    }

    #[test]
    fn confirmed_cleanup_keeps_replacement_bytes_even_with_a_matching_stamp() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"original");
        let mut ack = create_test_ack(&segment, "120000_300", "", "");
        // The receipt covers the original bytes, but upload completion observes
        // the replacement's stamp before it writes the acknowledgment.
        fs::write(segment.join("screen.webm"), b"replaced").unwrap();
        ack.files[0].stamp = file_stamp(&segment.join("screen.webm")).unwrap();
        write_ack(&segment, &ack).unwrap();
        assert!(is_ack_valid(&segment, read_ack(&segment), None, None));

        assert!(remove_confirmed_segment(&segment, None).is_err());
        assert_eq!(fs::read(segment.join("screen.webm")).unwrap(), b"replaced");
        assert!(!segment.join(INGEST_ACK_FILENAME).exists());
    }

    #[test]
    fn confirmed_cleanup_keeps_all_payload_when_an_unproved_file_appears() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"original");
        let ack = create_test_ack(&segment, "120000_300", "", "");
        write_ack(&segment, &ack).unwrap();
        fs::write(segment.join("mic.flac"), b"new audio").unwrap();

        assert!(remove_confirmed_segment(&segment, None).is_err());
        assert_eq!(fs::read(segment.join("screen.webm")).unwrap(), b"original");
        assert_eq!(fs::read(segment.join("mic.flac")).unwrap(), b"new audio");
    }

    #[test]
    fn confirmed_cleanup_rehashes_listing_proof_and_keeps_a_replacement() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"original");
        let mut ack = create_test_ack(&segment, "120000_300", "", "");
        ack.proof = "listing".to_string();
        ack.files[0].disposition = "processed".to_string();
        write_ack(&segment, &ack).unwrap();
        fs::write(segment.join("screen.webm"), b"replaced").unwrap();

        assert!(remove_confirmed_segment(&segment, None).is_err());
        assert_eq!(fs::read(segment.join("screen.webm")).unwrap(), b"replaced");
    }

    #[test]
    fn listing_ack_keeps_the_journals_hash_if_bytes_change_after_custody_check() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"original");
        let file = segment.join("screen.webm");
        let original_sha = sha256_file(&file).unwrap();
        let mut remote = entry("screen.webm", "present", &original_sha);
        remote.files.as_mut().unwrap()[0].size = Some(fs::metadata(&file).unwrap().len());
        assert!(segment_custody_proven(&segment, &remote).unwrap());
        fs::write(&file, b"replaced").unwrap();

        let mut ack = create_test_ack(&segment, "120000_300", "", "");
        ack.proof = "listing".to_string();
        ack.files = vec![listing_ack_file(&file, &remote).unwrap()];
        assert_eq!(ack.files[0].sha256, original_sha);
        write_ack(&segment, &ack).unwrap();
        assert!(remove_confirmed_segment(&segment, None).is_err());
        assert_eq!(fs::read(file).unwrap(), b"replaced");
    }

    fn custody(items: Vec<Value>) -> Value {
        json!({"day_custody_items": items})
    }

    fn custody_for_day(day: &str, items: Vec<Value>) -> Value {
        json!({"day_custody_day": day, "day_custody_items": items})
    }

    fn listing(key: &str, file_name: &str, status: Option<&str>, sha: &str) -> Value {
        listing_with_size(key, file_name, status, sha, 6)
    }

    fn listing_with_size(
        key: &str,
        file_name: &str,
        status: Option<&str>,
        sha: &str,
        size: u64,
    ) -> Value {
        let mut file = json!({"name": file_name, "sha256": sha});
        file["size"] = json!(size);
        if let Some(status) = status {
            file["status"] = json!(status);
        }
        custody_for_day(
            "20260101",
            vec![json!({"key":key,"observed":true,"files":[file]})],
        )
    }

    async fn test_worker(
        temp: &tempfile::TempDir,
        responses: Vec<(u16, Value)>,
    ) -> (LinkedMockServer, SyncWorker) {
        let server = LinkedMockServer::new(Vec::new()).await;
        for (status, body) in responses {
            if let Some(fixture) = day_custody_fixture(&body) {
                assert_eq!(status, 200, "custody fixtures are reachable responses");
                server.enqueue_day_custody(fixture);
            } else {
                server.enqueue_response(status, body.to_string());
            }
        }
        let config = Config {
            stream: "desktop".to_owned(),
            sync_max_retries: 1,
            sync_retry_delays: vec![0],
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let state_dir = config.state_dir();
        fs::create_dir_all(&state_dir).unwrap();
        let cutover_path = state_dir.join(INGEST_CUTOVER_FILENAME);
        if !cutover_path.exists() {
            fs::write(&cutover_path, b"{\"segments\":[]}\n").unwrap();
        }
        let clock = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 100.0,
        });
        let client = Arc::new(UploadClient::new(
            &config,
            server.capability(),
            clock.clone(),
        ));
        let worker = SyncWorker::new(
            config,
            client,
            clock,
            SyncControl::test_new(
                Arc::new(Notify::new()),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(true)),
            ),
            Arc::new(Mutex::new(SyncFacts {
                episode_started: Some(1_800_000_000.0),
                ..SyncFacts::default()
            })),
            Arc::new(AtomicU8::new(0)),
            None,
        );
        (server, worker)
    }

    pub(super) async fn test_worker_for_takeover(
        temp: &tempfile::TempDir,
        responses: Vec<(u16, Value)>,
    ) -> (LinkedMockServer, SyncWorker) {
        test_worker(temp, responses).await
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn import_only_production_pass_holds_old_versions_and_combines_counts_once() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = test_worker(&temp, Vec::new()).await;
        worker.imports = import_custody(
            &worker.config,
            &worker.client,
            SyncTrigger::default(),
            worker.facts.clone(),
            crate::sleep_inhibit::SleepInhibit::disabled(),
        );
        let source = temp.path().join("note.txt");
        fs::write(&source, b"only an import, no capture segments").unwrap();
        assert!(
            worker
                .imports
                .add_files(vec![source.display().to_string()])
                .await
        );
        for status in [
            json!({"version":{"current":"2.0.51"}}),
            json!({"version":{}}),
        ] {
            server.set_route("/api/system/status", 200, status);
            worker.execute_pass().await.unwrap();
            assert_eq!(server.request_count("/app/import/"), 0);
            assert_eq!(worker.imports.document().waiting, 0);
            assert!(worker.imports.document().held);
        }
        server.set_route(
            "/api/system/status",
            200,
            json!({"version":{"current":"2.0.52"}}),
        );
        server.set_route("/app/import/api/save", 500, json!({}));
        worker.execute_pass().await.unwrap();
        let sampler = SyncSampler {
            imports: worker.imports.clone(),
            facts: worker.facts.clone(),
            clock: worker.clock.clone(),
            stale_threshold: 600.0,
            poison_reports: Arc::default(),
            link_facts: worker.link_facts.clone(),
            presenter: Arc::default(),
            fresh_check: FreshCheck::default(),
            state_dir: None,
            transfer_activity: None,
            waiting_sources: WaitingSourcesRegistry::default(),
            segment_sources: Arc::new(Mutex::new(Vec::new())),
            legacy_refused: Arc::new(Mutex::new(HashSet::new())),
        };
        assert_eq!(sampler.facts().pending_confirmed, Some(1));
        assert_eq!(sampler.facts().pending_confirmed, Some(1));
        assert_eq!(sampler.health().waiting_count, Some(1));
        assert!(!sampler.facts().in_progress);
        let saved = load_facts(&worker.config.state_dir());
        assert_eq!(saved.imports.as_ref().unwrap().waiting, 1);
        let mut cli_facts = saved;
        cli_facts.link = worker.client.link_fact_state();
        let cli = crate::sync_health::derive_health(&cli_facts, worker.clock.wall_seconds(), 600.0);
        assert_eq!(cli.waiting_count, Some(1));
        assert!(cli.import_held);
        assert_eq!(cli.state, crate::sync_health::HealthState::Waiting);
        server.set_route(
            "/app/import/api/save",
            413,
            json!({"reason_code":"multipart_part_too_large","error":"too large"}),
        );
        worker.execute_pass().await.unwrap();
        assert_eq!(sampler.facts().pending_confirmed, Some(0));
        assert!(worker.imports.document().held);
        assert_eq!(sampler.health().sni_status, "NeedsAttention");
        server.set_route(
            "/api/system/status",
            200,
            json!({"version":{"current":"2.0.53"}}),
        );
        server.set_route(
            "/app/import/api/save",
            200,
            json!({"status":"staged","path":"/imports/item/note.txt","timestamp":"item"}),
        );
        server.set_route(
            "/app/import/api/start",
            200,
            json!({"status":"ok","task_id":"task","import_id":"item"}),
        );
        worker.execute_pass().await.unwrap();
        let requests = server.requests();
        let imports: Vec<_> = requests
            .iter()
            .filter(|r| r.uri.starts_with("/app/import/"))
            .collect();
        assert_eq!(imports[imports.len() - 2].uri, "/app/import/api/save");
        assert_eq!(imports[imports.len() - 1].uri, "/app/import/api/start");
        assert!(worker.imports.document().rows.is_empty());
        assert!(!worker.imports.document().held);
        assert_eq!(sampler.facts().pending_confirmed, Some(0));
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn prepare_for_sleep_pauses_sync_service_import_and_wake_resumes_immediately() {
        use crate::{
            private_link::start_private_link_session,
            private_link_test_peer::PrivateLinkPeer,
            sleep_inhibit::{
                LockKind, SleepInhibit,
                tests::{FakeBackend, FakeOutcome},
            },
            test_support::MutableClock,
        };

        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        peer.set_route(
            "/api/system/status",
            200,
            json!({"version":{"current":"2.0.52"}})
                .to_string()
                .into_bytes(),
        );
        let save_gate = Arc::new(AtomicBool::new(false));
        peer.set_pending_route(
            "/app/import/api/save",
            200,
            br#"{"status":"staged","path":"/imports/woke/note.txt","timestamp":"20261124_120000"}"#
                .to_vec(),
            save_gate.clone(),
            false,
        );
        peer.set_route(
            "/app/import/api/start",
            200,
            br#"{"status":"ok","task_id":"task","import_id":"20261124_120000"}"#.to_vec(),
        );
        let session =
            start_private_link_session(&temp.path().join("link"), peer.credential(), "desktop")
                .await
                .unwrap();
        let config = Config {
            stream: "desktop".to_owned(),
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 100.0));
        let client = Arc::new(UploadClient::new(
            &config,
            session.capability(),
            clock.clone(),
        ));
        let backend = FakeBackend::new(|_| FakeOutcome::Allow);
        let sleep = SleepInhibit::with_backend(backend.clone(), Duration::from_secs(1));
        let service = SyncService::start_with_sources(
            config,
            client,
            clock,
            ProcessEpoch::generate().ok(),
            None,
            crate::terminal::TerminalSync::default(),
            sleep.clone(),
        );
        let episode = service.new_episode_handle();
        let imports = service.import_handle();

        let source = temp.path().join("wake-resume.txt");
        fs::write(&source, b"resumes right after wake").unwrap();
        assert!(imports.add_files(vec![source.display().to_string()]).await);

        // Wait for SyncWorker to start sending /app/import/api/save with locks held.
        tokio::time::timeout(Duration::from_secs(5), async {
            while !peer
                .requests()
                .iter()
                .any(|r| r.path == "/app/import/api/save")
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(
            backend.active_kinds(),
            vec![LockKind::SleepDelay, LockKind::GnomeSessionSuspend]
        );

        // Sleep arrives: delivery pauses cleanly and drops all locks before sleep proceeds.
        sleep.on_prepare_for_sleep(true, || {}).await;
        assert_eq!(backend.active_count(), 0);
        assert_eq!(imports.document().rows.len(), 1);
        assert_eq!(imports.document().rows[0].state, "waiting");

        // Unblock /save and deliver PrepareForSleep(false) with the monotonic clock unchanged
        // (matching Linux CLOCK_MONOTONIC pausing across suspend). SyncWorker must resume
        // immediately via NewEpisode::begin() without waiting 60s for PASS_INTERVAL.
        save_gate.store(true, Ordering::Release);
        peer.set_route(
            "/app/import/api/save",
            200,
            br#"{"status":"staged","path":"/imports/woke/note.txt","timestamp":"20261124_120000"}"#
                .to_vec(),
        );
        sleep.on_prepare_for_sleep(false, || episode.begin()).await;

        tokio::time::timeout(Duration::from_secs(5), async {
            while !imports.document().rows.is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(backend.active_count(), 0);
        assert!(
            peer.requests()
                .iter()
                .any(|r| r.path == "/app/import/api/start")
        );

        service.shutdown(Duration::from_secs(2)).await.unwrap();
        let _ = session.shutdown().await;
        peer.shutdown().await;
    }

    trait RequestLog {
        fn logged_requests(&self) -> Vec<crate::test_support::Received>;
    }

    impl RequestLog for MockServer {
        fn logged_requests(&self) -> Vec<crate::test_support::Received> {
            self.requests()
        }
    }

    impl RequestLog for LinkedMockServer {
        fn logged_requests(&self) -> Vec<crate::test_support::Received> {
            self.requests()
        }
    }

    fn upload_hits(server: &impl RequestLog) -> usize {
        server
            .logged_requests()
            .iter()
            .filter(|request| request.uri == "/app/devices/ingest")
            .count()
    }

    async fn upload_then_cleanup_keeps(remote: Value) {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(&temp, vec![(200, remote)]).await;
        worker.sync_pass().await;
        assert!(!segment.join(SERVER_KEY_FILENAME).exists());
        worker.cleanup_synced_segments().await;
        assert_eq!(upload_hits(&server), 1);
        assert!(!segment.exists());
    }

    async fn held_then_cleanup_deletes(remote: Value) {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(&temp, vec![(200, remote)]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &segment,
            "120000_300",
            cur_id.as_deref().unwrap(),
            cur_pair.as_deref().unwrap(),
        );
        write_ack(&segment, &ack).unwrap();
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 0);
        assert!(!segment.exists());
    }

    // tests/test_sync.py::test_skips_incomplete_and_failed
    #[test]
    fn collect_skips_incomplete_and_failed() {
        let temp = tempfile::tempdir().unwrap();
        let stream = temp.path().join("20260101/archon");
        fs::create_dir_all(stream.join("120000_300")).unwrap();
        fs::create_dir(stream.join("130000.incomplete")).unwrap();
        fs::create_dir(stream.join("140000.failed")).unwrap();
        assert_eq!(collect_segments(temp.path())["20260101"].len(), 1);
    }

    // tests/test_sync.py::test_present_status_with_mismatched_sha_is_not_proof
    #[test]
    fn present_status_with_mismatched_sha_is_not_proof() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("screen.webm");
        fs::write(&file, b"screen").unwrap();
        assert!(
            !segment_custody_proven(temp.path(), &entry("screen.webm", "present", "bad")).unwrap()
        );
    }

    #[test]
    fn missing_or_mismatched_file_size_is_not_custody_proof() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("screen.webm");
        fs::write(&file, b"screen").unwrap();
        let sha = sha256_file(&file).unwrap();
        let mut missing = entry("screen.webm", "present", &sha);
        missing.files.as_mut().unwrap()[0].size = None;
        assert!(!segment_custody_proven(temp.path(), &missing).unwrap());

        let mut mismatch = entry("screen.webm", "present", &sha);
        mismatch.files.as_mut().unwrap()[0].size = Some(7);
        assert!(!segment_custody_proven(temp.path(), &mismatch).unwrap());
    }

    // tests/test_sync.py::test_swapped_sha_by_filename_is_not_proof
    #[test]
    fn swapped_sha_by_filename_is_not_proof() {
        let temp = tempfile::tempdir().unwrap();
        let screen = temp.path().join("screen.webm");
        let audio = temp.path().join("audio.flac");
        fs::write(&screen, b"screen").unwrap();
        fs::write(&audio, b"audio").unwrap();
        let item = ListingEntry {
            key: Some("120000_300".to_owned()),
            stream: None,
            segment: None,
            files: Some(vec![
                ListingFile {
                    submitted_name: None,
                    name: Some("screen.webm".to_owned()),
                    status: Some("present".to_owned()),
                    sha256: Some(sha256_file(&audio).unwrap()),
                    size: Some(fs::metadata(&audio).unwrap().len()),
                },
                ListingFile {
                    submitted_name: None,
                    name: Some("audio.flac".to_owned()),
                    status: Some("present".to_owned()),
                    sha256: Some(sha256_file(&screen).unwrap()),
                    size: Some(fs::metadata(&screen).unwrap().len()),
                },
            ]),
        };
        assert!(!segment_custody_proven(temp.path(), &item).unwrap());
    }

    // tests/test_sync.py::test_submitted_name_matches_local_filename
    #[test]
    fn submitted_name_matches_local_filename() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("submitted.webm");
        fs::write(&file, b"screen").unwrap();
        let item = ListingEntry {
            key: Some("120000_300".to_owned()),
            stream: None,
            segment: None,
            files: Some(vec![ListingFile {
                submitted_name: Some("submitted.webm".to_owned()),
                name: Some("stored.webm".to_owned()),
                status: Some("present".to_owned()),
                sha256: Some(sha256_file(&file).unwrap()),
                size: Some(fs::metadata(&file).unwrap().len()),
            }]),
        };
        assert!(segment_custody_proven(temp.path(), &item).unwrap());
    }

    // tests/test_sync.py::test_present_status_with_mismatched_sha_uploads
    #[tokio::test]
    async fn present_status_with_mismatched_sha_uploads() {
        upload_then_cleanup_keeps(listing("120000_300", "screen.webm", Some("present"), "bad"))
            .await;
    }

    #[tokio::test]
    async fn present_status_with_mismatched_size_uploads() {
        let sha = format!("{:x}", Sha256::digest(b"screen"));
        upload_then_cleanup_keeps(listing_with_size(
            "120000_300",
            "screen.webm",
            Some("present"),
            &sha,
            7,
        ))
        .await;
    }

    #[tokio::test]
    async fn present_status_with_absent_sha_uploads_and_cleanup_keeps() {
        upload_then_cleanup_keeps(custody_for_day(
            "20260101",
            vec![json!({
                "key": "120000_300",
                "observed": true,
                "files": [{
                    "name": "screen.webm",
                    "size": 6,
                    "status": "present",
                }],
            })],
        ))
        .await;
    }

    #[tokio::test]
    async fn present_status_with_absent_sha_and_unreadable_file_quarantines() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let file = segment.join("screen.webm");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        assert!(sha256_file(&file).is_err());
        let (_server, mut worker) = test_worker(&temp, vec![]).await;

        worker.sync_pass().await;

        assert!(segment.exists());
        assert!(read_retry(&segment).is_some());
        assert_eq!(worker.last_error_type, Some(ErrorType::Client));
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
    }

    #[tokio::test]
    async fn processed_status_with_absent_size_uploads() {
        let sha = format!("{:x}", Sha256::digest(b"screen"));
        upload_then_cleanup_keeps(custody(vec![json!({
            "key": "120000_300",
            "observed": true,
            "files": [{
                "name": "screen.webm",
                "status": "processed",
                "sha256": sha,
            }],
        })]))
        .await;
    }

    // tests/test_sync.py::test_relocated_status_uploads_and_cleanup_keeps
    #[tokio::test]
    async fn relocated_status_uploads_and_cleanup_keeps() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "x", b"screen");
        let sha = sha256_file(&segment.join("screen.webm")).unwrap();
        drop(segment);
        upload_then_cleanup_keeps(listing(
            "120000_300",
            "screen.webm",
            Some("relocated"),
            &sha,
        ))
        .await;
    }

    // tests/test_sync.py::test_processed_status_sha_match_skips_and_cleanup_deletes
    #[tokio::test]
    async fn processed_status_sha_match_skips_and_cleanup_deletes() {
        let sha = format!("{:x}", Sha256::digest(b"screen"));
        held_then_cleanup_deletes(listing(
            "120000_300",
            "screen.webm",
            Some("processed"),
            &sha,
        ))
        .await;
    }

    // tests/test_sync.py::test_processed_status_with_mismatched_sha_uploads_and_cleanup_keeps
    #[tokio::test]
    async fn processed_status_with_mismatched_sha_uploads_and_cleanup_keeps() {
        upload_then_cleanup_keeps(listing(
            "120000_300",
            "screen.webm",
            Some("processed"),
            "bad",
        ))
        .await;
    }

    // tests/test_sync.py::test_processed_status_with_mismatched_name_uploads_and_cleanup_keeps
    #[tokio::test]
    async fn processed_status_with_mismatched_name_uploads_and_cleanup_keeps() {
        let sha = format!("{:x}", Sha256::digest(b"screen"));
        upload_then_cleanup_keeps(listing("120000_300", "other.webm", Some("processed"), &sha))
            .await;
    }

    // tests/test_sync.py::test_missing_status_uploads_and_cleanup_keeps
    #[tokio::test]
    async fn missing_status_uploads_and_cleanup_keeps() {
        let sha = format!("{:x}", Sha256::digest(b"screen"));
        upload_then_cleanup_keeps(listing("120000_300", "screen.webm", None, &sha)).await;
    }

    #[tokio::test]
    async fn missing_custody_status_uploads_and_cleanup_keeps() {
        let sha = format!("{:x}", Sha256::digest(b"screen"));
        upload_then_cleanup_keeps(listing("120000_300", "screen.webm", Some("missing"), &sha))
            .await;
    }

    // tests/test_sync.py::test_unknown_status_uploads_and_cleanup_keeps
    #[tokio::test]
    async fn unknown_status_uploads_and_cleanup_keeps() {
        let sha = format!("{:x}", Sha256::digest(b"screen"));
        upload_then_cleanup_keeps(listing("120000_300", "screen.webm", Some("unknown"), &sha))
            .await;
    }

    // tests/test_sync.py::test_all_present_sha_match_skips_and_cleanup_deletes
    #[tokio::test]
    async fn all_present_sha_match_skips_and_cleanup_deletes() {
        let sha = format!("{:x}", Sha256::digest(b"screen"));
        held_then_cleanup_deletes(listing("120000_300", "screen.webm", Some("present"), &sha))
            .await;
    }

    // tests/test_sync.py::test_mixed_present_and_processed_files_skip_and_cleanup_deletes
    #[tokio::test]
    async fn mixed_present_and_processed_files_skip_and_cleanup_deletes() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        fs::write(segment.join("audio.flac"), b"audio").unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            ..Config::default()
        };
        fs::create_dir_all(config.state_dir()).unwrap();
        fs::write(
            config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[\"20260101/archon/120000_300\"]}\n",
        )
        .unwrap();
        let remote = custody_for_day(
            "20260101",
            vec![json!({"key":"120000_300", "observed":true, "files":[
                {"name":"screen.webm","size":6,"status":"present","sha256":format!("{:x}",Sha256::digest(b"screen"))},
                {"name":"audio.flac","size":5,"status":"processed","sha256":format!("{:x}",Sha256::digest(b"audio"))}
            ]})],
        );
        let (_server, mut worker) = test_worker(&temp, vec![(200, remote)]).await;
        worker.sync_pass().await;
        assert!(!segment.exists());
    }

    // tests/test_sync.py::test_unreadable_sha_cleanup_keeps
    #[tokio::test]
    async fn unreadable_sha_cleanup_keeps() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let remote = listing(
            "120000_300",
            "screen.webm",
            Some("present"),
            &sha256_file(&segment.join("screen.webm")).unwrap(),
        );
        fs::set_permissions(segment.join("screen.webm"), fs::Permissions::from_mode(0o0)).unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![(200, remote)]).await;
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
    }

    // an enumeration failure cannot hide local files from cleanup proof.
    #[tokio::test]
    async fn unreadable_segment_directory_is_never_deleted() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let remote = listing(
            "120000_300",
            "screen.webm",
            Some("present"),
            &sha256_file(&segment.join("screen.webm")).unwrap(),
        );
        fs::set_permissions(&segment, fs::Permissions::from_mode(0o000)).unwrap();
        assert!(eligible_files(&segment).is_err());
        let (_server, mut worker) = test_worker(&temp, vec![(200, remote)]).await;
        worker.cleanup_synced_segments().await;
        fs::set_permissions(&segment, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(segment.exists());
    }

    // a file that cannot be statted is bounded and never sends a partial request.
    #[tokio::test]
    async fn unstatable_file_is_quarantined_without_upload() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let file = segment.join("screen.webm");
        fs::remove_file(&file).unwrap();
        symlink(segment.join("missing.webm"), &file).unwrap();
        assert!(eligible_files(&segment).is_err());
        let (server, mut worker) = test_worker(&temp, vec![]).await;

        worker.sync_pass().await;

        assert!(segment.exists());
        assert!(read_retry(&segment).is_some());
        assert_eq!(worker.last_error_type, Some(ErrorType::Client));
        assert_eq!(upload_hits(&server), 0);
    }

    #[tokio::test]
    async fn total_mismatch_uploads_and_does_not_mark_day_synced() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(&temp, vec![]).await;
        server.enqueue_response(
            200,
            json!({"status":"ok","segment":"120000_300"}).to_string(),
        );
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        assert!(!segment.exists());
    }

    // tests/test_sync.py::test_duplicate_marker_stops_reupload
    #[tokio::test]
    async fn duplicate_marker_stops_reupload() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                200,
                json!({"status":"duplicate","existing_segment":"existing_300"}),
            )],
        )
        .await;
        worker.sync_pass().await;
        assert!(!segment.exists());
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
    }

    // Upload cleanup follows the local segment name after a server collision.
    #[tokio::test]
    async fn upload_collision_alias_does_not_change_local_segment_identity() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status":"ok","segment":"120000_301"}))],
        )
        .await;
        worker.sync_pass().await;
        assert!(!segment.exists());
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
    }

    // tests/test_sync.py::test_zero_byte_segment_quarantined
    #[tokio::test]
    async fn zero_byte_segment_quarantined() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"");
        let (_server, mut worker) = test_worker(&temp, vec![]).await;
        worker.sync_pass().await;
        assert!(!segment.exists());
        assert!(segment.with_file_name("120000_300.failed").exists());
    }

    // tests/test_sync.py::test_zero_byte_does_not_trigger_upload
    #[tokio::test]
    async fn zero_byte_does_not_trigger_upload() {
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"");
        let (server, mut worker) = test_worker(&temp, vec![]).await;
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 0);
    }

    // tests/test_sync.py::test_mixed_files_not_quarantined
    #[tokio::test]
    async fn mixed_files_not_quarantined() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"");
        fs::write(segment.join("audio.flac"), b"audio").unwrap();
        let (server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status":"ok","segment":"120000_300"}))],
        )
        .await;
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        assert!(!segment.exists());
        assert!(!segment.with_file_name("120000_300.failed").exists());
    }

    // tests/test_sync.py::test_zero_byte_day_marked_synced
    #[tokio::test]
    async fn zero_byte_day_marked_synced() {
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"");
        let (_server, mut worker) = test_worker(&temp, vec![]).await;
        worker.sync_pass().await;
        assert_eq!(worker.facts.lock().unwrap().pending_confirmed, Some(0));
    }

    // tests/test_sync.py::test_client_error_quarantines_segment
    #[tokio::test]
    async fn journal_client_error_keeps_segment_and_walk_continues() {
        let temp = tempfile::tempdir().unwrap();
        let rejected = create_segment(&temp, "130000_300", b"bad");
        let accepted = create_segment(&temp, "120000_300", b"good");
        let (server, mut worker) = test_worker(
            &temp,
            vec![
                (400, json!({})),
                (200, json!({"status":"ok","segment":"120000_300"})),
            ],
        )
        .await;
        worker.sync_pass().await;
        assert!(rejected.exists());
        assert!(!rejected.with_file_name("130000_300.failed").exists());
        assert!(read_retry(&rejected).is_some());
        assert!(!accepted.exists());
        assert_eq!(upload_hits(&server), 2);
    }

    // tests/test_sync.py::test_quarantine_segment_stamps_quarantine_mtime
    #[test]
    fn quarantine_segment_stamps_quarantine_mtime() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp.path().join("120000_300");
        fs::create_dir(&segment).unwrap();
        File::open(&segment)
            .unwrap()
            .set_times(FileTimes::new().set_modified(SystemTime::UNIX_EPOCH))
            .unwrap();
        assert!(quarantine_segment(2_000_000.0, &segment, "test"));
        let modified = fs::metadata(segment.with_file_name("120000_300.failed"))
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        assert_eq!(modified, 2_000_000.0);
    }

    // tests/test_sync.py::test_client_error_does_not_trip_circuit
    #[tokio::test]
    async fn client_error_does_not_trip_circuit() {
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"bad");
        let (_server, mut worker) = test_worker(&temp, vec![(400, json!({}))]).await;
        worker.sync_pass().await;
        assert_eq!(worker.consecutive_failures, 0);
        assert!(!worker.circuit_open);
    }

    // tests/test_sync.py::test_transient_error_still_trips_circuit
    #[tokio::test]
    async fn transient_error_still_trips_circuit() {
        let temp = tempfile::tempdir().unwrap();
        for index in 0..5 {
            create_segment(&temp, &format!("12000{index}_300"), b"bad");
        }
        let responses = (0..10).map(|_| (500, json!({}))).collect();
        let (_server, mut worker) = test_worker(&temp, responses).await;
        worker.sync_pass().await;
        assert_eq!(worker.consecutive_failures, 5);
        assert!(worker.circuit_open);
        assert_eq!(worker.circuit_cooldown, CIRCUIT_COOLDOWN_INITIAL);
    }

    // a matching hash with a nonterminal status is not proof.
    #[test]
    fn uploading_status_is_not_proof() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("screen.webm");
        fs::write(&file, b"screen").unwrap();
        assert!(
            !segment_custody_proven(
                temp.path(),
                &entry("screen.webm", "uploading", &sha256_file(&file).unwrap())
            )
            .unwrap()
        );
    }

    // processed plus exact hash is terminal proof.
    #[test]
    fn processed_status_with_matching_sha_is_proof() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("screen.webm");
        fs::write(&file, b"screen").unwrap();
        assert!(
            segment_custody_proven(
                temp.path(),
                &entry("screen.webm", "processed", &sha256_file(&file).unwrap())
            )
            .unwrap()
        );
    }

    // one unreadable eligible file poisons the segment.
    #[test]
    fn unreadable_file_poisons_segment() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("screen.webm");
        fs::write(&file, b"screen").unwrap();
        let sha = sha256_file(&file).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o0)).unwrap();
        assert!(
            segment_custody_proven(temp.path(), &entry("screen.webm", "present", &sha)).is_err()
        );
    }

    // zero eligible files are never proof.
    #[test]
    fn empty_segment_is_not_proven_held() {
        let temp = tempfile::tempdir().unwrap();
        assert!(!segment_custody_proven(temp.path(), &entry("x", "present", "x")).unwrap());
    }

    #[test]
    fn duplicate_local_file_candidates_do_not_prove_listing_custody() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("screen.webm");
        fs::write(&file, b"screen").unwrap();
        let sha = sha256_file(&file).unwrap();
        let mut item = entry("screen.webm", "present", &sha);
        item.files.as_mut().unwrap().push(ListingFile {
            submitted_name: Some("screen.webm".into()),
            name: Some("renamed.webm".into()),
            status: Some("processed".into()),
            sha256: Some(sha),
            size: Some(6),
        });
        assert!(!segment_custody_proven(temp.path(), &item).unwrap());
    }

    // Aliases never prove custody; physical coordinates select the proof rows.
    #[test]
    fn physical_listing_match_is_unique_and_aliases_do_not_prove() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp.path().join("captures/20260101/archon/original");
        fs::create_dir_all(&segment).unwrap();
        let alias_only = ListingEntry {
            key: Some("stored".to_owned()),
            stream: None,
            segment: None,
            files: None,
        };
        let physical = ListingEntry {
            key: Some("stored".to_owned()),
            stream: Some("archon".to_owned()),
            segment: Some("original".to_owned()),
            files: None,
        };
        assert!(lookup_physical_entries(std::slice::from_ref(&alias_only), &segment).is_empty());
        assert_eq!(
            lookup_physical_entries(std::slice::from_ref(&physical), &segment).len(),
            1
        );
        assert_eq!(
            lookup_physical_entries(&[physical.clone(), physical], &segment).len(),
            2
        );
    }

    #[test]
    fn physical_listing_coordinates_survive_server_alias_changes() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp.path().join("captures/20260101/archon/original");
        fs::create_dir_all(&segment).unwrap();
        fs::write(segment.join("screen.webm"), b"screen").unwrap();
        let mut ack = create_test_ack(&segment, "original", "identity", "pairing");
        ack.proof = "listing".into();
        ack.physical_stream = Some("archon".into());
        ack.physical_segment = Some("original".into());
        ack.files[0].disposition = "present".into();
        write_ack(&segment, &ack).unwrap();
        fs::write(segment.join(SERVER_KEY_FILENAME), "new-alias\n").unwrap();
        assert!(ack_physical_coordinates_match(
            &segment,
            &read_ack(&segment).unwrap()
        ));
        assert!(is_ack_valid(&segment, read_ack(&segment), None, None));
        let mut reassigned_physical = ack.clone();
        reassigned_physical.physical_segment = Some("new-alias".into());
        assert!(!ack_physical_coordinates_match(
            &segment,
            &reassigned_physical
        ));
        assert!(!is_ack_valid(
            &segment,
            Some(reassigned_physical),
            None,
            None
        ));
        let mut reassigned_day = ack;
        reassigned_day.day = "20260102".into();
        assert!(!ack_physical_coordinates_match(&segment, &reassigned_day));
        assert!(!is_ack_valid(&segment, Some(reassigned_day), None, None));
        let mut reassigned_stream = read_ack(&segment).unwrap();
        reassigned_stream.stream = "other-stream".into();
        assert!(!ack_physical_coordinates_match(
            &segment,
            &reassigned_stream
        ));
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn older_upload_stop_skips_siblings_but_listing_auth_stops_all_days() {
        for status in [200, 503, 401] {
            let temp = tempfile::tempdir().unwrap();
            let stopped = create_segment(&temp, "120000_300", b"conflict");
            let sibling = create_segment(&temp, "110000_300", b"waiting");
            let later = temp.path().join("captures/20251231/archon/100000_300");
            fs::create_dir_all(&later).unwrap();
            fs::write(later.join("screen.webm"), b"older").unwrap();
            let (server, mut worker) = test_worker(&temp, vec![]).await;
            fs::write(
                worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
                json!({"segments": [
                    "20260101/archon/120000_300", "20260101/archon/110000_300",
                    "20251231/archon/100000_300"
                ]})
                .to_string(),
            )
            .unwrap();
            // Duplicate descriptors within one row allow a direct upload.
            let file = json!({"name":"screen.webm", "size":8, "status":"present",
                              "sha256":spl_core::ca::sha256_hex(b"conflict")});
            let first = DayCustodyFixture::new(
                "20260101",
                vec![json!({
                    "key":"120000_300", "observed":true, "stream":"archon",
                    "segment":"120000_300", "files":[file, file]
                })],
            );
            server.enqueue_day_custody(if status == 200 {
                first
            } else {
                first.with_http_failure(status, "{}")
            });
            server.enqueue_response(
                409,
                json!({"reason_code":"foreign_stream_binding"}).to_string(),
            );
            server.enqueue_day_custody(DayCustodyFixture::new("20251231", vec![]));

            worker.sync_pass().await;

            let requests = server.requests();
            let paths: Vec<_> = requests.iter().map(|r| r.uri.as_str()).collect();
            let facts = worker.facts.lock().unwrap();
            assert_eq!(facts.pending_confirmed, None);
            assert_eq!(fs::read(stopped.join("screen.webm")).unwrap(), b"conflict");
            assert_eq!(fs::read(sibling.join("screen.webm")).unwrap(), b"waiting");
            if status == 401 {
                assert_eq!(paths, ["/app/devices/ingest/segments/20260101"]);
                assert_eq!(facts.last_error_code, Some(401));
                assert_eq!(facts.last_error_class, Some(ErrorType::Auth));
                assert_eq!(fs::read(later.join("screen.webm")).unwrap(), b"older");
            } else {
                assert_eq!(
                    paths,
                    [
                        "/app/devices/ingest/segments/20260101",
                        "/app/devices/ingest",
                        "/app/devices/ingest/segments/20251231",
                        "/app/devices/ingest"
                    ]
                );
                assert!(String::from_utf8_lossy(&requests[1].body).contains("conflict"));
                assert!(!later.exists());
                assert_eq!(facts.last_error_code, Some(409));
                assert_eq!(facts.last_error_class, Some(ErrorType::Transient));
            }
        }
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn bounded_transient_survives_later_client_refusal_and_retry_wait() {
        let temp = tempfile::tempdir().unwrap();
        let direct = create_segment(&temp, "120000_300", b"recent");
        let older = create_segment(&temp, "110000_300", b"old");
        let (server, mut worker) = test_worker(
            &temp,
            vec![
                (500, json!({"reason_code":"journal_write_failed"})),
                (200, custody(vec![])),
                (413, json!({})),
            ],
        )
        .await;
        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            br#"{"segments":["20260101/archon/110000_300"]}"#,
        )
        .unwrap();
        worker.sync_pass().await;
        assert_eq!(worker.last_error_type, Some(ErrorType::Transient));
        assert_eq!(worker.last_error_code, Some(500));
        assert_eq!(worker.facts.lock().unwrap().pending_confirmed, Some(1));
        assert_eq!(read_retry(&direct).unwrap().status_code, Some(500));
        assert_eq!(read_retry(&older).unwrap().status_code, Some(413));
        worker.sync_pass().await;
        assert_eq!(server.requests().len(), 3);
        assert_eq!(fs::read(direct.join("screen.webm")).unwrap(), b"recent");
        assert_eq!(fs::read(older.join("screen.webm")).unwrap(), b"old");
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn listing_hash_error_holds_without_starting_an_upload_retry() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().unwrap();
        let listed = create_segment(&temp, "120000_300", b"screen");
        let missing = create_segment(&temp, "110000_300", b"screen");
        let sha = sha256_file(&listed.join("screen.webm")).unwrap();
        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                200,
                listing("120000_300", "screen.webm", Some("present"), &sha),
            )],
        )
        .await;
        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            br#"{"segments":["20260101/archon/120000_300","20260101/archon/110000_300"]}"#,
        )
        .unwrap();
        for path in [&listed, &missing] {
            let file = path.join("screen.webm");
            fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
            assert!(sha256_file(&file).is_err());
        }
        worker.sync_pass().await;
        assert_eq!(server.requests().len(), 1);
        assert_eq!(upload_hits(&server), 0);
        assert!(read_retry(&listed).is_none());
        assert!(read_retry(&missing).is_some());
        for path in [&listed, &missing] {
            assert!(read_ack(path).is_none());
            let file = path.join("screen.webm");
            fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
            assert_eq!(fs::read(file).unwrap(), b"screen");
        }
    }

    #[tokio::test]
    async fn duplicate_physical_listing_rows_keep_local_segment_unconfirmed() {
        let rows = vec![
            json!({"key":"alias-a","observed":true,"stream":"archon","segment":"120000_300","files":[{"name":"screen.webm","size":6,"sha256":spl_core::ca::sha256_hex(b"screen"),"status":"present"}]}),
            json!({"key":"alias-b","observed":true,"stream":"archon","segment":"120000_300","files":[{"name":"screen.webm","size":6,"sha256":spl_core::ca::sha256_hex(b"screen"),"status":"processed"}]}),
        ];
        for ordered_rows in [rows.clone(), vec![rows[1].clone(), rows[0].clone()]] {
            let temp = tempfile::tempdir().unwrap();
            let segment = create_segment(&temp, "120000_300", b"screen");
            let duplicate_rows = custody_for_day("20260101", ordered_rows);
            let (server, mut worker) = test_worker(&temp, vec![(200, duplicate_rows)]).await;
            fs::write(
                worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
                b"{\"segments\":[\"20260101/archon/120000_300\"]}\n",
            )
            .unwrap();

            worker.sync_pass().await;

            assert!(segment.exists());
            assert_eq!(fs::read(segment.join("screen.webm")).unwrap(), b"screen");
            assert!(!segment.join(INGEST_ACK_FILENAME).exists());
            assert_eq!(upload_hits(&server), 0);
        }
    }

    #[tokio::test]
    async fn pinned_collision_fixture_confirms_only_the_matching_stream_in_either_order() {
        let document: Value = serde_json::from_str(include_str!(
            "../../../vendor/observer-client-contract/fixtures/wire-behavior.json"
        ))
        .unwrap();
        let mut items = document["fixtures"]
            .as_array()
            .unwrap()
            .iter()
            .find(|fixture| {
                fixture["id"]
                    == "declared.client.ingestSegments.collision.same_basename_distinct_streams"
            })
            .unwrap()["payload"]["items"]
            .as_array()
            .unwrap()
            .clone();
        let held_a = b"pages, stream a.\n";
        let held_b = b"pages for stream b\n";
        assert_eq!(items[0]["files"][0]["size"], held_a.len());
        assert_eq!(items[1]["files"][0]["size"], held_b.len());
        // The pinned digests are placeholders: bind only stream a to its local
        // bytes, leaving stream b's exact pinned row unable to prove custody.
        items[0]["files"][0]["sha256"] = json!(spl_core::ca::sha256_hex(held_a));
        for listing_items in [items.clone(), vec![items[1].clone(), items[0].clone()]] {
            let temp = tempfile::tempdir().unwrap();
            let mut segments = Vec::new();
            for (stream, bytes) in [("browser_a", &held_a[..]), ("browser_b", &held_b[..])] {
                let segment = temp
                    .path()
                    .join("captures/20260101")
                    .join(stream)
                    .join("120000_10");
                fs::create_dir_all(&segment).unwrap();
                fs::write(segment.join("browser_pages.jsonl"), bytes).unwrap();
                segments.push(segment);
            }
            let (_server, mut worker) = test_worker(
                &temp,
                vec![
                    (200, custody_for_day("20260101", listing_items)),
                    (500, json!({})),
                ],
            )
            .await;
            fs::write(
                worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
                b"{\"segments\":[\"20260101/browser_a/120000_10\",\"20260101/browser_b/120000_10\"]}\n",
            )
            .unwrap();

            worker.sync_pass().await;

            assert!(!segments[0].exists());
            assert_eq!(
                fs::read(segments[1].join("browser_pages.jsonl")).unwrap(),
                held_b
            );
            assert!(!segments[1].join(INGEST_ACK_FILENAME).exists());
        }
    }

    #[tokio::test]
    async fn listing_ack_cleanup_requires_the_same_day_physical_coordinates() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp.path().join("captures/20260101/archon/120000_300");
        fs::create_dir_all(&segment).unwrap();
        fs::write(segment.join("screen.webm"), b"screen").unwrap();
        let sha = sha256_file(&segment.join("screen.webm")).unwrap();
        let listing = custody_for_day(
            "20260101",
            vec![
                json!({"key":"server-alias","observed":true,"stream":"archon","segment":"120000_300","files":[{"name":"screen.webm","size":6,"sha256":sha,"status":"present"}]}),
            ],
        );
        let (server, mut worker) = test_worker(&temp, vec![(200, listing)]).await;
        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[\"20260101/archon/120000_300\"]}\n",
        )
        .unwrap();

        worker.sync_pass().await;

        assert!(!segment.exists());
        assert!(upload_hits(&server) == 0);
    }

    #[tokio::test]
    async fn moved_day_listing_ack_retains_bytes_and_stays_unconfirmed() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp.path().join("captures/20260102/archon/120000_300");
        fs::create_dir_all(&segment).unwrap();
        fs::write(segment.join("screen.webm"), b"screen").unwrap();
        let (server, mut worker) = test_worker(
            &temp,
            vec![(200, custody_for_day("20260102", vec![])), (500, json!({}))],
        )
        .await;
        let (identity_key, pairing_id) = worker.current_identity_and_pairing();
        let mut stale_ack = create_test_ack(&segment, "120000_300", "", "");
        stale_ack.day = "20260101".into();
        stale_ack.identity_key = identity_key.unwrap();
        stale_ack.pairing_id = pairing_id.unwrap();
        stale_ack.proof = "listing".into();
        stale_ack.physical_stream = Some("archon".into());
        stale_ack.physical_segment = Some("120000_300".into());
        stale_ack.files[0].disposition = "present".into();
        write_ack(&segment, &stale_ack).unwrap();

        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[\"20260102/archon/120000_300\"]}\n",
        )
        .unwrap();

        worker.sync_pass().await;

        assert!(segment.exists());
        assert_eq!(fs::read(segment.join("screen.webm")).unwrap(), b"screen");
        assert!(!is_ack_valid(&segment, read_ack(&segment), None, None));
        assert!(upload_hits(&server) > 0);
    }

    #[tokio::test]
    async fn alias_only_listing_does_not_acknowledge_or_change_post_basename() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let sha = sha256_file(&segment.join("screen.webm")).unwrap();
        let size = fs::metadata(segment.join("screen.webm")).unwrap().len();
        let alias_only = custody_for_day(
            "20260101",
            vec![
                json!({"key":"saved-alias","original_key":"120000_300","observed":true,"files":[{"name":"screen.webm","size":size,"sha256":sha,"status":"present"}]}),
            ],
        );
        let (server, mut worker) =
            test_worker(&temp, vec![(200, alias_only), (500, json!({}))]).await;
        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[\"20260101/archon/120000_300\"]}\n",
        )
        .unwrap();

        worker.sync_pass().await;

        assert!(segment.exists());
        assert!(!segment.join(INGEST_ACK_FILENAME).exists());
        let post = server
            .requests()
            .into_iter()
            .find(|request| request.method == "POST" && request.uri == "/app/devices/ingest")
            .unwrap();
        let body = String::from_utf8_lossy(&post.body);
        assert!(body.contains("\"segment\":\"120000_300\""));
        assert!(!body.contains("\"segment\":\"saved-alias\""));
    }

    // ancient capture quarantined now survives thirty more days.
    #[test]
    fn quarantine_stamp_resets_age() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp.path().join("120000_300");
        fs::create_dir(&segment).unwrap();
        File::open(&segment)
            .unwrap()
            .set_times(FileTimes::new().set_modified(SystemTime::UNIX_EPOCH))
            .unwrap();
        assert!(quarantine_segment(2_000_000.0, &segment, "test"));
        let modified = fs::metadata(temp.path().join("120000_300.failed"))
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        assert_eq!(modified, 2_000_000.0);
    }

    // tests/test_sync.py::test_prunes_old_entries -> cutover migration creates marker and removes synced_days
    #[tokio::test]
    async fn cutover_migration_creates_marker_and_removes_synced_days() {
        let temp = tempfile::tempdir().unwrap();
        let state_dir = temp.path().join("state");
        let captures_dir = temp.path().join("captures");
        fs::create_dir_all(&state_dir).unwrap();
        fs::create_dir_all(&captures_dir).unwrap();
        let seg = captures_dir.join("20260101/archon/120000_300");
        fs::create_dir_all(&seg).unwrap();
        fs::write(seg.join("screen.webm"), b"screen").unwrap();
        let old_synced = state_dir.join("synced_days.json");
        fs::write(&old_synced, b"[\"20260101\"]\n").unwrap();
        assert!(old_synced.exists());

        ensure_cutover(&state_dir, &captures_dir);
        assert!(!old_synced.exists());
        let cutover_path = state_dir.join("ingest_cutover.json");
        assert!(cutover_path.exists());
        let content: IngestCutover =
            serde_json::from_str(&fs::read_to_string(&cutover_path).unwrap()).unwrap();
        assert_eq!(content.segments, vec!["20260101/archon/120000_300"]);

        // Calling again does not overwrite
        let seg2 = captures_dir.join("20260101/archon/130000_300");
        fs::create_dir_all(&seg2).unwrap();
        ensure_cutover(&state_dir, &captures_dir);
        let content2: IngestCutover =
            serde_json::from_str(&fs::read_to_string(&cutover_path).unwrap()).unwrap();
        assert_eq!(content2.segments, vec!["20260101/archon/120000_300"]);
    }

    // tests/test_sync.py::test_deletes_old_synced_confirmed
    #[tokio::test]
    async fn cleanup_deletes_old_acknowledged_segment() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp.path().join("captures/20260101/archon/120000_300");
        fs::create_dir_all(&segment).unwrap();
        let media = segment.join("screen.webm");
        fs::write(&media, b"screen").unwrap();
        let sha = sha256_file(&media).unwrap();
        let stamp = file_stamp(&media).unwrap();
        let server = MockServer::new(vec![(
            200,
            listing_with_size("120000_300", "screen.webm", Some("present"), &sha, 6),
        )])
        .await;
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let (cur_id, cur_pair) = client
            .capability()
            .map(|cap| {
                let writer = cap.writer();
                (
                    writer.identity_key().to_string(),
                    writer.pairing_id().to_string(),
                )
            })
            .unwrap();
        let ack = IngestAck {
            day: "20260101".to_string(),
            stream: "archon".to_string(),
            local_key: "120000_300".to_string(),
            identity_key: cur_id,
            pairing_id: cur_pair,
            proof: "upload".to_string(),
            physical_stream: None,
            physical_segment: None,
            files: vec![IngestAckFile {
                submitted: "screen.webm".to_owned(),
                written: "screen.webm".to_owned(),
                size: 6,
                sha256: sha.clone(),
                disposition: "written".to_owned(),
                stamp,
            }],
        };
        write_ack(&segment, &ack).unwrap();
        let service = SyncService::start(
            config,
            client,
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 100.0,
            }),
        );
        service.trigger();
        for _ in 0..100 {
            if !segment.exists() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        service.shutdown(Duration::from_secs(1)).await.unwrap();
        assert!(!segment.exists());
    }

    // tests/test_sync_health_surfaces.py::test_health_facts_drive_all_surfaces_consistently
    // Named deviation: surface consumption belongs to the tray/CLI/D-Bus layers.
    #[test]
    fn health_facts_drive_all_derived_surfaces_consistently() {
        let cases = [
            (
                SyncFacts {
                    pending_confirmed: Some(0),
                    last_successful_sync: Some(1_800_000_000.0),
                    last_successful_contact: Some(1_800_000_000.0),
                    link: Some(LinkFactState {
                        carrier_proven: true,
                        observer_registered: true,
                        ..LinkFactState::default()
                    }),
                    ..SyncFacts::default()
                },
                "on, connected",
                "Active",
                "connected",
                "sync: connected; up to date",
                "ok",
            ),
            (
                SyncFacts {
                    last_error_class: Some(ErrorType::Incompatible),
                    last_error_code: Some(404),
                    ..SyncFacts::default()
                },
                "on, update required",
                "NeedsAttention",
                "update-required",
                "sync: update required; update the solstone app",
                "fail",
            ),
        ];
        for (facts, header, sni, dbus, cli, doctor) in cases {
            let health = derive_health(&facts, 1_800_000_000.0, 600.0);
            assert_eq!(health.header_recording, header);
            assert_eq!(health.sni_status, sni);
            assert_eq!(health.dbus, dbus);
            assert_eq!(health.cli, cli);
            assert_eq!(health.doctor_severity, doctor);
        }
    }

    #[tokio::test]
    async fn published_link_fact_persists_and_drives_every_owner_surface() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        fs::create_dir_all(&config.config_dir).unwrap();
        let mut owner_lock =
            crate::private_link::PrivateStateLock::acquire(&config.config_dir).unwrap();
        owner_lock.mark_ready().unwrap();
        let server = MockServer::new(Vec::new()).await;
        let clock: Arc<dyn Clock + Send + Sync> = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 100.0,
        });
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::clone(&clock),
        ));
        client.publish_link_fact(crate::private_link::LinkFact::TransportUnavailable);
        let service = SyncService::start_with_epoch(
            config.clone(),
            client,
            Arc::clone(&clock),
            Some(ProcessEpoch::for_test(7)),
        );

        let sampled = service.sampler_handle().health();
        let liveness =
            crate::private_link::PrivateStateLock::try_probe(&config.config_dir).unwrap();
        let persisted = load_facts_with_liveness(&config.state_dir(), liveness);
        let reloaded = derive_health(&persisted, 1_800_000_000.0, 600.0);
        assert_eq!(sampled.state, HealthState::TransportUnavailable);
        assert_eq!(reloaded, sampled);
        let model = crate::tray_model::build(
            &crate::observer::StateSnapshot {
                mode: crate::observer::Mode::Screencast,
                paused: false,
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
            },
            100.0,
            &sampled,
        );
        assert_eq!(model.header, sampled.header_recording);
        assert_eq!(model.tooltip, format!("on\n{}", sampled.tooltip));
        assert_eq!(model.icon, sampled.icon);
        assert_eq!(model.sni_status, sampled.sni_status);
        assert_eq!(
            sampled.cli,
            "sync: connection unavailable; held on this device; restart the solstone app; if this continues, pair this device again"
        );
        assert_eq!(sampled.doctor_severity, "fail");
        assert_eq!(
            sampled.doctor_detail,
            "sync health: connection unavailable; restart the solstone app; if this continues, pair this device again"
        );
        assert_eq!(sampled.dbus, "transport-unavailable");
        assert_eq!(
            sampled.accessible_recording,
            "on, connection unavailable, held on this device"
        );

        service.shutdown(Duration::from_secs(1)).await.unwrap();
        drop(owner_lock);
    }

    #[tokio::test]
    async fn link_facts_published_after_sync_start_persist_change_only() {
        use std::os::unix::fs::MetadataExt;

        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        fs::create_dir_all(&config.config_dir).unwrap();
        let mut owner_lock =
            crate::private_link::PrivateStateLock::acquire(&config.config_dir).unwrap();
        owner_lock.mark_ready().unwrap();
        let server = MockServer::new(Vec::new()).await;
        let clock: Arc<dyn Clock + Send + Sync> = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 100.0,
        });
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::clone(&clock),
        ));
        let epoch = ProcessEpoch::for_test(8);
        let service = SyncService::start_with_epoch(
            config.clone(),
            Arc::clone(&client),
            Arc::clone(&clock),
            Some(epoch),
        );
        let health_path = crate::sync_health::sync_health_path(&config.state_dir());
        let cases = [
            (
                crate::private_link::LinkFact::PairingRequired,
                "pairing_required",
            ),
            (
                crate::private_link::LinkFact::PrivateStateInvalid,
                "private_state_invalid",
            ),
            (
                crate::private_link::LinkFact::ConfigSanitationFailed,
                "config_sanitation_failed",
            ),
            (
                crate::private_link::LinkFact::ListenerReady,
                "listener_ready",
            ),
            (
                crate::private_link::LinkFact::CarrierProven,
                "carrier_proven",
            ),
            (
                crate::private_link::LinkFact::ObserverRegistered,
                "observer_registered",
            ),
            (
                crate::private_link::LinkFact::TransportUnavailable,
                "transport_unavailable",
            ),
            (
                crate::private_link::LinkFact::TerminalRevocation,
                "terminal_revocation",
            ),
            (
                crate::private_link::LinkFact::TokenPersistenceFailure,
                "token_persistence_failure",
            ),
        ];
        for (fact, key) in cases {
            client.link_facts().begin_owner_generation();
            let prior_file = File::open(&health_path).unwrap();
            let prior_inode = prior_file.metadata().unwrap().ino();
            client.publish_link_fact(fact);
            let persisted: serde_json::Value =
                serde_json::from_slice(&fs::read(&health_path).unwrap()).unwrap();
            assert_eq!(persisted["link_epoch"], "08".repeat(32));
            assert_eq!(persisted["link"][key], true, "fact {key} was not persisted");
            assert_ne!(
                fs::metadata(&health_path).unwrap().ino(),
                prior_inode,
                "fact {key} did not replace the health file"
            );
        }

        let unchanged_inode = fs::metadata(&health_path).unwrap().ino();
        client.publish_link_fact(crate::private_link::LinkFact::TokenPersistenceFailure);
        assert_eq!(fs::metadata(&health_path).unwrap().ino(), unchanged_inode);

        service.shutdown(Duration::from_secs(1)).await.unwrap();
        drop(owner_lock);
    }

    #[tokio::test]
    async fn concurrent_link_fact_publishers_persist_final_live_snapshot() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let server = MockServer::new(Vec::new()).await;
        let clock: Arc<dyn Clock + Send + Sync> = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 100.0,
        });
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::clone(&clock),
        ));
        let service = SyncService::start_with_epoch(
            config.clone(),
            Arc::clone(&client),
            Arc::clone(&clock),
            Some(ProcessEpoch::for_test(10)),
        );
        client.link_facts().begin_owner_generation();
        client.publish_link_fact(crate::private_link::LinkFact::TokenPersistenceFailure);

        let facts = [
            crate::private_link::LinkFact::PairingRequired,
            crate::private_link::LinkFact::PrivateStateInvalid,
            crate::private_link::LinkFact::ConfigSanitationFailed,
            crate::private_link::LinkFact::ListenerReady,
            crate::private_link::LinkFact::CarrierProven,
            crate::private_link::LinkFact::ObserverRegistered,
            crate::private_link::LinkFact::TransportUnavailable,
            crate::private_link::LinkFact::TerminalRevocation,
            crate::private_link::LinkFact::TokenPersistenceFailure,
        ];
        let publishers = facts.map(|fact| {
            let client = Arc::clone(&client);
            std::thread::spawn(move || client.publish_link_fact(fact))
        });
        for publisher in publishers {
            publisher.join().unwrap();
        }

        let snapshot = client.link_facts().snapshot();
        let unknown_journals_json: Vec<serde_json::Value> = snapshot
            .unknown_journals
            .iter()
            .map(|uj| serde_json::json!({ "address": uj.address, "jid": uj.jid }))
            .collect();
        let unknown_spoken_marks_json: Vec<serde_json::Value> = snapshot
            .unknown_spoken_marks
            .iter()
            .map(|m| match m {
                Some(s) => serde_json::Value::String(s.clone()),
                None => serde_json::Value::Null,
            })
            .collect();
        let expected = serde_json::json!({
            "pairing_required": snapshot.pairing_required,
            "private_state_invalid": snapshot.private_state_invalid,
            "config_sanitation_failed": snapshot.config_sanitation_failed,
            "listener_ready": snapshot.listener_ready,
            "carrier_proven": snapshot.carrier_proven,
            "observer_registered": snapshot.observer_registered,
            "transport_unavailable": snapshot.transport_unavailable,
            "terminal_revocation": snapshot.terminal_revocation,
            "token_persistence_failure": snapshot.token_persistence_failure,
            "journal_version_observed": snapshot.journal_version_observed,
            "journal_mark_held": snapshot.journal_mark_held,
            "unknown_journals": unknown_journals_json,
            "paired_jid": snapshot.paired_jid,
            "unknown_spoken_marks": unknown_spoken_marks_json,
            "paired_spoken_mark": snapshot.paired_spoken_mark,
        });
        let persisted: serde_json::Value = serde_json::from_slice(
            &fs::read(crate::sync_health::sync_health_path(&config.state_dir())).unwrap(),
        )
        .unwrap();
        assert_eq!(persisted["link"], expected);
        // Carrier recovery can clear transport_unavailable; its final value depends
        // on publisher order. Persistence must still match the actual final state.
        assert!(
            expected
                .as_object()
                .unwrap()
                .iter()
                .filter(|(key, _)| !matches!(
                    key.as_str(),
                    "journal_version_observed"
                        | "journal_mark_held"
                        | "transport_unavailable"
                        | "unknown_journals"
                        | "paired_jid"
                        | "unknown_spoken_marks"
                        | "paired_spoken_mark"
                ))
                .all(|(_, value)| value.as_bool() == Some(true))
        );
        assert_eq!(persisted["link"]["journal_version_observed"], false);

        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    #[tokio::test]
    async fn link_fact_sink_preserves_sync_columns_and_retries_failed_write() {
        use std::os::unix::fs::MetadataExt;

        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let server = MockServer::new(Vec::new()).await;
        let clock: Arc<dyn Clock + Send + Sync> = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 100.0,
        });
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::clone(&clock),
        ));
        let service = SyncService::start_with_epoch(
            config.clone(),
            Arc::clone(&client),
            Arc::clone(&clock),
            Some(ProcessEpoch::for_test(9)),
        );
        client.link_facts().begin_owner_generation();
        {
            let mut facts = service.facts.lock().unwrap();
            facts.last_successful_sync = Some(11.0);
            facts.last_successful_contact = Some(12.0);
            facts.last_error_class = Some(ErrorType::Client);
            facts.last_error_code = Some(409);
            facts.pending_confirmed = Some(3);
            facts.in_progress = true;
            facts.progress = "3/4".into();
            facts.link = Some(LinkFactState {
                pairing_required: true,
                ..LinkFactState::default()
            });
        }
        let health_path = crate::sync_health::sync_health_path(&config.state_dir());
        let before = fs::metadata(&health_path).unwrap().ino();
        client.publish_link_fact(crate::private_link::LinkFact::PairingRequired);
        assert_ne!(fs::metadata(&health_path).unwrap().ino(), before);
        let persisted: serde_json::Value =
            serde_json::from_slice(&fs::read(&health_path).unwrap()).unwrap();
        assert_eq!(persisted["last_successful_sync"], 11.0);
        assert_eq!(persisted["last_successful_contact"], 12.0);
        assert_eq!(persisted["last_error_class"], "client");
        assert_eq!(persisted["last_error_code"], 409);
        assert_eq!(persisted["pending_confirmed"], 3);
        assert_eq!(persisted["in_progress"], true);
        assert_eq!(persisted["progress"], "3/4");

        let state_dir = config.state_dir();
        let backup = state_dir.with_extension("backup");
        fs::rename(&state_dir, &backup).unwrap();
        fs::write(&state_dir, b"block directory creation").unwrap();
        client.publish_link_fact(crate::private_link::LinkFact::PrivateStateInvalid);
        assert_eq!(service.link_persistence_failure_count(), 1);
        fs::remove_file(&state_dir).unwrap();
        fs::rename(&backup, &state_dir).unwrap();
        client.publish_link_fact(crate::private_link::LinkFact::ConfigSanitationFailed);
        assert_eq!(service.link_persistence_failure_count(), 1);
        let persisted: serde_json::Value =
            serde_json::from_slice(&fs::read(&health_path).unwrap()).unwrap();
        assert_eq!(persisted["link"]["private_state_invalid"], true);
        assert_eq!(persisted["link"]["config_sanitation_failed"], true);

        let link_facts = client.link_facts();
        link_facts.owner_lost();
        let persisted: serde_json::Value =
            serde_json::from_slice(&fs::read(&health_path).unwrap()).unwrap();
        assert_eq!(persisted["link"]["transport_unavailable"], true);
        assert_eq!(persisted["link"]["private_state_invalid"], false);
        client.link_facts().begin_owner_generation();
        let persisted: serde_json::Value =
            serde_json::from_slice(&fs::read(&health_path).unwrap()).unwrap();
        assert_eq!(persisted["link"]["transport_unavailable"], false);

        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    // tests/test_sync_health_surfaces.py::test_404_query_cycle_drives_failing_state_on_all_surfaces
    // Named deviation: surface consumption belongs to the tray/CLI/D-Bus layers.
    #[tokio::test]
    async fn listing_404_drives_update_needed_derived_surfaces() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![(404, json!({}))]).await;
        worker.sync_pass().await;
        let health = derive_health(
            &worker.facts.lock().unwrap(),
            worker.clock.wall_seconds(),
            600.0,
        );
        assert_eq!(
            health.state,
            crate::sync_health::HealthState::UpdateRequired
        );
        assert_eq!(health.pending_display, "pending unconfirmed");
        assert_eq!(health.header_recording, "on, update required");
        assert_eq!(health.sni_status, "NeedsAttention");
        assert_eq!(health.dbus, "update-required");
        assert_eq!(health.cli, "sync: update required; update the solstone app");
        assert_eq!(health.doctor_severity, "fail");
    }

    fn set_mtime(path: &Path, seconds: f64) {
        File::open(path)
            .unwrap()
            .set_times(
                FileTimes::new()
                    .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs_f64(seconds)),
            )
            .unwrap();
    }

    // failed segments are kept indefinitely without server queries.
    #[tokio::test]
    async fn failed_segments_kept_indefinitely_across_passes() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300.failed", b"x");
        let bare = create_segment(&temp, "130000.failed", b"x");
        set_mtime(&segment, 1.0);
        set_mtime(&bare, 1.0);
        let (server, mut worker) = test_worker(&temp, vec![]).await;
        worker.sync_pass().await;
        worker.sync_pass().await;
        assert!(segment.exists());
        assert!(bare.exists());
        assert!(server.requests().is_empty());
    }

    // listing-path 400 records failure and quarantines no segment.
    #[tokio::test]
    async fn listing_client_error_keeps_every_segment_unquarantined() {
        let temp = tempfile::tempdir().unwrap();
        let first = create_segment(&temp, "120000_300", b"one");
        let second = create_segment(&temp, "130000_300", b"two");
        let (_server, mut worker) = test_worker(
            &temp,
            vec![(400, json!({})), (400, json!({})), (400, json!({}))],
        )
        .await;
        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[\"20260101/archon/120000_300\",\"20260101/archon/130000_300\"]}\n",
        )
        .unwrap();
        worker.sync_pass().await;
        assert!(first.exists());
        assert!(second.exists());
        assert!(!first.with_file_name("120000_300.failed").exists());
        assert!(!second.with_file_name("130000_300.failed").exists());
        assert_eq!(
            worker.facts.lock().unwrap().last_error_class,
            Some(ErrorType::Client)
        );
    }

    // A listing 401 opens a recoverable breaker; a later probe after cooldown resumes upload.
    #[tokio::test]
    async fn listing_401_opens_breaker_and_later_probe_resumes_upload() {
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(
            &temp,
            vec![
                (401, json!({})),
                (200, json!({"status":"ok"})),
                (200, json!({"status":"ok","segment":"120000_300"})),
            ],
        )
        .await;
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 100.0));
        worker.clock = clock.clone();

        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        clock.set_mono(131.0);
        assert!(worker.try_probe(false).await);
        worker.sync_pass().await;
        assert!(
            upload_hits(&server) >= 2,
            "requests: {:?}",
            server
                .requests()
                .iter()
                .map(|request| &request.uri)
                .collect::<Vec<_>>()
        );
    }

    // Both auth statuses open the breaker immediately, but only 403 is permanent and revokes.
    #[tokio::test]
    async fn auth_opens_immediately_but_only_403_is_permanent() {
        for status in [401, 403] {
            let temp = tempfile::tempdir().unwrap();
            let _segment = create_segment(&temp, "120000_300", b"screen");
            let (_server, mut worker) = test_worker(&temp, vec![(status, json!({}))]).await;
            worker.sync_pass().await;
            assert!(worker.circuit_open);
            assert_eq!(worker.consecutive_failures, 1);
            assert_eq!(worker.circuit_open_permanent, status == 403);
            assert_eq!(worker.client.is_revoked(), status == 403);
            assert_eq!(
                worker.facts.lock().unwrap().last_error_code,
                Some(i64::from(status))
            );
        }
    }

    // An upload 401 opens a recoverable breaker; a later probe after cooldown retries the POST.
    #[tokio::test]
    async fn upload_401_opens_recoverable_breaker_and_later_retries() {
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(
            &temp,
            vec![
                (401, json!({})),
                (200, json!({"status":"ok"})),
                (200, json!({"status":"ok","segment":"120000_300"})),
            ],
        )
        .await;
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 100.0));
        worker.clock = clock.clone();

        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        assert!(!worker.circuit_open_permanent);
        clock.set_mono(131.0);
        assert!(worker.try_probe(false).await);
        worker.sync_pass().await;
        assert!(upload_hits(&server) >= 2);
    }

    // upload_403_latches_permanently pins both revocation latches, not request counts.
    #[tokio::test]
    async fn upload_403_latches_permanently() {
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"screen");
        let (_server, mut worker) = test_worker(&temp, vec![(403, json!({}))]).await;
        worker.sync_pass().await;
        assert!(worker.circuit_open_permanent);
        assert!(worker.client.is_revoked());
    }

    // upload_401_records_and_persists_status pins POST status through durable facts.
    #[tokio::test]
    async fn upload_401_records_and_persists_status() {
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"screen");
        let (_server, mut worker) = test_worker(&temp, vec![(401, json!({}))]).await;
        worker.sync_pass().await;
        let facts = worker.facts.lock().unwrap().clone();
        assert_eq!(facts.last_error_class, Some(ErrorType::Auth));
        assert_eq!(facts.last_error_code, Some(401));
        let persisted = load_facts(&worker.config.state_dir());
        assert_eq!(persisted.last_error_class, Some(ErrorType::Auth));
        assert_eq!(persisted.last_error_code, Some(401));
    }

    // tests/test_sync.py::test_transient_allows_more_failures
    #[tokio::test]
    async fn transient_allows_four_failures() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![]).await;
        for _ in 0..4 {
            worker.record_failure(Some(ErrorType::Transient), None);
        }
        assert_eq!(worker.circuit_threshold(), 5);
        assert!(!worker.circuit_open);
    }

    // tests/test_sync.py::test_incompatible_opens_immediately
    #[tokio::test]
    async fn incompatible_opens_immediately_but_is_probeable() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![(404, json!({}))]).await;
        worker.sync_pass().await;
        assert!(worker.circuit_open);
        assert!(!worker.circuit_open_permanent);
        assert_eq!(worker.circuit_threshold(), 1);
    }

    async fn open_probe_worker(
        temp: &tempfile::TempDir,
        responses: Vec<(u16, Value)>,
    ) -> (LinkedMockServer, SyncWorker) {
        let (server, mut worker) = test_worker(temp, Vec::new()).await;
        for (status, body) in responses {
            server.enqueue_response(status, body.to_string());
        }
        worker.circuit_open = true;
        worker.circuit_open_since = 0.0;
        worker.circuit_cooldown = 30.0;
        worker.consecutive_failures = 5;
        worker.last_error_type = Some(ErrorType::Transient);
        worker.last_error_code = None;
        (server, worker)
    }

    // tests/test_sync.py::test_transient_circuit_recovers_after_cooldown
    #[tokio::test]
    async fn transient_circuit_recovers_after_cooldown() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) =
            open_probe_worker(&temp, vec![(200, json!({"status":"ok"}))]).await;
        assert!(worker.try_probe(false).await);
        assert!(!worker.circuit_open);
        assert_eq!(worker.consecutive_failures, 0);
    }

    // tests/test_sync.py::test_revoked_circuit_never_recovers
    #[tokio::test]
    async fn revoked_circuit_never_recovers() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = open_probe_worker(&temp, vec![]).await;
        worker.circuit_open_permanent = true;
        assert!(!worker.try_probe(false).await);
        assert!(worker.circuit_open);
        assert!(server.requests().is_empty());
    }

    // tests/test_sync.py::test_backoff_increases_on_failed_probe
    #[tokio::test]
    async fn backoff_increases_on_failed_probe() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = open_probe_worker(&temp, vec![(500, json!({}))]).await;
        assert!(!worker.try_probe(false).await);
        assert_eq!(worker.circuit_cooldown, 60.0);
    }

    // consecutive failed probes from a reachable open-breaker state climb the full ladder.
    #[tokio::test]
    async fn failed_probes_climb_full_backoff_ladder() {
        let temp = tempfile::tempdir().unwrap();
        let responses = (0..5).map(|_| (500, json!({}))).collect();
        let (_server, mut worker) = open_probe_worker(&temp, responses).await;
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 31.0));
        worker.clock = clock.clone();

        assert_eq!(worker.circuit_cooldown, 30.0);
        assert!(!worker.try_probe(false).await);
        assert_eq!(worker.circuit_cooldown, 60.0);
        clock.set_mono(92.0);
        assert!(!worker.try_probe(false).await);
        assert_eq!(worker.circuit_cooldown, 120.0);
        clock.set_mono(213.0);
        assert!(!worker.try_probe(false).await);
        assert_eq!(worker.circuit_cooldown, 240.0);
        clock.set_mono(454.0);
        assert!(!worker.try_probe(false).await);
        assert_eq!(worker.circuit_cooldown, 300.0);
        clock.set_mono(755.0);
        assert!(!worker.try_probe(false).await);
        assert_eq!(worker.circuit_cooldown, 300.0);
    }

    // tests/test_sync.py::test_full_reset_after_successful_probe
    #[tokio::test]
    async fn full_reset_after_successful_probe() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) =
            open_probe_worker(&temp, vec![(200, json!({"status":"ok"}))]).await;
        worker.circuit_cooldown = 120.0;
        worker.clock = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 121.0,
        });
        assert!(worker.try_probe(false).await);
        assert!(!worker.circuit_open);
        assert!(!worker.circuit_open_permanent);
        assert_eq!(worker.circuit_open_since, 0.0);
        assert_eq!(worker.circuit_cooldown, CIRCUIT_COOLDOWN_INITIAL);
        assert_eq!(worker.consecutive_failures, 0);
        assert_eq!(worker.last_error_type, None);
    }

    // tests/test_sync.py::test_cooldown_caps_at_max
    #[tokio::test]
    async fn cooldown_caps_at_max() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = open_probe_worker(&temp, vec![(500, json!({}))]).await;
        worker.circuit_cooldown = CIRCUIT_COOLDOWN_MAX;
        worker.clock = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 301.0,
        });
        assert!(!worker.try_probe(false).await);
        assert_eq!(worker.circuit_cooldown, CIRCUIT_COOLDOWN_MAX);
    }

    // tests/test_sync.py::test_skips_probe_before_cooldown_elapses
    #[tokio::test]
    async fn skips_probe_before_cooldown_elapses() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = open_probe_worker(&temp, vec![]).await;
        worker.circuit_open_since = 90.0;
        assert!(!worker.try_probe(false).await);
        assert!(server.requests().is_empty());
    }

    // tests/test_sync.py::test_query_failures_recover_to_connected
    #[tokio::test]
    async fn query_failures_recover_to_connected() {
        let temp = tempfile::tempdir().unwrap();
        let _segment = create_segment(&temp, "120000_300", b"screen");
        let mut responses = (0..5).map(|_| (500, json!({}))).collect::<Vec<_>>();
        responses.extend([(200, json!({"status":"ok"})), (200, json!({"status":"ok"}))]);
        let (server, mut worker) = test_worker(&temp, responses).await;
        worker.config.sync_max_retries = 1;
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 100.0));
        worker.clock = clock.clone();
        for step in 0..5 {
            clock.set_wall(1_800_000_000.0 + (step as f64) * 3601.0);
            worker.sync_pass().await;
        }
        assert!(worker.circuit_open);
        let last_step = 1_800_000_000.0 + 4.0 * 3601.0;
        assert_eq!(
            derive_health(&worker.facts.lock().unwrap(), last_step, 600.0).state,
            crate::sync_health::HealthState::Offline
        );
        assert_eq!(server.requests().len(), 5);

        clock.set_mono(131.0);
        let notify = Arc::clone(&worker.notify);
        let running = Arc::clone(&worker.running);
        let facts = Arc::clone(&worker.facts);
        let task = tokio::spawn(async move { worker.run().await });
        notify.notify_one();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if facts.lock().unwrap().pending_confirmed == Some(0) {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        running.store(false, Ordering::Release);
        notify.notify_one();
        task.await.unwrap();
        assert_eq!(
            derive_health(&facts.lock().unwrap(), last_step, 600.0).state,
            crate::sync_health::HealthState::Connected
        );
    }

    // A journal that stops answering while nothing is due to send: the pass's own clean
    // commit must not make it read as answering.
    #[tokio::test]
    async fn failed_idle_probe_stays_offline_after_the_pass() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![(503, json!({}))]).await;
        let now = worker.clock.wall_seconds();
        {
            let mut facts = worker.facts.lock().unwrap();
            facts.last_successful_contact = Some(now - 301.0);
            facts.episode_started = Some(now - 600.0);
            facts.pending_confirmed = Some(0);
        }
        worker.sync_pass().await;
        let facts = worker.facts.lock().unwrap().clone();
        assert_eq!(facts.last_successful_contact, Some(now - 301.0));
        assert_eq!(
            derive_health(&facts, now, 600.0).state,
            crate::sync_health::HealthState::Offline
        );
    }

    // One failed status check is not a drop: it leaves the facts the status reads alone, and
    // the next answer is heard at once.
    #[tokio::test]
    async fn a_failed_status_check_changes_nothing_the_status_reads() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(
            &temp,
            vec![(503, json!({})), (200, json!({"status": "ok"}))],
        )
        .await;
        let now = worker.clock.wall_seconds();
        {
            let mut facts = worker.facts.lock().unwrap();
            facts.last_successful_contact = Some(now - STATUS_CHECK_INTERVAL);
            facts.pending_confirmed = Some(0);
        }
        assert_eq!(worker.check_journal().await, Some(ErrorType::Transient));
        let facts = worker.facts.lock().unwrap().clone();
        assert_eq!(
            facts.last_successful_contact,
            Some(now - STATUS_CHECK_INTERVAL)
        );
        assert_eq!(facts.pending_confirmed, Some(0));
        assert_eq!(facts.last_error_class, None);
        assert!(facts.last_check_failed);

        worker.last_check = f64::NEG_INFINITY;
        assert_eq!(worker.check_journal().await, None);
        let facts = worker.facts.lock().unwrap().clone();
        assert_eq!(facts.last_successful_contact, Some(now));
        assert!(!facts.last_check_failed);
    }

    // The worker asks the journal once nothing has been heard for a check interval, and a
    // worker that has heard nothing yet waits a full interval from its own start.
    #[tokio::test]
    async fn the_next_wake_is_the_next_status_check_when_that_comes_first() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![]).await;
        let now = worker.clock.wall_seconds();
        worker.facts.lock().unwrap().last_successful_contact = Some(now - 10.0);
        assert_eq!(
            worker.next_wake(),
            Duration::from_secs_f64(STATUS_CHECK_INTERVAL)
        );
        worker.started = now - 100.0;
        assert_eq!(worker.next_wake(), Duration::from_secs(5));
        assert!(!worker.check_due());
        worker.facts.lock().unwrap().last_successful_contact = Some(now - 20.0);
        assert_eq!(worker.next_wake(), Duration::from_secs_f64(MIN_WAKE));
        assert!(worker.check_due());
    }

    #[tokio::test]
    async fn recent_receipt_timer_stops_once_settled_while_explicit_reconcile_still_clears_404() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = test_worker(&temp, Vec::new()).await;
        let triggered = Arc::new(AtomicBool::new(false));
        worker.imports = import_custody(
            &worker.config,
            &worker.client,
            SyncTrigger {
                notify: Arc::new(Notify::new()),
                pending_trigger: Arc::clone(&triggered),
            },
            worker.facts.clone(),
            crate::sleep_inhibit::SleepInhibit::disabled(),
        );
        let source = temp.path().join("recent.txt");
        fs::write(&source, b"recent receipt payload").unwrap();
        assert!(
            worker
                .imports
                .add_files(vec![source.display().to_string()])
                .await
        );
        server.set_route(
            "/api/system/status",
            200,
            json!({"version":{"current":"2.0.52"}}),
        );
        server.set_route(
            "/app/import/api/save",
            200,
            json!({
                "status": "staged",
                "path": "/imports/20261121_224001/recent.txt",
                "timestamp": "20261121_224001"
            }),
        );
        server.set_route(
            "/app/import/api/start",
            200,
            json!({"status": "ok", "task_id": "t1", "import_id": "20261121_224001"}),
        );
        worker.execute_pass().await.unwrap();

        assert!(!worker.circuit_open && !worker.circuit_open_permanent);
        assert!(!worker.imports.has_review_items());
        assert!(worker.imports.has_unresolved_recent_receipts());
        assert!(worker.imports.has_recent_receipt_candidates());
        assert_eq!(
            worker.imports.document().recent_receipts[0].outcome,
            crate::import::RecentReceiptOutcome::Arrived
        );

        let now = worker.clock.wall_seconds();
        let mono = worker.clock.monotonic_seconds();
        worker.facts.lock().unwrap().last_successful_contact = Some(now);
        worker.last_pass = mono;
        worker.last_check = mono;
        worker.last_review_reconcile = mono;
        assert_eq!(
            worker.next_wake(),
            Duration::from_secs_f64(REVIEW_RECONCILE_INTERVAL)
        );

        server.set_route(
            "/app/import/api/20261121_224001",
            200,
            json!({"timestamp": "20261121_224001", "status": "success"}),
        );
        worker
            .imports
            .reconcile_reviews(&worker.client, &worker.running)
            .await;
        assert_eq!(
            worker.imports.document().recent_receipts[0].outcome,
            crate::import::RecentReceiptOutcome::Completed
        );
        assert!(!worker.imports.has_unresolved_recent_receipts());
        assert!(worker.imports.has_recent_receipt_candidates());
        assert_eq!(
            worker.next_wake(),
            Duration::from_secs_f64(STATUS_CHECK_INTERVAL)
        );

        triggered.store(false, Ordering::Release);
        worker.imports.request_reconcile();
        assert!(triggered.load(Ordering::Acquire));
        server.set_route("/app/import/api/20261121_224001", 404, json!({}));
        worker
            .imports
            .reconcile_reviews(&worker.client, &worker.running)
            .await;
        assert_eq!(
            worker.imports.document().recent_receipts[0].outcome,
            crate::import::RecentReceiptOutcome::Arrived
        );
    }

    // An unanswered check never makes the worker spin: the next one waits a full interval,
    // and with the circuit open the probe's cooldown sets the pace.
    #[tokio::test]
    async fn an_unanswered_check_waits_a_full_interval_before_the_next() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![(503, json!({}))]).await;
        worker.started -= 100.0;
        assert!(worker.check_due());
        assert_eq!(worker.check_journal().await, Some(ErrorType::Transient));
        assert!(!worker.check_due());
        assert_eq!(
            worker.next_wake(),
            Duration::from_secs_f64(STATUS_CHECK_INTERVAL)
        );
        worker.circuit_open = true;
        worker.circuit_open_since = worker.clock.monotonic_seconds();
        assert_eq!(
            worker.next_wake(),
            Duration::from_secs_f64(CIRCUIT_COOLDOWN_INITIAL)
        );
        worker.circuit_open_permanent = true;
        assert_eq!(worker.next_wake(), Duration::from_secs_f64(PASS_INTERVAL));
    }

    fn make_pending_resumable_import(
        temp: &tempfile::TempDir,
        client: &Arc<UploadClient>,
        clock_ms: i64,
    ) -> crate::import::ImportHandle {
        let imports_root = temp.path().join("imports");
        let item_id = "0123456789abcdef0123456789abcdef";
        let item_dir = imports_root.join(item_id);
        fs::create_dir_all(&item_dir).unwrap();
        fs::write(item_dir.join("payload"), b"hello").unwrap();
        fs::write(
            item_dir.join("item.json"),
            json!({
                "id": item_id,
                "name": "note.txt",
                "mime": "text/plain",
                "size": 5,
                "phase": "pending",
                "may_have_saved": false,
                "saved": null,
                "refusal": null,
                "upload": {
                    "upload_id": "01234567-89ab-4def-8123-456789abcdef",
                    "instance_id": "inst-1",
                    "binding": "bind-1",
                    "remote_offset": 0,
                    "chunk_bytes": 1024,
                    "total_bytes": 5
                }
            })
            .to_string(),
        )
        .unwrap();
        let imports =
            crate::import::ImportHandle::new(imports_root, client, SyncTrigger::default())
                .with_clock_ms(Arc::new(move || clock_ms));
        imports.restore().unwrap();
        imports.note_transient_offline();
        imports
    }

    #[tokio::test]
    async fn next_wake_rests_when_unpaired_revoked_or_circuit_open() {
        // 1. Unpaired: rests at PASS_INTERVAL even past STATUS_CHECK_INTERVAL, past
        //    PASS_INTERVAL, and with a pending import retry queued.
        {
            let temp = tempfile::tempdir().unwrap();
            let (_server, mut worker) = test_worker(&temp, vec![]).await;
            let config = worker.config.clone();
            let clock = Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 1_000.0,
            });
            worker.clock = clock.clone();
            worker.client = Arc::new(crate::upload::capability_less_client_for_test(
                &config,
                clock.clone(),
            ));
            worker.started = 1_800_000_000.0 - 20.0;
            worker.last_pass = 1_000.0;
            assert_eq!(worker.next_wake(), Duration::from_secs_f64(PASS_INTERVAL));

            worker.last_pass = 1_000.0 - 120.0;
            assert_eq!(worker.next_wake(), Duration::from_secs_f64(PASS_INTERVAL));

            let imports = make_pending_resumable_import(&temp, &worker.client, 1_000);
            assert!(
                imports
                    .next_retry_delay()
                    .is_some_and(|d| d < Duration::from_secs_f64(PASS_INTERVAL))
            );
            worker.imports = imports;
            assert_eq!(worker.next_wake(), Duration::from_secs_f64(PASS_INTERVAL));
        }

        // 2. Negative twin: paired, non-revoked, circuit-closed with an overdue pass still
        //    wakes promptly at MIN_WAKE.
        {
            let temp = tempfile::tempdir().unwrap();
            let (_server, mut worker) = test_worker(&temp, vec![]).await;
            let now = worker.clock.monotonic_seconds();
            worker.last_pass = now - 120.0;
            assert_eq!(worker.next_wake(), Duration::from_secs_f64(MIN_WAKE));
        }

        // 3. Open circuit (non-permanent, non-revoked) with an overdue last_pass honors
        //    circuit_cooldown up to CIRCUIT_COOLDOWN_MAX and any shorter import retry delay.
        {
            let temp = tempfile::tempdir().unwrap();
            let (_server, mut worker) = test_worker(&temp, vec![]).await;
            let now = worker.clock.monotonic_seconds();
            worker.last_pass = now - 120.0;
            worker.circuit_open = true;
            worker.circuit_open_since = now;
            worker.circuit_cooldown = CIRCUIT_COOLDOWN_INITIAL;
            assert_eq!(
                worker.next_wake(),
                Duration::from_secs_f64(CIRCUIT_COOLDOWN_INITIAL)
            );

            worker.circuit_cooldown = CIRCUIT_COOLDOWN_MAX;
            assert_eq!(
                worker.next_wake(),
                Duration::from_secs_f64(CIRCUIT_COOLDOWN_MAX)
            );

            // Overdue probe without import retry wakes at MIN_WAKE.
            worker.circuit_open_since = now - CIRCUIT_COOLDOWN_MAX - 5.0;
            assert_eq!(worker.next_wake(), Duration::from_secs_f64(MIN_WAKE));

            // Pending import retry shorter than remaining cooldown wakes at retry_delay;
            // remaining cooldown shorter than retry_delay wakes at until_probe.
            let imports = make_pending_resumable_import(&temp, &worker.client, 1_000);
            let retry_delay = imports
                .next_retry_delay()
                .expect("resumable import retry delay");
            assert!(
                retry_delay > Duration::from_millis(50)
                    && retry_delay < Duration::from_secs_f64(CIRCUIT_COOLDOWN_INITIAL),
                "unexpected retry_delay {retry_delay:?}"
            );
            worker.imports = imports;
            worker.circuit_open_since = now;
            worker.circuit_cooldown = CIRCUIT_COOLDOWN_INITIAL;
            assert_eq!(worker.next_wake(), retry_delay);

            worker.circuit_open_since = now - (CIRCUIT_COOLDOWN_INITIAL - 0.2);
            assert!(
                (worker.next_wake().as_secs_f64() - 0.2).abs() < 1e-6,
                "got {:?}",
                worker.next_wake()
            );
        }

        // 4. Independent arms: revoked alone (not permanent) and permanent alone (not revoked)
        //    both rest at PASS_INTERVAL even with overdue pass/check and queued import retry.
        {
            let temp = tempfile::tempdir().unwrap();
            let (_server, mut worker) = test_worker(&temp, vec![]).await;
            let now_mono = worker.clock.monotonic_seconds();
            let now_wall = worker.clock.wall_seconds();
            worker.started = now_wall - 120.0;
            worker.last_pass = now_mono - 120.0;
            let imports = make_pending_resumable_import(&temp, &worker.client, 1_000);
            assert!(
                imports
                    .next_retry_delay()
                    .is_some_and(|d| d < Duration::from_secs_f64(PASS_INTERVAL))
            );
            worker.imports = imports;

            worker.client.revoke_for_test();
            assert!(!worker.circuit_open);
            assert!(!worker.circuit_open_permanent);
            assert_eq!(worker.next_wake(), Duration::from_secs_f64(PASS_INTERVAL));
        }

        {
            let temp = tempfile::tempdir().unwrap();
            let (_server, mut worker) = test_worker(&temp, vec![]).await;
            let now_mono = worker.clock.monotonic_seconds();
            let now_wall = worker.clock.wall_seconds();
            worker.started = now_wall - 120.0;
            worker.last_pass = now_mono - 120.0;
            let imports = make_pending_resumable_import(&temp, &worker.client, 1_000);
            assert!(
                imports
                    .next_retry_delay()
                    .is_some_and(|d| d < Duration::from_secs_f64(PASS_INTERVAL))
            );
            worker.imports = imports;

            assert!(!worker.client.is_revoked());
            worker.circuit_open_permanent = true;
            assert_eq!(worker.next_wake(), Duration::from_secs_f64(PASS_INTERVAL));
        }
    }

    #[tokio::test]
    async fn revoked_warning_logs_once_per_association() {
        #[derive(Clone)]
        struct Buffer(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Buffer {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let peer_a = PrivateLinkPeer::start().await;
        let peer_b = PrivateLinkPeer::start().await;
        let config = Config {
            stream: "desktop".to_owned(),
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        config.ensure_dirs().unwrap();
        let session_a =
            start_private_link_session(&config.config_dir, peer_a.credential(), "desktop")
                .await
                .unwrap();
        let session_b = start_private_link_session(
            &temp.path().join("config-b"),
            peer_b.credential(),
            "desktop",
        )
        .await
        .unwrap();
        let clock = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 100.0,
        });
        let client = Arc::new(UploadClient::new(
            &config,
            session_a.capability(),
            clock.clone(),
        ));
        client.revoke_for_test();
        let notify = Arc::new(Notify::new());
        let running = Arc::new(AtomicBool::new(true));
        let mut worker = SyncWorker::new(
            config,
            Arc::clone(&client),
            clock,
            SyncControl::test_new(
                Arc::clone(&notify),
                Arc::new(AtomicBool::new(false)),
                Arc::clone(&running),
            ),
            Arc::new(Mutex::new(SyncFacts::default())),
            Arc::new(AtomicU8::new(0)),
            None,
        );

        let output = Arc::new(Mutex::new(Vec::new()));
        let writer = Buffer(Arc::clone(&output));
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let task = tokio::spawn(async move { worker.run().await }.with_subscriber(subscriber));

        // Multiple wakes while revoked on association A emit the warning once.
        for _ in 0..4 {
            notify.notify_one();
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
        }
        let count_after_first = String::from_utf8(output.lock().unwrap().clone())
            .unwrap()
            .matches("Sync refused: observer credential is revoked")
            .count();
        assert_eq!(count_after_first, 1);

        // Switching to association B and revoking it logs once more (and not twice).
        client.prepare_new_owner();
        client.install_capability(session_b.capability());
        client.revoke_for_test();
        for _ in 0..3 {
            notify.notify_one();
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
        }
        running.store(false, Ordering::Release);
        notify.notify_one();
        task.await.unwrap();

        let text = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert_eq!(
            text.matches("Sync refused: observer credential is revoked")
                .count(),
            2,
            "{text}"
        );
        session_a.shutdown().await.unwrap();
        session_b.shutdown().await.unwrap();
        peer_a.shutdown().await;
        peer_b.shutdown().await;
    }

    // A pass that sends nothing and hears nothing must not move "last delivery" forward.
    #[tokio::test]
    async fn quiet_pass_dates_sync_from_the_journals_last_answer() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![]).await;
        let now = worker.clock.wall_seconds();
        worker.facts.lock().unwrap().last_successful_contact = Some(now - 5.0);
        worker.sync_pass().await;
        let facts = worker.facts.lock().unwrap().clone();
        assert_eq!(facts.last_successful_sync, Some(now - 5.0));
        assert_eq!(facts.pending_confirmed, Some(0));
    }

    // sustained_401_retries_stay_bounded drives only MutableClock and one wake per step.
    // The conservative bound is 5 + ceil(log2(300 / 30)) + ceil(14400 / 300) + 1
    // = 5 + 4 + 48 + 1 = 58; a 401 actually opens at CIRCUIT_THRESHOLD_AUTH.
    #[tokio::test]
    async fn sustained_401_retries_stay_bounded() {
        let temp = tempfile::tempdir().unwrap();
        let responses = (0..240).map(|_| (401, json!({}))).collect();
        let (server, mut worker) = open_probe_worker(&temp, responses).await;
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 0.0));
        worker.clock = clock.clone();
        let notify = Arc::clone(&worker.notify);
        let running = Arc::clone(&worker.running);
        let task = tokio::spawn(async move {
            worker.run().await;
            worker
        });

        for step in 1..=240 {
            clock.set_mono(f64::from(step * 60));
            notify.notify_one();
            tokio::time::sleep(Duration::from_millis(2)).await;
        }

        running.store(false, Ordering::Release);
        notify.notify_one();
        let worker = task.await.unwrap();
        let ramp_steps = (CIRCUIT_COOLDOWN_MAX / CIRCUIT_COOLDOWN_INITIAL)
            .log2()
            .ceil() as usize;
        let capped_steps = (14_400.0 / CIRCUIT_COOLDOWN_MAX).ceil() as usize;
        let bound = CIRCUIT_THRESHOLD_TRANSIENT as usize + ramp_steps + capped_steps + 1;
        assert!(
            server.request_count("/app/devices/ingest")
                + server.request_count("/app/devices/system/status")
                <= bound,
            "listing retries exceeded conservative bound {bound}"
        );
        assert_eq!(worker.circuit_cooldown, CIRCUIT_COOLDOWN_MAX);
    }

    // sync shutdown releases the walker without retaining or cancelling the upload client.
    #[tokio::test]
    async fn sync_shutdown_releases_client_without_cancelling_it() {
        let temp = tempfile::tempdir().unwrap();
        let server = MockServer::new(vec![]).await;
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let service = SyncService::start(
            config,
            Arc::clone(&client),
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        service.shutdown(Duration::from_secs(1)).await.unwrap();
        assert_eq!(Arc::strong_count(&client), 1);
    }

    // A no-network reading left by an earlier run must not outlive it.
    #[tokio::test]
    async fn startup_forgets_an_earlier_runs_network_state() {
        let temp = tempfile::tempdir().unwrap();
        let (server, _worker) = test_worker(&temp, vec![]).await;
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        save_facts(
            &config.state_dir(),
            &SyncFacts {
                no_network: true,
                last_check_failed: true,
                ..SyncFacts::default()
            },
        )
        .unwrap();
        let clock = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 0.0,
        });
        let client = Arc::new(UploadClient::new(
            &config,
            server.capability(),
            clock.clone(),
        ));
        let service = SyncService::start(config, client, clock);
        let facts = service.sampler_handle().facts();
        assert!(!facts.no_network);
        assert!(!facts.last_check_failed);
        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    // tests/test_sync.py::test_startup_forces_in_progress_false
    #[tokio::test]
    async fn startup_forces_in_progress_false() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        save_facts(
            &config.state_dir(),
            &SyncFacts {
                in_progress: true,
                progress: "uploading".to_owned(),
                ..SyncFacts::default()
            },
        )
        .unwrap();
        let client = Arc::new(crate::upload::capability_less_client_for_test(
            &config,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let service = SyncService::start(
            config.clone(),
            client,
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        service.shutdown(Duration::from_secs(1)).await.unwrap();
        let facts = load_facts(&config.state_dir());
        assert!(!facts.in_progress);
        assert!(facts.progress.is_empty());
    }

    // tests/test_sync.py::test_today_success_and_older_404_is_update_needed
    #[tokio::test]
    async fn today_success_and_older_404_is_update_needed() {
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"x");
        let (_server, mut worker) = test_worker(&temp, vec![(404, json!({}))]).await;
        worker.sync_pass().await;
        let facts = worker.facts.lock().unwrap().clone();
        assert_eq!(facts.last_error_class, Some(ErrorType::Incompatible));
        assert_eq!(facts.last_error_code, Some(404));
        assert_eq!(facts.pending_confirmed, None);
    }

    // tests/test_sync.py::test_failed_query_clears_prior_pending_zero
    #[tokio::test]
    async fn failed_query_clears_prior_pending_zero() {
        let temp = tempfile::tempdir().unwrap();
        let _segment = create_segment(&temp, "120000_300", b"screen");
        let responses = (0..5).map(|_| (500, json!({}))).collect();
        let (_server, mut worker) = test_worker(&temp, responses).await;
        worker.facts.lock().unwrap().pending_confirmed = Some(0);
        worker.sync_pass().await;
        assert_eq!(worker.facts.lock().unwrap().pending_confirmed, Some(1));
        for _ in 0..4 {
            worker.sync_pass().await;
        }
        assert_eq!(worker.facts.lock().unwrap().pending_confirmed, None);
    }

    // tests/test_sync.py::test_successful_cleanup_after_clean_pass_keeps_connected
    #[tokio::test]
    async fn successful_cleanup_after_clean_pass_keeps_connected() {
        let temp = tempfile::tempdir().unwrap();
        let _segment = create_segment(&temp, "120000_300", b"screen");
        let (_server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status":"ok","segment":"120000_300"}))],
        )
        .await;
        worker.sync_pass().await;
        assert_eq!(
            derive_health(
                &worker.facts.lock().unwrap(),
                worker.clock.wall_seconds(),
                600.0
            )
            .state,
            crate::sync_health::HealthState::Connected
        );
    }

    async fn cleanup_worker_with_segment(
        temp: &tempfile::TempDir,
        name: &str,
        responses: Vec<(u16, Value)>,
        synced: bool,
    ) -> (LinkedMockServer, SyncWorker, PathBuf) {
        let segment = create_segment(temp, name, b"screen");
        let (server, worker) = test_worker(temp, responses).await;
        if synced {
            let files = eligible_files(&segment).unwrap_or_default();
            let mut ack_files = Vec::new();
            for f in &files {
                let fname = f.file_name().unwrap().to_str().unwrap();
                let meta = f.metadata().unwrap();
                let sha = sha256_file(f).unwrap();
                let stamp = file_stamp(f).unwrap();
                ack_files.push(IngestAckFile {
                    submitted: fname.to_owned(),
                    written: fname.to_owned(),
                    size: meta.len(),
                    sha256: sha,
                    disposition: "written".to_owned(),
                    stamp,
                });
            }
            let (cur_id, cur_pair) = worker.current_identity_and_pairing();
            let ack = IngestAck {
                day: "20260101".to_string(),
                stream: "archon".to_string(),
                local_key: name.to_string(),
                identity_key: cur_id.unwrap_or_default(),
                pairing_id: cur_pair.unwrap_or_default(),
                proof: "upload".to_string(),
                physical_stream: None,
                physical_segment: None,
                files: ack_files,
            };
            let _ = write_ack(&segment, &ack);
        } else if !name.ends_with(".incomplete") && !name.ends_with(".failed") {
            let rel = format!("20260101/archon/{name}");
            let _ = fs::write(
                worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
                serde_json::to_string(&serde_json::json!({ "segments": [rel] })).unwrap(),
            );
        }
        (server, worker, segment)
    }

    // tests/test_sync.py::test_keeps_unconfirmed_on_server
    #[tokio::test]
    async fn keeps_unconfirmed_on_server() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker, segment) = cleanup_worker_with_segment(
            &temp,
            "120000_300",
            vec![(200, custody(Vec::new())), (500, json!({}))],
            false,
        )
        .await;
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
    }

    // tests/test_sync.py::test_keeps_segments_not_in_synced_days
    #[tokio::test]
    async fn keeps_segments_not_in_synced_days() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker, segment) =
            cleanup_worker_with_segment(&temp, "120000_300", vec![(500, json!({}))], false).await;
        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[]}\n",
        )
        .unwrap();
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
        assert!(
            !server
                .requests()
                .iter()
                .any(|r| r.uri.contains("/segments/") || r.uri.contains("day-custody"))
        );
    }

    // tests/test_sync.py::test_keeps_when_server_unreachable
    #[tokio::test]
    async fn keeps_when_server_unreachable() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker, segment) = cleanup_worker_with_segment(
            &temp,
            "120000_300",
            vec![(500, json!({})), (500, json!({}))],
            false,
        )
        .await;
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
    }

    #[tokio::test]
    async fn linked_disconnect_never_deletes_unproven_segment() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let legacy = MockServer::new(vec![]).await;
        let peer = PrivateLinkPeer::start().await;
        let config = Config {
            stream: "host".into(),
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let session = start_private_link_session(&config.config_dir, peer.credential(), "host")
            .await
            .unwrap();
        let clock = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 100.0,
        });
        let client = Arc::new(UploadClient::new(
            &config,
            session.capability(),
            clock.clone(),
        ));
        let mut worker = SyncWorker::new(
            config,
            client,
            clock,
            SyncControl::test_new(
                Arc::new(Notify::new()),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(true)),
            ),
            Arc::new(Mutex::new(SyncFacts::default())),
            Arc::new(AtomicU8::new(0)),
            None,
        );
        peer.shutdown().await;
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
        assert!(legacy.requests().is_empty());
        drop(worker);
        session.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn slow_linked_response_does_not_delete_unproven_segment() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(&temp, vec![(500, json!({}))]).await;
        let gate = Arc::new(Notify::new());
        server.enqueue_gated_response(
            200,
            serde_json::to_vec(&custody(Vec::new())).unwrap(),
            gate.clone(),
        );
        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[\"20260101/archon/120000_300\"]}\n",
        )
        .unwrap();
        let mut cleanup = Box::pin(worker.cleanup_synced_segments());
        tokio::select! {
            () = &mut cleanup => panic!("slow linked response completed before release"),
            () = async {
                while server.requests().is_empty() {
                    tokio::task::yield_now().await;
                }
            } => {}
        }
        assert!(segment.exists());
        gate.notify_one();
        cleanup.await;
        assert!(segment.exists());
    }

    // tests/test_sync.py::test_never_touches_incomplete
    #[tokio::test]
    async fn never_touches_incomplete() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000.incomplete", b"incomplete");
        let complete = create_segment(&temp, "140000_300", b"complete");
        let sha = sha256_file(&complete.join("screen.webm")).unwrap();
        let (_server, mut worker) = test_worker(
            &temp,
            vec![(
                200,
                listing_with_size("140000_300", "screen.webm", Some("present"), &sha, 8),
            )],
        )
        .await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &complete,
            "140000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&complete, &ack).unwrap();
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
        assert!(!complete.exists());
    }

    // tests/test_sync.py::test_retention_zero_deletes_immediately
    #[tokio::test]
    async fn confirmed_segment_deletes_immediately() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let (_server, mut worker) = test_worker(&temp, vec![]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &segment,
            "120000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&segment, &ack).unwrap();
        worker.cleanup_synced_segments().await;
        assert!(!segment.exists());
    }

    // tests/test_sync.py::test_never_cleans_today
    #[tokio::test]
    async fn confirmed_segment_today_is_deleted_immediately() {
        let temp = tempfile::tempdir().unwrap();
        let today = timestamp_parts(1_800_000_000.0).0;
        let segment = temp
            .path()
            .join("captures")
            .join(&today)
            .join("archon/120000_300");
        fs::create_dir_all(&segment).unwrap();
        fs::write(segment.join("screen.webm"), b"x").unwrap();
        let (server, mut worker) = test_worker(&temp, vec![]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &segment,
            "120000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&segment, &ack).unwrap();
        worker.cleanup_synced_segments().await;
        assert!(!segment.exists());
        assert!(server.requests().is_empty());
    }

    // tests/test_sync.py::test_cleans_empty_dirs
    #[tokio::test]
    async fn cleans_empty_dirs() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let sha = sha256_file(&segment.join("screen.webm")).unwrap();
        let day = segment.parent().unwrap().parent().unwrap().to_path_buf();
        let (_server, mut worker) = test_worker(
            &temp,
            vec![(
                200,
                listing_with_size("120000_300", "screen.webm", Some("present"), &sha, 6),
            )],
        )
        .await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &segment,
            "120000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&segment, &ack).unwrap();
        worker.cleanup_synced_segments().await;
        assert!(!day.exists());
    }

    // Server aliases do not change the local segment identity used by cleanup.
    #[tokio::test]
    async fn acknowledged_segment_cleanup_ignores_server_alias() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(&temp, vec![]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &segment,
            "120000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        fs::write(segment.join(SERVER_KEY_FILENAME), "renamed\n").unwrap();
        write_ack(&segment, &ack).unwrap();
        worker.cleanup_synced_segments().await;
        assert!(!segment.exists());
        assert!(server.requests().is_empty());
    }

    // tests/test_sync.py::test_failed_segments_kept_if_day_not_synced
    #[tokio::test]
    async fn failed_segments_kept_if_day_not_synced() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker, segment) =
            cleanup_worker_with_segment(&temp, "120000_300.failed", vec![], false).await;
        set_mtime(&segment, worker.clock.wall_seconds());
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
        assert!(server.requests().is_empty());
    }

    // tests/test_sync.py::test_failed_segments_kept_within_retention
    #[tokio::test]
    async fn failed_segments_kept_indefinitely_without_server_query() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp
            .path()
            .join("captures/20260101/archon/120000_300.failed");
        fs::create_dir_all(&segment).unwrap();
        fs::write(segment.join("screen.webm"), b"bad").unwrap();
        set_mtime(&segment, 1.0);
        let (server, mut worker) = test_worker(&temp, vec![]).await;
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
        assert!(server.requests().is_empty());
    }

    // tests/test_sync.py::test_incomplete_still_skipped
    #[tokio::test]
    async fn incomplete_still_skipped() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker, segment) = cleanup_worker_with_segment(
            &temp,
            "120000.incomplete",
            vec![(200, custody(Vec::new()))],
            false,
        )
        .await;
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
    }

    // upload success separates two runs of four transient failures.
    #[tokio::test]
    async fn upload_success_resets_four_plus_four_failures() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"x");
        let (_server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status":"ok","segment":"120000_300"}))],
        )
        .await;
        for _ in 0..4 {
            worker.record_failure(Some(ErrorType::Transient), None);
        }
        assert_eq!(
            worker.upload_segment("20260101", &segment).await,
            UploadOutcome::Acked
        );
        for _ in 0..4 {
            worker.record_failure(Some(ErrorType::Transient), None);
        }
        assert_eq!(worker.consecutive_failures, 4);
        assert!(!worker.circuit_open);
    }

    // a successful day listing records contact without resetting failures.
    #[tokio::test]
    async fn listing_success_then_fifth_failure_opens() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![(200, custody(Vec::new()))]).await;
        for _ in 0..4 {
            worker.record_failure(Some(ErrorType::Transient), None);
        }
        let result = worker.client.fetch_day_custody("20260101").await;
        assert!(result.error_type.is_none());
        worker.record_contact(false);
        worker.record_failure(Some(ErrorType::Transient), None);
        assert_eq!(worker.consecutive_failures, 5);
        assert!(worker.circuit_open);
    }

    // successful pass commit is the third breaker reset site.
    #[tokio::test]
    async fn successful_pass_commit_resets_breaker_failures() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![]).await;
        for _ in 0..4 {
            worker.record_failure(Some(ErrorType::Transient), None);
        }
        worker.commit_pass_result(true, None, None, Some(0), false);
        assert_eq!(worker.consecutive_failures, 0);
        assert_eq!(worker.last_error_type, None);
    }

    // an unproven v3 envelope never authorizes deletion.
    #[tokio::test]
    async fn cleanup_total_mismatch_disables_deletion() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let (server, mut worker) = test_worker(&temp, vec![(500, json!({}))]).await;
        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[\"20260101/archon/120000_300\"]}\n",
        )
        .unwrap();
        server.enqueue_day_custody(
            DayCustodyFixture::new(
                "20260101",
                vec![json!({"key":"120000_300", "observed":true, "files":[]})],
            )
            .with_segments_total(2),
        );
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
    }

    // cleanup query failure skips the entire day.
    #[tokio::test]
    async fn cleanup_query_failure_skips_day() {
        let temp = tempfile::tempdir().unwrap();
        let (_server, mut worker, segment) = cleanup_worker_with_segment(
            &temp,
            "120000_300",
            vec![(500, json!({})), (500, json!({}))],
            false,
        )
        .await;
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
    }

    // one proven segment is deleted while an unproven sibling survives.
    #[tokio::test]
    async fn cleanup_deletes_proven_sibling_only() {
        let temp = tempfile::tempdir().unwrap();
        let proven = create_segment(&temp, "120000_300", b"one");
        let unproven = create_segment(&temp, "130000_300", b"two");
        let sha_proven = sha256_file(&proven.join("screen.webm")).unwrap();
        let (_server, mut worker) = test_worker(
            &temp,
            vec![
                (
                    200,
                    listing_with_size("120000_300", "screen.webm", Some("present"), &sha_proven, 3),
                ),
                (500, json!({})),
            ],
        )
        .await;
        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[\"20260101/archon/130000_300\"]}\n",
        )
        .unwrap();
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &proven,
            "120000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&proven, &ack).unwrap();
        worker.cleanup_synced_segments().await;
        assert!(!proven.exists());
        assert!(unproven.exists());
    }

    // one unproven local file keeps the whole segment.
    #[tokio::test]
    async fn cleanup_unproven_file_keeps_whole_segment() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"one");
        fs::write(segment.join("audio.flac"), b"two").unwrap();
        let (_server, mut worker) = test_worker(&temp, vec![(500, json!({}))]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &segment,
            "120000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        let mut ack_without_audio = ack.clone();
        ack_without_audio
            .files
            .retain(|f| f.submitted != "audio.flac");
        write_ack(&segment, &ack_without_audio).unwrap();
        worker.cleanup_synced_segments().await;
        assert!(segment.exists());
        assert!(!segment.join(INGEST_ACK_FILENAME).exists());
        assert!(segment.join("screen.webm").exists());
        assert!(segment.join("audio.flac").exists());
    }

    // a day with an attempted upload is not marked synced in that pass.
    #[tokio::test]
    async fn pending_upload_day_is_not_marked_synced() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"x");
        let (_server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status":"ok","segment":"120000_300"}))],
        )
        .await;
        worker.sync_pass().await;
        assert!(!segment.exists());
    }

    // day-name age, not directory mtime, controls positive retention.
    #[tokio::test]
    async fn confirmed_segment_deleted_regardless_of_day_or_mtime() {
        let temp = tempfile::tempdir().unwrap();
        let old = create_segment(&temp, "120000_300", b"old");
        set_mtime(old.parent().unwrap().parent().unwrap(), 1_800_000_000.0);
        let (_server, mut worker) = test_worker(&temp, vec![]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &old,
            "120000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&old, &ack).unwrap();
        worker.cleanup_synced_segments().await;
        assert!(!old.exists());
    }

    // Negative pending values persist unchanged.
    #[tokio::test]
    async fn negative_pending_round_trips() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let facts = SyncFacts {
            pending_confirmed: Some(-5),
            ..SyncFacts::default()
        };
        save_facts(&config.state_dir(), &facts).unwrap();
        assert_eq!(load_facts(&config.state_dir()).pending_confirmed, Some(-5));
    }

    // a completion notification starts a pass.
    #[tokio::test]
    async fn completion_trigger_starts_pass() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp.path().join("captures/20260101/archon/120000_300");
        fs::create_dir_all(&segment).unwrap();
        fs::write(segment.join("screen.webm"), b"video").unwrap();
        let server =
            MockServer::new(vec![(200, json!({"status":"ok","segment":"120000_300"}))]).await;
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let service = SyncService::start(
            config,
            client,
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        service.trigger();
        wait_for_requests(&server, 1).await;
        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    // the periodic timeout starts a pass without a completion trigger.
    #[tokio::test(start_paused = true)]
    async fn periodic_sixty_seconds_starts_pass() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(crate::upload::capability_less_client_for_test(
            &config,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let service = SyncService::start(
            config.clone(),
            client,
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        tokio::time::advance(Duration::from_secs(60)).await;
        service.shutdown(Duration::from_secs(1)).await.unwrap();
        assert!(!config.state_dir().join("synced_days.json").exists());
        assert!(
            !config.captures_dir().exists()
                || fs::read_dir(config.captures_dir())
                    .unwrap()
                    .next()
                    .is_none()
        );
    }

    // full reconciliation repeats only after an injected wall day elapses.
    #[tokio::test]
    async fn acknowledged_segment_makes_no_requests_across_passes() {
        let temp = tempfile::tempdir().unwrap();
        let segment = temp.path().join("captures/20260101/archon/120000_300");
        fs::create_dir_all(&segment).unwrap();
        let media = segment.join("screen.webm");
        fs::write(&media, b"screen").unwrap();
        let server = MockServer::new(vec![]).await;
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let (cur_id, cur_pair) = {
            let cap = client.capability().unwrap();
            let writer = cap.writer();
            (
                writer.identity_key().to_string(),
                writer.pairing_id().to_string(),
            )
        };
        let ack = create_test_ack(&segment, "120000_300", &cur_id, &cur_pair);
        write_ack(&segment, &ack).unwrap();
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 0.0));
        let service = SyncService::start(config, client, clock.clone());
        service.trigger();
        let start = std::time::Instant::now();
        while segment.exists() && start.elapsed() < Duration::from_secs(2) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(!segment.exists());
        clock.set_wall(1_800_086_401.0);
        service.trigger();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(server.requests().len(), 0);
        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    // distinct days are queried newest first.
    #[tokio::test]
    async fn sync_queries_distinct_days_newest_first() {
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("captures/20250101/archon/1");
        let b = temp.path().join("captures/20260101/archon/1");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("screen.webm"), b"a").unwrap();
        fs::write(b.join("screen.webm"), b"b").unwrap();
        let (server, mut worker) = test_worker(
            &temp,
            vec![
                (200, json!({"status":"ok","segment":"1"})),
                (200, json!({"status":"ok","segment":"1"})),
            ],
        )
        .await;
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 2);
    }

    // triggers during an active request coalesce into one non-overlapping follow-up.
    #[tokio::test]
    async fn active_walk_trigger_coalesces_without_overlap() {
        let temp = tempfile::tempdir().unwrap();
        let seg1 = temp.path().join("captures/20260101/archon/1");
        fs::create_dir_all(&seg1).unwrap();
        fs::write(seg1.join("screen.webm"), b"1").unwrap();
        let (server, gate) = MockServer::gated().await;
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let service = SyncService::start(
            config,
            client,
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        service.trigger();
        wait_for_requests(&server, 1).await;
        let seg2 = temp.path().join("captures/20260101/archon/2");
        fs::create_dir_all(&seg2).unwrap();
        fs::write(seg2.join("screen.webm"), b"2").unwrap();
        service.trigger();
        service.trigger();
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        assert_eq!(server.requests().len(), 1);
        gate.notify_one();
        wait_for_requests(&server, 2).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        assert_eq!(server.requests().len(), 2);
        gate.notify_waiters();
        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    // shutdown cancels a blocked walk and leaves parseable facts.
    #[tokio::test]
    async fn shutdown_mid_walk_is_prompt_and_state_remains_valid() {
        let temp = tempfile::tempdir().unwrap();
        let seg = temp.path().join("captures/20260101/archon/1");
        fs::create_dir_all(&seg).unwrap();
        fs::write(seg.join("screen.webm"), b"1").unwrap();
        let (server, _gate) = MockServer::gated().await;
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let service = SyncService::start(
            config.clone(),
            client,
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        service.trigger();
        wait_for_requests(&server, 1).await;
        service.shutdown(Duration::from_secs(1)).await.unwrap();
        let text =
            fs::read_to_string(crate::sync_health::sync_health_path(&config.state_dir())).unwrap();
        assert!(serde_json::from_str::<Value>(&text).unwrap().is_object());
    }

    // an injected pass failure is supervised and the next trigger runs.
    #[tokio::test]
    async fn injected_pass_error_does_not_kill_worker() {
        #[derive(Clone)]
        struct Buffer(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Buffer {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = test_worker(&temp, vec![(200, custody(Vec::new()))]).await;
        worker.fail_next_pass = true;
        let notify = Arc::clone(&worker.notify);
        let running = Arc::clone(&worker.running);
        let output = Arc::new(Mutex::new(Vec::new()));
        let writer = Buffer(Arc::clone(&output));
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let task = tokio::spawn(async move { worker.run().await }.with_subscriber(subscriber));
        notify.notify_one();
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        assert!(server.requests().is_empty());
        notify.notify_one();
        server.wait_for_requests(1).await;
        running.store(false, Ordering::Release);
        notify.notify_one();
        task.await.unwrap();
        let output = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert_eq!(output.matches("Sync error").count(), 1);
    }

    // cleanup failure is contained and a later trigger still runs.
    #[tokio::test]
    async fn cleanup_error_does_not_kill_worker() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"screen");
        let ack = create_test_ack(&segment, "120000_300", "", "");
        write_ack(&segment, &ack).unwrap();
        let server = MockServer::new(vec![
            (200, json!({"status":"ok"})),
            (500, json!({})),
            (200, json!({"status":"ok"})),
        ])
        .await;
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let service = SyncService::start(
            config,
            client,
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        service.trigger();
        for _ in 0..100 {
            if !segment.exists() {
                break;
            }
            tokio::task::yield_now().await;
        }
        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    #[tokio::test]
    async fn revoked_worker_makes_no_requests() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let config = Config {
            stream: "desktop".to_owned(),
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let session = start_private_link_session(&config.config_dir, peer.credential(), "desktop")
            .await
            .unwrap();
        let client = Arc::new(UploadClient::new(
            &config,
            session.capability(),
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        ));
        client.revoke_for_test();
        let notify = Arc::new(Notify::new());
        let running = Arc::new(AtomicBool::new(true));
        let mut worker = SyncWorker::new(
            config,
            client,
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
            SyncControl::test_new(
                notify.clone(),
                Arc::new(AtomicBool::new(false)),
                running.clone(),
            ),
            Arc::new(Mutex::new(SyncFacts::default())),
            Arc::new(AtomicU8::new(0)),
            None,
        );
        let task = tokio::spawn(async move { worker.run().await });
        notify.notify_one();
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
        running.store(false, Ordering::Release);
        notify.notify_one();
        task.await.unwrap();
        assert!(peer.requests().is_empty());
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn unpaired_worker_does_not_busy_loop_or_emit_refusal_noise() {
        #[derive(Clone)]
        struct Buffer(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Buffer {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = test_worker(&temp, vec![]).await;
        let config = worker.config.clone();
        worker.client = Arc::new(crate::upload::capability_less_client_for_test(
            &config,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let notify = Arc::clone(&worker.notify);
        let running = Arc::clone(&worker.running);
        let output = Arc::new(Mutex::new(Vec::new()));
        let writer = Buffer(Arc::clone(&output));
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let task = tokio::spawn(async move { worker.run().await }.with_subscriber(subscriber));
        notify.notify_one();
        for _ in 0..30 {
            tokio::task::yield_now().await;
        }
        notify.notify_one();
        for _ in 0..30 {
            tokio::task::yield_now().await;
        }
        running.store(false, Ordering::Release);
        notify.notify_one();
        task.await.unwrap();
        assert!(server.requests().is_empty());
        let output = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert!(!output.contains("Sync refused"), "{output}");
        assert!(!output.contains("Sync error"), "{output}");
    }

    // a completion racing shutdown drains one walker pass before join completes.
    #[tokio::test]
    async fn final_completion_trigger_drains_before_shutdown_returns() {
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"final screen");
        let server = MockServer::new(vec![
            (200, custody(Vec::new())),
            (200, custody(Vec::new())),
            (200, json!({"status": "ok", "segment": "120000_300"})),
        ])
        .await;
        let config = Config {
            base_dir: temp.path().into(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        save_facts(
            &config.state_dir(),
            &SyncFacts {
                pending_confirmed: Some(7),
                last_error_class: Some(ErrorType::Transient),
                ..Default::default()
            },
        )
        .unwrap();
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let service = SyncService::start(
            config.clone(),
            client,
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        service.trigger();
        service.shutdown(Duration::from_secs(1)).await.unwrap();
        assert_eq!(upload_hits(&server), 1);
        let upload = server
            .requests()
            .into_iter()
            .find(|request| request.uri == "/app/devices/ingest")
            .expect("final segment upload");
        assert!(String::from_utf8_lossy(&upload.body).contains("final screen"));
        let facts = load_facts(&config.state_dir());
        assert_eq!(facts.pending_confirmed, Some(0));
        assert_eq!(facts.last_error_class, None);
    }

    #[test]
    fn metadata_freshness_requires_current_association_and_dial() {
        let facts = crate::private_link::LinkFacts::default();
        let old = facts.association_epoch();
        facts.begin_owner_generation();
        facts.publish_with_generation(crate::private_link::LinkFact::CarrierProven, 2);
        let current = facts.association_epoch();
        facts.note_metadata_saved(old, 2);
        assert!(!facts.snapshot().journal_version_observed);
        facts.note_metadata_saved(current, 1);
        assert!(!facts.snapshot().journal_version_observed);
        facts.note_metadata_saved(current, 2);
        assert!(facts.snapshot().journal_version_observed);
        facts.publish_with_generation(crate::private_link::LinkFact::TerminalRevocation, 2);
        facts.note_metadata_saved(current, 2);
        assert!(!facts.snapshot().journal_version_observed);
        facts.owner_lost();
        facts.note_metadata_saved(current, 2);
        assert!(!facts.snapshot().journal_version_observed);
    }

    #[tokio::test]
    async fn sync_service_records_paired_journal_version_on_carrier_proven() {
        let temp = tempfile::tempdir().unwrap();
        let server = LinkedMockServer::new(vec![
            (200, json!({"version": {"current": "1.4.0"}})),
            (
                200,
                json!({
                    "protocol_version": 1,
                    "revision": 0,
                    "display_label": "desktop",
                    "reported": null,
                    "owner_label": null,
                    "updated_at": null,
                    "journal": {
                        "version": "1.4.0",
                        "name": null
                    }
                }),
            ),
            (
                200,
                json!({
                    "protocol_version": 2,
                    "status": "not_configured"
                }),
            ),
        ])
        .await;
        let config = Config {
            base_dir: temp.path().into(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        fs::create_dir_all(&config.config_dir).unwrap();
        let credential = server.credential();
        crate::private_link::persist_credential(&config.config_dir, &credential).unwrap();
        let client = Arc::new(UploadClient::new(
            &config,
            server.capability(),
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        // Establish a real carrier before installing the metadata observer.
        assert!(server.capability().system_status().await.is_ok());
        let service = SyncService::start(
            config.clone(),
            Arc::clone(&client),
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        let link_facts = client.link_facts();

        // Allow detached task to complete
        let mut observed = None;
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(20)).await;
            let loaded = crate::sync_health::load_paired_journal_version(&config.state_dir());
            if let Some(loaded) = loaded
                && link_facts.snapshot().journal_version_observed
            {
                observed = Some(loaded);
                break;
            }
        }
        let loaded = observed.expect("journal version and in-memory fact should both publish");
        let identity_key = crate::private_link::journal_identity_key(&credential);
        assert_eq!(loaded.identity_key, identity_key);
        assert_eq!(loaded.version, "1.4.0");
        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    #[tokio::test]
    async fn capability_installed_after_carrier_proven_fetches_once() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().into(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        fs::create_dir_all(&config.config_dir).unwrap();
        let client = Arc::new(UploadClient::new(
            &config,
            None::<crate::private_link::PrivateLinkCapability>,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
        ));
        let server = LinkedMockServer::new_with_facts(
            client.link_facts(),
            vec![
                (200, json!({"version": {"current": "1.5.0"}})),
                (
                    200,
                    json!({
                        "protocol_version": 1,
                        "revision": 0,
                        "display_label": "desktop",
                        "reported": null,
                        "owner_label": null,
                        "updated_at": null,
                        "journal": {
                            "version": "1.5.0",
                            "name": null
                        }
                    }),
                ),
                (
                    200,
                    json!({
                        "protocol_version": 2,
                        "status": "not_configured"
                    }),
                ),
            ],
        )
        .await;
        let credential = server.credential();
        crate::private_link::persist_credential(&config.config_dir, &credential).unwrap();
        let service = SyncService::start(
            config.clone(),
            Arc::clone(&client),
            Arc::new(FixedClock {
                wall: 1_800_000_000.0,
                mono: 0.0,
            }),
        );
        let link_facts = client.link_facts();
        // CarrierProven fires BEFORE capability is installed
        assert!(server.capability().system_status().await.is_ok());
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(crate::sync_health::load_paired_journal_version(&config.state_dir()).is_none());
        assert!(!link_facts.snapshot().journal_version_observed);

        // Capability is installed later (e.g. session established) -> republish triggers exactly 1 fetch
        client.install_capability(server.capability());

        let mut observed = None;
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(20)).await;
            let loaded = crate::sync_health::load_paired_journal_version(&config.state_dir());
            if let Some(loaded) = loaded
                && link_facts.snapshot().journal_version_observed
            {
                observed = Some(loaded);
                break;
            }
        }
        let loaded = observed.expect("journal version and in-memory fact should both publish");
        let identity_key = crate::private_link::journal_identity_key(&credential);
        assert_eq!(loaded.identity_key, identity_key);
        assert_eq!(loaded.version, "1.5.0");

        // Duplicate event in generation 1 does not re-fetch
        link_facts.publish_with_generation(crate::private_link::LinkFact::ObserverRegistered, 1);
        tokio::time::sleep(Duration::from_millis(50)).await;
        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    #[tokio::test]
    async fn unknown_journal_sighting_persists_and_drives_overlay_surfaces() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let server = MockServer::new(Vec::new()).await;
        let clock: Arc<dyn Clock + Send + Sync> = Arc::new(FixedClock {
            wall: 1_800_000_000.0,
            mono: 100.0,
        });
        let client = Arc::new(crate::upload::linked_fixture_client_for_test(
            &config,
            &server.url,
            Arc::clone(&clock),
        ));
        let service = SyncService::start_with_epoch(
            config.clone(),
            Arc::clone(&client),
            Arc::clone(&clock),
            Some(ProcessEpoch::for_test(10)),
        );
        let link_facts = client.link_facts();

        let decode_hex = |s: &str| -> Vec<u8> {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect()
        };

        let spki_hex = "3059301306072a8648ce3d020106082a8648ce3d03010703420004471c3e758c4904285bba7e53118ed0f524adeb0757d25bd2f8e7b0d76dfa714cdd520f7aca8a8b917acc37f51de8f0c9bbe3ad858382e702dc25a12d09f7a858";
        let jid = spl_core::relay_window::jid_from_spki(&decode_hex(spki_hex)).unwrap();
        let spki_hex_paired = "3059301306072a8648ce3d020106082a8648ce3d030107034200047cf27b188d034f7e8a52380304b51ac3c08969e277f21b35a60b48fc4766997807775510db8ed040293d9ac69f7430dbba7dade63ce982299e04b79d227873d1";
        let paired_jid =
            spl_core::relay_window::jid_from_spki(&decode_hex(spki_hex_paired)).unwrap();

        link_facts.set_paired_jid(Some(paired_jid));
        link_facts.publish(crate::private_link::LinkFact::TransportUnavailable);
        link_facts.note_unknown_journals(vec![spl_transport::UnknownJournal {
            address: Some("192.168.1.100:5015".into()),
            jid: Some(jid),
        }]);

        let persisted: serde_json::Value = serde_json::from_slice(
            &fs::read(crate::sync_health::sync_health_path(&config.state_dir())).unwrap(),
        )
        .unwrap();
        assert_eq!(
            persisted["link"]["unknown_journals"][0]["address"],
            "192.168.1.100:5015"
        );

        let lock = crate::private_link::PrivateStateLock::acquire(&config.config_dir).unwrap();
        let facts = crate::sync_health::load_facts_with_liveness(
            &config.state_dir(),
            crate::private_link::PrivateStateLockLiveness::LiveOwner,
        );
        let health = crate::sync_health::derive_health(&facts, 1000.0, 600.0);
        assert_eq!(
            health.state,
            crate::sync_health::HealthState::TransportUnavailable
        );
        assert!(
            health
                .tooltip
                .contains("unknown journal seen at 192.168.1.100:5015")
        );
        assert!(health.cli.contains("192.168.1.100:5015:"));
        assert!(
            health
                .cli
                .contains("blue, purple · liquefy·smock  (claimed, not verified)")
        );
        assert!(health.cli.contains("pink, cyan · distrust·chokehold"));
        drop(lock);

        // Clears when unknown journals is cleared
        link_facts.note_unknown_journals(Vec::new());
        let facts_after = crate::sync_health::load_facts_with_liveness(
            &config.state_dir(),
            crate::private_link::PrivateStateLockLiveness::LiveOwner,
        );
        let health_after = crate::sync_health::derive_health(&facts_after, 1000.0, 600.0);
        assert!(!health_after.tooltip.contains("unknown journal"));
        assert!(!health_after.cli.contains("192.168.1.100:5015"));

        service.shutdown(Duration::from_secs(1)).await.unwrap();
    }

    // Confirmed sealed segment removed in same pass and next pass is connected
    #[tokio::test]
    async fn valid_receipt_removes_segment_and_next_pass_is_connected() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"video data");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status":"ok","segment":"120000_300"}))],
        )
        .await;
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        assert!(!segment.exists());

        // Next pass: no uploads, facts show connected / no error
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        assert!(
            !server
                .requests()
                .iter()
                .any(|r| r.uri.contains("segments/"))
        );
        let facts = worker.facts.lock().unwrap().clone();
        let health = crate::sync_health::derive_health(&facts, worker.clock.wall_seconds(), 600.0);
        assert_eq!(
            health.state,
            crate::sync_health::HealthState::Connected,
            "link snapshot: {:?}",
            facts.link
        );
        assert_eq!(facts.last_error_class, None);
        assert_eq!(facts.pending_confirmed, Some(0));
    }

    #[tokio::test]
    async fn the_waiting_count_falls_with_each_segment_and_only_a_recount_empties_it() {
        let temp = tempfile::tempdir().unwrap();
        let mut segments = Vec::new();
        let mut replies = Vec::new();
        for key in ["120000_300", "120500_300", "121000_300"] {
            segments.push(create_segment(&temp, key, b"video data"));
            replies.push((200, json!({"status":"ok","segment":key})));
        }
        let (_server, mut worker) = test_worker(&temp, replies).await;
        let waiting = |worker: &SyncWorker| worker.facts.lock().unwrap().pending_confirmed;
        worker.facts.lock().unwrap().pending_confirmed = Some(2);

        let mut pass = PassStatus::default();
        for (segment, left) in segments.iter().zip([1, 1]) {
            assert_eq!(
                pass.upload(&mut worker, "20260101", segment).await,
                UploadOutcome::Acked
            );
            assert_eq!(waiting(&worker), Some(left));
        }
        worker.sync_pass().await;
        assert_eq!(waiting(&worker), Some(0));

        worker.facts.lock().unwrap().pending_confirmed = None;
        worker.one_fewer_waiting();
        assert_eq!(waiting(&worker), None);
    }

    // Removal cleans bookkeeping and stray temporary files
    #[tokio::test]
    async fn removal_cleans_bookkeeping_and_temporary_files() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"video data");
        fs::write(segment.join(".metadata"), b"meta").unwrap();
        fs::write(segment.join(INGEST_RETRY_FILENAME), b"{}").unwrap();
        fs::write(segment.join(".server_key"), b"key").unwrap();
        fs::write(segment.join(".ingest_ack.json.4242.0.tmp"), b"tmp").unwrap();
        fs::write(segment.join(".ingest_retry.json.tmp.4242"), b"tmp").unwrap();

        let (_server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status":"ok","segment":"120000_300"}))],
        )
        .await;
        worker.sync_pass().await;
        assert!(!segment.exists());
    }

    #[test]
    fn bookkeeping_match_covers_only_our_temporary_files() {
        assert!(is_bookkeeping_file(".ingest_ack.json.4242.0.tmp"));
        assert!(is_bookkeeping_file(".ingest_retry.json.tmp.4242"));
        assert!(is_bookkeeping_file(INGEST_ACK_FILENAME));
        assert!(is_bookkeeping_file(INGEST_RETRY_FILENAME));
        assert!(is_bookkeeping_file(crate::recovery::CAPTURE_ZONE_FILENAME));
        assert!(!is_bookkeeping_file(".screen.webm.tmp123"));
        assert!(!is_bookkeeping_file(".notes.tmpl"));
        assert!(!is_bookkeeping_file("screen.webm.tmp"));
        assert!(!is_bookkeeping_file("screen.webm"));
    }

    static INGEST_FAULT_TEST_MUTEX: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    // Invalid descriptors leave segment on disk with retry file
    #[tokio::test]
    async fn invalid_descriptors_leave_segment_with_retry_file() {
        // Variation 1: wrong size
        {
            let temp = tempfile::tempdir().unwrap();
            let segment = create_segment(&temp, "120000_300", b"video data");
            let sha = sha256_file(&segment.join("screen.webm")).unwrap();
            let (_server, mut worker) = test_worker(
                &temp,
                vec![(
                    200,
                    json!({
                        "status": "ok",
                        "segment": "120000_300",
                        "file_descriptors": [{
                            "submitted": "screen.webm",
                            "written": "screen.webm",
                            "size": 99999, // wrong size
                            "sha256": sha,
                            "disposition": "written",
                        }]
                    }),
                )],
            )
            .await;
            worker.sync_pass().await;
            assert!(segment.exists());
            assert!(segment.join(INGEST_RETRY_FILENAME).exists());
            assert!(!segment.join(INGEST_ACK_FILENAME).exists());
        }

        // Variation 2: received_not_written
        {
            let temp = tempfile::tempdir().unwrap();
            let segment = create_segment(&temp, "120000_300", b"video data");
            let sha = sha256_file(&segment.join("screen.webm")).unwrap();
            let size = fs::metadata(segment.join("screen.webm")).unwrap().len();
            let (_server, mut worker) = test_worker(
                &temp,
                vec![(
                    200,
                    json!({
                        "status": "ok",
                        "segment": "120000_300",
                        "file_descriptors": [{
                            "submitted": "screen.webm",
                            "written": "screen.webm",
                            "size": size,
                            "sha256": sha,
                            "disposition": "received_not_written",
                        }]
                    }),
                )],
            )
            .await;
            worker.sync_pass().await;
            assert!(segment.exists());
            assert!(segment.join(INGEST_RETRY_FILENAME).exists());
            assert!(!segment.join(INGEST_ACK_FILENAME).exists());
        }

        // Variation 3: empty descriptors
        {
            let temp = tempfile::tempdir().unwrap();
            let segment = create_segment(&temp, "120000_300", b"video data");
            let (_server, mut worker) = test_worker(
                &temp,
                vec![(
                    200,
                    json!({
                        "status": "ok",
                        "segment": "120000_300",
                        "file_descriptors": [],
                    }),
                )],
            )
            .await;
            worker.sync_pass().await;
            assert!(segment.exists());
            assert!(segment.join(INGEST_RETRY_FILENAME).exists());
            assert!(!segment.join(INGEST_ACK_FILENAME).exists());
        }
    }

    // segment_removed removes segment and uploads older segment in same pass
    #[tokio::test]
    async fn segment_removed_removes_and_uploads_older_segment() {
        let temp = tempfile::tempdir().unwrap();
        let seg_older = create_segment(&temp, "110000_300", b"older data");
        let seg_newer = create_segment(&temp, "120000_300", b"newer data");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                500,
                json!({
                    "reason_code": "segment_removed",
                    "error": "Segment already removed"
                }),
            )],
        )
        .await;
        worker.sync_pass().await;
        assert!(!seg_newer.exists());
        assert!(!seg_older.exists());
        assert_eq!(upload_hits(&server), 2);
        let facts = worker.facts.lock().unwrap().clone();
        let health = crate::sync_health::derive_health(&facts, worker.clock.wall_seconds(), 600.0);
        assert_eq!(health.state, crate::sync_health::HealthState::Connected);
        assert_eq!(facts.last_error_class, None);
        assert_eq!(facts.pending_confirmed, Some(0));
    }

    #[tokio::test]
    async fn segment_removed_after_a_failed_pass_commits_as_connected() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"data");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                500,
                json!({
                    "reason_code": "segment_removed",
                    "error": "Segment already removed"
                }),
            )],
        )
        .await;
        // A previous pass ended on a transient journal error.
        worker.last_error_type = Some(ErrorType::Transient);
        worker.last_error_code = Some(503);
        {
            let mut facts = worker.facts.lock().unwrap();
            facts.last_error_class = Some(ErrorType::Transient);
            facts.last_error_code = Some(503);
        }

        worker.sync_pass().await;

        assert!(!segment.exists());
        assert_eq!(upload_hits(&server), 1);
        let facts = worker.facts.lock().unwrap().clone();
        let health = crate::sync_health::derive_health(&facts, worker.clock.wall_seconds(), 600.0);
        assert_eq!(health.state, crate::sync_health::HealthState::Connected);
        assert_eq!(facts.last_error_class, None);
        assert_eq!(facts.pending_confirmed, Some(0));
        assert_eq!(worker.last_error_type, None);
    }

    #[tokio::test]
    async fn segment_removed_code_on_other_statuses_keeps_segment() {
        for status in [409, 503] {
            let temp = tempfile::tempdir().unwrap();
            let segment = create_segment(&temp, "120000_300", b"data");
            let (server, mut worker) = test_worker(
                &temp,
                vec![(
                    status,
                    json!({
                        "reason_code": "segment_removed",
                        "error": "Segment already removed"
                    }),
                )],
            )
            .await;
            worker.sync_pass().await;
            assert_eq!(upload_hits(&server), 1, "status {status}");
            assert!(segment.join("screen.webm").exists(), "status {status}");
            assert!(
                segment.join(INGEST_RETRY_FILENAME).exists(),
                "status {status}"
            );
        }
    }

    #[tokio::test]
    async fn segment_removed_removal_failure_is_not_resent_for_an_hour() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"data");
        let removed = json!({
            "reason_code": "segment_removed",
            "error": "Segment already removed"
        });
        let (server, mut worker) = test_worker(&temp, vec![(500, removed.clone())]).await;
        fs::set_permissions(&segment, fs::Permissions::from_mode(0o555)).unwrap();

        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        assert!(segment.join("screen.webm").exists());

        // The next passes inside the hour do not send it again.
        worker.sync_pass().await;
        let start = worker.clock.wall_seconds();
        worker.clock = Arc::new(FixedClock {
            wall: start + 3500.0,
            mono: 200.0,
        });
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);

        // After the hour it is sent again, and a removal that now succeeds removes it.
        fs::set_permissions(&segment, fs::Permissions::from_mode(0o755)).unwrap();
        server.enqueue_response(500, removed.to_string());
        worker.clock = Arc::new(FixedClock {
            wall: start + 3601.0,
            mono: 300.0,
        });
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 2);
        assert!(!segment.exists());
    }

    #[tokio::test]
    async fn journal_write_failed_keeps_segment() {
        let temp = tempfile::tempdir().unwrap();
        let seg_newer = create_segment(&temp, "120000_300", b"newer data");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                500,
                json!({
                    "reason_code": "journal_write_failed",
                    "error": "Internal database write failed"
                }),
            )],
        )
        .await;
        worker.sync_pass().await;
        // journal_write_failed stops the pass; segment remains and retry file exists
        assert!(seg_newer.exists());
        assert!(seg_newer.join(INGEST_RETRY_FILENAME).exists());
        assert_eq!(upload_hits(&server), 1);
    }

    // Fresh worker removes all three ack variations locally with zero requests
    #[tokio::test]
    async fn fresh_worker_removes_all_three_ack_variations_locally() {
        let _fault_lock = INGEST_FAULT_TEST_MUTEX.lock().await;
        let temp = tempfile::tempdir().unwrap();
        let day = temp.path().join("captures/20260101/archon");
        fs::create_dir_all(&day).unwrap();

        // 1: all files present
        let seg1 = day.join("110000_300");
        fs::create_dir_all(&seg1).unwrap();
        fs::write(seg1.join("screen.webm"), b"video1").unwrap();
        fs::write(seg1.join("mic.flac"), b"audio1").unwrap();

        // 2: 1 of 2 files deleted
        let seg2 = day.join("120000_300");
        fs::create_dir_all(&seg2).unwrap();
        fs::write(seg2.join("mic.flac"), b"audio2").unwrap();

        // 3: 0 files remaining (empty dir)
        let seg3 = day.join("130000_300");
        fs::create_dir_all(&seg3).unwrap();

        let (server, mut worker) = test_worker(&temp, vec![]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let id = cur_id.unwrap_or_default();
        let pair = cur_pair.unwrap_or_default();

        let ack1 = IngestAck {
            day: "20260101".to_string(),
            stream: "archon".to_string(),
            local_key: "110000_300".to_string(),
            identity_key: id.clone(),
            pairing_id: pair.clone(),
            proof: "upload".to_string(),
            physical_stream: None,
            physical_segment: None,
            files: vec![
                IngestAckFile {
                    submitted: "screen.webm".to_owned(),
                    written: "screen.webm".to_owned(),
                    size: 6,
                    sha256: sha256_file(&seg1.join("screen.webm")).unwrap(),
                    disposition: "written".to_owned(),
                    stamp: file_stamp(&seg1.join("screen.webm")).unwrap(),
                },
                IngestAckFile {
                    submitted: "mic.flac".to_owned(),
                    written: "mic.flac".to_owned(),
                    size: 6,
                    sha256: sha256_file(&seg1.join("mic.flac")).unwrap(),
                    disposition: "written".to_owned(),
                    stamp: file_stamp(&seg1.join("mic.flac")).unwrap(),
                },
            ],
        };
        write_ack(&seg1, &ack1).unwrap();

        let ack2 = IngestAck {
            day: "20260101".to_string(),
            stream: "archon".to_string(),
            local_key: "120000_300".to_string(),
            identity_key: id.clone(),
            pairing_id: pair.clone(),
            proof: "upload".to_string(),
            physical_stream: None,
            physical_segment: None,
            files: vec![
                IngestAckFile {
                    submitted: "screen.webm".to_owned(),
                    written: "screen.webm".to_owned(),
                    size: 100,
                    sha256: "fake".into(),
                    disposition: "written".to_owned(),
                    stamp: IngestAckFileStamp {
                        dev: 0,
                        ino: 0,
                        size: 0,
                        mtime_ns: 0,
                    },
                },
                IngestAckFile {
                    submitted: "mic.flac".to_owned(),
                    written: "mic.flac".to_owned(),
                    size: 6,
                    sha256: sha256_file(&seg2.join("mic.flac")).unwrap(),
                    disposition: "written".to_owned(),
                    stamp: file_stamp(&seg2.join("mic.flac")).unwrap(),
                },
            ],
        };
        write_ack(&seg2, &ack2).unwrap();

        let ack3 = IngestAck {
            day: "20260101".to_string(),
            stream: "archon".to_string(),
            local_key: "130000_300".to_string(),
            identity_key: id.clone(),
            pairing_id: pair.clone(),
            proof: "upload".to_string(),
            physical_stream: None,
            physical_segment: None,
            files: vec![],
        };
        write_ack(&seg3, &ack3).unwrap();

        worker.sync_pass().await;

        assert!(!seg1.exists());
        assert!(!seg2.exists());
        assert!(!seg3.exists());
        assert!(server.requests().is_empty());
        assert_eq!(worker.facts.lock().unwrap().pending_confirmed, Some(0));
    }

    // Bookkeeping and empty dirs removed; unknown subdirectories kept
    #[tokio::test]
    async fn bookkeeping_and_empty_dirs_removed_unknown_subdir_kept() {
        let temp = tempfile::tempdir().unwrap();
        let day = temp.path().join("captures/20260101/archon");
        fs::create_dir_all(&day).unwrap();

        // 1. Acked segment with custom_subdir
        let seg1 = day.join("110000_300");
        fs::create_dir_all(&seg1).unwrap();
        fs::write(seg1.join("screen.webm"), b"data").unwrap();
        fs::write(seg1.join(".metadata"), b"meta").unwrap();
        fs::write(seg1.join(INGEST_RETRY_FILENAME), b"{}").unwrap();
        let custom_dir1 = seg1.join("custom_subdir");
        fs::create_dir_all(&custom_dir1).unwrap();
        fs::write(custom_dir1.join("note.txt"), b"keep me").unwrap();

        // 2. Sealed dir with only .server_key
        let seg2 = day.join("120000_300");
        fs::create_dir_all(&seg2).unwrap();
        fs::write(seg2.join(".server_key"), b"server key").unwrap();

        // 3. Sealed dir with only .ingest_retry.json
        let seg3 = day.join("130000_300");
        fs::create_dir_all(&seg3).unwrap();
        fs::write(seg3.join(INGEST_RETRY_FILENAME), b"{}").unwrap();

        // 4. Sealed empty dir
        let seg4 = day.join("140000_300");
        fs::create_dir_all(&seg4).unwrap();

        // 5. Sealed dir whose only entry is an unknown subdirectory
        let seg5 = day.join("150000_300");
        let custom_dir5 = seg5.join("other_subdir");
        fs::create_dir_all(&custom_dir5).unwrap();
        fs::write(custom_dir5.join("data.bin"), b"keep me too").unwrap();

        let (server, mut worker) = test_worker(&temp, vec![]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &seg1,
            "110000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&seg1, &ack).unwrap();

        worker.sync_pass().await;

        // seg1: Bookkeeping and media were cleaned, custom subdir and parent remain
        assert!(!seg1.join("screen.webm").exists());
        assert!(!seg1.join(".metadata").exists());
        assert!(!seg1.join(INGEST_RETRY_FILENAME).exists());
        assert!(!seg1.join(INGEST_ACK_FILENAME).exists());
        assert!(custom_dir1.join("note.txt").exists());
        assert!(seg1.exists());

        // seg2, seg3, seg4 removed
        assert!(!seg2.exists());
        assert!(!seg3.exists());
        assert!(!seg4.exists());

        // seg5 preserved because of unknown subdir
        assert!(seg5.exists());
        assert!(custom_dir5.join("data.bin").exists());

        assert_eq!(upload_hits(&server), 0);
        assert_eq!(worker.facts.lock().unwrap().pending_confirmed, Some(0));
    }

    // Ack write fault bounds retry and succeeds after cooldown
    #[tokio::test]
    async fn ack_write_fault_bounds_retry_and_succeeds_after_cooldown() {
        let _fault_lock = INGEST_FAULT_TEST_MUTEX.lock().await;
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"video data");
        let (server, mut worker1) = test_worker(&temp, vec![]).await;

        *INGEST_ACK_WRITE_FAULT_DIR.lock().unwrap() = Some(segment.clone());
        worker1.sync_pass().await;
        *INGEST_ACK_WRITE_FAULT_DIR.lock().unwrap() = None;

        // Ack write failed, retry file written with ~3600s backoff
        assert!(segment.exists());
        let retry_bytes = fs::read(segment.join(INGEST_RETRY_FILENAME)).unwrap();
        let retry: IngestRetry = serde_json::from_slice(&retry_bytes).unwrap();
        assert!(
            retry.next_attempt_after >= worker1.clock.wall_seconds() + 3500.0,
            "retry backoff should be around 3600s: {}",
            retry.next_attempt_after - worker1.clock.wall_seconds()
        );

        // Build second worker on same config and client clock with empty retry_floors map
        let (_, mut worker2) = test_worker(&temp, vec![]).await;
        worker2.clock = Arc::clone(&worker1.clock);
        worker2.client = Arc::clone(&worker1.client);

        // First pass on fresh worker skips upload because next_attempt_after is in future
        worker2.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);

        // Advance clock past cooldown
        let new_clock: Arc<dyn Clock + Send + Sync> = Arc::new(FixedClock {
            wall: retry.next_attempt_after + 10.0,
            mono: 10000.0,
        });
        worker2.clock = new_clock;

        // Second pass succeeds and removes segment
        worker2.sync_pass().await;
        assert_eq!(upload_hits(&server), 2);
        assert!(!segment.exists());
    }

    // Auth stops pass after removing acked segment
    #[tokio::test]
    async fn auth_stops_pass_after_removing_acked_segment() {
        let temp = tempfile::tempdir().unwrap();
        let seg1 = create_segment(&temp, "110000_300", b"acked");
        let seg2 = create_segment(&temp, "120000_300", b"pending");

        let (server, mut worker) =
            test_worker(&temp, vec![(401, json!({"error": "unauthorized"}))]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &seg1,
            "110000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&seg1, &ack).unwrap();

        worker.sync_pass().await;

        // seg1 was removed locally before seg2 upload attempt
        assert!(!seg1.exists());
        // seg2 failed with 401 and remains
        assert!(seg2.exists());
        assert_eq!(upload_hits(&server), 1);
        assert_eq!(worker.last_error_type, Some(ErrorType::Auth));
    }

    #[tokio::test]
    async fn conflict_stops_pass_after_removing_acked_segment() {
        let temp = tempfile::tempdir().unwrap();
        let seg1 = create_segment(&temp, "110000_300", b"acked");
        let seg2 = create_segment(&temp, "120000_300", b"pending");

        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                409,
                json!({
                    "reason_code": "foreign_stream_binding",
                    "error": "foreign stream"
                }),
            )],
        )
        .await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &seg1,
            "110000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&seg1, &ack).unwrap();

        worker.sync_pass().await;

        // seg1 was removed locally before seg2 upload attempt
        assert!(!seg1.exists());
        // seg2 failed with 409 and remains
        assert!(seg2.exists());
        assert_eq!(upload_hits(&server), 1);
        assert_eq!(worker.last_error_type, Some(ErrorType::Transient));
        assert_eq!(worker.last_error_code, Some(409));
    }

    #[tokio::test]
    async fn local_finish_runs_with_breaker_open_or_revoked_and_not_when_unpaired() {
        // 1. Breaker open + probe 500: still runs finish_confirmed_locally
        {
            let temp = tempfile::tempdir().unwrap();
            let seg_acked = create_segment(&temp, "110000_300", b"acked data");
            let _seg_unacked = create_segment(&temp, "120000_300", b"unacked data");
            let (server, mut worker) =
                test_worker(&temp, vec![(500, json!({"error": "server error"}))]).await;
            let (cur_id, cur_pair) = worker.current_identity_and_pairing();
            let ack = create_test_ack(
                &seg_acked,
                "110000_300",
                &cur_id.unwrap_or_default(),
                &cur_pair.unwrap_or_default(),
            );
            write_ack(&seg_acked, &ack).unwrap();

            // Breaker open with its cooldown already elapsed, so the probe runs.
            worker.circuit_open = true;
            worker.circuit_open_since = 0.0;
            worker.circuit_cooldown = 10.0;

            let notify = Arc::clone(&worker.notify);
            let running = Arc::clone(&worker.running);
            let task = tokio::spawn(async move {
                worker.run().await;
                worker
            });
            notify.notify_one();
            tokio::time::timeout(Duration::from_secs(5), async {
                while seg_acked.exists() {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap();
            running.store(false, Ordering::Release);
            notify.notify_one();
            let worker = task.await.unwrap();

            // The probe ran and failed: the breaker stays open with a longer cooldown.
            assert!(worker.circuit_open);
            assert_eq!(worker.circuit_cooldown, 10.0 * CIRCUIT_COOLDOWN_FACTOR);
            assert_eq!(worker.circuit_open_since, worker.clock.monotonic_seconds());
            assert_eq!(worker.facts.lock().unwrap().last_error_code, Some(500));
            // seg_acked is removed even though the pass was skipped
            assert!(!seg_acked.exists());
            assert_eq!(upload_hits(&server), 0);
        }

        // 2. capability_less_client_for_test: skips finish_confirmed_locally and pass
        {
            let temp = tempfile::tempdir().unwrap();
            let seg_acked = create_segment(&temp, "110000_300", b"acked data");
            let (_server, mut worker) = test_worker(&temp, vec![]).await;
            let (cur_id, cur_pair) = worker.current_identity_and_pairing();
            let ack = create_test_ack(
                &seg_acked,
                "110000_300",
                &cur_id.unwrap_or_default(),
                &cur_pair.unwrap_or_default(),
            );
            write_ack(&seg_acked, &ack).unwrap();

            let config = worker.config.clone();
            worker.client = Arc::new(crate::upload::capability_less_client_for_test(
                &config,
                Arc::new(FixedClock {
                    wall: 0.0,
                    mono: 0.0,
                }),
            ));
            let notify = Arc::clone(&worker.notify);
            let running = Arc::clone(&worker.running);
            let task = tokio::spawn(async move { worker.run().await });
            notify.notify_one();
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            running.store(false, Ordering::Release);
            notify.notify_one();
            task.await.unwrap();

            // seg_acked is NOT removed because capability is missing
            assert!(seg_acked.exists());
        }

        // 3. revoke_for_test: runs finish_confirmed_locally before exiting
        {
            let temp = tempfile::tempdir().unwrap();
            let seg_acked = create_segment(&temp, "110000_300", b"acked data");
            let (_server, mut worker) = test_worker(&temp, vec![]).await;
            let (cur_id, cur_pair) = worker.current_identity_and_pairing();
            let ack = create_test_ack(
                &seg_acked,
                "110000_300",
                &cur_id.unwrap_or_default(),
                &cur_pair.unwrap_or_default(),
            );
            write_ack(&seg_acked, &ack).unwrap();

            worker.client.revoke_for_test();
            let notify = Arc::clone(&worker.notify);
            let running = Arc::clone(&worker.running);
            let task = tokio::spawn(async move { worker.run().await });
            notify.notify_one();
            for _ in 0..20 {
                tokio::task::yield_now().await;
            }
            running.store(false, Ordering::Release);
            notify.notify_one();
            task.await.unwrap();

            // seg_acked is removed before worker loop handles revocation
            assert!(!seg_acked.exists());
        }
    }

    // Unwritable segment logs cleanup failed and retries
    #[tokio::test]
    async fn unwritable_segment_logs_cleanup_failed_and_retries() {
        use std::os::unix::fs::PermissionsExt;

        #[derive(Clone)]
        struct Buffer(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Buffer {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"data");
        fs::write(segment.join("mic.flac"), b"audio").unwrap();

        let (server, mut worker) = test_worker(&temp, vec![]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let id = cur_id.unwrap_or_default();
        let pair = cur_pair.unwrap_or_default();
        let ack = IngestAck {
            day: "20260101".to_string(),
            stream: "archon".to_string(),
            local_key: "120000_300".to_string(),
            identity_key: id,
            pairing_id: pair,
            proof: "upload".to_string(),
            physical_stream: None,
            physical_segment: None,
            files: vec![
                IngestAckFile {
                    submitted: "screen.webm".to_owned(),
                    written: "screen.webm".to_owned(),
                    size: 4,
                    sha256: sha256_file(&segment.join("screen.webm")).unwrap(),
                    disposition: "written".to_owned(),
                    stamp: file_stamp(&segment.join("screen.webm")).unwrap(),
                },
                IngestAckFile {
                    submitted: "mic.flac".to_owned(),
                    written: "mic.flac".to_owned(),
                    size: 5,
                    sha256: sha256_file(&segment.join("mic.flac")).unwrap(),
                    disposition: "written".to_owned(),
                    stamp: file_stamp(&segment.join("mic.flac")).unwrap(),
                },
            ],
        };
        write_ack(&segment, &ack).unwrap();

        // Delete 1 file from disk
        fs::remove_file(segment.join("mic.flac")).unwrap();

        // Make segment directory read-only so deletion inside fails
        fs::set_permissions(&segment, fs::Permissions::from_mode(0o555)).unwrap();

        let output = Arc::new(Mutex::new(Vec::new()));
        let make_subscriber = || {
            let writer = Buffer(Arc::clone(&output));
            tracing_subscriber::fmt()
                .without_time()
                .with_ansi(false)
                .with_writer(move || writer.clone())
                .finish()
        };

        async { worker.sync_pass().await }
            .with_subscriber(make_subscriber())
            .await;

        assert_eq!(upload_hits(&server), 0);
        assert_eq!(worker.facts.lock().unwrap().pending_confirmed, Some(0));
        assert!(segment.exists());
        assert!(segment.join(INGEST_ACK_FILENAME).exists());
        let log_out1 = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert_eq!(log_out1.matches("Cleanup failed").count(), 1);

        // Second sync_pass logs a second "Cleanup failed"
        async { worker.sync_pass().await }
            .with_subscriber(make_subscriber())
            .await;

        assert!(segment.exists());
        let log_out2 = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert_eq!(log_out2.matches("Cleanup failed").count(), 2);

        // Restore permissions so tempdir can be dropped
        fs::set_permissions(&segment, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[tokio::test]
    async fn failing_local_removal_logs_once_per_run_iteration() {
        use std::os::unix::fs::PermissionsExt;

        #[derive(Clone)]
        struct Buffer(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Buffer {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"data");
        let (server, worker) = test_worker(&temp, vec![]).await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let ack = create_test_ack(
            &segment,
            "120000_300",
            &cur_id.unwrap_or_default(),
            &cur_pair.unwrap_or_default(),
        );
        write_ack(&segment, &ack).unwrap();
        fs::set_permissions(&segment, fs::Permissions::from_mode(0o555)).unwrap();

        let output = Arc::new(Mutex::new(Vec::new()));
        let writer = Buffer(Arc::clone(&output));
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let count = || {
            String::from_utf8(output.lock().unwrap().clone())
                .unwrap()
                .matches("Cleanup failed")
                .count()
        };
        let notify = Arc::clone(&worker.notify);
        let running = Arc::clone(&worker.running);
        let facts = Arc::clone(&worker.facts);
        let mut worker = worker;
        let task = tokio::spawn(async move { worker.run().await }.with_subscriber(subscriber));

        for iteration in 1..=2 {
            // Wait for each pass to commit before the next trigger, so every
            // trigger is its own loop iteration.
            facts.lock().unwrap().last_successful_sync = None;
            notify.notify_one();
            tokio::time::timeout(Duration::from_secs(5), async {
                while facts.lock().unwrap().last_successful_sync.is_none() {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap();
            assert_eq!(count(), iteration);
        }
        running.store(false, Ordering::Release);
        notify.notify_one();
        task.await.unwrap();

        assert_eq!(count(), 2);
        assert_eq!(upload_hits(&server), 0);
        assert!(segment.exists());
        fs::set_permissions(&segment, fs::Permissions::from_mode(0o755)).unwrap();
    }

    // Incomplete and failed segments with metadata survive without upload
    #[tokio::test]
    async fn incomplete_and_failed_with_metadata_survive_without_upload() {
        let temp = tempfile::tempdir().unwrap();
        let day = temp.path().join("captures/20260101/archon");
        fs::create_dir_all(&day).unwrap();

        // Incomplete segment (active / not sealed) with only .metadata
        let seg_incomplete = day.join("120000.incomplete");
        fs::create_dir_all(&seg_incomplete).unwrap();
        fs::write(seg_incomplete.join(".metadata"), b"meta").unwrap();

        // Failed segment with only .metadata
        let seg_failed = day.join("120000_300.failed");
        fs::create_dir_all(&seg_failed).unwrap();
        fs::write(seg_failed.join(".metadata"), b"meta").unwrap();

        let (server, mut worker) = test_worker(&temp, vec![]).await;
        worker.sync_pass().await;

        assert!(seg_incomplete.exists());
        assert!(seg_failed.exists());
        assert_eq!(upload_hits(&server), 0);
    }

    // Removes old retention formats and tolerates null retry
    #[tokio::test]
    async fn removes_old_retention_formats_and_tolerates_null_retry() {
        let temp = tempfile::tempdir().unwrap();
        let day = temp.path().join("captures/20260101/archon");
        fs::create_dir_all(&day).unwrap();

        let (server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status": "ok", "segment": "140000_300"}))],
        )
        .await;
        let (cur_id, cur_pair) = worker.current_identity_and_pairing();
        let id = cur_id.unwrap_or_default();
        let pair = cur_pair.unwrap_or_default();

        // 1. Normal ack (upload / written)
        let seg1 = day.join("110000_300");
        fs::create_dir_all(&seg1).unwrap();
        fs::write(seg1.join("screen.webm"), b"video1").unwrap();
        let ack1 = IngestAck {
            day: "20260101".to_string(),
            stream: "archon".to_string(),
            local_key: "110000_300".to_string(),
            identity_key: id.clone(),
            pairing_id: pair.clone(),
            proof: "upload".to_string(),
            physical_stream: None,
            physical_segment: None,
            files: vec![IngestAckFile {
                submitted: "screen.webm".to_owned(),
                written: "screen.webm".to_owned(),
                size: 6,
                sha256: sha256_file(&seg1.join("screen.webm")).unwrap(),
                disposition: "written".to_owned(),
                stamp: file_stamp(&seg1.join("screen.webm")).unwrap(),
            }],
        };
        write_ack(&seg1, &ack1).unwrap();

        // 2. Old proof format: listing with disposition "present"
        let seg2 = day.join("120000_300");
        fs::create_dir_all(&seg2).unwrap();
        fs::write(seg2.join("screen.webm"), b"video2").unwrap();
        let ack2 = IngestAck {
            day: "20260101".to_string(),
            stream: "archon".to_string(),
            local_key: "120000_300".to_string(),
            identity_key: id.clone(),
            pairing_id: pair.clone(),
            proof: "listing".to_string(),
            physical_stream: None,
            physical_segment: None,
            files: vec![IngestAckFile {
                submitted: "screen.webm".to_owned(),
                written: "screen.webm".to_owned(),
                size: 6,
                sha256: sha256_file(&seg2.join("screen.webm")).unwrap(),
                disposition: "present".to_owned(),
                stamp: file_stamp(&seg2.join("screen.webm")).unwrap(),
            }],
        };
        write_ack(&seg2, &ack2).unwrap();

        // 3. Ack with sibling retry containing old retention fields + numeric next_attempt_after
        let seg3 = day.join("130000_300");
        fs::create_dir_all(&seg3).unwrap();
        fs::write(seg3.join("screen.webm"), b"video3").unwrap();
        let ack3 = IngestAck {
            day: "20260101".to_string(),
            stream: "archon".to_string(),
            local_key: "130000_300".to_string(),
            identity_key: id.clone(),
            pairing_id: pair.clone(),
            proof: "upload".to_string(),
            physical_stream: None,
            physical_segment: None,
            files: vec![IngestAckFile {
                submitted: "screen.webm".to_owned(),
                written: "screen.webm".to_owned(),
                size: 6,
                sha256: sha256_file(&seg3.join("screen.webm")).unwrap(),
                disposition: "written".to_owned(),
                stamp: file_stamp(&seg3.join("screen.webm")).unwrap(),
            }],
        };
        write_ack(&seg3, &ack3).unwrap();
        fs::write(
            seg3.join(INGEST_RETRY_FILENAME),
            br#"{"retention_unproven":true,"retention_next_unix":1700000000,"terminal":true,"next_attempt_after":1700000000.0,"retry_version":1}"#,
        )
        .unwrap();

        // 4. Media payload, NO ack, retry file with next_attempt_after: null
        let seg4 = day.join("140000_300");
        fs::create_dir_all(&seg4).unwrap();
        fs::write(seg4.join("screen.webm"), b"video4").unwrap();
        fs::write(
            seg4.join(INGEST_RETRY_FILENAME),
            br#"{"next_attempt_after":null,"retry_version":1}"#,
        )
        .unwrap();

        worker.sync_pass().await;

        assert!(!seg1.exists());
        assert!(!seg2.exists());
        assert!(!seg3.exists());
        assert!(!seg4.exists());
        assert_eq!(upload_hits(&server), 1);
        assert!(
            !server
                .requests()
                .iter()
                .any(|r| r.uri.contains("segments/"))
        );
    }

    // Sparse local 413 records bounded retry and uploads older segment; journal 413 stops walk
    #[tokio::test]
    async fn sparse_local_413_records_bounded_retry_and_uploads_older_segment() {
        let temp = tempfile::tempdir().unwrap();
        let seg_older = create_segment(&temp, "110000_300", b"older data");
        let seg_newer = create_segment(&temp, "120000_300", b"newer data");

        // Make newer segment exceed MAX_PART_BODY_BYTES (250MB) via sparse set_len
        let file = fs::OpenOptions::new()
            .write(true)
            .open(seg_newer.join("screen.webm"))
            .unwrap();
        file.set_len(251 * 1024 * 1024).unwrap();

        let (server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status": "ok", "segment": "110000_300"}))],
        )
        .await;

        worker.sync_pass().await;

        // seg_newer recorded local 413 retry and stayed
        assert!(seg_newer.exists());
        assert!(seg_newer.join(INGEST_RETRY_FILENAME).exists());
        let retry_bytes = fs::read(seg_newer.join(INGEST_RETRY_FILENAME)).unwrap();
        let retry: IngestRetry = serde_json::from_slice(&retry_bytes).unwrap();
        assert_eq!(retry.status_code, Some(413));

        // Walk continued to seg_older, which uploaded and was removed
        assert!(!seg_older.exists());
        assert_eq!(upload_hits(&server), 1);
    }

    #[tokio::test]
    async fn journal_413_stops_walk() {
        let temp = tempfile::tempdir().unwrap();
        let seg_older = create_segment(&temp, "110000_300", b"older data");
        let seg_newer = create_segment(&temp, "120000_300", b"newer data");
        let older_file = seg_older.join("screen.webm");
        let older_sha = sha256_file(&older_file).unwrap();

        let (server, mut worker) = test_worker(
            &temp,
            vec![
                (413, json!({"reason_code": "file_too_large"})),
                (
                    200,
                    json!({
                        "status": "ok",
                        "segment": "110000_300",
                        "file_descriptors": [{
                            "submitted": "screen.webm",
                            "written": "screen.webm",
                            "size": 10,
                            "sha256": older_sha,
                            "disposition": "written"
                        }]
                    }),
                ),
            ],
        )
        .await;

        worker.sync_pass().await;

        // Server 413 records a bounded refusal on seg_newer and continues walking to seg_older.
        assert!(seg_newer.exists());
        assert!(!seg_older.exists());
        assert_eq!(upload_hits(&server), 2);
        let retry = read_retry(&seg_newer).expect("refused retry marker");
        assert!(retry.refused);
        assert_eq!(retry.status_code, Some(413));
        assert_eq!(worker.last_error_type, Some(ErrorType::Client));
        assert_eq!(worker.last_error_code, Some(413));
        let facts = worker.facts.lock().unwrap().clone();
        assert_eq!(facts.pending_confirmed, Some(0));
        assert!(facts.last_successful_contact.is_some());
    }

    // Aged failed segment survives and doctor / unacked accounting ignores it
    #[tokio::test]
    async fn aged_failed_segment_survives_and_formats_quarantine_line() {
        use std::fs::FileTimes;

        let temp = tempfile::tempdir().unwrap();
        let day = temp.path().join("captures/20260101/archon");
        fs::create_dir_all(&day).unwrap();
        let seg_failed = day.join("120000_300.failed");
        fs::create_dir_all(&seg_failed).unwrap();
        fs::write(seg_failed.join("screen.webm"), b"quarantine video").unwrap();
        std::fs::File::open(&seg_failed)
            .unwrap()
            .set_times(
                FileTimes::new()
                    .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs_f64(1.0)),
            )
            .unwrap();

        let (_server, mut worker) = test_worker(&temp, vec![]).await;
        worker.sync_pass().await;

        assert!(seg_failed.exists());
        let stats = crate::capture_stats::compute_quarantine_stats(
            &temp.path().join("captures"),
            worker.clock.wall_seconds(),
        );
        let line = crate::capture_stats::format_quarantine_line(&stats);
        assert!(line.is_some());
        assert!(line.unwrap().contains("Held:"));
        let captures = count_unacked_segments(&temp.path().join("captures"), None, None);
        assert_eq!(captures, 0);
    }

    // Direct-to-listing cutover variations
    #[tokio::test]
    async fn listing_cutover_variations() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().unwrap();
        let seg_proven = create_segment(&temp, "110000_300", b"proven cutover");
        let seg_unproven = create_segment(&temp, "120000_300", b"unproven cutover");
        let seg_unstatable = create_segment(&temp, "130000_300", b"unstatable cutover");

        let sha_proven = sha256_file(&seg_proven.join("screen.webm")).unwrap();
        let size_proven = fs::metadata(seg_proven.join("screen.webm")).unwrap().len();

        let remote = custody_for_day(
            "20260101",
            vec![
                json!({
                    "key": "110000_300",
                    "observed": true,
                    "files": [{
                        "name": "screen.webm",
                        "size": size_proven,
                        "status": "present",
                        "sha256": sha_proven,
                    }],
                }),
                json!({
                    "key": "120000_300",
                    "observed": false,
                    "files": [],
                }),
            ],
        );

        let (server, mut worker) = test_worker(
            &temp,
            vec![
                (200, remote),
                (200, json!({"status": "ok", "segment": "120000_300"})),
            ],
        )
        .await;

        fs::write(
            worker.config.state_dir().join(INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[\"20260101/archon/110000_300\",\"20260101/archon/120000_300\",\"20260101/archon/130000_300\"]}\n",
        )
        .unwrap();

        // Make unstatable segment file unreadable
        fs::set_permissions(
            seg_unstatable.join("screen.webm"),
            fs::Permissions::from_mode(0o000),
        )
        .unwrap();

        worker.sync_pass().await;

        // seg_proven proven via remote listing -> removed
        assert!(!seg_proven.exists());
        // seg_unproven uploaded -> removed
        assert!(!seg_unproven.exists());
        // seg_unstatable kept safely
        assert!(seg_unstatable.exists());
        assert_eq!(upload_hits(&server), 1);

        // Restore permissions
        fs::set_permissions(
            seg_unstatable.join("screen.webm"),
            fs::Permissions::from_mode(0o644),
        )
        .unwrap();
    }

    // Config with retired retention key runs pass and removes confirmed segment
    #[tokio::test]
    async fn config_with_retired_retention_key_runs_pass_and_removes_confirmed() {
        let temp = tempfile::tempdir().unwrap();
        let config_dir = temp.path().join("config");
        fs::create_dir_all(&config_dir).unwrap();
        fs::write(
            config_dir.join("config.json"),
            br#"{"cache_retention_days": -1}"#,
        )
        .unwrap();

        let loaded = crate::config::load_config(crate::config::ConfigPaths {
            config_dir: Some(config_dir),
            base_dir: Some(temp.path().to_path_buf()),
        });
        let config = loaded.config;
        let segment = create_segment(&temp, "120000_300", b"data");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(200, json!({"status":"ok","segment":"120000_300"}))],
        )
        .await;
        worker.config = config.clone();

        worker.sync_pass().await;

        assert_eq!(upload_hits(&server), 1);
        assert!(!segment.exists());
        crate::config::save_config(&config).unwrap();
        let saved_str = fs::read_to_string(config.config_path()).unwrap();
        assert!(!saved_str.contains("cache_retention_days"));
    }

    #[tokio::test]
    async fn sync_uploads_stored_capture_zone_independent_of_live_offset() {
        use crate::segment::{civil_time_in_zoneinfo, local_offset_seconds};
        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        let live = local_offset_seconds(now_unix);
        let instant = if live == -25200 {
            1784138400_i64
        } else {
            1768503600_i64
        };
        let civil = civil_time_in_zoneinfo("America/Denver", instant).unwrap();
        assert_ne!(civil.utc_offset_seconds, live);

        let temp = tempfile::tempdir().unwrap();
        let seg_name = format!("{}_060", civil.hms);
        let segment_dir = temp
            .path()
            .join(format!("captures/{}/archon", civil.day))
            .join(&seg_name);
        fs::create_dir_all(&segment_dir).unwrap();
        fs::write(segment_dir.join("screen.webm"), b"video-content").unwrap();
        crate::recovery::write_capture_zone(
            &segment_dir,
            &crate::recovery::CaptureZone {
                tz: Some("America/Denver".into()),
                utc_offset_seconds: civil.utc_offset_seconds,
            },
        );

        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                200,
                json!({
                    "status": "ok",
                    "segment": &seg_name,
                    "file_descriptors": [{
                        "submitted": "screen.webm",
                        "written": "screen.webm",
                        "size": 13,
                        "sha256": sha256_file(&segment_dir.join("screen.webm")).unwrap(),
                        "disposition": "written",
                    }]
                }),
            )],
        )
        .await;

        let outcome = worker.upload_segment(&civil.day, &segment_dir).await;
        assert_eq!(outcome, UploadOutcome::Acked);

        let request = &server.requests()[0];
        let body = String::from_utf8_lossy(&request.body);
        for forbidden in ["stream", "observer", "host", "platform"] {
            assert!(!body.contains(&format!("\"{forbidden}\":")));
        }
        let expected_meta = format!(
            "\"meta\":{{\"tz\":\"America/Denver\",\"utc_offset_seconds\":{}}}",
            civil.utc_offset_seconds
        );
        assert!(
            body.contains(&expected_meta),
            "missing {expected_meta:?} in {body}"
        );
        assert!(body.contains(&format!("\"segment\":\"{seg_name}\"")));
    }

    fn terminal_segment(temp: &tempfile::TempDir, name: &str) -> PathBuf {
        let stream = temp.path().join("captures/20270115/_tmux");
        let segment = stream.join(name);
        fs::create_dir_all(&segment).unwrap();
        fs::write(
            segment.join("tmux_main_screen.jsonl"),
            b"{\"frame_id\":1}\n",
        )
        .unwrap();
        fs::write(
            stream.join(format!("{name}.zone.json")),
            br#"{"tz":"Asia/Kolkata","utc_offset_seconds":19800}"#,
        )
        .unwrap();
        segment
    }

    #[tokio::test]
    async fn a_terminal_segment_goes_in_as_the_tmux_source_with_its_zone() {
        let temp = tempfile::tempdir().unwrap();
        let segment = terminal_segment(&temp, "101500_300");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                200,
                json!({
                    "status": "ok",
                    "segment": "101500_300",
                    "file_descriptors": [{
                        "submitted": "tmux_main_screen.jsonl",
                        "written": "tmux_main_screen.jsonl",
                        "size": 15,
                        "sha256": sha256_file(&segment.join("tmux_main_screen.jsonl")).unwrap(),
                        "disposition": "written",
                    }]
                }),
            )],
        )
        .await;
        assert_eq!(
            worker.upload_segment("20270115", &segment).await,
            UploadOutcome::Acked
        );
        let request = &server.requests()[0];
        let body = String::from_utf8_lossy(&request.body);
        assert!(body.contains("\"source\":\"tmux\""), "{body}");
        assert!(
            body.contains("\"meta\":{\"tz\":\"Asia/Kolkata\",\"utc_offset_seconds\":19800}"),
            "{body}"
        );
        assert!(body.contains("{\"frame_id\":1}"), "{body}");
        for forbidden in ["stream", "observer", "host", "platform"] {
            assert!(!body.contains(&format!("\"{forbidden}\":")));
        }
    }

    #[test]
    fn a_confirmed_terminal_segment_leaves_with_its_zone_file() {
        let temp = tempfile::tempdir().unwrap();
        let segment = terminal_segment(&temp, "101500_300");
        remove_segment_removed(&segment).unwrap();
        assert!(!segment.exists());
        assert!(!segment.with_file_name("101500_300.zone.json").exists());
    }

    #[test]
    fn a_terminal_segment_is_not_deliverable_while_its_meta_remains() {
        let temp = tempfile::tempdir().unwrap();
        let segment = terminal_segment(&temp, "101500_300");
        let stream = segment.parent().unwrap().to_owned();
        fs::remove_file(stream.join("101500_300.zone.json")).unwrap();
        fs::write(stream.join("101500.incomplete.meta"), b"{}").unwrap();
        let captures = temp.path().join("captures");
        assert!(collect_segments(&captures).is_empty());
        fs::remove_file(stream.join("101500.incomplete.meta")).unwrap();
        assert_eq!(collect_segments(&captures)["20270115"], [segment]);
    }

    #[test]
    fn cleanup_keeps_todays_terminal_folder_only() {
        let temp = tempfile::tempdir().unwrap();
        let captures = temp.path().join("captures");
        fs::create_dir_all(captures.join("20270115/_tmux")).unwrap();
        fs::create_dir_all(captures.join("20270114/_tmux")).unwrap();
        cleanup_empty_capture_dirs(&captures, Some("20270115"));
        assert!(captures.join("20270115/_tmux").is_dir());
        assert!(!captures.join("20270114").exists());
        cleanup_empty_capture_dirs(&captures, None);
        assert!(!captures.join("20270115").exists());
    }

    /// One real chain: the supervisor runs the engine over a fake tmux, the engine
    /// finishes a segment, and sync delivers it.
    #[cfg(feature = "full-tests")]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_segment_the_engine_finished_reaches_the_journal_as_tmux() {
        use crate::terminal::fake_tmux as support;
        use crate::terminal::supervisor::{SupervisorConfig, TerminalSupervisor};
        use std::os::unix::fs::PermissionsExt;
        use std::sync::atomic::Ordering;

        let temp = tempfile::tempdir().unwrap();
        let captures = temp.path().join("captures");
        fs::create_dir_all(&captures).unwrap();
        let bin = temp.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("tmux"), b"#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(bin.join("tmux"), fs::Permissions::from_mode(0o755)).unwrap();
        let fake = support::FakeTmux::with_server(&[
            ("status-left", "OWNER"),
            ("status-left-length", "10"),
        ]);
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let wake_count = Arc::clone(&wakes);
        let (_sender, activity) = tokio::sync::watch::channel(crate::terminal::SyncActivity::Idle);
        let mut config = SupervisorConfig::new(
            captures.clone(),
            temp.path().join("state"),
            Arc::new(Default::default),
            Arc::new(move |_| {
                wake_count.fetch_add(1, Ordering::SeqCst);
            }),
            activity,
        );
        config.enabled = true;
        config.path_env = Some(bin.clone().into_os_string());
        config.settings.capture.capture_interval = 1;
        let runner = fake.clone();
        config.dependencies = Some(Arc::new(move || solstone_terminal::EngineDependencies {
            runner: Arc::new(runner.clone()),
            clock: Arc::new(solstone_terminal::clock::SystemClock::utc()),
            zone_source: Box::new(support::UtcZoneSource),
            lookup: None,
        }));
        let supervisor = TerminalSupervisor::spawn(config).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while fake.polls() < 3 {
            assert!(
                std::time::Instant::now() < deadline,
                "the engine never polled"
            );
            fake.change_content();
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        tokio::task::spawn_blocking(move || supervisor.shutdown())
            .await
            .unwrap();
        assert!(
            wakes.load(Ordering::SeqCst) >= 1,
            "a finished segment wakes sync"
        );

        let by_day = collect_segments(&captures);
        assert_eq!(by_day.len(), 1, "{by_day:?}");
        let (day, segments) = by_day.into_iter().next().unwrap();
        assert_eq!(segments.len(), 1);
        let segment = segments.into_iter().next().unwrap();
        let name = segment.file_name().unwrap().to_string_lossy().into_owned();
        let mut files: Vec<_> = fs::read_dir(&segment)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();
        assert!(!files.is_empty());
        let originals: Vec<Vec<u8>> = files.iter().map(|path| fs::read(path).unwrap()).collect();
        let zone = segment.with_file_name(format!("{name}.zone.json"));
        assert!(
            zone.exists(),
            "the engine wrote the zone beside the segment"
        );
        let descriptors: Vec<Value> = files
            .iter()
            .map(|path| {
                let file = path.file_name().unwrap().to_string_lossy().into_owned();
                json!({
                    "submitted": file.clone(),
                    "written": file,
                    "size": fs::metadata(path).unwrap().len(),
                    "sha256": sha256_file(path).unwrap(),
                    "disposition": "written",
                })
            })
            .collect();
        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                200,
                json!({"status": "ok", "segment": &name, "file_descriptors": descriptors}),
            )],
        )
        .await;
        assert_eq!(
            worker.upload_segment(&day, &segment).await,
            UploadOutcome::Acked
        );
        let request = &server.requests()[0];
        let body = String::from_utf8_lossy(&request.body);
        assert!(body.contains("\"source\":\"tmux\""), "{body}");
        assert!(body.contains("\"meta\":{"), "{body}");
        for (path, bytes) in files.iter().zip(&originals) {
            assert!(
                request
                    .body
                    .windows(bytes.len())
                    .any(|window| window == bytes.as_slice()),
                "{} went in unchanged",
                path.display()
            );
        }
        assert!(
            !segment.exists(),
            "the journal's receipt removes the segment"
        );
        assert!(!zone.exists(), "the zone file goes with its segment");
    }

    /// Keep one browser batch and finish its period into a capture segment.
    fn browser_period(temp: &tempfile::TempDir) -> PathBuf {
        let layout = crate::browser::custody::Layout::new(temp.path());
        let at = |minute| crate::local_time::wall_for_test(2026, 10, 2, 10, minute, 0);
        let mut custody = crate::browser::custody::Custody::open(layout, at(1)).unwrap();
        let batch = json!({
            "type": "batch",
            "destination_generation": "g1",
            "inst": "inst-a",
            "batch_id": "0123456789abcdef0123456789abcdef",
            "queued_at_ms": at(1).as_millisecond() - 1000,
            "records": [{"t": "segment_start", "ts": 1, "ctx": "c1", "inst": "inst-a",
                         "blocks": [{"id": "b1", "text": "browser marker"}]}],
        });
        assert!(matches!(
            custody.accept(&batch, at(1)).0,
            crate::browser::custody::Outcome::Accepted { .. }
        ));
        assert!(custody.tick(at(5)).is_some());
        let segment = temp.path().join("captures/20261002/_browser/100100_240");
        assert!(segment.join(crate::browser::PAGES_FILENAME).is_file());
        segment
    }

    fn persist_test_credential(temp: &tempfile::TempDir, server: &LinkedMockServer) {
        let config_dir = temp.path().join("config");
        fs::create_dir_all(&config_dir).unwrap();
        let credential = server.credential();
        crate::private_link::persist_credential(&config_dir, &credential).unwrap();
    }

    #[tokio::test]
    async fn a_browser_period_goes_into_the_journal_and_returns_to_idle() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = test_worker(&temp, Vec::new()).await;
        persist_test_credential(&temp, &server);
        let segment = browser_period(&temp);
        let custody = Arc::new(Mutex::new(
            crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(temp.path()),
                jiff::Timestamp::now(),
            )
            .unwrap(),
        ));
        let before = custody.lock().unwrap().facts(Some("g1"), false);
        assert_eq!(
            (before.capture, before.delivery),
            ("permitted", "kept_locally")
        );
        assert!(before.held_bytes > 0);
        worker.browser_custody = Some(Arc::clone(&custody));
        let pages = segment.join(crate::browser::PAGES_FILENAME);
        server.enqueue_response(
            200,
            json!({
                "status": "ok",
                "segment": "100100_240",
                "file_descriptors": [{
                    "submitted": "browser_pages.jsonl",
                    "written": "browser_pages.jsonl",
                    "size": fs::metadata(&pages).unwrap().len(),
                    "sha256": sha256_file(&pages).unwrap(),
                    "disposition": "written",
                }]
            })
            .to_string(),
        );
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        let request = server
            .requests()
            .into_iter()
            .find(|request| request.uri == "/app/devices/ingest")
            .unwrap();
        let body = String::from_utf8_lossy(&request.body);
        assert!(body.contains("\"source\":\"browser\""), "{body}");
        assert!(body.contains("\"segment\":\"100100_240\""), "{body}");
        assert!(body.contains("Content-Type: application/jsonl"), "{body}");
        assert!(!body.contains(crate::browser::custody::PERIOD_FILE));
        // Confirmed by the journal, so nothing of the period is left on this computer.
        assert!(!segment.exists());
        let after = custody.lock().unwrap().facts(Some("g1"), false);
        assert_eq!((after.capture, after.delivery), ("permitted", "idle"));
        assert_eq!(after.held_bytes, 0);

        // Replay evidence survives delivery without becoming pending journal text.
        let layout = crate::browser::custody::Layout::new(temp.path());
        assert!(fs::metadata(layout.evidence()).unwrap().len() > 0);
        assert_eq!(crate::browser::custody::held_bytes(&layout), 0);
        let recovered =
            crate::browser::custody::Custody::open(layout, jiff::Timestamp::now()).unwrap();
        let after_restart = recovered.facts(Some("g1"), false);
        assert_eq!(after_restart.delivery, "idle");
        assert_eq!(after_restart.held_bytes, 0);
    }

    #[tokio::test]
    async fn primary_capture_carries_no_source() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"video data");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                200,
                json!({
                    "status": "ok",
                    "segment": "120000_300",
                    "file_descriptors": [{
                        "submitted": "screen.webm",
                        "written": "screen.webm",
                        "size": 10,
                        "sha256": sha256_file(&segment.join("screen.webm")).unwrap(),
                        "disposition": "written",
                    }]
                }),
            )],
        )
        .await;
        worker.sync_pass().await;
        let body = String::from_utf8_lossy(&server.requests()[0].body).into_owned();
        assert!(!body.contains("\"source\""), "{body}");
    }

    #[tokio::test]
    async fn a_browser_period_from_another_pairing_remains_uploadable() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = test_worker(&temp, Vec::new()).await;
        let segment = browser_period(&temp);
        persist_test_credential(&temp, &server);
        worker.browser_custody = Some(Arc::new(Mutex::new(
            crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(temp.path()),
                jiff::Timestamp::now(),
            )
            .unwrap(),
        )));
        let pages = segment.join(crate::browser::PAGES_FILENAME);
        server.enqueue_response(
            200,
            json!({
                "status": "ok",
                "segment": "100100_240",
                "file_descriptors": [{
                    "submitted": "browser_pages.jsonl",
                    "written": "browser_pages.jsonl",
                    "size": fs::metadata(&pages).unwrap().len(),
                    "sha256": sha256_file(&pages).unwrap(),
                    "disposition": "written"
                }]
            })
            .to_string(),
        );
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        assert!(!segment.exists());
    }

    #[tokio::test]
    async fn browser_periods_wait_while_the_journal_is_unpaired() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = test_worker(&temp, Vec::new()).await;
        let segment = browser_period(&temp);
        worker.client = Arc::new(UploadClient::new(
            &worker.config,
            None::<crate::private_link::PrivateLinkCapability>,
            worker.clock.clone(),
        ));
        worker.browser_custody = Some(Arc::new(Mutex::new(
            crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(temp.path()),
                jiff::Timestamp::now(),
            )
            .unwrap(),
        )));
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 0);
        assert!(segment.exists());
    }

    #[tokio::test(start_paused = true)]
    async fn held_browser_period_moves_to_newly_confirmed_pairing_after_unpair() {
        let temp = tempfile::tempdir().unwrap();
        let config_root = temp.path().join("config");
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: config_root.clone(),
            stream: "desktop".to_owned(),
            ..Config::default()
        };
        config.ensure_dirs().unwrap();
        let peer_a = PrivateLinkPeer::start().await;
        let peer_b = PrivateLinkPeer::start().await;
        let credential_a = peer_a.credential();
        let pairing_a = crate::private_link::compute_pairing_id(&credential_a.client_cert_pem);
        crate::private_link::persist_credential(&config_root, &credential_a).unwrap();
        crate::journal_mark::write_pairing_answer(&config_root, &pairing_a).unwrap();

        let clock = Arc::new(MutableClock::new(0.0, 0.0));
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<crate::private_link::PrivateLinkCapability>,
            clock.clone(),
        ));
        let start = || {
            crate::run::TestSupervisor::start(
                &config,
                crate::private_link::PrivateStateLock::acquire(&config_root).unwrap(),
                &upload,
                true,
                None,
            )
        };
        let owner_a = start();
        owner_a.wait_for(|| upload.has_capability()).await;

        let segment = browser_period(&temp);
        let pages = segment.join(crate::browser::PAGES_FILENAME);
        let original_bytes = fs::read(&pages).unwrap();
        let period_path = segment.join(crate::browser::custody::PERIOD_FILE);
        let original_period: Value =
            serde_json::from_slice(&fs::read(&period_path).unwrap()).unwrap();
        let original_period_id = original_period["period_id"].as_str().unwrap().to_owned();

        owner_a.shutdown().await.unwrap();
        fs::remove_file(config_root.join(crate::private_link::CREDENTIALS_FILENAME)).unwrap();
        crate::journal_mark::write_pairing_answer(&config_root, "").unwrap();
        let unpaired = start();
        unpaired
            .wait_for(|| upload.link_facts().snapshot().pairing_required)
            .await;
        assert!(!upload.has_capability());

        let at = |minute| crate::local_time::wall_for_test(2026, 10, 2, 10, minute, 0);
        let custody = Arc::new(Mutex::new(
            crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(&config.base_dir),
                at(16),
            )
            .unwrap(),
        ));
        let recovered_period: Value =
            serde_json::from_slice(&fs::read(&period_path).unwrap()).unwrap();
        assert_eq!(recovered_period["period_id"], original_period_id);
        assert_eq!(fs::read(&pages).unwrap(), original_bytes);
        clock.set_wall(at(16).as_second() as f64);

        let control = SyncControl::test_new(
            Arc::new(Notify::new()),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(true)),
        );
        let mut worker = SyncWorker::new(
            config.clone(),
            Arc::clone(&upload),
            clock,
            control,
            Arc::new(Mutex::new(SyncFacts::default())),
            Arc::new(AtomicU8::new(0)),
            Some(Arc::clone(&custody)),
        );
        let no_capability_attempt = worker.upload_segment("20261002", &segment).await;
        assert_ne!(no_capability_attempt, UploadOutcome::Acked);
        assert!(peer_b.requests().is_empty());
        assert_eq!(fs::read(&pages).unwrap(), original_bytes);

        unpaired.shutdown().await.unwrap();
        let credential_b = peer_b.credential();
        let pairing_b = crate::private_link::compute_pairing_id(&credential_b.client_cert_pem);
        crate::private_link::persist_credential(&config_root, &credential_b).unwrap();
        crate::journal_mark::write_pairing_answer(&config_root, "rejected-mark").unwrap();
        let owner_b = start();
        owner_b
            .wait_for(|| upload.link_facts().snapshot().journal_mark_held)
            .await;
        assert!(!upload.has_capability());
        worker.refresh_association();
        assert!(worker.association_is_current());
        assert!(matches!(
            worker.upload_segment("20261002", &segment).await,
            UploadOutcome::Bounded | UploadOutcome::Stop
        ));
        assert!(peer_a.requests().is_empty());
        assert!(peer_b.requests().is_empty());
        assert_eq!(fs::read(&pages).unwrap(), original_bytes);

        crate::journal_mark::write_pairing_answer(&config_root, &pairing_b).unwrap();
        tokio::time::advance(crate::journal_mark::JOURNAL_MARK_RECHECK_INTERVAL).await;
        owner_b.wait_for(|| upload.has_capability()).await;
        assert!(crate::journal_mark::is_pairing_confirmed(
            &config_root,
            &pairing_b
        ));
        assert!(peer_b.requests().is_empty());
        assert_eq!(fs::read(&pages).unwrap(), original_bytes);
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&period_path).unwrap()).unwrap()["period_id"],
            original_period_id
        );

        peer_b.enqueue_response(
            200,
            json!({
                "status": "ok",
                "segment": segment.file_name().unwrap().to_string_lossy(),
                "file_descriptors": [{
                    "submitted": crate::browser::PAGES_FILENAME,
                    "written": crate::browser::PAGES_FILENAME,
                    "size": original_bytes.len(),
                    "sha256": sha256_file(&pages).unwrap(),
                    "disposition": "written"
                }]
            })
            .to_string(),
        );
        // The real pass refreshes the worker's association before delivering held material.
        worker.sync_pass().await;
        let ingest = peer_b
            .requests()
            .into_iter()
            .find(|request| request.method == "POST" && request.path == "/app/devices/ingest")
            .expect("pairing B receives the held browser period");
        assert!(
            ingest
                .body
                .windows(original_bytes.len())
                .any(|window| window == original_bytes)
        );
        assert!(String::from_utf8_lossy(&ingest.body).contains("\"source\":\"browser\""));
        assert!(!segment.exists());
        assert!(
            !peer_a
                .requests()
                .iter()
                .any(|request| request.path == "/app/devices/ingest")
        );

        drop(custody);
        let replay_time = jiff::Timestamp::from_millisecond(
            at(1).as_millisecond()
                + (3 * native_browser_frame::ACCEPTED_RETENTION_MS_MIN + 1) as i64,
        )
        .unwrap();
        let mut recovered = crate::browser::custody::Custody::open(
            crate::browser::custody::Layout::new(&config.base_dir),
            replay_time,
        )
        .unwrap();
        let replay = json!({
            "type": "batch",
            "destination_generation": "generation-after-restart",
            "inst": "inst-a",
            "batch_id": "0123456789abcdef0123456789abcdef",
            "queued_at_ms": at(1).as_millisecond() - 1000,
            "records": [{
                "t": "segment_start", "ts": 1, "ctx": "c1", "inst": "inst-a",
                "blocks": [{"id": "b1", "text": "browser marker"}]
            }]
        });
        assert!(matches!(
            recovered.accept(&replay, replay_time).0,
            crate::browser::custody::Outcome::Duplicate { .. }
        ));

        owner_b.shutdown().await.unwrap();
        peer_a.shutdown().await;
        peer_b.shutdown().await;
    }

    #[tokio::test]
    #[ignore = "loopback transport integration; run explicitly"]
    async fn stale_idle_and_circuit_probes_cannot_publish_replacement_health() {
        for idle in [false, true] {
            for status in [200, 403] {
                let temp = tempfile::tempdir().unwrap();
                let config = Config {
                    base_dir: temp.path().into(),
                    config_dir: temp.path().join("config"),
                    stream: "desktop".into(),
                    ..Config::default()
                };
                config.ensure_dirs().unwrap();
                let old_peer = PrivateLinkPeer::start().await;
                let new_peer = PrivateLinkPeer::start().await;
                let old_session = start_private_link_session(
                    &config.config_dir,
                    old_peer.credential(),
                    "desktop",
                )
                .await
                .unwrap();
                let new_session = start_private_link_session(
                    &temp.path().join("new-config"),
                    new_peer.credential(),
                    "desktop",
                )
                .await
                .unwrap();
                let clock = Arc::new(MutableClock::new(1_800_000_000.0, 1000.0));
                let client = Arc::new(UploadClient::new(
                    &config,
                    old_session.capability(),
                    clock.clone(),
                ));
                let facts = Arc::new(Mutex::new(SyncFacts::default()));
                let mut worker = SyncWorker::new(
                    config,
                    client.clone(),
                    clock,
                    SyncControl::test_new(
                        Arc::new(Notify::new()),
                        Arc::new(AtomicBool::new(false)),
                        Arc::new(AtomicBool::new(true)),
                    ),
                    facts.clone(),
                    Arc::new(AtomicU8::new(0)),
                    None,
                );
                worker.circuit_open = !idle;
                worker.circuit_cooldown = 0.0;
                let gate = Arc::new(Notify::new());
                old_peer.enqueue_gated_response(
                    status,
                    br#"{"version":{"current":"2.0.0"}}"#.to_vec(),
                    gate.clone(),
                );
                let probe = tokio::spawn(async move {
                    if idle {
                        worker.sync_pass().await;
                    } else {
                        assert!(!worker.try_probe(false).await);
                    }
                });
                old_peer.wait_for_requests(1).await;
                client.prepare_new_owner();
                client.install_capability(new_session.capability());
                {
                    let mut facts = facts.lock().unwrap();
                    facts.last_error_class = None;
                    facts.last_error_code = None;
                    facts.last_successful_contact = Some(1234.0);
                    facts.last_successful_sync = Some(2345.0);
                    facts.pending_confirmed = Some(42);
                }
                gate.notify_one();
                probe.await.unwrap();
                {
                    let facts = facts.lock().unwrap();
                    assert!(facts.last_error_class.is_none());
                    assert!(facts.last_error_code.is_none());
                    assert_eq!(facts.last_successful_contact, Some(1234.0));
                    assert_eq!(facts.last_successful_sync, Some(2345.0));
                    assert_eq!(facts.pending_confirmed, Some(42));
                }
                assert!(!client.is_revoked());
                assert!(!old_session.capability().facts().is_terminally_revoked());
                assert!(!new_session.capability().facts().is_terminally_revoked());
                assert!(new_peer.requests().is_empty());
                old_session.shutdown().await.unwrap();
                new_session.shutdown().await.unwrap();
                old_peer.shutdown().await;
                new_peer.shutdown().await;
            }
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn stale_success_retains_browser_material_without_acknowledgement() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            stream: "desktop".to_owned(),
            sync_max_retries: 1,
            ..Config::default()
        };
        config.ensure_dirs().unwrap();
        let peer_a = PrivateLinkPeer::start().await;
        let peer_b = PrivateLinkPeer::start().await;
        let session_a =
            start_private_link_session(&config.config_dir, peer_a.credential(), "desktop")
                .await
                .unwrap();
        let session_b = start_private_link_session(
            &temp.path().join("config-b"),
            peer_b.credential(),
            "desktop",
        )
        .await
        .unwrap();
        let segment = browser_period(&temp);
        let pages = segment.join(crate::browser::PAGES_FILENAME);
        let bytes = fs::read(&pages).unwrap();
        let response = json!({
            "status": "ok",
            "segment": segment.file_name().unwrap().to_string_lossy(),
            "file_descriptors": [{
                "submitted": crate::browser::PAGES_FILENAME,
                "written": crate::browser::PAGES_FILENAME,
                "size": bytes.len(),
                "sha256": sha256_file(&pages).unwrap(),
                "disposition": "written"
            }]
        });
        let gate = Arc::new(Notify::new());
        peer_a.enqueue_gated_response(200, response.to_string(), Arc::clone(&gate));

        let custody = Arc::new(Mutex::new(
            crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(&config.base_dir),
                jiff::Timestamp::now(),
            )
            .unwrap(),
        ));
        custody
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .evidence_fault = Some(crate::private_file::DurableWriteStage::Create);
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 0.0));
        let client = Arc::new(UploadClient::new(
            &config,
            Some(session_a.capability()),
            clock.clone(),
        ));
        let worker = SyncWorker::new(
            config,
            Arc::clone(&client),
            clock,
            SyncControl::test_new(
                Arc::new(Notify::new()),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(true)),
            ),
            Arc::new(Mutex::new(SyncFacts::default())),
            Arc::new(AtomicU8::new(0)),
            Some(Arc::clone(&custody)),
        );
        let segment_path = segment.clone();
        let upload = tokio::spawn(async move {
            let mut worker = worker;
            worker.upload_segment("20261002", &segment_path).await
        });
        peer_a.wait_for_requests(1).await;
        client.install_capability(session_b.capability());
        gate.notify_one();

        assert_eq!(upload.await.unwrap(), UploadOutcome::Stale);
        assert!(!client.is_revoked());
        assert!(segment.exists());
        assert_eq!(fs::read(&pages).unwrap(), bytes);
        assert!(read_ack(&segment).is_none());
        assert!(peer_b.requests().is_empty());
        session_a.shutdown().await.unwrap();
        session_b.shutdown().await.unwrap();
        peer_a.shutdown().await;
        peer_b.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn browser_upload_reservations_release_on_failure_cancel_and_abort() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            stream: "desktop".to_owned(),
            sync_max_retries: 2,
            sync_retry_delays: vec![30],
            ..Config::default()
        };
        config.ensure_dirs().unwrap();
        let at = |minute| crate::local_time::wall_for_test(2026, 10, 2, 10, minute, 0);
        let mut disk_custody = crate::browser::custody::Custody::open(
            crate::browser::custody::Layout::new(&config.base_dir),
            at(1),
        )
        .unwrap();
        let (failed_segment, cancelled_segment, sending_segment) = {
            let mut make_period = |id, minute, context: &str| {
                let now = at(minute);
                let batch = json!({
                    "type": "batch",
                    "destination_generation": "g1",
                    "inst": "inst-a",
                    "batch_id": format!("{id:032x}"),
                    "queued_at_ms": now.as_millisecond() - 1000,
                    "records": [{
                        "t": "segment_start", "ts": 1, "ctx": context, "inst": "inst-a",
                        "blocks": [{"id": "b1", "text": context}]
                    }]
                });
                assert!(matches!(
                    disk_custody.accept(&batch, now).0,
                    crate::browser::custody::Outcome::Accepted { .. }
                ));
                disk_custody.tick(at(((minute / 5) + 1) * 5));
                let period_start_minute = if minute == 1 { minute } else { minute / 5 * 5 };
                let period_length = if minute == 1 { 240 } else { 300 };
                temp.path()
                    .join("captures/20261002/_browser")
                    .join(format!("10{period_start_minute:02}00_{period_length}"))
            };
            (
                make_period(1, 1, "failed"),
                make_period(2, 6, "cancelled"),
                make_period(3, 11, "sending"),
            )
        };
        drop(disk_custody);
        let custody = Arc::new(Mutex::new(
            crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(&config.base_dir),
                at(12),
            )
            .unwrap(),
        ));
        let peer = PrivateLinkPeer::start().await;
        let session = start_private_link_session(&config.config_dir, peer.credential(), "desktop")
            .await
            .unwrap();
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 0.0));
        let client = Arc::new(UploadClient::new(
            &config,
            Some(session.capability()),
            clock.clone(),
        ));
        let mut worker = SyncWorker::new(
            config.clone(),
            Arc::clone(&client),
            clock.clone(),
            SyncControl::test_new(
                Arc::new(Notify::new()),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(true)),
            ),
            Arc::new(Mutex::new(SyncFacts::default())),
            Arc::new(AtomicU8::new(0)),
            Some(Arc::clone(&custody)),
        );

        peer.enqueue_response(400, b"{}".to_vec());
        assert_ne!(
            worker.upload_segment("20261002", &failed_segment).await,
            UploadOutcome::Acked
        );
        assert!(
            failed_segment
                .join(crate::browser::PAGES_FILENAME)
                .is_file()
        );
        assert!(
            custody
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .reserve_upload(&failed_segment)
        );
        custody
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .release_upload(&failed_segment);

        peer.enqueue_response(500, b"{}".to_vec());
        let cancel_client = Arc::new(UploadClient::new(
            &config,
            Some(session.capability()),
            clock.clone(),
        ));
        worker.client = Arc::clone(&cancel_client);
        worker.refresh_association();
        assert!(
            cancelled_segment
                .join(crate::browser::PAGES_FILENAME)
                .is_file(),
            "expected {}, found {:?}",
            cancelled_segment.display(),
            collect_segments(&config.captures_dir())
        );
        let requests_before_cancel = peer.requests().len();
        let cancelled_path = cancelled_segment.clone();
        let cancelled =
            tokio::spawn(async move { worker.upload_segment("20261002", &cancelled_path).await });
        peer.wait_for_requests(requests_before_cancel + 1).await;
        cancel_client.request_stop();
        assert_ne!(cancelled.await.unwrap(), UploadOutcome::Acked);
        assert!(
            custody
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .reserve_upload(&cancelled_segment)
        );
        custody
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .release_upload(&cancelled_segment);

        let sending_bytes = fs::read(sending_segment.join(crate::browser::PAGES_FILENAME)).unwrap();
        let response = json!({
            "status": "ok",
            "segment": sending_segment.file_name().unwrap().to_string_lossy(),
            "file_descriptors": [{
                "submitted": crate::browser::PAGES_FILENAME,
                "written": crate::browser::PAGES_FILENAME,
                "size": sending_bytes.len(),
                "sha256": sha256_file(&sending_segment.join(crate::browser::PAGES_FILENAME)).unwrap(),
                "disposition": "written"
            }]
        });
        let gate = Arc::new(Notify::new());
        peer.enqueue_gated_response(200, response.to_string(), Arc::clone(&gate));
        let success_client = Arc::new(UploadClient::new(
            &config,
            Some(session.capability()),
            clock.clone(),
        ));
        let success_worker = SyncWorker::new(
            config.clone(),
            success_client,
            clock.clone(),
            SyncControl::test_new(
                Arc::new(Notify::new()),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(true)),
            ),
            Arc::new(Mutex::new(SyncFacts::default())),
            Arc::new(AtomicU8::new(0)),
            Some(Arc::clone(&custody)),
        );
        let mut success_worker = success_worker;
        let requests_before_success = peer.requests().len();
        let sending_path = sending_segment.clone();
        let upload = tokio::spawn(async move {
            success_worker
                .upload_segment("20261002", &sending_path)
                .await
        });
        peer.wait_for_requests(requests_before_success + 1).await;
        custody
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .discard_pending()
            .unwrap();
        assert!(sending_segment.exists());
        assert_eq!(
            fs::read(sending_segment.join(crate::browser::PAGES_FILENAME)).unwrap(),
            sending_bytes
        );
        assert!(!failed_segment.exists());
        assert!(!cancelled_segment.exists());
        gate.notify_one();
        assert_eq!(upload.await.unwrap(), UploadOutcome::Acked);
        assert!(!sending_segment.exists());
        // A removed path cannot be reserved, even after the upload guard has dropped.
        assert!(!custody.lock().unwrap().reserve_upload(&sending_segment));

        let abort_temp = tempfile::tempdir().unwrap();
        let aborted_segment = browser_period(&abort_temp);
        let abort_custody = Arc::new(Mutex::new(
            crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(abort_temp.path()),
                at(12),
            )
            .unwrap(),
        ));
        let abort_bytes = fs::read(aborted_segment.join(crate::browser::PAGES_FILENAME)).unwrap();
        let response = json!({
            "status": "ok",
            "segment": aborted_segment.file_name().unwrap().to_string_lossy(),
            "file_descriptors": [{
                "submitted": crate::browser::PAGES_FILENAME,
                "written": crate::browser::PAGES_FILENAME,
                "size": abort_bytes.len(),
                "sha256": sha256_file(&aborted_segment.join(crate::browser::PAGES_FILENAME)).unwrap(),
                "disposition": "written"
            }]
        });
        let abort_gate = Arc::new(Notify::new());
        peer.enqueue_gated_response(200, response.to_string(), Arc::clone(&abort_gate));
        let abort_client = Arc::new(UploadClient::new(
            &config,
            Some(session.capability()),
            clock,
        ));
        let mut abort_worker = SyncWorker::new(
            config,
            abort_client,
            Arc::new(FixedClock {
                wall: 0.0,
                mono: 0.0,
            }),
            SyncControl::test_new(
                Arc::new(Notify::new()),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(true)),
            ),
            Arc::new(Mutex::new(SyncFacts::default())),
            Arc::new(AtomicU8::new(0)),
            Some(Arc::clone(&abort_custody)),
        );
        let aborted_path = aborted_segment.clone();
        let requests_before_abort = peer.requests().len();
        let abort =
            tokio::spawn(
                async move { abort_worker.upload_segment("20261002", &aborted_path).await },
            );
        peer.wait_for_requests(requests_before_abort + 1).await;
        abort.abort();
        assert!(abort.await.unwrap_err().is_cancelled());
        assert!(aborted_segment.exists());
        assert_eq!(
            fs::read(aborted_segment.join(crate::browser::PAGES_FILENAME)).unwrap(),
            abort_bytes
        );
        assert!(
            abort_custody
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .reserve_upload(&aborted_segment)
        );
        abort_custody
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .release_upload(&aborted_segment);
        abort_gate.notify_one();

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn sync_uploads_segment_without_capture_zone_omits_meta() {
        let temp = tempfile::tempdir().unwrap();
        let segment = create_segment(&temp, "120000_300", b"video data");
        let (server, mut worker) = test_worker(
            &temp,
            vec![(
                200,
                json!({
                    "status": "ok",
                    "segment": "120000_300",
                    "file_descriptors": [{
                        "submitted": "screen.webm",
                        "written": "screen.webm",
                        "size": 10,
                        "sha256": sha256_file(&segment.join("screen.webm")).unwrap(),
                        "disposition": "written",
                    }]
                }),
            )],
        )
        .await;

        let outcome = worker.upload_segment("20260101", &segment).await;
        assert_eq!(outcome, UploadOutcome::Acked);

        let request = &server.requests()[0];
        let body = String::from_utf8_lossy(&request.body);
        assert!(!body.contains("\"meta\":"));
    }

    async fn direct_probe_worker(
        temp: &tempfile::TempDir,
        responses: Vec<(u16, Vec<u8>)>,
    ) -> (
        PrivateLinkPeer,
        crate::private_link::PrivateLinkSession,
        Arc<MutableClock>,
        Arc<UploadClient>,
        SyncWorker,
    ) {
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            stream: "desktop".to_owned(),
            sync_max_retries: 1,
            sync_retry_delays: vec![0],
            ..Config::default()
        };
        config.ensure_dirs().unwrap();
        let state_dir = config.state_dir();
        let cutover_path = state_dir.join(INGEST_CUTOVER_FILENAME);
        if !cutover_path.exists() {
            fs::write(&cutover_path, b"{\"segments\":[]}\n").unwrap();
        }
        let peer = PrivateLinkPeer::start().await;
        for (status, body) in responses {
            peer.enqueue_response(status, body);
        }
        let session = start_private_link_session(&config.config_dir, peer.credential(), "desktop")
            .await
            .unwrap();
        let (clock, client, worker) = probe_worker(config, session.capability());
        (peer, session, clock, client, worker)
    }

    fn probe_worker(
        config: Config,
        capability: crate::private_link::PrivateLinkCapability,
    ) -> (Arc<MutableClock>, Arc<UploadClient>, SyncWorker) {
        let clock = Arc::new(MutableClock::new(1_800_000_000.0, 100.0));
        let client = Arc::new(UploadClient::new(&config, capability, clock.clone()));
        let worker = SyncWorker::new(
            config,
            client.clone(),
            clock.clone(),
            SyncControl::test_new(
                Arc::new(Notify::new()),
                Arc::new(AtomicBool::new(false)),
                Arc::new(AtomicBool::new(true)),
            ),
            Arc::new(Mutex::new(SyncFacts {
                episode_started: Some(1_800_000_000.0),
                link_epoch: Some(ProcessEpoch::for_test(1)),
                ..SyncFacts::default()
            })),
            Arc::new(AtomicU8::new(0)),
            None,
        );
        (clock, client, worker)
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_waiting_segment_follows_only_the_new_confirmed_owner() {
        use crate::private_link::{PrivateStateLock, direct::window, persistent};
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_owned(),
            config_dir: temp.path().join("config"),
            stream: "archon".to_owned(),
            ..Default::default()
        };
        config.ensure_dirs().unwrap();
        let old = PrivateLinkPeer::start_keyed().await;
        let next = PrivateLinkPeer::start_keyed().await;
        let lock = PrivateStateLock::acquire(&config.config_dir).unwrap();
        persistent::fixture_at(&lock, true, old.credential().endpoints[0].port);
        let persistent::Startup::Confirmed(first) = persistent::inspect(&lock).unwrap() else {
            panic!()
        };
        let owner = persistent::start(
            first,
            lock.try_clone().unwrap(),
            "archon",
            Default::default(),
        )
        .await
        .unwrap();
        let id = owner.capability().writer().pairing_id().to_owned();
        let (_, client, mut worker) = probe_worker(config, owner.capability());
        let data = b"waiting offline";
        let segment = create_segment(&temp, "120000_300", data);
        let path = segment.join("screen.webm");
        client.prepare_new_owner();
        owner.shutdown().await.unwrap();
        persistent::disconnect(&lock, &id).unwrap();
        worker.sync_pass().await;
        assert_eq!(fs::read(&path).unwrap(), data);
        persistent::pending_fixture(&lock, false, next.credential().endpoints[0].port);
        worker.sync_pass().await;
        assert!(next.requests().is_empty());
        assert_eq!(fs::read(&path).unwrap(), data);

        next.enqueue_response(200, b"{}".to_vec());
        let pending = window::pending(&lock).unwrap();
        let window::ResultState::Connected(second) = pending.answer_window("yes").await.unwrap()
        else {
            panic!()
        };
        let owner = persistent::start(second, lock, "archon", client.link_facts())
            .await
            .unwrap();
        client.install_capability(owner.capability());
        next.enqueue_response(
            200,
            json!({
                "status":"ok", "segment":"120000_300", "file_descriptors":[{
                    "submitted":"screen.webm", "written":"screen.webm", "size":data.len(),
                    "sha256":sha256_file(&path).unwrap(), "disposition":"written"
                }]
            })
            .to_string(),
        );
        worker.sync_pass().await;
        let delivered = next
            .requests()
            .into_iter()
            .find(|request| request.path == "/app/devices/ingest")
            .unwrap();
        assert!(
            delivered
                .body
                .windows(data.len())
                .any(|bytes| bytes == data)
        );
        assert!(
            !old.requests()
                .iter()
                .any(|request| request.path == "/app/devices/ingest")
        );
        owner.shutdown().await.unwrap();
        old.shutdown().await;
        next.shutdown().await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_http_refusal_backs_off_and_recovers_on_the_same_carrier() {
        for custody in [false, true] {
            check_keyed_refusal(custody, PrivateLinkPeer::start_keyed().await, true).await;
        }
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_failed_admission_never_reports_a_successful_sync() {
        // A legacy-only listener cannot admit this owner.
        check_keyed_refusal(false, PrivateLinkPeer::start().await, false).await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    async fn check_keyed_refusal(custody: bool, peer: PrivateLinkPeer, admitted: bool) {
        use crate::private_link::{PrivateStateLock, persistent};
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_owned(),
            config_dir: temp.path().join("config"),
            stream: "desktop".to_owned(),
            ..Default::default()
        };
        config.ensure_dirs().unwrap();
        for code in [403, 403, 200] {
            peer.enqueue_response(code, b"{}".to_vec());
        }
        let lock = PrivateStateLock::acquire(&config.config_dir).unwrap();
        persistent::fixture_at(&lock, true, peer.credential().endpoints[0].port);
        let persistent::Startup::Confirmed(keyed) = persistent::inspect(&lock).unwrap() else {
            panic!()
        };
        let owner = persistent::start(keyed.clone(), lock, "desktop", Default::default())
            .await
            .unwrap();
        let (_clock, client, mut worker) = probe_worker(config, owner.capability());
        if custody {
            let segment = create_segment(&temp, "120000_300", b"waiting");
            let ack = create_test_ack(&segment, "120000_300", "old", "old");
            write_ack(&segment, &ack).unwrap();
        }
        worker.sync_pass().await;
        if !custody {
            worker.sync_pass().await;
        }
        let facts = load_live_facts(&worker.config.state_dir());
        assert_eq!(facts.last_successful_contact, None);
        assert_eq!(facts.last_successful_sync, None);
        assert_eq!(facts.last_error_class, Some(ErrorType::Transient));
        assert_eq!(worker.consecutive_failures, 1);
        if !admitted {
            assert_eq!(peer.accepted_carriers(), 1);
            assert!(peer.requests().is_empty());
            assert!(!client.is_revoked() && keyed.is_current());
            owner.shutdown().await.unwrap();
            peer.shutdown().await;
            return;
        }
        assert_eq!(facts.last_error_code, Some(403));
        worker.circuit_open = true;
        worker.circuit_open_since = 0.0;
        worker.circuit_cooldown = 30.0;
        assert!(!worker.try_probe(false).await);
        assert!(worker.circuit_cooldown > 30.0 && !worker.circuit_open_permanent);
        assert!(!worker.try_probe(false).await);
        assert!(!client.is_revoked());
        let facts = load_live_facts(&worker.config.state_dir());
        assert_eq!(facts.last_error_code, Some(403));
        assert_ne!(
            crate::sync_health::derive_health(&facts, 1_800_000_000.0, 600.0).state,
            crate::sync_health::HealthState::RePairRequired
        );
        assert!(worker.try_probe(true).await);
        assert_eq!(peer.accepted_carriers(), 1);
        assert!(keyed.is_current());
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    fn load_live_facts(state_dir: &Path) -> SyncFacts {
        crate::sync_health::load_facts_with_liveness(
            state_dir,
            crate::private_link::PrivateStateLockLiveness::LiveOwner,
        )
    }

    #[tokio::test]
    async fn check_journal_403_publishes_terminal_revocation_and_persists_facts() {
        let temp = tempfile::tempdir().unwrap();
        let (peer, session, _clock, client, mut worker) =
            direct_probe_worker(&temp, vec![(403, br#"{}"#.to_vec())]).await;
        let link_facts = session.capability().facts();
        let notified = link_facts.revocation_notified();
        tokio::pin!(notified);
        notified.as_mut().enable();

        assert_eq!(worker.check_journal().await, Some(ErrorType::Auth));
        tokio::time::timeout(Duration::from_secs(1), notified)
            .await
            .expect("check_journal 403 should wake revocation_notified");
        assert!(client.is_revoked());
        assert!(link_facts.is_terminally_revoked());
        assert!(worker.circuit_open);
        assert!(worker.circuit_open_permanent);
        assert!(worker.shared_circuit_open_permanent.load(Ordering::Acquire));

        let persisted = load_live_facts(&worker.config.state_dir());
        assert_eq!(persisted.last_error_class, Some(ErrorType::Auth));
        assert_eq!(persisted.last_error_code, Some(403));
        assert!(
            persisted
                .link
                .expect("persisted link facts")
                .terminal_revocation
        );
        assert_eq!(peer.requests().len(), 1);

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn check_journal_non_revoking_errors_do_not_publish_terminal_revocation() {
        for status in [401u16, 404, 426, 500, 502, 503, 504] {
            let temp = tempfile::tempdir().unwrap();
            let (peer, session, _clock, client, mut worker) =
                direct_probe_worker(&temp, vec![(status, br#"{}"#.to_vec())]).await;
            let err = worker.check_journal().await;
            assert!(err.is_some(), "status {status} should return an error");
            assert!(!client.is_revoked(), "status {status} must not revoke");
            assert!(
                !session.capability().facts().is_terminally_revoked(),
                "status {status} must not publish TerminalRevocation"
            );
            assert!(
                !worker.circuit_open_permanent,
                "status {status} must not open permanent circuit"
            );
            assert!(
                !worker.shared_circuit_open_permanent.load(Ordering::Acquire),
                "status {status} must not latch shared permanent circuit"
            );
            assert_eq!(worker.last_error_code, Some(i64::from(status)));
            assert_eq!(
                worker.circuit_open,
                matches!(status, 401 | 404 | 426),
                "unexpected circuit_open for status {status}"
            );
            let persisted = load_live_facts(&worker.config.state_dir());
            assert!(
                !persisted
                    .link
                    .expect("persisted link facts")
                    .terminal_revocation,
                "status {status} must not persist terminal_revocation"
            );
            if matches!(status, 401 | 404 | 426) {
                assert_eq!(persisted.last_error_code, Some(i64::from(status)));
            }
            session.shutdown().await.unwrap();
            peer.shutdown().await;
        }

        // TransportUnavailable (bridge closed without HTTP response).
        let temp = tempfile::tempdir().unwrap();
        let (peer, session, _clock, client, mut worker) =
            direct_probe_worker(&temp, Vec::new()).await;
        let link_facts = session.capability().facts();
        session.shutdown().await.unwrap();
        assert_eq!(worker.check_journal().await, Some(ErrorType::Transient));
        assert!(!client.is_revoked());
        assert!(!link_facts.is_terminally_revoked());
        assert!(!worker.circuit_open_permanent);
        assert!(!worker.circuit_open);
        assert_eq!(worker.last_error_code, None);
        let persisted = load_live_facts(&worker.config.state_dir());
        assert!(
            !persisted
                .link
                .expect("persisted link facts")
                .terminal_revocation
        );
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn try_probe_403_publishes_terminal_revocation_clears_progress_and_stops_probing() {
        let temp = tempfile::tempdir().unwrap();
        let (peer, session, clock, client, mut worker) = direct_probe_worker(
            &temp,
            vec![
                (403, br#"{}"#.to_vec()),
                (200, br#"{"status":"ok"}"#.to_vec()),
            ],
        )
        .await;
        worker.circuit_open = true;
        worker.circuit_open_since = 0.0;
        worker.circuit_cooldown = 30.0;
        worker.consecutive_failures = 5;
        worker.last_error_type = Some(ErrorType::Transient);

        let link_facts = session.capability().facts();
        let notified = link_facts.revocation_notified();
        tokio::pin!(notified);
        notified.as_mut().enable();

        assert!(!worker.try_probe(false).await);
        tokio::time::timeout(Duration::from_secs(1), notified)
            .await
            .expect("try_probe 403 should wake revocation_notified");
        assert!(client.is_revoked());
        assert!(link_facts.is_terminally_revoked());
        assert!(worker.circuit_open);
        assert!(worker.circuit_open_permanent);
        assert!(worker.shared_circuit_open_permanent.load(Ordering::Acquire));

        let persisted = load_live_facts(&worker.config.state_dir());
        assert_eq!(persisted.last_error_class, Some(ErrorType::Auth));
        assert_eq!(persisted.last_error_code, Some(403));
        assert!(persisted.progress.is_empty());
        assert!(!persisted.in_progress);
        assert!(
            persisted
                .link
                .expect("persisted link facts")
                .terminal_revocation
        );

        // Fresh probe and post-cooldown probe must both short-circuit without dialing again.
        assert!(!worker.try_probe(true).await);
        clock.set_mono(10_000.0);
        assert!(!worker.try_probe(false).await);
        assert_eq!(peer.requests().len(), 1);

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn try_probe_non_revoking_errors_do_not_publish_terminal_revocation() {
        for status in [401u16, 404, 426, 500, 502, 503, 504] {
            let temp = tempfile::tempdir().unwrap();
            let (peer, session, _clock, client, mut worker) =
                direct_probe_worker(&temp, vec![(status, br#"{}"#.to_vec())]).await;
            worker.circuit_open = true;
            worker.circuit_open_since = 0.0;
            worker.circuit_cooldown = 30.0;
            worker.consecutive_failures = 5;
            assert!(!worker.try_probe(false).await);
            assert!(!client.is_revoked(), "status {status} must not revoke");
            assert!(
                !session.capability().facts().is_terminally_revoked(),
                "status {status} must not publish TerminalRevocation"
            );
            assert!(
                !worker.circuit_open_permanent,
                "status {status} must not open permanent circuit"
            );
            let persisted = load_live_facts(&worker.config.state_dir());
            assert_eq!(persisted.last_error_code, Some(i64::from(status)));
            assert!(
                !persisted
                    .link
                    .expect("persisted link facts")
                    .terminal_revocation,
                "status {status} must not persist terminal_revocation"
            );
            session.shutdown().await.unwrap();
            peer.shutdown().await;
        }

        // TransportUnavailable (bridge closed without HTTP response).
        let temp = tempfile::tempdir().unwrap();
        let (peer, session, _clock, client, mut worker) =
            direct_probe_worker(&temp, Vec::new()).await;
        worker.circuit_open = true;
        worker.circuit_open_since = 0.0;
        worker.circuit_cooldown = 30.0;
        worker.consecutive_failures = 5;
        let link_facts = session.capability().facts();
        session.shutdown().await.unwrap();
        assert!(!worker.try_probe(false).await);
        assert!(!client.is_revoked());
        assert!(!link_facts.is_terminally_revoked());
        assert!(!worker.circuit_open_permanent);
        let persisted = load_live_facts(&worker.config.state_dir());
        assert_eq!(persisted.last_error_code, None);
        assert!(
            !persisted
                .link
                .expect("persisted link facts")
                .terminal_revocation
        );
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn check_journal_skips_stale_association_before_sending() {
        let temp = tempfile::tempdir().unwrap();
        let (old_peer, old_session, _clock, client, mut worker) =
            direct_probe_worker(&temp, vec![(403, br#"{}"#.to_vec())]).await;
        let new_peer = PrivateLinkPeer::start().await;
        new_peer.enqueue_response(200, br#"{"status":"ok"}"#.to_vec());
        let new_session = start_private_link_session(
            &temp.path().join("new-config"),
            new_peer.credential(),
            "desktop",
        )
        .await
        .unwrap();

        client.prepare_new_owner();
        client.install_capability(new_session.capability());
        worker.last_check = 42.0;

        assert_eq!(worker.check_journal().await, None);
        assert_eq!(worker.last_check, 42.0);
        assert!(old_peer.requests().is_empty());
        assert!(new_peer.requests().is_empty());
        assert!(!client.is_revoked());
        assert!(!old_session.capability().facts().is_terminally_revoked());
        assert!(!new_session.capability().facts().is_terminally_revoked());

        old_session.shutdown().await.unwrap();
        new_session.shutdown().await.unwrap();
        old_peer.shutdown().await;
        new_peer.shutdown().await;
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn run_try_probe_403_does_not_mark_resumable_import_transient_offline() {
        use std::sync::atomic::AtomicI64;

        for (status, expect_still_due) in [(500u16, false), (403u16, true)] {
            let temp = tempfile::tempdir().unwrap();
            let (peer, session, _clock, client, mut worker) =
                direct_probe_worker(&temp, vec![(status, br#"{}"#.to_vec())]).await;
            let imports_root = worker.config.state_dir().join("imports");
            let item_id = "0123456789abcdef0123456789abcdef";
            let item_dir = imports_root.join(item_id);
            fs::create_dir_all(&item_dir).unwrap();
            fs::write(item_dir.join("payload"), b"hello").unwrap();
            fs::write(
                item_dir.join("item.json"),
                json!({
                    "id": item_id,
                    "name": "note.txt",
                    "mime": "text/plain",
                    "size": 5,
                    "phase": "pending",
                    "may_have_saved": false,
                    "saved": null,
                    "refusal": null,
                    "upload": {
                        "upload_id": "01234567-89ab-4def-8123-456789abcdef",
                        "instance_id": "inst-1",
                        "binding": "bind-1",
                        "remote_offset": 0,
                        "chunk_bytes": 1024,
                        "total_bytes": 5
                    }
                })
                .to_string(),
            )
            .unwrap();
            let clock_ms = Arc::new(AtomicI64::new(1_000));
            let clock_reader = clock_ms.clone();
            let imports =
                crate::import::ImportHandle::new(imports_root, &client, SyncTrigger::default())
                    .with_clock_ms(Arc::new(move || clock_reader.load(Ordering::Acquire)));
            imports.restore().unwrap();
            imports.note_transient_offline();
            clock_ms.store(10_000_000, Ordering::Release);
            assert!(imports.has_resumable_retry_due());
            assert_eq!(imports.next_retry_delay(), Some(Duration::ZERO));

            worker.imports = imports.clone();
            worker.circuit_open = true;
            worker.circuit_open_since = 99.0;
            worker.circuit_cooldown = 30.0;
            worker.consecutive_failures = 5;

            let notify = Arc::clone(&worker.notify);
            let running = Arc::clone(&worker.running);
            let task = tokio::spawn(async move { worker.run().await });
            notify.notify_one();
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !peer.requests().is_empty()
                        && (if status == 403 {
                            client.is_revoked()
                        } else {
                            !imports.has_resumable_retry_due()
                        })
                    {
                        break;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .expect("probe should run on resumable_due wake");
            running.store(false, Ordering::Release);
            notify.notify_one();
            task.await.unwrap();

            assert_eq!(
                imports.has_resumable_retry_due(),
                expect_still_due,
                "unexpected resumable_due state after probe status {status}"
            );
            if expect_still_due {
                assert_eq!(imports.next_retry_delay(), Some(Duration::ZERO));
            } else {
                assert!(imports.next_retry_delay().is_some_and(|d| !d.is_zero()));
            }
            session.shutdown().await.unwrap();
            peer.shutdown().await;
        }
    }

    #[test]
    fn pre_change_ingest_retry_fixtures_and_same_pairing_semantics() {
        for (label, raw, expected_refused) in [
            (
                "legacy-400",
                r#"{"identity_key":"jid","pairing_id":"pair","status_code":400,"identical_count":1,"next_attempt_after":9999999.0}"#,
                true,
            ),
            (
                "legacy-413",
                r#"{"identity_key":"jid","pairing_id":"pair","status_code":413,"identical_count":1,"next_attempt_after":9999999.0}"#,
                true,
            ),
            (
                "legacy-received-not-written",
                r#"{"identity_key":"jid","pairing_id":"pair","status_code":200,"reason_code":"received_not_written","identical_count":1,"next_attempt_after":9999999.0}"#,
                true,
            ),
            (
                "legacy-receipt-invalid",
                r#"{"identity_key":"jid","pairing_id":"pair","status_code":200,"reason_code":"receipt_invalid","identical_count":1,"next_attempt_after":9999999.0}"#,
                true,
            ),
            (
                "post-200-ack-io-error",
                r#"{"identity_key":"jid","pairing_id":"pair","status_code":200,"identical_count":1,"next_attempt_after":9999999.0}"#,
                false,
            ),
            (
                "transient-500-repeated",
                r#"{"identity_key":"jid","pairing_id":"pair","status_code":500,"reason_code":"journal_write_failed","identical_count":3,"next_attempt_after":9999999.0}"#,
                false,
            ),
            (
                "retryable-429",
                r#"{"identity_key":"jid","pairing_id":"pair","status_code":429,"identical_count":1,"next_attempt_after":9999999.0}"#,
                false,
            ),
            (
                "retryable-401",
                r#"{"identity_key":"jid","pairing_id":"pair","status_code":401,"identical_count":1,"next_attempt_after":9999999.0}"#,
                false,
            ),
        ] {
            let parsed: IngestRetry = serde_json::from_str(raw).expect(label);
            assert_eq!(is_refused_retry(&parsed), expected_refused, "{label}");
        }

        assert!(!same_pairing(None, None, None, None));
        assert!(!same_pairing(Some("jid"), None, Some("jid"), None));
        assert!(!same_pairing(None, Some("pair"), None, Some("pair")));
        assert!(!same_pairing(
            Some("jid"),
            Some("pair-1"),
            Some("jid"),
            Some("pair-2")
        ));
        assert!(same_pairing(
            Some("jid"),
            Some("pair"),
            Some("jid"),
            Some("pair")
        ));
    }

    #[tokio::test]
    async fn local_queue_tracks_seals_and_imports_without_an_upload_pass() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_owned(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let segment = config.captures_dir().join("20261214/laptop/120000_300");
        fs::create_dir_all(&segment).unwrap();
        fs::write(segment.join("screen.webm"), b"data").unwrap();
        let clock = Arc::new(FixedClock {
            wall: 1_800_000_000.,
            mono: 100.,
        });
        let client = Arc::new(UploadClient::new(
            &config,
            None::<crate::private_link::PrivateLinkCapability>,
            clock.clone(),
        ));
        let service = SyncService::start(config, client.clone(), clock);
        let sampler = service.sampler_handle();
        let seals = service.local_seals(client);
        sampler.waiting_sources.inner.write().unwrap().attached = true;
        assert_eq!(sampler.facts().total_confirmed_waiting(), Some(1));
        let source = temp.path().join("note.txt");
        fs::write(&source, b"local import").unwrap();
        assert!(
            service
                .import_handle()
                .add_files(vec![source.display().to_string()])
                .await
        );
        assert_eq!(service.import_handle().document().waiting, 1);
        assert_eq!(sampler.facts().total_confirmed_waiting(), Some(2));
        service.trigger();
        service.trigger();
        seals.note("audio");
        seals.note("audio");
        #[cfg(feature = "spl2")]
        service.reset_handle().stage_from_vacant_slot();
        let facts = sampler.facts();
        assert_eq!(facts.total_confirmed_waiting(), Some(4));
        assert_eq!(facts.waiting_sources, ["screen", "audio", "import"]);
        seals.discard_browsers();
        assert_eq!(sampler.facts().total_confirmed_waiting(), Some(4));
        service.reset_handle().reset_association_blockers();
        assert_eq!(sampler.facts().waiting_sources, ["import"]);
        service.shutdown(Duration::from_secs(2)).await.unwrap();
    }

    #[tokio::test]
    async fn local_queue_counts_only_published_browser_periods_before_pairing() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_owned(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let clock = Arc::new(FixedClock {
            wall: 1_800_000_000.,
            mono: 100.,
        });
        let client = Arc::new(UploadClient::new(
            &config,
            None::<crate::private_link::PrivateLinkCapability>,
            clock.clone(),
        ));
        let at = |minute| crate::local_time::wall_for_test(2026, 10, 2, 10, minute, 0);
        let layout = crate::browser::custody::Layout::new(temp.path());
        let handle = Arc::new(Mutex::new(
            crate::browser::custody::Custody::open(layout, at(1)).unwrap(),
        ));
        let service = SyncService::start_with_browser_custody(
            config,
            client.clone(),
            clock,
            None,
            Some(handle.clone()),
        );
        let sampler = service.sampler_handle();
        sampler.waiting_sources.inner.write().unwrap().attached = true;
        assert_eq!(sampler.facts().total_confirmed_waiting(), Some(0));
        {
            let mut custody = handle.lock().unwrap();
            let batch = json!({
                "type": "batch",
                "destination_generation": "g1",
                "inst": "inst-a",
                "batch_id": "0123456789abcdef0123456789abcdef",
                "queued_at_ms": at(1).as_millisecond() - 1000,
                "records": [{"t": "segment_start", "ts": 1, "ctx": "c1", "inst": "inst-a",
                             "blocks": [{"id": "b1", "text": "browser marker"}]}],
            });
            assert!(matches!(
                custody.accept(&batch, at(1)).0,
                crate::browser::custody::Outcome::Accepted { .. }
            ));
            assert_eq!(sampler.facts().total_confirmed_waiting(), Some(0));
            custody.fail_parent_sync = true;
            assert!(custody.tick(at(5)).is_some());
            assert!(custody.has_unfinished());
            assert_eq!(sampler.facts().total_confirmed_waiting(), Some(1));
            custody.fail_parent_sync = false;
            assert!(custody.tick(at(10)).is_some());
            assert!(!custody.has_unfinished());
            assert_eq!(sampler.facts().total_confirmed_waiting(), Some(1));
            assert_eq!(sampler.facts().waiting_sources, ["browsers"]);
            custody.discard_pending().unwrap();
            service.local_seals(client).discard_browsers();
        }
        assert_eq!(sampler.facts().total_confirmed_waiting(), None);
        assert!(sampler.facts().waiting_sources.is_empty());
        service.shutdown(Duration::from_secs(2)).await.unwrap();
    }

    #[tokio::test]
    async fn local_queue_ignores_replayed_terminal_and_invalidates_discarded_browser_evidence() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_owned(),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let mut terminal = solstone_terminal::ClosedSegment {
            replayed: true,
            day: "20261214".into(),
            segment: "120000_300".into(),
            dir: config.captures_dir().join("20261214/_tmux/120000_300"),
        };
        fs::create_dir_all(&terminal.dir).unwrap();
        fs::write(terminal.dir.join("tmux_s1_screen.jsonl"), b"frame").unwrap();
        let ack = create_test_ack(&terminal.dir, &terminal.segment, "old", "pair");
        write_ack(&terminal.dir, &ack).unwrap();
        let browser = config.captures_dir().join("20261214/_browser/130000_300");
        fs::create_dir_all(&browser).unwrap();
        fs::write(browser.join(crate::browser::PAGES_FILENAME), b"page").unwrap();
        let clock = Arc::new(FixedClock {
            wall: 1_800_000_000.,
            mono: 100.,
        });
        let client = Arc::new(UploadClient::new(
            &config,
            None::<crate::private_link::PrivateLinkCapability>,
            clock.clone(),
        ));
        let service = SyncService::start(config, client.clone(), clock);
        let sampler = service.sampler_handle();
        sampler.waiting_sources.inner.write().unwrap().attached = true;
        let seals = service.local_seals(client);
        seals.terminal(&terminal);
        assert_eq!(sampler.facts().total_confirmed_waiting(), Some(1));
        assert_eq!(sampler.facts().waiting_sources, ["browsers"]);
        terminal.replayed = false;
        terminal.segment = "140000_300".into();
        terminal.dir.set_file_name(&terminal.segment);
        seals.terminal(&terminal);
        terminal.replayed = true;
        seals.terminal(&terminal);
        assert_eq!(sampler.facts().total_confirmed_waiting(), Some(2));
        seals.discard_browsers();
        assert_eq!(sampler.facts().total_confirmed_waiting(), None);
        assert_eq!(sampler.facts().waiting_sources, ["terminal"]);
        service.shutdown(Duration::from_secs(2)).await.unwrap();
    }

    #[test]
    fn collect_waiting_segments_handles_not_found_and_propagates_eacces_errors() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("does-not-exist");
        let empty = collect_waiting_segments(&missing, Some("jid"), Some("pair")).unwrap();
        assert_eq!(empty.total, 0);
        assert!(empty.sources.is_empty());

        let captures = temp.path().join("captures");
        let stream = captures.join("20261214/archon");
        let live = stream.join("120000_300");
        fs::create_dir_all(&live).unwrap();
        fs::write(live.join("screen.webm"), b"data").unwrap();
        let incomplete = stream.join("120500_300.incomplete");
        fs::create_dir_all(&incomplete).unwrap();
        fs::write(incomplete.join("screen.webm"), b"data").unwrap();
        let failed = stream.join("121000_300.failed");
        fs::create_dir_all(&failed).unwrap();
        fs::write(failed.join("screen.webm"), b"data").unwrap();
        let refused = stream.join("121500_300");
        fs::create_dir_all(&refused).unwrap();
        fs::write(refused.join("audio.flac"), b"data").unwrap();
        fs::write(
            refused.join(INGEST_RETRY_FILENAME),
            r#"{"identity_key":"jid","pairing_id":"pair","status_code":413,"refused":true}"#,
        )
        .unwrap();
        let transient = stream.join("122000_300");
        fs::create_dir_all(&transient).unwrap();
        fs::write(transient.join("audio.flac"), b"data").unwrap();
        fs::write(
            transient.join(INGEST_RETRY_FILENAME),
            r#"{"identity_key":"jid","pairing_id":"pair","status_code":503,"refused":false}"#,
        )
        .unwrap();

        let waiting = collect_waiting_segments(&captures, Some("jid"), Some("pair")).unwrap();
        assert_eq!(waiting.total, 2);
        assert_eq!(
            waiting.sources,
            vec!["screen".to_owned(), "audio".to_owned()]
        );

        // EACCES on nested stream dir propagates Err (fail-closed).
        fs::set_permissions(&stream, fs::Permissions::from_mode(0o000)).unwrap();
        let nested_err = collect_waiting_segments(&captures, Some("jid"), Some("pair"));
        fs::set_permissions(&stream, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(nested_err.is_err());

        // EACCES on top-level captures dir propagates Err (fail-closed).
        fs::set_permissions(&captures, fs::Permissions::from_mode(0o000)).unwrap();
        let root_err = collect_waiting_segments(&captures, Some("jid"), Some("pair"));
        fs::set_permissions(&captures, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(root_err.is_err());
    }

    #[test]
    fn primary_origin_classifies_all_segment_shapes() {
        let p = Path::new("/tmp/captures/20261214/archon/120000_300");
        assert_eq!(
            primary_origin_for_segment(
                p,
                &[
                    p.join("screen.webm"),
                    p.join("audio.flac"),
                    p.join("120000_desktop_activity.jsonl")
                ]
            ),
            "screen"
        );
        assert_eq!(
            primary_origin_for_segment(p, &[p.join("120000_screen.webm"), p.join("audio.flac")]),
            "screen"
        );
        assert_eq!(
            primary_origin_for_segment(
                p,
                &[
                    p.join("audio.flac"),
                    p.join("120000_desktop_activity.jsonl")
                ]
            ),
            "audio"
        );
        assert_eq!(
            primary_origin_for_segment(p, &[p.join("120000_desktop_activity.jsonl")]),
            "activity"
        );
        assert_eq!(
            primary_origin_for_segment(p, &[p.join("other.bin")]),
            "screen"
        );
        let tmux = Path::new("/tmp/captures/20261214/_tmux/120000_300");
        assert_eq!(
            primary_origin_for_segment(tmux, &[tmux.join("tmux.jsonl")]),
            "terminal"
        );
        let browser = Path::new("/tmp/captures/20261214/_browser/120000_300");
        assert_eq!(
            primary_origin_for_segment(browser, &[browser.join("browser_pages.jsonl")]),
            "browsers"
        );
    }

    #[tokio::test]
    async fn refusal_only_pass_refreshes_contact_and_bounded_5xx_retains_confirmed_count() {
        // 1. Single refused segment (413) refreshes last_successful_contact and reports 0 waiting.
        let temp = tempfile::tempdir().unwrap();
        create_segment(&temp, "120000_300", b"oversize");
        let (_server, mut worker) = test_worker(&temp, vec![(413, json!({}))]).await;
        worker.sync_pass().await;
        {
            let facts = worker.facts.lock().unwrap();
            assert!(facts.last_successful_contact.is_some());
            assert_eq!(facts.pending_confirmed, Some(0));
        }

        // 2. Bounded transient 503 (!pass_stopped) retains confirmed pending count Some(1).
        let temp2 = tempfile::tempdir().unwrap();
        create_segment(&temp2, "120000_300", b"retryable");
        let (_server2, mut worker2) = test_worker(&temp2, vec![(503, json!({}))]).await;
        worker2.sync_pass().await;
        assert_eq!(worker2.facts.lock().unwrap().pending_confirmed, Some(1));

        // 3. Incompatible 404 sets pass_stopped and clears pending_confirmed to None.
        let temp3 = tempfile::tempdir().unwrap();
        create_segment(&temp3, "120000_300", b"old");
        let (_server3, mut worker3) = test_worker(&temp3, vec![(404, json!({}))]).await;
        worker3.sync_pass().await;
        assert_eq!(worker3.facts.lock().unwrap().pending_confirmed, None);
    }

    #[test]
    fn remove_held_segment_enforces_lock_toctou_symlinks_browser_tombstone_and_tmux_sidecars() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let base_dir = temp.path().to_path_buf();
        let captures_dir = base_dir.join("captures");
        let state_dir = base_dir.join("state");
        fs::create_dir_all(&captures_dir).unwrap();
        fs::create_dir_all(&state_dir).unwrap();
        let lock = Arc::new(tokio::sync::Mutex::new(()));
        let facts = Arc::new(Mutex::new(SyncFacts::default()));
        let segment_sources = Arc::new(Mutex::new(Vec::new()));

        // Seed a refused primary segment for lock-contention + TOCTOU tests.
        let refused = captures_dir.join("20261214/archon/120000_300");
        fs::create_dir_all(&refused).unwrap();
        fs::write(refused.join("screen.webm"), b"screen").unwrap();
        fs::write(
            refused.join(INGEST_RETRY_FILENAME),
            r#"{"identity_key":"jid","pairing_id":"pair","status_code":413,"refused":true}"#,
        )
        .unwrap();

        // Contention: lock held -> Err(Busy) and directory stays intact.
        {
            let _held = lock.try_lock().unwrap();
            assert_eq!(
                remove_held_segment(
                    &captures_dir,
                    &state_dir,
                    "20261214/archon/120000_300",
                    Some("jid"),
                    Some("pair"),
                    &lock,
                    None,
                    Some(&facts),
                    Some(&segment_sources),
                ),
                Err(RemoveHeldError::Busy)
            );
            assert!(refused.exists());
        }

        // TOCTOU: segment acquires valid ack before removal -> Err(NotHeld) and stays intact.
        let ack = create_test_ack(&refused, "120000_300", "jid", "pair");
        write_ack(&refused, &ack).unwrap();
        assert_eq!(
            remove_held_segment(
                &captures_dir,
                &state_dir,
                "20261214/archon/120000_300",
                Some("jid"),
                Some("pair"),
                &lock,
                None,
                Some(&facts),
                Some(&segment_sources),
            ),
            Err(RemoveHeldError::NotHeld)
        );
        assert!(refused.exists());

        // Path traversal, absolute path, and symlink rejection.
        let outside = temp.path().join("outside-target");
        fs::create_dir_all(&outside).unwrap();
        let sym_seg = captures_dir.join("20261214/archon/120100_300.failed");
        symlink(&outside, &sym_seg).unwrap();
        for bad_key in [
            "../outside-target",
            "/etc/passwd",
            "20261214/archon/120100_300.failed",
        ] {
            assert_eq!(
                remove_held_segment(
                    &captures_dir,
                    &state_dir,
                    bad_key,
                    Some("jid"),
                    Some("pair"),
                    &lock,
                    None,
                    None,
                    None,
                ),
                Err(RemoveHeldError::InvalidKey),
                "bad key must be rejected: {bad_key}"
            );
        }
        assert!(outside.exists());

        // Live unrefused, transient 5xx, and .incomplete are rejected as NotHeld.
        let live = captures_dir.join("20261214/archon/120200_300");
        fs::create_dir_all(&live).unwrap();
        fs::write(live.join("screen.webm"), b"ok").unwrap();
        let transient = captures_dir.join("20261214/archon/120300_300");
        fs::create_dir_all(&transient).unwrap();
        fs::write(transient.join("screen.webm"), b"ok").unwrap();
        fs::write(
            transient.join(INGEST_RETRY_FILENAME),
            r#"{"identity_key":"jid","pairing_id":"pair","status_code":503,"refused":false}"#,
        )
        .unwrap();
        let incomplete = captures_dir.join("20261214/archon/120400_300.incomplete");
        fs::create_dir_all(&incomplete).unwrap();
        for key in [
            "20261214/archon/120200_300",
            "20261214/archon/120300_300",
            "20261214/archon/120400_300.incomplete",
        ] {
            assert_eq!(
                remove_held_segment(
                    &captures_dir,
                    &state_dir,
                    key,
                    Some("jid"),
                    Some("pair"),
                    &lock,
                    None,
                    None,
                    None,
                ),
                Err(RemoveHeldError::NotHeld),
                "{key}"
            );
        }

        // Browser refused removal tombstones batch-evidence.jsonl before unlinking and refreshes custody.
        let browser_layout = crate::browser::custody::Layout::new(&base_dir);
        fs::create_dir_all(&browser_layout.root).unwrap();
        let browser_seg = captures_dir.join("20261214/_browser/120500_300");
        fs::create_dir_all(&browser_seg).unwrap();
        fs::write(
            browser_seg.join(crate::browser::PAGES_FILENAME),
            b"{\"url\":\"https://example.com\"}\n",
        )
        .unwrap();
        fs::write(
            browser_seg.join(crate::browser::custody::PERIOD_FILE),
            br#"{"period_id":"pending","created_at_ms":1000}"#,
        )
        .unwrap();
        fs::write(
            browser_seg.join(crate::browser::custody::RECEIPTS_FILE),
            b"{\"inst\":\"inst-1\",\"batch_id\":\"b1\",\"end\":30,\"at_ms\":1000}\n",
        )
        .unwrap();
        fs::write(
            browser_seg.join(INGEST_RETRY_FILENAME),
            r#"{"identity_key":"jid","pairing_id":"pair","status_code":413,"refused":true}"#,
        )
        .unwrap();
        let custody = Arc::new(Mutex::new(
            crate::browser::custody::Custody::open(browser_layout.clone(), jiff::Timestamp::now())
                .unwrap(),
        ));
        remove_held_segment(
            &captures_dir,
            &state_dir,
            "20261214/_browser/120500_300",
            Some("jid"),
            Some("pair"),
            &lock,
            Some(&custody),
            Some(&facts),
            Some(&segment_sources),
        )
        .unwrap();
        assert!(!browser_seg.exists());
        assert!(
            browser_layout.root.join("batch-evidence.jsonl").exists(),
            "browser removal must tombstone batch-evidence.jsonl"
        );
        assert_eq!(custody.lock().unwrap().facts(None, false).held_bytes, 0);

        // Terminal .failed removes <stem>.failed.meta; refused terminal dir removes sibling .zone.json.
        let tmux_dir = captures_dir.join("20261214/_tmux");
        let tmux_failed = tmux_dir.join("120600_300.failed");
        fs::create_dir_all(&tmux_failed).unwrap();
        let failed_meta = tmux_dir.join("120600_300.failed.meta");
        fs::write(&failed_meta, b"{}").unwrap();
        remove_held_segment(
            &captures_dir,
            &state_dir,
            "20261214/_tmux/120600_300.failed",
            Some("jid"),
            Some("pair"),
            &lock,
            None,
            Some(&facts),
            Some(&segment_sources),
        )
        .unwrap();
        assert!(!tmux_failed.exists());
        assert!(!failed_meta.exists());

        let tmux_refused = tmux_dir.join("120700_300");
        fs::create_dir_all(&tmux_refused).unwrap();
        fs::write(tmux_refused.join("tmux.jsonl"), b"{}\n").unwrap();
        fs::write(
            tmux_refused.join(INGEST_RETRY_FILENAME),
            r#"{"identity_key":"jid","pairing_id":"pair","status_code":400,"refused":true}"#,
        )
        .unwrap();
        let zone_meta = tmux_dir.join("120700_300.zone.json");
        fs::write(&zone_meta, b"{}").unwrap();
        remove_held_segment(
            &captures_dir,
            &state_dir,
            "20261214/_tmux/120700_300",
            Some("jid"),
            Some("pair"),
            &lock,
            None,
            Some(&facts),
            Some(&segment_sources),
        )
        .unwrap();
        assert!(!tmux_refused.exists());
        assert!(!zone_meta.exists());
        assert!(collect_held_segments(&captures_dir, Some("jid"), Some("pair")).is_empty());
    }

    #[test]
    fn health_and_facts_runs_waiting_sources_once_and_matches_separate_calls() {
        use crate::terminal::takeover_state::{self, Continuity, Phase, RootRecord, TakeoverState};

        let temp = tempfile::tempdir().unwrap();
        let legacy_root = temp.path().join("legacy");
        let mut roots = std::collections::BTreeMap::new();
        roots.insert(
            legacy_root.clone(),
            RootRecord {
                recovered: true,
                problem: None,
                held: 0,
                problem_paths: Vec::new(),
                waiting: 4,
            },
        );
        let takeover = TakeoverState {
            phase: Phase::Done,
            data_roots: vec![legacy_root],
            roots,
            continuity: Some(Continuity::Adopted),
            ..TakeoverState::default()
        };
        takeover_state::save(temp.path(), &takeover).unwrap();

        let make_sampler = |imports: crate::import::ImportHandle| {
            let link_facts = crate::private_link::LinkFacts::default();
            link_facts.publish(crate::private_link::LinkFact::CarrierProven);
            link_facts.publish(crate::private_link::LinkFact::ObserverRegistered);
            let facts = Arc::new(Mutex::new(SyncFacts {
                last_successful_contact: Some(100.0),
                last_successful_sync: Some(100.0),
                pending_confirmed: Some(3),
                ..SyncFacts::default()
            }));
            let waiting_sources = WaitingSourcesRegistry::default();
            waiting_sources.attach_sources(
                crate::obsidian::ObsidianHandle::default(),
                crate::screenshots::ScreenshotsHandle::default(),
                crate::folders::FoldersHandle::default(),
                None,
            );
            SyncSampler {
                imports,
                facts,
                clock: Arc::new(crate::test_support::MutableClock::new(100.0, 100.0)),
                stale_threshold: 600.0,
                poison_reports: Arc::new(AtomicUsize::new(0)),
                link_facts,
                presenter: Arc::default(),
                fresh_check: FreshCheck::default(),
                state_dir: Some(temp.path().to_path_buf()),
                transfer_activity: None,
                waiting_sources,
                segment_sources: Arc::new(Mutex::new(Vec::new())),
                legacy_refused: Arc::new(Mutex::new(HashSet::new())),
            }
        };

        // Case 1: normal imports with populated waiting_sources.
        let combined_sampler = make_sampler(crate::import::ImportHandle::default());
        let ref_sampler = make_sampler(crate::import::ImportHandle::default());
        let (health_one, facts_one) = combined_sampler.health_and_facts();
        assert_eq!(combined_sampler.waiting_sources.test_sample_count(), 1);
        let ref_health = ref_sampler.health();
        let ref_facts = ref_sampler.facts();
        assert_eq!(ref_sampler.waiting_sources.test_sample_count(), 2);
        assert_eq!(health_one, ref_health);
        assert_eq!(facts_one, ref_facts);
        assert_eq!(facts_one.waiting_sources, vec!["terminal".to_owned()]);
        assert_eq!(facts_one.total_confirmed_waiting(), Some(7));

        // Case 2: imports.store_error == true clears facts.pending_confirmed AFTER deriving health.
        let err_combined = make_sampler(crate::import::ImportHandle::failed_for_test());
        let err_ref = make_sampler(crate::import::ImportHandle::failed_for_test());
        let (err_health_one, err_facts_one) = err_combined.health_and_facts();
        assert_eq!(err_combined.waiting_sources.test_sample_count(), 1);
        let err_ref_health = err_ref.health();
        let err_ref_facts = err_ref.facts();
        assert_eq!(err_health_one, err_ref_health);
        assert_eq!(err_facts_one, err_ref_facts);
        assert_eq!(err_facts_one.pending_confirmed, None);
        assert_eq!(err_health_one.waiting_count, Some(7));
        assert_eq!(err_facts_one.waiting_sources, vec!["terminal".to_owned()]);
    }

    #[test]
    fn sampler_and_health_and_facts_surface_refused_sources_and_persist_flags() {
        use crate::terminal::takeover_state::{self, Continuity, Phase, RootRecord, TakeoverState};

        let make_connected_sampler =
            |state_dir: Option<PathBuf>,
             imports: crate::import::ImportHandle,
             has_held_segments: bool| {
                let link_facts = crate::private_link::LinkFacts::default();
                link_facts.publish(crate::private_link::LinkFact::CarrierProven);
                link_facts.publish(crate::private_link::LinkFact::ObserverRegistered);
                let facts = Arc::new(Mutex::new(SyncFacts {
                    last_successful_contact: Some(100.0),
                    last_successful_sync: Some(100.0),
                    pending_confirmed: Some(0),
                    has_held_segments,
                    link_epoch: Some(crate::sync_health::ProcessEpoch::for_test(7)),
                    ..SyncFacts::default()
                }));
                SyncSampler {
                    imports,
                    facts,
                    clock: Arc::new(crate::test_support::MutableClock::new(100.0, 100.0)),
                    stale_threshold: 600.0,
                    poison_reports: Arc::new(AtomicUsize::new(0)),
                    link_facts,
                    presenter: Arc::default(),
                    fresh_check: FreshCheck::default(),
                    state_dir,
                    transfer_activity: None,
                    waiting_sources: WaitingSourcesRegistry::default(),
                    segment_sources: Arc::new(Mutex::new(Vec::new())),
                    legacy_refused: Arc::new(Mutex::new(HashSet::new())),
                }
            };

        // 1. Held segments set has_refused and strip up-to-date in BOTH sample() and health_and_facts(),
        //    and persist has_refused to sync_health.json.
        let temp = tempfile::tempdir().unwrap();
        let sampler = make_connected_sampler(
            Some(temp.path().to_path_buf()),
            crate::import::ImportHandle::default(),
            true,
        );
        let (h1, _) = sampler.sample();
        let (h2, f2) = sampler.health_and_facts();
        assert!(h1.has_refused);
        assert_eq!(h1, h2);
        assert!(f2.has_refused);
        assert_eq!(h1.sync_line, text!("linux.health.syncconnected"));
        let persisted = crate::sync_health::load_facts(temp.path());
        assert!(persisted.has_held_segments);
        assert!(persisted.has_refused);

        // Clearing has_held_segments clears has_refused and restores up-to-date.
        sampler.facts.lock().unwrap().has_held_segments = false;
        let (h_clear, f_clear) = sampler.health_and_facts();
        assert!(!h_clear.has_refused);
        assert!(!f_clear.has_refused);
        assert_eq!(h_clear.sync_line, text!("linux.health.syncuptodate"));
        assert!(!crate::sync_health::load_facts(temp.path()).has_refused);

        // 2. Ordinary imports: store_error and needs_attention both set has_refused.
        for imports in [
            crate::import::ImportHandle::failed_for_test(),
            crate::import::ImportHandle::with_attention_for_test(),
        ] {
            let s = make_connected_sampler(None, imports, false);
            assert!(s.sample().0.has_refused);
            assert!(s.health_and_facts().0.has_refused);
        }

        // 3. Obsidian: aside_count > 0 or too_large > 0 sets has_refused; State::Off clears it.
        for (state, aside_count, too_large, expected) in [
            (crate::obsidian::State::On, 1, 0, true),
            (crate::obsidian::State::On, 0, 2, true),
            (crate::obsidian::State::Off, 1, 2, false),
            (crate::obsidian::State::On, 0, 0, false),
        ] {
            let s = make_connected_sampler(None, crate::import::ImportHandle::default(), false);
            s.waiting_sources.attach_sources(
                crate::obsidian::ObsidianHandle::with_status(crate::obsidian::Status {
                    state,
                    vault: Some("Notes".into()),
                    warning: None,
                    last_checked_ms: None,
                    waiting: 0,
                    sealed_waiting: 0,
                    first_sync: None,
                    not_on_device: 0,
                    too_large,
                    aside_count,
                    attention: None,
                }),
                crate::screenshots::ScreenshotsHandle::default(),
                crate::folders::FoldersHandle::default(),
                None,
            );
            assert_eq!(s.sample().0.has_refused, expected);
            assert_eq!(s.health_and_facts().0.has_refused, expected);
        }

        // 4. Screenshots: cant_come_in > 0 or cant_read > 0 sets has_refused; Mode::Off clears it.
        for (mode, cant_come_in, cant_read, expected) in [
            (crate::screenshots::Mode::On, 1, 0, true),
            (crate::screenshots::Mode::On, 0, 1, true),
            (crate::screenshots::Mode::Off, 1, 1, false),
            (crate::screenshots::Mode::On, 0, 0, false),
        ] {
            let s = make_connected_sampler(None, crate::import::ImportHandle::default(), false);
            s.waiting_sources.attach_sources(
                crate::obsidian::ObsidianHandle::default(),
                crate::screenshots::ScreenshotsHandle::with_document(
                    crate::screenshots::ScreenshotsDocument {
                        mode,
                        cant_come_in,
                        cant_read,
                        ..Default::default()
                    },
                ),
                crate::folders::FoldersHandle::default(),
                None,
            );
            assert_eq!(s.sample().0.has_refused, expected);
            assert_eq!(s.health_and_facts().0.has_refused, expected);
        }

        // 5. Folders: FolderWaitingSnapshot { has_refused: true } sets has_refused.
        let s_folders = make_connected_sampler(None, crate::import::ImportHandle::default(), false);
        s_folders.waiting_sources.attach_sources(
            crate::obsidian::ObsidianHandle::default(),
            crate::screenshots::ScreenshotsHandle::default(),
            crate::folders::FoldersHandle::with_waiting_snapshot(
                crate::folders::engine::FolderWaitingSnapshot {
                    has_refused: true,
                    ..Default::default()
                },
            ),
            None,
        );
        assert!(s_folders.sample().0.has_refused);
        assert!(s_folders.health_and_facts().0.has_refused);

        // 6. Legacy terminal takeover: legacy_refused, record.held, problem_paths, record.problem.
        let takeover_dir = tempfile::tempdir().unwrap();
        let legacy_root = takeover_dir.path().join("legacy");
        let refused_seg = legacy_root.join("20260101/_tmux/101500_300");
        fs::create_dir_all(&refused_seg).unwrap();
        let write_takeover = |record: RootRecord| {
            let mut roots = std::collections::BTreeMap::new();
            roots.insert(legacy_root.clone(), record);
            takeover_state::save(
                takeover_dir.path(),
                &TakeoverState {
                    phase: Phase::Done,
                    data_roots: vec![legacy_root.clone()],
                    roots,
                    continuity: Some(Continuity::Adopted),
                    ..TakeoverState::default()
                },
            )
            .unwrap();
        };
        write_takeover(RootRecord {
            recovered: true,
            problem: None,
            held: 0,
            problem_paths: Vec::new(),
            waiting: 1,
        });
        let s_legacy = make_connected_sampler(
            Some(takeover_dir.path().to_path_buf()),
            crate::import::ImportHandle::default(),
            false,
        );
        s_legacy
            .legacy_refused
            .lock()
            .unwrap()
            .insert(refused_seg.clone());
        assert!(s_legacy.sample().0.has_refused);
        assert!(s_legacy.health_and_facts().0.has_refused);

        // Pruning after removing the directory clears legacy_refused.
        fs::remove_dir_all(&refused_seg).unwrap();
        crate::sync::takeover_pass::prune_legacy_refused(
            &s_legacy.legacy_refused,
            std::slice::from_ref(&legacy_root),
        );
        assert!(s_legacy.legacy_refused.lock().unwrap().is_empty());

        for record in [
            RootRecord {
                recovered: true,
                problem: None,
                held: 1,
                problem_paths: Vec::new(),
                waiting: 0,
            },
            RootRecord {
                recovered: true,
                problem: None,
                held: 0,
                problem_paths: vec![legacy_root.join("bad")],
                waiting: 0,
            },
            RootRecord {
                recovered: false,
                problem: Some("unreadable".into()),
                held: 0,
                problem_paths: Vec::new(),
                waiting: 0,
            },
        ] {
            write_takeover(record);
            assert!(s_legacy.sample().0.has_refused);
            assert!(s_legacy.health_and_facts().0.has_refused);
        }

        // 7. Coding-agent sessions: enabled && pending == 0 && error -> has_refused.
        let reg = WaitingSourcesRegistry::default();
        let empty_refused = Arc::new(Mutex::new(HashSet::new()));
        assert!(
            reg.sample_with_agent_sessions(
                0,
                None,
                &empty_refused,
                &[("claude_code", 0), ("codex", 0)],
                &[("claude_code", "needs_attention")],
            )
            .has_refused
        );
        assert!(
            !reg.sample_with_agent_sessions(
                0,
                None,
                &empty_refused,
                &[("claude_code", 2), ("codex", 0)],
                &[("claude_code", "needs_attention")],
            )
            .has_refused
        );
        assert!(
            !reg.sample_with_agent_sessions(
                0,
                None,
                &empty_refused,
                &[("claude_code", 0), ("codex", 0)],
                &[("claude_code", "on")],
            )
            .has_refused
        );
    }

    #[test]
    fn held_segment_remover_updates_has_held_segments_on_sync_facts() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().to_path_buf(),
            ..Config::default()
        };
        let captures_dir = config.captures_dir();
        let failed = captures_dir.join("20260101/archon/101500_300.failed");
        fs::create_dir_all(&failed).unwrap();
        fs::write(failed.join("screen.webm"), b"bad").unwrap();

        let facts = Arc::new(Mutex::new(SyncFacts {
            has_held_segments: true,
            ..SyncFacts::default()
        }));
        let remover = HeldSegmentRemover::new(
            Arc::new(tokio::sync::Mutex::new(())),
            None,
            Arc::clone(&facts),
            Arc::new(Mutex::new(Vec::new())),
        );
        remover
            .remove(&config, "20260101/archon/101500_300.failed")
            .unwrap();
        assert!(!facts.lock().unwrap().has_held_segments);
        assert!(!crate::sync_health::load_facts(&config.state_dir()).has_held_segments);
    }

    #[tokio::test]
    async fn exact_browser_removal_survives_restart_without_resend() {
        let temp = tempfile::tempdir().unwrap();
        let (server, mut worker) = test_worker(&temp, Vec::new()).await;
        persist_test_credential(&temp, &server);
        let segment = browser_period(&temp);
        let open = || {
            crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(temp.path()),
                jiff::Timestamp::now(),
            )
        };
        worker.browser_custody = Some(Arc::new(Mutex::new(open().unwrap())));
        server.enqueue_response(500, json!({"status":"failed","reason_code":"segment_removed","error":"this segment is being removed"}).to_string());
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
        assert!(!segment.exists());
        worker.browser_custody = Some(Arc::new(Mutex::new(open().unwrap())));
        worker.sync_pass().await;
        assert_eq!(upload_hits(&server), 1);
    }

    #[tokio::test]
    async fn browser_upload_excludes_unreceipted_files_and_symlinks() {
        for link in [true, false] {
            let temp = tempfile::tempdir().unwrap();
            let (server, mut worker) = test_worker(&temp, Vec::new()).await;
            persist_test_credential(&temp, &server);
            let segment = browser_period(&temp);
            let mut c = crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(temp.path()),
                jiff::Timestamp::now(),
            )
            .unwrap();
            let extra = segment.join("unrelated");
            if link {
                std::os::unix::fs::symlink(segment.join(crate::browser::PAGES_FILENAME), extra)
                    .unwrap();
            } else {
                fs::write(extra, b"unrelated").unwrap();
            }
            assert!(!c.reserve_upload(&segment));
            worker.browser_custody = Some(Arc::new(Mutex::new(c)));
            worker.sync_pass().await;
            assert_eq!(upload_hits(&server), 0);
            assert!(segment.join(crate::browser::PAGES_FILENAME).exists());
        }
    }
}
