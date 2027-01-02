// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Stateful multi-folder engine: recursive complete-listing walks, sorting,
//! five-minute windows, note net-edit tracking, one-hour document revision
//! cool-down, rename matching, delete-before-send, pause-without-skipping,
//! and pairing-safe durable state (`state/folders/ledger.json`).
//!
//! Zero journal identity is stored in `ledger.json`.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use solstone_folder_sync::files::{
    ListingError, is_placeholder, settled, sha256_hex, visit_directory,
};
use solstone_folder_sync::photo_contract::{
    CollectionWantedItem, FolderInterpretation, FolderPhotoConfigureRequest,
    FolderPhotoScanBatchRequest, FolderPhotoScanChangesRequest, FolderPhotoScanFinishRequest,
    FolderPhotoScanStartRequest, FolderPhotoStatusRequest, MetaPhotoUpload, MetadataAck,
    PhotoCollectionRef, PhotoCollectionStatus, PixelReceiptAck, RangeSpec, WantedNonCopyStatus,
};
use solstone_folder_sync::photo_metadata::{
    SUPPORTED_STILL_EXTENSIONS, is_photo_library_package_dir,
};
use solstone_folder_sync::photo_sync::{
    PHOTO_STATUS_REFRESH_INTERVAL_MS, PhotoFolderState, PhotoIoCounters, PhotoMetadataProbeRequest,
    PhotoMetadataProbeResult, PreOptInEntry, WalkedPhotoFile, WantedPhotoPrep,
};
use solstone_folder_sync::software_packages::{
    ImmediateDirClass, classify_immediate_dir, detect_tree_packages, is_silent_cache_dir_name,
    merge_package_prefixes, path_in_prefix, path_under_prefixes,
};
use solstone_vault::{Clock, Window};

use crate::private_file::atomic_write_bytes;
use crate::screenshots::Span;
use crate::screenshots::proof::{self, Recents};

use super::classify::{
    OverlapOutcome, classify_file, could_be_content_for_photo_path, detect_overlap_canonical,
    expected_mount_kind, folder_label, folder_name, is_junk_entry, is_partial_download,
    normalize_path,
};
use super::local::{self, FileCheck, StagedRead};
use super::metadata::{
    collect_metadata, collect_metadata_without_xattrs, extension_lower, origin_domain,
    read_xdg_origin_url, read_xdg_referrer_url, system_time_ms,
};
use super::types::{
    ActivityVerb, BackfillEstimate, DeliveryMode, EstimateItem, FacetOption, FileKind,
    FolderAttention, FolderKinds, FolderMode, FolderSummary, FoldersDocument, MountHoldReason,
    OverlapTarget, PathCheckResult, PlatformMetadata, PreviewSummary, SupportedList,
};

const LEDGER_FILE: &str = "ledger.json";
/// There while a journal was paired and the saved list doesn't have it yet.
const SETUP_OWED_FILE: &str = "setup-owed";
const MOUNT_STAGE_DIR: &str = "mount_stage";
const PHOTOS_STATE_DIR: &str = "photos";
const LEDGER_VERSION: u32 = 1;
const LEFT_NAMES_KEPT: usize = 10_000;
const SETTLE_MS: i64 = 2_000;
/// Maximum interval between idle `ledger.json` checkpoints advancing only
/// `Inventory::through` (matching the five-minute segment window; clean
/// shutdown flushes any newer in-memory `through` immediately).
const INVENTORY_THROUGH_CHECKPOINT_MS: i64 = 300_000;
const DAY_MS: i64 = 86_400_000;
const RETRY_MS: [i64; 4] = [30_000, 120_000, 600_000, 1_800_000];
const PHOTO_SCAN_BUSY_BACKOFF_MS: i64 = 15_000;
/// Maximum non-local mount files read per check pass (newest first).
pub const MAX_MOUNT_READS_PER_CHECK: usize = 16;
/// Wall-clock budget for one check pass of non-local mount reads.
pub const MOUNT_CHECK_BUDGET: Duration = Duration::from_secs(20);
/// Minimum interval between consecutive remote-mount read batches while files remain.
pub const MOUNT_BATCH_CADENCE_MS: i64 = 10_000;
/// Backoff after a non-local mount read error or timeout before trying again.
pub const MOUNT_FAILURE_BACKOFF_MS: i64 = 120_000;
/// Set-aside duration for one failing non-local file so it cannot stall the rest.
pub const MOUNT_FILE_SET_ASIDE_MS: i64 = 30 * 60 * 1000;
/// Cap on staged remote content files waiting on disk before draining to the journal.
pub const MAX_STAGED_MOUNT_FILES: usize = 16;
/// Cap on staged remote content bytes waiting on disk before draining to the journal.
pub const MAX_STAGED_MOUNT_BYTES: u64 = 128 * 1024 * 1024;
/// Maximum companion content files per protocol-v3 folder segment upload
/// (64 files total including the activity JSONL).
pub const MAX_UPLOAD_CONTENT_PARTS: usize = 63;
/// Maximum preview items sent to `POST /app/devices/ingest/folder/estimate`.
pub const MAX_ESTIMATE_ITEMS: usize = 50_000;

fn is_false(value: &bool) -> bool {
    !*value
}

/// Host conditions that hold non-local mount content reads until cleared.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HostReadConditions {
    pub sleeping: bool,
    pub metered: bool,
    pub power_saver: bool,
}

impl HostReadConditions {
    #[must_use]
    pub fn hold_reason(self) -> Option<MountHoldReason> {
        if self.sleeping {
            Some(MountHoldReason::Sleeping)
        } else if self.metered {
            Some(MountHoldReason::Metered)
        } else if self.power_saver {
            Some(MountHoldReason::PowerSaver)
        } else {
            None
        }
    }
}

/// Callback notified with a unique item identity when a folder item is taken in.
pub type IntakeHook = Arc<dyn Fn(&str) + Send + Sync>;

/// What is waiting for the engine while it reads files.
#[derive(Clone, Copy, Debug, Default)]
pub struct CalledAway {
    /// A choice, or anything else the owner asked for.
    pub command: bool,
    pub quitting: bool,
}

pub type CalledAwayHook = Arc<dyn Fn() -> CalledAway + Send + Sync>;

/// One event inside a ready five-minute folder segment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PendingEvent {
    pub id: String,
    pub rel_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_path: Option<String>,
    pub verb: ActivityVerb,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub already_there: Option<bool>,
    pub kind: FileKind,
    pub delivery: DeliveryMode,
    pub event_ms: i64,
    #[serde(default)]
    pub observed_ms: i64,
    pub offset_s: i32,
    pub window: Window,
    pub window_end_ms: i64,
    pub metadata: PlatformMetadata,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
    /// Note text when `kind == FileKind::Note` and `delivery == DeliveryMode::Content`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_payload: Option<String>,
    #[serde(default)]
    pub note_is_diff: bool,
    #[serde(default)]
    pub is_revision: bool,
    #[serde(default)]
    pub backfill: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<i64>,
    #[serde(default)]
    pub tries: u32,
    /// Filename of a locally staged copy read once from a non-local mount under
    /// the owner's choice, under `state_dir/mount_stage/<folder_id>/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staged_file: Option<String>,
    /// True when content was read from a non-local mount under owner permission.
    #[serde(default, skip_serializing_if = "is_false")]
    pub from_mount_read: bool,
}

/// Durable per-file record held per configured folder.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TrackedFile {
    pub rel_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inode: Option<(u64, u64)>,
    pub size_bytes: u64,
    pub mtime_ns: i128,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
    pub kind: FileKind,
    pub delivery: DeliveryMode,
    /// True once the journal acknowledged this file (so a later local deletion
    /// emits `removed` rather than silently dropping).
    #[serde(default)]
    pub delivered_to_journal: bool,
    /// True when the file existed before `span_from_ms` and was intentionally
    /// excluded by the owner's range choice.
    #[serde(default)]
    pub excluded_before_span: bool,
    /// True when a previously delivered file fell under a left-out software
    /// package. Kept so turning software packages back on will not re-queue
    /// unchanged files as duplicates, while never emitting `removed`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub excluded_software_package: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sent_hash: Option<String>,
    /// Baseline note text last sent/acknowledged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_note_text: Option<String>,
    /// The time of the last note change the journal acknowledged. It ignores a
    /// change older than the one it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_note_ms: Option<i64>,
    /// When an already-delivered document or transcript was last saved with a
    /// new hash, waiting for the one-hour cool-down before emitting a revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_revision_save_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_revision_hash: Option<String>,
}

impl TrackedFile {
    /// Lists saved before `last_note_ms` have only the file time that was sent.
    fn fill_last_note_ms(&mut self) {
        if self.kind == FileKind::Note && self.delivered_to_journal && self.last_note_ms.is_none() {
            self.last_note_ms = i64::try_from(self.mtime_ns / 1_000_000).ok();
        }
    }
}

/// Durable record for one configured folder.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FolderRecord {
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub label: String,
    pub mode: FolderMode,
    #[serde(default)]
    pub returning: bool,
    #[serde(default)]
    pub pause_during_setup: bool,
    #[serde(default)]
    pub kinds: FolderKinds,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facet: Option<FacetOption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap: Option<OverlapTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_from_ms: Option<i64>,
    #[serde(default)]
    pub folder_seen: bool,
    #[serde(default)]
    pub inventory: solstone_folder_sync::arrival::Inventory,
    #[serde(default)]
    pub files: BTreeMap<String, TrackedFile>,
    #[serde(default)]
    pub pending: Vec<PendingEvent>,
    #[serde(default)]
    pub backfill_total: u64,
    #[serde(default)]
    pub backfill_done: u64,
    #[serde(default)]
    pub items_taken_in: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_taken_in_ms: Option<i64>,
    #[serde(default)]
    pub fallback_to_details: u64,
    #[serde(skip)]
    pub attention: Option<FolderAttention>,
    #[serde(skip)]
    pub last_checked_ms: Option<i64>,
    #[serde(skip)]
    pub cant_read: u64,
    #[serde(default)]
    pub limited_mount: bool,
    /// Owner's opt-in to read eligible file contents from cloud/userspace mounts.
    /// Defaults to off and is omitted from disk unless turned on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_mount_contents: Option<bool>,
    /// Whether the folder root was observed as a mountpoint (`dev != parent.dev`
    /// or different mount id). Preserved while unmounted so an empty mountpoint
    /// on the parent filesystem never reports tracked files as removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_is_mountpoint: Option<bool>,
    /// Kernel `f_type` magic of the folder root when last seen healthy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_fs_type: Option<u32>,
    /// Relative paths of subdirectories observed as submounts.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub mounted_subdirs: BTreeSet<String>,
    #[serde(skip)]
    pub preview: Option<PreviewSummary>,
    #[serde(skip)]
    pub mount_candidates: Vec<MountCandidate>,
    #[serde(skip)]
    pub mount_waiting: u64,
    #[serde(skip)]
    pub mount_waiting_bytes: u64,
    #[serde(skip)]
    pub mount_backoff_until_ms: Option<i64>,
    #[serde(skip)]
    pub timeout_streak: u8,
    #[serde(skip)]
    pub mount_file_set_aside: BTreeMap<String, i64>,
    #[serde(skip)]
    pub last_mount_batch_ms: Option<i64>,
    /// Owner opt-in to the shared folder-photo selection path. Omitted on disk
    /// for pre-existing legacy folders until opted in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_path_opted_in: Option<bool>,
    /// Owner-chosen interpretation for shared folder photo selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_interpretation: Option<FolderInterpretation>,
    /// Prospective originals retention choice. Defaults to off (`None`) and is
    /// omitted from disk unless explicitly turned on (`Some(true)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_originals: Option<bool>,
    /// Whether the owner explicitly opted into historical photo selection for
    /// this folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_history_opted_in: Option<bool>,
    /// When a note or document last left a name, for the names the journal has seen
    /// one leave. It skips a change with a time it has already had.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub left_names: BTreeMap<String, i64>,
    #[serde(skip)]
    pub last_walk_complete: bool,
    /// Owner opt-in to include software packages (toolkits, code libraries,
    /// build output). Defaults to off (`None` on disk) and is omitted unless
    /// explicitly turned on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_software_packages: Option<bool>,
    /// Sorted relative paths of non-empty software packages left out on the last look.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_packages: Vec<String>,
    /// Silent caches (`__pycache__`) and empty excluded packages left out on the last look.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silent_excluded_packages: Vec<String>,
    /// Previously excluded software-package prefixes uncovered when turning
    /// `include_software_packages` ON; held until their first complete settled
    /// pass so `span_from_ms` and `already_there: true` apply.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub software_span_prefixes: BTreeSet<String>,
    /// True after flipping `include_software_packages` OFF until the follow-up
    /// check finishes (on success or error).
    #[serde(skip)]
    pub software_packages_rechecking: bool,
    /// Relative paths of files whose content was refused, skipped, or permanently
    /// rejected by the journal and have not since gone in, changed, or left.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub refused_files: BTreeSet<String>,
    /// Files seen on a non-local mount and not read yet, by relative path. Unlike
    /// `mount_candidates` it is still here after a restart and while the mount is away.
    /// It counts only while the owner has reading on.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub mount_unread: BTreeSet<String>,
}

impl FolderRecord {
    // Confirmed changes follow a new pairing while the owner chooses its history.
    fn can_deliver_changes(&self) -> bool {
        self.attention.is_none()
            && (self.mode == FolderMode::On
                || (self.mode == FolderMode::SettingUp && !self.pause_during_setup))
    }

    #[must_use]
    pub fn reads_mount_contents(&self) -> bool {
        self.read_mount_contents == Some(true)
    }

    #[must_use]
    pub fn includes_software_packages(&self) -> bool {
        self.include_software_packages == Some(true)
    }

    #[must_use]
    pub fn uses_shared_photo_path(&self, journal_supports_folder_photos: bool) -> bool {
        journal_supports_folder_photos && self.photo_path_opted_in == Some(true)
    }

    #[must_use]
    pub fn interpretation(&self) -> FolderInterpretation {
        self.photo_interpretation
            .unwrap_or(FolderInterpretation::Mixed)
    }

    #[must_use]
    pub fn keeps_originals(&self) -> bool {
        self.keep_originals == Some(true)
    }
}

/// One non-local, content-eligible file discovered during a metadata walk that
/// awaits a bounded read when the owner permits reading from the mount.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MountCandidate {
    pub rel_path: String,
    pub inode: Option<(u64, u64)>,
    pub size_bytes: u64,
    pub mtime_ns: i128,
    pub metadata: PlatformMetadata,
    pub is_screenshot_from_recents: bool,
    pub is_backfill: bool,
    pub is_revision: bool,
}

/// Plan of pending paths to check (metadata-only) outside the engine lock before
/// building a `SegmentDelivery`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeliveryCheckPlan {
    pub folder_id: String,
    pub folder_root: PathBuf,
    pub window: Window,
    pub paths: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
struct Ledger {
    v: u32,
    #[serde(default)]
    folders: Vec<FolderRecord>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pending_photo_turn_offs: BTreeSet<String>,
}

/// One staged five-minute segment ready to send to the journal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SegmentDelivery {
    pub folder_id: String,
    pub folder_name: String,
    pub folder_root: PathBuf,
    pub facet: Option<String>,
    pub kinds: FolderKinds,
    pub window: Window,
    pub events: Vec<PendingEvent>,
    pub content_files: Vec<StagedContentFile>,
    // Original queue entries for files sent as details because they weren't resident.
    pub(crate) projected: HashMap<String, PendingEvent>,
}

/// One content file included in a `SegmentDelivery`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StagedContentFile {
    pub event_id: String,
    pub rel_path: String,
    pub kind: FileKind,
    pub content_hash: Option<String>,
    pub note_payload: Option<String>,
    pub note_is_diff: bool,
    pub is_revision: bool,
    pub needs_image_convert: bool,
    /// Pre-staged local file read once from a non-local mount under owner choice.
    pub staged_path: Option<PathBuf>,
}

/// Outcome of delivering one five-minute segment to the journal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeliveryOutcome {
    /// Segment accepted (`ok`, `duplicate`, `collision`, or `segment_removed`).
    Delivered,
    /// Acknowledged activity, with event IDs for refused bytes and local conversion skips.
    DeliveredWithDetails {
        refused: BTreeSet<String>,
        skipped: BTreeSet<String>,
    },
    /// Only these event IDs were refused. Other events may have been seen before.
    Refused(BTreeSet<String>),
    /// Permanent contract rejection (`400 folder_invalid`): drop malformed batch.
    InvalidPermanent,
    /// Transient failure, offline, `503 journal_read_failed`, or `400 folder_ahead`:
    /// retry with backoff.
    Hold,
}

/// Context of other configured sources used for overlap detection.
#[derive(Clone, Debug, Default)]
pub struct OverlapContext {
    pub obsidian: Option<(PathBuf, String)>,
    pub screenshots: Option<(PathBuf, String)>,
}

/// Unifies the PNG file stamp across folders and screenshots engines.
pub type PngStamp = proof::FileStamp;

type RecentsStamp = (u64, u64, u64, SystemTime);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct IgnoredEntry {
    inode: Option<(u64, u64)>,
    size_bytes: u64,
    exact_mtime_ns: i128,
    is_screenshot: bool,
    kinds: FolderKinds,
    supported_gen: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WalkedFile {
    pub resident: bool,
    pub rel_path: String,
    pub inode: Option<(u64, u64)>,
    /// The number with the time it was given out, which no other file ever has.
    pub lasting_id: Option<(u64, u64)>,
    pub size_bytes: u64,
    pub mtime_ns: i128,
    pub exact_mtime_ns: i128,
    pub metadata: PlatformMetadata,
    pub is_screenshot: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WalkOutcome {
    pub limited_mount: bool,
    pub root_is_mountpoint: bool,
    pub root_fs_type: Option<u32>,
    pub root_resident: bool,
    pub seen_dirs: BTreeSet<String>,
    pub mounted_subdirs: BTreeSet<String>,
    pub unreachable_prefixes: BTreeSet<String>,
    pub excluded_packages: Vec<String>,
    pub silent_excluded_packages: Vec<String>,
    pub retire_prefixes: Vec<String>,
    pub files: Vec<WalkedFile>,
    pub unreadable: u64,
    pub deferred_partials: usize,
    pub complete: bool,
    pub png_marks_probed: Vec<(PngStamp, bool)>,
    pub png_marks_cached: Vec<(PngStamp, bool)>,
    #[cfg(test)]
    pub png_mark_disk_probes: usize,
    #[cfg(test)]
    pub xattr_probes: usize,
}

fn prefix_overlaps_blocked(prefix: &str, blocked: &BTreeSet<String>) -> bool {
    blocked
        .iter()
        .any(|b| path_in_prefix(prefix, b) || path_in_prefix(b, prefix))
}

/// Merge fresh walk exclusions with previously-excluded prefixes that overlap
/// downed submounts or unreachable directories, returning
/// `(excluded_packages, silent_excluded_packages, effective_retire)`.
fn reconcile_excluded_packages(
    folder: &FolderRecord,
    walk: &WalkOutcome,
    blocked_prefixes: &BTreeSet<String>,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut next_excluded = walk.excluded_packages.clone();
    let mut next_silent = walk.silent_excluded_packages.clone();
    if !blocked_prefixes.is_empty() {
        for prev in &folder.excluded_packages {
            if prefix_overlaps_blocked(prev, blocked_prefixes) {
                next_excluded.push(prev.clone());
            }
        }
        for prev in &folder.silent_excluded_packages {
            if prefix_overlaps_blocked(prev, blocked_prefixes) {
                next_silent.push(prev.clone());
            }
        }
        next_excluded = merge_package_prefixes(next_excluded);
        next_silent.retain(|p| !path_under_prefixes(p, &next_excluded));
        next_silent = merge_package_prefixes(next_silent);
    }
    let mut retire = walk.retire_prefixes.clone();
    retire.extend(next_excluded.iter().cloned());
    retire.extend(next_silent.iter().cloned());
    let effective_retire = merge_package_prefixes(retire);
    (next_excluded, next_silent, effective_retire)
}

/// Silently retire pending events, non-delivered tracked records, and auxiliary
/// state under `retire_prefixes` while keeping `delivered_to_journal` records
/// marked `excluded_software_package = true` so re-enabling never duplicates
/// and never emits `removed`.
fn retire_software_packages(
    folder: &mut FolderRecord,
    state_dir: &Path,
    retire_prefixes: &[String],
) -> bool {
    if retire_prefixes.is_empty() {
        return false;
    }
    let mut changed = false;
    let before_pending = folder.pending.len();
    let mut dropped_backfill = 0u64;
    let folder_id = folder.id.clone();
    folder.pending.retain(|ev| {
        if path_under_prefixes(&ev.rel_path, retire_prefixes) {
            cleanup_stage_file(state_dir, &folder_id, ev.staged_file.as_deref());
            if ev.backfill {
                dropped_backfill = dropped_backfill.saturating_add(1);
            }
            false
        } else {
            true
        }
    });
    if dropped_backfill > 0 {
        folder.backfill_total = folder.backfill_total.saturating_sub(dropped_backfill);
    }
    if folder.pending.len() != before_pending {
        changed = true;
    }

    let before_files = folder.files.len();
    let mut retired_delivered = false;
    folder.files.retain(|rel, tracked| {
        if !path_under_prefixes(rel, retire_prefixes) {
            return true;
        }
        if !tracked.delivered_to_journal {
            return false;
        }
        if !tracked.excluded_software_package
            || tracked.pending_revision_save_ms.is_some()
            || tracked.pending_revision_hash.is_some()
        {
            retired_delivered = true;
        }
        tracked.excluded_software_package = true;
        tracked.pending_revision_save_ms = None;
        tracked.pending_revision_hash = None;
        true
    });
    if folder.files.len() != before_files || retired_delivered {
        changed = true;
    }
    let before_refused = folder.refused_files.len();
    folder
        .refused_files
        .retain(|rel| !path_under_prefixes(rel, retire_prefixes));
    if folder.refused_files.len() != before_refused {
        changed = true;
    }

    let before_mount = folder.mount_candidates.len();
    folder
        .mount_candidates
        .retain(|cand| !path_under_prefixes(&cand.rel_path, retire_prefixes));
    folder
        .mount_file_set_aside
        .retain(|rel, _| !path_under_prefixes(rel, retire_prefixes));
    let before_mounted_subdirs = folder.mounted_subdirs.len();
    folder
        .mounted_subdirs
        .retain(|dir| !path_under_prefixes(dir, retire_prefixes));
    if folder.mount_candidates.len() != before_mount
        || folder.mounted_subdirs.len() != before_mounted_subdirs
    {
        refresh_mount_waiting(folder);
        changed = true;
    }
    maybe_clear_backfill(folder);
    changed
}

/// Mounts inside the folder that were there before and now show an empty directory.
fn downed_submounts(folder: &FolderRecord, walk: &WalkOutcome) -> BTreeSet<String> {
    folder
        .mounted_subdirs
        .iter()
        .filter(|sub| walk.seen_dirs.contains(*sub) && !walk.mounted_subdirs.contains(*sub))
        .cloned()
        .collect()
}

fn is_root_mount_down(folder: &FolderRecord, walk: &WalkOutcome) -> bool {
    if folder.root_is_mountpoint == Some(true) && !walk.root_is_mountpoint {
        return true;
    }
    if let (Some(prev_fs), Some(cur_fs)) = (folder.root_fs_type, walk.root_fs_type)
        && prev_fs != cur_fs
        && !walk.root_is_mountpoint
        && walk.root_resident
    {
        return true;
    }
    // Pre-upgrade ledgers lack root_is_mountpoint/root_fs_type: detect an empty
    // local parent directory replacing a previously non-local folder.
    if folder.root_is_mountpoint.is_none()
        && folder.root_fs_type.is_none()
        && folder.limited_mount
        && !walk.root_is_mountpoint
        && walk.root_resident
        && !folder.files.is_empty()
        && walk.files.is_empty()
    {
        return true;
    }
    false
}

fn path_under_dir(rel_path: &str, dir: &str) -> bool {
    rel_path == dir
        || rel_path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn valid_stage_file_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && name != "."
}

fn stage_path_for(state_dir: &Path, folder_id: &str, file_name: &str) -> Option<PathBuf> {
    if !valid_stage_file_name(folder_id) || !valid_stage_file_name(file_name) {
        return None;
    }
    Some(
        state_dir
            .join(MOUNT_STAGE_DIR)
            .join(folder_id)
            .join(file_name),
    )
}

fn cleanup_stage_file(state_dir: &Path, folder_id: &str, file_name: Option<&str>) {
    if let Some(name) = file_name
        && let Some(path) = stage_path_for(state_dir, folder_id, name)
    {
        let _ = fs::remove_file(path);
    }
}

/// Take what the owner left out off the queue. Its staged copies stay for a sweep.
fn apply_kind_choices(folder: &mut FolderRecord) {
    let kinds = folder.kinds;
    folder.pending.retain_mut(|event| {
        if kinds.enabled_for(event.kind) {
            return true;
        }
        if !kinds.other {
            return false;
        }
        event.delivery = DeliveryMode::MetadataOnly;
        event.content_hash = None;
        event.note_payload = None;
        event.staged_file = None;
        event.from_mount_read = false;
        true
    });
    if !kinds.other {
        for file in folder
            .files
            .values_mut()
            .filter(|f| !kinds.enabled_for(f.kind))
        {
            file.pending_revision_hash = None;
            file.pending_revision_save_ms = None;
        }
    }
    let files = &folder.files;
    folder.refused_files.retain(|rel| {
        files
            .get(rel)
            .is_some_and(|tracked| kinds.enabled_for(tracked.kind))
    });
}

/// Whether a change waits to read its file when it goes, so it can only go while the
/// file still has the same bytes.
fn needs_its_file(ev: &PendingEvent) -> bool {
    ev.delivery == DeliveryMode::Content && ev.note_payload.is_none() && ev.staged_file.is_none()
}

/// Earlier versions kept changes whose bytes are gone. One could never go, and held
/// everything else in its window.
fn drop_stale_documents(folder: &mut FolderRecord) {
    let files = &mut folder.files;
    for file in files.values_mut() {
        if file.kind == FileKind::Note || file.delivery != DeliveryMode::Content {
            file.pending_revision_save_ms = None;
            file.pending_revision_hash = None;
        }
        if file.kind != FileKind::Note
            && let Some(text) = &file.last_note_text
            && file.last_sent_hash != Some(sha256_hex(text.as_bytes()))
        {
            // The journal has had the document since, so it no longer holds this text.
            file.last_note_text = None;
        }
    }
    folder.pending.retain(|ev| {
        if ev.content_hash.is_none() || !needs_its_file(ev) {
            return true;
        }
        match files.get_mut(&ev.rel_path) {
            None => false,
            // Some were marked as notes, but a note's change carries its text.
            Some(file) if file.kind == FileKind::Note => file.content_hash == ev.content_hash,
            // The change is for the file as it was last read. An earlier version could give
            // a new version's change the old one's hash, so those are read again.
            Some(file)
                if !ev.is_revision
                    && file.content_hash == ev.content_hash
                    && file.size_bytes == ev.metadata.size_bytes
                    && file.mtime_ns.div_euclid(1_000_000)
                        == i128::from(ev.metadata.modified_ms) =>
            {
                true
            }
            // Have the next look read the file, in case it has other bytes now.
            Some(file) => {
                file.content_hash.clone_from(&ev.content_hash);
                file.mtime_ns = 0;
                true
            }
        }
    });
}

/// Earlier versions gave a note put back with its old time that time, even with its
/// removal still waiting. It goes after the removal now, so it's dated just after it.
fn date_after_removals(folder: &mut FolderRecord, clock: &dyn Clock) {
    let mut last_ms: HashMap<String, i64> = HashMap::new();
    for ev in &mut folder.pending {
        if ev.verb == ActivityVerb::Removed {
            last_ms.insert(ev.rel_path.clone(), ev.event_ms);
        } else if ev.note_payload.is_some()
            && ev.verb != ActivityVerb::Renamed
            && let Some(last) = last_ms.get_mut(&ev.rel_path)
        {
            if ev.event_ms > *last {
                *last = ev.event_ms;
                continue;
            }
            *last += 1;
            let stamp = clock.stamp_at(*last);
            ev.event_ms = *last;
            ev.offset_s = stamp.offset_s;
            ev.window = stamp.window();
            ev.window_end_ms = stamp.window_end_ms();
            ev.id = event_id_for(&folder.id, &ev.rel_path, ev.verb, *last);
        }
    }
}

/// Delete a folder's staged copies that nothing waiting uses.
fn sweep_folder_stage_files(state_dir: &Path, folder_id: &str, folder: Option<&FolderRecord>) {
    if !valid_stage_file_name(folder_id) {
        return;
    }
    let dir = state_dir.join(MOUNT_STAGE_DIR).join(folder_id);
    let Some(folder) = folder else {
        let _ = fs::remove_dir_all(dir);
        return;
    };
    let referenced: BTreeSet<&str> = folder
        .pending
        .iter()
        .filter_map(|ev| ev.staged_file.as_deref())
        .collect();
    let Ok(files) = fs::read_dir(&dir) else {
        return;
    };
    for entry in files.flatten() {
        let name = entry.file_name();
        if !name.to_str().is_some_and(|n| referenced.contains(n)) {
            let _ = fs::remove_file(entry.path());
        }
    }
    // Only an empty one goes.
    let _ = fs::remove_dir(dir);
}

fn sweep_orphan_stage_files(state_dir: &Path, folders: &[FolderRecord], keep_unknown: bool) {
    let Ok(dirs) = fs::read_dir(state_dir.join(MOUNT_STAGE_DIR)) else {
        return;
    };
    for entry in dirs.flatten() {
        let name = entry.file_name();
        let folder = name
            .to_str()
            .and_then(|id| folders.iter().find(|folder| folder.id == id));
        match (folder, name.to_str()) {
            (Some(folder), _) => sweep_folder_stage_files(state_dir, &folder.id, Some(folder)),
            (None, _) if keep_unknown => {}
            (None, Some(id)) if valid_stage_file_name(id) => {
                sweep_folder_stage_files(state_dir, id, None);
            }
            (None, _) => {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

fn refresh_mount_waiting(folder: &mut FolderRecord) {
    folder.mount_waiting = folder.mount_candidates.len() as u64;
    folder.mount_waiting_bytes = folder
        .mount_candidates
        .iter()
        .fold(0u64, |acc, c| acc.saturating_add(c.size_bytes));
}

/// Keep what a look found unread, and what was unread before that it couldn't answer for.
/// Returns `true` if that changed.
fn refresh_mount_unread(folder: &mut FolderRecord, unanswered: impl Fn(&str) -> bool) -> bool {
    let before = std::mem::take(&mut folder.mount_unread);
    folder.mount_unread = folder
        .mount_candidates
        .iter()
        .map(|cand| &cand.rel_path)
        .chain(before.iter().filter(|rel| unanswered(rel)))
        .cloned()
        .collect();
    folder.mount_unread != before
}

/// Let go of saved names whose files can't be taken in any more. Only the name is known, so
/// one that still could be waits for the next look. Returns `true` if any went.
fn trim_mount_unread(
    folder: &mut FolderRecord,
    supported: &SupportedList,
    shared_photo_path: bool,
) -> bool {
    let before = folder.mount_unread.len();
    let kinds = folder.kinds;
    folder.mount_unread.retain(|rel| {
        let ext = extension_lower(Path::new(rel));
        [false, true].into_iter().any(|is_screenshot| {
            could_be_content_for_photo_path(
                ext.as_deref(),
                0,
                is_screenshot,
                kinds,
                supported,
                shared_photo_path,
            )
        })
    });
    folder.mount_unread.len() != before
}

fn maybe_clear_backfill(folder: &mut FolderRecord) {
    if folder.backfill_total > 0
        && !folder.pending.iter().any(|ev| ev.backfill)
        && !(folder.reads_mount_contents() && folder.mount_waiting > 0)
    {
        folder.backfill_total = 0;
        folder.backfill_done = 0;
    }
}

/// One remote mount file scheduled for a bounded single-pass staged read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MountReadItem {
    pub folder_id: String,
    pub folder_root: PathBuf,
    pub stage_file_name: String,
    pub stage_path: PathBuf,
    pub max_bytes: u64,
    pub candidate: MountCandidate,
}

/// Batch of bounded non-local mount reads due now (plus next wakeup delay if
/// backoff or inter-batch cadence is holding remaining files).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MountReadPlan {
    pub items: Vec<MountReadItem>,
    pub next_delay_ms: Option<i64>,
}

/// Live waiting snapshot of pending folder 5-minute windows and eligible folder
/// photos, allowing `sealed_waiting(now_ms)` to evaluate `window_end_ms <= now_ms`
/// at read time without waiting for a new folder event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderWaitingSnapshot {
    pub pending_window_ends: Vec<i64>,
    pub photo_waiting: u64,
    /// Kept here and left out of the count, because the folder or the journal
    /// can't send them yet.
    pub held_window_ends: Vec<i64>,
    pub held_photos: bool,
    /// A folder that was on before waits to be set up again, so nothing new in it is seen.
    pub awaiting_setup: bool,
    /// Network files not read yet, so not in the count.
    pub held_unread: bool,
    /// At least one active folder holds a refused, skipped, or permanently rejected file.
    pub has_refused: bool,
}

impl FolderWaitingSnapshot {
    #[must_use]
    pub fn sealed_waiting(&self, now_ms: i64) -> u64 {
        let closed_items = self
            .pending_window_ends
            .iter()
            .filter(|&&window_end_ms| window_end_ms <= now_ms)
            .count() as u64;
        closed_items.saturating_add(self.photo_waiting)
    }

    /// Something is kept here that [`Self::sealed_waiting`] leaves out.
    #[must_use]
    pub fn holds_back(&self, now_ms: i64) -> bool {
        self.awaiting_setup
            || self.held_unread
            || self.held_photos
            || self.held_window_ends.iter().any(|&end| end <= now_ms)
    }
}

/// Why the saved list of folders isn't in use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ListFault {
    /// It couldn't be read just now, and is read again at the next look.
    Unreadable,
    /// It is damaged or from a newer version. Only a folder the owner adds starts a new
    /// list, and this one is kept beside it.
    Unusable,
}

pub struct Engine {
    state_dir: PathBuf,
    home: PathBuf,
    recents_path: Option<PathBuf>,
    recents_cache: RefCell<Option<(RecentsStamp, Recents)>>,
    clock: Arc<dyn Clock>,
    ledger: Ledger,
    /// While this is set nothing is taken in, sent, deleted or saved.
    list_fault: Option<ListFault>,
    /// Last `Inventory::through` persisted on disk per folder id, used to avoid
    /// rewriting `ledger.json` on every five-second idle walk while keeping
    /// crash-recovery lag bounded.
    persisted_through: RefCell<HashMap<String, Option<i64>>>,
    /// The list has changes that couldn't be saved yet.
    unsaved: Cell<bool>,
    /// Folders whose photo state couldn't be saved yet.
    unsaved_photos: RefCell<BTreeSet<String>>,
    /// One of the unsaved changes is a choice the owner made.
    choice_unsaved: Cell<bool>,
    /// Adding a folder was refused because the saved list couldn't be read or replaced.
    add_refused: Cell<bool>,
    /// Folders with files to delete once the choice that lets go of them is saved.
    let_go: RefCell<BTreeSet<String>>,
    /// A journal was paired, and the saved list doesn't have it yet.
    setup_owed: Cell<bool>,
    supported: SupportedList,
    supported_gen: u64,
    ignored_cache: HashMap<String, HashMap<String, IgnoredEntry>>,
    png_mark_cache: HashMap<String, Arc<HashMap<PngStamp, bool>>>,
    intake_hook: Option<IntakeHook>,
    called_away: Option<CalledAwayHook>,
    journal_lists_folder_photos: Option<bool>,
    photo_states: HashMap<String, PhotoFolderState>,
    /// Folders whose photo state couldn't be read. Their photos wait until it is.
    unread_photos: BTreeSet<String>,
    photo_counters: Arc<PhotoIoCounters>,
    #[cfg(test)]
    recents_parse_count: Cell<usize>,
    #[cfg(test)]
    classification_read_count: Cell<usize>,
    #[cfg(test)]
    png_mark_probe_count: Cell<usize>,
}

fn empty_ledger() -> Ledger {
    Ledger {
        v: LEDGER_VERSION,
        folders: Vec::new(),
        pending_photo_turn_offs: BTreeSet::new(),
    }
}

/// Where a list this version can't use is kept, the `n`th time.
fn set_aside_list_path(state_dir: &Path, n: u32) -> PathBuf {
    let name = format!("{LEDGER_FILE}.unread");
    state_dir.join(if n == 1 { name } else { format!("{name}-{n}") })
}

fn photo_state_path(state_dir: &Path, folder_id: &str) -> Option<PathBuf> {
    if !valid_stage_file_name(folder_id) {
        return None;
    }
    Some(
        state_dir
            .join(PHOTOS_STATE_DIR)
            .join(format!("{folder_id}.json")),
    )
}

/// Photo state that couldn't be read is kept beside the one that replaces it.
fn unread_photo_state_path(path: &Path) -> PathBuf {
    path.with_extension("json.unread")
}

/// The journal asks for the photos it wants from an opted-in folder, so the ones
/// waiting here go as details only. Returns `true` if anything changed.
fn send_photo_details_only(folder: &mut FolderRecord, supported: &SupportedList) -> bool {
    let mut changed = false;
    for ev in &mut folder.pending {
        if ev.kind == FileKind::Photo && ev.delivery == DeliveryMode::Content {
            ev.delivery = DeliveryMode::MetadataOnly;
            ev.content_hash = None;
            ev.staged_file = None;
            if let Some(tracked) = folder.files.get_mut(&ev.rel_path) {
                tracked.delivery = DeliveryMode::MetadataOnly;
                tracked.content_hash = None;
            }
            changed = true;
        }
    }
    let before = folder.mount_candidates.len();
    let kinds = folder.kinds;
    folder.mount_candidates.retain(|cand| {
        could_be_content_for_photo_path(
            cand.metadata.extension.as_deref(),
            cand.size_bytes,
            cand.is_screenshot_from_recents,
            kinds,
            supported,
            true,
        )
    });
    if folder.mount_candidates.len() != before {
        refresh_mount_waiting(folder);
        changed = true;
    }
    trim_mount_unread(folder, supported, true) || changed
}

/// What is saved about a folder's photos, or `Err` when it can't be read just now.
/// What is gone or makes no sense is lost, and `keep` moves it aside.
fn load_photo_state(
    state_dir: &Path,
    folder: &FolderRecord,
    now_ms: i64,
    keep: bool,
) -> io::Result<Option<PhotoFolderState>> {
    let Some(path) = photo_state_path(state_dir, &folder.id) else {
        return Ok(None);
    };
    let opted_in = folder.photo_path_opted_in == Some(true);
    match fs::read(&path) {
        Ok(bytes) => {
            let state = PhotoFolderState::parse_json_bytes(&bytes);
            if state.is_some() || !opted_in {
                return Ok(state);
            }
            if keep {
                let _ = fs::rename(&path, unread_photo_state_path(&path));
            }
        }
        Err(_) if !opted_in => return Ok(None),
        // Nothing is kept for a folder until its setup is confirmed with photos on.
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            if folder.mode == FolderMode::SettingUp || !folder.kinds.photos {
                return Ok(None);
            }
        }
        Err(err) => return Err(err),
    }
    Ok(Some(lost_photo_state(now_ms)))
}

fn lost_photo_state(now_ms: i64) -> PhotoFolderState {
    PhotoFolderState::lost(u64::try_from(now_ms).unwrap_or(1))
}

/// Every folder's photo state, and the folders whose state can't be read just now.
fn load_photo_states(
    state_dir: &Path,
    folders: &[FolderRecord],
    now_ms: i64,
    keep: bool,
) -> (HashMap<String, PhotoFolderState>, BTreeSet<String>) {
    let mut states = HashMap::new();
    let mut unread = BTreeSet::new();
    for folder in folders {
        match load_photo_state(state_dir, folder, now_ms, keep) {
            Ok(Some(state)) => {
                states.insert(folder.id.clone(), state);
            }
            Ok(None) => {}
            Err(_) => {
                unread.insert(folder.id.clone());
            }
        }
    }
    (states, unread)
}

fn sweep_orphan_photo_states(state_dir: &Path, folders: &[FolderRecord]) {
    let dir = state_dir.join(PHOTOS_STATE_DIR);
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    let live: BTreeSet<&str> = folders.iter().map(|f| f.id.as_str()).collect();
    for entry in entries.flatten() {
        let path = entry.path();
        let keep = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| {
                n.strip_suffix(".json")
                    .or_else(|| n.strip_suffix(".json.unread"))
            })
            .is_some_and(|id| live.contains(id));
        if !keep {
            let _ = fs::remove_file(path);
        }
    }
}

pub(crate) fn is_still_photo_ext(ext: Option<&str>) -> bool {
    ext.is_some_and(|e| {
        SUPPORTED_STILL_EXTENSIONS
            .iter()
            .any(|s| s.eq_ignore_ascii_case(e))
    })
}

fn walked_to_photo_files(
    files: &[WalkedFile],
    mounts: &BTreeSet<String>,
) -> (Vec<WalkedPhotoFile>, Vec<WalkedPhotoFile>) {
    let mut all = Vec::with_capacity(files.len());
    let mut photos = Vec::new();
    for f in files {
        let wf = WalkedPhotoFile {
            rel_path: f.rel_path.clone(),
            inode: f.inode,
            lasting_id: f.lasting_id,
            on_mount: mounts.iter().any(|dir| path_under_dir(&f.rel_path, dir)),
            size_bytes: f.size_bytes,
            mtime_ms: f.metadata.modified_ms,
            resident: f.resident,
            is_placeholder: !f.resident,
            extension: f.metadata.extension.clone(),
            is_screenshot: f.is_screenshot,
        };
        if !wf.is_screenshot && is_still_photo_ext(wf.extension.as_deref()) {
            photos.push(wf.clone());
        }
        all.push(wf);
    }
    (all, photos)
}

impl Engine {
    fn snapshot_through(ledger: &Ledger) -> HashMap<String, Option<i64>> {
        ledger
            .folders
            .iter()
            .map(|folder| (folder.id.clone(), folder.inventory.through()))
            .collect()
    }

    fn load_ledger(state_dir: &Path) -> Result<Ledger, ListFault> {
        let mut ledger = match fs::read(state_dir.join(LEDGER_FILE)) {
            Ok(bytes) => serde_json::from_slice::<Ledger>(&bytes)
                .ok()
                .filter(|ledger| ledger.v == LEDGER_VERSION)
                .ok_or(ListFault::Unusable)?,
            Err(err) if err.kind() == io::ErrorKind::NotFound => empty_ledger(),
            Err(_) => return Err(ListFault::Unreadable),
        };
        for folder in &mut ledger.folders {
            folder.name = super::classify::bounded_folder_name(&folder.name);
        }
        Ok(ledger)
    }

    pub fn open(state_dir: PathBuf, home: PathBuf, clock: Arc<dyn Clock>) -> Self {
        let loaded = Self::load_ledger(&state_dir);
        let list_fault = loaded.as_ref().err().copied();
        let mut ledger = loaded.unwrap_or_else(|_| empty_ledger());
        let mut photo_states = HashMap::new();
        let mut unread_photos = BTreeSet::new();
        if list_fault.is_none() {
            for folder in &mut ledger.folders {
                apply_kind_choices(folder);
                drop_stale_documents(folder);
                date_after_removals(folder, clock.as_ref());
            }
            // Folders in a list that was set aside still own what is here.
            let has_set_aside = set_aside_list_path(&state_dir, 1).exists();
            sweep_orphan_stage_files(&state_dir, &ledger.folders, has_set_aside);
            if !has_set_aside {
                sweep_orphan_photo_states(&state_dir, &ledger.folders);
            }
            (photo_states, unread_photos) =
                load_photo_states(&state_dir, &ledger.folders, clock.now_ms(), true);
        }
        let recents_path = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"))
            .join("recently-used.xbel");
        let persisted_through = Self::snapshot_through(&ledger);
        let mut engine = Self {
            state_dir,
            home,
            recents_path: Some(recents_path),
            recents_cache: RefCell::new(None),
            clock,
            ledger,
            list_fault,
            persisted_through: RefCell::new(persisted_through),
            unsaved: Cell::new(false),
            unsaved_photos: RefCell::default(),
            choice_unsaved: Cell::new(false),
            add_refused: Cell::new(false),
            let_go: RefCell::default(),
            setup_owed: Cell::new(false),
            supported: SupportedList::default(),
            supported_gen: 0,
            ignored_cache: HashMap::new(),
            png_mark_cache: HashMap::new(),
            intake_hook: None,
            called_away: None,
            journal_lists_folder_photos: None,
            photo_states,
            unread_photos,
            photo_counters: Arc::new(PhotoIoCounters::default()),
            #[cfg(test)]
            recents_parse_count: Cell::new(0),
            #[cfg(test)]
            classification_read_count: Cell::new(0),
            #[cfg(test)]
            png_mark_probe_count: Cell::new(0),
        };
        if engine.list_fault.is_none() && engine.state_dir.join(SETUP_OWED_FILE).exists() {
            engine.restart_setup();
        }
        engine
    }

    /// Read-only ledger open for CLI status snapshots: never modifies
    /// `mount_stage/` or mutates disk state while a live worker may be staging.
    #[must_use]
    pub fn open_readonly(state_dir: PathBuf, home: PathBuf, clock: Arc<dyn Clock>) -> Self {
        let loaded = Self::load_ledger(&state_dir);
        let list_fault = loaded.as_ref().err().copied();
        let ledger = loaded.unwrap_or_else(|_| empty_ledger());
        let (photo_states, unread_photos) =
            load_photo_states(&state_dir, &ledger.folders, clock.now_ms(), false);
        let persisted_through = Self::snapshot_through(&ledger);
        Self {
            state_dir,
            home,
            recents_path: None,
            recents_cache: RefCell::new(None),
            clock,
            ledger,
            list_fault,
            persisted_through: RefCell::new(persisted_through),
            unsaved: Cell::new(false),
            unsaved_photos: RefCell::default(),
            choice_unsaved: Cell::new(false),
            add_refused: Cell::new(false),
            let_go: RefCell::default(),
            setup_owed: Cell::new(false),
            supported: SupportedList::default(),
            supported_gen: 0,
            ignored_cache: HashMap::new(),
            png_mark_cache: HashMap::new(),
            intake_hook: None,
            called_away: None,
            journal_lists_folder_photos: None,
            photo_states,
            unread_photos,
            photo_counters: Arc::new(PhotoIoCounters::default()),
            #[cfg(test)]
            recents_parse_count: Cell::new(0),
            #[cfg(test)]
            classification_read_count: Cell::new(0),
            #[cfg(test)]
            png_mark_probe_count: Cell::new(0),
        }
    }

    #[must_use]
    pub fn photo_counters(&self) -> Arc<PhotoIoCounters> {
        Arc::clone(&self.photo_counters)
    }

    #[must_use]
    pub fn journal_lists_folder_photos(&self) -> Option<bool> {
        self.journal_lists_folder_photos
    }

    pub fn set_journal_lists_folder_photos(&mut self, listed: Option<bool>) {
        self.journal_lists_folder_photos = listed;
        if listed == Some(true) {
            let mut changed = false;
            for folder in &mut self.ledger.folders {
                if folder.mode == FolderMode::SettingUp
                    && !folder.returning
                    && folder.photo_path_opted_in.is_none()
                {
                    folder.photo_path_opted_in = Some(true);
                    changed = true;
                }
                if folder.photo_path_opted_in == Some(true)
                    && send_photo_details_only(folder, &self.supported)
                {
                    self.let_go.borrow_mut().insert(folder.id.clone());
                    changed = true;
                }
            }
            if changed {
                let _ = self.save();
            }
        }
    }

    fn shared_photo_path_active(&self, folder: &FolderRecord) -> bool {
        !self.unread_photos.contains(&folder.id)
            && folder.uses_shared_photo_path(self.journal_lists_folder_photos == Some(true))
    }

    /// An opted-in folder's photos wait here unread until the journal says whether it
    /// takes folder photos, because that decides how they may go. They wait too while
    /// what is saved about them can't be read.
    fn holds_photos(&self, folder: &FolderRecord) -> bool {
        folder.photo_path_opted_in == Some(true)
            && (self.journal_lists_folder_photos.is_none()
                || self.unread_photos.contains(&folder.id))
    }

    /// Read a folder's photo state again if it couldn't be read before. A new choice
    /// about the folder doesn't wait for it: what is still unreadable is moved aside.
    fn read_photos_again(&mut self, folder_id: &str, is_choice: bool) {
        if !self.unread_photos.contains(folder_id) {
            return;
        }
        let Some(folder) = self.ledger.folders.iter().find(|f| f.id == folder_id) else {
            return;
        };
        let now_ms = self.clock.now_ms();
        let state = match load_photo_state(&self.state_dir, folder, now_ms, true) {
            Ok(state) => state,
            Err(_) if is_choice => {
                if let Some(path) = photo_state_path(&self.state_dir, folder_id) {
                    let _ = fs::rename(&path, unread_photo_state_path(&path));
                }
                Some(lost_photo_state(now_ms))
            }
            Err(_) => return,
        };
        self.unread_photos.remove(folder_id);
        if let Some(state) = state {
            self.photo_states.insert(folder_id.to_owned(), state);
        }
        // What waited meanwhile was queued without knowing how photos go.
        if self.journal_lists_folder_photos == Some(true)
            && let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id)
            && folder.photo_path_opted_in == Some(true)
            && send_photo_details_only(folder, &self.supported)
        {
            self.let_go.borrow_mut().insert(folder_id.to_owned());
            let _ = self.save();
        }
    }

    fn photo_counters_for_path(
        &self,
        rel_path: &str,
        is_screenshot: bool,
    ) -> Option<&PhotoIoCounters> {
        if is_screenshot {
            return None;
        }
        let ext = extension_lower(Path::new(rel_path));
        if is_still_photo_ext(ext.as_deref())
            || ext.as_deref().is_some_and(|e| {
                self.supported.accepted_image_extensions.contains(e)
                    || self.supported.convertible_image_extensions.contains(e)
            })
        {
            Some(self.photo_counters.as_ref())
        } else {
            None
        }
    }

    fn try_save_photo_state(&self, folder_id: &str) -> Result<(), String> {
        let Some(state) = self.photo_states.get(folder_id) else {
            return Err("missing photo state".to_owned());
        };
        let saved = self.write_photo_state(folder_id, state);
        let mut unsaved = self.unsaved_photos.borrow_mut();
        if saved.is_ok() {
            unsaved.remove(folder_id);
        } else {
            unsaved.insert(folder_id.to_owned());
        }
        saved
    }

    fn write_photo_state(&self, folder_id: &str, state: &PhotoFolderState) -> Result<(), String> {
        let Some(path) = photo_state_path(&self.state_dir, folder_id) else {
            return Err("invalid photo state path".to_owned());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let bytes = state.to_json_bytes().map_err(|e| e.to_string())?;
        atomic_write_bytes(&path, &bytes).map_err(|e| e.to_string())
    }

    fn save_photo_state(&self, folder_id: &str) {
        let _ = self.try_save_photo_state(folder_id);
    }

    fn delete_photo_state_file(&self, folder_id: &str) {
        if let Some(path) = photo_state_path(&self.state_dir, folder_id) {
            let _ = fs::remove_file(unread_photo_state_path(&path));
            let _ = fs::remove_file(path);
        }
    }

    pub fn set_intake_hook(&mut self, hook: IntakeHook) {
        self.intake_hook = Some(hook);
    }

    /// A look stops reading files when something is waiting. The next look finds the rest.
    pub fn set_called_away(&mut self, called_away: CalledAwayHook) {
        self.called_away = Some(called_away);
    }

    fn is_called_away(&self) -> bool {
        let away = self.called_away.as_ref().map(|away| away());
        away.is_some_and(|away| away.command || away.quitting)
    }

    pub fn set_recents_path(&mut self, path: Option<PathBuf>) {
        self.recents_path = path;
        *self.recents_cache.borrow_mut() = None;
    }

    pub(crate) fn png_mark_cache_snapshot(&self, folder_id: &str) -> Arc<HashMap<PngStamp, bool>> {
        self.png_mark_cache
            .get(folder_id)
            .map(Arc::clone)
            .unwrap_or_else(|| Arc::new(HashMap::new()))
    }

    fn clear_folder_caches(&mut self, folder_id: &str) {
        self.ignored_cache.remove(folder_id);
        self.png_mark_cache.remove(folder_id);
    }

    fn update_png_mark_cache(&mut self, folder_id: &str, walk: &WalkOutcome) {
        #[cfg(test)]
        self.png_mark_probe_count
            .set(self.png_mark_probe_count.get() + walk.png_mark_disk_probes);
        if walk.complete {
            let mut next =
                HashMap::with_capacity(walk.png_marks_cached.len() + walk.png_marks_probed.len());
            for &(stamp, val) in &walk.png_marks_cached {
                next.insert(stamp, val);
            }
            for &(stamp, val) in &walk.png_marks_probed {
                next.insert(stamp, val);
            }
            if next.is_empty() {
                self.png_mark_cache.remove(folder_id);
            } else {
                self.png_mark_cache
                    .insert(folder_id.to_owned(), Arc::new(next));
            }
        } else if !walk.png_marks_probed.is_empty() {
            let mut next = self
                .png_mark_cache
                .get(folder_id)
                .map(|existing| (**existing).clone())
                .unwrap_or_default();
            for &(stamp, val) in &walk.png_marks_probed {
                next.insert(stamp, val);
            }
            self.png_mark_cache
                .insert(folder_id.to_owned(), Arc::new(next));
        }
    }

    #[must_use]
    pub fn folder_path(&self, folder_id: &str) -> Option<PathBuf> {
        self.ledger
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .map(|f| f.path.clone())
    }

    #[must_use]
    pub fn active_scan_targets(&self) -> Vec<(String, PathBuf)> {
        self.ledger
            .folders
            .iter()
            .filter(|f| matches!(f.mode, FolderMode::On | FolderMode::Paused))
            .map(|f| (f.id.clone(), f.path.clone()))
            .collect()
    }

    pub fn set_supported_list(&mut self, supported: SupportedList) {
        if self.supported == supported {
            return;
        }
        self.supported = supported;
        self.supported_gen = self.supported_gen.wrapping_add(1);
        let mut changed = false;
        for folder in &mut self.ledger.folders {
            let mut unsure = BTreeSet::new();
            for event in &mut folder.pending {
                let Some(ext) = event.metadata.extension.as_deref() else {
                    continue;
                };
                let can_be_transcript = self.supported.transcript_extensions.contains(ext);
                let is_sorted = match event.kind {
                    FileKind::Other | FileKind::Note => {
                        !can_be_transcript && !self.supported.document_extensions.contains(ext)
                    }
                    // A long chat is a document until its type is known to hold them.
                    FileKind::Document => !can_be_transcript,
                    _ => true,
                };
                if is_sorted {
                    continue;
                }
                // Text that waits with its change is told by itself: the file may be different now.
                let held = match (&event.note_payload, &event.staged_file) {
                    (Some(text), _) => Some(text.clone().into_bytes()),
                    (None, Some(name)) => classification_limit(Some(ext), &self.supported)
                        .filter(|limit| event.metadata.size_bytes <= *limit)
                        .and_then(|_| stage_path_for(&self.state_dir, &folder.id, name))
                        .and_then(|path| fs::read(path).ok()),
                    (None, None) => None,
                };
                if held.is_none()
                    && matches!(event.verb, ActivityVerb::Renamed | ActivityVerb::Removed)
                {
                    continue;
                }
                if let Some(held) = held {
                    let (kind, delivery) = classify_file(
                        Some(ext),
                        held.len() as u64,
                        false,
                        Some(&held),
                        folder.kinds,
                        &self.supported,
                    );
                    if event.kind == kind
                        || !matches!(kind, FileKind::Transcript | FileKind::Document)
                    {
                        continue;
                    }
                    let is_latest =
                        |file: &&mut TrackedFile| file.content_hash == event.content_hash;
                    if let Some(file) = folder.files.get_mut(&event.rel_path).filter(is_latest) {
                        file.kind = kind;
                        file.delivery = delivery;
                        if delivery != DeliveryMode::Content {
                            file.content_hash = None;
                        }
                    }
                    event.kind = kind;
                    event.delivery = delivery;
                    if delivery != DeliveryMode::Content {
                        event.content_hash = None;
                        event.note_payload = None;
                        event.from_mount_read = false;
                        let copy = event.staged_file.take();
                        cleanup_stage_file(&self.state_dir, &folder.id, copy.as_deref());
                        if event.verb == ActivityVerb::Renamed {
                            event.delivery = DeliveryMode::MetadataOnly;
                        }
                    }
                    changed = true;
                    continue;
                }
                let as_it_was = (!folder.limited_mount && event.staged_file.is_none())
                    .then(|| local::object(&folder.path, Path::new(&event.rel_path)).ok())
                    .flatten()
                    .filter(local::content_available)
                    .and_then(|file| file.metadata().ok())
                    .filter(|meta| {
                        meta.is_file()
                            && meta.len() == event.metadata.size_bytes
                            && meta.modified().ok().map(system_time_ms)
                                == Some(event.metadata.modified_ms)
                    });
                let Some(meta) = as_it_was else {
                    if event.kind == FileKind::Document {
                        unsure.insert(event.rel_path.clone());
                    }
                    continue;
                };
                let bytes = read_classification(
                    &folder.path,
                    &event.rel_path,
                    Some(ext),
                    meta.len(),
                    &self.supported,
                );
                let (kind, delivery) = classify_file(
                    Some(ext),
                    meta.len(),
                    false,
                    bytes.as_deref(),
                    folder.kinds,
                    &self.supported,
                );
                if event.kind == kind || !matches!(kind, FileKind::Transcript | FileKind::Document)
                {
                    continue;
                }
                let hash = if delivery == DeliveryMode::Content {
                    let Some(hash) = bytes.as_deref().map(sha256_hex).or_else(|| {
                        local::hash_file_counted(
                            &folder.path,
                            &event.rel_path,
                            self.supported.max_content_bytes,
                            None,
                        )
                        .ok()
                    }) else {
                        continue;
                    };
                    Some(hash)
                } else {
                    None
                };
                event.kind = kind;
                event.delivery = delivery;
                event.content_hash = hash.clone();
                if let Some(file) = folder.files.get_mut(&event.rel_path) {
                    file.kind = kind;
                    file.delivery = delivery;
                    file.content_hash = hash;
                }
                changed = true;
            }
            folder
                .pending
                .retain(|event| event.delivery != DeliveryMode::Ignore);
            // One that can't be read as it was is left for the next look.
            for rel_path in unsure {
                changed |= drop_unreadable(folder, &rel_path);
            }
            // One waiting out its hour is read again by the next look, and keeps its time.
            for file in folder.files.values_mut() {
                let ext = Path::new(&file.rel_path).extension();
                let ext = ext.map(|ext| ext.to_string_lossy().to_lowercase());
                if file.pending_revision_save_ms.is_some()
                    && file.kind == FileKind::Document
                    && ext.is_some_and(|ext| self.supported.transcript_extensions.contains(&ext))
                {
                    file.mtime_ns = 0;
                    changed = true;
                }
            }
        }
        if changed {
            let _ = self.save();
        }
    }

    #[must_use]
    pub fn supported_list(&self) -> &SupportedList {
        &self.supported
    }

    #[must_use]
    pub fn folders(&self) -> &[FolderRecord] {
        &self.ledger.folders
    }

    /// Save the list. What couldn't be saved is tried again at every look.
    fn save(&self) -> io::Result<()> {
        let saved = self.write_ledger();
        self.unsaved.set(saved.is_err());
        if saved.is_ok() {
            *self.persisted_through.borrow_mut() = Self::snapshot_through(&self.ledger);
            self.delete_what_was_let_go();
            if self.setup_owed.take() {
                let _ = fs::remove_file(self.state_dir.join(SETUP_OWED_FILE));
            }
            self.note_all_saved();
        }
        saved
    }

    /// Persist any in-memory `Inventory::through` advance deferred during idle
    /// walks (called on clean worker shutdown). Skips when the ledger has a read
    /// fault or an already-failing save (`unsaved`) so shutdown neither touches
    /// an unreadable file nor repeats a just-failed write.
    pub fn flush_pending_inventory(&self) {
        if self.list_fault.is_some() || self.unsaved.get() {
            return;
        }
        let dirty = {
            let persisted = self.persisted_through.borrow();
            self.ledger.folders.iter().any(|folder| {
                folder.inventory.through() != persisted.get(&folder.id).copied().flatten()
            })
        };
        if dirty {
            let _ = self.save();
        }
    }

    /// The owner is told of a choice that couldn't be saved until nothing is owed.
    fn note_all_saved(&self) {
        if self.list_fault.is_none()
            && !self.unsaved.get()
            && self.unsaved_photos.borrow().is_empty()
        {
            self.choice_unsaved.set(false);
        }
    }

    fn write_ledger(&self) -> io::Result<()> {
        if self.list_fault.is_some() {
            return Err(io::Error::other("the saved list isn't in use"));
        }
        fs::create_dir_all(&self.state_dir)?;
        let bytes = serde_json::to_vec_pretty(&self.ledger)
            .map_err(|err| io::Error::other(err.to_string()))?;
        atomic_write_bytes(&self.state_dir.join(LEDGER_FILE), &bytes)
            .map_err(|err| io::Error::other(err.to_string()))
    }

    /// Save a choice the owner made. It counts from now on either way, and the owner is
    /// told while it isn't saved.
    fn save_choice(&self) -> bool {
        let is_saved = self.save().is_ok() && self.unsaved_photos.borrow().is_empty();
        if !is_saved {
            self.choice_unsaved.set(true);
        }
        is_saved
    }

    /// Until a choice is saved, a restart goes back to the one before it, which needs
    /// these files.
    fn delete_what_was_let_go(&self) {
        for id in self.let_go.take() {
            let folder = self.ledger.folders.iter().find(|folder| folder.id == id);
            sweep_folder_stage_files(&self.state_dir, &id, folder);
            if !self.photo_states.contains_key(&id)
                && folder.is_none_or(|folder| folder.photo_path_opted_in != Some(true))
            {
                self.delete_photo_state_file(&id);
            }
        }
    }

    /// Try again to save what couldn't be saved.
    pub fn save_what_is_owed(&self) {
        let owed: Vec<String> = self.unsaved_photos.borrow().iter().cloned().collect();
        for id in &owed {
            if self.photo_states.contains_key(id) {
                self.save_photo_state(id);
            } else {
                self.unsaved_photos.borrow_mut().remove(id);
            }
        }
        if self.unsaved.get() {
            let _ = self.save();
        }
        self.note_all_saved();
    }

    /// Read a list that couldn't be read before. `true` when its folders are back, which
    /// then ask the journal afresh what it takes.
    pub fn read_list_again(&mut self) -> bool {
        if self.list_fault != Some(ListFault::Unreadable) {
            return false;
        }
        let next = Self::open(
            self.state_dir.clone(),
            self.home.clone(),
            Arc::clone(&self.clock),
        );
        if next.list_fault == Some(ListFault::Unreadable) {
            return false;
        }
        let setup_owed = self.setup_owed.get();
        *self = Self {
            recents_path: self.recents_path.take(),
            intake_hook: self.intake_hook.take(),
            called_away: self.called_away.take(),
            photo_counters: Arc::clone(&self.photo_counters),
            ..next
        };
        if setup_owed {
            self.restart_setup();
        }
        true
    }

    /// Make way for the first folder of a new list. The list it replaces is kept.
    fn start_new_list(&mut self) -> io::Result<()> {
        match self.list_fault {
            None => {
                self.add_refused.set(false);
                return Ok(());
            }
            Some(ListFault::Unreadable) => {
                return Err(io::Error::other("the saved list can't be read"));
            }
            Some(ListFault::Unusable) => {}
        }
        let aside = (1..=u32::MAX)
            .map(|n| set_aside_list_path(&self.state_dir, n))
            .find(|path| !path.exists())
            .ok_or_else(|| io::Error::other("no name to keep the saved list under"))?;
        fs::rename(self.state_dir.join(LEDGER_FILE), aside)?;
        let _ = fs::remove_file(self.state_dir.join(SETUP_OWED_FILE));
        self.list_fault = None;
        self.add_refused.set(false);
        Ok(())
    }

    /// Pure overlap check for an already-probed readable canonical directory.
    /// Expects `canonical` and `overlap_ctx` paths to be normalized outside
    /// the engine lock so no filesystem syscalls run here.
    #[must_use]
    pub fn check_probed_path(
        &self,
        canonical: &Path,
        overlap_ctx: &OverlapContext,
    ) -> PathCheckResult {
        let name = folder_name(canonical);
        let label = folder_label(canonical, &self.home);
        let existing: Vec<(&str, &Path, &str)> = self
            .ledger
            .folders
            .iter()
            .map(|f| (f.id.as_str(), f.path.as_path(), f.name.as_str()))
            .collect();
        let obs = overlap_ctx
            .obsidian
            .as_ref()
            .map(|(p, n)| (p.as_path(), n.as_str()));
        let shots = overlap_ctx
            .screenshots
            .as_ref()
            .map(|(p, n)| (p.as_path(), n.as_str()));
        match detect_overlap_canonical(canonical, obs, shots, &existing) {
            OverlapOutcome::AlreadyAdded { id, name } => PathCheckResult::AlreadyAdded {
                folder_id: id,
                name,
            },
            OverlapOutcome::Overlap(target) => PathCheckResult::Overlaps {
                path: canonical.display().to_string(),
                name,
                label,
                target,
            },
            OverlapOutcome::None => PathCheckResult::Ready {
                path: canonical.display().to_string(),
                name,
                label,
            },
        }
    }

    /// Check whether a candidate folder can be opened, already exists, or
    /// overlaps an Obsidian vault, screenshots folder, or another folder source.
    #[must_use]
    pub fn check_path(&self, raw_path: &Path, overlap_ctx: &OverlapContext) -> PathCheckResult {
        if !raw_path.is_dir() || fs::read_dir(raw_path).is_err() {
            return PathCheckResult::Refused {
                path: raw_path.display().to_string(),
            };
        }
        let canonical = normalize_path(raw_path);
        let normalized_ctx = OverlapContext {
            obsidian: overlap_ctx
                .obsidian
                .as_ref()
                .map(|(p, n)| (normalize_path(p), n.clone())),
            screenshots: overlap_ctx
                .screenshots
                .as_ref()
                .map(|(p, n)| (normalize_path(p), n.clone())),
        };
        self.check_probed_path(&canonical, &normalized_ctx)
    }

    /// Add a new folder in `SettingUp` mode from an already-probed canonical path.
    pub fn begin_setup_probed(
        &mut self,
        canonical: PathBuf,
        overlap: Option<OverlapTarget>,
    ) -> Result<String, PathCheckResult> {
        if let Some(existing) = self.ledger.folders.iter().find(|f| f.path == canonical) {
            return Ok(existing.id.clone());
        }
        if self.start_new_list().is_err() {
            self.add_refused.set(true);
            return Err(PathCheckResult::Refused {
                path: canonical.to_string_lossy().into_owned(),
            });
        }
        let name = folder_name(&canonical);
        let id = make_folder_id(&name, &canonical);
        let label = folder_label(&canonical, &self.home);
        let record = FolderRecord {
            id: id.clone(),
            path: canonical,
            name,
            label,
            mode: FolderMode::SettingUp,
            returning: false,
            pause_during_setup: false,
            kinds: FolderKinds::default(),
            facet: None,
            overlap,
            span_from_ms: None,
            folder_seen: true,
            inventory: Default::default(),
            files: BTreeMap::new(),
            pending: Vec::new(),
            backfill_total: 0,
            backfill_done: 0,
            items_taken_in: 0,
            last_taken_in_ms: None,
            fallback_to_details: 0,
            attention: None,
            last_checked_ms: None,
            cant_read: 0,
            limited_mount: false,
            read_mount_contents: None,
            root_is_mountpoint: None,
            root_fs_type: None,
            mounted_subdirs: BTreeSet::new(),
            preview: None,
            mount_candidates: Vec::new(),
            mount_waiting: 0,
            mount_waiting_bytes: 0,
            mount_backoff_until_ms: None,
            timeout_streak: 0,
            mount_file_set_aside: BTreeMap::new(),
            last_mount_batch_ms: None,
            photo_path_opted_in: (self.journal_lists_folder_photos == Some(true)).then_some(true),
            photo_interpretation: None,
            keep_originals: None,
            photo_history_opted_in: None,
            left_names: BTreeMap::new(),
            last_walk_complete: false,
            include_software_packages: None,
            excluded_packages: Vec::new(),
            silent_excluded_packages: Vec::new(),
            software_span_prefixes: BTreeSet::new(),
            software_packages_rechecking: false,
            refused_files: BTreeSet::new(),
            mount_unread: BTreeSet::new(),
        };
        self.ledger.folders.push(record);
        self.save_choice();
        Ok(id)
    }

    /// Add a new folder in `SettingUp` mode (nothing leaves the device until
    /// `confirm_folder` is called). Returns the folder's id, or `Err` if the
    /// folder cannot be opened.
    pub fn begin_setup(
        &mut self,
        raw_path: &Path,
        overlap: Option<OverlapTarget>,
    ) -> Result<String, PathCheckResult> {
        if !raw_path.is_dir() || fs::read_dir(raw_path).is_err() {
            return Err(PathCheckResult::Refused {
                path: raw_path.display().to_string(),
            });
        }
        self.begin_setup_probed(normalize_path(raw_path), overlap)
    }

    /// Repoint an existing folder using an already-probed canonical path.
    pub fn repoint_folder_probed(
        &mut self,
        folder_id: &str,
        canonical: PathBuf,
    ) -> Result<(), String> {
        self.read_photos_again(folder_id, true);
        let name = folder_name(&canonical);
        let label = folder_label(&canonical, &self.home);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return Err("not_found".into());
        };
        folder.path = canonical;
        folder.inventory = Default::default();
        folder.name = name;
        folder.label = label;
        folder.folder_seen = true;
        folder.attention = None;
        folder.preview = None;
        folder.limited_mount = false;
        folder.root_is_mountpoint = None;
        folder.root_fs_type = None;
        folder.mounted_subdirs.clear();
        folder.mount_candidates.clear();
        refresh_mount_waiting(folder);
        folder.mount_backoff_until_ms = None;
        folder.timeout_streak = 0;
        folder.mount_file_set_aside.clear();
        folder.last_mount_batch_ms = None;
        folder.excluded_packages.clear();
        folder.silent_excluded_packages.clear();
        folder.software_span_prefixes.clear();
        folder.software_packages_rechecking = false;
        folder.refused_files.clear();
        folder.mount_unread.clear();
        self.clear_folder_caches(folder_id);
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.items.clear();
            ps.rejected_headers.clear();
            ps.pending_removed_ids.clear();
            ps.pending_wanted.clear();
            ps.bootstrap_zero_scan_pending = false;
            ps.needs_full_scan = true;
            ps.activate_on_full_scan = false;
            ps.needs_walk_before_full_scan = true;
            ps.pending_initial_range = Some(RangeSpec::none());
            ps.older_photo_history_scan_requested = false;
            ps.history_opted_in = false;
            ps.uncovered_software_prefixes.clear();
            ps.retry_after_ms = None;
            ps.last_reported_access = None;
            ps.status_refresh_needed = false;
            ps.last_wanted_range = None;
            ps.last_status_refreshed_ms = None;
            ps.journal_paused = false;
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        Ok(())
    }

    /// Repoint an existing folder whose directory moved or was replaced.
    pub fn repoint_folder(&mut self, folder_id: &str, new_path: &Path) -> Result<(), String> {
        if !new_path.is_dir() || fs::read_dir(new_path).is_err() {
            return Err("refused".into());
        }
        self.repoint_folder_probed(folder_id, normalize_path(new_path))
    }

    /// Update enabled kinds on a folder (during setup or while active; changes
    /// apply going forward and never remove what is already in the journal).
    pub fn set_kinds(&mut self, folder_id: &str, kinds: FolderKinds) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        let was_photos = self.ledger.folders[idx].kinds.photos;
        let photo_opted_in = self.ledger.folders[idx].photo_path_opted_in == Some(true);
        let shared_photo_path = self.shared_photo_path_active(&self.ledger.folders[idx]);
        let folder = &mut self.ledger.folders[idx];
        folder.kinds = kinds;
        apply_kind_choices(folder);
        self.let_go.borrow_mut().insert(folder.id.clone());
        folder.mount_candidates.retain(|cand| {
            could_be_content_for_photo_path(
                cand.metadata.extension.as_deref(),
                cand.size_bytes,
                cand.is_screenshot_from_recents,
                kinds,
                &self.supported,
                shared_photo_path,
            )
        });
        trim_mount_unread(folder, &self.supported, shared_photo_path);
        refresh_mount_waiting(folder);
        maybe_clear_backfill(folder);
        folder.preview = None;
        if photo_opted_in {
            if was_photos && !kinds.photos {
                self.ledger
                    .pending_photo_turn_offs
                    .insert(folder_id.to_owned());
                if let Some(ps) = self.photo_states.get_mut(folder_id) {
                    ps.pending_wanted.clear();
                    self.save_photo_state(folder_id);
                }
            } else if !was_photos && kinds.photos {
                let was_pending_turn_off = self.ledger.pending_photo_turn_offs.remove(folder_id);
                let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
                ps.reenable(was_pending_turn_off);
                self.save_photo_state(folder_id);
            }
        }
        self.save_choice();
        true
    }

    /// Opt a folder into or out of the shared folder-photo selection path.
    ///
    /// For an existing configured folder (`mode != SettingUp`), opting in with
    /// `include_history == false` snapshots all pre-existing files (tracked,
    /// waiting on mounts, and everything in a live `listing`) into
    /// `pre_opt_in_excluded` and bootstraps a 0-item scan + `range: "none"`
    /// so only future arrivals enter photo selection without silent backfill.
    /// Until a listing has seen the whole folder, every photo found is held out.
    pub fn set_photo_path(
        &mut self,
        folder_id: &str,
        enabled: bool,
        include_history: bool,
    ) -> bool {
        self.set_photo_path_with_listing(folder_id, enabled, include_history, None)
    }

    /// Whether `folder_id` is already opted into the shared photo path (used to
    /// skip redundant walks on idempotent `SetPhotoPath { enabled: true }` calls).
    #[must_use]
    pub fn is_photo_path_opted_in(&self, folder_id: &str) -> bool {
        self.ledger
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .is_some_and(|f| {
                f.photo_path_opted_in == Some(true)
                    && (f.mode == FolderMode::SettingUp
                        || self.photo_states.contains_key(folder_id))
            })
    }

    pub fn set_photo_path_with_listing(
        &mut self,
        folder_id: &str,
        enabled: bool,
        _include_history: bool,
        listing: Option<WalkOutcome>,
    ) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        if !enabled {
            self.ledger.folders[idx].photo_path_opted_in = None;
            self.ledger.folders[idx].photo_history_opted_in = None;
            self.ledger.folders[idx].preview = None;
            self.photo_states.remove(folder_id);
            self.unread_photos.remove(folder_id);
            self.let_go.borrow_mut().insert(folder_id.to_owned());
            self.ledger
                .pending_photo_turn_offs
                .insert(folder_id.to_owned());
            self.save_choice();
            return true;
        }
        let is_existing = self.ledger.folders[idx].mode != FolderMode::SettingUp;
        if self.ledger.folders[idx].photo_path_opted_in == Some(true)
            && (!is_existing || self.photo_states.contains_key(folder_id))
        {
            // Idempotent no-op: never wipe items or re-exclude files, and never
            // honor include_history=true to bypass journal-side range confirmation.
            return true;
        }
        self.ledger.pending_photo_turn_offs.remove(folder_id);
        let folder = &self.ledger.folders[idx];
        let is_whole = listing.as_ref().is_some_and(|walk| {
            walk.complete
                && !is_root_mount_down(folder, walk)
                && downed_submounts(folder, walk).is_empty()
        });
        let listing = listing.unwrap_or_default();
        let (listed, _) = walked_to_photo_files(&listing.files, &listing.mounted_subdirs);
        let mut existing_files: Vec<PreOptInEntry> = listed.iter().map(PreOptInEntry::of).collect();
        let known = folder.files.values();
        let known = known.map(|t| (&t.rel_path, t.inode, t.size_bytes));
        let candidates = folder.mount_candidates.iter();
        let candidates = candidates.map(|c| (&c.rel_path, c.inode, c.size_bytes));
        existing_files.extend(
            known
                .chain(candidates)
                .map(|(rel_path, inode, size_bytes)| {
                    let mut mounts = folder.mounted_subdirs.iter();
                    PreOptInEntry {
                        rel_path: rel_path.clone(),
                        inode,
                        lasting_id: None,
                        size_bytes: Some(size_bytes),
                        on_mount: mounts.any(|dir| path_under_dir(rel_path, dir)),
                    }
                }),
        );
        self.ledger.folders[idx].photo_path_opted_in = Some(true);
        self.ledger.folders[idx].photo_history_opted_in = None;
        self.ledger.folders[idx].preview = None;
        if self.journal_lists_folder_photos == Some(true) {
            send_photo_details_only(&mut self.ledger.folders[idx], &self.supported);
            self.let_go.borrow_mut().insert(folder_id.to_owned());
        }
        if is_existing {
            let first_id = u64::try_from(self.clock.now_ms()).unwrap_or(1);
            let ps = self
                .photo_states
                .entry(folder_id.to_owned())
                .or_insert_with(|| PhotoFolderState::with_first_id(first_id));
            ps.opt_in_existing_folder(existing_files, is_whole);
            self.save_photo_state(folder_id);
        }
        self.save_choice()
    }

    /// Set the owner-chosen interpretation for shared folder photo selection.
    pub fn set_photo_interpretation(
        &mut self,
        folder_id: &str,
        interpretation: FolderInterpretation,
    ) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        folder.photo_interpretation = Some(interpretation);
        let is_setting_up = folder.mode == FolderMode::SettingUp;
        if !is_setting_up && let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.interpretation_dirty = true;
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        true
    }

    /// Enable or disable prospective original-file retention on this folder.
    /// Defaults to off (`None` on disk); turning on applies forward-only.
    pub fn set_keep_originals(&mut self, folder_id: &str, enabled: bool) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        folder.keep_originals = enabled.then_some(true);
        let is_setting_up = folder.mode == FolderMode::SettingUp;
        if !is_setting_up && let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.keep_originals_dirty = true;
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        true
    }

    /// Explicitly request a metadata-only scan of held-out pre-opt-in older photos
    /// so the journal can populate history estimates for owner review in the journal UI.
    /// Never unlocks or sets an explicit historical range on its own.
    pub fn scan_older_photo_history(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter().find(|f| f.id == folder_id) else {
            return false;
        };
        if folder.photo_path_opted_in != Some(true)
            || !folder.kinds.photos
            || folder.mode == FolderMode::SettingUp
        {
            return false;
        }
        let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
        ps.scan_older_photo_history();
        self.save_photo_state(folder_id);
        if self.unsaved_photos.borrow().contains(folder_id) {
            self.choice_unsaved.set(true);
        }
        true
    }

    /// Whether `folder_id` includes software packages (default `false`).
    #[must_use]
    pub fn includes_software_packages(&self, folder_id: &str) -> bool {
        self.ledger
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .is_some_and(FolderRecord::includes_software_packages)
    }

    /// Enable or disable including software packages for one folder.
    ///
    /// Turning ON on an active/paused folder records previously left-out
    /// package prefixes in `software_span_prefixes` (and photo-side
    /// `uncovered_software_prefixes`) so newly uncovered files respect
    /// `span_from_ms`, `kinds`, `already_there: true`, and photo history gates.
    /// Turning OFF takes effect immediately and marks `software_packages_rechecking`
    /// until the follow-up check finishes.
    pub fn set_include_software_packages(&mut self, folder_id: &str, enabled: bool) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        if self.ledger.folders[idx].includes_software_packages() == enabled {
            return true;
        }
        let photo_opted_in = self.ledger.folders[idx].photo_path_opted_in == Some(true);
        let is_active = matches!(
            self.ledger.folders[idx].mode,
            FolderMode::On | FolderMode::Paused
        );
        let folder = &mut self.ledger.folders[idx];
        folder.preview = None;
        if enabled {
            folder.include_software_packages = Some(true);
            folder.software_packages_rechecking = false;
            let uncovered: Vec<String> = folder
                .excluded_packages
                .drain(..)
                .chain(folder.silent_excluded_packages.drain(..))
                .collect();
            if is_active {
                for prefix in &uncovered {
                    if !prefix.is_empty() {
                        folder.software_span_prefixes.insert(prefix.clone());
                    }
                }
                if photo_opted_in
                    && !uncovered.is_empty()
                    && let Some(ps) = self.photo_states.get_mut(folder_id)
                    && ps.note_uncovered_software_prefixes(uncovered)
                {
                    self.save_photo_state(folder_id);
                }
            }
        } else {
            folder.include_software_packages = None;
            folder.software_span_prefixes.clear();
            folder.software_packages_rechecking = true;
            if let Some(ps) = self.photo_states.get_mut(folder_id)
                && ps.clear_uncovered_software_prefixes()
            {
                self.save_photo_state(folder_id);
            }
        }
        self.save_choice();
        true
    }

    /// Enable or disable reading content-eligible files from a non-local mount.
    /// Turning off takes effect immediately; turning on clears backoff/set-aside
    /// so waiting files can begin bounded reads.
    pub fn set_read_mount_contents(&mut self, folder_id: &str, enabled: bool) -> bool {
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        let was_enabled = folder.reads_mount_contents();
        folder.read_mount_contents = enabled.then_some(true);
        folder.preview = None;
        folder.mount_backoff_until_ms = None;
        folder.last_mount_batch_ms = None;
        if enabled {
            folder.mount_file_set_aside.clear();
            if !was_enabled && folder.mode == FolderMode::On && folder.mount_waiting > 0 {
                let pending_backfill = folder.pending.iter().filter(|e| e.backfill).count() as u64;
                let needed = folder
                    .backfill_done
                    .saturating_add(pending_backfill)
                    .saturating_add(folder.mount_waiting);
                if needed > folder.backfill_total {
                    folder.backfill_total = needed;
                }
            }
        } else {
            maybe_clear_backfill(folder);
        }
        self.save_choice();
        true
    }

    /// Set or clear the optional facet on a folder.
    /// Blank/whitespace-only facet names are normalized to `None` so blank
    /// strings are never stored or sent downstream. Marks `facet_dirty` only on
    /// an actual post-setup change (including deliberate named → none clears so
    /// configure encodes `"facet": null`, while none → none omits `"facet"`).
    pub fn set_facet(&mut self, folder_id: &str, facet: Option<FacetOption>) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        let is_setting_up = folder.mode == FolderMode::SettingUp;
        let clean_facet = facet.and_then(|mut opt| {
            let trimmed = opt.name.trim().to_owned();
            if trimmed.is_empty() {
                None
            } else {
                opt.name = trimmed;
                Some(opt)
            }
        });
        let prev_name = folder
            .facet
            .as_ref()
            .map(|f| f.name.trim().to_owned())
            .filter(|s| !s.is_empty());
        let next_name = clean_facet.as_ref().map(|f| f.name.clone());
        folder.facet = clean_facet;
        if !is_setting_up
            && prev_name != next_name
            && let Some(ps) = self.photo_states.get_mut(folder_id)
        {
            ps.facet_dirty = true;
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        true
    }

    /// Scan a folder (recursively) and compute preview counts, total bytes,
    /// date span, and local fallback work estimate without sending anything.
    pub fn preview_folder(&mut self, folder_id: &str, span: Span) -> Option<PreviewSummary> {
        self.preview_folder_with_items(folder_id, span)
            .map(|(s, _)| s)
    }

    /// Compute preview counts and estimate items from an already-completed walk.
    /// Never reads bytes from non-local files (`!file.resident`).
    #[cfg(feature = "glow")]
    fn without_glow(&self, root: &Path, mut walk: WalkOutcome) -> WalkOutcome {
        if !walk.files.iter().any(|file| file.is_screenshot) {
            return walk;
        }
        let recent = self.load_recents();
        let vis = crate::glow::visibility::VisibilitySnapshot::load(&self.state_dir);
        walk.files.retain(|file| {
            !file.is_screenshot
                || !(vis.is_excluded(file.metadata.modified_ms)
                    || recent
                        .saved_ms(&root.join(&file.rel_path))
                        .is_some_and(|t| vis.is_excluded(t)))
        });
        walk
    }

    pub fn preview_from_walk(
        &mut self,
        folder_id: &str,
        span: Span,
        walk: Result<WalkOutcome, ListingError>,
    ) -> Option<(PreviewSummary, Vec<EstimateItem>)> {
        let idx = self.ledger.folders.iter().position(|f| f.id == folder_id)?;
        let root = self.ledger.folders[idx].path.clone();
        let kinds = self.ledger.folders[idx].kinds;
        let read_mount = self.ledger.folders[idx].reads_mount_contents();
        let shared_photo_path = self.shared_photo_path_active(&self.ledger.folders[idx]);
        let already_delivered: BTreeSet<String> = self.ledger.folders[idx]
            .files
            .iter()
            .filter(|(_, file)| file.delivered_to_journal)
            .map(|(path, _)| path.clone())
            .collect();

        let stamp = self.clock.now();
        let from_ms = span_start_ms(span, stamp.ms, self.clock.as_ref());
        let is_setting_up = self.ledger.folders[idx].mode == FolderMode::SettingUp;
        let include_sw = self.ledger.folders[idx].includes_software_packages();
        let walk = match walk {
            Ok(w) if !is_root_mount_down(&self.ledger.folders[idx], &w) => w,
            _ => {
                if is_setting_up {
                    self.ledger.folders[idx].software_packages_rechecking = false;
                }
                let summary = PreviewSummary {
                    span: Some(span),
                    failed: true,
                    ..PreviewSummary::default()
                };
                self.ledger.folders[idx].preview = Some(summary.clone());
                return Some((summary, Vec::new()));
            }
        };

        #[cfg(feature = "glow")]
        let mut walk = self.without_glow(&root, walk);
        #[cfg(not(feature = "glow"))]
        let mut walk = walk;
        let mut preview_blocked = downed_submounts(&self.ledger.folders[idx], &walk);
        preview_blocked.extend(walk.unreachable_prefixes.iter().cloned());
        let preview_excluded = if !include_sw {
            let (next_excluded, next_silent, effective_retire) =
                reconcile_excluded_packages(&self.ledger.folders[idx], &walk, &preview_blocked);
            if !effective_retire.is_empty() {
                walk.files
                    .retain(|f| !path_under_prefixes(&f.rel_path, &effective_retire));
            }
            if is_setting_up {
                let folder = &mut self.ledger.folders[idx];
                folder.limited_mount = walk.limited_mount;
                folder.software_packages_rechecking = false;
                folder.excluded_packages = next_excluded.clone();
                folder.silent_excluded_packages = next_silent;
            } else {
                self.ledger.folders[idx].limited_mount |= walk.limited_mount;
            }
            next_excluded
        } else {
            if is_setting_up {
                let folder = &mut self.ledger.folders[idx];
                folder.limited_mount = walk.limited_mount;
                folder.software_packages_rechecking = false;
                folder.excluded_packages.clear();
                folder.silent_excluded_packages.clear();
            } else {
                self.ledger.folders[idx].limited_mount |= walk.limited_mount;
            }
            Vec::new()
        };
        let mut summary = PreviewSummary {
            from_ms: (span != Span::All).then_some(from_ms),
            to_ms: (span != Span::All).then_some(stamp.ms),
            span: Some(span),
            unreadable: walk.unreadable,
            excluded_packages: preview_excluded,
            ..PreviewSummary::default()
        };
        let mut windows: BTreeSet<Window> = BTreeSet::new();
        let mut days: BTreeSet<String> = BTreeSet::new();
        let mut content_thoughts: u64 = 0;
        let mut estimate_items: Vec<EstimateItem> = Vec::new();

        for file in walk.files {
            if file.metadata.modified_ms < from_ms {
                continue;
            }
            if already_delivered.contains(&file.rel_path) {
                continue;
            }
            if !file.resident {
                if could_be_content_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                ) {
                    summary.mount_content_items += 1;
                    summary.mount_content_bytes =
                        summary.mount_content_bytes.saturating_add(file.size_bytes);
                    if !read_mount {
                        continue;
                    }
                    let kind = expected_mount_kind(
                        file.metadata.extension.as_deref(),
                        file.size_bytes,
                        file.is_screenshot,
                        kinds,
                        &self.supported,
                    );
                    summary.total_items += 1;
                    summary.content_items += 1;
                    summary.content_bytes = summary.content_bytes.saturating_add(file.size_bytes);
                    content_thoughts += 1;
                    match kind {
                        FileKind::Note => summary.notes += 1,
                        FileKind::Document => summary.documents += 1,
                        FileKind::Transcript => summary.transcripts += 1,
                        FileKind::Screenshot => summary.screenshots += 1,
                        FileKind::Photo => summary.photos += 1,
                        FileKind::Other => summary.other += 1,
                    }
                    let clamped_ms = file.metadata.modified_ms.min(stamp.ms);
                    summary.oldest_ms =
                        Some(summary.oldest_ms.map_or(clamped_ms, |o| o.min(clamped_ms)));
                    summary.newest_ms =
                        Some(summary.newest_ms.map_or(clamped_ms, |n| n.max(clamped_ms)));
                    let ev_stamp = self.clock.stamp_at(clamped_ms);
                    let w = ev_stamp.window();
                    days.insert(w.day.clone());
                    windows.insert(w);

                    if estimate_items.len() < MAX_ESTIMATE_ITEMS {
                        estimate_items.push(EstimateItem {
                            path: file.rel_path,
                            at: ev_stamp.rfc3339(),
                            file_type: file.metadata.extension.filter(|ft| {
                                !ft.is_empty()
                                    && ft.len() <= 64
                                    && !ft.chars().any(char::is_control)
                            }),
                            kind_hint: kind.kind_hint().map(str::to_owned),
                            content_hash: None,
                            has_content: true,
                        });
                    }
                    continue;
                }

                let (kind, delivery) = classify_file(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    None,
                    kinds,
                    &self.supported,
                );
                let delivery = if delivery == DeliveryMode::Content {
                    DeliveryMode::MetadataOnly
                } else {
                    delivery
                };
                if delivery == DeliveryMode::Ignore {
                    continue;
                }
                summary.total_items += 1;
                summary.metadata_only_items += 1;
                if shared_photo_path && kind == FileKind::Photo && kinds.photos {
                    summary.photos += 1;
                } else {
                    summary.other += 1;
                }
                let clamped_ms = file.metadata.modified_ms.min(stamp.ms);
                summary.oldest_ms =
                    Some(summary.oldest_ms.map_or(clamped_ms, |o| o.min(clamped_ms)));
                summary.newest_ms =
                    Some(summary.newest_ms.map_or(clamped_ms, |n| n.max(clamped_ms)));
                let ev_stamp = self.clock.stamp_at(clamped_ms);
                let w = ev_stamp.window();
                days.insert(w.day.clone());
                windows.insert(w);

                if estimate_items.len() < MAX_ESTIMATE_ITEMS {
                    estimate_items.push(EstimateItem {
                        path: file.rel_path,
                        at: ev_stamp.rfc3339(),
                        file_type: file.metadata.extension.filter(|ft| {
                            !ft.is_empty() && ft.len() <= 64 && !ft.chars().any(char::is_control)
                        }),
                        kind_hint: None,
                        content_hash: None,
                        has_content: false,
                    });
                }
                continue;
            }

            let note_bytes = read_classification(
                &root,
                &file.rel_path,
                file.metadata.extension.as_deref(),
                file.size_bytes,
                &self.supported,
            );
            let (kind, raw_delivery) = classify_file(
                file.metadata.extension.as_deref(),
                file.size_bytes,
                file.is_screenshot,
                note_bytes.as_deref(),
                kinds,
                &self.supported,
            );
            let delivery = if shared_photo_path
                && kind == FileKind::Photo
                && raw_delivery == DeliveryMode::Content
            {
                DeliveryMode::MetadataOnly
            } else {
                raw_delivery
            };
            if delivery == DeliveryMode::Ignore {
                continue;
            }
            summary.total_items += 1;
            match delivery {
                DeliveryMode::Content => {
                    summary.content_items += 1;
                    summary.content_bytes = summary.content_bytes.saturating_add(file.size_bytes);
                    content_thoughts += 1;
                    match kind {
                        FileKind::Note => summary.notes += 1,
                        FileKind::Document => summary.documents += 1,
                        FileKind::Transcript => summary.transcripts += 1,
                        FileKind::Screenshot => summary.screenshots += 1,
                        FileKind::Photo => summary.photos += 1,
                        FileKind::Other => summary.other += 1,
                    }
                }
                DeliveryMode::MetadataOnly => {
                    summary.metadata_only_items += 1;
                    if shared_photo_path && kind == FileKind::Photo && kinds.photos {
                        summary.photos += 1;
                    } else {
                        summary.other += 1;
                    }
                }
                DeliveryMode::Ignore => {}
            }
            let clamped_ms = file.metadata.modified_ms.min(stamp.ms);
            summary.oldest_ms = Some(summary.oldest_ms.map_or(clamped_ms, |o| o.min(clamped_ms)));
            summary.newest_ms = Some(summary.newest_ms.map_or(clamped_ms, |n| n.max(clamped_ms)));
            let ev_stamp = self.clock.stamp_at(clamped_ms);
            let w = ev_stamp.window();
            days.insert(w.day.clone());
            windows.insert(w);

            if estimate_items.len() < MAX_ESTIMATE_ITEMS {
                let has_content = delivery == DeliveryMode::Content;
                let content_hash = if has_content {
                    note_bytes.as_deref().map(sha256_hex)
                } else {
                    None
                };
                estimate_items.push(EstimateItem {
                    path: file.rel_path,
                    at: ev_stamp.rfc3339(),
                    file_type: file.metadata.extension.filter(|ft| {
                        !ft.is_empty() && ft.len() <= 64 && !ft.chars().any(char::is_control)
                    }),
                    kind_hint: if has_content {
                        kind.kind_hint().map(str::to_owned)
                    } else {
                        None
                    },
                    content_hash,
                    has_content,
                });
            }
        }

        summary.estimate = Some(BackfillEstimate {
            segments: windows.len() as u64,
            days: days.len() as u64,
            thoughts: content_thoughts,
            already_in_journal: 0,
            from_journal: false,
        });
        self.ledger.folders[idx].preview = Some(summary.clone());
        Some((summary, estimate_items))
    }

    /// Like `preview_folder`, also returning the capped `EstimateItem` list for
    /// `POST /app/devices/ingest/folder/estimate`.
    pub fn preview_folder_with_items(
        &mut self,
        folder_id: &str,
        span: Span,
    ) -> Option<(PreviewSummary, Vec<EstimateItem>)> {
        let root = self.folder_path(folder_id)?;
        let include_sw = self.includes_software_packages(folder_id);
        let recents = self.load_recents();
        let cancel = AtomicBool::new(false);
        let walk =
            walk_folder_system_with_options(&root, &recents, &cancel, &HashMap::new(), include_sw);
        self.preview_from_walk(folder_id, span, walk)
    }

    /// Replace the cached preview estimate with the journal's own estimate.
    pub fn set_journal_estimate(&mut self, folder_id: &str, estimate: BackfillEstimate) {
        if let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id)
            && let Some(preview) = folder.preview.as_mut()
        {
            preview.estimate = Some(estimate);
        }
    }

    /// Confirm setup (or "bring in older files") from an already-completed walk.
    /// Non-local content-eligible files are recorded as `mount_candidates` with
    /// zero bytes read; details-only files enqueue immediately from metadata.
    pub fn confirm_folder_from_walk(
        &mut self,
        folder_id: &str,
        span: Span,
        walk: WalkOutcome,
    ) -> Result<(), String> {
        self.confirm_folder_from_walk_with_photo_probes(folder_id, span, walk, Vec::new(), false)
    }

    /// Confirm setup (or "bring in older files") from an already-completed walk
    /// along with bounded photo metadata probes computed outside the engine lock.
    pub fn confirm_folder_from_walk_with_photo_probes(
        &mut self,
        folder_id: &str,
        span: Span,
        walk: WalkOutcome,
        photo_probes: Vec<PhotoMetadataProbeResult>,
        allow_remote_photos: bool,
    ) -> Result<(), String> {
        self.read_photos_again(folder_id, true);
        let idx = self
            .ledger
            .folders
            .iter()
            .position(|f| f.id == folder_id)
            .ok_or_else(|| "not_found".to_owned())?;
        if self.ledger.folders[idx].mode == FolderMode::Off {
            return Err("off".into());
        }
        if !self.ledger.folders[idx].kinds.any_selected() {
            return Err("no_kinds_selected".into());
        }
        if is_root_mount_down(&self.ledger.folders[idx], &walk) {
            self.ledger.folders[idx].attention = Some(FolderAttention::Unmounted);
            self.ledger.folders[idx].software_packages_rechecking = false;
            return Err("unmounted".into());
        }
        let stamp = self.clock.now();
        let from_ms = span_start_ms(span, stamp.ms, self.clock.as_ref());
        let root = self.ledger.folders[idx].path.clone();
        let kinds = self.ledger.folders[idx].kinds;
        let include_sw = self.ledger.folders[idx].includes_software_packages();
        let was_setting_up = self.ledger.folders[idx].mode == FolderMode::SettingUp;
        let was_returning = self.ledger.folders[idx].returning;
        let restored_paused = self.ledger.folders[idx].pause_during_setup;
        let shared_photo_path = self.shared_photo_path_active(&self.ledger.folders[idx]);
        let holds_photos = self.holds_photos(&self.ledger.folders[idx]);
        let opted_in = self.ledger.folders[idx].photo_path_opted_in == Some(true);
        #[cfg(feature = "glow")]
        let mut walk = self.without_glow(&root, walk);
        #[cfg(not(feature = "glow"))]
        let mut walk = walk;
        self.update_png_mark_cache(folder_id, &walk);

        let downed = downed_submounts(&self.ledger.folders[idx], &walk);
        let mut blocked_prefixes = downed.clone();
        blocked_prefixes.extend(walk.unreachable_prefixes.iter().cloned());

        let effective_retire: Vec<String>;
        let cleared_span_prefixes: Vec<String>;
        let before = self.ledger.folders[idx].clone();
        if include_sw {
            let folder = &mut self.ledger.folders[idx];
            folder.excluded_packages.clear();
            folder.silent_excluded_packages.clear();
            effective_retire = Vec::new();
            cleared_span_prefixes = folder
                .software_span_prefixes
                .iter()
                .filter(|prefix| !prefix_overlaps_blocked(prefix, &blocked_prefixes))
                .cloned()
                .collect();
        } else {
            let (next_excluded, next_silent, retire) =
                reconcile_excluded_packages(&self.ledger.folders[idx], &walk, &blocked_prefixes);
            if !retire.is_empty() {
                walk.files
                    .retain(|f| !path_under_prefixes(&f.rel_path, &retire));
                if let Some(cache) = self.ignored_cache.get_mut(folder_id) {
                    cache.retain(|rel, _| !path_under_prefixes(rel, &retire));
                }
            }
            let folder = &mut self.ledger.folders[idx];
            retire_software_packages(folder, &self.state_dir, &retire);
            folder.excluded_packages = next_excluded;
            folder.silent_excluded_packages = next_silent;
            folder.software_span_prefixes.clear();
            effective_retire = retire;
            cleared_span_prefixes = Vec::new();
        }
        let photo_walk_snapshot = if opted_in && kinds.photos {
            Some((
                walked_to_photo_files(&walk.files, &walk.mounted_subdirs),
                walk.mounted_subdirs.clone(),
                walk.complete,
            ))
        } else {
            None
        };
        let called_away = self.called_away.clone();

        let folder = &mut self.ledger.folders[idx];
        folder.mode = if folder.pause_during_setup || folder.mode == FolderMode::Paused {
            FolderMode::Paused
        } else {
            FolderMode::On
        };
        folder.pause_during_setup = false;
        folder.returning = true;
        folder.folder_seen = true;
        folder.attention = None;
        folder.timeout_streak = 0;
        folder.mount_backoff_until_ms = None;
        folder.last_checked_ms = Some(stamp.ms);
        folder.last_walk_complete = walk.complete;
        folder.software_packages_rechecking = false;
        let listed: BTreeSet<String> = walk
            .files
            .iter()
            .map(|file| file.rel_path.clone())
            .collect();
        folder.cant_read = walk.unreadable;
        folder.limited_mount = walk.limited_mount || !downed.is_empty();
        folder.root_is_mountpoint = Some(walk.root_is_mountpoint);
        folder.root_fs_type = walk.root_fs_type;
        folder.mounted_subdirs = walk.mounted_subdirs.union(&downed).cloned().collect();
        folder.span_from_ms = Some(match folder.span_from_ms {
            Some(prev) => prev.min(from_ms),
            None => from_ms,
        });

        let waiting_paths: BTreeSet<_> = folder
            .pending
            .iter()
            .filter(|ev| ev.verb != ActivityVerb::Renamed || ev.delivery == DeliveryMode::Content)
            .map(|event| event.rel_path.clone())
            .collect();
        let mut queued_now = 0u64;
        let mut mount_candidates: Vec<MountCandidate> = Vec::new();
        let mut new_pending: Vec<Option<PendingEvent>> = Vec::new();
        let mut replaced_indices: HashMap<String, usize> = HashMap::new();
        for file in walk.files {
            // At quit, a later choice such as Off can't wait for this one to be read through.
            let away = called_away.as_ref().map(|away| away()).unwrap_or_default();
            if away.command && away.quitting {
                *folder = before;
                return Err("quitting".into());
            }
            if waiting_paths.contains(&file.rel_path) {
                continue;
            }
            if let Some(existing) = folder.files.get_mut(&file.rel_path) {
                if existing.delivered_to_journal {
                    existing.excluded_software_package = false;
                    continue;
                }
                if (existing.pending_revision_save_ms.is_some()
                    || (existing.delivery == DeliveryMode::Ignore
                        && !existing.excluded_before_span))
                    && existing.size_bytes == file.size_bytes
                    && existing.mtime_ns == file.mtime_ns
                {
                    continue;
                }
            }
            let sight = folder.inventory.sight(
                &file.rel_path,
                file.metadata.modified_ms,
                stamp.ms,
                was_setting_up || folder.files.contains_key(&file.rel_path),
            );
            folder.inventory.settled(&file.rel_path);
            if file.metadata.modified_ms < from_ms {
                folder.files.insert(
                    file.rel_path.clone(),
                    TrackedFile {
                        rel_path: file.rel_path,
                        inode: file.inode,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        content_hash: None,
                        kind: FileKind::Other,
                        delivery: DeliveryMode::Ignore,
                        delivered_to_journal: false,
                        excluded_before_span: true,
                        excluded_software_package: false,
                        last_sent_hash: None,
                        last_note_text: None,
                        last_note_ms: None,
                        pending_revision_save_ms: None,
                        pending_revision_hash: None,
                    },
                );
                continue;
            }

            if !file.resident {
                if could_be_content_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                ) {
                    if folder
                        .files
                        .get(&file.rel_path)
                        .is_some_and(|t| t.excluded_before_span)
                    {
                        folder.files.remove(&file.rel_path);
                    }
                    let ev_ms = sight.at_ms;
                    let is_backfill = self.clock.stamp_at(ev_ms).window_end_ms() <= stamp.ms;
                    if folder.reads_mount_contents() {
                        folder.inventory.defer(&file.rel_path, sight);
                    }
                    mount_candidates.push(MountCandidate {
                        rel_path: file.rel_path,
                        inode: file.inode,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        metadata: file.metadata,
                        is_screenshot_from_recents: file.is_screenshot,
                        is_backfill,
                        is_revision: false,
                    });
                    continue;
                }

                let (kind, delivery) = classify_file(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    None,
                    kinds,
                    &self.supported,
                );
                let delivery = if delivery == DeliveryMode::Content {
                    DeliveryMode::MetadataOnly
                } else {
                    delivery
                };
                if delivery == DeliveryMode::Ignore {
                    continue;
                }
                let ev_ms = sight.at_ms;
                let ev_stamp = self.clock.stamp_at(ev_ms);
                let window = ev_stamp.window();
                let window_end_ms = ev_stamp.window_end_ms();
                let is_backfill = window_end_ms <= stamp.ms;
                let event_id = event_id_for(&folder.id, &file.rel_path, ActivityVerb::Added, ev_ms);

                if let Some(prev_idx) =
                    replaced_indices.insert(file.rel_path.clone(), new_pending.len())
                {
                    new_pending[prev_idx] = None;
                }
                new_pending.push(Some(PendingEvent {
                    id: event_id,
                    rel_path: file.rel_path.clone(),
                    previous_path: None,
                    verb: ActivityVerb::Added,
                    already_there: sight.already_there,
                    kind,
                    delivery,
                    event_ms: ev_ms,
                    observed_ms: stamp.ms,
                    offset_s: ev_stamp.offset_s,
                    window,
                    window_end_ms,
                    metadata: file.metadata,
                    content_hash: None,
                    note_payload: None,
                    note_is_diff: false,
                    is_revision: false,
                    backfill: is_backfill,
                    retry_at_ms: None,
                    tries: 0,
                    staged_file: None,
                    from_mount_read: false,
                }));
                folder.files.insert(
                    file.rel_path.clone(),
                    TrackedFile {
                        rel_path: file.rel_path,
                        inode: file.inode,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        content_hash: None,
                        kind,
                        delivery,
                        delivered_to_journal: false,
                        excluded_before_span: false,
                        excluded_software_package: false,
                        last_sent_hash: None,
                        last_note_text: None,
                        last_note_ms: None,
                        pending_revision_save_ms: None,
                        pending_revision_hash: None,
                    },
                );
                queued_now += 1;
                continue;
            }

            let note_bytes = read_classification(
                &root,
                &file.rel_path,
                file.metadata.extension.as_deref(),
                file.size_bytes,
                &self.supported,
            );
            let (kind, raw_delivery) = classify_file(
                file.metadata.extension.as_deref(),
                file.size_bytes,
                file.is_screenshot,
                note_bytes.as_deref(),
                kinds,
                &self.supported,
            );
            let delivery = if shared_photo_path
                && kind == FileKind::Photo
                && raw_delivery == DeliveryMode::Content
            {
                DeliveryMode::MetadataOnly
            } else {
                raw_delivery
            };
            if delivery == DeliveryMode::Ignore {
                continue;
            }

            let is_held = holds_photos && kind == FileKind::Photo;
            let content_hash = if delivery == DeliveryMode::Content && !is_held {
                if let Some(ref nb) = note_bytes {
                    Some(sha256_hex(nb))
                } else {
                    let photo_counter = if !file.is_screenshot
                        && is_still_photo_ext(file.metadata.extension.as_deref())
                    {
                        Some(self.photo_counters.as_ref())
                    } else {
                        None
                    };
                    local::hash_file_counted(
                        &root,
                        &file.rel_path,
                        self.supported.max_content_bytes,
                        photo_counter,
                    )
                    .ok()
                }
            } else {
                None
            };
            let note_text = if kind == FileKind::Note && delivery == DeliveryMode::Content {
                note_bytes
                    .as_deref()
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .map(str::to_owned)
            } else {
                None
            };

            let left = folder
                .left_names
                .get(&file.rel_path)
                .filter(|_| kind == FileKind::Note)
                .copied();
            let ev_ms = change_ms(sight.at_ms, left, stamp.ms);
            let ev_stamp = self.clock.stamp_at(ev_ms);
            let window = ev_stamp.window();
            let window_end_ms = ev_stamp.window_end_ms();
            let is_backfill = window_end_ms <= stamp.ms;
            let event_id = event_id_for(&folder.id, &file.rel_path, ActivityVerb::Added, ev_ms);

            if let Some(prev_idx) =
                replaced_indices.insert(file.rel_path.clone(), new_pending.len())
            {
                new_pending[prev_idx] = None;
            }
            new_pending.push(Some(PendingEvent {
                id: event_id,
                rel_path: file.rel_path.clone(),
                previous_path: None,
                verb: ActivityVerb::Added,
                already_there: sight.already_there,
                kind,
                delivery,
                event_ms: ev_ms,
                observed_ms: stamp.ms,
                offset_s: ev_stamp.offset_s,
                window,
                window_end_ms,
                metadata: file.metadata,
                content_hash: content_hash.clone(),
                note_payload: note_text.clone(),
                note_is_diff: false,
                is_revision: false,
                backfill: is_backfill,
                retry_at_ms: None,
                tries: 0,
                staged_file: None,
                from_mount_read: false,
            }));
            folder.files.insert(
                file.rel_path.clone(),
                TrackedFile {
                    rel_path: file.rel_path,
                    inode: file.inode,
                    size_bytes: file.size_bytes,
                    mtime_ns: file.mtime_ns,
                    content_hash,
                    kind,
                    delivery,
                    delivered_to_journal: false,
                    excluded_before_span: false,
                    excluded_software_package: false,
                    last_sent_hash: None,
                    last_note_text: None,
                    last_note_ms: None,
                    pending_revision_save_ms: None,
                    pending_revision_hash: None,
                },
            );
            queued_now += 1;
        }

        if !replaced_indices.is_empty() {
            folder
                .pending
                .retain(|p| !replaced_indices.contains_key(&p.rel_path));
            folder.pending.extend(new_pending.into_iter().flatten());
        }

        mount_candidates.sort_by(|a, b| {
            b.metadata
                .modified_ms
                .cmp(&a.metadata.modified_ms)
                .then_with(|| a.rel_path.cmp(&b.rel_path))
        });
        folder.mount_candidates = mount_candidates;
        refresh_mount_waiting(folder);
        refresh_mount_unread(folder, |rel| {
            blocked_prefixes.iter().any(|sub| path_under_dir(rel, sub))
        });
        let mount_planned = if folder.reads_mount_contents() {
            folder.mount_waiting
        } else {
            0
        };
        let planned = queued_now.saturating_add(mount_planned);
        if planned > 0 {
            folder.backfill_total = folder.backfill_done.saturating_add(planned);
        }
        if let Some(((all_walked, photo_walked), mounts, complete)) = photo_walk_snapshot {
            // Made even while the journal can't be asked, so a missing one is a lost one.
            let is_new_photo_state = !self.photo_states.contains_key(folder_id);
            let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
            if was_setting_up && (!was_returning || is_new_photo_state) {
                ps.prepare_new_folder_setup();
            }
            if was_setting_up && restored_paused {
                ps.pause_dirty = true;
            }
            if shared_photo_path {
                if !ps.uncovered_software_prefixes.is_empty() && !ps.has_photo_history_opted_in() {
                    ps.hold_out_uncovered_software_photos(&all_walked, &blocked_prefixes);
                }
                ps.apply_walk_and_probes(
                    &all_walked,
                    &photo_walked,
                    photo_probes,
                    complete,
                    &mounts,
                    &blocked_prefixes,
                    allow_remote_photos,
                );
                if !ps.uncovered_software_prefixes.is_empty() {
                    ps.complete_uncovered_software_prefixes(&photo_walked, &blocked_prefixes);
                }
            } else {
                ps.follow_held_out(
                    &all_walked,
                    (complete && blocked_prefixes.is_empty()).then_some(&mounts),
                );
            }
            self.save_photo_state(folder_id);
        }
        let folder = &mut self.ledger.folders[idx];
        let cleared_set: BTreeSet<&str> =
            cleared_span_prefixes.iter().map(String::as_str).collect();
        let mut outside_prefixes = blocked_prefixes;
        if !include_sw {
            outside_prefixes.extend(effective_retire.iter().cloned());
        } else {
            for prefix in &folder.software_span_prefixes {
                if !cleared_set.contains(prefix.as_str()) {
                    outside_prefixes.insert(prefix.clone());
                }
            }
        }
        folder.inventory.finish(
            stamp.ms,
            walk.complete,
            &outside_prefixes,
            &listed,
            |path| folder.files.contains_key(path),
        );
        for prefix in &cleared_span_prefixes {
            folder.files.retain(|rel, tracked| {
                !(tracked.excluded_software_package
                    && path_in_prefix(rel, prefix)
                    && !listed.contains(rel))
            });
            folder.software_span_prefixes.remove(prefix);
            folder.inventory.cover_prefix(prefix);
        }
        self.save_choice();
        Ok(())
    }

    /// Confirm setup (or "bring in older files") for one folder. Transitions
    /// the folder to `On` and enqueues eligible existing files within `span`
    /// without re-sending items already delivered to this journal.
    pub fn confirm_folder(&mut self, folder_id: &str, span: Span) -> Result<(), String> {
        let root = self
            .folder_path(folder_id)
            .ok_or_else(|| "not_found".to_owned())?;
        let include_sw = self.includes_software_packages(folder_id);
        let recents = self.load_recents();
        let cancel = AtomicBool::new(false);
        let walk =
            walk_folder_system_with_options(&root, &recents, &cancel, &HashMap::new(), include_sw)
                .map_err(|_| "unreadable".to_owned())?;
        self.confirm_folder_from_walk(folder_id, span, walk)
    }

    /// Pause syncing for one folder. Scanning continues so no changes are skipped;
    /// delivery waits until `resume_folder` is called.
    pub fn pause_folder(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        if folder.mode == FolderMode::On {
            folder.mode = FolderMode::Paused;
            if let Some(ps) = self.photo_states.get_mut(folder_id) {
                ps.pause_dirty = true;
                self.save_photo_state(folder_id);
            }
            self.save_choice();
            return true;
        }
        false
    }

    /// Resume syncing for one paused folder. Queued changes deliver immediately.
    pub fn resume_folder(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        if folder.mode == FolderMode::Paused {
            folder.mode = FolderMode::On;
            if let Some(ps) = self.photo_states.get_mut(folder_id) {
                ps.pause_dirty = true;
                self.save_photo_state(folder_id);
            }
            self.save_choice();
            return true;
        }
        false
    }

    /// Turn a folder off. Stops watching and drops unsent queue entries;
    /// already-delivered journal records stay intact so re-enabling won't duplicate.
    pub fn turn_off_folder(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        let had_photo_path = self.ledger.folders[idx].photo_path_opted_in == Some(true)
            || self.photo_states.contains_key(folder_id);
        let folder = &mut self.ledger.folders[idx];
        folder.mode = FolderMode::Off;
        folder.inventory = Default::default();
        folder.pause_during_setup = false;
        folder.pending.clear();
        self.let_go.borrow_mut().insert(folder_id.to_owned());
        for tracked in folder.files.values_mut() {
            tracked.pending_revision_save_ms = None;
            tracked.pending_revision_hash = None;
        }
        folder.backfill_total = 0;
        folder.backfill_done = 0;
        folder.attention = None;
        folder.mount_candidates.clear();
        refresh_mount_waiting(folder);
        folder.mount_backoff_until_ms = None;
        folder.timeout_streak = 0;
        folder.mount_file_set_aside.clear();
        folder.last_mount_batch_ms = None;
        folder.software_span_prefixes.clear();
        folder.software_packages_rechecking = false;
        folder.refused_files.clear();
        folder.mount_unread.clear();
        self.clear_folder_caches(folder_id);
        if had_photo_path {
            self.ledger
                .pending_photo_turn_offs
                .insert(folder_id.to_owned());
            if let Some(ps) = self.photo_states.get_mut(folder_id) {
                ps.pending_wanted.clear();
                ps.runtime_collection = None;
                ps.clear_uncovered_software_prefixes();
                self.save_photo_state(folder_id);
            }
        }
        self.save_choice();
        true
    }

    /// Start turning a previously off folder back on (enters `SettingUp` with
    /// `returning = true` so the owner picks how far back to catch up).
    pub fn turn_on_folder(&mut self, folder_id: &str) -> bool {
        self.read_photos_again(folder_id, true);
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        self.ledger.folders[idx].mode = FolderMode::SettingUp;
        self.ledger.folders[idx].returning = true;
        let was_pending_turn_off = self.ledger.pending_photo_turn_offs.remove(folder_id);
        if self.ledger.folders[idx].photo_path_opted_in == Some(true) {
            let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
            ps.reenable(was_pending_turn_off);
            self.save_photo_state(folder_id);
        }
        self.save_choice();
        true
    }

    /// Remove a folder from the app completely (nothing changes on disk or in
    /// the journal).
    pub fn remove_folder(&mut self, folder_id: &str) -> bool {
        let had_photo_path = self
            .ledger
            .folders
            .iter()
            .any(|f| f.id == folder_id && f.photo_path_opted_in == Some(true))
            || self.photo_states.contains_key(folder_id);
        let before = self.ledger.folders.len();
        self.ledger.folders.retain(|f| f.id != folder_id);
        let removed = self.ledger.folders.len() != before;
        if removed {
            self.clear_folder_caches(folder_id);
            self.photo_states.remove(folder_id);
            self.unread_photos.remove(folder_id);
            self.let_go.borrow_mut().insert(folder_id.to_owned());
            if had_photo_path {
                self.ledger
                    .pending_photo_turn_offs
                    .insert(folder_id.to_owned());
            }
            self.save_choice();
        }
        removed
    }

    /// Pairing principle 9: a new journal pairing restarts first setup on all
    /// active/paused folders while keeping the owner's granted folders, kinds,
    /// and facet choice. Already confirmed changes follow the new pairing.
    pub fn restart_setup(&mut self) {
        // Until the list is saved as asking again, it is as it was for the journal before
        // this one. A mark beside it says so, for a restart.
        self.setup_owed.set(true);
        if self.list_fault.is_some() {
            let _ = fs::write(self.state_dir.join(SETUP_OWED_FILE), b"");
            return;
        }
        self.ignored_cache.clear();
        self.png_mark_cache.clear();
        self.ledger.pending_photo_turn_offs.clear();
        for folder in &mut self.ledger.folders {
            if matches!(folder.mode, FolderMode::On | FolderMode::Paused) {
                folder.pause_during_setup = folder.mode == FolderMode::Paused;
                folder.mode = FolderMode::SettingUp;
                folder.returning = true;
            }
            folder.backfill_total = 0;
            folder.backfill_done = 0;
            folder.items_taken_in = 0;
            folder.last_taken_in_ms = None;
            folder.fallback_to_details = 0;
            folder.span_from_ms = None;
            folder.inventory = Default::default();
            folder.preview = None;
            folder.mount_candidates.clear();
            refresh_mount_waiting(folder);
            folder.mount_backoff_until_ms = None;
            folder.mount_file_set_aside.clear();
            folder.last_mount_batch_ms = None;
            folder.left_names.clear();
            folder.software_span_prefixes.clear();
            folder.software_packages_rechecking = false;
            folder.refused_files.clear();
            folder.mount_unread.clear();
            for tracked in folder.files.values_mut() {
                tracked.delivered_to_journal = false;
                tracked.excluded_software_package = false;
                tracked.last_sent_hash = None;
                tracked.last_note_text = None;
                tracked.last_note_ms = None;
            }
        }
        let folder_flags: Vec<(String, bool)> = self
            .ledger
            .folders
            .iter()
            .map(|f| (f.id.clone(), f.pause_during_setup))
            .collect();
        for (id, paused_during_setup) in folder_flags {
            self.read_photos_again(&id, true);
            if let Some(ps) = self.photo_states.get_mut(&id) {
                ps.restart_setup();
                ps.pause_dirty = paused_during_setup;
                self.save_photo_state(&id);
            }
        }
        if self.save().is_err() {
            let _ = fs::write(self.state_dir.join(SETUP_OWED_FILE), b"");
        }
    }

    /// True while the folder is still in `SettingUp` mode (before owner confirmation).
    pub fn is_setting_up(&self, folder_id: &str) -> bool {
        self.ledger
            .folders
            .iter()
            .any(|f| f.id == folder_id && f.mode == FolderMode::SettingUp)
    }

    /// Validation-only walk handler for folders in `SettingUp` mode: updates
    /// reachability/attention and `last_checked_ms` without changing `mode` or
    /// enqueueing any files before owner confirmation.
    pub fn validate_setting_up_walk(
        &mut self,
        folder_id: &str,
        walk: Result<WalkOutcome, ListingError>,
    ) -> bool {
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        if self.ledger.folders[idx].mode != FolderMode::SettingUp {
            return false;
        }
        let now_ms = self.clock.now_ms();
        let prev_attention = self.ledger.folders[idx].attention;
        let next_attention = match walk {
            Ok(w) => {
                if is_root_mount_down(&self.ledger.folders[idx], &w) {
                    Some(FolderAttention::Unmounted)
                } else {
                    None
                }
            }
            Err(ListingError::Missing) => {
                let folder = &self.ledger.folders[idx];
                let was_non_local_mount = folder.root_is_mountpoint == Some(true)
                    || folder
                        .root_fs_type
                        .is_some_and(|fs| !local::supports_content(fs))
                    || (folder.root_is_mountpoint.is_none()
                        && folder.root_fs_type.is_none()
                        && folder.limited_mount);
                Some(if was_non_local_mount {
                    FolderAttention::Unmounted
                } else {
                    FolderAttention::Missing
                })
            }
            Err(ListingError::Incomplete(_)) => Some(FolderAttention::Unreadable),
        };
        let folder = &mut self.ledger.folders[idx];
        folder.attention = next_attention;
        folder.timeout_streak = 0;
        folder.software_packages_rechecking = false;
        if next_attention.is_none() {
            folder.mount_backoff_until_ms = None;
        }
        folder.last_checked_ms = Some(now_ms);
        if prev_attention != next_attention {
            let _ = self.save();
            true
        } else {
            false
        }
    }

    /// Record that walking a folder timed out or stalled on a hung mount.
    /// Keeps tracked files and mount identity intact so no false removals occur.
    /// Background timeouts require `WALK_TIMEOUT_THRESHOLD` consecutive stalls
    /// before raising `Unreadable`; explicit owner actions (`interactive = true`)
    /// surface immediately.
    pub fn record_walk_timeout(&mut self, folder_id: &str, interactive: bool) {
        const WALK_TIMEOUT_THRESHOLD: u8 = 2;
        let now_ms = self.clock.now_ms();
        let mut dirty = false;
        if let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) {
            folder.software_packages_rechecking = false;
            folder.timeout_streak = if interactive {
                WALK_TIMEOUT_THRESHOLD
            } else {
                folder.timeout_streak.saturating_add(1)
            };
            folder.last_checked_ms = Some(now_ms);
            folder.mount_backoff_until_ms = Some(now_ms.saturating_add(MOUNT_FAILURE_BACKOFF_MS));
            if folder.timeout_streak >= WALK_TIMEOUT_THRESHOLD {
                folder.attention = Some(FolderAttention::Unreadable);
                dirty = true;
            }
        }
        if dirty {
            let _ = self.save();
        }
    }

    /// Release due document revisions for folders currently in `SettingUp` mode.
    pub fn release_setting_up_revisions(&mut self) -> bool {
        let now_ms = self.clock.now_ms();
        let mut dirty = false;
        for idx in 0..self.ledger.folders.len() {
            if self.ledger.folders[idx].mode == FolderMode::SettingUp
                && !self.ledger.folders[idx].limited_mount
            {
                dirty |= self.release_due_revisions(idx, now_ms, None);
            }
        }
        if dirty {
            let _ = self.save();
        }
        dirty
    }

    /// Scan every `On` and `Paused` folder on disk, reconciling additions,
    /// edits, renames, one-hour document revisions, and delete-before-send.
    /// Notice `Paused` folders STILL scan so changes are never skipped — only
    /// delivery waits until resume.
    pub fn scan_all(&mut self) {
        let cancel = AtomicBool::new(false);
        let mut dirty = self.release_setting_up_revisions();
        let targets = self.active_scan_targets();
        if targets.is_empty() {
            if dirty {
                let _ = self.save();
            }
            return;
        }
        let recents = self.load_recents();
        for (folder_id, root) in targets {
            let png_cache = self.png_mark_cache_snapshot(&folder_id);
            let include_sw = self.includes_software_packages(&folder_id);
            let walk =
                walk_folder_system_with_options(&root, &recents, &cancel, &png_cache, include_sw);
            if self.apply_walk(&folder_id, walk) {
                dirty = true;
            }
        }
        if dirty {
            let _ = self.save();
        }
    }

    /// Reconcile one already-completed walk into the engine ledger.
    /// Never reads bytes from non-local files (`!file.resident`).
    pub fn apply_walk(&mut self, folder_id: &str, walk: Result<WalkOutcome, ListingError>) -> bool {
        self.apply_walk_with_photo_probes(folder_id, walk, Vec::new(), false)
    }

    /// Reconcile one already-completed walk together with bounded photo
    /// metadata probes computed outside the engine lock.
    pub fn apply_walk_with_photo_probes(
        &mut self,
        folder_id: &str,
        walk: Result<WalkOutcome, ListingError>,
        photo_probes: Vec<PhotoMetadataProbeResult>,
        allow_remote_photos: bool,
    ) -> bool {
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        if !matches!(
            self.ledger.folders[idx].mode,
            FolderMode::On | FolderMode::Paused
        ) {
            return false;
        }
        self.read_photos_again(folder_id, false);
        let now_ms = self.clock.now_ms();
        let root = self.ledger.folders[idx].path.clone();
        let kinds = self.ledger.folders[idx].kinds;
        let include_sw = self.ledger.folders[idx].includes_software_packages();
        let shared_photo_path = self.shared_photo_path_active(&self.ledger.folders[idx]);
        let holds_photos = self.holds_photos(&self.ledger.folders[idx]);
        let opted_in = self.ledger.folders[idx].photo_path_opted_in == Some(true);

        let mut changed = false;
        let (walk, downed_submounts) = match walk {
            Ok(w) => {
                if is_root_mount_down(&self.ledger.folders[idx], &w) {
                    let folder = &mut self.ledger.folders[idx];
                    folder.attention = Some(FolderAttention::Unmounted);
                    folder.last_checked_ms = Some(now_ms);
                    folder.last_walk_complete = false;
                    folder.software_packages_rechecking = false;
                    folder.mount_candidates.clear();
                    refresh_mount_waiting(folder);
                    return false;
                }
                let folder = &mut self.ledger.folders[idx];
                let prev_identity = (
                    folder.root_is_mountpoint,
                    folder.root_fs_type,
                    folder.limited_mount,
                    folder.mounted_subdirs.clone(),
                );
                let downed = downed_submounts(folder, &w);
                folder.attention = None;
                folder.timeout_streak = 0;
                folder.folder_seen = true;
                folder.last_checked_ms = Some(now_ms);
                folder.last_walk_complete = w.complete;
                folder.software_packages_rechecking = false;
                folder.cant_read = w.unreadable;
                folder.limited_mount = w.limited_mount || !downed.is_empty();
                folder.root_is_mountpoint = Some(w.root_is_mountpoint);
                folder.root_fs_type = w.root_fs_type;
                folder.mounted_subdirs = w.mounted_subdirs.union(&downed).cloned().collect();
                if prev_identity
                    != (
                        folder.root_is_mountpoint,
                        folder.root_fs_type,
                        folder.limited_mount,
                        folder.mounted_subdirs.clone(),
                    )
                {
                    changed = true;
                }
                (w, downed)
            }
            Err(ListingError::Missing) => {
                let folder = &mut self.ledger.folders[idx];
                let was_non_local_mount = folder.root_is_mountpoint == Some(true)
                    || folder
                        .root_fs_type
                        .is_some_and(|fs| !local::supports_content(fs))
                    || (folder.root_is_mountpoint.is_none()
                        && folder.root_fs_type.is_none()
                        && folder.limited_mount);
                folder.attention = Some(if was_non_local_mount {
                    FolderAttention::Unmounted
                } else {
                    FolderAttention::Missing
                });
                folder.last_checked_ms = Some(now_ms);
                folder.last_walk_complete = false;
                folder.software_packages_rechecking = false;
                return false;
            }
            Err(ListingError::Incomplete(_)) => {
                let folder = &mut self.ledger.folders[idx];
                folder.attention = Some(FolderAttention::Unreadable);
                folder.last_checked_ms = Some(now_ms);
                folder.last_walk_complete = false;
                folder.software_packages_rechecking = false;
                return false;
            }
        };

        #[cfg(feature = "glow")]
        let mut walk = self.without_glow(&root, walk);
        #[cfg(not(feature = "glow"))]
        let mut walk = walk;
        self.update_png_mark_cache(folder_id, &walk);

        let mut blocked_prefixes = downed_submounts.clone();
        blocked_prefixes.extend(walk.unreachable_prefixes.iter().cloned());

        let effective_retire: Vec<String>;
        if !include_sw {
            let (next_excluded, next_silent, retire) =
                reconcile_excluded_packages(&self.ledger.folders[idx], &walk, &blocked_prefixes);
            if !retire.is_empty() {
                walk.files
                    .retain(|f| !path_under_prefixes(&f.rel_path, &retire));
                if let Some(cache) = self.ignored_cache.get_mut(folder_id) {
                    cache.retain(|rel, _| !path_under_prefixes(rel, &retire));
                }
            }
            changed |=
                retire_software_packages(&mut self.ledger.folders[idx], &self.state_dir, &retire);
            let folder = &mut self.ledger.folders[idx];
            if folder.excluded_packages != next_excluded {
                folder.excluded_packages = next_excluded;
                changed = true;
            }
            if folder.silent_excluded_packages != next_silent {
                folder.silent_excluded_packages = next_silent;
                changed = true;
            }
            if !folder.software_span_prefixes.is_empty() {
                folder.software_span_prefixes.clear();
                changed = true;
            }
            effective_retire = retire;
        } else {
            effective_retire = Vec::new();
            let folder = &mut self.ledger.folders[idx];
            if !folder.excluded_packages.is_empty() {
                folder.excluded_packages.clear();
                changed = true;
            }
            if !folder.silent_excluded_packages.is_empty() {
                folder.silent_excluded_packages.clear();
                changed = true;
            }
        }

        let photo_walk_snapshot = if opted_in && kinds.photos {
            Some((
                walked_to_photo_files(&walk.files, &walk.mounted_subdirs),
                walk.mounted_subdirs.clone(),
                walk.complete,
            ))
        } else {
            None
        };

        let prev_backfill: BTreeSet<String> = self.ledger.folders[idx]
            .mount_candidates
            .iter()
            .filter(|c| c.is_backfill)
            .map(|c| c.rel_path.clone())
            .collect();

        let mut seen_paths: BTreeSet<String> = BTreeSet::new();
        let mut inventory = self.ledger.folders[idx].inventory.clone();
        let mut walked_meta: HashMap<String, (u64, i128, PlatformMetadata)> = HashMap::new();
        let mut new_candidates: Vec<WalkedFile> = Vec::new();
        let mut modified_candidates: Vec<WalkedFile> = Vec::new();
        let mut unsettled_new: BTreeSet<(u64, u64)> = BTreeSet::new();
        let mut unsettled_paths: BTreeSet<String> = BTreeSet::new();
        let mut yielded_early = false;

        for file in walk.files {
            seen_paths.insert(file.rel_path.clone());
            if self.ledger.folders[idx]
                .files
                .get(&file.rel_path)
                .is_some_and(|t| t.pending_revision_save_ms.is_some())
            {
                walked_meta.insert(
                    file.rel_path.clone(),
                    (file.size_bytes, file.mtime_ns, file.metadata.clone()),
                );
            }
            // Let freshly written files settle before hashing/reading.
            if !settled(now_ms, file.metadata.modified_ms, SETTLE_MS) {
                unsettled_paths.insert(file.rel_path.clone());
                if !self.ledger.folders[idx].files.contains_key(&file.rel_path) {
                    let sight =
                        inventory.sight(&file.rel_path, file.metadata.modified_ms, now_ms, false);
                    inventory.defer(&file.rel_path, sight);
                    unsettled_new.extend(file.inode);
                }
                continue;
            }
            match self.ledger.folders[idx].files.get_mut(&file.rel_path) {
                None => new_candidates.push(file),
                Some(tracked) => {
                    if tracked.excluded_software_package {
                        tracked.excluded_software_package = false;
                        changed = true;
                    }
                    if tracked.size_bytes != file.size_bytes || tracked.mtime_ns != file.mtime_ns {
                        modified_candidates.push(file);
                    }
                }
            }
        }
        if walk.complete
            && let Some(folder_ignored) = self.ignored_cache.get_mut(folder_id)
        {
            folder_ignored.retain(|path, _| seen_paths.contains(path));
        }

        // Only a complete listing (with no in-progress partial downloads that
        // could be a rename target mid-flight) may treat disappeared paths as
        // renames or deletions. Files beneath a cleanly unmounted submount or
        // unreachable directory are protected, and software-package records
        // silently retired while OFF never emit `removed`.
        let disappeared_paths: Vec<String> = if walk.complete {
            self.ledger.folders[idx]
                .files
                .iter()
                .filter(|(rel, tracked)| {
                    !seen_paths.contains(*rel)
                        && !tracked.excluded_software_package
                        && (include_sw || !path_under_prefixes(rel, &effective_retire))
                        && !blocked_prefixes.iter().any(|sub| path_under_dir(rel, sub))
                        && tracked.inode.is_none_or(|id| !unsettled_new.contains(&id))
                })
                .map(|(rel, _)| rel.clone())
                .collect()
        } else {
            Vec::new()
        };

        // Reclaim retired `excluded_software_package` entries only when the
        // package directory was actually removed from disk on a complete listing
        // and is not beneath any downed submount or unreachable directory.
        if !include_sw && walk.complete {
            let before_gc = self.ledger.folders[idx].files.len();
            self.ledger.folders[idx].files.retain(|rel, tracked| {
                if !tracked.excluded_software_package {
                    return true;
                }
                if seen_paths.contains(rel) {
                    return true;
                }
                if path_under_prefixes(rel, &effective_retire) {
                    return true;
                }
                if blocked_prefixes.iter().any(|sub| path_under_dir(rel, sub)) {
                    return true;
                }
                false
            });
            if self.ledger.folders[idx].files.len() != before_gc {
                changed = true;
            }
        }

        // Match renames first: same (dev, ino) OR same (size, sha256) for resident files.
        let mut matched_disappeared: BTreeSet<String> = BTreeSet::new();
        let mut remaining_new: Vec<WalkedFile> = Vec::new();

        let disappeared_sizes: BTreeSet<u64> = disappeared_paths
            .iter()
            .filter_map(|p| {
                self.ledger.folders[idx]
                    .files
                    .get(p)
                    .filter(|t| t.content_hash.is_some())
                    .map(|t| t.size_bytes)
            })
            .collect();

        for cand in new_candidates {
            let mut matched_old: Option<String> = None;
            // 1. Inode match (metadata-only, safe for both local and remote mounts)
            if let Some(cand_ino) = cand.inode {
                for old_rel in &disappeared_paths {
                    if matched_disappeared.contains(old_rel) {
                        continue;
                    }
                    if let Some(old) = self.ledger.folders[idx].files.get(old_rel)
                        && old.inode == Some(cand_ino)
                    {
                        matched_old = Some(old_rel.clone());
                        break;
                    }
                }
            }
            // 2. Content hash match (resident files only — never read remote files
            //    or shared-photo-path still images for rename hashing)
            let skip_photo_hash = (shared_photo_path || holds_photos)
                && !cand.is_screenshot
                && is_still_photo_ext(cand.metadata.extension.as_deref());
            if matched_old.is_none()
                && !skip_photo_hash
                && cand.resident
                && disappeared_sizes.contains(&cand.size_bytes)
                && let Ok(cand_hash) = local::hash_file_counted(
                    &root,
                    &cand.rel_path,
                    self.supported.max_content_bytes,
                    self.photo_counters_for_path(&cand.rel_path, cand.is_screenshot),
                )
            {
                for old_rel in &disappeared_paths {
                    if matched_disappeared.contains(old_rel) {
                        continue;
                    }
                    if let Some(old) = self.ledger.folders[idx].files.get(old_rel)
                        && old.size_bytes == cand.size_bytes
                        && old.content_hash.as_deref() == Some(cand_hash.as_str())
                    {
                        matched_old = Some(old_rel.clone());
                        break;
                    }
                }
            }

            if let Some(old_rel) = matched_old {
                matched_disappeared.insert(old_rel.clone());
                if let Some(mut old_tracked) = self.ledger.folders[idx].files.remove(&old_rel) {
                    let was_delivered = old_tracked.delivered_to_journal;
                    let folder_id = self.ledger.folders[idx].id.clone();
                    let edited = old_tracked.inode.is_some()
                        && old_tracked.inode == cand.inode
                        && (old_tracked.size_bytes != cand.size_bytes
                            || old_tracked.mtime_ns != cand.mtime_ns);
                    old_tracked.rel_path = cand.rel_path.clone();
                    old_tracked.inode = cand.inode;
                    if !edited {
                        old_tracked.size_bytes = cand.size_bytes;
                        old_tracked.mtime_ns = cand.mtime_ns;
                    }

                    // Update any still-unsent pending event in place if never delivered;
                    // if already delivered, emit a crisp `renamed` activity line.
                    let folder = &mut self.ledger.folders[idx];
                    if folder.refused_files.remove(&old_rel) && !edited {
                        folder.refused_files.insert(cand.rel_path.clone());
                    }
                    // Waiting changes follow the file. A rename still waiting keeps its
                    // time, because something new may be at the old name since. A note's
                    // text is queued again, after whatever last freed the new name.
                    let mut rename: Option<PendingEvent> = None;
                    let mut waiting_text: Option<PendingEvent> = None;
                    let (mut was_tried, mut backfill) = (false, false);
                    folder.pending.retain_mut(|ev| {
                        if ev.rel_path != old_rel || ev.verb == ActivityVerb::Removed {
                            return true;
                        }
                        let has_text = has_turn(ev)
                            && ev.delivery == DeliveryMode::Content
                            && ev.note_payload.is_some();
                        if has_text {
                            was_tried |= ev.tries > 0;
                            backfill |= ev.backfill;
                            if waiting_text
                                .as_ref()
                                .is_none_or(|held| held.event_ms <= ev.event_ms)
                            {
                                waiting_text = Some(ev.clone());
                            }
                        }
                        if ev.verb == ActivityVerb::Renamed {
                            rename = Some(ev.clone());
                            return false;
                        }
                        ev.rel_path = cand.rel_path.clone();
                        !has_text
                    });
                    if was_delivered {
                        let event_ms = rename.as_ref().map_or(now_ms, |held| held.event_ms);
                        let previous_path = rename
                            .and_then(|held| held.previous_path)
                            .unwrap_or(old_rel);
                        // Back at the name the journal knows, only its text can be new.
                        if previous_path != cand.rel_path {
                            let ev_stamp = self.clock.stamp_at(event_ms);
                            folder.pending.push(PendingEvent {
                                id: event_id_for(
                                    &folder_id,
                                    &cand.rel_path,
                                    ActivityVerb::Renamed,
                                    event_ms,
                                ),
                                rel_path: cand.rel_path.clone(),
                                previous_path: Some(previous_path),
                                verb: ActivityVerb::Renamed,
                                already_there: None,
                                kind: old_tracked.kind,
                                delivery: DeliveryMode::MetadataOnly,
                                event_ms,
                                observed_ms: now_ms,
                                offset_s: ev_stamp.offset_s,
                                window: ev_stamp.window(),
                                window_end_ms: ev_stamp.window_end_ms(),
                                metadata: cand.metadata.clone(),
                                content_hash: old_tracked.content_hash.clone(),
                                note_payload: None,
                                note_is_diff: false,
                                is_revision: false,
                                backfill: false,
                                retry_at_ms: None,
                                tries: 0,
                                staged_file: None,
                                from_mount_read: false,
                            });
                        }
                    }
                    if old_tracked.pending_revision_save_ms.is_some() {
                        walked_meta.insert(
                            cand.rel_path.clone(),
                            (cand.size_bytes, cand.mtime_ns, cand.metadata.clone()),
                        );
                    }
                    folder.files.insert(cand.rel_path.clone(), old_tracked);
                    if let Some(held) = waiting_text {
                        queue_note_change(
                            folder,
                            &self.state_dir,
                            self.clock.as_ref(),
                            now_ms,
                            NoteChange {
                                rel_path: cand.rel_path.clone(),
                                kind: held.kind,
                                text: held.note_payload,
                                content_hash: held.content_hash,
                                metadata: cand.metadata.clone(),
                                backfill,
                                was_tried,
                                from_mount_read: held.from_mount_read,
                            },
                        );
                    }
                    if edited {
                        // The same file with other bytes is an edit under its new name.
                        modified_candidates.push(cand);
                    }
                    changed = true;
                }
            } else {
                remaining_new.push(cand);
            }
        }

        // Delete-before-send & removed events on unmatched disappeared paths
        // (runs ONLY when `walk.complete == true`).
        if walk.complete {
            let folder_id = self.ledger.folders[idx].id.clone();
            for old_rel in disappeared_paths {
                if matched_disappeared.contains(&old_rel) {
                    continue;
                }
                let Some(old) = self.ledger.folders[idx].files.remove(&old_rel) else {
                    continue;
                };
                if self.ledger.folders[idx].refused_files.remove(&old_rel) {
                    changed = true;
                }
                let mut known_as = old_rel.clone();
                let mut left_ms = now_ms;
                self.ledger.folders[idx].pending.retain(|ev| {
                    if ev.rel_path == old_rel && ev.verb != ActivityVerb::Removed {
                        if let Some(from) = &ev.previous_path {
                            known_as.clone_from(from);
                            left_ms = ev.event_ms;
                        }
                        cleanup_stage_file(&self.state_dir, &folder_id, ev.staged_file.as_deref());
                        false
                    } else {
                        true
                    }
                });
                // The journal may still hold its text as a note after it became a document.
                let is_note = old.kind == FileKind::Note || old.last_note_text.is_some();
                // Another file has the name now. A note's removal still goes first, unless
                // the new one was already sent ahead of it, as earlier versions could.
                let folder = &self.ledger.folders[idx];
                let has_other = if is_note {
                    folder
                        .files
                        .get(&known_as)
                        .is_some_and(|other| other.delivered_to_journal)
                        && !folder.pending.iter().any(|ev| ev.rel_path == known_as)
                } else {
                    seen_paths.contains(&known_as)
                };
                if !old.delivered_to_journal {
                    changed = true;
                } else if !old.excluded_before_span && !has_other {
                    // Already received by the journal: emit one `removed` activity line
                    // for the name it knows. A note's goes at the time it left that name,
                    // before anything new there.
                    let ev_ms = if is_note { left_ms } else { now_ms };
                    let ev_stamp = self.clock.stamp_at(ev_ms);
                    let event_id =
                        event_id_for(&folder_id, &known_as, ActivityVerb::Removed, ev_ms);
                    self.ledger.folders[idx].pending.push(PendingEvent {
                        id: event_id,
                        rel_path: known_as,
                        previous_path: None,
                        verb: ActivityVerb::Removed,
                        already_there: None,
                        kind: old.kind,
                        delivery: DeliveryMode::MetadataOnly,
                        event_ms: ev_ms,
                        observed_ms: now_ms,
                        offset_s: ev_stamp.offset_s,
                        window: ev_stamp.window(),
                        window_end_ms: ev_stamp.window_end_ms(),
                        metadata: PlatformMetadata {
                            size_bytes: old.size_bytes,
                            modified_ms: now_ms,
                            created_ms: None,
                            extension: extension_lower(Path::new(&old_rel)),
                            mime: None,
                            origin_url: None,
                            referrer_url: None,
                            origin_domain: None,
                        },
                        content_hash: None,
                        note_payload: None,
                        note_is_diff: false,
                        is_revision: false,
                        backfill: false,
                        retry_at_ms: None,
                        tries: 0,
                        staged_file: None,
                        from_mount_read: false,
                    });
                    changed = true;
                }
            }
        }

        let mut next_mount_candidates: Vec<MountCandidate> = Vec::new();
        let folder_id = self.ledger.folders[idx].id.clone();
        // When each path was last left, whether or not that has gone yet.
        let mut left_ms = self.ledger.folders[idx].left_names.clone();
        left_ms.extend(
            self.ledger.folders[idx]
                .pending
                .iter()
                .filter_map(|ev| match ev.verb {
                    ActivityVerb::Removed => Some((ev.rel_path.clone(), ev.event_ms)),
                    ActivityVerb::Renamed => Some((ev.previous_path.clone()?, ev.event_ms)),
                    _ => None,
                }),
        );

        let span_from_ms = self.ledger.folders[idx].span_from_ms;
        let sw_span_prefixes: Vec<String> = self.ledger.folders[idx]
            .software_span_prefixes
            .iter()
            .cloned()
            .collect();

        // Newly appeared files.
        for file in remaining_new {
            if file.resident && self.is_called_away() {
                yielded_early = true;
                continue;
            }
            let under_sw_span = !sw_span_prefixes.is_empty()
                && path_under_prefixes(&file.rel_path, &sw_span_prefixes);
            let sight = inventory.sight(&file.rel_path, file.metadata.modified_ms, now_ms, false);
            inventory.settled(&file.rel_path);
            if under_sw_span && span_from_ms.is_some_and(|from| file.metadata.modified_ms < from) {
                self.ledger.folders[idx].files.insert(
                    file.rel_path.clone(),
                    TrackedFile {
                        rel_path: file.rel_path,
                        inode: file.inode,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        content_hash: None,
                        kind: FileKind::Other,
                        delivery: DeliveryMode::Ignore,
                        delivered_to_journal: false,
                        excluded_before_span: true,
                        excluded_software_package: false,
                        last_sent_hash: None,
                        last_note_text: None,
                        last_note_ms: None,
                        pending_revision_save_ms: None,
                        pending_revision_hash: None,
                    },
                );
                changed = true;
                continue;
            }
            if !file.resident {
                if could_be_content_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                ) {
                    let is_backfill = prev_backfill.contains(&file.rel_path)
                        || (under_sw_span
                            && self.clock.stamp_at(sight.at_ms).window_end_ms() <= now_ms);
                    if self.ledger.folders[idx].reads_mount_contents() {
                        inventory.defer(&file.rel_path, sight);
                    }
                    next_mount_candidates.push(MountCandidate {
                        rel_path: file.rel_path,
                        inode: file.inode,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        metadata: file.metadata,
                        is_screenshot_from_recents: file.is_screenshot,
                        is_backfill,
                        is_revision: false,
                    });
                    continue;
                }
                let (kind, delivery) = classify_file(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    None,
                    kinds,
                    &self.supported,
                );
                let delivery = if delivery == DeliveryMode::Content {
                    DeliveryMode::MetadataOnly
                } else {
                    delivery
                };
                if delivery == DeliveryMode::Ignore {
                    continue;
                }
                let ev_ms = sight.at_ms;
                let ev_stamp = self.clock.stamp_at(ev_ms);
                let is_backfill = under_sw_span && ev_stamp.window_end_ms() <= now_ms;
                let event_id = event_id_for(&folder_id, &file.rel_path, ActivityVerb::Added, ev_ms);
                self.ledger.folders[idx].pending.push(PendingEvent {
                    id: event_id,
                    rel_path: file.rel_path.clone(),
                    previous_path: None,
                    verb: ActivityVerb::Added,
                    already_there: sight.already_there,
                    kind,
                    delivery,
                    event_ms: ev_ms,
                    observed_ms: now_ms,
                    offset_s: ev_stamp.offset_s,
                    window: ev_stamp.window(),
                    window_end_ms: ev_stamp.window_end_ms(),
                    metadata: file.metadata,
                    content_hash: None,
                    note_payload: None,
                    note_is_diff: false,
                    is_revision: false,
                    backfill: is_backfill,
                    retry_at_ms: None,
                    tries: 0,
                    staged_file: None,
                    from_mount_read: false,
                });
                if is_backfill {
                    let folder = &mut self.ledger.folders[idx];
                    folder.backfill_total = folder
                        .backfill_total
                        .max(folder.backfill_done)
                        .saturating_add(1);
                }
                self.ledger.folders[idx].files.insert(
                    file.rel_path.clone(),
                    TrackedFile {
                        rel_path: file.rel_path,
                        inode: file.inode,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        content_hash: None,
                        kind,
                        delivery,
                        delivered_to_journal: false,
                        excluded_before_span: false,
                        excluded_software_package: false,
                        last_sent_hash: None,
                        last_note_text: None,
                        last_note_ms: None,
                        pending_revision_save_ms: None,
                        pending_revision_hash: None,
                    },
                );
                changed = true;
                continue;
            }

            let ignored_key = IgnoredEntry {
                inode: file.inode,
                size_bytes: file.size_bytes,
                exact_mtime_ns: file.exact_mtime_ns,
                is_screenshot: file.is_screenshot,
                kinds,
                supported_gen: self.supported_gen,
            };
            if self
                .ignored_cache
                .get(&folder_id)
                .and_then(|cache| cache.get(&file.rel_path))
                == Some(&ignored_key)
            {
                continue;
            }

            let read_res = try_read_classification(
                &root,
                &file.rel_path,
                file.metadata.extension.as_deref(),
                file.size_bytes,
                &self.supported,
                #[cfg(test)]
                &self.classification_read_count,
            );
            let read_ok = read_res.is_ok();
            let note_bytes = read_res.ok().flatten();
            let (kind, raw_delivery) = classify_file(
                file.metadata.extension.as_deref(),
                file.size_bytes,
                file.is_screenshot,
                note_bytes.as_deref(),
                kinds,
                &self.supported,
            );
            let delivery = if shared_photo_path
                && kind == FileKind::Photo
                && raw_delivery == DeliveryMode::Content
            {
                DeliveryMode::MetadataOnly
            } else {
                raw_delivery
            };
            if delivery == DeliveryMode::Ignore {
                if read_ok {
                    self.ignored_cache
                        .entry(folder_id.clone())
                        .or_default()
                        .insert(file.rel_path.clone(), ignored_key);
                }
                continue;
            }
            if let Some(cache) = self.ignored_cache.get_mut(&folder_id) {
                cache.remove(&file.rel_path);
            }
            let is_held = holds_photos && kind == FileKind::Photo;
            let content_hash = if delivery == DeliveryMode::Content && !is_held {
                if let Some(ref nb) = note_bytes {
                    Some(sha256_hex(nb))
                } else {
                    local::hash_file_counted(
                        &root,
                        &file.rel_path,
                        self.supported.max_content_bytes,
                        self.photo_counters_for_path(&file.rel_path, file.is_screenshot),
                    )
                    .ok()
                }
            } else {
                None
            };
            let note_text = if kind == FileKind::Note && delivery == DeliveryMode::Content {
                note_bytes
                    .as_deref()
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .map(str::to_owned)
            } else {
                None
            };
            let left = left_ms
                .get(&file.rel_path)
                .filter(|_| kind == FileKind::Note)
                .copied();
            let ev_ms = change_ms(sight.at_ms, left, now_ms);
            let ev_stamp = self.clock.stamp_at(ev_ms);
            let is_backfill = under_sw_span && ev_stamp.window_end_ms() <= now_ms;
            let event_id = event_id_for(&folder_id, &file.rel_path, ActivityVerb::Added, ev_ms);

            self.ledger.folders[idx].pending.push(PendingEvent {
                id: event_id,
                rel_path: file.rel_path.clone(),
                previous_path: None,
                verb: ActivityVerb::Added,
                already_there: sight.already_there,
                kind,
                delivery,
                event_ms: ev_ms,
                observed_ms: now_ms,
                offset_s: ev_stamp.offset_s,
                window: ev_stamp.window(),
                window_end_ms: ev_stamp.window_end_ms(),
                metadata: file.metadata,
                content_hash: content_hash.clone(),
                note_payload: note_text,
                note_is_diff: false,
                is_revision: false,
                backfill: is_backfill,
                retry_at_ms: None,
                tries: 0,
                staged_file: None,
                from_mount_read: false,
            });
            if is_backfill {
                let folder = &mut self.ledger.folders[idx];
                folder.backfill_total = folder
                    .backfill_total
                    .max(folder.backfill_done)
                    .saturating_add(1);
            }
            self.ledger.folders[idx].files.insert(
                file.rel_path.clone(),
                TrackedFile {
                    rel_path: file.rel_path,
                    inode: file.inode,
                    size_bytes: file.size_bytes,
                    mtime_ns: file.mtime_ns,
                    content_hash,
                    kind,
                    delivery,
                    delivered_to_journal: false,
                    excluded_before_span: false,
                    excluded_software_package: false,
                    last_sent_hash: None,
                    last_note_text: None,
                    last_note_ms: None,
                    pending_revision_save_ms: None,
                    pending_revision_hash: None,
                },
            );
            changed = true;
        }

        // Modified files: note edits coalesce in the 5-minute window; already-delivered
        // documents/transcripts enter the one-hour revision cool-down!
        for file in modified_candidates {
            if file.resident && self.is_called_away() {
                yielded_early = true;
                continue;
            }
            if !file.resident {
                if self.ledger.folders[idx]
                    .refused_files
                    .remove(&file.rel_path)
                {
                    changed = true;
                }
                if could_be_content_for_photo_path(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    kinds,
                    &self.supported,
                    shared_photo_path,
                ) {
                    let existing = self.ledger.folders[idx]
                        .files
                        .get(&file.rel_path)
                        .map(|t| (t.delivered_to_journal, t.delivery, t.kind));
                    if let Some((
                        true,
                        DeliveryMode::Content,
                        FileKind::Photo | FileKind::Screenshot,
                    )) = existing
                    {
                        if let Some(tracked) =
                            self.ledger.folders[idx].files.get_mut(&file.rel_path)
                        {
                            tracked.inode = file.inode;
                            tracked.size_bytes = file.size_bytes;
                            tracked.mtime_ns = file.mtime_ns;
                        }
                        changed = true;
                        continue;
                    }
                    let already_delivered = existing.is_some_and(|(d, _, _)| d);
                    let effective_kind = match existing {
                        Some((true, _, tracked_kind)) if tracked_kind != FileKind::Other => {
                            tracked_kind
                        }
                        _ => expected_mount_kind(
                            file.metadata.extension.as_deref(),
                            file.size_bytes,
                            file.is_screenshot,
                            kinds,
                            &self.supported,
                        ),
                    };
                    let is_revision = already_delivered
                        && matches!(effective_kind, FileKind::Document | FileKind::Transcript);
                    if is_revision
                        && now_ms.saturating_sub(file.metadata.modified_ms)
                            < self.supported.document_revision_cooldown_ms
                    {
                        // Hold off downloading until the one-hour revision cooldown passes.
                        continue;
                    }
                    next_mount_candidates.push(MountCandidate {
                        rel_path: file.rel_path,
                        inode: file.inode,
                        size_bytes: file.size_bytes,
                        mtime_ns: file.mtime_ns,
                        metadata: file.metadata,
                        is_screenshot_from_recents: file.is_screenshot,
                        is_backfill: false,
                        is_revision,
                    });
                    continue;
                }
                let (kind, delivery) = classify_file(
                    file.metadata.extension.as_deref(),
                    file.size_bytes,
                    file.is_screenshot,
                    None,
                    kinds,
                    &self.supported,
                );
                let delivery = if delivery == DeliveryMode::Content {
                    DeliveryMode::MetadataOnly
                } else {
                    delivery
                };
                if delivery == DeliveryMode::Ignore {
                    changed |= drop_unreadable(&mut self.ledger.folders[idx], &file.rel_path);
                    continue;
                }
                let Some(tracked) = self.ledger.folders[idx].files.get_mut(&file.rel_path) else {
                    continue;
                };
                tracked.inode = file.inode;
                tracked.size_bytes = file.size_bytes;
                tracked.mtime_ns = file.mtime_ns;
                tracked.kind = kind;
                tracked.delivery = delivery;
                tracked.excluded_before_span = false;
                tracked.content_hash = None;
                let ev_ms = file.metadata.modified_ms.min(now_ms);
                let ev_stamp = self.clock.stamp_at(ev_ms);
                let ev_window = ev_stamp.window();
                let ev_window_end = ev_stamp.window_end_ms();
                let backfill = replace_with_details(
                    &mut self.ledger.folders[idx],
                    &self.state_dir,
                    &file.rel_path,
                    &ev_window,
                );
                self.ledger.folders[idx].pending.push(PendingEvent {
                    id: event_id_for(&folder_id, &file.rel_path, ActivityVerb::Edited, ev_ms),
                    rel_path: file.rel_path.clone(),
                    previous_path: None,
                    verb: ActivityVerb::Edited,
                    already_there: None,
                    kind,
                    delivery: DeliveryMode::MetadataOnly,
                    event_ms: ev_ms,
                    observed_ms: now_ms,
                    offset_s: ev_stamp.offset_s,
                    window: ev_window,
                    window_end_ms: ev_window_end,
                    metadata: file.metadata,
                    content_hash: None,
                    note_payload: None,
                    note_is_diff: false,
                    is_revision: false,
                    backfill,
                    retry_at_ms: None,
                    tries: 0,
                    staged_file: None,
                    from_mount_read: false,
                });
                changed = true;
                continue;
            }

            let ignored_key = IgnoredEntry {
                inode: file.inode,
                size_bytes: file.size_bytes,
                exact_mtime_ns: file.exact_mtime_ns,
                is_screenshot: file.is_screenshot,
                kinds,
                supported_gen: self.supported_gen,
            };
            if self
                .ignored_cache
                .get(&folder_id)
                .and_then(|cache| cache.get(&file.rel_path))
                == Some(&ignored_key)
            {
                continue;
            }

            let read_res = try_read_classification(
                &root,
                &file.rel_path,
                file.metadata.extension.as_deref(),
                file.size_bytes,
                &self.supported,
                #[cfg(test)]
                &self.classification_read_count,
            );
            let read_ok = read_res.is_ok();
            let note_bytes = read_res.ok().flatten();
            let (kind, raw_delivery) = classify_file(
                file.metadata.extension.as_deref(),
                file.size_bytes,
                file.is_screenshot,
                note_bytes.as_deref(),
                kinds,
                &self.supported,
            );
            let delivery = if shared_photo_path
                && kind == FileKind::Photo
                && raw_delivery == DeliveryMode::Content
            {
                DeliveryMode::MetadataOnly
            } else {
                raw_delivery
            };
            if delivery == DeliveryMode::Ignore {
                changed |= drop_unreadable(&mut self.ledger.folders[idx], &file.rel_path);
                if read_ok {
                    if self.ledger.folders[idx]
                        .refused_files
                        .remove(&file.rel_path)
                    {
                        changed = true;
                    }
                    self.ignored_cache
                        .entry(folder_id.clone())
                        .or_default()
                        .insert(file.rel_path.clone(), ignored_key);
                }
                continue;
            }
            if let Some(cache) = self.ignored_cache.get_mut(&folder_id) {
                cache.remove(&file.rel_path);
            }
            let is_held = holds_photos && kind == FileKind::Photo;
            let new_hash = if delivery == DeliveryMode::Content && !is_held {
                if let Some(ref nb) = note_bytes {
                    Some(sha256_hex(nb))
                } else {
                    local::hash_file_counted(
                        &root,
                        &file.rel_path,
                        self.supported.max_content_bytes,
                        self.photo_counters_for_path(&file.rel_path, file.is_screenshot),
                    )
                    .ok()
                }
            } else {
                None
            };

            let original = self.ledger.folders[idx]
                .pending
                .iter()
                .find(|ev| ev.rel_path == file.rel_path && ev.verb == ActivityVerb::Added)
                .map(|ev| (ev.already_there, ev.event_ms));
            let is_waiting = self.ledger.folders[idx]
                .pending
                .iter()
                .any(|ev| ev.rel_path == file.rel_path && ev.delivery == DeliveryMode::Content);
            let delivered_to_journal = {
                let Some(tracked) = self.ledger.folders[idx].files.get_mut(&file.rel_path) else {
                    continue;
                };
                tracked.fill_last_note_ms();
                tracked.inode = file.inode;
                tracked.size_bytes = file.size_bytes;
                tracked.mtime_ns = file.mtime_ns;
                tracked.kind = kind;
                tracked.delivery = delivery;
                tracked.excluded_before_span = false;

                if new_hash.is_some() && new_hash == tracked.content_hash {
                    // Metadata-only touch with identical bytes: no duplicate send.
                    continue;
                }
                tracked.content_hash = new_hash.clone();
                tracked.delivered_to_journal
            };
            let content_hash_failed =
                delivery == DeliveryMode::Content && !is_held && new_hash.is_none();
            if !content_hash_failed
                && self.ledger.folders[idx]
                    .refused_files
                    .remove(&file.rel_path)
            {
                changed = true;
            }

            let ev_ms = match original {
                Some((Some(false), at))
                    if delivery == DeliveryMode::Content && !delivered_to_journal =>
                {
                    at
                }
                _ => file.metadata.modified_ms.min(now_ms),
            };
            let ev_stamp = self.clock.stamp_at(ev_ms);
            let ev_window = ev_stamp.window();
            let ev_window_end = ev_stamp.window_end_ms();

            match (kind, delivery, delivered_to_journal) {
                (FileKind::Note, DeliveryMode::Content, _) => {
                    queue_note_change(
                        &mut self.ledger.folders[idx],
                        &self.state_dir,
                        self.clock.as_ref(),
                        now_ms,
                        NoteChange {
                            rel_path: file.rel_path,
                            kind,
                            text: note_bytes.and_then(|bytes| String::from_utf8(bytes).ok()),
                            content_hash: new_hash,
                            metadata: file.metadata,
                            backfill: false,
                            from_mount_read: false,
                            was_tried: false,
                        },
                    );
                    changed = true;
                }
                (FileKind::Document | FileKind::Transcript, DeliveryMode::Content, true) => {
                    // Already sent once: start or reset the one-hour revision cool-down.
                    if let Some(tracked) = self.ledger.folders[idx].files.get_mut(&file.rel_path) {
                        let revised = new_hash.is_some() && new_hash != tracked.last_sent_hash;
                        tracked.pending_revision_save_ms = revised.then_some(ev_ms);
                        tracked.pending_revision_hash = if revised { new_hash } else { None };
                        if revised {
                            walked_meta.insert(
                                file.rel_path.clone(),
                                (file.size_bytes, file.mtime_ns, file.metadata),
                            );
                        }
                    }
                    self.ledger.folders[idx]
                        .pending
                        .retain(|ev| ev.rel_path != file.rel_path || !ev.is_revision);
                    changed = true;
                }
                // A picture is only sent as it was first taken in.
                (FileKind::Photo | FileKind::Screenshot, DeliveryMode::Content, _)
                    if !is_waiting => {}
                (_, DeliveryMode::Content, false) => {
                    // Not yet delivered: refresh its waiting upload in place.
                    self.ledger.folders[idx]
                        .pending
                        .retain(|ev| ev.rel_path != file.rel_path);
                    self.ledger.folders[idx].pending.push(PendingEvent {
                        id: event_id_for(&folder_id, &file.rel_path, ActivityVerb::Added, ev_ms),
                        rel_path: file.rel_path.clone(),
                        previous_path: None,
                        verb: ActivityVerb::Added,
                        already_there: original.map_or(Some(true), |(known, _)| known),
                        kind,
                        delivery: DeliveryMode::Content,
                        event_ms: ev_ms,
                        observed_ms: now_ms,
                        offset_s: ev_stamp.offset_s,
                        window: ev_window,
                        window_end_ms: ev_window_end,
                        metadata: file.metadata,
                        content_hash: new_hash,
                        note_payload: None,
                        note_is_diff: false,
                        is_revision: false,
                        backfill: false,
                        retry_at_ms: None,
                        tries: 0,
                        staged_file: None,
                        from_mount_read: false,
                    });
                    changed = true;
                }
                (_, DeliveryMode::MetadataOnly, _) => {
                    let backfill = replace_with_details(
                        &mut self.ledger.folders[idx],
                        &self.state_dir,
                        &file.rel_path,
                        &ev_window,
                    );
                    self.ledger.folders[idx].pending.push(PendingEvent {
                        id: event_id_for(&folder_id, &file.rel_path, ActivityVerb::Edited, ev_ms),
                        rel_path: file.rel_path.clone(),
                        previous_path: None,
                        verb: ActivityVerb::Edited,
                        already_there: None,
                        kind,
                        delivery: DeliveryMode::MetadataOnly,
                        event_ms: ev_ms,
                        observed_ms: now_ms,
                        offset_s: ev_stamp.offset_s,
                        window: ev_window,
                        window_end_ms: ev_window_end,
                        metadata: file.metadata,
                        content_hash: None,
                        note_payload: None,
                        note_is_diff: false,
                        is_revision: false,
                        backfill,
                        retry_at_ms: None,
                        tries: 0,
                        staged_file: None,
                        from_mount_read: false,
                    });
                    changed = true;
                }
                _ => {}
            }
        }

        next_mount_candidates.sort_by(|a, b| {
            b.metadata
                .modified_ms
                .cmp(&a.metadata.modified_ms)
                .then_with(|| a.rel_path.cmp(&b.rel_path))
        });
        let next_paths: BTreeSet<&str> = next_mount_candidates
            .iter()
            .map(|c| c.rel_path.as_str())
            .collect();
        self.ledger.folders[idx]
            .mount_file_set_aside
            .retain(|rel, _| next_paths.contains(rel.as_str()));
        self.ledger.folders[idx].mount_candidates = next_mount_candidates;
        refresh_mount_waiting(&mut self.ledger.folders[idx]);
        changed |= refresh_mount_unread(&mut self.ledger.folders[idx], |rel| {
            unsettled_paths.contains(rel)
                || blocked_prefixes.iter().any(|sub| path_under_dir(rel, sub))
        });
        maybe_clear_backfill(&mut self.ledger.folders[idx]);

        let released = self.release_due_revisions(idx, now_ms, Some(&walked_meta));
        let mut photo_changed = false;
        if let Some(((all_walked, photo_walked), mounts, complete)) = photo_walk_snapshot {
            if shared_photo_path {
                let is_new = !self.photo_states.contains_key(&folder_id);
                let ps = self.photo_states.entry(folder_id.clone()).or_default();
                if is_new {
                    ps.prepare_new_folder_setup();
                }
                photo_changed = is_new;
                if !ps.uncovered_software_prefixes.is_empty() && !ps.has_photo_history_opted_in() {
                    photo_changed |=
                        ps.hold_out_uncovered_software_photos(&all_walked, &blocked_prefixes);
                }
                photo_changed |= ps.apply_walk_and_probes(
                    &all_walked,
                    &photo_walked,
                    photo_probes,
                    complete,
                    &mounts,
                    &blocked_prefixes,
                    allow_remote_photos,
                );
                if !ps.uncovered_software_prefixes.is_empty() {
                    photo_changed |=
                        ps.complete_uncovered_software_prefixes(&photo_walked, &blocked_prefixes);
                }
            } else if let Some(ps) = self.photo_states.get_mut(&folder_id) {
                photo_changed = ps.follow_held_out(
                    &all_walked,
                    (complete && blocked_prefixes.is_empty()).then_some(&mounts),
                );
            }
            if photo_changed {
                self.save_photo_state(&folder_id);
            }
        }
        let folder = &mut self.ledger.folders[idx];
        let clearable_prefixes: Vec<String> = if include_sw && !yielded_early {
            folder
                .software_span_prefixes
                .iter()
                .filter(|prefix| {
                    !prefix_overlaps_blocked(prefix, &blocked_prefixes)
                        && !unsettled_paths
                            .iter()
                            .any(|rel| path_in_prefix(rel, prefix))
                })
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let clearable_set: BTreeSet<&str> = clearable_prefixes.iter().map(String::as_str).collect();
        if walk.complete {
            let files = &folder.files;
            let before_refused = folder.refused_files.len();
            folder.refused_files.retain(|rel| {
                seen_paths.contains(rel)
                    || files.contains_key(rel)
                    || blocked_prefixes.iter().any(|sub| path_under_dir(rel, sub))
            });
            if folder.refused_files.len() != before_refused {
                changed = true;
            }
        }
        let mut finish_outside = blocked_prefixes;
        if !include_sw {
            finish_outside.extend(effective_retire.iter().cloned());
        } else {
            for prefix in &folder.software_span_prefixes {
                if !clearable_set.contains(prefix.as_str()) {
                    finish_outside.insert(prefix.clone());
                }
            }
        }
        inventory.finish(
            now_ms,
            walk.complete,
            &finish_outside,
            &seen_paths,
            |path| folder.files.contains_key(path),
        );
        for prefix in &clearable_prefixes {
            let before_gc = folder.files.len();
            folder.files.retain(|rel, tracked| {
                !(tracked.excluded_software_package
                    && path_in_prefix(rel, prefix)
                    && !seen_paths.contains(rel))
            });
            if folder.files.len() != before_gc {
                changed = true;
            }
            if folder.software_span_prefixes.remove(prefix) {
                changed = true;
            }
            inventory.cover_prefix(prefix);
        }
        let same_membership = inventory.same_membership(&folder.inventory);
        let prev_persisted_through = self
            .persisted_through
            .borrow()
            .get(&folder.id)
            .copied()
            .flatten();
        let through_checkpoint_due = match (inventory.through(), prev_persisted_through) {
            (Some(_), None) => true,
            (Some(now_through), Some(saved_through)) => {
                now_through < saved_through
                    || now_through.saturating_sub(saved_through) >= INVENTORY_THROUGH_CHECKPOINT_MS
            }
            (None, _) => false,
        };
        if inventory != folder.inventory {
            folder.inventory = inventory;
            if !same_membership || through_checkpoint_due {
                changed = true;
            }
        }
        if changed || released || self.unsaved.get() {
            let _ = self.save();
            changed || released || photo_changed
        } else {
            photo_changed
        }
    }

    fn release_due_revisions(
        &mut self,
        idx: usize,
        now_ms: i64,
        walked_meta: Option<&HashMap<String, (u64, i128, PlatformMetadata)>>,
    ) -> bool {
        let root = self.ledger.folders[idx].path.clone();
        let folder_id = self.ledger.folders[idx].id.clone();
        let mut changed = false;
        let rev_wait_ms = self.supported.document_revision_cooldown_ms;
        let due_revisions: Vec<(String, i64, FileKind, Option<String>)> = self.ledger.folders[idx]
            .files
            .values()
            .filter_map(|t| {
                let save_ms = t.pending_revision_save_ms?;
                if now_ms.saturating_sub(save_ms) >= rev_wait_ms {
                    Some((
                        t.rel_path.clone(),
                        save_ms,
                        t.kind,
                        t.pending_revision_hash.clone(),
                    ))
                } else {
                    None
                }
            })
            .collect();

        for (rel_path, save_ms, kind, rev_hash) in due_revisions {
            let metadata = if let Some(map) = walked_meta {
                let Some((size_bytes, mtime_ns, meta)) = map.get(&rel_path) else {
                    continue;
                };
                let tracked = &self.ledger.folders[idx].files[&rel_path];
                if *size_bytes != tracked.size_bytes || *mtime_ns != tracked.mtime_ns {
                    continue;
                }
                meta.clone()
            } else {
                let Ok(object) = local::object(&root, Path::new(&rel_path)) else {
                    continue;
                };
                let Ok(fs_meta) = object.metadata() else {
                    continue;
                };
                let metadata =
                    collect_metadata(Path::new(&rel_path), &local::fd_path(&object), &fs_meta);
                let tracked = &self.ledger.folders[idx].files[&rel_path];
                if metadata.size_bytes != tracked.size_bytes
                    || i128::from(metadata.modified_ms) * 1_000_000 != tracked.mtime_ns
                {
                    continue;
                }
                metadata
            };
            let ev_stamp = self.clock.stamp_at(save_ms);
            let event_id = event_id_for(&folder_id, &rel_path, ActivityVerb::Revised, save_ms);
            self.ledger.folders[idx].pending.push(PendingEvent {
                id: event_id,
                rel_path: rel_path.clone(),
                previous_path: None,
                verb: ActivityVerb::Revised,
                already_there: None,
                kind,
                delivery: DeliveryMode::Content,
                event_ms: save_ms,
                observed_ms: now_ms,
                offset_s: ev_stamp.offset_s,
                window: ev_stamp.window(),
                window_end_ms: ev_stamp.window_end_ms(),
                metadata,
                content_hash: rev_hash,
                note_payload: None,
                note_is_diff: false,
                is_revision: true,
                backfill: false,
                retry_at_ms: None,
                tries: 0,
                staged_file: None,
                from_mount_read: false,
            });
            if let Some(tracked) = self.ledger.folders[idx].files.get_mut(&rel_path) {
                tracked.pending_revision_save_ms = None;
                tracked.pending_revision_hash = None;
            }
            changed = true;
        }

        if changed {
            apply_kind_choices(&mut self.ledger.folders[idx]);
            self.let_go
                .borrow_mut()
                .insert(self.ledger.folders[idx].id.clone());
        }
        changed
    }

    /// Plan one bounded batch of non-local mount reads due now (newest first,
    /// capped by per-check count and local staging budget). Returns empty while
    /// paused, sleeping, metered, on power saver, or backed off.
    #[must_use]
    pub fn plan_mount_reads(
        &self,
        computer_paused: bool,
        conditions: HostReadConditions,
    ) -> MountReadPlan {
        if computer_paused || conditions.hold_reason().is_some() {
            return MountReadPlan::default();
        }
        let now_ms = self.clock.now_ms();
        let mut staged_count = 0usize;
        let mut staged_bytes = 0u64;
        for folder in &self.ledger.folders {
            for ev in &folder.pending {
                if ev.staged_file.is_some() {
                    staged_count += 1;
                    staged_bytes = staged_bytes.saturating_add(ev.metadata.size_bytes);
                }
            }
        }
        if staged_count >= MAX_STAGED_MOUNT_FILES || staged_bytes >= MAX_STAGED_MOUNT_BYTES {
            return MountReadPlan::default();
        }

        let mut next_delay_ms: Option<i64> = None;
        let mut record_delay = |delta: i64| {
            let delta = delta.max(1);
            next_delay_ms = Some(next_delay_ms.map_or(delta, |cur| cur.min(delta)));
        };

        let mut ready: Vec<(usize, &MountCandidate)> = Vec::new();
        for (idx, folder) in self.ledger.folders.iter().enumerate() {
            if folder.mode != FolderMode::On
                || folder.attention.is_some()
                || !folder.reads_mount_contents()
                || folder.mount_candidates.is_empty()
            {
                continue;
            }
            if let Some(until) = folder.mount_backoff_until_ms
                && until > now_ms
            {
                record_delay(until.saturating_sub(now_ms));
                continue;
            }
            if let Some(last) = folder.last_mount_batch_ms {
                let elapsed = now_ms.saturating_sub(last);
                if elapsed < MOUNT_BATCH_CADENCE_MS {
                    record_delay(MOUNT_BATCH_CADENCE_MS.saturating_sub(elapsed));
                    continue;
                }
            }
            let leaves_photos = self.shared_photo_path_active(folder) || self.holds_photos(folder);
            for cand in &folder.mount_candidates {
                if let Some(&until) = folder.mount_file_set_aside.get(&cand.rel_path)
                    && until > now_ms
                {
                    record_delay(until.saturating_sub(now_ms));
                    continue;
                }
                if !could_be_content_for_photo_path(
                    cand.metadata.extension.as_deref(),
                    cand.size_bytes,
                    cand.is_screenshot_from_recents,
                    folder.kinds,
                    &self.supported,
                    leaves_photos,
                ) {
                    continue;
                }
                ready.push((idx, cand));
            }
        }

        ready.sort_by(|(_, a), (_, b)| {
            b.metadata
                .modified_ms
                .cmp(&a.metadata.modified_ms)
                .then_with(|| a.rel_path.cmp(&b.rel_path))
        });

        let mut items = Vec::new();
        for (idx, cand) in ready {
            if items.len() >= MAX_MOUNT_READS_PER_CHECK {
                break;
            }
            if staged_count >= MAX_STAGED_MOUNT_FILES {
                break;
            }
            if staged_count > 0
                && staged_bytes.saturating_add(cand.size_bytes) > MAX_STAGED_MOUNT_BYTES
            {
                continue;
            }
            let folder = &self.ledger.folders[idx];
            let key = format!(
                "{}:{}:{}:{}",
                folder.id, cand.rel_path, cand.mtime_ns, now_ms
            );
            let stage_file_name = format!("{}.bin", &sha256_hex(key.as_bytes())[..32]);
            let Some(stage_path) = stage_path_for(&self.state_dir, &folder.id, &stage_file_name)
            else {
                continue;
            };
            staged_count += 1;
            staged_bytes = staged_bytes.saturating_add(cand.size_bytes);
            items.push(MountReadItem {
                folder_id: folder.id.clone(),
                folder_root: folder.path.clone(),
                stage_file_name,
                stage_path,
                max_bytes: self.supported.max_content_bytes,
                candidate: cand.clone(),
            });
        }

        MountReadPlan {
            items,
            next_delay_ms,
        }
    }

    /// Commit one successfully staged remote-mount file into the folder queue.
    /// Deletes the staged file immediately for notes (carried inline) and for
    /// files whose contents classify as details-only or ignored.
    pub fn record_mount_read_success(
        &mut self,
        folder_id: &str,
        candidate: &MountCandidate,
        stage_file_name: String,
        staged_path: &Path,
        staged: StagedRead,
    ) -> bool {
        let Some(idx) = self.ledger.folders.iter().position(|f| f.id == folder_id) else {
            let _ = fs::remove_file(staged_path);
            return false;
        };
        if !self.ledger.folders[idx].reads_mount_contents()
            || self.ledger.folders[idx].mode != FolderMode::On
        {
            let _ = fs::remove_file(staged_path);
            return false;
        }
        let ext = candidate.metadata.extension.as_deref();
        let actual_size = staged.size_bytes;
        let is_screenshot = candidate.is_screenshot_from_recents || staged.is_gnome_screenshot;
        #[cfg(feature = "glow")]
        let shows_glow = is_screenshot && {
            let vis = crate::glow::visibility::VisibilitySnapshot::load(&self.state_dir);
            let shows_glow = vis.is_excluded(candidate.metadata.modified_ms)
                || self
                    .load_recents()
                    .saved_ms(&self.ledger.folders[idx].path.join(&candidate.rel_path))
                    .is_some_and(|t| vis.is_excluded(t));
            if shows_glow && !vis.is_known() {
                // It may be one to send, so it is still unread.
                let _ = fs::remove_file(staged_path);
                self.ledger.folders[idx]
                    .mount_candidates
                    .retain(|c| c.rel_path != candidate.rel_path);
                return false;
            }
            shows_glow
        };
        #[cfg(not(feature = "glow"))]
        let shows_glow = false;
        let note_bytes = if classification_limit(ext, &self.supported)
            .map(|lim| lim.min(self.supported.max_content_bytes))
            .is_some_and(|lim| actual_size <= lim)
        {
            match fs::read(staged_path) {
                Ok(bytes) => Some(bytes),
                Err(_) => {
                    let _ = fs::remove_file(staged_path);
                    return false;
                }
            }
        } else {
            None
        };

        let now_ms = self.clock.now_ms();
        let kinds = self.ledger.folders[idx].kinds;
        let shared_photo_path = self.shared_photo_path_active(&self.ledger.folders[idx]);
        self.ledger.folders[idx]
            .mount_candidates
            .retain(|c| c.rel_path != candidate.rel_path);
        self.ledger.folders[idx]
            .mount_unread
            .remove(&candidate.rel_path);
        self.ledger.folders[idx]
            .mount_file_set_aside
            .remove(&candidate.rel_path);
        self.ledger.folders[idx].mount_backoff_until_ms = None;
        refresh_mount_waiting(&mut self.ledger.folders[idx]);

        let (kind, raw_delivery) = classify_file(
            ext,
            actual_size,
            is_screenshot,
            note_bytes.as_deref(),
            kinds,
            &self.supported,
        );
        let delivery = if shows_glow {
            DeliveryMode::Ignore
        } else if shared_photo_path
            && kind == FileKind::Photo
            && raw_delivery == DeliveryMode::Content
        {
            DeliveryMode::MetadataOnly
        } else {
            raw_delivery
        };
        let mut metadata = candidate.metadata.clone();
        metadata.size_bytes = actual_size;

        if delivery == DeliveryMode::Ignore {
            let _ = fs::remove_file(staged_path);
            drop_unreadable(&mut self.ledger.folders[idx], &candidate.rel_path);
            if let Some(tracked) = self.ledger.folders[idx]
                .files
                .get_mut(&candidate.rel_path)
                .filter(|t| t.delivered_to_journal)
            {
                tracked.inode = candidate.inode;
                tracked.size_bytes = actual_size;
                tracked.mtime_ns = staged.mtime_ns;
            } else {
                self.ledger.folders[idx].files.insert(
                    candidate.rel_path.clone(),
                    TrackedFile {
                        rel_path: candidate.rel_path.clone(),
                        inode: candidate.inode,
                        size_bytes: actual_size,
                        mtime_ns: staged.mtime_ns,
                        content_hash: None,
                        kind,
                        delivery: DeliveryMode::Ignore,
                        delivered_to_journal: false,
                        excluded_before_span: false,
                        excluded_software_package: false,
                        last_sent_hash: None,
                        last_note_text: None,
                        last_note_ms: None,
                        pending_revision_save_ms: None,
                        pending_revision_hash: None,
                    },
                );
            }
            maybe_clear_backfill(&mut self.ledger.folders[idx]);
            let _ = self.save();
            return true;
        }

        let folder = &self.ledger.folders[idx];
        let mut sight =
            folder
                .inventory
                .sight(&candidate.rel_path, metadata.modified_ms, now_ms, true);
        if let Some(original) = folder
            .pending
            .iter()
            .rev()
            .find(|ev| ev.rel_path == candidate.rel_path && ev.verb == ActivityVerb::Added)
        {
            sight.already_there = original.already_there;
            if original.already_there == Some(false) {
                sight.at_ms = original.event_ms;
            }
        }
        let ev_ms = sight.at_ms;
        let ev_stamp = self.clock.stamp_at(ev_ms);
        let ev_window = ev_stamp.window();
        let ev_window_end = ev_stamp.window_end_ms();

        if delivery == DeliveryMode::MetadataOnly {
            let _ = fs::remove_file(staged_path);
            let existing_delivered = self.ledger.folders[idx]
                .files
                .get(&candidate.rel_path)
                .is_some_and(|t| t.delivered_to_journal);
            let verb = if existing_delivered {
                ActivityVerb::Edited
            } else {
                ActivityVerb::Added
            };
            let backfill = replace_with_details(
                &mut self.ledger.folders[idx],
                &self.state_dir,
                &candidate.rel_path,
                &ev_window,
            );
            self.ledger.folders[idx].pending.push(PendingEvent {
                id: event_id_for(folder_id, &candidate.rel_path, verb, ev_ms),
                rel_path: candidate.rel_path.clone(),
                previous_path: None,
                verb,
                already_there: sight.already_there,
                kind,
                delivery: DeliveryMode::MetadataOnly,
                event_ms: ev_ms,
                observed_ms: now_ms,
                offset_s: ev_stamp.offset_s,
                window: ev_window,
                window_end_ms: ev_window_end,
                metadata,
                content_hash: None,
                note_payload: None,
                note_is_diff: false,
                is_revision: false,
                backfill: candidate.is_backfill || backfill,
                retry_at_ms: None,
                tries: 0,
                staged_file: None,
                from_mount_read: false,
            });
            let entry = self.ledger.folders[idx]
                .files
                .entry(candidate.rel_path.clone())
                .or_insert_with(|| TrackedFile {
                    rel_path: candidate.rel_path.clone(),
                    inode: candidate.inode,
                    size_bytes: actual_size,
                    mtime_ns: staged.mtime_ns,
                    content_hash: None,
                    kind,
                    delivery: DeliveryMode::MetadataOnly,
                    delivered_to_journal: false,
                    excluded_before_span: false,
                    excluded_software_package: false,
                    last_sent_hash: None,
                    last_note_text: None,
                    last_note_ms: None,
                    pending_revision_save_ms: None,
                    pending_revision_hash: None,
                });
            entry.inode = candidate.inode;
            entry.size_bytes = actual_size;
            entry.mtime_ns = staged.mtime_ns;
            entry.kind = kind;
            entry.delivery = DeliveryMode::MetadataOnly;
            entry.content_hash = None;
            entry.excluded_before_span = false;
            let _ = self.save();
            return true;
        }

        let new_hash = Some(staged.content_hash);
        let prev_hash = self.ledger.folders[idx]
            .files
            .get(&candidate.rel_path)
            .and_then(|t| t.content_hash.clone());
        let prev_last_sent = self.ledger.folders[idx]
            .files
            .get(&candidate.rel_path)
            .and_then(|t| t.last_sent_hash.clone());
        let already_delivered = self.ledger.folders[idx]
            .files
            .get(&candidate.rel_path)
            .is_some_and(|t| t.delivered_to_journal);

        if new_hash.is_some() && new_hash == prev_hash {
            let _ = fs::remove_file(staged_path);
            if let Some(tracked) = self.ledger.folders[idx].files.get_mut(&candidate.rel_path) {
                tracked.inode = candidate.inode;
                tracked.size_bytes = actual_size;
                tracked.mtime_ns = staged.mtime_ns;
            }
            maybe_clear_backfill(&mut self.ledger.folders[idx]);
            let _ = self.save();
            return true;
        }

        if kind == FileKind::Note {
            // Note text is carried inline in `note_payload`, so delete staged copy at once.
            let _ = fs::remove_file(staged_path);
            if let Some(tracked) = self.ledger.folders[idx].files.get_mut(&candidate.rel_path) {
                tracked.fill_last_note_ms();
                tracked.kind = kind;
            }
            queue_note_change(
                &mut self.ledger.folders[idx],
                &self.state_dir,
                self.clock.as_ref(),
                now_ms,
                NoteChange {
                    rel_path: candidate.rel_path.clone(),
                    kind,
                    text: note_bytes.and_then(|bytes| String::from_utf8(bytes).ok()),
                    content_hash: new_hash.clone(),
                    metadata,
                    backfill: candidate.is_backfill,
                    from_mount_read: true,
                    was_tried: false,
                },
            );
            maybe_clear_backfill(&mut self.ledger.folders[idx]);
        } else if (candidate.is_revision
            || matches!(kind, FileKind::Document | FileKind::Transcript))
            && already_delivered
        {
            if new_hash == prev_last_sent {
                let _ = fs::remove_file(staged_path);
                if let Some(tracked) = self.ledger.folders[idx].files.get_mut(&candidate.rel_path) {
                    tracked.inode = candidate.inode;
                    tracked.size_bytes = actual_size;
                    tracked.mtime_ns = staged.mtime_ns;
                    tracked.content_hash = new_hash;
                }
                maybe_clear_backfill(&mut self.ledger.folders[idx]);
                let _ = self.save();
                return true;
            }
            self.ledger.folders[idx].pending.retain(|ev| {
                if ev.rel_path == candidate.rel_path && ev.is_revision {
                    cleanup_stage_file(&self.state_dir, folder_id, ev.staged_file.as_deref());
                    false
                } else {
                    true
                }
            });
            self.ledger.folders[idx].pending.push(PendingEvent {
                id: event_id_for(folder_id, &candidate.rel_path, ActivityVerb::Revised, ev_ms),
                rel_path: candidate.rel_path.clone(),
                previous_path: None,
                verb: ActivityVerb::Revised,
                already_there: None,
                kind,
                delivery: DeliveryMode::Content,
                event_ms: ev_ms,
                observed_ms: now_ms,
                offset_s: ev_stamp.offset_s,
                window: ev_window,
                window_end_ms: ev_window_end,
                metadata,
                content_hash: new_hash.clone(),
                note_payload: None,
                note_is_diff: false,
                is_revision: true,
                backfill: false,
                retry_at_ms: None,
                tries: 0,
                staged_file: Some(stage_file_name),
                from_mount_read: true,
            });
        } else {
            self.ledger.folders[idx].pending.retain(|ev| {
                if ev.rel_path == candidate.rel_path {
                    cleanup_stage_file(&self.state_dir, folder_id, ev.staged_file.as_deref());
                    false
                } else {
                    true
                }
            });
            self.ledger.folders[idx].pending.push(PendingEvent {
                id: event_id_for(folder_id, &candidate.rel_path, ActivityVerb::Added, ev_ms),
                rel_path: candidate.rel_path.clone(),
                previous_path: None,
                verb: ActivityVerb::Added,
                already_there: sight.already_there,
                kind,
                delivery: DeliveryMode::Content,
                event_ms: ev_ms,
                observed_ms: now_ms,
                offset_s: ev_stamp.offset_s,
                window: ev_window,
                window_end_ms: ev_window_end,
                metadata,
                content_hash: new_hash.clone(),
                note_payload: None,
                note_is_diff: false,
                is_revision: false,
                backfill: candidate.is_backfill,
                retry_at_ms: None,
                tries: 0,
                staged_file: Some(stage_file_name),
                from_mount_read: true,
            });
        }

        let entry = self.ledger.folders[idx]
            .files
            .entry(candidate.rel_path.clone())
            .or_insert_with(|| TrackedFile {
                rel_path: candidate.rel_path.clone(),
                inode: candidate.inode,
                size_bytes: actual_size,
                mtime_ns: staged.mtime_ns,
                content_hash: new_hash.clone(),
                kind,
                delivery: DeliveryMode::Content,
                delivered_to_journal: false,
                excluded_before_span: false,
                excluded_software_package: false,
                last_sent_hash: None,
                last_note_text: None,
                last_note_ms: None,
                pending_revision_save_ms: None,
                pending_revision_hash: None,
            });
        entry.inode = candidate.inode;
        entry.size_bytes = actual_size;
        entry.mtime_ns = staged.mtime_ns;
        entry.kind = kind;
        entry.delivery = DeliveryMode::Content;
        entry.content_hash = new_hash;
        entry.excluded_before_span = false;
        self.ledger.folders[idx]
            .inventory
            .settled(&candidate.rel_path);

        let _ = self.save();
        true
    }

    /// Set one failing remote file aside for 30 minutes and optionally back off
    /// the folder for 2 minutes so a bad file or flailing mount cannot stall progress.
    pub fn record_mount_read_failure(&mut self, folder_id: &str, rel_path: &str, backoff: bool) {
        let now_ms = self.clock.now_ms();
        let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) else {
            return;
        };
        folder.mount_file_set_aside.insert(
            rel_path.to_owned(),
            now_ms.saturating_add(MOUNT_FILE_SET_ASIDE_MS),
        );
        if backoff {
            folder.mount_backoff_until_ms = Some(now_ms.saturating_add(MOUNT_FAILURE_BACKOFF_MS));
        }
    }

    /// Record completion of a mount-read batch so remaining files pace at
    /// `MOUNT_BATCH_CADENCE_MS` instead of hammering the mount continuously.
    pub fn mark_mount_batch_finished(&mut self, folder_ids: &[String]) {
        let now_ms = self.clock.now_ms();
        for id in folder_ids {
            if let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == *id) {
                if folder.mount_candidates.is_empty() {
                    folder.last_mount_batch_ms = None;
                } else {
                    folder.last_mount_batch_ms = Some(now_ms);
                }
            }
        }
    }

    /// Inspect which folder/window is next due for delivery and which paths
    /// need a pre-delivery existence check outside the engine lock.
    #[must_use]
    pub fn peek_delivery_check(&self, computer_paused: bool) -> Option<DeliveryCheckPlan> {
        if computer_paused {
            return None;
        }
        let now_ms = self.clock.now_ms();
        let mut newest: Option<(usize, &Window)> = None;

        for (idx, folder) in self.ledger.folders.iter().enumerate() {
            if !folder.can_deliver_changes() {
                continue;
            }
            for ev in ready_changes(&folder.pending, now_ms, self.holds_photos(folder)) {
                if newest.is_none_or(|(_, window)| ev.window > *window) {
                    newest = Some((idx, &ev.window));
                }
            }
        }

        let (idx, window) = newest?;
        let window = window.clone();
        let folder = &self.ledger.folders[idx];
        let events = window_changes(&folder.pending, &window, now_ms, self.holds_photos(folder));

        let mut seen = BTreeSet::new();
        let mut paths = Vec::new();
        for ev in events.into_iter().take(500) {
            if ev.verb != ActivityVerb::Removed && seen.insert(ev.rel_path.clone()) {
                paths.push(ev.rel_path.clone());
            }
        }

        Some(DeliveryCheckPlan {
            folder_id: folder.id.clone(),
            folder_root: folder.path.clone(),
            window,
            paths,
        })
    }

    /// Build a `SegmentDelivery` using pre-computed metadata checks performed
    /// outside the engine lock.
    pub fn build_delivery_with_checks(
        &mut self,
        computer_paused: bool,
        folder_id: &str,
        window: Window,
        checks: &HashMap<String, FileCheck>,
    ) -> Option<SegmentDelivery> {
        if computer_paused {
            return None;
        }
        let now_ms = self.clock.now_ms();
        let idx = self.ledger.folders.iter().position(|f| f.id == folder_id)?;
        let holds_photos = self.holds_photos(&self.ledger.folders[idx]);
        let folder = &mut self.ledger.folders[idx];
        if !folder.can_deliver_changes() {
            return None;
        }

        let events = window_changes(&folder.pending, &window, now_ms, holds_photos);

        let mut dropped_paths: BTreeSet<String> = BTreeSet::new();
        let mut staged_bytes = 0u64;
        let mut selected_events: Vec<PendingEvent> = Vec::with_capacity(events.len());
        let mut staged_files = Vec::new();
        let mut projected = HashMap::new();
        let mut dirty = false;
        // Paths of notes with a change left out here: their newer ones wait too.
        let mut waiting: BTreeSet<String> = BTreeSet::new();

        for mut ev in events {
            if selected_events.len() >= 500 {
                break;
            }
            if (has_turn(&ev) || follows_a_note(&ev))
                && note_paths(&ev).any(|path| waiting.contains(path))
            {
                waiting.extend(note_paths(&ev).map(str::to_owned));
                continue;
            }
            if ev.verb != ActivityVerb::Removed {
                match checks
                    .get(&ev.rel_path)
                    .copied()
                    .unwrap_or(FileCheck::Unavailable)
                {
                    FileCheck::File { resident } => {
                        if !resident && !ev.from_mount_read && ev.delivery == DeliveryMode::Content
                        {
                            projected.insert(ev.id.clone(), ev.clone());
                            ev.delivery = DeliveryMode::MetadataOnly;
                            ev.content_hash = None;
                            ev.note_payload = None;
                            ev.staged_file = None;
                        }
                    }
                    // Renamed or removed since the last look. The next one says which,
                    // unless part of the folder can't be read.
                    FileCheck::Missing
                        if !(folder.last_walk_complete
                            && folder
                                .files
                                .get(&ev.rel_path)
                                .is_some_and(|t| t.delivered_to_journal)) =>
                    {
                        dropped_paths.insert(ev.rel_path);
                        continue;
                    }
                    FileCheck::Missing | FileCheck::Unavailable => {
                        if let Some(held) = folder.pending.iter_mut().find(|held| held.id == ev.id)
                        {
                            held.retry_at_ms = Some(now_ms.saturating_add(RETRY_MS[0]));
                            dirty = true;
                        }
                        if has_turn(&ev) {
                            waiting.extend(note_paths(&ev).map(str::to_owned));
                        }
                        continue;
                    }
                }
            }
            if ev.delivery != DeliveryMode::Content {
                selected_events.push(ev);
                continue;
            }
            let ext = ev.metadata.extension.as_deref().unwrap_or("");
            let needs_image_convert = matches!(ev.kind, FileKind::Screenshot | FileKind::Photo)
                && self.supported.convertible_image_extensions.contains(ext);
            // Conversions can expand to fill the whole content allowance.
            if (needs_image_convert && !staged_files.is_empty())
                || staged_files.len() >= MAX_UPLOAD_CONTENT_PARTS
                || (!staged_files.is_empty()
                    && staged_bytes.saturating_add(ev.metadata.size_bytes)
                        > super::types::MAX_CONTENT_BYTES)
            {
                if has_turn(&ev) {
                    waiting.extend(note_paths(&ev).map(str::to_owned));
                }
                continue;
            }
            let staged_path = if ev.from_mount_read && !has_turn(&ev) {
                let candidate_path = ev
                    .staged_file
                    .as_deref()
                    .and_then(|name| stage_path_for(&self.state_dir, folder_id, name));
                match candidate_path {
                    Some(path) if path.is_file() => Some(path),
                    _ => {
                        // Staged remote copy disappeared before upload: drop event and let
                        // the next walk re-queue if the owner still wants mount reads.
                        dropped_paths.insert(ev.rel_path);
                        continue;
                    }
                }
            } else {
                None
            };
            staged_bytes = if needs_image_convert {
                super::types::MAX_CONTENT_BYTES
            } else {
                staged_bytes.saturating_add(ev.metadata.size_bytes)
            };
            staged_files.push(StagedContentFile {
                event_id: ev.id.clone(),
                rel_path: ev.rel_path.clone(),
                kind: ev.kind,
                content_hash: ev.content_hash.clone(),
                note_payload: ev.note_payload.clone(),
                note_is_diff: ev.note_is_diff,
                is_revision: ev.is_revision,
                needs_image_convert,
                staged_path,
            });
            selected_events.push(ev);
        }

        let folder_id_owned = folder.id.clone();
        let folder_name = folder.name.clone();
        let folder_root = folder.path.clone();
        let facet = folder.facet.as_ref().map(|f| f.name.clone());
        let kinds = folder.kinds;

        if !dropped_paths.is_empty() {
            for rel in dropped_paths {
                let mut known_as = rel.clone();
                let mut left_text: Option<PendingEvent> = None;
                folder.pending.retain(|ev| {
                    if ev.rel_path != rel
                        || ev.verb == ActivityVerb::Removed
                        || selected_events.iter().any(|sent| sent.id == ev.id)
                    {
                        return true;
                    }
                    if let Some(from) = &ev.previous_path {
                        known_as.clone_from(from);
                    }
                    if ev.note_payload.is_some()
                        && left_text
                            .as_ref()
                            .is_none_or(|held| held.event_ms <= ev.event_ms)
                    {
                        left_text = Some(ev.clone());
                    }
                    cleanup_stage_file(&self.state_dir, folder_id, ev.staged_file.as_deref());
                    false
                });
                // An unsent file is new to the next look. One the journal has goes back
                // to the name and content sent last, so the next look sees what changed.
                let Some(mut tracked) = folder.files.remove(&rel) else {
                    // Earlier versions left a renamed note's text at its old name.
                    if let Some(held) = left_text
                        && let Some(moved_to) = folder
                            .files
                            .values()
                            .filter(|t| is_text(t.kind) && t.content_hash == held.content_hash)
                            // Not a copy of it that has already gone.
                            .min_by_key(|t| t.last_sent_hash == t.content_hash)
                            .map(|t| t.rel_path.clone())
                    {
                        queue_note_change(
                            folder,
                            &self.state_dir,
                            self.clock.as_ref(),
                            now_ms,
                            NoteChange {
                                rel_path: moved_to,
                                kind: held.kind,
                                text: held.note_payload,
                                content_hash: held.content_hash,
                                metadata: held.metadata,
                                backfill: held.backfill,
                                was_tried: held.tries > 0,
                                from_mount_read: held.from_mount_read,
                            },
                        );
                    }
                    continue;
                };
                if !tracked.delivered_to_journal {
                    continue;
                }
                if folder.files.contains_key(&known_as) {
                    known_as = rel;
                }
                if tracked.delivery == DeliveryMode::Content {
                    tracked.content_hash.clone_from(&tracked.last_sent_hash);
                    tracked.mtime_ns = 0;
                }
                tracked.rel_path.clone_from(&known_as);
                folder.files.insert(known_as, tracked);
            }
            maybe_clear_backfill(folder);
            dirty = true;
        }
        if dirty {
            let _ = self.save();
        }
        if selected_events.is_empty() {
            return None;
        }

        Some(SegmentDelivery {
            folder_id: folder_id_owned,
            folder_name,
            folder_root,
            facet,
            kinds,
            window,
            events: selected_events,
            content_files: staged_files,
            projected,
        })
    }

    /// Pick the next ready five-minute segment across all `On` folders
    /// (newest window first, honoring Band 4 newest-first backfill ordering).
    /// Returns `None` while paused by the computer or when no window is closed/due.
    pub fn next_delivery(&mut self, computer_paused: bool) -> Option<SegmentDelivery> {
        let plan = self.peek_delivery_check(computer_paused)?;
        let fs_impl = local::SystemFolderFs;
        let checks: HashMap<String, FileCheck> = plan
            .paths
            .iter()
            .map(|rel| {
                (
                    rel.clone(),
                    local::FolderFs::check_file(&fs_impl, &plan.folder_root, rel),
                )
            })
            .collect();
        self.build_delivery_with_checks(computer_paused, &plan.folder_id, plan.window, &checks)
    }

    /// Returns whether this drain can continue. A stale answer changes nothing.
    pub fn record_outcome(&mut self, delivery: &SegmentDelivery, outcome: DeliveryOutcome) -> bool {
        let now_ms = self.clock.now_ms();
        let Some(folder) = self
            .ledger
            .folders
            .iter_mut()
            .find(|f| f.id == delivery.folder_id)
        else {
            return false;
        };
        let events: HashMap<_, _> = delivery
            .events
            .iter()
            .map(|ev| (ev.id.as_str(), ev))
            .collect();
        if events.is_empty()
            || events.len() != delivery.events.len()
            || !folder.can_deliver_changes()
            || folder.path != delivery.folder_root
            || folder.kinds != delivery.kinds
            || folder.name != delivery.folder_name
            || folder.facet.as_ref().map(|f| &f.name) != delivery.facet.as_ref()
        {
            return false;
        }
        let mut unmatched = events.clone();
        for pending in &folder.pending {
            if events.contains_key(pending.id.as_str()) {
                let Some(sent) = unmatched.remove(pending.id.as_str()) else {
                    return false;
                };
                if pending.window != delivery.window
                    || delivery.projected.get(&pending.id).unwrap_or(sent) != pending
                {
                    return false;
                }
            }
        }
        if !unmatched.is_empty() {
            return false;
        }
        let retire_batch = matches!(outcome, DeliveryOutcome::InvalidPermanent);
        let (accepted, refused, skipped) = match outcome {
            DeliveryOutcome::Hold => {
                for ev in &mut folder.pending {
                    if events.contains_key(ev.id.as_str()) {
                        let step = (ev.tries as usize).min(RETRY_MS.len() - 1);
                        ev.tries = ev.tries.saturating_add(1);
                        ev.retry_at_ms = Some(now_ms.saturating_add(RETRY_MS[step]));
                    }
                }
                let _ = self.save();
                return false;
            }
            DeliveryOutcome::Delivered => (true, BTreeSet::new(), BTreeSet::new()),
            DeliveryOutcome::DeliveredWithDetails { refused, skipped } => (true, refused, skipped),
            DeliveryOutcome::Refused(ids) => (false, ids, BTreeSet::new()),
            DeliveryOutcome::InvalidPermanent => (false, BTreeSet::new(), BTreeSet::new()),
        };
        if refused.iter().any(|id| {
            !events
                .get(id.as_str())
                .is_some_and(|ev| ev.delivery == DeliveryMode::Content)
        }) || (!accepted && !retire_batch && refused.is_empty())
        {
            return false;
        }
        let mut completed_backfill = 0u64;
        if retire_batch {
            for ev in &delivery.events {
                if ev.verb != ActivityVerb::Removed {
                    folder.refused_files.insert(ev.rel_path.clone());
                }
            }
        }
        for ev in &delivery.events {
            if refused.contains(&ev.id) {
                folder.refused_files.insert(ev.rel_path.clone());
            }
        }
        if accepted {
            for ev in &delivery.events {
                if refused.contains(&ev.id) {
                    continue;
                }
                let sent_content =
                    ev.delivery == DeliveryMode::Content && !skipped.contains(&ev.id);
                if skipped.contains(&ev.id) && ev.delivery == DeliveryMode::Content {
                    folder.refused_files.insert(ev.rel_path.clone());
                } else if sent_content {
                    folder.refused_files.remove(&ev.rel_path);
                }
                if ev.backfill {
                    completed_backfill += 1;
                }
                folder.items_taken_in = folder.items_taken_in.saturating_add(1);
                folder.last_taken_in_ms = Some(now_ms);
                if let Some(ref hook) = self.intake_hook {
                    hook(&ev.id);
                }
                remember_left_name(&mut folder.left_names, ev, &self.supported.note_extensions);
                if let Some(tracked) = folder.files.get_mut(&ev.rel_path) {
                    // A rename or a removal alone doesn't give the journal the file
                    // that has this name now.
                    tracked.delivered_to_journal |= sent_content
                        || !matches!(ev.verb, ActivityVerb::Renamed | ActivityVerb::Removed);
                    if ev.kind == FileKind::Note {
                        tracked.last_note_ms = Some(
                            tracked
                                .last_note_ms
                                .map_or(ev.event_ms, |last| last.max(ev.event_ms)),
                        );
                    }
                    if sent_content && ev.content_hash.is_some() {
                        tracked.last_sent_hash = ev.content_hash.clone();
                    }
                    // The journal lets go of a note's text once it has the file as
                    // a document.
                    if sent_content && (ev.note_payload.is_some() || ev.kind != FileKind::Note) {
                        let is_note = ev.kind == FileKind::Note;
                        tracked.last_note_text = ev.note_payload.clone().filter(|_| is_note);
                    }
                }
            }
        }

        folder.pending.retain_mut(|ev| {
            if !events.contains_key(ev.id.as_str()) {
                return true;
            }
            if refused.contains(&ev.id) {
                ev.delivery = DeliveryMode::MetadataOnly;
                ev.content_hash = None;
                ev.note_payload = None;
                ev.staged_file = None;
                ev.from_mount_read = false;
                ev.retry_at_ms = None;
                return true;
            }
            !accepted && !retire_batch
        });
        folder.fallback_to_details = folder
            .fallback_to_details
            .saturating_add(refused.len() as u64);
        folder.backfill_done = folder.backfill_done.saturating_add(completed_backfill);
        maybe_clear_backfill(folder);
        if delivery.events.iter().any(|ev| ev.staged_file.is_some()) {
            self.let_go.borrow_mut().insert(folder.id.clone());
        }
        self.save().is_ok()
    }

    /// Snapshot of pending folder window-end timestamps and eligible folder photo
    /// waiting counts for live `window_end_ms <= now_ms` evaluation at read time.
    #[must_use]
    pub fn waiting_snapshot(&self, journal_lists: Option<bool>) -> FolderWaitingSnapshot {
        let journal_photos = self.journal_lists_folder_photos == Some(true);
        let mut snapshot = FolderWaitingSnapshot::default();
        for f in &self.ledger.folders {
            if f.mode == FolderMode::Off {
                continue;
            }
            snapshot.has_refused |= !f.refused_files.is_empty();
            if f.mode == FolderMode::SettingUp {
                snapshot.awaiting_setup |= f.returning;
            } else {
                // Includes any the reader will try again.
                snapshot.held_unread |= f.reads_mount_contents() && !f.mount_unread.is_empty();
            }
            let sends = journal_lists != Some(false) && f.can_deliver_changes();
            let ends = f.pending.iter().map(|ev| ev.window_end_ms);
            if sends {
                snapshot.pending_window_ends.extend(ends);
            } else {
                snapshot.held_window_ends.extend(ends);
            }
            if f.uses_shared_photo_path(true)
                && f.kinds.photos
                && !self.ledger.pending_photo_turn_offs.contains(&f.id)
                && let Some(waiting_photos) = self
                    .photo_states
                    .get(&f.id)
                    .and_then(|ps| ps.last_status.as_ref())
                    .map(|st| st.counts.waiting_on_device)
            {
                if sends && journal_photos && f.mode == FolderMode::On {
                    snapshot.photo_waiting = snapshot.photo_waiting.saturating_add(waiting_photos);
                } else {
                    snapshot.held_photos |= waiting_photos > 0;
                }
            }
        }
        snapshot
    }

    /// Live sealed waiting count across active folders and eligible folder photos at `now_ms`.
    #[must_use]
    pub fn sealed_waiting(&self, now_ms: i64, journal_lists: Option<bool>) -> u64 {
        self.waiting_snapshot(journal_lists).sealed_waiting(now_ms)
    }

    /// Build the D-Bus / UI / CLI status snapshot including active mount-read hold state.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn document_with_conditions(
        &self,
        facets: Vec<FacetOption>,
        facets_state: super::types::FacetsAvailability,
        computer_paused: bool,
        paired: bool,
        offline: bool,
        journal_lists: Option<bool>,
        conditions: HostReadConditions,
    ) -> FoldersDocument {
        let now_ms = self.clock.now_ms();
        let folders = self
            .ledger
            .folders
            .iter()
            .map(|f| {
                let progress = if f.backfill_total > 0 && f.backfill_done < f.backfill_total {
                    Some([f.backfill_done, f.backfill_total])
                } else {
                    None
                };
                let mount_hold = if f.reads_mount_contents()
                    && f.mount_waiting > 0
                    && f.mode == FolderMode::On
                    && f.attention.is_none()
                    && !computer_paused
                {
                    let all_set_aside = !f.mount_candidates.is_empty()
                        && f.mount_candidates.iter().all(|cand| {
                            f.mount_file_set_aside
                                .get(&cand.rel_path)
                                .is_some_and(|&until| until > now_ms)
                        });
                    if let Some(reason) = conditions.hold_reason() {
                        Some(reason)
                    } else if f.mount_backoff_until_ms.is_some_and(|until| until > now_ms)
                        || all_set_aside
                    {
                        Some(MountHoldReason::Backoff)
                    } else {
                        None
                    }
                } else {
                    None
                };
                let ps_opt = self.photo_states.get(&f.id);
                let photo_status = ps_opt.and_then(|ps| ps.last_status.clone());
                let photo_interpretation = if ps_opt.is_some_and(|ps| ps.interpretation_dirty) {
                    f.interpretation()
                } else {
                    photo_status
                        .as_ref()
                        .and_then(|st| st.interpretation)
                        .unwrap_or_else(|| f.interpretation())
                };
                let keep_originals = if ps_opt.is_some_and(|ps| ps.keep_originals_dirty) {
                    f.keeps_originals()
                } else {
                    photo_status
                        .as_ref()
                        .map_or_else(|| f.keeps_originals(), |st| st.keep_originals)
                };
                let photo_history_opted_in = photo_status
                    .as_ref()
                    .is_some_and(PhotoCollectionStatus::is_photo_history_opted_in);
                let has_held_out_photo_history =
                    ps_opt.is_some_and(PhotoFolderState::has_held_out_photo_history);
                let older_photo_history_scanned =
                    ps_opt.is_some_and(PhotoFolderState::older_photo_history_scanned);
                FolderSummary {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    path: f.path.display().to_string(),
                    label: f.label.clone(),
                    mode: f.mode,
                    returning: f.returning,
                    kinds: f.kinds,
                    facet: f.facet.clone(),
                    overlap: f.overlap.clone(),
                    attention: f.attention,
                    preview: f.preview.clone(),
                    progress,
                    waiting: f.pending.len() as u64,
                    items_taken_in: f.items_taken_in,
                    last_taken_in_ms: f.last_taken_in_ms,
                    last_checked_ms: f.last_checked_ms,
                    cant_read: f.cant_read,
                    limited_mount: f.limited_mount,
                    read_mount_contents: f.reads_mount_contents(),
                    mount_waiting: f.mount_waiting,
                    mount_waiting_bytes: f.mount_waiting_bytes,
                    mount_hold,
                    fallback_to_details: f.fallback_to_details,
                    journal_lists,
                    paused_by_computer: computer_paused && f.mode == FolderMode::On,
                    photo_path_opted_in: f.photo_path_opted_in == Some(true),
                    photo_interpretation,
                    keep_originals,
                    photo_history_opted_in,
                    has_held_out_photo_history,
                    older_photo_history_scanned,
                    photo_status,
                    include_software_packages: f.includes_software_packages(),
                    excluded_packages: f.excluded_packages.clone(),
                    software_packages_rechecking: f.software_packages_rechecking,
                }
            })
            .collect();
        FoldersDocument {
            v: 1,
            folders,
            facets,
            facets_state,
            computer_paused,
            paired,
            offline,
            journal_lists,
            journal_lists_folder_photos: self.journal_lists_folder_photos,
            choice_unsaved: self.choice_unsaved.get(),
            add_refused: self.add_refused.get(),
        }
    }

    /// Build the D-Bus / UI / CLI status snapshot.
    #[must_use]
    pub fn document(
        &self,
        facets: Vec<FacetOption>,
        facets_state: super::types::FacetsAvailability,
        computer_paused: bool,
        paired: bool,
        offline: bool,
        journal_lists: Option<bool>,
    ) -> FoldersDocument {
        self.document_with_conditions(
            facets,
            facets_state,
            computer_paused,
            paired,
            offline,
            journal_lists,
            HostReadConditions::default(),
        )
    }

    #[must_use]
    pub(crate) fn load_recents(&self) -> Recents {
        let Some(ref path) = self.recents_path else {
            return Recents::default();
        };
        let Ok(meta) = fs::metadata(path) else {
            *self.recents_cache.borrow_mut() = None;
            return Recents::default();
        };
        let Ok(modified) = meta.modified() else {
            *self.recents_cache.borrow_mut() = None;
            return Recents::default();
        };
        let stamp: RecentsStamp = (meta.dev(), meta.ino(), meta.len(), modified);
        if let Some((cached_stamp, cached_recents)) = self.recents_cache.borrow().as_ref()
            && *cached_stamp == stamp
        {
            return cached_recents.clone();
        }
        match fs::read_to_string(path) {
            Ok(text) => {
                #[cfg(test)]
                self.recents_parse_count
                    .set(self.recents_parse_count.get() + 1);
                let parsed = Recents::parse(&text);
                *self.recents_cache.borrow_mut() = Some((stamp, parsed.clone()));
                parsed
            }
            Err(_) => {
                *self.recents_cache.borrow_mut() = None;
                Recents::default()
            }
        }
    }

    // ── Shared folder-photo worker coordination ─────────────────────────────

    #[cfg(test)]
    #[must_use]
    pub(crate) fn photo_state(&self, folder_id: &str) -> Option<&PhotoFolderState> {
        self.photo_states.get(folder_id)
    }

    /// Plan bounded metadata probes for a completed walk without doing disk I/O.
    /// Returns `(folder_root, allow_remote, probes)` when probes are needed.
    pub fn plan_photo_metadata_probes(
        &mut self,
        folder_id: &str,
        walk: &WalkOutcome,
        computer_paused: bool,
        conditions: HostReadConditions,
    ) -> Option<(PathBuf, bool, Vec<PhotoMetadataProbeRequest>)> {
        self.read_photos_again(folder_id, false);
        let idx = self.ledger.folders.iter().position(|f| f.id == folder_id)?;
        let folder = &self.ledger.folders[idx];
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || is_root_mount_down(folder, walk)
        {
            return None;
        }
        let mut blocked_prefixes = downed_submounts(folder, walk);
        blocked_prefixes.extend(walk.unreachable_prefixes.iter().cloned());
        let root = folder.path.clone();
        let allow_remote =
            folder.reads_mount_contents() && !computer_paused && conditions.hold_reason().is_none();
        let (all_walked, photo_walked) = walked_to_photo_files(&walk.files, &walk.mounted_subdirs);
        if folder.mode == FolderMode::SettingUp && !self.photo_states.contains_key(folder_id) {
            let mut temp = PhotoFolderState::default();
            let probes = temp.plan_metadata_probes(&all_walked, &photo_walked, allow_remote);
            return Some((root, allow_remote, probes));
        }
        let ps = self.photo_states.entry(folder_id.to_owned()).or_default();
        let held_changed =
            if !ps.uncovered_software_prefixes.is_empty() && !ps.has_photo_history_opted_in() {
                ps.hold_out_uncovered_software_photos(&all_walked, &blocked_prefixes)
            } else {
                false
            };
        let probes = ps.plan_metadata_probes(&all_walked, &photo_walked, allow_remote);
        if held_changed || !probes.is_empty() {
            self.save_photo_state(folder_id);
        }
        Some((root, allow_remote, probes))
    }

    #[must_use]
    pub fn pending_photo_turn_offs(&self) -> Vec<String> {
        self.ledger
            .pending_photo_turn_offs
            .iter()
            .cloned()
            .collect()
    }

    pub fn mark_photo_turn_off_completed(&mut self, folder_id: &str) {
        if self.ledger.pending_photo_turn_offs.remove(folder_id) {
            let _ = self.save();
        }
    }

    #[must_use]
    pub fn photo_sync_folder_ids(&self) -> Vec<String> {
        self.ledger
            .folders
            .iter()
            .filter(|f| {
                self.shared_photo_path_active(f)
                    && f.kinds.photos
                    && matches!(f.mode, FolderMode::On | FolderMode::Paused)
            })
            .map(|f| f.id.clone())
            .collect()
    }

    /// Build a `POST /folder/photos/status` request when folder health changes
    /// (unmounted/missing/unreadable or recovery) OR when `runtime_collection`
    /// needs post-restart hydration before any upload/non-copy call.
    #[must_use]
    pub fn next_photo_status_report(
        &self,
        folder_id: &str,
        device_name: &str,
        computer_paused: bool,
    ) -> Option<FolderPhotoStatusRequest> {
        let folder = self.ledger.folders.iter().find(|f| f.id == folder_id)?;
        if !self.shared_photo_path_active(folder) || !folder.kinds.photos {
            return None;
        }
        let ps = self.photo_states.get(folder_id)?;
        let now_ms = self.clock.now_ms();
        if ps.retry_after_ms.is_some_and(|at| at > now_ms) {
            return None;
        }
        let (access_state, attention_code, attention_detail) = match folder.attention {
            Some(FolderAttention::Unmounted) => (
                "unavailable".to_owned(),
                Some("volume_offline".to_owned()),
                Some("Watched directory is not mounted".to_owned()),
            ),
            Some(FolderAttention::Missing) => (
                "unavailable".to_owned(),
                Some("folder_missing".to_owned()),
                Some("Watched directory is missing".to_owned()),
            ),
            Some(FolderAttention::Unreadable) => (
                "unavailable".to_owned(),
                Some("folder_unreadable".to_owned()),
                Some("Watched directory could not be read".to_owned()),
            ),
            None => ("authorized".to_owned(), None, None),
        };
        let desired = (access_state.clone(), attention_code.clone());
        let access_changed = match ps.last_reported_access.as_ref() {
            Some(prev) => prev != &desired,
            None => attention_code.is_some(),
        };
        let needs_hydration =
            ps.scan_completed && (ps.runtime_collection.is_none() || ps.last_status.is_none());
        let periodic_refresh_due = ps.needs_periodic_status_refresh()
            && ps
                .last_status_refreshed_ms
                .is_none_or(|at| now_ms.saturating_sub(at) >= PHOTO_STATUS_REFRESH_INTERVAL_MS);
        if !access_changed
            && !needs_hydration
            && !ps.status_refresh_needed
            && !periodic_refresh_due
            && !ps.needs_initial_seed_reconcile
        {
            return None;
        }
        Some(FolderPhotoStatusRequest {
            folder_id: folder.id.clone(),
            display_name: Some(folder.name.clone()),
            device_name: Some(device_name.to_owned()),
            device_kind: Some("linux".to_owned()),
            access_state,
            attention_code,
            attention_detail,
            waiting_count: ps.waiting_count(),
            scan_paused: folder.mode == FolderMode::Paused || computer_paused,
            source_enabled: true,
            recognized_export: ps.recognized_export.clone(),
        })
    }

    #[must_use]
    pub fn needs_immediate_photo_status_refresh(&self, folder_id: &str) -> bool {
        self.photo_states
            .get(folder_id)
            .is_some_and(|ps| ps.status_refresh_needed)
    }

    pub fn mark_photo_status_reported(
        &mut self,
        folder_id: &str,
        access_state: String,
        attention_code: Option<String>,
        status: PhotoCollectionStatus,
    ) {
        let now_ms = self.clock.now_ms();
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.last_reported_access = Some((access_state, attention_code));
            ps.retry_after_ms = None;
            ps.last_status_refreshed_ms = Some(now_ms);
            if ps.hydrate_status(status) {
                self.save_photo_state(folder_id);
            }
        }
    }

    pub fn mark_photo_initial_seed_reconcile_existing(&mut self, folder_id: &str) {
        if let Some(ps) = self.photo_states.get_mut(folder_id)
            && ps.needs_initial_seed_reconcile
        {
            ps.needs_initial_seed_reconcile = false;
            self.save_photo_state(folder_id);
        }
    }

    /// Build the next full scan `(start, batches, finish)` and durably spend any
    /// one-shot `activate_on_full_scan` and `initial_seed_pending` intents BEFORE
    /// returning `start` to be sent over the wire, so a lost reply after
    /// `scan/start` can never replay `activate: true` over a journal-side turn-off
    /// or replay initial setup seeds (`keep_originals`/`facet`/`interpretation`)
    /// over journal-side edits on `15.9` or `15.10`/`16.0`.
    #[must_use]
    pub fn next_photo_full_scan(
        &mut self,
        folder_id: &str,
        device_name: &str,
    ) -> Option<(
        FolderPhotoScanStartRequest,
        Vec<FolderPhotoScanBatchRequest>,
        FolderPhotoScanFinishRequest,
    )> {
        let folder = self.ledger.folders.iter().find(|f| f.id == folder_id)?;
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.attention.is_some()
        {
            return None;
        }
        let now_ms = self.clock.now_ms();
        let (fid, fname, interp, keep_orig, facet) = (
            folder.id.clone(),
            folder.name.clone(),
            folder.interpretation(),
            folder.keeps_originals(),
            folder.facet.as_ref().map(|f| f.name.clone()),
        );
        let ps = self.photo_states.get_mut(folder_id)?;
        if !ps.needs_full_scan
            || ps.needs_walk_before_full_scan
            || ps.needs_initial_seed_reconcile
            || !ps.uncovered_software_prefixes.is_empty()
            || ps.retry_after_ms.is_some_and(|at| at > now_ms)
        {
            return None;
        }
        let scan_id = format!("scan-{fid}-{now_ms}");
        let built = ps.build_full_scan(
            &fid,
            scan_id,
            &fname,
            device_name,
            "linux",
            interp,
            keep_orig,
            facet.as_deref(),
        );
        if let Some(rollback) = ps.spend_pre_send_full_scan()
            && self.try_save_photo_state(folder_id).is_err()
        {
            if let Some(ps_restore) = self.photo_states.get_mut(folder_id) {
                ps_restore.rollback_pre_send_full_scan_spend(rollback);
            }
            return None;
        }
        Some(built)
    }

    pub fn hydrate_photo_collection(&mut self, folder_id: &str, collection: PhotoCollectionRef) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.hydrate_collection(collection);
        }
    }

    pub fn mark_photo_scan_started(&mut self, folder_id: &str, collection: PhotoCollectionRef) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.mark_scan_started(collection);
            self.save_photo_state(folder_id);
        }
    }

    pub fn mark_photo_full_scan_completed(
        &mut self,
        folder_id: &str,
        status: PhotoCollectionStatus,
    ) {
        let now_ms = self.clock.now_ms();
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.mark_full_scan_completed(status);
            ps.retry_after_ms = None;
            ps.last_status_refreshed_ms = Some(now_ms);
            ps.last_reported_access = Some(("authorized".to_owned(), None));
            self.save_photo_state(folder_id);
        }
    }

    pub fn mark_photo_scan_restart(&mut self, folder_id: &str) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.needs_full_scan = true;
            ps.retry_after_ms = None;
            self.save_photo_state(folder_id);
        }
    }

    pub fn mark_photo_retry_backoff(&mut self, folder_id: &str) {
        let now_ms = self.clock.now_ms();
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.retry_after_ms = Some(now_ms.saturating_add(PHOTO_SCAN_BUSY_BACKOFF_MS));
        }
    }

    pub fn clear_photo_retry_backoff(&mut self, folder_id: &str) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.retry_after_ms = None;
        }
    }

    #[must_use]
    pub fn next_photo_configure(&self, folder_id: &str) -> Option<FolderPhotoConfigureRequest> {
        let folder = self.ledger.folders.iter().find(|f| f.id == folder_id)?;
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.attention.is_some()
        {
            return None;
        }
        let ps = self.photo_states.get(folder_id)?;
        let now_ms = self.clock.now_ms();
        if !ps.scan_completed
            || ps.needs_full_scan
            || ps.needs_walk_before_full_scan
            || ps.last_status.is_none()
            || !ps.has_pending_configure()
            || ps.retry_after_ms.is_some_and(|at| at > now_ms)
        {
            return None;
        }
        Some(FolderPhotoConfigureRequest {
            folder_id: folder.id.clone(),
            display_name: Some(folder.name.clone()),
            interpretation: ps.interpretation_dirty.then(|| folder.interpretation()),
            keep_originals: ps.keep_originals_dirty.then(|| folder.keeps_originals()),
            facet: ps.facet_dirty.then(|| {
                folder
                    .facet
                    .as_ref()
                    .map(|f| f.name.trim())
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            }),
            range: None,
            widen_range: None,
            initial_range: ps.pending_initial_range.clone(),
            paused: ps.pause_dirty.then_some(folder.mode == FolderMode::Paused),
            turn_off: false,
            keep_candidate_ids: Vec::new(),
            drop_candidate_ids: Vec::new(),
        })
    }

    pub fn mark_photo_configure_applied(
        &mut self,
        folder_id: &str,
        sent: &FolderPhotoConfigureRequest,
        status: PhotoCollectionStatus,
    ) {
        let now_ms = self.clock.now_ms();
        let Some((cur_interp, cur_keep_orig, cur_facet, cur_paused)) = self
            .ledger
            .folders
            .iter()
            .find(|f| f.id == folder_id)
            .map(|f| {
                (
                    f.interpretation(),
                    f.keeps_originals(),
                    f.facet.as_ref().map(|fac| fac.name.clone()),
                    f.mode == FolderMode::Paused,
                )
            })
        else {
            return;
        };
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.mark_configure_applied(
                sent,
                cur_interp,
                cur_keep_orig,
                cur_facet.as_deref(),
                cur_paused,
                status,
            );
            ps.retry_after_ms = None;
            ps.last_status_refreshed_ms = Some(now_ms);
            self.save_photo_state(folder_id);
        }
    }

    #[must_use]
    pub fn next_photo_changes(&self, folder_id: &str) -> Vec<FolderPhotoScanChangesRequest> {
        let Some(folder) = self.ledger.folders.iter().find(|f| f.id == folder_id) else {
            return Vec::new();
        };
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.attention.is_some()
        {
            return Vec::new();
        }
        let Some(ps) = self.photo_states.get(folder_id) else {
            return Vec::new();
        };
        let now_ms = self.clock.now_ms();
        if ps.retry_after_ms.is_some_and(|at| at > now_ms) {
            return Vec::new();
        }
        ps.build_pending_changes(folder_id, folder.last_walk_complete)
    }

    pub fn mark_photo_changes_applied(
        &mut self,
        folder_id: &str,
        req: &FolderPhotoScanChangesRequest,
        status: PhotoCollectionStatus,
    ) {
        let now_ms = self.clock.now_ms();
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.mark_changes_applied(req, status);
            ps.retry_after_ms = None;
            ps.last_status_refreshed_ms = Some(now_ms);
            self.save_photo_state(folder_id);
        }
    }

    #[must_use]
    pub fn can_poll_photo_wanted(&self, folder_id: &str, computer_paused: bool) -> bool {
        let Some(folder) = self.ledger.folders.iter().find(|f| f.id == folder_id) else {
            return false;
        };
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.mode != FolderMode::On
            || computer_paused
            || folder.attention.is_some()
        {
            return false;
        }
        let Some(ps) = self.photo_states.get(folder_id) else {
            return false;
        };
        let now_ms = self.clock.now_ms();
        ps.scan_completed
            && !ps.needs_full_scan
            && !ps.needs_walk_before_full_scan
            && !ps.has_pending_configure()
            && ps.retry_after_ms.is_none_or(|at| at <= now_ms)
    }

    pub fn record_photo_wanted(
        &mut self,
        folder_id: &str,
        collection: PhotoCollectionRef,
        selection_revision: Option<String>,
        paused: bool,
        range: Option<RangeSpec>,
        wanted: Vec<CollectionWantedItem>,
    ) {
        if let Some(ps) = self.photo_states.get_mut(folder_id)
            && ps.record_wanted_response(collection, selection_revision, paused, range, wanted)
        {
            self.save_photo_state(folder_id);
        }
    }

    /// Snapshot what the worker needs to prepare queued wanted photos outside
    /// the engine lock (never performing file I/O or preview subprocess calls
    /// while holding `Engine`).
    #[must_use]
    pub fn photo_wanted_prep_context(
        &self,
        folder_id: &str,
        computer_paused: bool,
        conditions: HostReadConditions,
    ) -> Option<(PathBuf, bool, bool, Vec<WantedPhotoPrep>)> {
        let folder = self.ledger.folders.iter().find(|f| f.id == folder_id)?;
        if !self.shared_photo_path_active(folder)
            || !folder.kinds.photos
            || folder.mode != FolderMode::On
            || computer_paused
        {
            return None;
        }
        let ps = self.photo_states.get(folder_id)?;
        let now_ms = self.clock.now_ms();
        if ps.pending_wanted.is_empty()
            || !ps.scan_completed
            || ps.needs_full_scan
            || ps.needs_walk_before_full_scan
            || ps.has_pending_configure()
            || ps.journal_paused
            || ps.retry_after_ms.is_some_and(|at| at > now_ms)
        {
            return None;
        }
        let folder_healthy = folder.attention.is_none();
        let allow_remote =
            folder.reads_mount_contents() && !computer_paused && conditions.hold_reason().is_none();
        let preps: Vec<WantedPhotoPrep> = ps
            .pending_wanted
            .values()
            .map(|lease| ps.wanted_prep(&lease.item))
            .collect();
        Some((folder.path.clone(), allow_remote, folder_healthy, preps))
    }

    pub fn mark_photo_revision_changed(
        &mut self,
        folder_id: &str,
        candidate_id: &str,
        current_revision: Option<&str>,
    ) {
        if let Some(ps) = self.photo_states.get_mut(folder_id)
            && ps.note_revision_changed(candidate_id, current_revision)
        {
            self.save_photo_state(folder_id);
        }
    }

    /// Validate a folder segment `metadata_ack`. Never releases pending pixels.
    pub fn apply_photo_metadata_ack(
        &self,
        folder_id: &str,
        ack: &MetadataAck,
    ) -> Result<(), String> {
        let Some(ps) = self.photo_states.get(folder_id) else {
            return ack.validate().map_err(|e| e.to_string());
        };
        ps.apply_metadata_ack(ack)
    }

    /// Apply a verified `PixelReceiptAck` from `POST /app/devices/ingest` (`source = "photos"`),
    /// validating it against the exact submitted upload metadata before releasing or counting.
    pub fn apply_photo_receipt_ack(
        &mut self,
        folder_id: &str,
        submitted: &MetaPhotoUpload,
        ack: &PixelReceiptAck,
    ) -> bool {
        let released = self
            .photo_states
            .get_mut(folder_id)
            .is_some_and(|ps| ps.apply_pixel_receipt_ack(submitted, ack));
        if released {
            self.save_photo_state(folder_id);
            let now_ms = self.clock.now_ms();
            if let Some(folder) = self.ledger.folders.iter_mut().find(|f| f.id == folder_id) {
                folder.items_taken_in = folder.items_taken_in.saturating_add(1);
                folder.last_taken_in_ms = Some(now_ms);
                if let Some(ref hook) = self.intake_hook {
                    hook(&format!("photo:{folder_id}:{}", ack.candidate_id));
                }
                let _ = self.save();
            }
        }
        released
    }

    pub fn release_photo_wanted_not_wanted(
        &mut self,
        folder_id: &str,
        candidate_id: &str,
        wanted_revision: &str,
    ) {
        if let Some(ps) = self.photo_states.get_mut(folder_id)
            && ps.release_wanted_not_wanted(candidate_id, wanted_revision)
        {
            self.save_photo_state(folder_id);
        }
    }

    pub fn release_photo_wanted_after_non_copy(
        &mut self,
        folder_id: &str,
        candidate_id: &str,
        wanted_revision: &str,
        status: WantedNonCopyStatus,
    ) {
        if let Some(ps) = self.photo_states.get_mut(folder_id) {
            ps.release_wanted_after_non_copy(candidate_id, wanted_revision, status);
            self.save_photo_state(folder_id);
        }
    }
}

fn classification_limit(ext: Option<&str>, supported: &SupportedList) -> Option<u64> {
    let ext = ext?;
    if supported.transcript_extensions.contains(ext)
        && matches!(ext, "json" | "html" | "csv" | "tsv")
    {
        Some(solstone_core_structured_exports::MAX_STRUCTURED_EXPORT_BYTES as u64)
    } else if supported.note_extensions.contains(ext)
        || (supported.transcript_extensions.contains(ext) && !matches!(ext, "vtt" | "srt"))
    {
        Some(supported.max_note_bytes)
    } else {
        None
    }
}

fn try_read_classification(
    root: &Path,
    rel_path: &str,
    ext: Option<&str>,
    size: u64,
    supported: &SupportedList,
    #[cfg(test)] read_counter: &Cell<usize>,
) -> io::Result<Option<Vec<u8>>> {
    let Some(raw_limit) = classification_limit(ext, supported) else {
        return Ok(None);
    };
    let limit = raw_limit.min(supported.max_content_bytes);
    if size > limit {
        return Ok(None);
    }
    #[cfg(test)]
    read_counter.set(read_counter.get() + 1);
    local::read_file(root, rel_path, limit).map(Some)
}

fn read_classification(
    root: &Path,
    rel_path: &str,
    ext: Option<&str>,
    size: u64,
    supported: &SupportedList,
) -> Option<Vec<u8>> {
    #[cfg(test)]
    let counter = Cell::new(0);
    try_read_classification(
        root,
        rel_path,
        ext,
        size,
        supported,
        #[cfg(test)]
        &counter,
    )
    .ok()
    .flatten()
}

fn span_start_ms(span: Span, now_ms: i64, clock: &dyn Clock) -> i64 {
    use jiff::{Span as Period, Timestamp, tz::Offset};
    if span == Span::All {
        return i64::MIN;
    }
    let Ok(instant) = Timestamp::from_millisecond(now_ms) else {
        return now_ms;
    };
    let offset = Offset::from_seconds(clock.offset_s_at(now_ms)).unwrap_or(Offset::UTC);
    let today = offset.to_datetime(instant).date();
    let date = match span {
        Span::Today => today,
        Span::Last30Days => today.saturating_sub(Period::new().days(30)),
        Span::Last6Months => today.saturating_sub(Period::new().months(6)),
        Span::LastYear => today.saturating_sub(Period::new().years(1)),
        Span::All => unreachable!(),
    };
    let Ok(midnight) = Offset::UTC.to_timestamp(date.at(0, 0, 0, 0)) else {
        return now_ms;
    };
    let wall = midnight.as_millisecond();
    let local_day = |ms| (ms + i64::from(clock.offset_s_at(ms)) * 1000).div_euclid(DAY_MS);
    let target = wall.div_euclid(DAY_MS);
    let candidate = wall - i64::from(clock.offset_s_at(wall)) * 1000;
    if local_day(candidate) == target && local_day(candidate - 1) < target {
        return candidate;
    }
    let (mut lo, mut hi) = (wall - DAY_MS, wall + DAY_MS);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if local_day(mid) >= target {
            hi = mid
        } else {
            lo = mid
        }
    }
    hi
}

/// Build a deterministic client-assigned folder ID matching
/// `^[a-z0-9][a-z0-9_-]{0,63}$` (protocol v3 contract).
fn make_folder_id(name: &str, canonical: &Path) -> String {
    let hash = &sha256_hex(canonical.to_string_lossy().as_bytes())[..8];
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if (ch == '-' || ch == '_' || ch == ' ') && !slug.is_empty() && !last_dash {
            slug.push('-');
            last_dash = true;
        }
        if slug.len() >= 40 {
            break;
        }
    }
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        format!("folder-{hash}")
    } else {
        format!("{slug}-{hash}")
    }
}

/// Whether a newer change to `rel_path` in `window` takes this one's place. A
/// rename says something else, so it stays.
fn replaces(ev: &PendingEvent, rel_path: &str, window: &Window) -> bool {
    ev.rel_path == rel_path
        && ev.window == *window
        && !matches!(ev.verb, ActivityVerb::Renamed | ActivityVerb::Removed)
}

/// Drop the waiting changes that a file going as details only takes the place of:
/// those in its window, and any that need the bytes it had. Says whether one was
/// part of the first import.
fn replace_with_details(
    folder: &mut FolderRecord,
    state_dir: &Path,
    rel_path: &str,
    window: &Window,
) -> bool {
    let mut backfill = false;
    folder.pending.retain(|ev| {
        let goes =
            replaces(ev, rel_path, window) || (ev.rel_path == rel_path && needs_its_file(ev));
        if goes {
            backfill |= ev.backfill;
            cleanup_stage_file(state_dir, &folder.id, ev.staged_file.as_deref());
        }
        !goes
    });
    if let Some(tracked) = folder.files.get_mut(rel_path) {
        tracked.pending_revision_save_ms = None;
        tracked.pending_revision_hash = None;
    }
    backfill
}

/// Drop the waiting changes of a file that is no longer taken in, when they need the
/// bytes it had. Says whether there were any.
fn drop_unreadable(folder: &mut FolderRecord, rel_path: &str) -> bool {
    let before = folder.pending.len();
    folder
        .pending
        .retain(|ev| ev.rel_path != rel_path || !needs_its_file(ev));
    if folder.pending.len() == before {
        return false;
    }
    // If it gets those bytes back, they are still to go.
    if let Some(tracked) = folder.files.get_mut(rel_path) {
        tracked.content_hash = None;
        tracked.mtime_ns = 0;
    }
    maybe_clear_backfill(folder);
    true
}

/// A note's text as it is on disk now.
struct NoteChange {
    rel_path: String,
    /// A note, unless the text waited as one and turned out to be something else.
    kind: FileKind,
    text: Option<String>,
    content_hash: Option<String>,
    metadata: PlatformMetadata,
    backfill: bool,
    from_mount_read: bool,
    /// Sent before without an answer, so the journal may have it.
    was_tried: bool,
}

/// When a change happened: the file's own time, or now when that isn't later than
/// the note's `last` change. An older copy put back would otherwise be ignored.
fn change_ms(file_ms: i64, last: Option<i64>, now_ms: i64) -> i64 {
    let file_ms = file_ms.min(now_ms);
    if last.is_some_and(|last| file_ms <= last) {
        now_ms
    } else {
        file_ms
    }
}

/// Queue a note's current text, once per five-minute window. Text the journal
/// already has goes again only when another change to the note is still waiting.
fn queue_note_change(
    folder: &mut FolderRecord,
    state_dir: &Path,
    clock: &dyn Clock,
    now_ms: i64,
    change: NoteChange,
) {
    let rel_path = change.rel_path;
    // It may have been a document until now, or have become one since.
    let is_document = match folder.files.get_mut(&rel_path) {
        Some(tracked) if tracked.kind == FileKind::Note => {
            tracked.pending_revision_save_ms = None;
            tracked.pending_revision_hash = None;
            false
        }
        tracked => tracked.is_some(),
    };
    let tracked = folder.files.get(&rel_path);
    let last = folder
        .pending
        .iter()
        .filter(|ev| note_paths(ev).any(|path| path == rel_path))
        .map(|ev| ev.event_ms)
        .chain(tracked.and_then(|t| t.last_note_ms))
        .chain(folder.left_names.get(&rel_path).copied())
        .max();
    let baseline = tracked.and_then(|t| t.last_note_text.as_deref());
    let undone = baseline
        .zip(change.text.as_deref())
        .is_some_and(|(before, after)| before.lines().eq(after.lines()));
    let verb = if baseline.is_some() || change.text.is_none() {
        ActivityVerb::Edited
    } else {
        ActivityVerb::Added
    };
    let original = folder
        .pending
        .iter()
        .rev()
        .find(|ev| ev.rel_path == rel_path && ev.verb == ActivityVerb::Added);
    let sight = folder
        .inventory
        .sight(&rel_path, change.metadata.modified_ms, now_ms, true);
    let already_there = original.map_or(sight.already_there, |ev| ev.already_there);
    let mut event_ms = change_ms(sight.at_ms, last, now_ms);
    if let Some(ev) = original
        && verb == ActivityVerb::Added
        && ev.already_there == Some(false)
        && ev.window == clock.stamp_at(event_ms).window()
        && last == Some(ev.event_ms)
    {
        event_ms = ev.event_ms;
    }
    let stamp = clock.stamp_at(event_ms);
    let window = stamp.window();

    // One that was tried without an answer may be in the journal.
    let mut was_tried = change.was_tried;
    let mut backfill = change.backfill;
    let folder_id = &folder.id;
    folder.pending.retain(|ev| {
        // A document's bytes, or text that couldn't be read when it was queued, may
        // never match the file again, and would hold this one.
        let is_unread = is_text(ev.kind)
            && !(is_document && ev.kind != FileKind::Note)
            && ev.rel_path == rel_path
            && ev.delivery == DeliveryMode::Content
            && ev.note_payload.is_none();
        let is_kept = !replaces(ev, &rel_path, &window) && !(is_unread && change.text.is_some());
        if !is_kept {
            was_tried |= ev.tries > 0;
            backfill |= ev.backfill;
            cleanup_stage_file(state_dir, folder_id, ev.staged_file.as_deref());
        }
        is_kept
    });
    // A rename waiting in this window takes the text with it, in one line, unless it
    // was tried already or another note has had the name since.
    let rename = folder.pending.iter().position(|ev| {
        ev.rel_path == rel_path
            && ev.verb == ActivityVerb::Renamed
            && ev.window == window
            && ev.tries == 0
    });
    let rename = rename.filter(|&at| {
        change.text.is_some()
            && !folder.pending.iter().enumerate().any(|(other, ev)| {
                other != at
                    && ev.event_ms >= folder.pending[at].event_ms
                    && note_paths(ev).any(|path| path == rel_path)
            })
    });
    let carries_text = !undone
        || was_tried
        || folder.pending.iter().enumerate().any(|(other, ev)| {
            Some(other) != rename && ev.rel_path == rel_path && ev.delivery == DeliveryMode::Content
        });
    if let Some(at) = rename {
        let rename = &mut folder.pending[at];
        rename.delivery = if carries_text {
            DeliveryMode::Content
        } else {
            DeliveryMode::MetadataOnly
        };
        if carries_text {
            rename.kind = change.kind;
        }
        rename.observed_ms = now_ms;
        rename.metadata = change.metadata;
        rename.content_hash = change.content_hash;
        rename.note_payload = change.text.filter(|_| carries_text);
        rename.from_mount_read = change.from_mount_read;
        rename.backfill |= backfill;
        rename.tries = u32::from(was_tried);
        return;
    }
    if !carries_text {
        return;
    }
    folder.pending.push(PendingEvent {
        id: event_id_for(&folder.id, &rel_path, verb, event_ms),
        rel_path,
        previous_path: None,
        verb,
        already_there,
        kind: change.kind,
        delivery: DeliveryMode::Content,
        event_ms,
        observed_ms: now_ms,
        offset_s: stamp.offset_s,
        window,
        window_end_ms: stamp.window_end_ms(),
        metadata: change.metadata,
        content_hash: change.content_hash,
        note_payload: change.text,
        note_is_diff: false,
        is_revision: false,
        backfill,
        retry_at_ms: None,
        tries: u32::from(was_tried),
        staged_file: None,
        from_mount_read: change.from_mount_read,
    });
}

/// Whether a change is a note's, or holds text that was queued as one. That keeps its
/// turn whatever kind it turns out to be.
fn has_turn(ev: &PendingEvent) -> bool {
    ev.kind == FileKind::Note || ev.note_payload.is_some()
}

fn is_ordered(ev: &PendingEvent) -> bool {
    has_turn(ev) || matches!(ev.verb, ActivityVerb::Removed | ActivityVerb::Renamed)
}

/// A document's content replaces the note that had its name, so it goes after any
/// note text still waiting there.
fn follows_a_note(ev: &PendingEvent) -> bool {
    is_text(ev.kind) && !is_ordered(ev) && ev.delivery == DeliveryMode::Content
}

fn is_text(kind: FileKind) -> bool {
    matches!(
        kind,
        FileKind::Note | FileKind::Document | FileKind::Transcript
    )
}

/// Keep when the journal saw a name a note can have left, until something is there
/// again.
fn remember_left_name(
    left_names: &mut BTreeMap<String, i64>,
    ev: &PendingEvent,
    note_extensions: &BTreeSet<String>,
) {
    let left = match ev.verb {
        ActivityVerb::Removed => Some(&ev.rel_path),
        _ => {
            left_names.remove(&ev.rel_path);
            ev.previous_path.as_ref()
        }
    };
    let can_be_note = |path: &&String| {
        extension_lower(Path::new(path)).is_some_and(|ext| note_extensions.contains(&ext))
    };
    if let Some(path) = left.filter(can_be_note) {
        left_names.insert(path.clone(), ev.event_ms);
        if left_names.len() > LEFT_NAMES_KEPT
            && let Some(oldest) = left_names.iter().min_by_key(|(_, ms)| **ms)
        {
            let oldest = oldest.0.clone();
            left_names.remove(&oldest);
        }
    }
}

/// The paths a change names: the file's own, and the one it was renamed from.
fn note_paths(ev: &PendingEvent) -> impl Iterator<Item = &str> {
    std::iter::once(ev.rel_path.as_str()).chain(ev.previous_path.as_deref())
}

/// A folder's changes that can go now, oldest first. The journal ignores a note
/// change older than the one it holds, so a change waits until the one before it
/// on each of its paths can go in the same upload. A removal has no such check, and
/// takes away whatever note is there, so any file's has its place too, and so does
/// the rename that says which name to remove.
fn ready_changes(pending: &[PendingEvent], now_ms: i64, holds_photos: bool) -> Vec<&PendingEvent> {
    let mut changes: Vec<&PendingEvent> = pending.iter().collect();
    changes.sort_by(|a, b| {
        a.event_ms
            .cmp(&b.event_ms)
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });
    // The window the latest change on each path goes in, or `None` while it waits.
    let mut latest: HashMap<&str, Option<&Window>> = HashMap::new();
    let last_text: HashMap<&str, i64> = changes
        .iter()
        .filter(|ev| ev.note_payload.is_some())
        .map(|ev| (ev.rel_path.as_str(), ev.event_ms))
        .collect();
    changes.retain(|ev| {
        let is_held =
            holds_photos && ev.kind == FileKind::Photo && ev.delivery == DeliveryMode::Content;
        let is_due =
            !is_held && ev.window_end_ms <= now_ms && ev.retry_at_ms.is_none_or(|at| at <= now_ms);
        if follows_a_note(ev)
            && let Some(last_ms) = last_text.get(ev.rel_path.as_str())
        {
            return is_due
                && *last_ms <= ev.event_ms
                && latest.get(ev.rel_path.as_str()) == Some(&Some(&ev.window));
        }
        if !is_ordered(ev) {
            return is_due;
        }
        let is_ready = is_due
            && note_paths(ev).all(|path| {
                latest
                    .get(path)
                    .is_none_or(|before| *before == Some(&ev.window))
            });
        for path in note_paths(ev) {
            latest.insert(path, is_ready.then_some(&ev.window));
        }
        is_ready
    });
    changes
}

/// The ready changes of one window. One bad file holds its whole window, so once
/// notes there have used up their retry steps and newer changes wait behind them,
/// they go one at a time, oldest first.
fn window_changes(
    pending: &[PendingEvent],
    window: &Window,
    now_ms: i64,
    holds_photos: bool,
) -> Vec<PendingEvent> {
    let mut ready = ready_changes(pending, now_ms, holds_photos);
    ready.retain(|ev| ev.window == *window);
    let is_stuck = |ev: &PendingEvent| is_ordered(ev) && ev.tries as usize >= RETRY_MS.len();
    if ready.iter().any(|ev| is_stuck(ev)) {
        let mut newest: HashMap<&str, i64> = HashMap::new();
        for ev in pending
            .iter()
            .filter(|ev| is_ordered(ev) || follows_a_note(ev))
        {
            for path in note_paths(ev) {
                let end = newest.entry(path).or_insert(ev.window_end_ms);
                *end = ev.window_end_ms.max(*end);
            }
        }
        let holds_newer = ready
            .iter()
            .any(|ev| is_stuck(ev) && note_paths(ev).any(|path| newest[path] > ev.window_end_ms));
        let mut older: BTreeSet<&str> = BTreeSet::new();
        let first = ready.iter().copied().find(|ev| {
            if !is_ordered(ev) {
                return false;
            }
            let is_first = note_paths(ev).all(|path| !older.contains(path));
            older.extend(note_paths(ev));
            is_first && is_stuck(ev)
        });
        if let Some(ev) = first.filter(|_| holds_newer) {
            return vec![ev.clone()];
        }
    }
    ready.into_iter().cloned().collect()
}

fn event_id_for(folder_id: &str, rel_path: &str, verb: ActivityVerb, event_ms: i64) -> String {
    let raw = format!("{folder_id}:{rel_path}:{}:{event_ms}", verb.as_str());
    sha256_hex(raw.as_bytes())
}

/// Recursively walk `root`, honoring placeholder skips, partial download skips,
/// junk/hidden skips, mountpoint identity, cooperative cancellation, and symlink
/// confinement. Never reads file contents or xattrs from non-local mounts.
/// Only `complete == true` permits deletion reconciliation.
pub(crate) fn walk_folder_system(
    root: &Path,
    recents: &Recents,
    cancel: &AtomicBool,
) -> Result<WalkOutcome, ListingError> {
    walk_folder_system_with_cache(root, recents, cancel, &HashMap::new())
}

/// FAT and exFAT, which number their files afresh each time they are mounted.
const RENUMBERING_FS: [u32; 2] = [0x4d44, 0x2011_bab0];

fn lasting_id(meta: &fs::Metadata) -> Option<(u64, u64)> {
    let born = meta.created().ok()?;
    let since = born.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((meta.ino(), u64::try_from(since.as_nanos()).ok()?))
}

/// The folder at the top of a drive that only the system can read, and nothing of the
/// owner's is in.
fn is_lost_and_found(rel_path: &str) -> bool {
    rel_path.rsplit('/').next() == Some("lost+found")
}

pub(crate) fn walk_folder_system_with_cache(
    root: &Path,
    recents: &Recents,
    cancel: &AtomicBool,
    png_cache: &HashMap<PngStamp, bool>,
) -> Result<WalkOutcome, ListingError> {
    walk_folder_system_with_options(root, recents, cancel, png_cache, false)
}

pub(crate) fn walk_folder_system_with_options(
    root: &Path,
    recents: &Recents,
    cancel: &AtomicBool,
    png_cache: &HashMap<PngStamp, bool>,
    include_software_packages: bool,
) -> Result<WalkOutcome, ListingError> {
    struct DirWork {
        prefix: String,
        name: String,
        sibling_dirs: Arc<Vec<String>>,
        sibling_files: Arc<Vec<String>>,
    }

    struct PendingSubdir {
        rel_path: String,
        name: String,
        dev_ino: (u64, u64),
        is_submount: bool,
        resident: bool,
    }

    struct RawFileEntry {
        resident: bool,
        rel_path: String,
        inode: Option<(u64, u64)>,
        lasting_id: Option<(u64, u64)>,
        size_bytes: u64,
        mtime_ns: i128,
        exact_mtime_ns: i128,
        base_meta: PlatformMetadata,
        stamp: PngStamp,
    }

    if cancel.load(Ordering::Relaxed) {
        return Err(ListingError::Incomplete(io::Error::new(
            io::ErrorKind::TimedOut,
            "folder walk cancelled",
        )));
    }
    let root_object = local::object(root, Path::new(".")).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            ListingError::Missing
        } else {
            ListingError::Incomplete(err)
        }
    })?;
    let root_meta = root_object.metadata().map_err(ListingError::Incomplete)?;
    let root_fs_type = local::fs_type(&root_object);
    let root_resident = local::content_available(&root_object);
    let root_is_mountpoint = local::is_mountpoint(root, &root_object);
    let mut out = WalkOutcome {
        limited_mount: !root_resident,
        root_is_mountpoint,
        root_fs_type,
        root_resident,
        seen_dirs: BTreeSet::new(),
        mounted_subdirs: BTreeSet::new(),
        unreachable_prefixes: BTreeSet::new(),
        excluded_packages: Vec::new(),
        silent_excluded_packages: Vec::new(),
        retire_prefixes: Vec::new(),
        files: Vec::new(),
        unreadable: 0,
        deferred_partials: 0,
        complete: true,
        png_marks_probed: Vec::new(),
        png_marks_cached: Vec::new(),
        #[cfg(test)]
        png_mark_disk_probes: 0,
        #[cfg(test)]
        xattr_probes: 0,
    };

    // Stage 1: Metadata-only traversal + Phase A pruning (zero file content reads,
    // zero xattr reads, zero PNG probes).
    let mut stack = vec![DirWork {
        prefix: String::new(),
        name: String::new(),
        sibling_dirs: Arc::new(Vec::new()),
        sibling_files: Arc::new(Vec::new()),
    }];
    let mut visited_dirs = BTreeSet::from([(root_meta.dev(), root_meta.ino())]);
    let mut keeps_numbers: HashMap<u64, bool> = HashMap::new();
    let mut phase_a_shown: Vec<String> = Vec::new();
    let mut phase_a_silent: Vec<String> = Vec::new();
    let mut raw_files: Vec<RawFileEntry> = Vec::new();
    let mut empty_dirs: Vec<String> = Vec::new();
    let mut non_resident_submounts: Vec<String> = Vec::new();
    let mut deferred_partial_dirs: Vec<(String, usize)> = Vec::new();
    let mut broken_symlink_dirs: Vec<(String, u64)> = Vec::new();

    while let Some(work) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err(ListingError::Incomplete(io::Error::new(
                io::ErrorKind::TimedOut,
                "folder walk cancelled",
            )));
        }
        let is_root = work.prefix.is_empty();
        let relative = if is_root { "." } else { &work.prefix };
        let directory = match local::object(root, Path::new(relative)) {
            Ok(dir) => dir,
            Err(err) if is_root => return Err(ListingError::Incomplete(err)),
            Err(_) if is_lost_and_found(&work.prefix) => continue,
            Err(_) => {
                out.unreadable += 1;
                out.complete = false;
                out.unreachable_prefixes.insert(work.prefix);
                continue;
            }
        };
        let dir_meta = match directory.metadata() {
            Ok(meta) => meta,
            Err(err) if is_root => return Err(ListingError::Incomplete(err)),
            Err(_) if is_lost_and_found(&work.prefix) => continue,
            Err(_) => {
                out.unreadable += 1;
                out.complete = false;
                out.unreachable_prefixes.insert(work.prefix);
                continue;
            }
        };
        let dir_dev = dir_meta.dev();

        let mut dir_had_entry_error = false;
        let mut entry_errors: u64 = 0;
        let mut dir_broken_symlinks: u64 = 0;
        let mut child_dirs: Vec<String> = Vec::new();
        let mut child_files: Vec<String> = Vec::new();
        let mut pending_subdirs: Vec<PendingSubdir> = Vec::new();
        let mut pending_files: Vec<RawFileEntry> = Vec::new();
        let mut dir_deferred_partials: usize = 0;

        let result = visit_directory(&local::fd_path(&directory), |entry| {
            if cancel.load(Ordering::Relaxed) {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "folder walk cancelled",
                ));
            }
            let name_os = entry.file_name();
            let Some(name) = name_os.to_str() else {
                return Ok(());
            };
            if is_junk_entry(name) {
                return Ok(());
            }
            if is_partial_download(name) {
                dir_deferred_partials += 1;
                return Ok(());
            }
            let rel_path = if is_root {
                name.to_owned()
            } else {
                format!("{}/{name}", work.prefix)
            };
            if rel_path.len() > 1024
                || rel_path.contains('\\')
                || rel_path.chars().any(char::is_control)
            {
                return Ok(());
            }
            let object = match local::object(root, Path::new(&rel_path)) {
                Ok(object) => object,
                Err(err) if err.raw_os_error() == Some(rustix::io::Errno::XDEV.raw_os_error()) => {
                    return Ok(());
                }
                Err(err) => {
                    let broken_symlink = (err.kind() == io::ErrorKind::NotFound
                        || err.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error()))
                        && entry.file_type().is_ok_and(|t| t.is_symlink());
                    if broken_symlink {
                        // A broken or cyclic symlink has no target content, must
                        // not blind valid sibling files or subdirs, and is only
                        // counted if its enclosing directory survives exclusion.
                        dir_broken_symlinks += 1;
                    } else if is_root || include_software_packages {
                        entry_errors += 1;
                        out.unreachable_prefixes.insert(rel_path);
                    } else {
                        dir_had_entry_error = true;
                    }
                    return Ok(());
                }
            };
            let Ok(meta) = object.metadata() else {
                if is_root || include_software_packages {
                    entry_errors += 1;
                    out.unreachable_prefixes.insert(rel_path);
                } else {
                    dir_had_entry_error = true;
                }
                return Ok(());
            };
            if is_placeholder(&meta) {
                return Ok(());
            }
            if meta.is_dir() {
                if is_photo_library_package_dir(name) {
                    return Ok(());
                }
                child_dirs.push(name.to_owned());
                let submount = local::is_submount(&directory, dir_dev, &object, meta.dev());
                let sub_resident = if submount {
                    local::content_available(&object)
                } else {
                    true
                };
                pending_subdirs.push(PendingSubdir {
                    rel_path,
                    name: name.to_owned(),
                    dev_ino: (meta.dev(), meta.ino()),
                    is_submount: submount,
                    resident: sub_resident,
                });
                return Ok(());
            }
            if !meta.is_file() {
                return Ok(());
            }
            child_files.push(name.to_owned());
            let resident = local::content_available(&object);
            let logical = root.join(&rel_path);
            let base_meta = collect_metadata_without_xattrs(&logical, &meta);
            let mtime_ns = meta
                .modified()
                .ok()
                .map(|t| i128::from(system_time_ms(t)) * 1_000_000)
                .unwrap_or(0);
            let stamp = proof::file_stamp(&meta);
            let exact_mtime_ns = stamp.3;
            let keeps = *keeps_numbers.entry(meta.dev()).or_insert_with(|| {
                local::fs_type(&object).is_some_and(|kind| !RENUMBERING_FS.contains(&kind))
            });
            pending_files.push(RawFileEntry {
                resident,
                rel_path,
                inode: Some((meta.dev(), meta.ino())),
                lasting_id: lasting_id(&meta).filter(|_| keeps),
                size_bytes: meta.len(),
                mtime_ns,
                exact_mtime_ns,
                base_meta,
                stamp,
            });
            Ok(())
        });

        match result {
            Ok(()) => {}
            Err(ListingError::Missing) if is_root => {
                return Err(ListingError::Missing);
            }
            Err(ListingError::Incomplete(err)) if is_root || cancel.load(Ordering::Relaxed) => {
                return Err(ListingError::Incomplete(err));
            }
            Err(_) if is_lost_and_found(&work.prefix) => continue,
            Err(_) => {
                out.unreadable += 1;
                out.complete = false;
                out.unreachable_prefixes.insert(work.prefix);
                continue;
            }
        }

        if entry_errors > 0 {
            out.unreadable += entry_errors;
            out.complete = false;
        }
        // Complete-directory-only guard (when filtering software packages):
        // never classify a partial listing on non-symlink open/stat errors.
        if !is_root && !include_software_packages && dir_had_entry_error {
            out.unreadable += 1;
            out.complete = false;
            out.unreachable_prefixes.insert(work.prefix);
            continue;
        }

        if !is_root && !include_software_packages {
            let c_dirs: Vec<&str> = child_dirs.iter().map(String::as_str).collect();
            let c_files: Vec<&str> = child_files.iter().map(String::as_str).collect();
            let s_dirs: Vec<&str> = work.sibling_dirs.iter().map(String::as_str).collect();
            let s_files: Vec<&str> = work.sibling_files.iter().map(String::as_str).collect();
            match classify_immediate_dir(&work.name, &c_dirs, &c_files, &s_dirs, &s_files) {
                ImmediateDirClass::SilentCache | ImmediateDirClass::ExcludeEmptyPackage => {
                    phase_a_silent.push(work.prefix);
                    continue;
                }
                ImmediateDirClass::ExcludePackage => {
                    phase_a_shown.push(work.prefix);
                    continue;
                }
                ImmediateDirClass::Keep => {}
            }
        }

        if dir_deferred_partials > 0 {
            deferred_partial_dirs.push((work.prefix.clone(), dir_deferred_partials));
        }
        if dir_broken_symlinks > 0 {
            broken_symlink_dirs.push((work.prefix.clone(), dir_broken_symlinks));
        }
        if !is_root && child_dirs.is_empty() && child_files.is_empty() {
            empty_dirs.push(format!("{}/", work.prefix));
        }
        raw_files.extend(pending_files);
        let next_sib_dirs = Arc::new(child_dirs);
        let next_sib_files = Arc::new(child_files);
        for sub in pending_subdirs {
            out.seen_dirs.insert(sub.rel_path.clone());
            if sub.is_submount {
                out.mounted_subdirs.insert(sub.rel_path.clone());
                if !sub.resident {
                    non_resident_submounts.push(sub.rel_path.clone());
                }
            }
            if !include_software_packages && is_silent_cache_dir_name(&sub.name) {
                phase_a_silent.push(sub.rel_path);
                continue;
            }
            if visited_dirs.insert(sub.dev_ino) {
                stack.push(DirWork {
                    prefix: sub.rel_path,
                    name: sub.name,
                    sibling_dirs: Arc::clone(&next_sib_dirs),
                    sibling_files: Arc::clone(&next_sib_files),
                });
            }
        }
    }

    // Stage 2: Phase B tree detection & filtering BEFORE any file-content,
    // xattr, or PNG mark probe.
    if !include_software_packages {
        let hits = detect_tree_packages(
            raw_files
                .iter()
                .map(|f| f.rel_path.as_str())
                .chain(empty_dirs.iter().map(String::as_str)),
        );
        let mut shown = phase_a_shown;
        let mut silent = phase_a_silent;
        for hit in hits {
            // Never classify or retire an unreachable directory or any ancestor
            // of one from a partial tree listing.
            if prefix_overlaps_blocked(&hit.rel_path, &out.unreachable_prefixes) {
                continue;
            }
            if hit.silent || hit.empty {
                silent.push(hit.rel_path);
            } else {
                shown.push(hit.rel_path);
            }
        }
        out.excluded_packages = merge_package_prefixes(shown);
        silent.retain(|p| !path_under_prefixes(p, &out.excluded_packages));
        out.silent_excluded_packages = merge_package_prefixes(silent);
        let mut retire = out.excluded_packages.clone();
        retire.extend(out.silent_excluded_packages.iter().cloned());
        out.retire_prefixes = merge_package_prefixes(retire);

        if !out.retire_prefixes.is_empty() {
            raw_files.retain(|f| !path_under_prefixes(&f.rel_path, &out.retire_prefixes));
            out.seen_dirs
                .retain(|d| !path_under_prefixes(d, &out.retire_prefixes));
            out.mounted_subdirs
                .retain(|d| !path_under_prefixes(d, &out.retire_prefixes));
            non_resident_submounts.retain(|d| !path_under_prefixes(d, &out.retire_prefixes));
            deferred_partial_dirs
                .retain(|(d, _)| d.is_empty() || !path_under_prefixes(d, &out.retire_prefixes));
            broken_symlink_dirs
                .retain(|(d, _)| d.is_empty() || !path_under_prefixes(d, &out.retire_prefixes));
        }
    }

    // Stage 3: Post-filter xattr & PNG mark probes ONLY on surviving files.
    out.limited_mount |= !non_resident_submounts.is_empty();
    out.deferred_partials = deferred_partial_dirs.into_iter().map(|(_, n)| n).sum();
    let broken_symlinks: u64 = broken_symlink_dirs.into_iter().map(|(_, n)| n).sum();
    if broken_symlinks > 0 {
        out.unreadable += broken_symlinks;
        out.complete = false;
    }
    out.files.reserve(raw_files.len());
    for raw in raw_files {
        if cancel.load(Ordering::Relaxed) {
            return Err(ListingError::Incomplete(io::Error::new(
                io::ErrorKind::TimedOut,
                "folder walk cancelled",
            )));
        }
        out.limited_mount |= !raw.resident;
        let logical = root.join(&raw.rel_path);
        let mut platform_meta = raw.base_meta;
        let mut is_screenshot = recents.saved_ms(&logical).is_some();
        if raw.resident
            && let Ok(object) = local::object(root, Path::new(&raw.rel_path))
        {
            let physical = local::fd_path(&object);
            #[cfg(test)]
            {
                out.xattr_probes += 1;
            }
            platform_meta.origin_url = read_xdg_origin_url(&physical);
            platform_meta.referrer_url = read_xdg_referrer_url(&physical);
            platform_meta.origin_domain =
                platform_meta.origin_url.as_deref().and_then(origin_domain);
            if !is_screenshot && platform_meta.extension.as_deref() == Some("png") {
                if let Some(&cached) = png_cache.get(&raw.stamp) {
                    out.png_marks_cached.push((raw.stamp, cached));
                    is_screenshot = cached;
                } else {
                    #[cfg(test)]
                    {
                        out.png_mark_disk_probes += 1;
                    }
                    is_screenshot = match proof::file_has_gnome_mark(&physical) {
                        Ok(marked) => {
                            out.png_marks_probed.push((raw.stamp, marked));
                            marked
                        }
                        Err(_) => false,
                    };
                }
            }
        }
        out.files.push(WalkedFile {
            resident: raw.resident,
            rel_path: raw.rel_path,
            inode: raw.inode,
            lasting_id: raw.lasting_id,
            size_bytes: raw.size_bytes,
            mtime_ns: raw.mtime_ns,
            exact_mtime_ns: raw.exact_mtime_ns,
            metadata: platform_meta,
            is_screenshot,
        });
    }
    Ok(out)
}

#[cfg(test)]
#[cfg(feature = "full-tests")]
mod delivery_answers;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    #[test]
    fn arrival_dates_survive_empty_scans_skips_and_upgrade() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Files");
        fs::create_dir_all(&root).unwrap();
        let state = tmp.path().join("state");
        let start = 1_795_689_610_000_i64;
        let old = start - 86_400_000 * 100;
        let clock = TestClock::new(start, 0);
        let open = || Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        let put = |name: &str, ms: i64| {
            let path = root.join(name);
            fs::write(&path, b"example").unwrap();
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms as u64))
                .unwrap();
        };
        let mut engine = open();
        let id = engine.begin_setup(&root, None).unwrap();
        engine.preview_folder(&id, Span::All).unwrap();
        assert_eq!(engine.folders()[0].inventory, Default::default());
        engine.confirm_folder(&id, Span::All).unwrap();
        let mut engine = open();
        put("copy.bin", old);
        put("late.bin", start + 60_000);
        clock.advance_ms(172_800_000);
        engine.scan_all();
        clock.advance_ms(310_000);
        let mut engine = open();
        let mut sent = 0;
        while let Some(d) = engine.next_delivery(false) {
            let stage = tempfile::tempdir().unwrap();
            let parts = crate::upload::stage_folder_segment(&d, stage.path())
                .unwrap()
                .files;
            let bytes = fs::read(&parts[0]).unwrap();
            let line: serde_json::Value = serde_json::from_slice(bytes.as_slice()).unwrap();
            let ev = &d.events[0];
            assert_eq!(line["already_there"], false);
            assert_eq!(
                ev.event_ms,
                if ev.rel_path == "copy.bin" {
                    start + 172_800_000
                } else {
                    start + 60_000
                }
            );
            assert_eq!(d.window, clock.stamp_at(ev.event_ms).window());
            assert_eq!(line["at"], clock.stamp_at(ev.event_ms).rfc3339());
            assert_eq!(
                line["modified_at"],
                clock.stamp_at(ev.metadata.modified_ms).rfc3339()
            );
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
            sent += 1;
        }
        assert_eq!(sent, 2);
        let file = state.join("ledger.json");
        fs::remove_file(root.join("copy.bin")).unwrap();
        fs::remove_file(root.join("late.bin")).unwrap();
        let ledger = serde_json::json!({"v":1,"folders":[{
            "id":id, "name":"Files", "label":"Files", "path":root, "mode":"on",
            "folder_seen":true, "returning":true, "last_checked_ms":start
        }]});
        fs::write(&file, serde_json::to_vec(&ledger).unwrap()).unwrap();
        put("unknown.bin", old);
        let mut engine = open();
        engine.scan_all();
        let ev = &engine.folders()[0].pending[0];
        assert_eq!((ev.already_there, ev.event_ms), (None, old));
        let kinds = FolderKinds {
            other: false,
            ..Default::default()
        };
        engine.set_kinds(&id, kinds);
        let fresh = clock.now_ms();
        put("skipped.bin", fresh);
        put("active.md", fresh);
        engine.scan_all();
        clock.advance_ms(310_000);
        let mut engine = open();
        engine.scan_all();
        let mut engine = open();
        engine.set_kinds(&id, FolderKinds::default());
        put("new.bin", old);
        clock.advance_ms(10_000);
        engine.scan_all();
        for (name, expected) in [
            ("skipped.bin", (Some(true), fresh)),
            ("active.md", (Some(false), fresh)),
            ("new.bin", (Some(false), clock.now_ms())),
        ] {
            let ev = engine.folders()[0]
                .pending
                .iter()
                .find(|e| e.rel_path == name)
                .unwrap();
            assert_eq!((ev.already_there, ev.event_ms), expected);
        }

        // A change in the next window must not replace the arrival.
        clock.advance_ms(310_000);
        let edit = clock.now_ms();
        put("new.bin", edit);
        clock.advance_ms(10_000);
        engine.scan_all();
        let events: Vec<_> = engine.folders()[0]
            .pending
            .iter()
            .filter(|e| e.rel_path == "new.bin")
            .collect();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].verb, ActivityVerb::Added);
        assert_eq!(events[1].verb, ActivityVerb::Edited);
        assert_eq!(events[1].event_ms, edit);
    }

    #[test]
    fn extending_history_distinguishes_an_exclusion_from_a_new_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Work");
        fs::create_dir_all(&root).unwrap();
        let state = tmp.path().join("state");
        let start = 1_795_689_610_000;
        let clock = TestClock::new(start, 0);
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        for (name, span) in [("before.bin", Span::Today), ("copy.bin", Span::All)] {
            let path = root.join(name);
            fs::write(&path, b"data").unwrap();
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_500_000_000))
                .unwrap();
            clock.advance_ms(310_000);
            engine.confirm_folder(&id, span).unwrap();
        }
        let events = &engine.folders()[0].pending;
        assert_eq!(events.len(), 2);
        for ev in events {
            let before = ev.rel_path == "before.bin";
            assert_eq!(ev.already_there, Some(before));
            assert_eq!(
                ev.event_ms,
                if before {
                    1_500_000_000_000
                } else {
                    clock.now_ms()
                }
            );
        }
    }

    #[test]
    fn large_documents_in_one_window_drain_in_separate_requests() {
        let mut f = NoteFolder::new("first");
        for path in ["one.pdf", "two.pdf"] {
            f.save(path, "%PDF-1.7");
        }
        for ev in &mut f.engine.ledger.folders[0].pending {
            ev.metadata.size_bytes = super::super::types::MAX_CONTENT_BYTES;
        }
        f.clock.advance_ms(310_000);
        for left in [1, 0] {
            let batch = f.engine.next_delivery(false).unwrap();
            assert_eq!(batch.content_files.len(), 1);
            f.engine.record_outcome(&batch, DeliveryOutcome::Delivered);
            assert_eq!(f.engine.folders()[0].pending.len(), left);
        }
    }

    #[test]
    fn only_ordinary_table_is_estimated_and_staged_with_transcripts_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("selected");
        fs::create_dir(&root).unwrap();
        let table = b"id\tname\n0\tHi".as_slice();
        for (name, bytes) in [
            ("table.tsv", table),
            ("valid.tsv", b" start\tend\ttext \n0\t1\tHi"),
            ("damaged.tsv", b" start\tend\ttext \nx\t1\tHi"),
            ("unfinished.tsv.part", table),
        ] {
            fs::write(root.join(name), bytes).unwrap();
            set_mtime_ms(&root.join(name), 1_795_689_290_000);
        }
        let clock = TestClock::new(1_795_689_600_000, 0);
        let mut engine = Engine::open(dir.path().join("state"), dir.path().to_owned(), clock);
        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("tsv".into());
        rules.document_extensions.insert("tsv".into());
        engine.set_supported_list(rules);
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                transcripts: false,
                other: false,
                ..FolderKinds::default()
            },
        );
        let (summary, items) = engine.preview_folder_with_items(&id, Span::All).unwrap();
        assert_eq!(summary.content_items, 1);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, "table.tsv");
        assert!(items[0].has_content);
        assert_eq!(items[0].kind_hint.as_deref(), Some("documents"));
        assert_eq!(
            items[0].content_hash,
            Some(solstone_folder_sync::files::sha256_hex(table))
        );
        assert!(engine.next_delivery(false).is_none());

        engine.confirm_folder(&id, Span::All).unwrap();
        engine.scan_all();
        let delivery = engine.next_delivery(false).unwrap();
        assert_eq!(delivery.events.len(), 1);
        assert_eq!(delivery.content_files.len(), 1);
        assert_eq!(delivery.content_files[0].rel_path, "table.tsv");
        let stage = tempfile::tempdir().unwrap();
        let parts = crate::upload::stage_folder_segment(&delivery, stage.path())
            .unwrap()
            .files;
        assert_eq!(parts.len(), 2);
        assert_eq!(fs::read(&parts[1]).unwrap(), table);
        engine.record_outcome(&delivery, DeliveryOutcome::Delivered);
        engine.scan_all();
        assert!(engine.next_delivery(false).is_none());
    }

    #[test]
    fn supported_refresh_rechecks_waiting_office_and_chat_files() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("Docs");
        fs::create_dir(&dir).unwrap();
        let now = 1_795_689_600_000;
        fs::write(dir.join("presentation.pptx"), b"content").unwrap();
        set_mtime_ms(&dir.join("presentation.pptx"), now - 310_000);
        fs::write(dir.join("chat.txt"), b"user: hello\nassistant: hi").unwrap();
        set_mtime_ms(&dir.join("chat.txt"), now - 310_000);
        let mut engine = Engine::open(
            temp.path().join("state"),
            temp.path().to_owned(),
            TestClock::new(now, 0),
        );
        let id = engine.begin_setup(&dir, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();
        assert_eq!(
            engine.next_delivery(false).unwrap().content_files[0].kind,
            FileKind::Note
        );
        let mut rules = SupportedList::default();
        rules.document_extensions.insert("pptx".into());
        rules.transcript_extensions.insert("txt".into());
        engine.set_supported_list(rules);
        let content = engine.next_delivery(false).unwrap().content_files;
        assert_eq!(content.len(), 2);
        assert!(content.iter().any(|file| file.kind == FileKind::Transcript));
        assert!(content.iter().any(|file| file.kind == FileKind::Document));
    }

    #[test]
    fn structured_export_limit_is_independent_of_note_size() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("json".into());
        let padding = " ".repeat(5 * 1024 * 1024);
        let positive = format!(
            r#"{{"text":"hello","language":"en","segments":[{padding}{{"start":0,"end":1,"text":"hello"}}]}}"#
        );
        let ordinary = format!(r#"{{"values":[{padding}1]}}"#);
        for (name, body, expected) in [
            ("positive.json", positive, FileKind::Transcript),
            ("ordinary.json", ordinary, FileKind::Other),
        ] {
            fs::write(root.join(name), &body).unwrap();
            let size = body.len() as u64;
            let bytes = read_classification(root, name, Some("json"), size, &rules).unwrap();
            assert_eq!(
                classify_file(
                    Some("json"),
                    size,
                    false,
                    Some(&bytes),
                    FolderKinds::default(),
                    &rules
                )
                .0,
                expected
            );
            assert!(read_classification(root, name, Some("txt"), size, &rules).is_none());
            assert!(
                read_classification(root, name, Some("json"), 32 * 1024 * 1024 + 1, &rules)
                    .is_none()
            );
        }
    }

    #[test]
    fn preview_cutoff_clamps_months_and_leap_years() {
        let ms = |s: &str| s.parse::<jiff::Timestamp>().unwrap().as_millisecond();
        let clock = TestClock::new(0, 0);
        for (span, now, start) in [
            (
                Span::Last6Months,
                "2024-08-31T18:00:00Z",
                "2024-02-29T00:00:00Z",
            ),
            (
                Span::LastYear,
                "2024-02-29T18:00:00Z",
                "2023-02-28T00:00:00Z",
            ),
            (
                Span::Last30Days,
                "2024-03-01T18:00:00Z",
                "2024-01-31T00:00:00Z",
            ),
        ] {
            assert_eq!(span_start_ms(span, ms(now), clock.as_ref()), ms(start));
        }
    }

    #[test]
    fn today_starts_at_local_midnight_on_both_clock_changes() {
        struct Denver;
        impl Clock for Denver {
            fn now_ms(&self) -> i64 {
                unreachable!()
            }
            fn offset_s_at(&self, ms: i64) -> i32 {
                let zone = jiff::tz::TimeZone::get("America/Denver").unwrap();
                zone.to_offset(jiff::Timestamp::from_millisecond(ms).unwrap())
                    .seconds()
            }
        }
        for (now, expected) in [
            ("2026-03-08T19:00:00Z", "2026-03-08T07:00:00Z"),
            ("2026-11-01T19:00:00Z", "2026-11-01T06:00:00Z"),
        ] {
            let ms = |s: &str| s.parse::<jiff::Timestamp>().unwrap().as_millisecond();
            assert_eq!(span_start_ms(Span::Today, ms(now), &Denver), ms(expected));
        }
    }

    pub(super) struct TestClock {
        ms: AtomicI64,
        offset_s: i32,
    }

    impl TestClock {
        pub(super) fn new(ms: i64, offset_s: i32) -> Arc<Self> {
            Arc::new(Self {
                ms: AtomicI64::new(ms),
                offset_s,
            })
        }

        pub(super) fn advance_ms(&self, delta: i64) {
            self.ms.fetch_add(delta, Ordering::SeqCst);
        }
    }

    impl Clock for TestClock {
        fn now_ms(&self) -> i64 {
            self.ms.load(Ordering::SeqCst)
        }
        fn offset_s_at(&self, _ms: i64) -> i32 {
            self.offset_s
        }
    }

    pub(super) fn set_mtime_ms(path: &Path, ms: i64) {
        let secs = ms.div_euclid(1000);
        let nanos = (ms.rem_euclid(1000) * 1_000_000) as u32;
        let ts = rustix::fs::Timestamps {
            last_access: rustix::fs::Timespec {
                tv_sec: secs,
                tv_nsec: nanos as _,
            },
            last_modification: rustix::fs::Timespec {
                tv_sec: secs,
                tv_nsec: nanos as _,
            },
        };
        let file = fs::File::open(path).unwrap();
        rustix::fs::futimens(&file, &ts).unwrap();
    }

    #[test]
    fn five_minute_windows_group_multiple_files_and_preview_sends_nothing_before_confirm() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let folder = tmp.path().join("Downloads");
        fs::create_dir_all(&folder).unwrap();

        // 2026-11-27T10:42:00Z and 10:43:00Z sit in the same 10:40:00_300 window.
        let t_base: i64 = 1_795_689_600_000; // 2026-11-27T10:40:00Z
        let clock = TestClock::new(t_base + 360_000, 0); // 10:46:00Z (window closed)

        let todo = folder.join("todo.md");
        let pdf = folder.join("contract.pdf");
        let exe = folder.join("installer.exe");
        let part = folder.join("unfinished.iso.crdownload");
        let dot = folder.join(".hidden");
        fs::write(&todo, "# todo\n- check dates\n").unwrap();
        fs::write(&pdf, b"%PDF-1.4 sample").unwrap();
        fs::write(&exe, b"binary payload").unwrap();
        fs::write(&part, b"partial").unwrap();
        fs::write(&dot, b"hidden").unwrap();
        for (p, offset) in [(&todo, 120_000), (&pdf, 180_000), (&exe, 240_000)] {
            set_mtime_ms(p, t_base + offset);
        }

        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        let preview = engine.preview_folder(&id, Span::Last30Days).unwrap();
        assert_eq!(preview.total_items, 3);
        assert_eq!(preview.notes, 1);
        assert_eq!(preview.documents, 1);
        assert_eq!(preview.other, 1);
        assert_eq!(preview.content_items, 2);
        assert_eq!(preview.metadata_only_items, 1);
        // Nothing queued before confirm.
        assert!(engine.next_delivery(false).is_none());

        engine.confirm_folder(&id, Span::Last30Days).unwrap();
        let delivery = engine.next_delivery(false).unwrap();
        assert_eq!(delivery.events.len(), 3);
        assert_eq!(delivery.content_files.len(), 2);
        assert_eq!(delivery.window.segment, "104000_300");
    }

    #[test]
    fn note_edit_tracking_coalesces_net_diff_and_document_waits_one_hour_for_revision() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let folder = tmp.path().join("Work");
        fs::create_dir_all(&folder).unwrap();

        let t0: i64 = 1_795_689_600_000; // 10:40:00Z
        let clock = TestClock::new(t0 + 60_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();

        let note = folder.join("todo.md");
        let doc = folder.join("proposal.pdf");
        fs::write(&note, "line 1\nline 2\n").unwrap();
        fs::write(&doc, b"%PDF-1.4 v1").unwrap();
        set_mtime_ms(&note, t0 + 10_000);
        set_mtime_ms(&doc, t0 + 20_000);

        engine.scan_all();
        // Window still open at 10:41:00Z -> not delivered yet.
        assert!(engine.next_delivery(false).is_none());

        // Close window (10:45:05Z) and deliver first sight.
        clock.advance_ms(245_000);
        let first = engine.next_delivery(false).unwrap();
        assert_eq!(first.events.len(), 2);
        engine.record_outcome(&first, DeliveryOutcome::Delivered);

        // Edit note twice in 10:45-10:50 window, and save a new PDF revision.
        let t_edit1 = clock.now_ms();
        fs::write(&note, "line 1\nline 2\nline 3 temp\n").unwrap();
        set_mtime_ms(&note, t_edit1);
        fs::write(&doc, b"%PDF-1.4 v2").unwrap();
        set_mtime_ms(&doc, t_edit1);
        clock.advance_ms(10_000);
        engine.scan_all();

        let t_edit2 = clock.now_ms();
        fs::write(&note, "line 1\nline 2\nline 3 final\n").unwrap();
        set_mtime_ms(&note, t_edit2);
        clock.advance_ms(10_000);
        engine.scan_all();

        // Advance past 10:50:00Z (note window closes, document 1h wait has NOT elapsed).
        clock.advance_ms(300_000);
        let note_seg = engine.next_delivery(false).unwrap();
        assert_eq!(note_seg.events.len(), 1);
        assert_eq!(note_seg.events[0].rel_path, "todo.md");
        assert_eq!(note_seg.events[0].verb, ActivityVerb::Edited);
        let payload = note_seg.events[0].note_payload.as_deref().unwrap();
        assert!(payload.contains("line 3 final"));
        assert!(!payload.contains("line 3 temp"));
        engine.record_outcome(&note_seg, DeliveryOutcome::Delivered);

        // At +50 min after PDF save: still waiting on 1-hour cool-down.
        clock.advance_ms(45 * 60 * 1000);
        engine.scan_all();
        assert!(engine.next_delivery(false).is_none());

        // At +65 min after PDF save: 1-hour cool-down elapsed -> revision queued and delivered!
        clock.advance_ms(20 * 60 * 1000);
        engine.scan_all();
        let rev_seg = engine.next_delivery(false).unwrap();
        assert_eq!(rev_seg.events.len(), 1);
        assert_eq!(rev_seg.events[0].rel_path, "proposal.pdf");
        assert_eq!(rev_seg.events[0].verb, ActivityVerb::Revised);
        assert!(rev_seg.events[0].is_revision);
        fs::write(&doc, b"%PDF-1.4 v1").unwrap();
        set_mtime_ms(&doc, clock.now_ms());
        clock.advance_ms(5_000);
        engine.scan_all();
        clock.advance_ms(65 * 60 * 1000);
        engine.scan_all();
        assert!(engine.next_delivery(false).is_none());
        fs::write(&doc, b"%PDF-1.4 v3").unwrap();
        set_mtime_ms(&doc, clock.now_ms());
        clock.advance_ms(5_000);
        engine.scan_all();
        engine.restart_setup();
        assert!(engine.next_delivery(false).is_none());
        clock.advance_ms(60 * 60 * 1000);
        engine.scan_all();
        assert_eq!(
            engine.next_delivery(false).unwrap().events[0].verb,
            ActivityVerb::Revised
        );
    }

    #[test]
    fn delete_before_send_drops_unsent_file_and_emits_removed_for_delivered_file() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let folder = tmp.path().join("Drop");
        fs::create_dir_all(&folder).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();

        let kept = folder.join("kept.md");
        let ephemeral = folder.join("temp.md");
        fs::write(&kept, "stay").unwrap();
        fs::write(&ephemeral, "gone before send").unwrap();
        set_mtime_ms(&kept, t0 + 1_000);
        set_mtime_ms(&ephemeral, t0 + 2_000);
        engine.scan_all();

        // Delete `temp.md` before the 5-minute window sends!
        fs::remove_file(&ephemeral).unwrap();
        clock.advance_ms(300_000);
        engine.scan_all();

        let seg = engine.next_delivery(false).unwrap();
        assert_eq!(seg.events.len(), 1);
        assert_eq!(seg.events[0].rel_path, "kept.md");
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);

        // Now delete `kept.md` AFTER delivery -> emits `removed` activity line.
        fs::remove_file(&kept).unwrap();
        clock.advance_ms(5_000);
        engine.scan_all();
        clock.advance_ms(310_000);
        let rem = engine.next_delivery(false).unwrap();
        assert_eq!(rem.events.len(), 1);
        assert_eq!(rem.events[0].rel_path, "kept.md");
        assert_eq!(rem.events[0].verb, ActivityVerb::Removed);
        assert_eq!(rem.events[0].delivery, DeliveryMode::MetadataOnly);
    }

    #[test]
    fn pause_holds_sync_without_skipping_and_restart_setup_preserves_waiting_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let folder = tmp.path().join("Notes");
        fs::create_dir_all(&folder).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();

        // Pause this folder: changes made during pause MUST still be tracked,
        // held until resume, and delivered once resumed.
        assert!(engine.pause_folder(&id));
        let added = folder.join("during-pause.md");
        fs::write(&added, "written while paused").unwrap();
        set_mtime_ms(&added, t0 + 15_000);
        clock.advance_ms(310_000);
        engine.scan_all();
        assert!(engine.next_delivery(false).is_none());

        assert!(engine.resume_folder(&id));
        let seg = engine.next_delivery(false).unwrap();
        assert_eq!(seg.events.len(), 1);
        assert_eq!(seg.events[0].rel_path, "during-pause.md");

        // A new pairing can drain held material while first setup is still open.
        engine.restart_setup();
        assert_eq!(engine.folders()[0].mode, FolderMode::SettingUp);
        assert!(engine.folders()[0].returning);
        clock.advance_ms(2 * DAY_MS);
        let fresh = folder.join("fresh.md");
        fs::write(&fresh, "after pairing").unwrap();
        set_mtime_ms(&fresh, clock.now_ms() - 310_000);
        engine.scan_all();
        let waiting = engine.next_delivery(false).unwrap();
        assert_eq!(waiting.events, seg.events);
        let mut kinds = FolderKinds {
            notes: false,
            ..Default::default()
        };
        assert!(engine.set_kinds(&id, kinds));
        let limited = engine.next_delivery(false).unwrap();
        assert!(limited.content_files.is_empty());
        assert_eq!(limited.events[0].delivery, DeliveryMode::MetadataOnly);
        kinds.other = false;
        assert!(engine.set_kinds(&id, kinds));
        assert!(engine.next_delivery(false).is_none());
        assert!(engine.set_kinds(&id, FolderKinds::default()));
        assert!(engine.next_delivery(false).is_none());
        engine.confirm_folder(&id, Span::Today).unwrap();
        assert_eq!(
            engine.next_delivery(false).unwrap().events[0].rel_path,
            "fresh.md"
        );
    }

    #[test]
    fn rename_emits_single_renamed_line_after_delivery() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let folder = tmp.path().join("Docs");
        fs::create_dir_all(&folder).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();

        let a = folder.join("draft.pdf");
        let b = folder.join("proposal-final.pdf");
        fs::write(&a, b"%PDF-1.4 content").unwrap();
        set_mtime_ms(&a, t0 + 1_000);
        engine.scan_all();
        clock.advance_ms(310_000);
        let seg = engine.next_delivery(false).unwrap();
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);

        fs::rename(&a, &b).unwrap();
        clock.advance_ms(10_000);
        engine.scan_all();
        clock.advance_ms(310_000);

        let ren = engine.next_delivery(false).unwrap();
        assert_eq!(ren.events.len(), 1);
        assert_eq!(ren.events[0].verb, ActivityVerb::Renamed);
        assert_eq!(ren.events[0].previous_path.as_deref(), Some("draft.pdf"));
        assert_eq!(ren.events[0].rel_path, "proposal-final.pdf");
    }

    /// A folder that is on, with `text` in `a.md` already in the journal.
    pub(super) struct NoteFolder {
        tmp: tempfile::TempDir,
        folder: PathBuf,
        clock: Arc<TestClock>,
        pub(super) engine: Engine,
    }

    impl NoteFolder {
        pub(super) fn new(text: &str) -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let folder = tmp.path().join("Notes");
            fs::create_dir_all(&folder).unwrap();
            let clock = TestClock::new(1_795_689_610_000, 0);
            let mut engine = Engine::open(
                tmp.path().join("state"),
                tmp.path().to_path_buf(),
                clock.clone(),
            );
            let id = engine.begin_setup(&folder, None).unwrap();
            engine.confirm_folder(&id, Span::Today).unwrap();
            let mut this = Self {
                tmp,
                folder,
                clock,
                engine,
            };
            this.save("a.md", text);
            assert_eq!(this.take(), [sent("added", "a.md", Some(text))]);
            this
        }

        /// Save a file now, then look once it has settled.
        pub(super) fn save(&mut self, name: &str, text: &str) {
            self.save_at(name, text, self.clock.now_ms());
        }

        pub(super) fn save_at(&mut self, name: &str, text: &str, ms: i64) {
            fs::write(self.folder.join(name), text).unwrap();
            set_mtime_ms(&self.folder.join(name), ms);
            self.look();
        }

        /// Save a file that no look has seen yet.
        fn save_unseen(&self, name: &str, text: &str) {
            fs::write(self.folder.join(name), text).unwrap();
            set_mtime_ms(&self.folder.join(name), self.clock.now_ms());
            self.clock.advance_ms(5_000);
        }

        fn rename(&self, from: &str, to: &str) {
            fs::rename(self.folder.join(from), self.folder.join(to)).unwrap();
        }

        fn look(&mut self) {
            self.clock.advance_ms(5_000);
            self.engine.scan_all();
        }

        pub(super) fn next_window(&self) {
            self.clock.advance_ms(310_000);
        }

        pub(super) fn reopen(&mut self) {
            self.engine = Engine::open(
                self.tmp.path().join("state"),
                self.tmp.path().to_path_buf(),
                self.clock.clone(),
            );
        }

        /// Everything that goes once the current window closes, in order.
        fn take(&mut self) -> Vec<Sent> {
            self.next_window();
            let mut out = Vec::new();
            while let Some(segment) = self.engine.next_delivery(false) {
                let stage = tempfile::tempdir().unwrap();
                crate::upload::stage_folder_segment(&segment, stage.path()).unwrap();
                out.extend(segment.events.iter().map(|ev| {
                    let name = match ev.previous_path.as_deref() {
                        Some(from) => format!("{from} -> {}", ev.rel_path),
                        None => ev.rel_path.clone(),
                    };
                    sent(ev.verb.as_str(), &name, ev.note_payload.as_deref())
                }));
                self.engine
                    .record_outcome(&segment, DeliveryOutcome::Delivered);
            }
            out
        }
    }

    type Sent = (String, String, Option<String>);

    fn sent(verb: &str, name: &str, text: Option<&str>) -> Sent {
        (verb.into(), name.into(), text.map(str::to_owned))
    }

    #[test]
    fn each_waiting_text_goes_by_its_own_kind_once_the_journals_kinds_arrive() {
        const CHAT: &str = "user: hello\nassistant: hi\n";
        const NOTE: &str = "a note\n";
        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("txt".into());
        for (transcripts, other) in [(false, false), (false, true), (true, true)] {
            let mut f = NoteFolder::new("one\n");
            f.save("was.txt", NOTE);
            f.take();
            let id = f.engine.ledger.folders[0].id.clone();
            let kinds = FolderKinds {
                transcripts,
                other,
                ..FolderKinds::default()
            };
            f.engine.set_kinds(&id, kinds);

            f.save("first.txt", CHAT);
            f.save("last.txt", NOTE);
            f.next_window();
            f.save("first.txt", NOTE);
            f.save("last.txt", CHAT);
            f.rename("was.txt", "now.txt");
            f.save("now.txt", CHAT);
            f.save("changed.txt", CHAT);
            f.save_unseen("changed.txt", NOTE);
            f.engine.set_supported_list(rules.clone());
            f.next_window();

            let (mut went, mut renames) = (Vec::new(), Vec::new());
            while let Some(segment) = f.engine.next_delivery(false) {
                let stage = tempfile::tempdir().unwrap();
                let parts = crate::upload::stage_folder_segment(&segment, stage.path())
                    .unwrap()
                    .files;
                for (file, part) in segment.content_files.iter().zip(&parts[1..]) {
                    let text = fs::read_to_string(part).unwrap();
                    went.push((file.rel_path.clone(), file.kind, text));
                }
                renames.extend(
                    segment
                        .events
                        .iter()
                        .filter_map(|ev| ev.previous_path.clone()),
                );
                f.engine
                    .record_outcome(&segment, DeliveryOutcome::Delivered);
            }
            let mut expected = vec![
                ("first.txt".to_owned(), FileKind::Note, NOTE.to_owned()),
                ("last.txt".to_owned(), FileKind::Note, NOTE.to_owned()),
            ];
            if transcripts {
                for name in ["changed.txt", "first.txt", "last.txt", "now.txt"] {
                    expected.push((name.to_owned(), FileKind::Transcript, CHAT.to_owned()));
                }
            }
            went.sort_by_key(|(name, _, text)| (text == CHAT, name.clone()));
            assert_eq!(went, expected, "transcripts {transcripts}, other {other}");
            assert_eq!(renames, ["was.txt"], "the rename keeps its place");
        }
    }

    #[test]
    fn a_long_chat_found_before_the_journals_kinds_arrive_is_no_document() {
        let chat = "user: hello there my friend\nassistant: hi and how are you\n".repeat(900);
        let text = "one long line of plain text\n".repeat(1_800);
        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("txt".into());
        for (transcripts, limited_mount) in
            [(false, false), (true, false), (false, true), (true, true)]
        {
            let mut f = NoteFolder::new("one\n");
            let id = f.engine.ledger.folders[0].id.clone();
            let kinds = FolderKinds {
                transcripts,
                documents: true,
                other: false,
                ..FolderKinds::default()
            };
            f.engine.set_kinds(&id, kinds);
            f.save("sent.txt", &text);
            f.take();
            f.save("new.txt", &chat);
            f.save("text.txt", &text.replace("one", "a"));
            f.save("mount.txt", &chat.replace("friend", "pal"));
            f.save("sent.txt", &chat.replace("hello", "hey"));
            // One read from a network folder waits in a copy of its own.
            let state = f.tmp.path().join("state");
            let folder = &mut f.engine.ledger.folders[0];
            let event = folder
                .pending
                .iter_mut()
                .find(|ev| ev.rel_path == "mount.txt")
                .unwrap();
            event.staged_file = Some("copy".into());
            event.from_mount_read = true;
            let copy = stage_path_for(&state, &id, "copy").unwrap();
            fs::create_dir_all(copy.parent().unwrap()).unwrap();
            fs::copy(f.folder.join("mount.txt"), &copy).unwrap();
            assert!(
                folder
                    .pending
                    .iter()
                    .all(|ev| ev.kind == FileKind::Document)
            );
            // This one is renamed after the last look.
            f.save("before.txt", &chat.replace("hi", "hiya"));
            f.rename("before.txt", "moved.txt");
            // With a network mount inside, files aren't read while the kinds arrive.
            f.engine.ledger.folders[0].limited_mount = limited_mount;
            f.engine.set_supported_list(rules.clone());
            f.look();
            let is_copy_kept = copy.exists();

            let mut went = Vec::new();
            for minutes in [6, 50, 10] {
                f.clock.advance_ms(minutes * 60_000);
                f.engine.scan_all();
                while let Some(segment) = f.engine.next_delivery(false) {
                    went.extend(
                        segment
                            .events
                            .iter()
                            .map(|ev| (ev.rel_path.clone(), ev.kind, minutes)),
                    );
                    f.engine
                        .record_outcome(&segment, DeliveryOutcome::Delivered);
                }
            }
            went.sort_by_key(|(name, ..)| name.clone());
            let mut expected = vec![("text.txt".to_owned(), FileKind::Document, 6)];
            if transcripts {
                for (name, minutes) in [
                    ("mount.txt", 6),
                    ("moved.txt", 6),
                    ("new.txt", 6),
                    ("sent.txt", 10),
                ] {
                    expected.push((name.to_owned(), FileKind::Transcript, minutes));
                }
            }
            expected.sort_by_key(|(name, ..)| name.clone());
            assert_eq!(went, expected, "transcripts {transcripts}");
            assert_eq!(is_copy_kept, transcripts, "a copy that won't go is deleted");
        }
    }

    #[test]
    fn a_waiting_chat_renamed_after_the_journals_kinds_arrive_stays_a_chat() {
        const CHAT: &str = "user: hello\nassistant: hi\n";
        let mut rules = SupportedList::default();
        rules.transcript_extensions.insert("txt".into());
        for stays_on in [true, false] {
            let mut f = NoteFolder::new("one\n");
            f.save("was.txt", "a note\n");
            f.take();
            let id = f.engine.ledger.folders[0].id.clone();
            let mut kinds = FolderKinds {
                transcripts: true,
                ..FolderKinds::default()
            };
            f.engine.set_kinds(&id, kinds);
            f.save("chat.txt", CHAT);
            f.rename("was.txt", "now.txt");
            f.save("now.txt", CHAT);
            f.engine.set_supported_list(rules.clone());

            f.rename("chat.txt", "talk.txt");
            f.rename("now.txt", "end.txt");
            f.look();
            kinds.transcripts = stays_on;
            f.engine.set_kinds(&id, kinds);
            f.next_window();
            let mut went = Vec::new();
            while let Some(segment) = f.engine.next_delivery(false) {
                went.extend(
                    segment
                        .content_files
                        .iter()
                        .map(|file| (file.rel_path.clone(), file.kind)),
                );
                f.engine
                    .record_outcome(&segment, DeliveryOutcome::Delivered);
            }
            went.sort_by_key(|(name, _)| name.clone());
            let chats = ["end.txt", "talk.txt"].map(|name| (name.to_owned(), FileKind::Transcript));
            assert_eq!(went, if stays_on { chats.to_vec() } else { Vec::new() });
        }
    }

    #[test]
    fn bringing_in_older_files_leaves_a_paused_folder_paused_and_an_off_one_off() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("Notes");
        fs::create_dir_all(&folder).unwrap();
        let clock = TestClock::new(1_795_689_610_000, 0);
        fs::write(folder.join("old.md"), "old\n").unwrap();
        set_mtime_ms(&folder.join("old.md"), clock.now_ms() - 7 * 86_400_000);
        let mut engine = Engine::open(
            tmp.path().join("state"),
            tmp.path().to_path_buf(),
            clock.clone(),
        );
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();
        let mut f = NoteFolder {
            tmp,
            folder,
            clock,
            engine,
        };
        assert!(f.take().is_empty());

        assert!(f.engine.pause_folder(&id));
        f.engine.confirm_folder(&id, Span::All).unwrap();
        assert_eq!(f.engine.folders()[0].mode, FolderMode::Paused);
        f.save("new.md", "new\n");
        assert!(f.take().is_empty(), "nothing goes while it's paused");
        f.reopen();
        assert!(f.engine.resume_folder(&id));
        let mut went = f.take();
        went.sort();
        assert_eq!(
            went,
            [
                sent("added", "new.md", Some("new\n")),
                sent("added", "old.md", Some("old\n")),
            ]
        );

        assert!(f.engine.turn_off_folder(&id));
        assert!(f.engine.confirm_folder(&id, Span::All).is_err());
        assert_eq!(f.engine.folders()[0].mode, FolderMode::Off);
        assert!(f.take().is_empty());
    }

    #[test]
    fn a_note_renamed_and_edited_before_the_next_look_sends_its_new_text() {
        let mut f = NoteFolder::new("one\n");
        f.save("plain.md", "same\n");
        f.take();

        let reads = f.engine.classification_read_count.get();
        f.rename("a.md", "b.md");
        f.rename("plain.md", "moved.md");
        f.save("b.md", "one\ntwo\n");
        let reads = f.engine.classification_read_count.get() - reads;
        assert_eq!(reads, 1, "only the edited note is read");
        f.reopen();
        f.look();
        f.next_window();
        let segment = f.engine.next_delivery(false).unwrap();
        let stage = tempfile::tempdir().unwrap();
        let parts = crate::upload::stage_folder_segment(&segment, stage.path())
            .unwrap()
            .files;
        let lines: Vec<serde_json::Value> = fs::read_to_string(&parts[0])
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["event"], "renamed");
        assert_eq!(lines[0]["previous_path"], "a.md");
        assert_eq!(lines[0]["path"], "b.md");
        assert_eq!(lines[0]["content_hash"], sha256_hex(b"one\ntwo\n"));
        assert_eq!(fs::read(&parts[1]).unwrap(), b"one\ntwo\n");
        assert_eq!(lines[1]["previous_path"], "plain.md");
        assert!(lines[1]["part"].is_null(), "a plain rename carries no text");
        f.engine
            .record_outcome(&segment, DeliveryOutcome::Delivered);

        f.reopen();
        f.look();
        assert_eq!(f.take(), []);
        f.save("b.md", "one\ntwo\nthree\n");
        assert_eq!(
            f.take(),
            [sent("edited", "b.md", Some("one\ntwo\nthree\n"))]
        );
    }

    #[test]
    fn a_waiting_edit_goes_with_the_note_when_it_is_renamed() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", "one\ntwo\n");
        f.next_window();
        let late = f.engine.next_delivery(false).unwrap();
        f.rename("a.md", "b.md");
        f.look();
        // The edit's own receipt arrives after the rename was seen.
        f.engine.record_outcome(&late, DeliveryOutcome::Delivered);
        assert_eq!(
            f.take(),
            [sent("renamed", "a.md -> b.md", Some("one\ntwo\n"))]
        );

        f.save("b.md", "three\n");
        f.next_window();
        f.rename("b.md", "c.md");
        f.look();
        assert_eq!(f.take(), [sent("renamed", "b.md -> c.md", Some("three\n"))]);
    }

    #[test]
    fn a_rename_and_an_edit_in_one_window_both_reach_the_journal() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.look();
        f.save("b.md", "two\n");
        assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", Some("two\n"))]);

        // An edit in a later window goes after the rename.
        f.rename("b.md", "a.md");
        f.look();
        f.next_window();
        f.save("a.md", "2\n");
        assert_eq!(
            f.take(),
            [
                sent("renamed", "b.md -> a.md", None),
                sent("edited", "a.md", Some("2\n"))
            ]
        );
        f.rename("a.md", "b.md");
        f.save("b.md", "two\n");
        f.take();

        // Taking the edit back leaves the rename.
        f.rename("b.md", "c.md");
        f.look();
        f.save("c.md", "three\n");
        f.save("c.md", "two\n");
        assert_eq!(f.take(), [sent("renamed", "b.md -> c.md", None)]);
    }

    #[test]
    fn what_happens_at_the_old_name_stays_in_order_with_a_rename() {
        // Something new at the old name, then an edit at the new one.
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.look();
        f.save("a.md", "new\n");
        f.next_window();
        f.save("b.md", "two\n");
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> b.md", None),
                sent("added", "a.md", Some("new\n")),
                sent("edited", "b.md", Some("two\n"))
            ]
        );

        // Renamed away and back: only new text is news.
        f.rename("b.md", "c.md");
        f.look();
        f.rename("c.md", "b.md");
        f.look();
        assert_eq!(f.take(), []);

        // Renamed, then gone before that went: the journal knows the old name.
        f.rename("b.md", "c.md");
        f.look();
        fs::remove_file(f.folder.join("c.md")).unwrap();
        f.look();
        assert_eq!(f.take(), [sent("removed", "b.md", None)]);

        // Gone, back and renamed before any of it went.
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.save("a.md", "back\n");
        f.rename("a.md", "d.md");
        f.look();
        assert_eq!(
            f.take(),
            [
                sent("removed", "a.md", None),
                sent("added", "d.md", Some("back\n"))
            ]
        );
    }

    #[test]
    fn two_notes_that_swap_names_both_keep_their_text() {
        let mut f = NoteFolder::new("one\n");
        f.save("c.md", "three\n");
        f.take();
        for (from, to) in [("a.md", "tmp.md"), ("c.md", "a.md"), ("tmp.md", "c.md")] {
            f.rename(from, to);
            f.look();
        }
        f.save("c.md", "one, edited\n");
        f.save("a.md", "three, edited\n");
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> c.md", None),
                sent("renamed", "c.md -> a.md", Some("three, edited\n")),
                sent("edited", "c.md", Some("one, edited\n"))
            ]
        );
    }

    #[test]
    fn a_note_renamed_onto_a_deleted_one_goes_after_that_removal() {
        for edited_first in [true, false] {
            let mut f = NoteFolder::new("one\n");
            f.save("c.md", "three\n");
            f.take();
            f.rename("a.md", "b.md");
            f.look();
            if edited_first {
                f.save("b.md", "one, edited\n");
            }
            fs::remove_file(f.folder.join("c.md")).unwrap();
            f.look();
            f.next_window();
            f.rename("b.md", "c.md");
            f.look();
            if !edited_first {
                f.save("c.md", "one, edited\n");
            }
            assert_eq!(
                f.take(),
                [
                    sent("renamed", "a.md -> c.md", None),
                    sent("removed", "c.md", None),
                    sent("edited", "c.md", Some("one, edited\n"))
                ]
            );
        }
    }

    #[test]
    fn a_new_note_renamed_onto_a_name_just_left_ends_there() {
        for in_a_later_window in [false, true] {
            let mut f = NoteFolder::new("one\n");
            f.save("n.md", "new\n");
            if in_a_later_window {
                f.next_window();
            }
            fs::remove_file(f.folder.join("a.md")).unwrap();
            f.look();
            f.rename("n.md", "a.md");
            f.look();
            assert_eq!(
                f.take(),
                [
                    sent("removed", "a.md", None),
                    sent("added", "a.md", Some("new\n"))
                ]
            );
        }

        let mut f = NoteFolder::new("one\n");
        f.save("n.md", "new\n");
        f.save("a.md", "one, edited\n");
        f.rename("a.md", "aside.md");
        f.look();
        f.rename("n.md", "a.md");
        f.look();
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> aside.md", Some("one, edited\n")),
                sent("added", "a.md", Some("new\n"))
            ]
        );
    }

    #[test]
    fn a_deleted_note_stays_deleted_whatever_had_its_name_since() {
        let mut f = NoteFolder::new("one\n");
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.save("a.md", "new\n");
        f.save("a.md", "new, edited\n");
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        assert_eq!(f.take(), [sent("removed", "a.md", None)]);

        // Another note's edit and undo at that name.
        let mut f = NoteFolder::new("one\n");
        f.save("c.md", "three\n");
        f.take();
        fs::remove_file(f.folder.join("c.md")).unwrap();
        f.look();
        f.rename("a.md", "c.md");
        f.look();
        f.save("c.md", "one, edited\n");
        f.save("c.md", "one\n");
        assert_eq!(
            f.take(),
            [
                sent("removed", "c.md", None),
                sent("renamed", "a.md -> c.md", None)
            ]
        );

        // Renamed, then deleted while something else is at the old name.
        for older_copy in [false, true] {
            let mut f = NoteFolder::new("one\n");
            let saved = f.clock.now_ms();
            f.rename("a.md", "b.md");
            f.look();
            fs::remove_file(f.folder.join("b.md")).unwrap();
            let ms = if older_copy { saved } else { f.clock.now_ms() };
            f.save_at("a.md", "other\n", ms);
            if !older_copy {
                fs::remove_file(f.folder.join("a.md")).unwrap();
                f.look();
            }
            let mut expected = vec![sent("removed", "a.md", None)];
            if older_copy {
                expected.push(sent("added", "a.md", Some("other\n")));
            }
            assert_eq!(f.take(), expected);
        }
    }

    #[test]
    fn a_waiting_note_that_moves_just_before_a_send_leaves_nothing_behind() {
        let mut f = NoteFolder::new("one\n");
        f.save("n.md", "new\n");
        f.next_window();
        f.save("n.md", "new, edited\n");
        f.rename("n.md", "moved.md");
        assert!(f.engine.next_delivery(false).is_none());
        f.rename("a.md", "n.md");
        f.look();
        assert_eq!(
            f.take(),
            [
                sent("added", "moved.md", Some("new, edited\n")),
                sent("renamed", "a.md -> n.md", None)
            ]
        );

        // The same when the last look couldn't read all of the folder.
        f.save("n.md", "one, edited\n");
        f.engine.ledger.folders[0].last_walk_complete = false;
        f.next_window();
        f.rename("n.md", "again.md");
        assert!(f.engine.next_delivery(false).is_none());
        f.look();
        assert_eq!(
            f.take(),
            [sent("renamed", "n.md -> again.md", Some("one, edited\n"))]
        );

        // An undone edit doesn't come back when the note moves again.
        f.rename("again.md", "b.md");
        f.look();
        f.next_window();
        f.save("b.md", "undone\n");
        f.engine.ledger.folders[0].last_walk_complete = false;
        f.save_unseen("b.md", "one, edited\n");
        f.rename("b.md", "d.md");
        assert!(f.engine.next_delivery(false).is_none());
        f.look();
        assert_eq!(f.take(), [sent("renamed", "again.md -> d.md", None)]);

        // A note deleted then goes by the name the journal knows.
        f.rename("d.md", "e.md");
        f.save("e.md", "last\n");
        f.next_window();
        f.engine.ledger.folders[0].last_walk_complete = false;
        fs::remove_file(f.folder.join("e.md")).unwrap();
        assert!(f.engine.next_delivery(false).is_none());
        f.look();
        assert_eq!(f.take(), [sent("removed", "d.md", None)]);

        // A document's waiting change is found again too.
        f.save("a.pdf", "%PDF-1.4");
        f.take();
        f.save("a.pdf", "%PDF-1.4 more");
        f.clock.advance_ms(3_700_000);
        f.look();
        f.next_window();
        assert_eq!(f.engine.ledger.folders[0].pending.len(), 1);
        f.engine.ledger.folders[0].last_walk_complete = false;
        f.rename("a.pdf", "b.pdf");
        assert!(f.engine.next_delivery(false).is_none());
        f.look();
        f.look();
        let verbs: Vec<String> = f.take().into_iter().map(|line| line.0).collect();
        assert_eq!(verbs, ["renamed", "revised"]);
    }

    #[test]
    fn a_rename_an_earlier_version_left_behind_holds_nothing() {
        for renamed_on in [false, true] {
            let mut f = NoteFolder::new("one\n");
            if renamed_on {
                f.rename("a.md", "c.md");
                f.look();
                f.take();
            }
            // It stayed at `b.md`, a name the note had only for a moment.
            let path = f.tmp.path().join("state/ledger.json");
            let mut ledger: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            let left = serde_json::json!({
                "id": "left", "rel_path": "b.md", "previous_path": "a.md", "verb": "renamed",
                "kind": "note", "delivery": "metadata_only", "event_ms": 1_795_689_930_000_i64,
                "observed_ms": 1_795_689_930_000_i64, "offset_s": 0,
                "window": {"day": "20261126", "segment": "104500_300"},
                "window_end_ms": 1_795_690_200_000_i64,
                "metadata": {
                    "size_bytes": 4, "modified_ms": 1_795_689_610_000_i64,
                    "extension": "md", "mime": "text/markdown",
                },
                "note_is_diff": false, "is_revision": false, "backfill": false,
                "content_refused": false, "tries": 0,
            });
            ledger["folders"][0]["pending"]
                .as_array_mut()
                .unwrap()
                .push(left);
            fs::write(&path, ledger.to_string()).unwrap();
            f.clock.advance_ms(600_000);
            f.reopen();
            assert_eq!(f.engine.folders()[0].pending.len(), 1);
            assert_eq!(f.take(), []);

            f.save("a.md", "two\n");
            let verb = if renamed_on { "added" } else { "edited" };
            assert_eq!(f.take(), [sent(verb, "a.md", Some("two\n"))]);
            fs::remove_file(f.folder.join("a.md")).unwrap();
            f.look();
            assert_eq!(f.take(), [sent("removed", "a.md", None)]);
            assert_eq!(f.engine.folders()[0].pending.len(), 0);
        }
    }

    #[test]
    fn a_change_sent_without_an_answer_is_followed_not_rewritten() {
        // An undone edit: the journal may have it, so the text goes again.
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", "two\n");
        let later = f.clock.now_ms() + 1_000;
        f.next_window();
        let segment = f.engine.next_delivery(false).unwrap();
        f.engine.record_outcome(&segment, DeliveryOutcome::Hold);
        f.save_at("a.md", "one\n", later);
        assert_eq!(f.take(), [sent("edited", "a.md", Some("one\n"))]);

        // A rename with its text: a later edit gets its own line.
        f.rename("a.md", "b.md");
        f.save("b.md", "two\n");
        f.save("a.md", "new\n");
        let later = f.clock.now_ms() + 1_000;
        f.next_window();
        let segment = f.engine.next_delivery(false).unwrap();
        f.engine.record_outcome(&segment, DeliveryOutcome::Hold);
        f.save_at("b.md", "three\n", later);
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> b.md", Some("two\n")),
                sent("added", "a.md", Some("new\n")),
                sent("edited", "b.md", Some("three\n")),
            ]
        );
    }

    #[test]
    fn an_unanswered_change_is_undone_after_a_rename_or_another_edit() {
        // The journal may have "two", so what replaces it has to say so.
        for renamed in [true, false] {
            let mut f = NoteFolder::new("one\n");
            f.save("a.md", "two\n");
            let later = f.clock.now_ms() + 1_000;
            f.next_window();
            let segment = f.engine.next_delivery(false).unwrap();
            f.engine.record_outcome(&segment, DeliveryOutcome::Hold);
            let name = if renamed {
                f.rename("a.md", "b.md");
                f.look();
                f.save("b.md", "one\n");
                "b.md"
            } else {
                f.save_at("a.md", "three\n", later);
                f.save_at("a.md", "one\n", later + 1_000);
                "a.md"
            };
            let taken = f.take();
            assert_eq!(taken.last(), Some(&sent("edited", name, Some("one\n"))));
        }
    }

    #[test]
    fn import_progress_finishes_when_a_waiting_note_is_renamed() {
        let mut f = NoteFolder::new("one\n");
        // It is the only note left to bring in.
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.take();
        let old = f.folder.join("old.md");
        fs::write(&old, "old\n").unwrap();
        set_mtime_ms(&old, f.clock.now_ms() - 86_400_000);
        f.engine.restart_setup();
        let id = f.engine.folders()[0].id.clone();
        f.engine.confirm_folder(&id, Span::All).unwrap();
        assert!(f.engine.folders()[0].backfill_total > 0);
        f.rename("old.md", "new.md");
        f.look();
        assert_eq!(f.take(), [sent("added", "new.md", Some("old\n"))]);
        assert_eq!(f.engine.folders()[0].backfill_total, 0);
    }

    #[test]
    fn a_newer_note_an_earlier_version_sent_first_survives_the_old_ones_removal() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.look();
        f.next_window();
        f.save("a.md", "new\n");
        let folder = &mut f.engine.ledger.folders[0];
        folder.pending.retain(|ev| ev.verb == ActivityVerb::Renamed);
        folder.files.get_mut("a.md").unwrap().delivered_to_journal = true;
        fs::remove_file(f.folder.join("b.md")).unwrap();
        f.look();
        assert_eq!(f.take(), []);
    }

    #[test]
    fn a_newly_paired_journal_gets_a_note_whose_rename_was_waiting() {
        for sent_before_setup in [false, true] {
            let mut f = NoteFolder::new("one\n");
            f.rename("a.md", "b.md");
            f.look();
            f.engine.restart_setup();
            if sent_before_setup {
                assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", None)]);
            }
            let id = f.engine.folders()[0].id.clone();
            f.engine.confirm_folder(&id, Span::All).unwrap();
            assert_eq!(f.take(), [sent("added", "b.md", Some("one\n"))]);
        }
    }

    #[test]
    fn a_new_note_at_the_old_name_waits_for_a_rename_that_is_left_out() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.save("b.md", "two\n");
        f.save("a.md", "new\n");
        f.next_window();
        let aside = f.tmp.path().join("aside.md");
        fs::rename(f.folder.join("b.md"), &aside).unwrap();
        assert!(f.engine.next_delivery(false).is_none());
        fs::rename(&aside, f.folder.join("b.md")).unwrap();
        assert_eq!(
            f.take(),
            [
                sent("renamed", "a.md -> b.md", Some("two\n")),
                sent("added", "a.md", Some("new\n"))
            ]
        );

        // An earlier removal that has to try again holds the two after it.
        fs::remove_file(f.folder.join("b.md")).unwrap();
        f.look();
        f.next_window();
        let removal = f.engine.next_delivery(false).unwrap();
        f.engine.record_outcome(&removal, DeliveryOutcome::Hold);
        f.rename("a.md", "b.md");
        f.look();
        f.save("a.md", "newer\n");
        f.next_window();
        let id = removal.events[0].id.clone();
        let later = f.clock.now_ms() + 60_000;
        let pending = &mut f.engine.ledger.folders[0].pending;
        let waiting = pending.iter_mut().find(|ev| ev.id == id).unwrap();
        waiting.retry_at_ms = Some(later);
        assert!(f.engine.next_delivery(false).is_none());
        assert_eq!(
            f.take(),
            [
                sent("removed", "b.md", None),
                sent("renamed", "a.md -> b.md", None),
                sent("added", "a.md", Some("newer\n"))
            ]
        );
    }

    #[test]
    fn a_note_renamed_after_the_look_still_sends_its_waiting_edit() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", "two\n");
        f.next_window();
        f.rename("a.md", "b.md");
        assert!(f.engine.next_delivery(false).is_none());
        f.look();
        assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", Some("two\n"))]);
    }

    #[test]
    fn a_details_only_file_renamed_and_edited_keeps_its_rename() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.zip", "zip");
        f.take();
        f.rename("a.zip", "b.zip");
        f.save("b.zip", "zip, longer");
        assert_eq!(
            f.take(),
            [
                sent("edited", "b.zip", None),
                sent("renamed", "a.zip -> b.zip", None)
            ]
        );
    }

    #[test]
    fn a_renamed_note_still_being_written_is_not_a_removal() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        fs::write(f.folder.join("b.md"), "two\n").unwrap();
        set_mtime_ms(&f.folder.join("b.md"), f.clock.now_ms());
        f.engine.scan_all();
        f.look();
        assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", Some("two\n"))]);
    }

    #[test]
    fn a_delivered_document_renamed_and_edited_keeps_its_one_hour_wait() {
        let mut f = NoteFolder::new("one\n");
        f.save("draft.pdf", "%PDF-1.4 v1");
        f.take();
        f.rename("draft.pdf", "final.pdf");
        f.save("final.pdf", "%PDF-1.4 v2");
        assert_eq!(f.take(), [sent("renamed", "draft.pdf -> final.pdf", None)]);
        f.clock.advance_ms(60 * 60 * 1000);
        f.look();
        assert_eq!(f.take(), [sent("revised", "final.pdf", None)]);

        // A revision already waiting follows its document.
        f.save("final.pdf", "%PDF-1.4 v3");
        f.clock.advance_ms(65 * 60 * 1000);
        f.look();
        f.rename("final.pdf", "sent.pdf");
        f.look();
        assert_eq!(
            f.take(),
            [
                sent("renamed", "final.pdf -> sent.pdf", None),
                sent("revised", "sent.pdf", None)
            ]
        );
    }

    #[test]
    fn note_edits_compare_lines_and_keep_the_full_text() {
        for (before, after, changed) in [
            ("", "\n", true),
            ("a", "", true),
            ("a", "a\n", false),
            ("a\n", "a\n\n", true),
            ("a\nb\n", "a\r\nb\r\n", false),
            ("a\n", "a\r", true),
            ("café\n", "cafe\u{301}\r\n", true),
            (&"x\n".repeat(501), &"y\n".repeat(501), true),
        ] {
            let mut f = NoteFolder::new(before);
            f.save("a.md", after);
            if changed {
                assert_eq!(f.take(), [sent("edited", "a.md", Some(after))]);
            } else {
                assert_eq!(f.take(), []);
            }
        }
    }

    #[test]
    fn only_an_undo_in_the_same_window_can_drop_the_restored_lines() {
        let mut f = NoteFolder::new("A\n");
        f.save("a.md", "B\n");
        f.save("a.md", "A\r\n");
        assert_eq!(f.take(), []);

        f.save("a.md", "B\n");
        f.next_window();
        f.save("a.md", "A\r\n");
        f.reopen();
        assert_eq!(
            f.take(),
            [
                sent("edited", "a.md", Some("B\n")),
                sent("edited", "a.md", Some("A\r\n"))
            ]
        );
    }

    #[test]
    fn an_edit_undone_in_a_later_window_ends_on_the_restored_text() {
        let mut f = NoteFolder::new("A\n");
        // Undone in the same window: nothing to say.
        f.save("a.md", "B\n");
        f.save("a.md", "A\n");
        assert_eq!(f.take(), []);

        f.save("a.md", "B\n");
        f.next_window();
        f.save("a.md", "A\n");
        f.save("other.md", "newest\n");
        f.reopen();
        f.next_window();

        // The edit is waiting to try again: its undo waits with it, others go on.
        let newest = f.engine.next_delivery(false).unwrap();
        assert_eq!(newest.events.len(), 1);
        assert_eq!(newest.events[0].rel_path, "other.md");
        f.engine.record_outcome(&newest, DeliveryOutcome::Delivered);
        let edit = f.engine.next_delivery(false).unwrap();
        assert_eq!(edit.events[0].note_payload.as_deref(), Some("B\n"));
        f.engine.record_outcome(&edit, DeliveryOutcome::Hold);
        assert!(f.engine.next_delivery(false).is_none());

        assert_eq!(
            f.take(),
            [
                sent("edited", "a.md", Some("B\n")),
                sent("edited", "a.md", Some("A\n"))
            ]
        );
        f.reopen();
        f.look();
        assert_eq!(f.take(), []);
    }

    #[test]
    fn a_note_in_a_window_that_keeps_failing_goes_on_its_own_in_order() {
        let mut f = NoteFolder::new("A\n");
        f.save("a.md", "B\n");
        f.save("bad.pdf", "%PDF-1.4");
        f.next_window();
        f.save("a.md", "A\n");
        f.next_window();
        for step in RETRY_MS {
            let both = f.engine.next_delivery(false).unwrap();
            assert_eq!(both.events.len(), 2);
            f.engine.record_outcome(&both, DeliveryOutcome::Hold);
            assert!(f.engine.next_delivery(false).is_none(), "the undo waits");
            f.clock.advance_ms(step);
        }
        for text in ["B\n", "A\n"] {
            let alone = f.engine.next_delivery(false).unwrap();
            assert_eq!(alone.events.len(), 1);
            assert_eq!(alone.events[0].note_payload.as_deref(), Some(text));
            f.engine.record_outcome(&alone, DeliveryOutcome::Delivered);
        }
        assert_eq!(f.take(), [sent("added", "bad.pdf", None)]);
    }

    #[test]
    fn a_new_note_isnt_held_by_a_failing_window_two_changes_back() {
        let mut f = NoteFolder::new("one\n");
        f.save("c.md", "three\n");
        f.take();
        f.save("bad.pdf", "%PDF-1.4");
        fs::remove_file(f.folder.join("c.md")).unwrap();
        f.look();
        f.rename("a.md", "c.md");
        f.look();
        f.next_window();
        f.save("a.md", "new\n");
        f.next_window();
        for step in RETRY_MS {
            let all = f.engine.next_delivery(false).unwrap();
            assert_eq!(all.events.len(), 3);
            f.engine.record_outcome(&all, DeliveryOutcome::Hold);
            f.clock.advance_ms(step);
        }
        let mut names = Vec::new();
        while let Some(segment) = f.engine.next_delivery(false) {
            let is_bad = segment.events.iter().any(|ev| ev.rel_path == "bad.pdf");
            names.extend(segment.events.iter().map(|ev| ev.rel_path.clone()));
            let outcome = if is_bad {
                DeliveryOutcome::Hold
            } else {
                DeliveryOutcome::Delivered
            };
            f.engine.record_outcome(&segment, outcome);
        }
        assert_eq!(names, ["c.md", "c.md", "a.md", "bad.pdf"]);
    }

    #[test]
    fn an_older_copy_put_back_is_newer_than_what_the_journal_has() {
        let mut f = NoteFolder::new("A\n");
        let first = f.clock.now_ms() - 60_000;
        f.save("a.md", "B\n");
        f.take();
        let second = f.clock.now_ms() - 300_000;
        for (text, ms) in [("A\n", first), ("B\n", second)] {
            // A list saved by an earlier version has no time for the last change.
            let tracked = f.engine.ledger.folders[0].files.get_mut("a.md").unwrap();
            let held = tracked.last_note_ms.unwrap();
            if text == "A\n" {
                tracked.last_note_ms = None;
            }
            f.save_at("a.md", text, ms);
            f.next_window();
            let segment = f.engine.next_delivery(false).unwrap();
            assert_eq!(segment.events[0].note_payload.as_deref(), Some(text));
            assert!(segment.events[0].event_ms > held);
            assert_eq!(
                solstone_vault::Stamp::new(segment.events[0].event_ms, 0).window(),
                segment.window
            );
            f.engine
                .record_outcome(&segment, DeliveryOutcome::Delivered);
        }

        // Moved out and back with its own time, before its removal has gone.
        let aside = f.tmp.path().join("aside.md");
        fs::rename(f.folder.join("a.md"), &aside).unwrap();
        f.look();
        fs::rename(&aside, f.folder.join("a.md")).unwrap();
        f.look();
        assert_eq!(
            f.take(),
            [
                sent("removed", "a.md", None),
                sent("added", "a.md", Some("B\n"))
            ]
        );
    }

    #[test]
    fn a_restored_copy_with_an_older_file_time_goes_after_the_edit_it_undoes() {
        let mut f = NoteFolder::new("A\n");
        let saved = f.clock.now_ms();
        f.next_window();
        f.save("a.md", "B\n");
        f.next_window();
        f.save_at("a.md", "A\n", saved);
        f.next_window();
        let edit = f.engine.next_delivery(false).unwrap();
        f.engine.record_outcome(&edit, DeliveryOutcome::Delivered);
        let restored = f.engine.next_delivery(false).unwrap();
        assert_eq!(edit.events[0].note_payload.as_deref(), Some("B\n"));
        assert_eq!(restored.events[0].note_payload.as_deref(), Some("A\n"));
        assert!(restored.events[0].event_ms > edit.events[0].event_ms);
    }

    #[test]
    fn a_note_put_back_with_its_old_time_is_a_new_change() {
        // Gone by removal, by a rename with other text, and as a document.
        for (case, back_on) in [(0, false), (0, true), (1, false), (1, true), (2, false)] {
            let mut f = NoteFolder::new("one\n");
            let id = f.engine.folders()[0].id.clone();
            if case == 2 {
                f.save("a.md", &long_note(2));
                f.clock.advance_ms(3_700_000);
                f.look();
                f.take();
            }
            let first_ms = f.engine.folders()[0].files["a.md"].mtime_ns / 1_000_000;
            let aside = f.tmp.path().join("aside.md");
            fs::copy(f.folder.join("a.md"), &aside).unwrap();
            if case == 1 {
                f.rename("a.md", "b.md");
                f.save("b.md", "one\ntwo\n");
            } else {
                fs::remove_file(f.folder.join("a.md")).unwrap();
                f.look();
            }
            assert_eq!(f.take().len(), 1);
            if back_on {
                f.engine.turn_off_folder(&id);
                f.engine.turn_on_folder(&id);
            }
            f.reopen();
            fs::write(&aside, "one\n").unwrap();
            fs::rename(&aside, f.folder.join("a.md")).unwrap();
            set_mtime_ms(&f.folder.join("a.md"), i64::try_from(first_ms).unwrap());
            let now_ms = f.clock.now_ms();
            if back_on {
                f.engine.confirm_folder(&id, Span::All).unwrap();
            }
            f.look();
            let waiting = &f.engine.folders()[0].pending;
            let back = waiting.iter().find(|ev| ev.rel_path == "a.md").unwrap();
            assert!(back.event_ms >= now_ms, "case {case} back on {back_on}");
            assert!(
                f.take().contains(&sent("added", "a.md", Some("one\n"))),
                "case {case} back on {back_on}"
            );
            assert!(!f.engine.folders()[0].left_names.contains_key("a.md"));
        }
    }

    #[test]
    fn text_an_earlier_version_left_at_a_notes_old_name_still_goes() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", "one\ntwo\n");
        let edit = f.engine.folders()[0].pending.clone();
        f.rename("a.md", "b.md");
        f.look();
        let pending = &mut f.engine.ledger.folders[0].pending;
        for ev in pending.iter_mut() {
            ev.delivery = DeliveryMode::MetadataOnly;
            ev.content_hash = None;
            ev.note_payload = None;
        }
        pending.splice(0..0, edit);
        f.engine.save().unwrap();
        f.reopen();
        assert_eq!(f.take(), [sent("renamed", "a.md -> b.md", None)]);
        assert_eq!(f.take(), [sent("edited", "b.md", Some("one\ntwo\n"))]);
        assert!(f.engine.folders()[0].pending.is_empty());
    }

    /// Enough prose to count as a document once it has two levels of heading.
    fn long_note(headings: usize) -> String {
        let mut text = "# Part one\n".to_owned();
        for n in 0..180 {
            text +=
                &format!("This is an ordinary sentence of prose, number {n}, in a long note.\n");
        }
        text + if headings > 1 { "## Part two\n" } else { "" }
    }

    #[test]
    fn a_note_that_was_a_document_for_a_while_holds_nothing() {
        // Sent before, and a document until it is undone.
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", &long_note(1));
        f.take();
        f.save("a.md", &long_note(2));
        assert_eq!(f.engine.folders()[0].files["a.md"].kind, FileKind::Document);
        assert_eq!(f.take(), []);
        f.save("a.md", &long_note(1));
        f.clock.advance_ms(3_700_000);
        f.look();
        f.save("other.md", "other\n");
        assert_eq!(f.take(), [sent("added", "other.md", Some("other\n"))]);
        assert!(f.engine.folders()[0].pending.is_empty());

        // Never sent, and cut short in a later window.
        f.save("draft.md", &long_note(2));
        f.save("beside.md", "beside\n");
        f.next_window();
        f.save("draft.md", "short\n");
        assert_eq!(
            f.take(),
            [
                sent("added", "draft.md", Some("short\n")),
                sent("added", "beside.md", Some("beside\n"))
            ]
        );

        // An earlier version left the document's change waiting, in one case marked as
        // the note that the file is now.
        for (name, kind) in [("c.md", FileKind::Document), ("d.md", FileKind::Note)] {
            let beside = format!("beside {name}\n");
            f.save(name, &long_note(2));
            f.save("beside.md", &beside);
            let mut left = f.engine.folders()[0].pending.clone();
            for ev in left.iter_mut().filter(|ev| ev.rel_path == name) {
                ev.kind = kind;
            }
            f.next_window();
            f.save(name, "short\n");
            let folder = &mut f.engine.ledger.folders[0];
            folder.pending.retain(|ev| ev.rel_path == name);
            folder.pending.extend(left);
            f.engine.save().unwrap();
            f.reopen();
            assert_eq!(
                f.take(),
                [
                    sent("added", name, Some("short\n")),
                    sent("edited", "beside.md", Some(&beside))
                ]
            );
        }
    }

    #[test]
    fn a_waiting_document_that_can_only_go_as_details_holds_nothing() {
        let not_text = b"\xff\xfe not utf-8";
        for (was_sent, takes_other) in [(false, true), (true, true), (false, false)] {
            let mut f = NoteFolder::new("one\n");
            f.engine.ledger.folders[0].kinds.other = takes_other;
            f.save("essay.md", &long_note(2));
            if was_sent {
                f.take();
                f.save("essay.md", &(long_note(2) + "more\n"));
                f.clock.advance_ms(3_700_000);
                f.look();
                assert!(f.engine.folders()[0].pending[0].is_revision);
            }
            f.save("beside.md", "beside\n");
            f.next_window();
            fs::write(f.folder.join("essay.md"), not_text).unwrap();
            set_mtime_ms(&f.folder.join("essay.md"), f.clock.now_ms());
            f.look();
            let mut expected = Vec::new();
            if takes_other {
                expected.push(sent("edited", "essay.md", None));
            }
            expected.push(sent("added", "beside.md", Some("beside\n")));
            assert_eq!(f.take(), expected);
            assert!(f.engine.folders()[0].pending.is_empty());
        }
    }

    #[test]
    fn a_long_note_cut_short_and_undone_still_goes_when_notes_are_off() {
        for was_sent in [false, true] {
            let mut f = NoteFolder::new("one\n");
            let kinds = &mut f.engine.ledger.folders[0].kinds;
            (kinds.notes, kinds.other) = (false, false);
            let essay = long_note(2);
            let saved = f.clock.now_ms();
            f.save("essay.md", &essay);
            let (essay, saved) = if was_sent {
                f.take();
                let saved = f.clock.now_ms();
                f.save("essay.md", &(essay.clone() + "more\n"));
                f.clock.advance_ms(3_700_000);
                f.look();
                (essay + "more\n", saved)
            } else {
                (essay, saved)
            };
            f.save("essay.md", "short\n");
            assert_eq!(f.engine.folders()[0].pending, []);
            // The undo gives it its old time back too.
            f.save_at("essay.md", &essay, saved);
            f.clock.advance_ms(3_700_000);
            f.look();
            let verb = if was_sent { "revised" } else { "added" };
            assert_eq!(f.take(), [sent(verb, "essay.md", None)]);
        }
    }

    #[test]
    fn a_look_stops_for_a_waiting_choice_and_the_next_one_finds_the_rest() {
        let mut f = NoteFolder::new("one\n");
        let asked = std::sync::atomic::AtomicUsize::new(0);
        // By the time one file has been taken in, a choice is waiting.
        f.engine.set_called_away(Arc::new(move || CalledAway {
            command: asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 0,
            quitting: false,
        }));
        f.save_unseen("b.md", "b\n");
        f.save_unseen("c.md", "c\n");
        f.save("a.md", "two\n");
        assert_eq!(f.engine.folders()[0].pending.len(), 1);

        f.engine.set_called_away(Arc::new(CalledAway::default));
        f.look();
        let mut rest = f.take();
        rest.sort();
        assert_eq!(
            rest,
            [
                sent("added", "b.md", Some("b\n")),
                sent("added", "c.md", Some("c\n")),
                sent("edited", "a.md", Some("two\n")),
            ]
        );
    }

    #[test]
    fn a_waiting_document_is_not_read_again_at_every_start() {
        let mut f = NoteFolder::new("one\n");
        f.save("paper.pdf", "a paper");
        let files = f.engine.folders()[0].files.clone();
        f.reopen();
        assert_eq!(f.engine.folders()[0].files, files);
        f.look();
        assert_eq!(f.take(), [sent("added", "paper.pdf", None)]);
    }

    #[test]
    fn a_new_version_left_with_the_old_hash_by_an_earlier_version_still_goes() {
        let mut f = NoteFolder::new("one\n");
        f.save("paper.pdf", "a paper");
        f.take();
        f.save("paper.pdf", "a paper, revised");
        f.clock.advance_ms(3_700_000);
        f.look();
        let old = Some(sha256_hex(b"a paper"));
        let folder = &mut f.engine.ledger.folders[0];
        let paper = folder.files.get_mut("paper.pdf").unwrap();
        paper.content_hash.clone_from(&old);
        assert_eq!(folder.pending.len(), 1);
        folder.pending[0].content_hash = old;
        f.engine.save().unwrap();

        f.reopen();
        f.look();
        f.clock.advance_ms(3_700_000);
        f.look();
        assert_eq!(f.take(), [sent("revised", "paper.pdf", None)]);
    }

    #[test]
    fn a_picture_edited_before_it_goes_is_sent_as_it_is_now() {
        for from_earlier_version in [false, true] {
            let mut f = NoteFolder::new("one\n");
            f.save("photo.png", "first");
            let first = f.engine.folders()[0].pending.clone();
            f.save("beside.md", "beside\n");
            f.save("photo.png", "second, cropped");
            if from_earlier_version {
                let pending = &mut f.engine.ledger.folders[0].pending;
                pending.retain(|ev| ev.rel_path != "photo.png");
                pending.extend(first);
                f.engine.save().unwrap();
                f.reopen();
                f.look();
            }
            f.next_window();
            let segment = f.engine.next_delivery(false).unwrap();
            let stage = tempfile::tempdir().unwrap();
            let parts = crate::upload::stage_folder_segment(&segment, stage.path())
                .unwrap()
                .files;
            assert!(
                parts
                    .iter()
                    .any(|part| fs::read(part).unwrap() == b"second, cropped")
            );
            f.engine
                .record_outcome(&segment, DeliveryOutcome::Delivered);
            assert!(f.engine.folders()[0].pending.is_empty());

            // Once sent, a later edit to it isn't.
            f.save("photo.png", "third");
            assert_eq!(f.take(), []);
        }
    }

    #[test]
    fn a_document_an_earlier_version_renamed_and_edited_at_once_still_goes() {
        for now in [long_note(2) + "more\n", "short\n".to_owned()] {
            let mut f = NoteFolder::new("one\n");
            f.save("draft.md", &long_note(2));
            f.save("beside.md", "beside\n");
            // It kept the first bytes' hash with the new size and time.
            f.rename("draft.md", "final.md");
            f.look();
            fs::write(f.folder.join("final.md"), &now).unwrap();
            let changed_ms = f.clock.now_ms();
            set_mtime_ms(&f.folder.join("final.md"), changed_ms);
            let file = f.engine.ledger.folders[0]
                .files
                .get_mut("final.md")
                .unwrap();
            file.size_bytes = now.len() as u64;
            file.mtime_ns = i128::from(changed_ms) * 1_000_000;
            // A change to a file that has since gone was left too.
            let mut gone = f.engine.folders()[0].pending[0].clone();
            gone.id.push('x');
            gone.rel_path = "gone.md".to_owned();
            f.engine.ledger.folders[0].pending.push(gone);
            f.engine.save().unwrap();
            f.reopen();
            f.look();
            let text = (now.len() < 100).then_some(now.as_str());
            let mut went = f.take();
            went.sort();
            assert_eq!(
                went,
                [
                    sent("added", "beside.md", Some("beside\n")),
                    sent("added", "final.md", text)
                ]
            );
            assert!(f.engine.folders()[0].pending.is_empty());
        }
    }

    #[test]
    fn a_new_note_goes_after_the_removal_of_any_file_with_its_name() {
        for older_copy in [false, true] {
            let mut f = NoteFolder::new("one\n");
            fs::write(f.folder.join("b.md"), b"\xff\xfe not utf-8").unwrap();
            set_mtime_ms(&f.folder.join("b.md"), f.clock.now_ms());
            f.look();
            assert_eq!(f.take(), [sent("added", "b.md", None)]);
            let saved = f.clock.now_ms();
            fs::remove_file(f.folder.join("b.md")).unwrap();
            f.look();
            f.next_window();
            let saved = if older_copy { saved } else { f.clock.now_ms() };
            f.save_at("b.md", "new\n", saved);
            assert_eq!(
                f.take(),
                [
                    sent("removed", "b.md", None),
                    sent("added", "b.md", Some("new\n"))
                ]
            );
        }
    }

    #[test]
    fn a_renamed_document_cut_down_to_a_note_goes_after_its_rename() {
        let mut f = NoteFolder::new("one\n");
        f.save("draft.md", &long_note(2));
        f.take();
        f.rename("draft.md", "final.md");
        f.look();
        f.next_window();
        f.save("final.md", "short\n");
        f.next_window();
        // Only the first upload goes before the note is deleted.
        let first = f.engine.next_delivery(false).unwrap();
        assert_eq!(first.events[0].verb, ActivityVerb::Renamed);
        f.engine.record_outcome(&first, DeliveryOutcome::Delivered);
        fs::remove_file(f.folder.join("final.md")).unwrap();
        f.look();
        assert_eq!(f.take(), [sent("removed", "final.md", None)]);
    }

    #[test]
    fn only_names_a_note_can_have_are_remembered() {
        let mut f = NoteFolder::new("one\n");
        f.save("report.pdf", "%PDF");
        f.save("b.TXT", "two\n");
        f.take();
        for name in ["a.md", "b.TXT", "report.pdf"] {
            fs::remove_file(f.folder.join(name)).unwrap();
        }
        f.look();
        f.take();
        let left: Vec<_> = f.engine.folders()[0].left_names.keys().collect();
        assert_eq!(left, ["a.md", "b.TXT"]);
    }

    #[test]
    fn a_note_an_earlier_version_put_back_goes_after_its_removal() {
        for edited_since in [false, true] {
            let mut f = NoteFolder::new("one\n");
            let saved = f.clock.now_ms();
            fs::remove_file(f.folder.join("a.md")).unwrap();
            f.next_window();
            f.look();
            f.save_at("a.md", "older copy\n", saved);
            // It gave the note its own old time.
            let stamp = f.clock.stamp_at(saved);
            for ev in &mut f.engine.ledger.folders[0].pending {
                if ev.verb == ActivityVerb::Added {
                    ev.event_ms = saved;
                    ev.window = stamp.window();
                    ev.window_end_ms = stamp.window_end_ms();
                }
            }
            let mut expected = vec![
                sent("removed", "a.md", None),
                sent("added", "a.md", Some("older copy\n")),
            ];
            if edited_since {
                f.next_window();
                f.save("a.md", "newer\n");
                expected.push(sent("added", "a.md", Some("newer\n")));
            }
            f.next_window();
            f.engine.save().unwrap();
            f.reopen();
            assert_eq!(f.take(), expected);
        }
    }

    #[test]
    fn a_document_an_earlier_version_sent_can_be_cut_back_to_the_note_it_was() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", &long_note(2));
        f.clock.advance_ms(3_700_000);
        f.look();
        assert_eq!(f.take(), [sent("revised", "a.md", None)]);
        let file = f.engine.ledger.folders[0].files.get_mut("a.md").unwrap();
        file.last_note_text = Some("one\n".to_owned());
        f.engine.save().unwrap();
        f.reopen();
        f.save("a.md", "one\n");
        assert_eq!(f.take().last().unwrap().2.as_deref(), Some("one\n"));
    }

    #[test]
    fn a_note_that_became_a_document_and_back_ends_in_the_journal() {
        let mut f = NoteFolder::new("one\n");
        let (short, long) = (long_note(1), long_note(2));
        f.save("a.md", &short);
        f.take();
        f.save("a.md", &long);
        f.clock.advance_ms(3_700_000);
        f.look();
        assert_eq!(f.take(), [sent("revised", "a.md", None)]);
        f.save("a.md", &short);
        assert_eq!(f.take(), [sent("added", "a.md", Some(&short))]);
    }

    #[test]
    fn a_note_deleted_once_it_is_a_document_leaves_the_journal() {
        let mut f = NoteFolder::new("one\n");
        f.rename("a.md", "b.md");
        f.look();
        f.save("b.md", &long_note(2));
        // Something new has its old name, and is gone too before it's sent.
        fs::remove_file(f.folder.join("b.md")).unwrap();
        f.save("a.md", "new\n");
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        assert_eq!(f.take(), [sent("removed", "a.md", None)]);
    }

    #[test]
    fn a_document_goes_after_the_note_it_was() {
        for renamed in [false, true] {
            let mut f = NoteFolder::new("one\n");
            f.save("a.md", "one\ntwo\n");
            f.save("a.md", &long_note(2));
            let name = if renamed { "b.md" } else { "a.md" };
            if renamed {
                f.rename("a.md", "b.md");
                f.look();
            }
            f.clock.advance_ms(3_700_000);
            f.look();
            let went = f.take();
            let changes: Vec<_> = went.iter().map(|(verb, ..)| verb.as_str()).collect();
            assert_eq!(
                changes,
                if renamed {
                    vec!["renamed", "revised"]
                } else {
                    vec!["edited", "revised"]
                }
            );
            assert_eq!(went[0].2.as_deref(), Some("one\ntwo\n"));
            assert_eq!(went[1], sent("revised", name, None));
        }
    }

    #[test]
    fn a_new_note_goes_after_the_removal_of_a_document_with_its_name() {
        let mut f = NoteFolder::new("one\n");
        f.save("a.md", &long_note(2));
        f.clock.advance_ms(3_700_000);
        f.look();
        f.take();
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.next_window();
        f.save("a.md", "new\n");
        assert_eq!(
            f.take(),
            [
                sent("removed", "a.md", None),
                sent("added", "a.md", Some("new\n"))
            ]
        );
    }

    #[test]
    fn a_note_deleted_and_put_back_ends_in_the_journal() {
        let mut f = NoteFolder::new("A\n");
        fs::remove_file(f.folder.join("a.md")).unwrap();
        f.look();
        f.next_window();
        f.save("a.md", "A\n");
        assert_eq!(
            f.take(),
            [
                sent("removed", "a.md", None),
                sent("added", "a.md", Some("A\n"))
            ]
        );
    }

    #[test]
    fn incomplete_listing_never_counts_missing_files_as_deleted() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let folder = tmp.path().join("Shared");
        let locked_sub = folder.join("locked");
        fs::create_dir_all(&locked_sub).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();

        let note = folder.join("note.md");
        let sub_note = locked_sub.join("inside.md");
        fs::write(&note, "top").unwrap();
        fs::write(&sub_note, "nested").unwrap();
        set_mtime_ms(&note, t0 + 1_000);
        set_mtime_ms(&sub_note, t0 + 2_000);
        engine.scan_all();
        clock.advance_ms(310_000);
        let first = engine.next_delivery(false).unwrap();
        assert_eq!(first.events.len(), 2);
        engine.record_outcome(&first, DeliveryOutcome::Delivered);

        // Make subdirectory unreadable so the walk is incomplete; also remove
        // `note.md` while unreadable. Because listing is incomplete, neither
        // file may emit a `removed` event until a complete listing succeeds.
        fs::set_permissions(&locked_sub, fs::Permissions::from_mode(0o000)).unwrap();
        // Skip assertion if running as root where mode 0o000 is still readable.
        if fs::read_dir(&locked_sub).is_err() {
            fs::remove_file(&note).unwrap();
            clock.advance_ms(10_000);
            engine.scan_all();
            clock.advance_ms(310_000);
            assert!(engine.next_delivery(false).is_none());
            assert!(engine.folders()[0].cant_read > 0);
        }
        // Restore permissions so tempdir cleanup succeeds.
        fs::set_permissions(&locked_sub, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn changes_made_while_app_was_off_are_picked_up_after_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let folder = tmp.path().join("Docs");
        fs::create_dir_all(&folder).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        {
            let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
            let id = engine.begin_setup(&folder, None).unwrap();
            engine.confirm_folder(&id, Span::Today).unwrap();

            let initial = folder.join("one.md");
            fs::write(&initial, "first").unwrap();
            set_mtime_ms(&initial, t0 + 1_000);
            engine.scan_all();
            clock.advance_ms(310_000);
            let seg = engine.next_delivery(false).unwrap();
            engine.record_outcome(&seg, DeliveryOutcome::Delivered);
        }

        // App is closed. Owner creates a second file while app is off.
        let offline_file = folder.join("two.md");
        fs::write(&offline_file, "created while off").unwrap();
        set_mtime_ms(&offline_file, clock.now_ms() + 5_000);

        // App starts again later, scans, and delivers the missed file.
        clock.advance_ms(320_000);
        let mut reopened = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        reopened.scan_all();
        let seg = reopened.next_delivery(false).unwrap();
        assert_eq!(seg.events.len(), 1);
        assert_eq!(seg.events[0].rel_path, "two.md");
        assert_eq!(
            solstone_vault::Stamp::new(seg.events[0].event_ms, seg.events[0].offset_s).window(),
            seg.window
        );
    }

    #[test]
    fn refused_content_falls_back_to_details_only_and_increments_counter() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let folder = tmp.path().join("Drop");
        fs::create_dir_all(&folder).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();

        let bad_pdf = folder.join("corrupt.pdf");
        fs::write(&bad_pdf, b"not a valid pdf").unwrap();
        set_mtime_ms(&bad_pdf, t0 + 2_000);
        engine.scan_all();
        clock.advance_ms(310_000);

        let seg = engine.next_delivery(false).unwrap();
        assert_eq!(seg.content_files.len(), 1);
        engine.record_outcome(
            &seg,
            DeliveryOutcome::Refused(BTreeSet::from([seg.events[0].id.clone()])),
        );
        assert_eq!(engine.folders()[0].fallback_to_details, 1);

        // Next delivery sends metadata-only (no companion content part).
        let retry_seg = engine.next_delivery(false).unwrap();
        assert_eq!(retry_seg.events.len(), 1);
        assert_eq!(retry_seg.events[0].delivery, DeliveryMode::MetadataOnly);
        assert!(retry_seg.content_files.is_empty());
    }

    #[test]
    fn unmounted_fuse_mountpoint_does_not_emit_removed_for_tracked_files() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mountpoint = tmp.path().join("CloudDrive");
        fs::create_dir_all(&mountpoint).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&mountpoint, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();

        let doc = mountpoint.join("report.pdf");
        fs::write(&doc, b"%PDF-1.4 sample").unwrap();
        set_mtime_ms(&doc, t0 + 1_000);
        engine.scan_all();
        clock.advance_ms(310_000);
        let seg = engine.next_delivery(false).unwrap();
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);

        // Simulate a pre-upgrade ledger entry from a mounted FUSE filesystem
        // (recorded with `limited_mount = true` before mountpoint identity fields
        // existed), then cleanly unmounted so the mountpoint directory is now
        // empty on the local parent filesystem.
        engine.ledger.folders[0].limited_mount = true;
        engine.ledger.folders[0].root_is_mountpoint = None;
        engine.ledger.folders[0].root_fs_type = None;
        fs::remove_file(&doc).unwrap();

        clock.advance_ms(10_000);
        engine.scan_all();
        clock.advance_ms(310_000);

        assert!(
            engine.next_delivery(false).is_none(),
            "cleanly unmounted mountpoint must not emit Removed for tracked files"
        );
        assert!(
            engine.ledger.folders[0].files.contains_key("report.pdf"),
            "tracked file must remain in ledger while mount is down"
        );
        assert_eq!(
            engine.ledger.folders[0].attention,
            Some(FolderAttention::Unmounted)
        );
    }

    fn synthetic_walk_file(
        rel_path: &str,
        size_bytes: u64,
        modified_ms: i64,
        resident: bool,
        ino: u64,
    ) -> WalkedFile {
        WalkedFile {
            resident,
            rel_path: rel_path.to_owned(),
            inode: Some((if resident { 38 } else { 125 }, ino)),
            lasting_id: Some((ino, 1)),
            size_bytes,
            mtime_ns: i128::from(modified_ms) * 1_000_000,
            exact_mtime_ns: i128::from(modified_ms) * 1_000_000,
            metadata: PlatformMetadata {
                size_bytes,
                modified_ms,
                created_ms: None,
                extension: extension_lower(Path::new(rel_path)),
                mime: None,
                origin_url: None,
                referrer_url: None,
                origin_domain: None,
            },
            is_screenshot: false,
        }
    }

    fn fuse_walk(files: Vec<WalkedFile>, root_is_mountpoint: bool) -> WalkOutcome {
        WalkOutcome {
            limited_mount: true,
            root_is_mountpoint,
            root_fs_type: Some(0x6573_5546),
            root_resident: false,
            seen_dirs: BTreeSet::new(),
            mounted_subdirs: BTreeSet::new(),
            files,
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        }
    }

    #[cfg(feature = "glow")]
    #[test]
    fn glow_folder_filter_keeps_adjacent_and_manual_files() {
        let tmp = tempfile::tempdir().unwrap();
        let glow = tmp.path().join("glow");
        fs::create_dir(&glow).unwrap();
        fs::write(glow.join("visibility"), b"[[4000,9000]]").unwrap();
        let engine = Engine::open(
            tmp.path().join("folders"),
            tmp.path().to_owned(),
            TestClock::new(12000, 0),
        );
        for local in [true, false] {
            let files = [
                ("before", 3000),
                ("inside", 5000),
                ("photo", 5000),
                ("after", 11000),
            ]
            .into_iter()
            .map(|(name, ms)| {
                let mut f = synthetic_walk_file(name, 300, ms, local, 1);
                f.is_screenshot = name != "photo";
                f
            })
            .collect();
            let kept = engine.without_glow(tmp.path(), fuse_walk(files, !local));
            assert_eq!(
                kept.files
                    .iter()
                    .map(|f| f.rel_path.as_str())
                    .collect::<Vec<_>>(),
                ["before", "photo", "after"]
            );
        }
    }

    #[test]
    fn mounted_root_unmount_sets_unmounted_preserves_files_and_recovers_on_remount() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mount = tmp.path().join("GDrive");
        fs::create_dir_all(&mount).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&mount, None).unwrap();

        let files = vec![synthetic_walk_file(
            "archive.bin",
            128,
            t0 + 1_000,
            false,
            11,
        )];
        engine
            .confirm_folder_from_walk(&id, Span::Today, fuse_walk(files.clone(), true))
            .unwrap();
        clock.advance_ms(310_000);
        let mut checks = HashMap::new();
        checks.insert("archive.bin".into(), FileCheck::File { resident: false });
        let plan = engine.peek_delivery_check(false).unwrap();
        let seg = engine
            .build_delivery_with_checks(false, &plan.folder_id, plan.window, &checks)
            .unwrap();
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);

        // Clean unmount: directory still exists on parent btrfs, empty, not a mountpoint.
        let unmounted = WalkOutcome {
            limited_mount: false,
            root_is_mountpoint: false,
            root_fs_type: Some(0x9123_683e),
            root_resident: true,
            seen_dirs: BTreeSet::new(),
            mounted_subdirs: BTreeSet::new(),
            files: Vec::new(),
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        };
        clock.advance_ms(10_000);
        engine.apply_walk(&id, Ok(unmounted.clone()));
        assert_eq!(
            engine.folders()[0].attention,
            Some(FolderAttention::Unmounted)
        );
        assert!(engine.folders()[0].files.contains_key("archive.bin"));
        assert!(engine.folders()[0].pending.is_empty());
        assert_eq!(engine.folders()[0].root_is_mountpoint, Some(true));
        assert_eq!(engine.folders()[0].root_fs_type, Some(0x6573_5546));

        // Second scan while still unmounted keeps protection intact.
        clock.advance_ms(10_000);
        engine.apply_walk(&id, Ok(unmounted));
        assert_eq!(
            engine.folders()[0].attention,
            Some(FolderAttention::Unmounted)
        );
        assert!(engine.folders()[0].files.contains_key("archive.bin"));
        assert!(engine.folders()[0].pending.is_empty());

        // Remounted cleanly: clears attention without spurious re-uploads.
        clock.advance_ms(10_000);
        engine.apply_walk(&id, Ok(fuse_walk(files, true)));
        assert_eq!(engine.folders()[0].attention, None);
        assert!(engine.folders()[0].files.contains_key("archive.bin"));
        assert!(engine.folders()[0].pending.is_empty());

        // Also protect a subfolder inside a FUSE mount (`root_is_mountpoint == false`,
        // `root_fs_type == FUSE`) if the parent mount drops to a local empty dir.
        let sub = tmp.path().join("SubInMount");
        fs::create_dir_all(&sub).unwrap();
        let sub_id = engine.begin_setup(&sub, None).unwrap();
        engine
            .confirm_folder_from_walk(
                &sub_id,
                Span::Today,
                fuse_walk(
                    vec![synthetic_walk_file("data.bin", 64, t0 + 1_000, false, 22)],
                    false,
                ),
            )
            .unwrap();
        engine.apply_walk(
            &sub_id,
            Ok(WalkOutcome {
                limited_mount: false,
                root_is_mountpoint: false,
                root_fs_type: Some(0x9123_683e),
                root_resident: true,
                seen_dirs: BTreeSet::new(),
                mounted_subdirs: BTreeSet::new(),
                files: Vec::new(),
                unreadable: 0,
                deferred_partials: 0,
                complete: true,
                ..WalkOutcome::default()
            }),
        );
        let sub_folder = engine.folders().iter().find(|f| f.id == sub_id).unwrap();
        assert_eq!(sub_folder.attention, Some(FolderAttention::Unmounted));
        assert!(sub_folder.files.contains_key("data.bin"));
    }

    #[test]
    fn unmounted_submount_preserves_submount_files_without_affecting_local_files() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Work");
        fs::create_dir_all(root.join("Drive")).unwrap();
        let local_file = root.join("local.md");
        fs::write(&local_file, "local note").unwrap();

        let t0: i64 = 1_795_689_600_000;
        set_mtime_ms(&local_file, t0 + 1_000);
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();

        let initial_walk = WalkOutcome {
            limited_mount: true,
            root_is_mountpoint: false,
            root_fs_type: Some(0xef53),
            root_resident: true,
            seen_dirs: BTreeSet::from(["Drive".to_owned()]),
            mounted_subdirs: BTreeSet::from(["Drive".to_owned()]),
            files: vec![
                synthetic_walk_file("local.md", 10, t0 + 1_000, true, 1),
                synthetic_walk_file("Drive/remote.bin", 50, t0 + 1_000, false, 2),
            ],
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        };
        engine
            .confirm_folder_from_walk(&id, Span::Today, initial_walk)
            .unwrap();
        clock.advance_ms(310_000);
        let plan = engine.peek_delivery_check(false).unwrap();
        let mut checks = HashMap::new();
        checks.insert("local.md".into(), FileCheck::File { resident: true });
        checks.insert(
            "Drive/remote.bin".into(),
            FileCheck::File { resident: false },
        );
        let seg = engine
            .build_delivery_with_checks(false, &plan.folder_id, plan.window, &checks)
            .unwrap();
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);

        // Submount `Drive` cleanly unmounts while a new local file is added.
        let local_two = root.join("local2.md");
        fs::write(&local_two, "second note").unwrap();
        set_mtime_ms(&local_two, clock.now_ms() - 5_000);
        let after_unmount = WalkOutcome {
            limited_mount: false,
            root_is_mountpoint: false,
            root_fs_type: Some(0xef53),
            root_resident: true,
            seen_dirs: BTreeSet::from(["Drive".to_owned()]),
            mounted_subdirs: BTreeSet::new(),
            files: vec![
                synthetic_walk_file("local.md", 10, t0 + 1_000, true, 1),
                synthetic_walk_file("local2.md", 11, clock.now_ms() - 5_000, true, 3),
            ],
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        };
        engine.apply_walk(&id, Ok(after_unmount));
        let folder = &engine.folders()[0];
        assert_eq!(folder.attention, None);
        assert!(folder.files.contains_key("Drive/remote.bin"));
        assert!(folder.mounted_subdirs.contains("Drive"));
        assert!(
            folder
                .pending
                .iter()
                .all(|e| e.verb != ActivityVerb::Removed)
        );
        assert!(folder.pending.iter().any(|e| e.rel_path == "local2.md"));
    }

    #[test]
    fn remote_mount_default_off_never_plans_reads_and_reports_waiting_counts() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&mount, None).unwrap();

        let walk = fuse_walk(
            vec![
                synthetic_walk_file("note.md", 1_000, t0 + 2_000, false, 1),
                synthetic_walk_file("doc.pdf", 4_000, t0 + 4_000, false, 2),
                synthetic_walk_file("old.pdf", 2_000, t0 - 2 * DAY_MS, false, 3),
                synthetic_walk_file(
                    "huge.pdf",
                    super::super::types::MAX_CONTENT_BYTES + 1,
                    t0 + 3_000,
                    false,
                    4,
                ),
                synthetic_walk_file("archive.bin", 10_000, t0 + 3_000, false, 5),
            ],
            true,
        );

        // Default OFF: preview separates waiting mount content from immediate details-only.
        let (preview_off, items_off) = engine
            .preview_from_walk(&id, Span::Today, Ok(walk.clone()))
            .unwrap();
        assert_eq!(preview_off.mount_content_items, 2);
        assert_eq!(preview_off.mount_content_bytes, 5_000);
        assert_eq!(preview_off.content_items, 0);
        assert_eq!(preview_off.metadata_only_items, 2);
        assert_eq!(preview_off.total_items, 2);
        assert!(items_off.iter().all(|i| !i.has_content));

        // Confirm while OFF: details-only queue immediately; eligible content waits with 0 reads.
        engine
            .confirm_folder_from_walk(&id, Span::Today, walk.clone())
            .unwrap();
        assert_eq!(engine.folders()[0].mount_waiting, 2);
        assert_eq!(engine.folders()[0].mount_waiting_bytes, 5_000);
        assert!(engine.folders()[0].files["old.pdf"].excluded_before_span);
        assert!(
            engine.folders()[0]
                .pending
                .iter()
                .any(|e| e.rel_path == "archive.bin")
        );
        assert!(
            engine.folders()[0]
                .pending
                .iter()
                .any(|e| e.rel_path == "huge.pdf")
        );
        assert!(
            engine
                .plan_mount_reads(false, HostReadConditions::default())
                .items
                .is_empty(),
            "must never plan reads while owner choice is off"
        );

        // Turn ON: preview includes them, and plan schedules ONLY eligible files newest first.
        assert!(engine.set_read_mount_contents(&id, true));
        let (preview_on, _) = engine
            .preview_from_walk(&id, Span::Today, Ok(walk))
            .unwrap();
        assert_eq!(preview_on.mount_content_items, 2);
        assert_eq!(preview_on.content_items, 2);
        assert_eq!(preview_on.content_bytes, 5_000);

        let plan = engine.plan_mount_reads(false, HostReadConditions::default());
        let planned_paths: Vec<&str> = plan
            .items
            .iter()
            .map(|i| i.candidate.rel_path.as_str())
            .collect();
        assert_eq!(planned_paths, vec!["doc.pdf", "note.md"]);
    }

    #[test]
    fn remote_mount_respects_kinds_and_holds_and_deletes_staged_copy_after_delivery() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&mount, None).unwrap();
        engine.set_read_mount_contents(&id, true);

        let walk = fuse_walk(
            vec![
                synthetic_walk_file("doc.pdf", 16, t0 + 3_000, false, 1),
                synthetic_walk_file("note.md", 11, t0 + 2_000, false, 2),
                synthetic_walk_file("data.json", 14, t0 + 1_000, false, 3),
            ],
            true,
        );
        let mut sup = SupportedList::default();
        sup.transcript_extensions.insert("json".into());
        engine.set_supported_list(sup);
        engine
            .confirm_folder_from_walk(&id, Span::Today, walk)
            .unwrap();

        // Pause, sleep, metered, power saver all hold mount reads cleanly.
        assert!(
            engine
                .plan_mount_reads(true, HostReadConditions::default())
                .items
                .is_empty()
        );
        for (cond, expected) in [
            (
                HostReadConditions {
                    sleeping: true,
                    ..Default::default()
                },
                MountHoldReason::Sleeping,
            ),
            (
                HostReadConditions {
                    metered: true,
                    ..Default::default()
                },
                MountHoldReason::Metered,
            ),
            (
                HostReadConditions {
                    power_saver: true,
                    ..Default::default()
                },
                MountHoldReason::PowerSaver,
            ),
        ] {
            assert!(engine.plan_mount_reads(false, cond).items.is_empty());
            let doc = engine.document_with_conditions(
                Vec::new(),
                super::super::types::FacetsAvailability::Ready,
                false,
                true,
                false,
                Some(true),
                cond,
            );
            assert_eq!(doc.folders[0].mount_hold, Some(expected));
        }

        // Folder pause also holds reads.
        assert!(engine.pause_folder(&id));
        assert!(
            engine
                .plan_mount_reads(false, HostReadConditions::default())
                .items
                .is_empty()
        );
        assert!(engine.resume_folder(&id));

        // Execute staged reads for doc.pdf, note.md, and ordinary data.json.
        let plan = engine.plan_mount_reads(false, HostReadConditions::default());
        assert_eq!(plan.items.len(), 3);
        let mut pdf_stage = None;
        for item in plan.items {
            fs::create_dir_all(item.stage_path.parent().unwrap()).unwrap();
            let bytes: &[u8] = match item.candidate.rel_path.as_str() {
                "doc.pdf" => b"%PDF-1.4 payload",
                "note.md" => b"hello world",
                _ => br#"{"plain":true}"#,
            };
            fs::write(&item.stage_path, bytes).unwrap();
            let staged = StagedRead {
                size_bytes: bytes.len() as u64,
                mtime_ns: item.candidate.mtime_ns,
                content_hash: sha256_hex(bytes),
                is_gnome_screenshot: false,
            };
            if item.candidate.rel_path == "doc.pdf" {
                pdf_stage = Some(item.stage_path.clone());
            }
            assert!(engine.record_mount_read_success(
                &item.folder_id,
                &item.candidate,
                item.stage_file_name,
                &item.stage_path,
                staged,
            ));
            if item.candidate.rel_path != "doc.pdf" {
                assert!(
                    !item.stage_path.exists(),
                    "notes and non-content files must delete staged copy immediately"
                );
            }
        }
        let pdf_stage = pdf_stage.unwrap();
        assert!(pdf_stage.exists());

        // Deliver segment with non-resident file checks: content preserved via staged_path,
        // and staged copy deleted immediately on journal acknowledgment.
        clock.advance_ms(310_000);
        let check_plan = engine.peek_delivery_check(false).unwrap();
        let checks: HashMap<String, FileCheck> = check_plan
            .paths
            .iter()
            .map(|p| (p.clone(), FileCheck::File { resident: false }))
            .collect();
        let seg = engine
            .build_delivery_with_checks(false, &check_plan.folder_id, check_plan.window, &checks)
            .unwrap();
        let pdf_part = seg
            .content_files
            .iter()
            .find(|c| c.rel_path == "doc.pdf")
            .unwrap();
        assert_eq!(pdf_part.staged_path.as_deref(), Some(pdf_stage.as_path()));
        let note_part = seg
            .content_files
            .iter()
            .find(|c| c.rel_path == "note.md")
            .unwrap();
        assert_eq!(note_part.note_payload.as_deref(), Some("hello world"));
        assert!(note_part.staged_path.is_none());

        engine.record_outcome(&seg, DeliveryOutcome::Delivered);
        assert!(
            !pdf_stage.exists(),
            "staged copy must be removed as soon as journal acknowledges delivery"
        );

        // Turning off a kind immediately drops matching candidates.
        let kinds = FolderKinds {
            documents: false,
            ..Default::default()
        };
        let next_walk = fuse_walk(
            vec![synthetic_walk_file(
                "later.pdf",
                20,
                clock.now_ms() - 5_000,
                false,
                9,
            )],
            true,
        );
        engine.apply_walk(&id, Ok(next_walk));
        assert_eq!(engine.folders()[0].mount_waiting, 1);
        engine.set_kinds(&id, kinds);
        assert_eq!(engine.folders()[0].mount_waiting, 0);
    }

    #[test]
    fn remote_mount_batches_newest_first_with_cadence_and_failure_set_aside() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 60_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&mount, None).unwrap();
        engine.set_read_mount_contents(&id, true);

        let files: Vec<WalkedFile> = (1..=20u64)
            .map(|i| {
                synthetic_walk_file(
                    &format!("doc-{i:02}.pdf"),
                    1_024,
                    t0 + (i as i64) * 1_000,
                    false,
                    i,
                )
            })
            .collect();
        engine
            .confirm_folder_from_walk(&id, Span::Today, fuse_walk(files, true))
            .unwrap();

        // Batch 1 capped at MAX_MOUNT_READS_PER_CHECK (16), newest first.
        let batch1 = engine.plan_mount_reads(false, HostReadConditions::default());
        assert_eq!(batch1.items.len(), MAX_MOUNT_READS_PER_CHECK);
        assert_eq!(batch1.items[0].candidate.rel_path, "doc-20.pdf");
        assert_eq!(batch1.items[15].candidate.rel_path, "doc-05.pdf");

        // Record failure on doc-20.pdf: folder backs off 2 min, file set aside 30 min.
        engine.record_mount_read_failure(&id, "doc-20.pdf", true);
        let backed_off = engine.plan_mount_reads(false, HostReadConditions::default());
        assert!(backed_off.items.is_empty());
        assert_eq!(backed_off.next_delay_ms, Some(MOUNT_FAILURE_BACKOFF_MS));

        // After 2-min backoff elapses, doc-19..doc-04 plan while doc-20 stays set aside.
        clock.advance_ms(MOUNT_FAILURE_BACKOFF_MS);
        let after_backoff = engine.plan_mount_reads(false, HostReadConditions::default());
        assert_eq!(after_backoff.items.len(), MAX_MOUNT_READS_PER_CHECK);
        assert_eq!(after_backoff.items[0].candidate.rel_path, "doc-19.pdf");
        assert!(
            after_backoff
                .items
                .iter()
                .all(|i| i.candidate.rel_path != "doc-20.pdf")
        );

        // Completing a batch imposes the 10 s cadence before the next batch.
        engine.mark_mount_batch_finished(std::slice::from_ref(&id));
        let paced = engine.plan_mount_reads(false, HostReadConditions::default());
        assert!(paced.items.is_empty());
        assert_eq!(paced.next_delay_ms, Some(MOUNT_BATCH_CADENCE_MS));

        // After 30-min set-aside elapses, doc-20 becomes eligible again.
        clock.advance_ms(MOUNT_FILE_SET_ASIDE_MS);
        let retry_bad = engine.plan_mount_reads(false, HostReadConditions::default());
        assert_eq!(retry_bad.items[0].candidate.rel_path, "doc-20.pdf");
    }

    #[test]
    fn a_look_that_stops_keeps_what_is_waiting_in_a_network_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();
        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 60_000, 0);
        let mut engine = Engine::open(tmp.path().join("state"), tmp.path().into(), clock);
        let id = engine.begin_setup(&mount, None).unwrap();
        engine.set_read_mount_contents(&id, true);
        let walk = || {
            let file = |i: u64| {
                synthetic_walk_file(&format!("doc-{i}.pdf"), 1_024, t0 + i as i64, false, i)
            };
            fuse_walk((1..=3).map(file).collect(), true)
        };
        engine
            .confirm_folder_from_walk(&id, Span::Today, walk())
            .unwrap();
        engine.record_mount_read_failure(&id, "doc-3.pdf", true);
        let waiting = engine.folders()[0].mount_candidates.clone();
        assert_eq!(waiting.len(), 3);

        engine.set_called_away(Arc::new(|| CalledAway {
            command: true,
            quitting: false,
        }));
        engine.apply_walk(&id, Ok(walk()));
        assert_eq!(engine.folders()[0].mount_candidates, waiting);
    }

    #[test]
    fn a_second_mount_read_keeps_the_arrival_and_replaces_the_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();
        let start = 1_795_689_600_000;
        let clock = TestClock::new(start, 0);
        let mut engine = Engine::open(
            tmp.path().join("state"),
            tmp.path().to_path_buf(),
            clock.clone(),
        );
        let id = engine.begin_setup(&mount, None).unwrap();
        engine.set_read_mount_contents(&id, true);
        engine
            .confirm_folder_from_walk(&id, Span::All, fuse_walk(vec![], true))
            .unwrap();
        for (version, bytes) in [b"%PDF-1.4 v01", b"%PDF-1.4 v02"].iter().enumerate() {
            clock.advance_ms(10_000);
            let file = synthetic_walk_file(
                "spec.pdf",
                12,
                start - 86_400_000 + version as i64 * 1_000,
                false,
                1,
            );
            engine.apply_walk(&id, Ok(fuse_walk(vec![file], true)));
            let item = engine
                .plan_mount_reads(false, HostReadConditions::default())
                .items
                .remove(0);
            fs::create_dir_all(item.stage_path.parent().unwrap()).unwrap();
            fs::write(&item.stage_path, bytes).unwrap();
            let hash = sha256_hex(*bytes);
            assert!(engine.record_mount_read_success(
                &id,
                &item.candidate,
                item.stage_file_name,
                &item.stage_path,
                StagedRead {
                    size_bytes: 12,
                    mtime_ns: item.candidate.mtime_ns,
                    content_hash: hash.clone(),
                    is_gnome_screenshot: false,
                }
            ));
            engine.mark_mount_batch_finished(std::slice::from_ref(&id));
            let pending = &engine.folders()[0].pending;
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].event_ms, start + 10_000);
            assert_eq!(pending[0].already_there, Some(false));
            assert_eq!(pending[0].content_hash, Some(hash));
        }
    }

    #[test]
    fn remote_mount_document_revision_waits_for_one_hour_cooldown_before_reading() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&mount, None).unwrap();
        engine.set_read_mount_contents(&id, true);

        engine
            .confirm_folder_from_walk(
                &id,
                Span::Today,
                fuse_walk(
                    vec![synthetic_walk_file("spec.pdf", 12, t0 + 1_000, false, 1)],
                    true,
                ),
            )
            .unwrap();
        let item = engine
            .plan_mount_reads(false, HostReadConditions::default())
            .items
            .remove(0);
        fs::create_dir_all(item.stage_path.parent().unwrap()).unwrap();
        fs::write(&item.stage_path, b"%PDF-1.4 v01").unwrap();
        engine.record_mount_read_success(
            &item.folder_id,
            &item.candidate,
            item.stage_file_name,
            &item.stage_path,
            StagedRead {
                size_bytes: 12,
                mtime_ns: item.candidate.mtime_ns,
                content_hash: sha256_hex(b"%PDF-1.4 v01"),
                is_gnome_screenshot: false,
            },
        );
        clock.advance_ms(310_000);
        let plan = engine.peek_delivery_check(false).unwrap();
        let checks = HashMap::from([("spec.pdf".into(), FileCheck::File { resident: false })]);
        let seg = engine
            .build_delivery_with_checks(false, &plan.folder_id, plan.window, &checks)
            .unwrap();
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);

        // Modified at t_edit; 10 minutes later, cooldown has NOT elapsed so 0 reads planned.
        let t_edit = clock.now_ms();
        clock.advance_ms(10 * 60 * 1_000);
        let edited_walk = fuse_walk(
            vec![synthetic_walk_file("spec.pdf", 18, t_edit, false, 1)],
            true,
        );
        engine.apply_walk(&id, Ok(edited_walk.clone()));
        assert_eq!(engine.folders()[0].mount_waiting, 0);

        // After 61 minutes, cooldown has elapsed so revision candidate queues for read.
        clock.advance_ms(51 * 60 * 1_000);
        engine.apply_walk(&id, Ok(edited_walk));
        assert_eq!(engine.folders()[0].mount_waiting, 1);
        assert!(engine.folders()[0].mount_candidates[0].is_revision);
    }

    #[test]
    fn confirm_folder_from_walk_preserves_downed_submount_identity() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("HomeDocs");
        fs::create_dir_all(&root).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();

        let mounted_walk = WalkOutcome {
            limited_mount: true,
            root_is_mountpoint: false,
            root_fs_type: Some(0xef53),
            root_resident: true,
            seen_dirs: BTreeSet::from(["cloud".to_owned()]),
            mounted_subdirs: BTreeSet::from(["cloud".to_owned()]),
            files: vec![synthetic_walk_file(
                "cloud/notes.bin",
                16,
                t0 + 1_000,
                false,
                1,
            )],
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        };
        engine
            .confirm_folder_from_walk(&id, Span::Today, mounted_walk)
            .unwrap();
        clock.advance_ms(310_000);
        let plan = engine.peek_delivery_check(false).unwrap();
        let checks = HashMap::from([(
            "cloud/notes.bin".into(),
            FileCheck::File { resident: false },
        )]);
        let seg = engine
            .build_delivery_with_checks(false, &plan.folder_id, plan.window, &checks)
            .unwrap();
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);

        // Bring in older files while submount `cloud` is temporarily unmounted (empty dir).
        let unmounted_walk = WalkOutcome {
            limited_mount: false,
            root_is_mountpoint: false,
            root_fs_type: Some(0xef53),
            root_resident: true,
            seen_dirs: BTreeSet::from(["cloud".to_owned()]),
            mounted_subdirs: BTreeSet::new(),
            files: Vec::new(),
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        };
        engine
            .confirm_folder_from_walk(&id, Span::Last30Days, unmounted_walk.clone())
            .unwrap();
        assert!(engine.folders()[0].mounted_subdirs.contains("cloud"));
        assert!(engine.folders()[0].limited_mount);

        // Subsequent walk while still unmounted must NOT emit Removed for cloud/notes.bin.
        engine.apply_walk(&id, Ok(unmounted_walk));
        assert!(
            engine.folders()[0]
                .pending
                .iter()
                .all(|ev| ev.verb != ActivityVerb::Removed),
            "downed submount must remain protected after bring-in-older confirm"
        );
        assert!(engine.folders()[0].files.contains_key("cloud/notes.bin"));
    }

    #[test]
    fn modified_delivered_remote_file_reclassified_ignore_does_not_reread_loop() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&mount, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                notes: true,
                documents: false,
                transcripts: false,
                screenshots: false,
                photos: false,
                other: false,
            },
        );
        engine.set_read_mount_contents(&id, true);

        engine
            .confirm_folder_from_walk(
                &id,
                Span::Today,
                fuse_walk(
                    vec![synthetic_walk_file("draft.txt", 11, t0 + 1_000, false, 1)],
                    true,
                ),
            )
            .unwrap();
        let item = engine
            .plan_mount_reads(false, HostReadConditions::default())
            .items
            .remove(0);
        fs::create_dir_all(item.stage_path.parent().unwrap()).unwrap();
        fs::write(&item.stage_path, b"short prose").unwrap();
        engine.record_mount_read_success(
            &item.folder_id,
            &item.candidate,
            item.stage_file_name,
            &item.stage_path,
            StagedRead {
                size_bytes: 11,
                mtime_ns: item.candidate.mtime_ns,
                content_hash: sha256_hex(b"short prose"),
                is_gnome_screenshot: false,
            },
        );
        clock.advance_ms(310_000);
        let plan = engine.peek_delivery_check(false).unwrap();
        let checks = HashMap::from([("draft.txt".into(), FileCheck::File { resident: false })]);
        let seg = engine
            .build_delivery_with_checks(false, &plan.folder_id, plan.window, &checks)
            .unwrap();
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);

        // File becomes binary (invalid UTF-8) under max_note_bytes: could_be_content
        // still returns true for .txt, then classify_file classifies it as Other -> Ignore.
        let t_edit = clock.now_ms();
        clock.advance_ms(5_000);
        let bin_bytes = vec![0xFFu8, 0xFE, 0x00, 0x01, 0x80, 0x90, 0xA0, 0xB0];
        let bin_size = bin_bytes.len() as u64;
        let edited = fuse_walk(
            vec![synthetic_walk_file("draft.txt", bin_size, t_edit, false, 1)],
            true,
        );
        engine.apply_walk(&id, Ok(edited.clone()));
        let item2 = engine
            .plan_mount_reads(false, HostReadConditions::default())
            .items
            .remove(0);
        fs::create_dir_all(item2.stage_path.parent().unwrap()).unwrap();
        fs::write(&item2.stage_path, &bin_bytes).unwrap();
        engine.record_mount_read_success(
            &item2.folder_id,
            &item2.candidate,
            item2.stage_file_name,
            &item2.stage_path,
            StagedRead {
                size_bytes: bin_size,
                mtime_ns: item2.candidate.mtime_ns,
                content_hash: sha256_hex(&bin_bytes),
                is_gnome_screenshot: false,
            },
        );
        assert!(engine.folders()[0].files["draft.txt"].delivered_to_journal);
        assert_eq!(engine.folders()[0].files["draft.txt"].size_bytes, bin_size);

        // Next walk with identical (size, mtime) must NOT re-queue draft.txt.
        engine.apply_walk(&id, Ok(edited));
        assert_eq!(engine.folders()[0].mount_waiting, 0);
    }

    #[test]
    fn delivered_remote_photo_does_not_reread_and_md_document_honors_cooldown() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&mount, None).unwrap();
        engine.set_read_mount_contents(&id, true);

        let large_md = engine.supported_list().max_note_bytes + 1;
        engine
            .confirm_folder_from_walk(
                &id,
                Span::Today,
                fuse_walk(
                    vec![
                        synthetic_walk_file("pic.jpg", 20, t0 + 1_000, false, 1),
                        synthetic_walk_file("book.md", large_md, t0 + 2_000, false, 2),
                    ],
                    true,
                ),
            )
            .unwrap();
        for item in engine
            .plan_mount_reads(false, HostReadConditions::default())
            .items
        {
            fs::create_dir_all(item.stage_path.parent().unwrap()).unwrap();
            let bytes = if item.candidate.rel_path == "pic.jpg" {
                b"jpeg-bytes-v1-000000".to_vec()
            } else {
                vec![b'x'; large_md as usize]
            };
            fs::write(&item.stage_path, &bytes).unwrap();
            engine.record_mount_read_success(
                &item.folder_id,
                &item.candidate,
                item.stage_file_name,
                &item.stage_path,
                StagedRead {
                    size_bytes: bytes.len() as u64,
                    mtime_ns: item.candidate.mtime_ns,
                    content_hash: sha256_hex(&bytes),
                    is_gnome_screenshot: false,
                },
            );
        }
        clock.advance_ms(310_000);
        let plan = engine.peek_delivery_check(false).unwrap();
        let checks = HashMap::from([
            ("pic.jpg".into(), FileCheck::File { resident: false }),
            ("book.md".into(), FileCheck::File { resident: false }),
        ]);
        let seg = engine
            .build_delivery_with_checks(false, &plan.folder_id, plan.window, &checks)
            .unwrap();
        engine.record_outcome(&seg, DeliveryOutcome::Delivered);
        assert_eq!(engine.folders()[0].files["pic.jpg"].kind, FileKind::Photo);
        assert_eq!(
            engine.folders()[0].files["book.md"].kind,
            FileKind::Document
        );

        // Both files touched; 10 min later pic.jpg is skipped (mode: once) and
        // book.md (now shrunk to 10 KB) STILL honors 1-hour Document cooldown!
        let t_edit = clock.now_ms();
        clock.advance_ms(10 * 60 * 1_000);
        let edited = fuse_walk(
            vec![
                synthetic_walk_file("pic.jpg", 24, t_edit, false, 1),
                synthetic_walk_file("book.md", 10_000, t_edit, false, 2),
            ],
            true,
        );
        engine.apply_walk(&id, Ok(edited.clone()));
        assert_eq!(engine.folders()[0].mount_waiting, 0);
        assert_eq!(engine.folders()[0].files["pic.jpg"].size_bytes, 24);

        // After 61 minutes, only book.md queues as a revision; pic.jpg never re-reads.
        clock.advance_ms(51 * 60 * 1_000);
        engine.apply_walk(&id, Ok(edited));
        assert_eq!(engine.folders()[0].mount_waiting, 1);
        assert_eq!(engine.folders()[0].mount_candidates[0].rel_path, "book.md");
        assert!(engine.folders()[0].mount_candidates[0].is_revision);
    }

    #[test]
    fn unread_network_files_are_kept_back_until_they_are_read_or_turned_off() {
        let tmp = tempfile::tempdir().unwrap();
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(
            tmp.path().join("state"),
            tmp.path().to_path_buf(),
            clock.clone(),
        );
        let id = engine.begin_setup(&mount, None).unwrap();
        engine.set_read_mount_contents(&id, true);
        engine
            .confirm_folder_from_walk(
                &id,
                Span::Today,
                fuse_walk(
                    vec![synthetic_walk_file("unread.pdf", 20, t0 + 1_000, false, 1)],
                    true,
                ),
            )
            .unwrap();
        // A journal that needs an update: nothing is counted, and the file is still here.
        let snapshot = engine.waiting_snapshot(Some(false));
        assert_eq!(snapshot.sealed_waiting(clock.now_ms()), 0);
        assert!(snapshot.holds_back(clock.now_ms()));
        // A failed read is tried again, so it stays kept back.
        engine.record_mount_read_failure(&id, "unread.pdf", false);
        assert!(
            engine
                .waiting_snapshot(Some(true))
                .holds_back(clock.now_ms())
        );
        assert!(engine.turn_off_folder(&id));
        assert!(
            !engine
                .waiting_snapshot(Some(true))
                .holds_back(clock.now_ms())
        );
    }

    /// A network folder with reading on, as it was set up and after the app starts again.
    struct Drive {
        tmp: tempfile::TempDir,
        clock: Arc<TestClock>,
        engine: Engine,
        id: String,
    }

    impl Drive {
        const T0: i64 = 1_795_689_600_000;

        fn with(names: &[&str]) -> Self {
            let tmp = tempfile::tempdir().unwrap();
            fs::create_dir_all(tmp.path().join("Cloud")).unwrap();
            let clock = TestClock::new(Self::T0 + 10_000, 0);
            let mut engine = Self::open(tmp.path(), &clock);
            let id = engine.begin_setup(&tmp.path().join("Cloud"), None).unwrap();
            engine.set_read_mount_contents(&id, true);
            engine
                .confirm_folder_from_walk(&id, Span::Today, Self::look_at(names))
                .unwrap();
            Self {
                tmp,
                clock,
                engine,
                id,
            }
        }

        fn open(root: &Path, clock: &Arc<TestClock>) -> Engine {
            Engine::open(root.join("state"), root.to_path_buf(), clock.clone())
        }

        fn look_at(names: &[&str]) -> WalkOutcome {
            let files = names
                .iter()
                .zip(1..)
                .map(|(name, ino)| synthetic_walk_file(name, 20, Self::T0 + 1_000, false, ino));
            fuse_walk(files.collect(), true)
        }

        /// The directory the drive was mounted on, with nothing mounted there.
        fn gone() -> WalkOutcome {
            WalkOutcome {
                root_resident: true,
                complete: true,
                ..WalkOutcome::default()
            }
        }

        fn restart(&mut self) {
            self.engine = Self::open(self.tmp.path(), &self.clock);
        }

        fn look(&mut self, walk: WalkOutcome) {
            self.clock.advance_ms(5_000);
            self.engine.apply_walk(&self.id, Ok(walk));
        }

        fn read(&mut self, name: &str) {
            assert!(self.take(name, false));
        }

        fn take(&mut self, name: &str, is_gnome_screenshot: bool) -> bool {
            let folder = &self.engine.folders()[0];
            let candidate = folder
                .mount_candidates
                .iter()
                .find(|cand| cand.rel_path == name)
                .unwrap()
                .clone();
            let staged = self.tmp.path().join("staged.bin");
            fs::write(&staged, b"12345678901234567890").unwrap();
            self.engine.record_mount_read_success(
                &self.id,
                &candidate,
                "staged.bin".into(),
                &staged,
                StagedRead {
                    size_bytes: 20,
                    mtime_ns: candidate.mtime_ns,
                    content_hash: sha256_hex(b"12345678901234567890"),
                    is_gnome_screenshot,
                },
            )
        }

        /// Whether unread files are kept back, now and if the app started again.
        fn holds_unread(&self) -> bool {
            let held = self.engine.waiting_snapshot(Some(true)).held_unread;
            let restarted = Self::open(self.tmp.path(), &self.clock);
            assert_eq!(
                restarted.waiting_snapshot(Some(true)).held_unread,
                held,
                "the saved list says the same"
            );
            held
        }
    }

    #[test]
    fn unread_network_files_stay_kept_back_while_the_drive_is_away_and_after_a_restart() {
        let mut drive = Drive::with(&["unread.pdf"]);
        assert!(drive.holds_unread());

        // The drive drops, and the directory it was mounted on is still there.
        drive.look(Drive::gone());
        assert!(drive.holds_unread(), "the drive is away");
        drive.restart();
        assert!(drive.holds_unread(), "and nothing has looked since");
        drive.look(Drive::gone());
        assert!(drive.holds_unread(), "and it is still away");
        for error in [
            ListingError::Missing,
            ListingError::Incomplete(io::Error::other("timed out")),
        ] {
            drive.engine.apply_walk(&drive.id, Err(error));
            assert!(drive.holds_unread());
        }

        // It comes back with the file still there, then with the file gone.
        drive.look(Drive::look_at(&["unread.pdf"]));
        assert!(drive.holds_unread());
        drive.look(Drive::look_at(&[]));
        assert!(!drive.holds_unread(), "a whole look found nothing unread");
    }

    #[test]
    fn unread_network_files_a_look_could_not_see_stay_kept_back() {
        // A directory that can't be read, and a drive inside the folder that dropped.
        let unreadable = || WalkOutcome {
            complete: false,
            unreadable: 1,
            unreachable_prefixes: BTreeSet::from(["inner".to_owned()]),
            ..Drive::look_at(&["top.pdf"])
        };
        let dropped = || WalkOutcome {
            seen_dirs: BTreeSet::from(["inner".to_owned()]),
            ..Drive::look_at(&["top.pdf"])
        };
        let whole = |names| WalkOutcome {
            seen_dirs: BTreeSet::from(["inner".to_owned()]),
            mounted_subdirs: BTreeSet::from(["inner".to_owned()]),
            ..Drive::look_at(names)
        };
        for partial in [&unreadable as &dyn Fn() -> WalkOutcome, &dropped] {
            let mut drive = Drive::with(&["top.pdf", "inner/deep.pdf"]);
            drive.look(whole(&["top.pdf", "inner/deep.pdf"]));
            drive.look(partial());
            drive.read("top.pdf");
            drive.look(partial());
            assert!(drive.holds_unread(), "inner/deep.pdf is still there");
            drive.restart();
            drive.look(partial());
            assert!(drive.holds_unread());
            drive.look(whole(&["top.pdf"]));
            assert!(!drive.holds_unread());

            // What a look never saw there is never waited for, so a directory that always
            // fails doesn't keep the rest from finishing.
            let mut drive = Drive::with(&["top.pdf"]);
            drive.look(partial());
            assert!(drive.holds_unread());
            drive.read("top.pdf");
            assert!(!drive.holds_unread());
            drive.look(partial());
            assert!(!drive.holds_unread());
        }

        // A file being written isn't read until it settles.
        let mut drive = Drive::with(&["unread.pdf"]);
        let now_ms = drive.clock.now_ms() + 5_000;
        drive.look(fuse_walk(
            vec![synthetic_walk_file("unread.pdf", 30, now_ms, false, 1)],
            true,
        ));
        assert!(drive.holds_unread());
    }

    #[test]
    fn unread_network_files_stop_being_kept_back_once_they_are_read_or_let_go() {
        type LetGo = fn(&mut Drive);
        let ways: [(&str, LetGo); 7] = [
            ("every file is read", |drive| {
                drive.look(Drive::look_at(&["a.pdf", "b.pdf"]));
                drive.read("a.pdf");
                assert!(drive.holds_unread(), "b.pdf is still to read");
                drive.read("b.pdf");
            }),
            ("a look finds none unread", |drive| {
                drive.look(Drive::look_at(&[]));
            }),
            ("reading is turned off", |drive| {
                assert!(drive.engine.set_read_mount_contents(&drive.id, false));
            }),
            ("the folder is turned off", |drive| {
                assert!(drive.engine.turn_off_folder(&drive.id));
            }),
            ("the folder is removed", |drive| {
                assert!(drive.engine.remove_folder(&drive.id));
            }),
            ("the folder is somewhere else", |drive| {
                let moved = drive.tmp.path().join("Moved");
                fs::create_dir_all(&moved).unwrap();
                drive.engine.repoint_folder(&drive.id, &moved).unwrap();
            }),
            ("those files are left out", |drive| {
                let kinds = FolderKinds {
                    documents: false,
                    ..FolderKinds::default()
                };
                assert!(drive.engine.set_kinds(&drive.id, kinds));
            }),
        ];
        for (way, let_go) in ways {
            // From the saved list alone, with the drive away.
            let mut drive = Drive::with(&["a.pdf", "b.pdf"]);
            drive.look(Drive::gone());
            drive.restart();
            assert!(drive.holds_unread());
            let_go(&mut drive);
            assert!(!drive.holds_unread(), "{way}");
        }

        // Set up again: the folder itself is kept back until then, and after that only what
        // is still unread is.
        for (names, held) in [(&[] as &[&str], false), (&["a.pdf"], true)] {
            let mut drive = Drive::with(&["a.pdf"]);
            drive.look(Drive::gone());
            drive.engine.restart_setup();
            let snapshot = drive.engine.waiting_snapshot(Some(true));
            assert!(snapshot.awaiting_setup && !snapshot.held_unread);
            drive
                .engine
                .confirm_folder_from_walk(&drive.id, Span::Today, Drive::look_at(names))
                .unwrap();
            assert_eq!(drive.holds_unread(), held);
            assert!(!drive.engine.waiting_snapshot(Some(true)).awaiting_setup);
        }

        // Reading turned on again while the drive is away: they are still unread.
        let mut drive = Drive::with(&["a.pdf"]);
        drive.look(Drive::gone());
        drive.engine.set_read_mount_contents(&drive.id, false);
        drive.restart();
        assert!(!drive.holds_unread());
        drive.engine.set_read_mount_contents(&drive.id, true);
        assert!(drive.holds_unread());
    }

    #[cfg(feature = "glow")]
    #[test]
    fn a_network_screenshot_that_shows_glow_is_read_once_and_not_kept_back() {
        let mut drive = Drive::with(&["shot.png"]);
        fs::create_dir(drive.tmp.path().join("glow")).unwrap();
        let visibility = drive.tmp.path().join("glow/visibility");
        // Nothing can say when glow showed, so this may be one to send.
        fs::write(&visibility, b"{").unwrap();
        drive.take("shot.png", true);
        assert!(drive.holds_unread());
        drive.look(Drive::look_at(&["shot.png"]));
        assert!(drive.holds_unread());

        fs::write(&visibility, format!("[[{},null]]", Drive::T0)).unwrap();
        drive.take("shot.png", true);
        assert!(!drive.holds_unread(), "it will never be sent");
        for _ in 0..2 {
            drive.look(Drive::look_at(&["shot.png"]));
            assert!(!drive.holds_unread(), "and isn't read again");
            drive.restart();
        }
        let folder = &drive.engine.folders()[0];
        assert!(folder.mount_candidates.is_empty() && folder.pending.is_empty());
    }

    #[test]
    fn unread_network_photos_are_let_go_when_only_their_details_will_go() {
        let mut drive = Drive::with(&["photo.jpg", "unread.pdf"]);
        let kinds = FolderKinds {
            screenshots: false,
            ..FolderKinds::default()
        };
        drive.engine.set_kinds(&drive.id, kinds);
        let listing = Drive::look_at(&["photo.jpg", "unread.pdf"]);
        assert!(
            drive
                .engine
                .set_photo_path_with_listing(&drive.id, true, false, Some(listing))
        );
        drive.look(Drive::gone());
        drive.restart();
        let unread = |drive: &Drive| {
            let names = &drive.engine.folders()[0].mount_unread;
            names.iter().cloned().collect::<Vec<_>>()
        };
        assert_eq!(unread(&drive), ["photo.jpg", "unread.pdf"]);
        drive.engine.set_journal_lists_folder_photos(Some(true));
        assert_eq!(unread(&drive), ["unread.pdf"]);
        drive.restart();
        assert_eq!(unread(&drive), ["unread.pdf"], "and it is saved");
    }

    #[test]
    fn a_saved_list_without_unread_network_files_is_the_same_as_before() {
        let drive = Drive::with(&["unread.pdf"]);
        let path = drive.tmp.path().join("state").join(LEDGER_FILE);
        let mut saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let folder = saved["folders"][0].as_object_mut().unwrap();
        assert_eq!(
            folder.remove("mount_unread"),
            Some(serde_json::json!(["unread.pdf"]))
        );
        // As an earlier version saved it: it loads, and saving it adds nothing.
        let ledger: Ledger = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(serde_json::to_value(&ledger).unwrap(), saved);
    }

    #[test]
    fn a_returning_folder_waiting_for_setup_is_kept_back_and_a_new_one_is_not() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("Notes");
        fs::create_dir_all(&folder).unwrap();

        let clock = TestClock::new(1_795_689_600_000, 0);
        let mut engine = Engine::open(
            tmp.path().join("state"),
            tmp.path().to_path_buf(),
            clock.clone(),
        );
        let held = |engine: &Engine| {
            engine
                .waiting_snapshot(Some(true))
                .holds_back(clock.now_ms())
        };
        let id = engine.begin_setup(&folder, None).unwrap();
        assert!(!held(&engine), "first setup has promised nothing");
        engine.confirm_folder(&id, Span::Today).unwrap();
        assert!(!held(&engine));
        // Paired again with nothing queued: the folder isn't looked at until it is set up.
        engine.restart_setup();
        assert_eq!(
            engine
                .waiting_snapshot(Some(true))
                .sealed_waiting(clock.now_ms()),
            0
        );
        assert!(held(&engine));
        engine.confirm_folder(&id, Span::Today).unwrap();
        assert!(!held(&engine));
    }

    #[test]
    fn all_set_aside_mount_candidates_surface_backoff_hold() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let mount = tmp.path().join("Cloud");
        fs::create_dir_all(&mount).unwrap();

        let t0: i64 = 1_795_689_600_000;
        let clock = TestClock::new(t0 + 10_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&mount, None).unwrap();
        engine.set_read_mount_contents(&id, true);
        engine
            .confirm_folder_from_walk(
                &id,
                Span::Today,
                fuse_walk(
                    vec![synthetic_walk_file("bad.pdf", 20, t0 + 1_000, false, 1)],
                    true,
                ),
            )
            .unwrap();
        engine.record_mount_read_failure(&id, "bad.pdf", true);

        // After 2-min folder backoff expires, the lone file is still set aside for 28 min.
        clock.advance_ms(MOUNT_FAILURE_BACKOFF_MS + 1_000);
        let doc = engine.document_with_conditions(
            Vec::new(),
            super::super::types::FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
            HostReadConditions::default(),
        );
        assert_eq!(doc.folders[0].mount_hold, Some(MountHoldReason::Backoff));
    }

    #[test]
    fn open_readonly_preserves_in_flight_mount_stage_files() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let stage_dir = state.join("mount_stage").join("folder-a");
        fs::create_dir_all(&stage_dir).unwrap();
        let in_flight = stage_dir.join("in-flight.bin");
        fs::write(&in_flight, b"partial-copy").unwrap();

        let clock = TestClock::new(1_795_689_600_000, 0);
        let _ro = Engine::open_readonly(state.clone(), tmp.path().to_path_buf(), clock);
        assert!(
            in_flight.exists(),
            "read-only open must not sweep in-flight mount_stage files"
        );
    }

    #[test]
    fn shared_photo_path_engine_intercepts_inline_reads_renames_mount_pngs_and_omits_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("MixedFolder");
        fs::create_dir_all(root.join("Photos.photoslibrary/originals")).unwrap();

        // Build minimal JPEG bytes with SOF0 (64x48) + SOS + large opaque scan body.
        let mut jpeg = vec![
            0xff, 0xd8, 0xff, 0xc0, 0x00, 0x11, 8, 0x00, 48, 0x00, 64, 3, 1, 0x11, 0, 2, 0x11, 1,
            3, 0x11, 1, 0xff, 0xda, 0x00, 0x0c, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0,
        ];
        jpeg.resize(jpeg.len() + 64 * 1024, 0x55);
        jpeg.extend_from_slice(&[0xff, 0xd9]);

        fs::write(root.join("photo_a.jpg"), &jpeg).unwrap();
        fs::write(root.join("note.md"), b"hello journal").unwrap();
        fs::write(root.join("same_size.txt"), &jpeg).unwrap();
        fs::write(
            root.join("Photos.photoslibrary/originals/secret.jpg"),
            &jpeg,
        )
        .unwrap();

        // Backdate files so they are settled and inside a closed window.
        let old = std::time::SystemTime::now() - Duration::from_secs(600);
        for rel in [
            "photo_a.jpg",
            "note.md",
            "same_size.txt",
            "Photos.photoslibrary/originals/secret.jpg",
        ] {
            fs::File::options()
                .write(true)
                .open(root.join(rel))
                .unwrap()
                .set_modified(old)
                .unwrap();
        }

        let t0: i64 = 1_784_116_800_000; // 2026-07-15T12:00:00Z
        let clock = TestClock::new(t0, 0);

        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let counters = engine.photo_counters();
        let id = engine.begin_setup(&root, None).unwrap();

        // Default keep_originals is omitted from ledger.json.
        let ledger_text = fs::read_to_string(state.join(LEDGER_FILE)).unwrap();
        assert!(!ledger_text.contains("keep_originals"));
        engine.set_keep_originals(&id, true);
        let ledger_on = fs::read_to_string(state.join(LEDGER_FILE)).unwrap();
        assert!(ledger_on.contains("\"keep_originals\": true"));
        engine.set_keep_originals(&id, false);
        let ledger_off = fs::read_to_string(state.join(LEDGER_FILE)).unwrap();
        assert!(!ledger_off.contains("keep_originals"));

        // Walk must exclude `.photoslibrary` package directory entirely.
        let cancel = AtomicBool::new(false);
        let walk = walk_folder_system(&root, &Recents::default(), &cancel).unwrap();
        assert!(
            walk.files
                .iter()
                .all(|f| !f.rel_path.contains(".photoslibrary")),
            "walk must exclude photo-library packages"
        );

        // Preview must count photo_a.jpg under photos with has_content=false and ZERO photo reads.
        let (preview, est_items) = engine
            .preview_from_walk(&id, Span::All, Ok(walk.clone()))
            .unwrap();
        assert_eq!(preview.photos, 1);
        let photo_est = est_items.iter().find(|i| i.path == "photo_a.jpg").unwrap();
        assert!(!photo_est.has_content);
        assert_eq!(counters.snapshot().full_reads, 0);
        assert_eq!(counters.snapshot().original_hashes, 0);

        // Run bounded header probes via SystemPhotoEdge and confirm.
        let edge = local::SystemPhotoEdge::new(Arc::clone(&counters));
        let (probe_root, allow_remote, reqs) = engine
            .plan_photo_metadata_probes(&id, &walk, false, HostReadConditions::default())
            .unwrap();
        assert_eq!(reqs.len(), 1);
        let probes: Vec<PhotoMetadataProbeResult> = reqs
            .into_iter()
            .map(|req| {
                let outcome = solstone_folder_sync::photo_sync::PhotoEdge::inspect_metadata(
                    &edge,
                    &probe_root,
                    &req.rel_path,
                    req.sidecar_path.as_deref(),
                    req.sidecar_state,
                    allow_remote,
                );
                PhotoMetadataProbeResult {
                    request: req,
                    outcome,
                }
            })
            .collect();
        engine
            .confirm_folder_from_walk_with_photo_probes(&id, Span::All, walk, probes, allow_remote)
            .unwrap();

        // Folder stream queued photo_a.jpg as MetadataOnly (no inline hash), note.md as Content.
        let folder = &engine.folders()[0];
        let photo_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "photo_a.jpg")
            .unwrap();
        assert_eq!(photo_ev.kind, FileKind::Photo);
        assert_eq!(photo_ev.delivery, DeliveryMode::MetadataOnly);
        assert!(photo_ev.content_hash.is_none());
        let note_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "note.md")
            .unwrap();
        assert_eq!(note_ev.delivery, DeliveryMode::Content);
        assert_eq!(counters.snapshot().header_reads, 1);
        assert_eq!(counters.snapshot().full_reads, 0);
        assert_eq!(counters.snapshot().original_hashes, 0);

        // Persisted photos/<id>.json must contain ZERO journal/device identity.
        let photo_json =
            fs::read_to_string(state.join(PHOTOS_STATE_DIR).join(format!("{id}.json"))).unwrap();
        assert!(!photo_json.contains("device_cid"));
        assert!(!photo_json.contains("runtime_collection"));
        assert_eq!(engine.photo_state(&id).unwrap().items.len(), 1);

        // Same-size file removal + new same-size photo must NOT trigger rename hash on photo!
        fs::remove_file(root.join("same_size.txt")).unwrap();
        fs::write(root.join("photo_collision.jpg"), &jpeg).unwrap();
        fs::File::options()
            .write(true)
            .open(root.join("photo_collision.jpg"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        let walk2 = walk_folder_system(&root, &Recents::default(), &cancel).unwrap();
        engine.apply_walk_with_photo_probes(&id, Ok(walk2), Vec::new(), false);
        assert_eq!(
            counters.snapshot().full_reads,
            0,
            "same-size rename collision must not read or hash shared-path photos"
        );
        assert_eq!(counters.snapshot().original_hashes, 0);

        // Path 5: mount PNG staged for GNOME check that is NOT a screenshot must drop staged copy
        // and enqueue MetadataOnly (never inline photo content).
        engine.set_read_mount_contents(&id, true);
        let stage_tmp = state.join("mount_stage").join(&id).join("mount_png.bin");
        fs::create_dir_all(stage_tmp.parent().unwrap()).unwrap();
        fs::write(&stage_tmp, b"fake-png-bytes").unwrap();
        let cand = MountCandidate {
            rel_path: "remote_pic.png".into(),
            inode: Some((99, 77)),
            size_bytes: 14,
            mtime_ns: i128::from(t0 - 10_000) * 1_000_000,
            metadata: PlatformMetadata {
                size_bytes: 14,
                modified_ms: t0 - 10_000,
                created_ms: None,
                extension: Some("png".into()),
                mime: Some("image/png".into()),
                origin_url: None,
                referrer_url: None,
                origin_domain: None,
            },
            is_screenshot_from_recents: false,
            is_backfill: false,
            is_revision: false,
        };
        engine.record_mount_read_success(
            &id,
            &cand,
            "mount_png.bin".into(),
            &stage_tmp,
            StagedRead {
                size_bytes: 14,
                mtime_ns: cand.mtime_ns,
                content_hash: sha256_hex(b"fake-png-bytes"),
                is_gnome_screenshot: false,
            },
        );
        assert!(
            !stage_tmp.exists(),
            "non-screenshot mount PNG staged file must be deleted immediately"
        );
        let remote_ev = engine.folders()[0]
            .pending
            .iter()
            .find(|e| e.rel_path == "remote_pic.png")
            .unwrap();
        assert_eq!(remote_ev.kind, FileKind::Photo);
        assert_eq!(remote_ev.delivery, DeliveryMode::MetadataOnly);
        assert!(remote_ev.staged_file.is_none());
    }

    #[test]
    fn photo_wanted_prep_context_respects_backoff_and_scan_readiness_gates() {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, FolderPhotoUpgradeState, PhotoCollectionRef,
            PhotoCollectionState, PhotoCollectionStatus, PhotoDeliveryMode,
        };

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Photos");
        fs::create_dir_all(&root).unwrap();

        let mut jpeg = vec![
            0xff, 0xd8, 0xff, 0xc0, 0x00, 0x11, 8, 0x00, 48, 0x00, 64, 3, 1, 0x11, 0, 2, 0x11, 1,
            3, 0x11, 1, 0xff, 0xda, 0x00, 0x0c, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0,
        ];
        jpeg.resize(jpeg.len() + 4 * 1024, 0x44);
        jpeg.extend_from_slice(&[0xff, 0xd9]);
        fs::write(root.join("shot.jpg"), &jpeg).unwrap();
        let old = std::time::SystemTime::now() - Duration::from_secs(600);
        fs::File::options()
            .write(true)
            .open(root.join("shot.jpg"))
            .unwrap()
            .set_modified(old)
            .unwrap();

        let t0: i64 = 1_784_116_800_000;
        let clock = TestClock::new(t0, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let counters = engine.photo_counters();
        let id = engine.begin_setup(&root, None).unwrap();

        let cancel = AtomicBool::new(false);
        let walk = walk_folder_system(&root, &Recents::default(), &cancel).unwrap();
        let edge = local::SystemPhotoEdge::new(Arc::clone(&counters));
        let (probe_root, allow_remote, reqs) = engine
            .plan_photo_metadata_probes(&id, &walk, false, HostReadConditions::default())
            .unwrap();
        let probes: Vec<PhotoMetadataProbeResult> = reqs
            .into_iter()
            .map(|req| {
                let outcome = solstone_folder_sync::photo_sync::PhotoEdge::inspect_metadata(
                    &edge,
                    &probe_root,
                    &req.rel_path,
                    req.sidecar_path.as_deref(),
                    req.sidecar_state,
                    allow_remote,
                );
                PhotoMetadataProbeResult {
                    request: req,
                    outcome,
                }
            })
            .collect();
        engine
            .confirm_folder_from_walk_with_photo_probes(&id, Span::All, walk, probes, allow_remote)
            .unwrap();

        let cid = engine
            .photo_state(&id)
            .unwrap()
            .items
            .keys()
            .next()
            .unwrap()
            .clone();
        let col = PhotoCollectionRef::Folder {
            device_cid: "dev-cid".to_owned(),
            folder_id: id.clone(),
        };
        let make_status = || PhotoCollectionStatus {
            contract_version: 1,
            collection: col.clone(),
            display_name: "Photos".to_owned(),
            state: PhotoCollectionState::On,
            substate: "ready".to_owned(),
            interpretation: Some(FolderInterpretation::PersonalPhotoCollection),
            keep_originals: false,
            selection_revision: Some("srev-1".to_owned()),
            attention: None,
            device_attention: Vec::new(),
            counts: Default::default(),
            history_estimates: BTreeMap::new(),
            upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
            recognized_export: None,
        };
        let lease = CollectionWantedItem {
            candidate_id: cid.clone(),
            submitter_local_id: Some(cid),
            cloud_id: None,
            relative_path: Some("shot.jpg".to_owned()),
            wanted_revision: "wrev-gate-1".to_owned(),
            selection_revision: "srev-1".to_owned(),
            delivery_mode: PhotoDeliveryMode::Preview512,
            max_edge: Some(512),
            max_bytes: 2 * 1024 * 1024,
            captured_at: None,
            reason_kind: "keep".to_owned(),
            can_report_gone: true,
            lease_expires_at: None,
        };
        engine.record_photo_wanted(
            &id,
            col.clone(),
            Some("srev-1".to_owned()),
            false,
            None,
            vec![lease],
        );

        // 1. Before initial full scan completes (`!scan_completed`): must return None.
        assert!(
            engine
                .photo_wanted_prep_context(&id, false, HostReadConditions::default())
                .is_none(),
            "prep context must be gated while !scan_completed"
        );

        // Complete full scan; pending_initial_range is still set until configure applies.
        engine.mark_photo_full_scan_completed(&id, make_status());
        assert!(
            engine
                .photo_wanted_prep_context(&id, false, HostReadConditions::default())
                .is_none(),
            "prep context must be gated while pending_initial_range awaits configure"
        );

        // Apply configure -> now ready!
        let init_cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(init_cfg.initial_range, Some(RangeSpec::none()));
        assert!(init_cfg.range.is_none());
        assert!(init_cfg.widen_range.is_none());
        assert!(init_cfg.interpretation.is_none());
        assert!(init_cfg.keep_originals.is_none());
        assert!(init_cfg.paused.is_none());
        engine.mark_photo_configure_applied(&id, &init_cfg, make_status());
        assert!(
            engine
                .photo_wanted_prep_context(&id, false, HostReadConditions::default())
                .is_some(),
            "prep context must open once scan_completed && !needs_full_scan && !has_pending_configure"
        );

        // 2. Backoff (`retry_after_ms > now_ms`) blocks prep until clock advances past backoff.
        engine.mark_photo_retry_backoff(&id);
        assert!(
            engine
                .photo_wanted_prep_context(&id, false, HostReadConditions::default())
                .is_none(),
            "prep context must be gated while retry_after_ms > now_ms"
        );
        clock.advance_ms(PHOTO_SCAN_BUSY_BACKOFF_MS + 1);
        assert!(
            engine
                .photo_wanted_prep_context(&id, false, HostReadConditions::default())
                .is_some(),
            "prep context must resume once backoff expires"
        );

        // 3. ScanRestart (`needs_full_scan`) blocks prep until full scan completes again.
        engine.mark_photo_scan_restart(&id);
        assert!(
            engine
                .photo_wanted_prep_context(&id, false, HostReadConditions::default())
                .is_none(),
            "prep context must be gated while needs_full_scan"
        );
        engine.mark_photo_full_scan_completed(&id, make_status());
        assert!(
            engine
                .photo_wanted_prep_context(&id, false, HostReadConditions::default())
                .is_some(),
            "prep context must resume after full scan completes"
        );

        // 4. Setting keep_originals marks keep_originals_dirty -> blocks prep until configure applies.
        engine.set_keep_originals(&id, true);
        assert!(
            engine
                .photo_wanted_prep_context(&id, false, HostReadConditions::default())
                .is_none(),
            "prep context must be gated while keep_originals_dirty after settings change"
        );
        let ko_cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(ko_cfg.keep_originals, Some(true));
        assert!(ko_cfg.initial_range.is_none());
        assert!(ko_cfg.paused.is_none());
        engine.mark_photo_configure_applied(&id, &ko_cfg, make_status());
        assert!(
            engine
                .photo_wanted_prep_context(&id, false, HostReadConditions::default())
                .is_some()
        );
    }

    #[test]
    fn confirm_folder_span_all_never_unlocks_photo_history_or_emits_explicit_range() {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, FolderPhotoUpgradeState, PhotoCollectionRef,
            PhotoCollectionState, PhotoCollectionStatus,
        };

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Trips");
        fs::create_dir_all(&root).unwrap();
        let mut jpeg = vec![
            0xff, 0xd8, 0xff, 0xc0, 0x00, 0x11, 8, 0x00, 48, 0x00, 64, 3, 1, 0x11, 0, 2, 0x11, 1,
            3, 0x11, 1, 0xff, 0xda, 0x00, 0x0c, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0,
        ];
        jpeg.resize(jpeg.len() + 4 * 1024, 0x44);
        jpeg.extend_from_slice(&[0xff, 0xd9]);
        fs::write(root.join("note.md"), b"trip note").unwrap();
        fs::write(root.join("old.jpg"), &jpeg).unwrap();
        let old = std::time::SystemTime::now() - Duration::from_secs(600);
        for rel in ["note.md", "old.jpg"] {
            fs::File::options()
                .write(true)
                .open(root.join(rel))
                .unwrap()
                .set_modified(old)
                .unwrap();
        }

        let clock = TestClock::new(1_784_116_800_000, 0);
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let counters = engine.photo_counters();
        let id = engine.begin_setup(&root, None).unwrap();

        // Owner sets non-default interpretation + keep_originals during SettingUp.
        assert!(
            engine.set_photo_interpretation(&id, FolderInterpretation::PersonalPhotoCollection)
        );
        assert!(engine.set_keep_originals(&id, true));

        // Planning probes during SettingUp MUST NOT eagerly insert into photo_states!
        let cancel = AtomicBool::new(false);
        let walk = walk_folder_system(&root, &Recents::default(), &cancel).unwrap();
        let (probe_root, allow_remote, reqs) = engine
            .plan_photo_metadata_probes(&id, &walk, false, HostReadConditions::default())
            .unwrap();
        assert!(
            engine.photo_state(&id).is_none(),
            "plan_photo_metadata_probes must not eagerly insert photo_states while SettingUp"
        );
        let edge = local::SystemPhotoEdge::new(Arc::clone(&counters));
        let probes: Vec<PhotoMetadataProbeResult> = reqs
            .into_iter()
            .map(|req| {
                let outcome = solstone_folder_sync::photo_sync::PhotoEdge::inspect_metadata(
                    &edge,
                    &probe_root,
                    &req.rel_path,
                    req.sidecar_path.as_deref(),
                    req.sidecar_state,
                    allow_remote,
                );
                PhotoMetadataProbeResult {
                    request: req,
                    outcome,
                }
            })
            .collect();

        engine
            .confirm_folder_from_walk_with_photo_probes(
                &id,
                Span::All,
                walk.clone(),
                probes,
                allow_remote,
            )
            .unwrap();
        let doc = engine.document(
            Vec::new(),
            crate::folders::types::FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(
            !doc.folders[0].photo_history_opted_in,
            "confirm_folder(Span::All) must never set photo_history_opted_in = true"
        );

        let col = PhotoCollectionRef::Folder {
            device_cid: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                .to_owned(),
            folder_id: id.clone(),
        };
        let make_status = |chosen_none: bool, chosen_30d: bool, keep_orig: bool| {
            let mut est = BTreeMap::new();
            est.insert(
                "none".to_owned(),
                CollectionRangeEstimate {
                    covered: chosen_none,
                    ..Default::default()
                },
            );
            est.insert(
                "30d".to_owned(),
                CollectionRangeEstimate {
                    covered: chosen_30d,
                    delta_photos: if chosen_30d { 0 } else { 1 },
                    ..Default::default()
                },
            );
            PhotoCollectionStatus {
                contract_version: 1,
                collection: col.clone(),
                display_name: "Trips".to_owned(),
                state: if chosen_none || chosen_30d {
                    PhotoCollectionState::On
                } else {
                    PhotoCollectionState::SettingUp
                },
                substate: if chosen_none || chosen_30d {
                    "steady".to_owned()
                } else {
                    "choose".to_owned()
                },
                interpretation: Some(FolderInterpretation::PersonalPhotoCollection),
                keep_originals: keep_orig,
                selection_revision: Some("srev-1".to_owned()),
                attention: None,
                device_attention: Vec::new(),
                counts: Default::default(),
                history_estimates: est,
                upgrade_state: if chosen_none || chosen_30d {
                    FolderPhotoUpgradeState::SharedPhotoPathActive
                } else {
                    FolderPhotoUpgradeState::PendingChoice
                },
                recognized_export: None,
            }
        };

        // Full scan carries interpretation + dirty keep_originals=true, with activate=false
        // because brand-new collections have no journal tombstone.
        let (start, batches, _finish) = engine.next_photo_full_scan(&id, "Linux Box").unwrap();
        assert!(!start.activate);
        assert_eq!(
            start.interpretation,
            Some(FolderInterpretation::PersonalPhotoCollection)
        );
        assert_eq!(start.keep_originals, Some(true));
        assert_eq!(batches.len(), 1);
        engine.mark_photo_scan_started(&id, col.clone());
        engine.mark_photo_full_scan_completed(&id, make_status(false, false, true));

        // After scan/start ACK cleared matching setup dirty flags, configure sends ONLY
        // conditional initial_range:"none" — NEVER replaying keep_originals/interpretation
        // over a newer journal edit, and NEVER sending range/widen_range/paused!
        let cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(cfg.initial_range, Some(RangeSpec::none()));
        assert!(cfg.range.is_none());
        assert!(cfg.widen_range.is_none());
        assert!(cfg.interpretation.is_none());
        assert!(cfg.keep_originals.is_none());
        assert!(cfg.paused.is_none());
        engine.mark_photo_configure_applied(&id, &cfg, make_status(true, false, true));
        assert!(engine.next_photo_configure(&id).is_none());

        // Repeating confirm_folder(Span::All) while active NEVER unlocks history or emits configure!
        engine
            .confirm_folder_from_walk_with_photo_probes(
                &id,
                Span::All,
                walk.clone(),
                Vec::new(),
                false,
            )
            .unwrap();
        assert!(engine.next_photo_configure(&id).is_none());
        let doc2 = engine.document(
            Vec::new(),
            crate::folders::types::FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(!doc2.folders[0].photo_history_opted_in);

        // Idempotent SetPhotoPath(enabled=true, include_history=true) preserves items & queues zero range!
        assert!(engine.set_photo_path_with_listing(&id, true, true, None));
        assert_eq!(engine.photo_state(&id).unwrap().items.len(), 1);
        assert!(engine.photo_state(&id).unwrap().scan_completed);
        assert!(engine.next_photo_configure(&id).is_none());

        // Pause -> resume while computer_paused=true emits paused:Some(false) (NEVER Some(true)!).
        assert!(engine.pause_folder(&id));
        let p_cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(p_cfg.paused, Some(true));
        assert!(p_cfg.interpretation.is_none());
        assert!(p_cfg.keep_originals.is_none());
        engine.mark_photo_configure_applied(&id, &p_cfg, make_status(true, false, true));
        assert!(engine.resume_folder(&id));
        let r_cfg = engine.next_photo_configure(&id).unwrap();
        assert_eq!(
            r_cfg.paused,
            Some(false),
            "resume_folder must emit paused=Some(false) regardless of computer_paused"
        );
        engine.mark_photo_configure_applied(&id, &r_cfg, make_status(true, false, true));

        // turn_off -> turn_on (when turn_off already flushed to journal) re-seeds interpretation/keep_originals
        // and resets stale scan_completed/last_status; confirm_folder emits initial_range:"none".
        assert!(engine.turn_off_folder(&id));
        engine.mark_photo_turn_off_completed(&id);
        assert!(engine.turn_on_folder(&id));
        assert!(!engine.photo_state(&id).unwrap().scan_completed);
        assert!(engine.photo_state(&id).unwrap().last_status.is_none());
        assert!(!engine.photo_state(&id).unwrap().keep_originals_dirty);
        assert!(!engine.photo_state(&id).unwrap().interpretation_dirty);
        engine
            .confirm_folder_from_walk_with_photo_probes(
                &id,
                Span::All,
                walk.clone(),
                Vec::new(),
                false,
            )
            .unwrap();
        // Durable activate spend fail-closed check: with prior owner_reactivate_on_full_scan=true
        // persisted on disk, make photos/ read-only so atomic_write_bytes fails ->
        // next_photo_full_scan MUST return None (zero network!), keep pending intent in
        // memory AND on disk across reload, then succeed once writable again!
        {
            use std::os::unix::fs::PermissionsExt as _;
            let photos_dir = state.join(PHOTOS_STATE_DIR);
            let on_disk_before = fs::read_to_string(photos_dir.join(format!("{id}.json"))).unwrap();
            assert!(
                on_disk_before.contains("\"owner_reactivate_on_full_scan\":true")
                    || on_disk_before.contains("\"owner_reactivate_on_full_scan\": true"),
                "prior owner_reactivate_on_full_scan=true must be persisted on disk before fault injection"
            );
            assert!(
                !on_disk_before.contains("\"activate_on_full_scan\""),
                "ambiguous legacy activate_on_full_scan key must not be serialized"
            );
            fs::set_permissions(&photos_dir, fs::Permissions::from_mode(0o500)).unwrap();
            let blocked = engine.next_photo_full_scan(&id, "Linux Box");
            assert!(
                blocked.is_none(),
                "failed durable spend write must return None without emitting scan/start"
            );
            assert!(
                engine
                    .next_photo_status_report(&id, "Linux Box", false)
                    .is_none()
                    && engine.next_photo_configure(&id).is_none()
                    && engine.next_photo_changes(&id).is_empty()
                    && !engine.can_poll_photo_wanted(&id, false),
                "failed durable spend write must keep all photo network producers silent"
            );
            assert!(
                engine.photo_state(&id).unwrap().activate_on_full_scan
                    && engine.photo_state(&id).unwrap().initial_seed_pending
                    && !engine
                        .photo_state(&id)
                        .unwrap()
                        .needs_initial_seed_reconcile,
                "failed durable spend write must restore activate_on_full_scan=true, initial_seed_pending=true, and needs_initial_seed_reconcile=false in memory"
            );
            // Reload from disk while still faulted -> pending activate + initial seed intents preserved!
            let reloaded = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
            assert!(
                reloaded.photo_state(&id).unwrap().activate_on_full_scan
                    && reloaded.photo_state(&id).unwrap().initial_seed_pending
                    && !reloaded
                        .photo_state(&id)
                        .unwrap()
                        .needs_initial_seed_reconcile,
                "reloaded state after failed durable spend must retain activate_on_full_scan=true and initial_seed_pending=true"
            );
            fs::set_permissions(&photos_dir, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let (start_re, _, _) = engine.next_photo_full_scan(&id, "Linux Box").unwrap();
        assert!(
            start_re.activate,
            "explicit turn_on_folder must emit activate: true once after clean durable spend"
        );
        assert!(
            !engine.photo_state(&id).unwrap().activate_on_full_scan
                && !engine.photo_state(&id).unwrap().initial_seed_pending
                && engine
                    .photo_state(&id)
                    .unwrap()
                    .needs_initial_seed_reconcile,
            "activate_on_full_scan and initial_seed_pending must be durably spent before sending scan/start"
        );
        // Verify spent state + reconcile marker are persisted on disk (not only in memory)!
        let reloaded_spent = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        let ps_reloaded = reloaded_spent.photo_state(&id).unwrap();
        assert!(
            !ps_reloaded.activate_on_full_scan
                && !ps_reloaded.initial_seed_pending
                && ps_reloaded.needs_initial_seed_reconcile,
            "reloaded state after clean durable spend must persist spent flags and needs_initial_seed_reconcile=true"
        );
        engine = reloaded_spent;
        engine.set_journal_lists_folder_photos(Some(true));
        // Before status reconciliation, next_photo_full_scan waits for status reconciliation!
        assert!(
            engine.next_photo_full_scan(&id, "Linux Box").is_none(),
            "lost-reply retry must reconcile via status before sending retry scan/start"
        );
        assert!(
            engine
                .next_photo_status_report(&id, "Linux Box", false)
                .is_some(),
            "needs_initial_seed_reconcile must trigger POST .../status"
        );
        // Reconcile against existing collection (first scan/start reached journal, reply dropped) ->
        // retry MUST emit activate: false and omit initial seed fields!
        engine.mark_photo_status_reported(
            &id,
            "authorized".to_owned(),
            None,
            make_status(false, false, true),
        );
        let (start_re_retry, _, _) = engine.next_photo_full_scan(&id, "Linux Box").unwrap();
        assert!(!start_re_retry.activate);
        assert!(start_re_retry.interpretation.is_none());
        assert!(start_re_retry.keep_originals.is_none());
        assert!(start_re_retry.facet.is_none());
        assert_eq!(
            start_re.interpretation,
            Some(FolderInterpretation::PersonalPhotoCollection)
        );
        assert_eq!(start_re.keep_originals, Some(true));
        engine.mark_photo_scan_started(&id, col.clone());
        engine.mark_photo_full_scan_completed(&id, make_status(false, false, true));
        let cfg_re = engine.next_photo_configure(&id).unwrap();
        assert_eq!(cfg_re.initial_range, Some(RangeSpec::none()));
        assert!(cfg_re.range.is_none());
        assert!(cfg_re.interpretation.is_none());
        assert!(cfg_re.keep_originals.is_none());
        engine.mark_photo_configure_applied(&id, &cfg_re, make_status(true, false, true));

        // set_kinds(photos: false -> true) while turn_off is STILL PENDING (offline) does NOT
        // re-dirty interpretation/keep_originals so live H settings aren't overwritten!
        let no_photos = FolderKinds {
            photos: false,
            ..FolderKinds::default()
        };
        assert!(engine.pause_folder(&id));
        assert!(engine.resume_folder(&id));
        assert!(engine.set_kinds(&id, no_photos));
        assert!(engine.pending_photo_turn_offs().contains(&id));
        assert!(engine.set_kinds(&id, FolderKinds::default()));
        assert!(!engine.pending_photo_turn_offs().contains(&id));
        assert!(!engine.photo_state(&id).unwrap().keep_originals_dirty);
        assert!(!engine.photo_state(&id).unwrap().interpretation_dirty);
        assert_eq!(
            engine.photo_state(&id).unwrap().pending_initial_range,
            Some(RangeSpec::none())
        );

        // A resume still waiting when photos were switched off survives a restart.
        engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        assert!(!engine.photo_state(&id).unwrap().initial_seed_pending);
        assert!(!engine.pending_photo_turn_offs().contains(&id));
        engine.scan_all();
        let (start, _, _) = engine.next_photo_full_scan(&id, "Desk").unwrap();
        assert!(start.activate);
        assert!(start.interpretation.is_some());
        assert!(start.keep_originals.is_none() && start.facet.is_none());
        engine.mark_photo_scan_started(&id, col.clone());
        engine.mark_photo_full_scan_completed(&id, make_status(false, true, true));
        let resume = engine.next_photo_configure(&id).unwrap();
        assert_eq!(resume.paused, Some(false));
        assert!(resume.initial_range.is_none() && resume.range.is_none());
        assert!(resume.keep_originals.is_none() && resume.interpretation.is_none());
        assert!(resume.facet.is_none());
        engine.mark_photo_configure_applied(&id, &resume, make_status(false, true, true));

        // repoint_folder_probed resets items, requires walk before full scan, and keeps
        // activate_on_full_scan = false (ordinary repoint is not a photo re-enable).
        let root2 = tmp.path().join("TripsMoved");
        fs::create_dir_all(&root2).unwrap();
        engine.repoint_folder_probed(&id, root2).unwrap();
        let ps_rep = engine.photo_state(&id).unwrap();
        assert!(ps_rep.items.is_empty());
        assert!(ps_rep.needs_full_scan);
        assert!(!ps_rep.activate_on_full_scan);
        assert!(ps_rep.needs_walk_before_full_scan);
        assert_eq!(ps_rep.pending_initial_range, Some(RangeSpec::none()));

        // restart_setup on a paused folder preserves pause_dirty through confirm_folder!
        assert!(engine.pause_folder(&id));
        engine.restart_setup();
        assert!(engine.photo_state(&id).unwrap().pause_dirty);
        let walk2 = WalkOutcome {
            limited_mount: false,
            root_is_mountpoint: false,
            root_fs_type: None,
            root_resident: true,
            seen_dirs: BTreeSet::new(),
            mounted_subdirs: BTreeSet::new(),
            files: Vec::new(),
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        };
        engine
            .confirm_folder_from_walk_with_photo_probes(&id, Span::All, walk2, Vec::new(), false)
            .unwrap();
        assert_eq!(engine.folders()[0].mode, FolderMode::Paused);
        assert!(engine.photo_state(&id).unwrap().pause_dirty);
    }

    /// A confirmed folder with photo choices on, and the journal not asked yet.
    fn opted_in_folder(kinds: FolderKinds) -> (tempfile::TempDir, Arc<TestClock>, Engine, String) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Photos");
        fs::create_dir_all(&root).unwrap();
        let clock = TestClock::new(1_795_689_610_000, 0);
        let state = tmp.path().join("state");
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(&id, kinds);
        engine.set_journal_lists_folder_photos(Some(true));
        engine.confirm_folder(&id, Span::Today).unwrap();
        assert_eq!(engine.folders()[0].photo_path_opted_in, Some(true));
        let engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        (tmp, clock, engine, id)
    }

    fn save_file(tmp: &tempfile::TempDir, clock: &TestClock, name: &str, bytes: &[u8]) {
        let path = tmp.path().join("Photos").join(name);
        fs::write(&path, bytes).unwrap();
        set_mtime_ms(&path, clock.now_ms());
        clock.advance_ms(5_000);
    }

    /// Every file sent so far, and whether its bytes went.
    fn send_all(clock: &TestClock, engine: &mut Engine) -> Vec<(String, bool)> {
        clock.advance_ms(310_000);
        let mut out = Vec::new();
        while let Some(segment) = engine.next_delivery(false) {
            out.extend(segment.events.iter().map(|ev| {
                let has_bytes = segment
                    .content_files
                    .iter()
                    .any(|file| file.event_id == ev.id);
                (ev.rel_path.clone(), has_bytes)
            }));
            engine.record_outcome(&segment, DeliveryOutcome::Delivered);
        }
        out
    }

    #[test]
    fn opted_in_photos_wait_unread_until_the_journal_says_how_they_go() {
        for (listed, photo_bytes_go) in [(true, false), (false, true)] {
            let (tmp, clock, mut engine, _id) = opted_in_folder(FolderKinds::default());
            save_file(&tmp, &clock, "a.jpg", b"jpeg");
            save_file(&tmp, &clock, "a.md", b"note\n");
            engine.scan_all();
            save_file(&tmp, &clock, "a.jpg", b"jpeg, edited");
            engine.scan_all();
            assert_eq!(engine.photo_counters().snapshot(), Default::default());
            assert_eq!(
                send_all(&clock, &mut engine),
                [("a.md".to_owned(), true)],
                "only the photo waits"
            );
            assert_eq!(engine.folders()[0].pending.len(), 1);

            engine.set_journal_lists_folder_photos(Some(listed));
            engine.scan_all();
            assert_eq!(
                send_all(&clock, &mut engine),
                [("a.jpg".to_owned(), photo_bytes_go)]
            );
        }

        // A folder that never chose this sends its photos whatever is known.
        for listed in [None, Some(false), Some(true)] {
            let (tmp, clock, mut engine, _id) = opted_in_folder(FolderKinds::default());
            engine.ledger.folders[0].photo_path_opted_in = None;
            engine.set_journal_lists_folder_photos(listed);
            save_file(&tmp, &clock, "a.jpg", b"jpeg");
            engine.scan_all();
            assert_eq!(send_all(&clock, &mut engine), [("a.jpg".to_owned(), true)]);
        }
    }

    #[test]
    fn opting_in_changes_photos_that_are_already_waiting() {
        let (tmp, clock, mut engine, id) = opted_in_folder(FolderKinds::default());
        engine.ledger.folders[0].photo_path_opted_in = None;
        engine.set_journal_lists_folder_photos(Some(true));
        save_file(&tmp, &clock, "a.jpg", b"jpeg");
        engine.scan_all();
        assert_eq!(
            engine.ledger.folders[0].pending[0].delivery,
            DeliveryMode::Content
        );
        assert!(engine.set_photo_path(&id, true, false));
        assert_eq!(send_all(&clock, &mut engine), [("a.jpg".to_owned(), false)]);
    }

    /// The photos a look would ask about, which are the ones not held out.
    fn new_photos(engine: &mut Engine, id: &str, walk: &WalkOutcome) -> Vec<String> {
        let probes = engine
            .plan_photo_metadata_probes(id, walk, false, HostReadConditions::default())
            .map(|(_, _, probes)| probes)
            .unwrap_or_default();
        probes.into_iter().map(|probe| probe.rel_path).collect()
    }

    #[test]
    fn photos_already_there_stay_held_out_when_opt_in_cant_list_the_whole_folder() {
        let look = |names: &[(&str, u64)], complete: bool| WalkOutcome {
            root_resident: true,
            complete,
            files: names
                .iter()
                .map(|(name, ino)| synthetic_walk_file(name, 20, 1_795_689_600_000, true, *ino))
                .collect(),
            ..WalkOutcome::default()
        };
        let with_mount = |mounted: bool| WalkOutcome {
            seen_dirs: BTreeSet::from(["disk".to_owned()]),
            mounted_subdirs: mounted.then(|| "disk".to_owned()).into_iter().collect(),
            ..look(&[("a.jpg", 1)], true)
        };
        let unmounted_root = WalkOutcome {
            root_is_mountpoint: false,
            ..look(&[], true)
        };
        let listings = [
            None,
            Some(look(&[("a.jpg", 1)], false)),
            Some(with_mount(false)),
            Some(unmounted_root),
        ];
        for (case, listing) in listings.into_iter().enumerate() {
            let (tmp, clock, mut engine, id) = opted_in_folder(FolderKinds::default());
            engine.set_journal_lists_folder_photos(Some(true));
            engine.set_photo_path(&id, false, false);
            engine.ledger.folders[0].mounted_subdirs = BTreeSet::from(["disk".to_owned()]);
            engine.ledger.folders[0].root_is_mountpoint = Some(case == 3);
            assert!(engine.set_photo_path_with_listing(&id, true, false, listing));

            // Still can't see all of it, then can. Nothing there by then is new.
            let mut engine = Engine::open(
                tmp.path().join("state"),
                tmp.path().to_path_buf(),
                clock.clone(),
            );
            engine.set_journal_lists_folder_photos(Some(true));
            let mut partial = look(&[("a.jpg", 1), ("b.jpg", 2)], false);
            partial.root_is_mountpoint = case == 3;
            assert_eq!(
                new_photos(&mut engine, &id, &partial),
                [""; 0],
                "case {case}"
            );
            engine.apply_walk(&id, Ok(partial));
            let mut whole = with_mount(true);
            whole.root_is_mountpoint = case == 3;
            whole.files = look(&[("a.jpg", 1), ("b.jpg", 2), ("disk/c.jpg", 3)], true).files;
            engine.apply_walk(&id, Ok(whole.clone()));
            let doc_state = engine.photo_state(&id).unwrap();
            assert!(doc_state.has_held_out_photo_history());
            assert!(!doc_state.inventory_owed);

            // The mount goes away, then its folder too, and it comes back: its photo is
            // still an old one.
            let mut down = whole.clone();
            down.mounted_subdirs.clear();
            down.files.pop();
            engine.apply_walk(&id, Ok(down.clone()));
            down.seen_dirs.clear();
            engine.apply_walk(&id, Ok(down.clone()));
            engine.apply_walk(&id, Ok(down));
            whole.files.extend(look(&[("new.jpg", 4)], true).files);
            assert_eq!(
                new_photos(&mut engine, &id, &whole),
                ["new.jpg"],
                "case {case}"
            );
        }
    }

    #[test]
    fn a_complete_opt_in_listing_brings_in_the_next_photo_even_offline() {
        let (tmp, clock, mut engine, id) = opted_in_folder(FolderKinds::default());
        engine.set_photo_path(&id, false, false);
        save_file(&tmp, &clock, "old.jpg", b"jpeg");
        let list = |engine: &Engine| {
            walk_folder_system(
                &engine.folders()[0].path,
                &engine.load_recents(),
                &AtomicBool::new(false),
            )
            .unwrap()
        };
        let listing = list(&engine);
        assert!(engine.set_photo_path_with_listing(&id, true, false, Some(listing)));
        assert!(!engine.photo_state(&id).unwrap().inventory_owed);

        // While the journal can't be asked, a rename is still followed.
        let root = tmp.path().join("Photos");
        fs::rename(root.join("old.jpg"), root.join("moved.jpg")).unwrap();
        engine.scan_all();
        save_file(&tmp, &clock, "old.jpg", b"another");
        engine.scan_all();
        engine.set_journal_lists_folder_photos(Some(true));
        let walk = list(&engine);
        assert_eq!(new_photos(&mut engine, &id, &walk), ["old.jpg"]);
    }

    #[test]
    fn lost_photo_state_holds_out_what_is_there_and_keeps_its_bytes() {
        for corrupt in [false, true] {
            let (tmp, clock, _, id) = opted_in_folder(FolderKinds::default());
            let state = tmp.path().join("state");
            let path = photo_state_path(&state, &id).unwrap();
            assert!(path.exists());
            if corrupt {
                fs::write(&path, b"{\"schema\": 99}").unwrap();
            } else {
                fs::remove_file(&path).unwrap();
            }
            save_file(&tmp, &clock, "old.jpg", b"jpeg");
            for _ in 0..2 {
                let mut engine =
                    Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
                engine.set_journal_lists_folder_photos(Some(true));
                engine.scan_all();
                assert!(
                    engine
                        .photo_state(&id)
                        .unwrap()
                        .is_pre_opt_in_excluded("old.jpg")
                );
            }
            let kept = fs::read(unread_photo_state_path(&path)).ok();
            assert_eq!(kept, corrupt.then(|| b"{\"schema\": 99}".to_vec()));

            let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
            assert!(engine.scan_older_photo_history(&id));
            assert!(
                !engine
                    .photo_state(&id)
                    .unwrap()
                    .has_held_out_photo_history()
            );
            engine.set_photo_path(&id, false, false);
            assert!(!unread_photo_state_path(&path).exists());
        }
    }

    #[test]
    fn photo_state_that_cant_be_read_just_now_is_left_alone_until_it_can() {
        let (tmp, clock, _, id) = opted_in_folder(FolderKinds::default());
        let state = tmp.path().join("state");
        let path = photo_state_path(&state, &id).unwrap();
        let aside = tmp.path().join("kept.json");
        let open = || {
            let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
            engine.set_journal_lists_folder_photos(Some(true));
            engine
        };
        // A folder where the file should be can't be read as one, whoever asks.
        fs::rename(&path, &aside).unwrap();
        fs::create_dir(&path).unwrap();
        let mut engine = open();
        save_file(&tmp, &clock, "new.jpg", b"jpeg");
        save_file(&tmp, &clock, "a.md", b"note\n");
        engine.scan_all();
        engine.scan_all();
        assert!(engine.photo_state(&id).is_none());
        assert_eq!(send_all(&clock, &mut engine), [("a.md".to_owned(), true)]);
        assert!(path.is_dir() && !unread_photo_state_path(&path).exists());

        fs::remove_dir(&path).unwrap();
        fs::rename(&aside, &path).unwrap();
        let walk = walk_folder_system(
            &engine.folders()[0].path,
            &engine.load_recents(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(new_photos(&mut engine, &id, &walk), ["new.jpg"]);
        engine.scan_all();
        assert!(
            !engine
                .photo_state(&id)
                .unwrap()
                .has_held_out_photo_history()
        );
        assert_eq!(
            send_all(&clock, &mut engine),
            [("new.jpg".to_owned(), false)]
        );

        // A new choice doesn't wait for it.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let mut engine = open();
        assert!(engine.set_keep_originals(&id, true));
        assert!(engine.photo_state(&id).unwrap().inventory_owed);
        assert!(path.is_file() && unread_photo_state_path(&path).is_dir());
    }

    #[test]
    fn a_status_snapshot_leaves_damaged_photo_state_where_it_is() {
        let (tmp, clock, _, id) = opted_in_folder(FolderKinds::default());
        let state = tmp.path().join("state");
        let path = photo_state_path(&state, &id).unwrap();
        fs::write(&path, b"{").unwrap();
        let _ = Engine::open_readonly(state, tmp.path().to_path_buf(), clock.clone());
        assert_eq!(fs::read(&path).unwrap(), b"{");
        assert!(!unread_photo_state_path(&path).exists());
    }

    #[test]
    fn a_listing_knows_each_file_and_what_it_couldnt_see() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Photos");
        fs::create_dir_all(root.join("lost+found")).unwrap();
        let close = |name: &str| {
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o000)).unwrap();
        };
        close("lost+found");
        let list = || {
            let recents = Recents::default();
            walk_folder_system(&root, &recents, &AtomicBool::new(false)).unwrap()
        };
        fs::write(root.join("a.jpg"), b"jpeg").unwrap();
        let first = list();
        assert!(first.complete);
        let first_id = first.files[0].lasting_id;
        assert!(first_id.is_some());
        fs::rename(root.join("a.jpg"), root.join("b.jpg")).unwrap();
        assert_eq!(list().files[0].lasting_id, first_id);
        // The next file is often given the number this one had.
        fs::remove_file(root.join("b.jpg")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(root.join("a.jpg"), b"jpeg").unwrap();
        assert_ne!(list().files[0].lasting_id, first_id);

        fs::create_dir(root.join("private")).unwrap();
        close("private");
        assert!(!list().complete);
        for name in ["private", "lost+found"] {
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).unwrap();
        }
    }

    /// Whether the saved list and photo state can be replaced.
    fn set_savable(tmp: &tempfile::TempDir, is_savable: bool) {
        use std::os::unix::fs::PermissionsExt;
        let state = tmp.path().join("state");
        let mode = if is_savable { 0o700 } else { 0o500 };
        for dir in [state.join(PHOTOS_STATE_DIR), state] {
            fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
        }
    }

    fn reopen(tmp: &tempfile::TempDir, clock: &Arc<TestClock>) -> Engine {
        let mut engine = Engine::open(
            tmp.path().join("state"),
            tmp.path().to_path_buf(),
            clock.clone(),
        );
        engine.set_journal_lists_folder_photos(Some(true));
        engine
    }

    /// A folder with a waiting note, a copy staged for sending and photo state.
    fn folder_with_waiting_note() -> (tempfile::TempDir, Arc<TestClock>, Engine, String, PathBuf) {
        let (tmp, clock, mut engine, id) = opted_in_folder(FolderKinds::default());
        engine.set_journal_lists_folder_photos(Some(true));
        save_file(&tmp, &clock, "a.md", b"note\n");
        engine.scan_all();
        assert_eq!(engine.folders()[0].pending.len(), 1);
        let staged = stage_path_for(&tmp.path().join("state"), &id, "copy").unwrap();
        fs::create_dir_all(staged.parent().unwrap()).unwrap();
        fs::write(&staged, b"copy").unwrap();
        engine.ledger.folders[0].pending[0].staged_file = Some("copy".to_owned());
        engine.save().unwrap();
        (tmp, clock, engine, id, staged)
    }

    #[test]
    fn a_choice_that_cant_be_saved_counts_at_once_and_is_saved_later() {
        type Choose = fn(&mut Engine, &str);
        type IsMade = fn(&[FolderRecord]) -> bool;
        let choices: [(&str, Choose, IsMade, bool); 5] = [
            (
                "off",
                |engine, id| assert!(engine.turn_off_folder(id)),
                |folders| folders[0].mode == FolderMode::Off,
                true,
            ),
            (
                "pause",
                |engine, id| assert!(engine.pause_folder(id)),
                |folders| folders[0].mode == FolderMode::Paused,
                false,
            ),
            (
                "notes off",
                |engine, id| {
                    let kinds = FolderKinds {
                        notes: false,
                        other: false,
                        ..FolderKinds::default()
                    };
                    assert!(engine.set_kinds(id, kinds));
                },
                |folders| !folders[0].kinds.notes,
                true,
            ),
            (
                "photo choices off",
                |engine, id| assert!(engine.set_photo_path(id, false, false)),
                |folders| folders[0].photo_path_opted_in != Some(true),
                false,
            ),
            (
                "removed",
                |engine, id| assert!(engine.remove_folder(id)),
                |folders| folders.is_empty(),
                true,
            ),
        ];
        for (name, choose, is_made, drops_the_note) in choices {
            let (tmp, clock, mut engine, id, staged) = folder_with_waiting_note();
            let state = tmp.path().join("state");
            let photos = photo_state_path(&state, &id).unwrap();
            let before = fs::read(state.join(LEDGER_FILE)).unwrap();

            set_savable(&tmp, false);
            choose(&mut engine, &id);
            engine.save_what_is_owed();
            assert!(is_made(engine.folders()), "{name}");
            assert!(engine.choice_unsaved.get(), "{name}");
            // A restart now goes back to the choice before, and finds all it needs.
            assert_eq!(fs::read(state.join(LEDGER_FILE)).unwrap(), before, "{name}");
            assert!(staged.exists() && photos.exists(), "{name}");
            if name != "photo choices off" {
                engine.scan_all();
                clock.advance_ms(310_000);
                assert!(engine.next_delivery(false).is_none(), "{name}");
            }

            set_savable(&tmp, true);
            engine.save_what_is_owed();
            assert!(!engine.choice_unsaved.get(), "{name}");
            assert!(is_made(reopen(&tmp, &clock).folders()), "{name}");
            assert_eq!(staged.exists(), !drops_the_note, "{name}");
            let keeps_photos = !matches!(name, "photo choices off" | "removed");
            assert_eq!(photos.exists(), keeps_photos, "{name}");
        }
    }

    #[test]
    fn the_notice_goes_once_photo_choices_are_saved_too() {
        let (tmp, _clock, mut engine, id) = opted_in_folder(FolderKinds::default());
        let photos = photo_state_path(&tmp.path().join("state"), &id).unwrap();
        fs::remove_file(&photos).unwrap();
        // A folder with something in it can't be replaced by a file.
        fs::create_dir_all(photos.join("in-the-way")).unwrap();
        assert!(engine.scan_older_photo_history(&id));
        assert!(engine.choice_unsaved.get());
        engine.save_what_is_owed();
        assert!(engine.choice_unsaved.get());

        fs::remove_dir_all(&photos).unwrap();
        // The next look saves the photo state itself, before anything is tried again.
        engine.save_photo_state(&id);
        engine.save_what_is_owed();
        assert!(!engine.choice_unsaved.get());
    }

    #[test]
    fn files_of_folders_that_are_gone_are_deleted_unless_a_list_was_set_aside() {
        let (tmp, clock, engine, _id, staged) = folder_with_waiting_note();
        drop(engine);
        let state = tmp.path().join("state");
        let photos = photo_state_path(&state, "gone").unwrap();
        let copy = stage_path_for(&state, "gone", "copy").unwrap();
        fs::create_dir_all(copy.parent().unwrap()).unwrap();
        fs::write(&copy, b"copy").unwrap();
        fs::write(&photos, b"{}").unwrap();
        let aside = set_aside_list_path(&state, 1);
        fs::write(&aside, b"not a list").unwrap();

        drop(reopen(&tmp, &clock));
        assert!(copy.exists() && photos.exists() && staged.exists());

        fs::remove_file(&aside).unwrap();
        drop(reopen(&tmp, &clock));
        assert!(!copy.exists() && !photos.exists());
        assert!(staged.exists(), "a copy in use stays");
    }

    #[test]
    fn a_receipt_that_cant_be_saved_is_saved_later_without_a_notice() {
        let (tmp, clock, mut engine, _id) = opted_in_folder(FolderKinds::default());
        save_file(&tmp, &clock, "a.md", b"note\n");
        engine.scan_all();
        set_savable(&tmp, false);
        assert_eq!(send_all(&clock, &mut engine), [("a.md".to_owned(), true)]);
        assert!(!engine.choice_unsaved.get());
        set_savable(&tmp, true);
        assert_eq!(reopen(&tmp, &clock).folders()[0].pending.len(), 1);
        engine.save_what_is_owed();
        assert!(reopen(&tmp, &clock).folders()[0].pending.is_empty());
    }

    #[test]
    fn a_list_that_cant_be_read_just_now_comes_back_whole() {
        for (pairs, restarts) in [(false, false), (false, true), (true, false), (true, true)] {
            let case = format!("pairs {pairs} restarts {restarts}");
            let (tmp, clock, engine, id, staged) = folder_with_waiting_note();
            let state = tmp.path().join("state");
            let photos = photo_state_path(&state, &id).unwrap();
            let list = state.join(LEDGER_FILE);
            let aside = tmp.path().join("list.json");
            drop(engine);
            // A folder where the file should be can't be read as one, whoever asks.
            fs::rename(&list, &aside).unwrap();
            fs::create_dir(&list).unwrap();

            let mut engine = reopen(&tmp, &clock);
            let other = tmp.path().join("Other");
            fs::create_dir(&other).unwrap();
            assert!(engine.begin_setup(&other, None).is_err(), "{case}");
            assert!(engine.add_refused.get(), "{case}");
            assert!(!engine.choice_unsaved.get(), "{case}");
            if pairs {
                engine.restart_setup();
            }
            engine.scan_all();
            clock.advance_ms(310_000);
            assert!(engine.next_delivery(false).is_none(), "{case}");
            engine.save_what_is_owed();
            assert!(!engine.read_list_again(), "{case}");
            assert!(
                list.is_dir() && staged.exists() && photos.exists(),
                "{case}"
            );

            fs::remove_dir(&list).unwrap();
            fs::rename(&aside, &list).unwrap();
            if restarts {
                engine = reopen(&tmp, &clock);
            } else {
                assert!(engine.read_list_again(), "{case}");
            }
            assert!(!engine.choice_unsaved.get(), "{case}");
            assert!(!engine.add_refused.get(), "{case}");
            assert_eq!(engine.folders()[0].pending.len(), 1, "{case}");
            assert!(engine.photo_state(&id).is_some(), "{case}");
            assert!(staged.exists(), "{case}");
            let mode = if pairs {
                FolderMode::SettingUp
            } else {
                FolderMode::On
            };
            assert_eq!(engine.folders()[0].mode, mode, "{case}");
            // It is asked for only once.
            assert!(!state.join(SETUP_OWED_FILE).exists(), "{case}");
        }
    }

    #[test]
    fn a_list_from_a_newer_or_damaged_file_is_kept_when_a_new_one_starts() {
        let (tmp, clock, engine, id, staged) = folder_with_waiting_note();
        let state = tmp.path().join("state");
        let photos = photo_state_path(&state, &id).unwrap();
        let list = state.join(LEDGER_FILE);
        drop(engine);
        for (n, bytes) in [(1, &b"{"[..]), (2, &b"{\"v\":99,\"folders\":[]}"[..])] {
            fs::write(&list, bytes).unwrap();
            let mut engine = reopen(&tmp, &clock);
            assert!(engine.folders().is_empty());
            engine.scan_all();
            engine.restart_setup();
            engine.save_what_is_owed();
            assert!(!engine.read_list_again());
            assert_eq!(fs::read(&list).unwrap(), bytes);

            let root = tmp.path().join(format!("New {n}"));
            fs::create_dir(&root).unwrap();
            engine.begin_setup(&root, None).unwrap();
            assert_eq!(fs::read(set_aside_list_path(&state, n)).unwrap(), bytes);
            let engine = reopen(&tmp, &clock);
            assert_eq!(engine.folders().len(), 1);
            assert_eq!(engine.folders()[0].path, root);
            assert!(staged.exists() && photos.exists());
        }
    }

    #[test]
    fn finding_a_folder_again_keeps_its_older_photos_held_out() {
        let (tmp, clock, mut engine, id) = opted_in_folder(FolderKinds::default());
        engine.set_photo_path(&id, false, false);
        save_file(&tmp, &clock, "old.jpg", b"jpeg");
        engine.scan_all();
        engine.set_photo_path(&id, true, false);
        engine.scan_all();
        let moved = tmp.path().join("Moved");
        fs::rename(tmp.path().join("Photos"), &moved).unwrap();
        engine.repoint_folder(&id, &moved).unwrap();
        engine.set_journal_lists_folder_photos(Some(true));
        engine.scan_all();
        assert!(
            engine
                .photo_state(&id)
                .unwrap()
                .is_pre_opt_in_excluded("old.jpg")
        );
    }

    #[test]
    fn offline_photo_downgrade_and_legacy_3f66e836_upgrade_cases_a_and_b() {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, FolderPhotoUpgradeState, PhotoCollectionRef,
            PhotoCollectionState, PhotoCollectionStatus,
        };

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Legacy");
        fs::create_dir_all(&root).unwrap();
        let clock = TestClock::new(1_784_116_800_000, 0);

        // 1. Offline-queued FileKind::Photo Content event gets downgraded when folder_photos becomes Some(true).
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.ledger.folders[0].photo_path_opted_in = Some(true);
        let stage_path = state.join("mount_stage").join(&id).join("photo_stage.bin");
        fs::create_dir_all(stage_path.parent().unwrap()).unwrap();
        fs::write(&stage_path, b"staged-photo").unwrap();
        engine.ledger.folders[0].pending.push(PendingEvent {
            id: "ev-1".to_owned(),
            rel_path: "offline.jpg".to_owned(),
            previous_path: None,
            verb: ActivityVerb::Added,
            already_there: None,
            kind: FileKind::Photo,
            delivery: DeliveryMode::Content,
            event_ms: 1_784_116_000_000,
            observed_ms: 1_784_116_000_000,
            offset_s: 0,
            window: clock.stamp_at(1_784_116_000_000).window(),
            window_end_ms: 300_000,
            metadata: PlatformMetadata::default(),
            content_hash: Some("deadbeef".to_owned()),
            note_payload: None,
            note_is_diff: false,
            is_revision: false,
            backfill: false,
            retry_at_ms: None,
            tries: 0,
            staged_file: Some("photo_stage.bin".to_owned()),
            from_mount_read: false,
        });
        engine.set_journal_lists_folder_photos(Some(true));
        let ev = &engine.ledger.folders[0].pending[0];
        assert_eq!(ev.delivery, DeliveryMode::MetadataOnly);
        assert!(ev.content_hash.is_none());
        assert!(ev.staged_file.is_none());
        assert!(!stage_path.exists());

        // 2. Legacy 3f66e836 upgrade Case A: photo_history_opted_in=Some(true) in ledger.json,
        //    synced photo state -> summary derives strictly from journal status (both 30d and none).
        engine.ledger.folders[0].mode = FolderMode::On;
        engine.ledger.folders[0].photo_history_opted_in = Some(true);
        engine.save().unwrap();
        let photos_dir = state.join(PHOTOS_STATE_DIR);
        fs::create_dir_all(&photos_dir).unwrap();
        fs::write(
            photos_dir.join(format!("{id}.json")),
            serde_json::to_vec(&serde_json::json!({
                "schema": 1,
                "next_seq": 2,
                "scan_completed": true,
                "needs_full_scan": false,
                "bootstrap_zero_scan_pending": false,
                "config_dirty": false,
                "pending_range": null,
                "pending_widen_range": null
            }))
            .unwrap(),
        )
        .unwrap();

        let mut reopened = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        reopened.set_journal_lists_folder_photos(Some(true));
        assert!(reopened.next_photo_configure(&id).is_none());
        // Before status hydration, local legacy photo_history_opted_in=Some(true) is IGNORED!
        let doc_unhydrated = reopened.document(
            Vec::new(),
            crate::folders::types::FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(!doc_unhydrated.folders[0].photo_history_opted_in);
        // Must request hydration via next_photo_status_report!
        assert!(
            reopened
                .next_photo_status_report(&id, "Linux Box", false)
                .is_some()
        );
        let col = PhotoCollectionRef::Folder {
            device_cid: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                .to_owned(),
            folder_id: id.clone(),
        };
        let make_status = |none_cov: bool, d30_cov: bool| PhotoCollectionStatus {
            contract_version: 1,
            collection: col.clone(),
            display_name: "Legacy".to_owned(),
            state: PhotoCollectionState::On,
            substate: "steady".to_owned(),
            interpretation: Some(FolderInterpretation::PersonalPhotoCollection),
            keep_originals: true,
            selection_revision: Some("srev-a".to_owned()),
            attention: None,
            device_attention: Vec::new(),
            counts: Default::default(),
            history_estimates: BTreeMap::from([
                (
                    "none".to_owned(),
                    CollectionRangeEstimate {
                        covered: none_cov,
                        ..Default::default()
                    },
                ),
                (
                    "30d".to_owned(),
                    CollectionRangeEstimate {
                        covered: d30_cov,
                        ..Default::default()
                    },
                ),
            ]),
            upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
            recognized_export: None,
        };
        // Journal says "none" -> summary.photo_history_opted_in == false (local flag ignored!),
        // and journal's interpretation/keep_originals reflect into summary!
        reopened.mark_photo_status_reported(
            &id,
            "authorized".to_owned(),
            None,
            make_status(true, false),
        );
        let doc_none = reopened.document(
            Vec::new(),
            crate::folders::types::FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(!doc_none.folders[0].photo_history_opted_in);
        assert_eq!(
            doc_none.folders[0].photo_interpretation,
            FolderInterpretation::PersonalPhotoCollection
        );
        assert!(doc_none.folders[0].keep_originals);
        // Journal says "30d" -> summary.photo_history_opted_in == true!
        reopened.mark_photo_status_reported(
            &id,
            "authorized".to_owned(),
            None,
            make_status(false, true),
        );
        let doc_30d = reopened.document(
            Vec::new(),
            crate::folders::types::FacetsAvailability::Ready,
            false,
            true,
            false,
            Some(true),
        );
        assert!(doc_30d.folders[0].photo_history_opted_in);

        // 3. Legacy 3f66e836 upgrade Case B: unsynced pending_widen_range:"all", needs_full_scan:true,
        //    empty items -> discards legacy widen, blocks full scan until walk+probe completes!
        fs::write(
            photos_dir.join(format!("{id}.json")),
            serde_json::to_vec(&serde_json::json!({
                "schema": 1,
                "next_seq": 1,
                "scan_completed": true,
                "needs_full_scan": true,
                "bootstrap_zero_scan_pending": false,
                "config_dirty": true,
                "pending_range": null,
                "pending_widen_range": "all"
            }))
            .unwrap(),
        )
        .unwrap();
        let mut reopened_b = Engine::open(state, tmp.path().to_path_buf(), clock);
        reopened_b.set_journal_lists_folder_photos(Some(true));
        assert!(
            reopened_b.next_photo_full_scan(&id, "Linux Box").is_none(),
            "Case B with empty items must wait for walk+probe before full scan"
        );
        assert_eq!(
            reopened_b.photo_state(&id).unwrap().pending_initial_range,
            Some(RangeSpec::none())
        );
        assert!(
            reopened_b
                .photo_state(&id)
                .unwrap()
                .needs_walk_before_full_scan
        );
    }

    #[test]
    fn facet_clear_emits_explicit_null_only_on_named_to_none_and_omits_otherwise() {
        use solstone_folder_sync::photo_contract::{
            FolderPhotoUpgradeState, PhotoCollectionCounts, PhotoCollectionRef,
            PhotoCollectionState, PhotoCollectionStatus,
        };
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("FacetPhotos");
        fs::create_dir_all(&root).unwrap();
        let clock = TestClock::new(1_760_000_000_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock);
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        let walk = WalkOutcome {
            limited_mount: false,
            root_is_mountpoint: false,
            root_fs_type: None,
            root_resident: true,
            seen_dirs: BTreeSet::new(),
            mounted_subdirs: BTreeSet::new(),
            files: Vec::new(),
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        };
        engine
            .confirm_folder_from_walk_with_photo_probes(&id, Span::All, walk, Vec::new(), false)
            .unwrap();
        let col = PhotoCollectionRef::Folder {
            device_cid: "sha256:facetlinuxtest".to_owned(),
            folder_id: id.clone(),
        };
        let status = PhotoCollectionStatus {
            contract_version: 1,
            collection: col.clone(),
            display_name: "FacetPhotos".to_owned(),
            state: PhotoCollectionState::On,
            substate: "steady".to_owned(),
            interpretation: Some(FolderInterpretation::Mixed),
            keep_originals: false,
            selection_revision: Some("srev-1".to_owned()),
            attention: None,
            device_attention: Vec::new(),
            counts: PhotoCollectionCounts::default(),
            history_estimates: BTreeMap::new(),
            upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
            recognized_export: None,
        };
        let (start, _, _) = engine.next_photo_full_scan(&id, "Linux Box").unwrap();
        assert!(start.facet.is_none());
        engine.mark_photo_scan_started(&id, col);
        engine.mark_photo_full_scan_completed(&id, status.clone());
        let init_cfg = engine.next_photo_configure(&id).unwrap();
        let init_json = serde_json::to_value(&init_cfg).unwrap();
        assert!(
            init_json.as_object().unwrap().get("facet").is_none(),
            "bootstrap configure must omit facet"
        );
        engine.mark_photo_configure_applied(&id, &init_cfg, status.clone());

        // 1. None -> None (and blank-string FacetOption) must NOT dirty facet or emit facet:null!
        assert!(engine.set_facet(&id, None));
        assert!(engine.next_photo_configure(&id).is_none());
        assert!(engine.set_facet(
            &id,
            Some(FacetOption {
                name: "   ".to_owned(),
                title: "Blank".to_owned(),
                color: None,
            })
        ));
        assert!(engine.next_photo_configure(&id).is_none());

        // 2. None -> Named ("Work") sets facet_dirty and encodes "facet": "Work".
        assert!(engine.set_facet(
            &id,
            Some(FacetOption {
                name: " Work ".to_owned(),
                title: "Work".to_owned(),
                color: None,
            })
        ));
        let set_cfg = engine.next_photo_configure(&id).unwrap();
        let set_json = serde_json::to_value(&set_cfg).unwrap();
        assert_eq!(set_json["facet"], serde_json::json!("Work"));
        engine.mark_photo_configure_applied(&id, &set_cfg, status.clone());
        assert!(engine.next_photo_configure(&id).is_none());

        // 3. Named -> same Named ("Work") is a no-op (omits facet).
        assert!(engine.set_facet(
            &id,
            Some(FacetOption {
                name: "Work".to_owned(),
                title: "Work".to_owned(),
                color: None,
            })
        ));
        assert!(engine.next_photo_configure(&id).is_none());

        // 4. Deliberate Named -> None sets facet_dirty and encodes explicit "facet": null!
        assert!(engine.set_facet(&id, None));
        let clear_cfg = engine.next_photo_configure(&id).unwrap();
        let clear_json = serde_json::to_value(&clear_cfg).unwrap();
        assert_eq!(
            clear_json.as_object().unwrap().get("facet"),
            Some(&serde_json::Value::Null),
            "deliberate named->none clear must encode explicit JSON facet: null"
        );
        // Simulate concurrent re-assignment to "Family" while clear_cfg is in flight:
        // ACK for clear_cfg must keep facet_dirty=true so "Family" flushes next!
        assert!(engine.set_facet(
            &id,
            Some(FacetOption {
                name: "Family".to_owned(),
                title: "Family".to_owned(),
                color: None,
            })
        ));
        engine.mark_photo_configure_applied(&id, &clear_cfg, status.clone());
        let fam_cfg = engine
            .next_photo_configure(&id)
            .expect("concurrent re-assignment during facet:null in-flight must still flush");
        assert_eq!(
            serde_json::to_value(&fam_cfg).unwrap()["facet"],
            serde_json::json!("Family")
        );
        engine.mark_photo_configure_applied(&id, &fam_cfg, status.clone());

        // 5. Clean named -> none clear clears facet_dirty on ACK, and subsequent configures omit facet!
        assert!(engine.set_facet(&id, None));
        let clear_cfg2 = engine.next_photo_configure(&id).unwrap();
        assert_eq!(
            serde_json::to_value(&clear_cfg2)
                .unwrap()
                .as_object()
                .unwrap()
                .get("facet"),
            Some(&serde_json::Value::Null)
        );
        engine.mark_photo_configure_applied(&id, &clear_cfg2, status.clone());
        assert!(engine.next_photo_configure(&id).is_none());
        // Trigger an unrelated configure (pause) -> JSON must omit "facet"!
        assert!(engine.pause_folder(&id));
        let pause_cfg = engine.next_photo_configure(&id).unwrap();
        assert!(
            serde_json::to_value(&pause_cfg)
                .unwrap()
                .as_object()
                .unwrap()
                .get("facet")
                .is_none(),
            "subsequent configure after facet:null ACK must omit facet"
        );
    }

    #[test]
    fn setting_up_validation_and_timeout_debounce_preserve_consent() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Docs");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("note.txt"), "hello").unwrap();
        let clock = TestClock::new(1_760_000_000_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock);
        let id = engine.begin_setup(&root, None).unwrap();
        assert!(engine.is_setting_up(&id));
        let doc = |e: &Engine| {
            e.document(
                Vec::new(),
                crate::folders::FacetsAvailability::Ready,
                false,
                true,
                false,
                None,
            )
        };
        let mk_walk = || WalkOutcome {
            limited_mount: false,
            root_is_mountpoint: false,
            root_fs_type: None,
            root_resident: true,
            seen_dirs: BTreeSet::new(),
            mounted_subdirs: BTreeSet::new(),
            files: Vec::new(),
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        };

        // 1. Background walk timeout #1 stays calm; #2 sets Unreadable.
        engine.record_walk_timeout(&id, false);
        assert_eq!(doc(&engine).folders[0].attention, None);
        engine.record_walk_timeout(&id, false);
        assert_eq!(
            doc(&engine).folders[0].attention,
            Some(FolderAttention::Unreadable)
        );

        // 2. SettingUp retry with a valid walk clears attention, stays SettingUp, enqueues 0 files.
        assert!(engine.validate_setting_up_walk(&id, Ok(mk_walk())));
        assert_eq!(doc(&engine).folders[0].attention, None);
        assert_eq!(doc(&engine).folders[0].mode, FolderMode::SettingUp);
        assert_eq!(doc(&engine).folders[0].waiting, 0);

        // 3. SettingUp receiving ListingError::Missing sets Missing with 0 files enqueued.
        assert!(engine.validate_setting_up_walk(&id, Err(ListingError::Missing)));
        assert_eq!(
            doc(&engine).folders[0].attention,
            Some(FolderAttention::Missing)
        );
        assert_eq!(doc(&engine).folders[0].mode, FolderMode::SettingUp);
        assert_eq!(doc(&engine).folders[0].waiting, 0);

        // 4. Interactive timeout surfaces Unreadable immediately on strike #1, and a clean
        //    SettingUp validation or Confirm resets timeout_streak and mount_backoff_until_ms.
        assert!(engine.validate_setting_up_walk(&id, Ok(mk_walk())));
        assert_eq!(engine.ledger.folders[0].timeout_streak, 0);
        assert_eq!(engine.ledger.folders[0].mount_backoff_until_ms, None);
        engine.record_walk_timeout(&id, true);
        assert_eq!(
            doc(&engine).folders[0].attention,
            Some(FolderAttention::Unreadable)
        );
        assert_eq!(engine.ledger.folders[0].timeout_streak, 2);
        assert!(engine.ledger.folders[0].mount_backoff_until_ms.is_some());

        engine
            .confirm_folder_from_walk(&id, Span::Today, mk_walk())
            .unwrap();
        assert_eq!(doc(&engine).folders[0].attention, None);
        assert_eq!(engine.ledger.folders[0].timeout_streak, 0);
        assert_eq!(engine.ledger.folders[0].mount_backoff_until_ms, None);
        // After a clean confirm, one background timeout must stay calm under the 2-strike rule.
        engine.record_walk_timeout(&id, false);
        assert_eq!(doc(&engine).folders[0].attention, None);
    }

    #[test]
    fn sealed_waiting_flips_live_when_window_closes_and_excludes_paused_or_attention() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Docs");
        fs::create_dir_all(&root).unwrap();
        let start_ms = 1_760_000_000_000i64;
        let clock = TestClock::new(start_ms, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        let mk_walk = || WalkOutcome {
            limited_mount: false,
            root_is_mountpoint: false,
            root_fs_type: None,
            root_resident: true,
            seen_dirs: BTreeSet::new(),
            mounted_subdirs: BTreeSet::new(),
            files: Vec::new(),
            unreadable: 0,
            deferred_partials: 0,
            complete: true,
            ..WalkOutcome::default()
        };
        engine
            .confirm_folder_from_walk(&id, Span::Today, mk_walk())
            .unwrap();
        let window_end_ms = start_ms + 300_000;
        let folder = &mut engine.ledger.folders[0];
        folder.pending.push(PendingEvent {
            id: "ev-1".into(),
            rel_path: "note.txt".into(),
            previous_path: None,
            verb: ActivityVerb::Added,
            already_there: None,
            kind: FileKind::Note,
            delivery: DeliveryMode::Content,
            event_ms: start_ms,
            observed_ms: start_ms,
            offset_s: 0,
            window: clock.stamp_at(start_ms).window(),
            window_end_ms,
            metadata: PlatformMetadata {
                size_bytes: 5,
                created_ms: Some(start_ms),
                modified_ms: start_ms,
                extension: Some("txt".into()),
                mime: None,
                origin_url: None,
                referrer_url: None,
                origin_domain: None,
            },
            content_hash: None,
            note_payload: Some("hello".into()),
            note_is_diff: false,
            is_revision: false,
            backfill: false,
            retry_at_ms: None,
            tries: 0,
            staged_file: None,
            from_mount_read: false,
        });
        engine.restart_setup();
        engine.ledger.folders[0].pending[0].retry_at_ms = Some(window_end_ms + 60_000);
        let snapshot = engine.waiting_snapshot(Some(true));
        // Before window closes: 0.
        assert_eq!(snapshot.sealed_waiting(window_end_ms - 1), 0);
        // Live boundary flip without a new folder event: 1.
        assert_eq!(snapshot.sealed_waiting(window_end_ms), 1);
        assert_eq!(engine.sealed_waiting(window_end_ms, None), 1);
        assert_eq!(engine.sealed_waiting(window_end_ms, Some(false)), 0);
        // The folder waits to be set up again, so it is kept back whatever the journal takes.
        assert!(engine.waiting_snapshot(None).holds_back(window_end_ms - 1));
        // Left out of the count and still here: kept back once its window closes.
        let unsupported = FolderWaitingSnapshot {
            awaiting_setup: false,
            ..engine.waiting_snapshot(Some(false))
        };
        assert!(!unsupported.holds_back(window_end_ms - 1));
        assert!(unsupported.holds_back(window_end_ms));
        assert!(engine.waiting_snapshot(None).held_window_ends.is_empty());
        engine
            .confirm_folder_from_walk(&id, Span::Today, mk_walk())
            .unwrap();
        // Paused folder: 0.
        assert!(engine.pause_folder(&id));
        assert_eq!(engine.sealed_waiting(window_end_ms, Some(true)), 0);
        engine.restart_setup();
        assert_eq!(engine.sealed_waiting(window_end_ms, Some(true)), 0);
        engine
            .confirm_folder_from_walk(&id, Span::Today, mk_walk())
            .unwrap();
        // Resumed but with attention: 0.
        assert!(engine.resume_folder(&id));
        assert_eq!(engine.sealed_waiting(window_end_ms, Some(true)), 1);
        engine.ledger.folders[0].attention = Some(FolderAttention::Unreadable);
        assert_eq!(engine.sealed_waiting(window_end_ms, Some(true)), 0);
        assert!(
            engine
                .waiting_snapshot(Some(true))
                .holds_back(window_end_ms)
        );
    }

    #[test]
    fn load_recents_caches_by_stat_handles_atomic_replace_errors_and_setting_up_preview() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Folder");
        fs::create_dir_all(&root).unwrap();
        let xbel = tmp.path().join("recently-used.xbel");
        let shot_path = root.join("shot.png");
        fs::write(&shot_path, b"\x89PNG\r\n\x1a\nnotgnome").unwrap();
        let now_ms = 1_760_000_000_000i64;
        set_mtime_ms(&shot_path, now_ms - 10_000);

        let write_xbel = |target: &Path, file: &Path| {
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">
  <bookmark href="file://{}" added="2025-10-09T00:00:00Z" modified="2025-10-09T00:00:00Z" visited="2025-10-09T00:00:00Z">
    <info><metadata owner="http://freedesktop.org"><bookmark:applications><bookmark:application name="org.kde.spectacle" exec="spectacle" modified="2025-10-09T00:00:00Z" count="1"/></bookmark:applications></metadata></info>
  </bookmark>
</xbel>"#,
                file.display()
            );
            fs::write(target, xml).unwrap();
        };
        write_xbel(&xbel, &shot_path);

        let clock = TestClock::new(now_ms, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock);
        engine.set_recents_path(Some(xbel.clone()));

        // 0 active scan targets -> scan_all does 0 recents parses!
        engine.scan_all();
        assert_eq!(engine.recents_parse_count.get(), 0);

        // Negative twin: FolderMode::SettingUp preview_folder STILL reads recents!
        let setup_id = engine.begin_setup(&root, None).unwrap();
        let summary = engine.preview_folder(&setup_id, Span::All).unwrap();
        assert_eq!(engine.recents_parse_count.get(), 1);
        assert_eq!(
            summary.screenshots, 1,
            "SettingUp preview_folder must classify recents-listed screenshot"
        );
        // Repeat load_recents with unchanged file hits cache (still 1 parse).
        let _ = engine.load_recents();
        assert_eq!(engine.recents_parse_count.get(), 1);

        // Atomic replace with new inode (same length and mtime) invalidates cache.
        let orig_meta = fs::metadata(&xbel).unwrap();
        let orig_mtime = orig_meta.modified().unwrap();
        let tmp_xbel = tmp.path().join("recently-used.xbel.new");
        let other_path = root.join("othr.png");
        write_xbel(&tmp_xbel, &other_path);
        fs::File::options()
            .write(true)
            .open(&tmp_xbel)
            .unwrap()
            .set_modified(orig_mtime)
            .unwrap();
        assert_eq!(
            fs::metadata(&tmp_xbel).unwrap().len(),
            orig_meta.len(),
            "same length for inode-change proof"
        );
        fs::rename(&tmp_xbel, &xbel).unwrap();
        let replaced = engine.load_recents();
        assert_eq!(engine.recents_parse_count.get(), 2);
        assert!(replaced.saved_ms(&other_path).is_some());
        assert!(replaced.saved_ms(&shot_path).is_none());

        // set_recents_path clears cache cleanly.
        let xbel2 = tmp.path().join("other-recents.xbel");
        write_xbel(&xbel2, &shot_path);
        engine.set_recents_path(Some(xbel2.clone()));
        let after_set = engine.load_recents();
        assert_eq!(engine.recents_parse_count.get(), 3);
        assert!(after_set.saved_ms(&shot_path).is_some());

        // Transient unreadable xbel on cold cache must NOT cache empty; once readable again it recovers.
        let xbel3 = tmp.path().join("unreadable-recents.xbel");
        write_xbel(&xbel3, &shot_path);
        fs::set_permissions(&xbel3, fs::Permissions::from_mode(0o000)).unwrap();
        engine.set_recents_path(Some(xbel3.clone()));
        let unreadable = engine.load_recents();
        if fs::read_to_string(&xbel3).is_err() {
            assert!(unreadable.saved_ms(&shot_path).is_none());
            fs::set_permissions(&xbel3, fs::Permissions::from_mode(0o644)).unwrap();
            let recovered = engine.load_recents();
            assert!(recovered.saved_ms(&shot_path).is_some());
            assert_eq!(engine.recents_parse_count.get(), 4);
        } else {
            fs::set_permissions(&xbel3, fs::Permissions::from_mode(0o644)).unwrap();
        }
        assert!(engine.remove_folder(&setup_id));
    }

    #[test]
    fn ignored_classification_cache_skips_repeat_reads_and_invalidates_accurately() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Notes");
        fs::create_dir_all(&root).unwrap();
        let now_ms = 1_760_000_000_000i64;
        let clock = TestClock::new(now_ms, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        engine.set_recents_path(None);
        let id = engine.begin_setup(&root, None).unwrap();
        assert!(engine.set_kinds(
            &id,
            FolderKinds {
                notes: false,
                documents: false,
                photos: false,
                screenshots: true,
                transcripts: false,
                other: false,
            }
        ));
        engine
            .confirm_folder_from_walk(
                &id,
                Span::Today,
                WalkOutcome {
                    complete: true,
                    root_resident: true,
                    ..WalkOutcome::default()
                },
            )
            .unwrap();

        let ignored_txt = root.join("plain.txt");
        fs::write(&ignored_txt, "just plain text").unwrap();
        set_mtime_ms(&ignored_txt, now_ms - 10_000);

        // Walk 1 reads plain.txt once and caches Ignore; walk 2 does 0 reads.
        engine.scan_all();
        assert_eq!(engine.classification_read_count.get(), 1);
        engine.scan_all();
        assert_eq!(engine.classification_read_count.get(), 1);

        // set_supported_list mutation WITHOUT bumping ruleset_version invalidates cache!
        let mut updated_rules = engine.supported.clone();
        updated_rules.max_note_bytes = updated_rules.max_note_bytes.saturating_sub(1);
        engine.set_supported_list(updated_rules);
        engine.scan_all();
        assert_eq!(engine.classification_read_count.get(), 2);
        engine.scan_all();
        assert_eq!(engine.classification_read_count.get(), 2);

        // is_screenshot false -> true flip on an image file misses ignored_cache and tracks as Screenshot.
        let shot_png = root.join("shot.png");
        fs::write(
            &shot_png,
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x00IEND\xaeB`\x82",
        )
        .unwrap();
        set_mtime_ms(&shot_png, now_ms - 10_000);
        engine.scan_all();
        assert!(!engine.folders()[0].files.contains_key("shot.png"));
        let mut walk_with_shot =
            walk_folder_system(&root, &Recents::default(), &AtomicBool::new(false)).unwrap();
        for f in &mut walk_with_shot.files {
            if f.rel_path == "shot.png" {
                f.is_screenshot = true;
            }
        }
        assert!(engine.apply_walk(&id, Ok(walk_with_shot)));
        assert_eq!(
            engine.folders()[0].files.get("shot.png").map(|f| f.kind),
            Some(FileKind::Screenshot)
        );

        // Enable notes & add tracked_note.txt, then turn notes off and edit tracked_note.txt into Ignore.
        let tracked_note = root.join("tracked_note.txt");
        fs::write(&tracked_note, "initial note").unwrap();
        set_mtime_ms(&tracked_note, now_ms - 10_000);
        assert!(engine.set_kinds(
            &id,
            FolderKinds {
                notes: true,
                documents: false,
                photos: false,
                screenshots: true,
                transcripts: false,
                other: false,
            }
        ));
        engine.scan_all();
        assert!(engine.folders()[0].files.contains_key("tracked_note.txt"));
        assert!(engine.set_kinds(
            &id,
            FolderKinds {
                notes: false,
                documents: false,
                photos: false,
                screenshots: true,
                transcripts: false,
                other: false,
            }
        ));
        // Edit tracked_note.txt so it enters modified_candidates and classifies as Ignore.
        fs::write(&tracked_note, "edited into ignored note").unwrap();
        set_mtime_ms(&tracked_note, now_ms - 5_000);
        let before_mod = engine.classification_read_count.get();
        engine.scan_all();
        let after_mod_1 = engine.classification_read_count.get();
        assert!(after_mod_1 > before_mod);
        engine.scan_all();
        assert_eq!(
            engine.classification_read_count.get(),
            after_mod_1,
            "modified_candidates ignored file must do 0 reads on repeat walk"
        );

        // Transient read Err must NOT poison ignored_cache; recovers once readable.
        let secret_txt = root.join("transient.txt");
        fs::write(&secret_txt, "temporary unreadable").unwrap();
        set_mtime_ms(&secret_txt, now_ms - 10_000);
        fs::set_permissions(&secret_txt, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(&secret_txt).is_err() {
            let before_err = engine.classification_read_count.get();
            engine.scan_all();
            let after_err = engine.classification_read_count.get();
            assert_eq!(after_err, before_err + 1);
            // Still not cached: restore permissions with kinds unchanged (same ignored_key) -> must re-read rather than hit a poisoned cache entry.
            fs::set_permissions(&secret_txt, fs::Permissions::from_mode(0o644)).unwrap();
            engine.scan_all();
            assert_eq!(engine.classification_read_count.get(), after_err + 1);
        } else {
            fs::set_permissions(&secret_txt, fs::Permissions::from_mode(0o644)).unwrap();
        }
    }

    #[test]
    fn png_gnome_mark_cache_is_per_folder_handles_errors_recents_and_rewrites() {
        use std::os::unix::fs::PermissionsExt;

        let make_plain_png = |path: &Path| {
            let mut bytes = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde".to_vec();
            bytes.extend_from_slice(b"\x00\x00\x00\x00IEND\xaeB`\x82");
            fs::write(path, bytes).unwrap();
        };
        let make_gnome_png = |path: &Path| {
            let mut bytes = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde".to_vec();
            let chunk = b"Software\x00gnome-screenshot";
            bytes.extend_from_slice(&(chunk.len() as u32).to_be_bytes());
            bytes.extend_from_slice(b"tEXt");
            bytes.extend_from_slice(chunk);
            bytes.extend_from_slice(&[0, 0, 0, 0]);
            bytes.extend_from_slice(b"\x00\x00\x00\x00IEND\xaeB`\x82");
            fs::write(path, bytes).unwrap();
        };

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root_a = tmp.path().join("FolderA");
        let root_b = tmp.path().join("FolderB");
        fs::create_dir_all(&root_a).unwrap();
        fs::create_dir_all(&root_b).unwrap();
        let png_a = root_a.join("a.png");
        let png_b = root_b.join("b.png");
        make_plain_png(&png_a);
        make_plain_png(&png_b);

        let now_ms = 1_760_000_000_000i64;
        set_mtime_ms(&png_a, now_ms - 10_000);
        set_mtime_ms(&png_b, now_ms - 10_000);

        let clock = TestClock::new(now_ms, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock);
        engine.set_recents_path(None);

        let id_a = engine.begin_setup(&root_a, None).unwrap();
        let id_b = engine.begin_setup(&root_b, None).unwrap();
        let empty_walk = || WalkOutcome {
            complete: true,
            root_resident: true,
            ..WalkOutcome::default()
        };
        engine
            .confirm_folder_from_walk(&id_a, Span::Today, empty_walk())
            .unwrap();
        engine
            .confirm_folder_from_walk(&id_b, Span::Today, empty_walk())
            .unwrap();

        // Tick 1 probes both PNGs once (total = 2); tick 2 hits per-folder caches (still 2, no cross-folder eviction).
        engine.scan_all();
        assert_eq!(engine.png_mark_probe_count.get(), 2);
        engine.scan_all();
        assert_eq!(engine.png_mark_probe_count.get(), 2);

        // Rewriting a.png with a GNOME mark invalidates its cache entry and probes once.
        make_gnome_png(&png_a);
        set_mtime_ms(&png_a, now_ms - 5_000);
        engine.scan_all();
        assert_eq!(engine.png_mark_probe_count.get(), 3);
        let snap_a = engine.png_mark_cache_snapshot(&id_a);
        assert!(snap_a.values().copied().any(|v| v));
        // Tick 4 hits cache again (still 3).
        engine.scan_all();
        assert_eq!(engine.png_mark_probe_count.get(), 3);

        // recents-only PNG removed from recents on walk 2 must NOT be cached as true!
        let recents_png = root_a.join("from_recents.png");
        make_plain_png(&recents_png);
        set_mtime_ms(&recents_png, now_ms - 10_000);
        let xbel = tmp.path().join("recents.xbel");
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">
  <bookmark href="file://{}" added="2025-10-09T00:00:00Z" modified="2025-10-09T00:00:00Z" visited="2025-10-09T00:00:00Z">
    <info><metadata owner="http://freedesktop.org"><bookmark:applications><bookmark:application name="org.kde.spectacle" exec="spectacle" modified="2025-10-09T00:00:00Z" count="1"/></bookmark:applications></metadata></info>
  </bookmark>
</xbel>"#,
            recents_png.display()
        );
        fs::write(&xbel, xml).unwrap();
        engine.set_recents_path(Some(xbel.clone()));
        let w1 = walk_folder_system_with_cache(
            &root_a,
            &engine.load_recents(),
            &AtomicBool::new(false),
            &engine.png_mark_cache_snapshot(&id_a),
        )
        .unwrap();
        assert_eq!(
            w1.png_mark_disk_probes, 0,
            "recents-matched PNG must short-circuit without disk probe"
        );
        assert!(
            w1.files
                .iter()
                .find(|f| f.rel_path == "from_recents.png")
                .unwrap()
                .is_screenshot
        );
        engine.apply_walk(&id_a, Ok(w1));
        // Clear recents -> walk 2 probes from_recents.png and returns is_screenshot == false!
        fs::write(&xbel, r#"<?xml version="1.0"?><xbel version="1.0"></xbel>"#).unwrap();
        let w2 = walk_folder_system_with_cache(
            &root_a,
            &engine.load_recents(),
            &AtomicBool::new(false),
            &engine.png_mark_cache_snapshot(&id_a),
        )
        .unwrap();
        assert_eq!(
            w2.png_mark_disk_probes, 1,
            "clearing recents must probe previously recents-only PNG once"
        );
        assert!(
            !w2.files
                .iter()
                .find(|f| f.rel_path == "from_recents.png")
                .unwrap()
                .is_screenshot
        );

        // Transient unreadable GNOME-marked PNG must NOT poison cache with false.
        let err_png = root_b.join("unreadable_gnome.png");
        make_gnome_png(&err_png);
        set_mtime_ms(&err_png, now_ms - 10_000);
        fs::set_permissions(&err_png, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(&err_png).is_err() {
            let w_err = walk_folder_system_with_cache(
                &root_b,
                &Recents::default(),
                &AtomicBool::new(false),
                &engine.png_mark_cache_snapshot(&id_b),
            )
            .unwrap();
            assert!(
                !w_err
                    .files
                    .iter()
                    .find(|f| f.rel_path == "unreadable_gnome.png")
                    .unwrap()
                    .is_screenshot
            );
            engine.apply_walk(&id_b, Ok(w_err));
            fs::set_permissions(&err_png, fs::Permissions::from_mode(0o644)).unwrap();
            let w_ok = walk_folder_system_with_cache(
                &root_b,
                &Recents::default(),
                &AtomicBool::new(false),
                &engine.png_mark_cache_snapshot(&id_b),
            )
            .unwrap();
            assert!(
                w_ok.files
                    .iter()
                    .find(|f| f.rel_path == "unreadable_gnome.png")
                    .unwrap()
                    .is_screenshot,
                "unreadable PNG must recover once readable instead of poisoning cache"
            );
        } else {
            fs::set_permissions(&err_png, fs::Permissions::from_mode(0o644)).unwrap();
        }
    }

    #[test]
    fn record_photo_wanted_skips_disk_rewrite_when_pending_wanted_is_unchanged() {
        use solstone_folder_sync::photo_contract::{PREVIEW_512_MAX_BYTES, PhotoDeliveryMode};

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Photos");
        fs::create_dir_all(&root).unwrap();
        let clock = TestClock::new(1_760_000_000_000, 0);
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock);
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        engine
            .confirm_folder_from_walk_with_photo_probes(
                &id,
                Span::All,
                WalkOutcome {
                    complete: true,
                    root_resident: true,
                    ..WalkOutcome::default()
                },
                Vec::new(),
                false,
            )
            .unwrap();

        let state_file = state.join(PHOTOS_STATE_DIR).join(format!("{id}.json"));
        // Pin open FD so atomic rename cannot reuse the old inode.
        let _pin1 = fs::File::open(&state_file).unwrap();
        let ino1 = fs::metadata(&state_file).unwrap().ino();

        let col = PhotoCollectionRef::Folder {
            device_cid: "sha256:dev-wanted-test".to_owned(),
            folder_id: id.clone(),
        };
        // Empty wanted response leaves inode untouched.
        engine.record_photo_wanted(&id, col.clone(), Some("s1".into()), false, None, vec![]);
        assert_eq!(fs::metadata(&state_file).unwrap().ino(), ino1);

        // First real lease writes a new inode.
        let lease = CollectionWantedItem {
            candidate_id: "c1".to_owned(),
            submitter_local_id: Some("c1".to_owned()),
            cloud_id: None,
            relative_path: Some("a.jpg".to_owned()),
            wanted_revision: "w1".to_owned(),
            selection_revision: "s1".to_owned(),
            delivery_mode: PhotoDeliveryMode::Preview512,
            max_edge: Some(512),
            max_bytes: PREVIEW_512_MAX_BYTES,
            captured_at: Some("2026-07-01T10:00:00Z".to_owned()),
            reason_kind: "keep".to_owned(),
            can_report_gone: true,
            lease_expires_at: None,
        };
        engine.record_photo_wanted(
            &id,
            col.clone(),
            Some("s1".into()),
            false,
            None,
            vec![lease.clone()],
        );
        let _pin2 = fs::File::open(&state_file).unwrap();
        let ino2 = fs::metadata(&state_file).unwrap().ino();
        assert_ne!(ino2, ino1);

        // Identical repeat lease leaves inode untouched.
        engine.record_photo_wanted(
            &id,
            col.clone(),
            Some("s2".into()),
            true,
            None,
            vec![lease.clone()],
        );
        assert_eq!(fs::metadata(&state_file).unwrap().ino(), ino2);

        // Changed wanted_revision writes a new inode.
        let mut lease2 = lease;
        lease2.wanted_revision = "w2".to_owned();
        engine.record_photo_wanted(&id, col, Some("s2".into()), false, None, vec![lease2]);
        assert_ne!(fs::metadata(&state_file).unwrap().ino(), ino2);
    }

    #[cfg(feature = "glow")]
    #[test]
    fn without_glow_loads_visibility_lazily_and_once_per_walk() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state").join("folders");
        let glow = dir.path().join("state").join("glow");
        let root = dir.path().join("home").join("Docs");
        fs::create_dir_all(&state).unwrap();
        fs::create_dir_all(&glow).unwrap();
        fs::create_dir_all(&root).unwrap();
        fs::write(glow.join("visibility"), "[[1000000,2000000]]").unwrap();

        let engine = Engine::open(
            state.clone(),
            dir.path().join("home"),
            TestClock::new(3_000_000, 0),
        );
        let make_file = |rel: &str, ms: i64, is_screenshot: bool| WalkedFile {
            resident: true,
            rel_path: rel.to_owned(),
            inode: Some((1, ms as u64)),
            lasting_id: Some((ms as u64, 1)),
            size_bytes: 100,
            mtime_ns: i128::from(ms) * 1_000_000,
            exact_mtime_ns: i128::from(ms) * 1_000_000,
            metadata: PlatformMetadata {
                modified_ms: ms,
                extension: Some("png".to_owned()),
                ..PlatformMetadata::default()
            },
            is_screenshot,
        };

        // Walk with zero screenshots performs 0 visibility reads.
        let no_shots = WalkOutcome {
            files: vec![make_file("a.png", 1_500_000, false)],
            ..WalkOutcome::default()
        };
        crate::glow::visibility::reset_test_read_count(&state);
        let filtered = engine.without_glow(&root, no_shots);
        assert_eq!(filtered.files.len(), 1);
        assert_eq!(crate::glow::visibility::test_read_count(&state), 0);

        // Walk with multiple screenshots (one excluded, two kept) performs EXACTLY 1 read.
        let with_shots = WalkOutcome {
            files: vec![
                make_file("kept-1.png", 500_000, true),
                make_file("excluded.png", 1_500_000, true),
                make_file("kept-2.png", 2_500_000, true),
            ],
            ..WalkOutcome::default()
        };
        crate::glow::visibility::reset_test_read_count(&state);
        let filtered = engine.without_glow(&root, with_shots);
        assert_eq!(filtered.files.len(), 2);
        assert!(!filtered.files.iter().any(|f| f.rel_path == "excluded.png"));
        assert_eq!(crate::glow::visibility::test_read_count(&state), 1);
    }

    fn write_test_file(root: &Path, rel: &str, bytes: &[u8], mtime_ms: i64) {
        let full = root.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&full, bytes).unwrap();
        set_mtime_ms(&full, mtime_ms);
    }

    fn minimal_png_bytes() -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde".to_vec();
        bytes.extend_from_slice(b"\x00\x00\x00\x00IEND\xaeB`\x82");
        bytes
    }

    #[test]
    fn software_packages_setup_preview_toggle_serialization_and_recheck_failure_clearing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Projects");
        fs::create_dir_all(&root).unwrap();
        let state = tmp.path().join("state");
        let now_ms = 1_795_689_610_000i64;
        let t = now_ms - 60_000;

        write_test_file(&root, "notes.md", b"# owner note\n", t);
        write_test_file(
            &root,
            "node_modules/pkg/index.js",
            b"module.exports = 1;",
            t,
        );
        write_test_file(&root, "app/__pycache__/a.pyc", b"pyc", t);
        fs::create_dir_all(root.join("empty-app/node_modules")).unwrap();

        let clock = TestClock::new(now_ms, 0);
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();

        let (summary, _) = engine.preview_folder_with_items(&id, Span::All).unwrap();
        assert_eq!(summary.total_items, 1);
        assert_eq!(summary.excluded_packages, vec!["node_modules".to_owned()]);
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec!["node_modules".to_owned()]
        );
        assert!(
            !engine.folders()[0]
                .excluded_packages
                .iter()
                .any(|p| p.contains("__pycache__") || p.contains("empty-app"))
        );

        // Toggle ON -> package files included in estimate, excluded_packages cleared.
        assert!(engine.set_include_software_packages(&id, true));
        assert!(!engine.folders()[0].software_packages_rechecking);
        let (summary_on, _) = engine.preview_folder_with_items(&id, Span::All).unwrap();
        assert!(summary_on.total_items >= 3);
        assert!(summary_on.excluded_packages.is_empty());

        // Toggle OFF -> software_packages_rechecking stays true until preview completes.
        assert!(engine.set_include_software_packages(&id, false));
        assert!(engine.folders()[0].software_packages_rechecking);
        let (summary_off, _) = engine.preview_folder_with_items(&id, Span::All).unwrap();
        assert!(!engine.folders()[0].software_packages_rechecking);
        assert_eq!(summary_off.total_items, 1);
        assert_eq!(
            summary_off.excluded_packages,
            vec!["node_modules".to_owned()]
        );

        // Recheck failure & timeout must clear software_packages_rechecking (never strand true).
        assert!(engine.set_include_software_packages(&id, true));
        assert!(engine.set_include_software_packages(&id, false));
        assert!(engine.folders()[0].software_packages_rechecking);
        let (failed, _) = engine
            .preview_from_walk(
                &id,
                Span::All,
                Err(ListingError::Incomplete(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "timed out",
                ))),
            )
            .unwrap();
        assert!(failed.failed);
        assert!(!engine.folders()[0].software_packages_rechecking);

        assert!(engine.set_include_software_packages(&id, true));
        assert!(engine.set_include_software_packages(&id, false));
        assert!(engine.folders()[0].software_packages_rechecking);
        engine.record_walk_timeout(&id, true);
        assert!(!engine.folders()[0].software_packages_rechecking);

        // Default fields are omitted from serialized ledger.json.
        let clean_root = tmp.path().join("Clean");
        fs::create_dir_all(&clean_root).unwrap();
        write_test_file(&clean_root, "only.md", b"hello", t);
        let clean_id = engine.begin_setup(&clean_root, None).unwrap();
        engine.confirm_folder(&clean_id, Span::All).unwrap();
        let ledger_text = fs::read_to_string(state.join("ledger.json")).unwrap();
        let ledger_json: serde_json::Value = serde_json::from_str(&ledger_text).unwrap();
        let clean_entry = ledger_json["folders"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == clean_id)
            .unwrap();
        assert!(clean_entry.get("include_software_packages").is_none());
        assert!(clean_entry.get("excluded_packages").is_none());
        assert!(clean_entry.get("silent_excluded_packages").is_none());
        assert!(clean_entry.get("software_span_prefixes").is_none());
        let only_file = &clean_entry["files"]["only.md"];
        assert!(only_file.get("excluded_software_package").is_none());

        // Raw legacy pre-change ledger.json (without new fields or inventory) defaults cleanly to false.
        let legacy_state = tmp.path().join("legacy_state");
        fs::create_dir_all(&legacy_state).unwrap();
        let legacy = serde_json::json!({
            "v": 1,
            "folders": [{
                "id": "legacy-1",
                "name": "Clean",
                "label": "Clean",
                "path": clean_root,
                "mode": "on",
                "folder_seen": true,
                "returning": true
            }]
        });
        fs::write(
            legacy_state.join("ledger.json"),
            serde_json::to_vec(&legacy).unwrap(),
        )
        .unwrap();
        let legacy_engine = Engine::open(legacy_state, tmp.path().to_path_buf(), clock);
        assert!(!legacy_engine.includes_software_packages("legacy-1"));
        assert!(legacy_engine.folders()[0].excluded_packages.is_empty());
    }

    #[test]
    fn software_packages_upgrade_zero_removed_both_phases_and_gc_twins() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Toolkit");
        fs::create_dir_all(&root).unwrap();
        let state = tmp.path().join("state");
        fs::create_dir_all(&state).unwrap();
        let now_ms = 1_795_689_610_000i64;
        let t = now_ms - 600_000;

        // Phase-A package (boards.txt + platform.txt + cores/ + variants/)
        write_test_file(&root, "hardware/vendor/board-a/boards.txt", b"a", t);
        write_test_file(&root, "hardware/vendor/board-a/platform.txt", b"b", t);
        write_test_file(&root, "hardware/vendor/board-a/cores/a.c", b"int a;", t);
        write_test_file(&root, "hardware/vendor/board-a/variants/b.h", b"int b;", t);

        // Phase-B-only package (Tier-2 cores/ + variants/ >= 30 files, NO .txt markers)
        for i in 0..20 {
            write_test_file(
                &root,
                &format!("hardware/vendor/board-b/cores/c{i:02}.c"),
                b"int x;",
                t,
            );
        }
        for i in 0..15 {
            write_test_file(
                &root,
                &format!("hardware/vendor/board-b/variants/v{i:02}.h"),
                b"int y;",
                t,
            );
        }

        // Owner files outside packages (one kept, one deleted from disk)
        write_test_file(&root, "sketch/my-note.md", b"# my sketch", t);

        let clock = TestClock::new(now_ms, 0);
        let ev_stamp = clock.stamp_at(t);
        let mk_tracked = |rel: &str| {
            serde_json::json!({
                "rel_path": rel,
                "size_bytes": 6,
                "mtime_ns": i128::from(t) * 1_000_000,
                "kind": "other",
                "delivery": "metadata_only",
                "delivered_to_journal": true,
                "excluded_before_span": false
            })
        };
        let mk_pending = |rel: &str| {
            serde_json::json!({
                "id": format!("ev-{rel}"),
                "rel_path": rel,
                "verb": "added",
                "kind": "other",
                "delivery": "metadata_only",
                "event_ms": t,
                "observed_ms": t,
                "offset_s": ev_stamp.offset_s,
                "window": ev_stamp.window(),
                "window_end_ms": ev_stamp.window_end_ms(),
                "metadata": { "size_bytes": 6, "modified_ms": t },
                "backfill": true
            })
        };
        let legacy = serde_json::json!({
            "v": 1,
            "folders": [{
                "id": "tk-1",
                "name": "Toolkit",
                "label": "Toolkit",
                "path": root,
                "mode": "on",
                "folder_seen": true,
                "returning": true,
                "backfill_total": 2,
                "files": {
                    "hardware/vendor/board-a/cores/a.c": mk_tracked("hardware/vendor/board-a/cores/a.c"),
                    "hardware/vendor/board-b/cores/c00.c": mk_tracked("hardware/vendor/board-b/cores/c00.c"),
                    "sketch/my-note.md": mk_tracked("sketch/my-note.md"),
                    "sketch/deleted.md": mk_tracked("sketch/deleted.md")
                },
                "pending": [
                    mk_pending("hardware/vendor/board-a/variants/b.h"),
                    mk_pending("hardware/vendor/board-b/variants/v00.h")
                ]
            }]
        });
        fs::write(
            state.join("ledger.json"),
            serde_json::to_vec(&legacy).unwrap(),
        )
        .unwrap();

        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        engine.scan_all();

        let folder = &engine.folders()[0];
        let removed: Vec<&str> = folder
            .pending
            .iter()
            .filter(|e| e.verb == ActivityVerb::Removed)
            .map(|e| e.rel_path.as_str())
            .collect();
        assert_eq!(removed, vec!["sketch/deleted.md"]);
        assert!(
            !folder
                .pending
                .iter()
                .any(|e| e.rel_path.starts_with("hardware/vendor/"))
        );
        assert_eq!(
            folder.excluded_packages,
            vec![
                "hardware/vendor/board-a".to_owned(),
                "hardware/vendor/board-b".to_owned()
            ]
        );
        assert!(folder.files["hardware/vendor/board-a/cores/a.c"].excluded_software_package);
        assert!(folder.files["hardware/vendor/board-b/cores/c00.c"].excluded_software_package);
        assert_eq!(folder.backfill_total, 0);

        // GC negative twin: incomplete walk / unreachable parent preserves retired records.
        let partial_walk = WalkOutcome {
            root_resident: true,
            complete: false,
            unreachable_prefixes: BTreeSet::from(["hardware/vendor".to_owned()]),
            files: vec![WalkedFile {
                resident: true,
                rel_path: "sketch/my-note.md".to_owned(),
                inode: None,
                lasting_id: None,
                size_bytes: 11,
                mtime_ns: i128::from(t) * 1_000_000,
                exact_mtime_ns: i128::from(t) * 1_000_000,
                metadata: PlatformMetadata {
                    size_bytes: 11,
                    modified_ms: t,
                    extension: Some("md".to_owned()),
                    ..PlatformMetadata::default()
                },
                is_screenshot: false,
            }],
            ..WalkOutcome::default()
        };
        engine.apply_walk("tk-1", Ok(partial_walk));
        assert!(
            engine.folders()[0]
                .files
                .contains_key("hardware/vendor/board-a/cores/a.c")
        );
        assert!(
            engine.folders()[0]
                .files
                .contains_key("hardware/vendor/board-b/cores/c00.c")
        );

        // GC positive twin: delete both packages from disk while OFF, scan cleanly ->
        // retired records reclaimed with ZERO `removed` events.
        fs::remove_dir_all(root.join("hardware")).unwrap();
        engine.scan_all();
        let folder = &engine.folders()[0];
        assert!(
            !folder
                .files
                .contains_key("hardware/vendor/board-a/cores/a.c")
        );
        assert!(
            !folder
                .files
                .contains_key("hardware/vendor/board-b/cores/c00.c")
        );
        assert!(
            !folder
                .pending
                .iter()
                .any(|e| e.verb == ActivityVerb::Removed && e.rel_path.starts_with("hardware/"))
        );
    }

    #[test]
    fn software_packages_on_off_on_zero_duplicates_note_diff_revision_cancel_and_returning_confirm()
    {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Suite");
        fs::create_dir_all(&root).unwrap();
        let state = tmp.path().join("state");
        let start = 1_795_689_610_000i64;
        let t0 = start - 600_000;

        write_test_file(&root, "pkg/boards.txt", b"board=1", t0);
        write_test_file(&root, "pkg/platform.txt", b"plat=1", t0);
        write_test_file(&root, "pkg/cores/a.c", b"int a;", t0);
        write_test_file(&root, "pkg/variants/b.h", b"int b;", t0);
        write_test_file(&root, "pkg/data.bin", b"v1", t0);
        write_test_file(&root, "pkg/readme.md", b"line 1\n", t0);
        write_test_file(&root, "pkg/guide.pdf", b"%PDF-1.7 v1", t0);

        let clock = TestClock::new(start, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        assert!(engine.set_include_software_packages(&id, true));
        engine.confirm_folder(&id, Span::All).unwrap();

        // Deliver initial batch.
        clock.advance_ms(310_000);
        while let Some(d) = engine.next_delivery(false) {
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }

        // Edit details-only file (`edited`) and deliver; edit doc to arm 1h revision cooldown.
        let t2 = clock.now_ms() - 5_000;
        write_test_file(&root, "pkg/data.bin", b"v2-edited", t2);
        write_test_file(&root, "pkg/guide.pdf", b"%PDF-1.7 v2-unsent-rev", t2);
        engine.scan_all();
        assert!(
            engine.folders()[0].files["pkg/guide.pdf"]
                .pending_revision_save_ms
                .is_some()
        );
        clock.advance_ms(310_000);
        while let Some(d) = engine.next_delivery(false) {
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }

        // Flip OFF -> scan -> zero removed, revision cancelled even after > 1 hour.
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        assert!(
            engine.folders()[0]
                .pending
                .iter()
                .all(|e| e.verb != ActivityVerb::Removed)
        );
        assert!(
            engine.folders()[0].files["pkg/guide.pdf"]
                .pending_revision_save_ms
                .is_none()
        );
        assert!(engine.folders()[0].files["pkg/data.bin"].excluded_software_package);
        clock.advance_ms(4_000_000);
        engine.scan_all();
        assert!(engine.folders()[0].pending.is_empty());

        // Edit pkg/readme.md while OFF, leave pkg/data.bin untouched.
        let t3 = clock.now_ms() - 5_000;
        write_test_file(&root, "pkg/readme.md", b"line 1\nline 2\n", t3);

        // Flip back ON -> scan -> ZERO events for pkg/data.bin, Edited (not Added) for pkg/readme.md.
        assert!(engine.set_include_software_packages(&id, true));
        engine.scan_all();
        assert!(
            !engine.folders()[0]
                .pending
                .iter()
                .any(|e| e.rel_path == "pkg/data.bin")
        );
        let readme_ev = engine.folders()[0]
            .pending
            .iter()
            .find(|e| e.rel_path == "pkg/readme.md")
            .expect("edited note should queue");
        assert_eq!(readme_ev.verb, ActivityVerb::Edited);
        assert!(!engine.folders()[0].files["pkg/data.bin"].excluded_software_package);

        // Deliver readme edit, flip OFF -> scan, turn folder OFF -> returning setup with ON.
        clock.advance_ms(310_000);
        while let Some(d) = engine.next_delivery(false) {
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        assert!(engine.folders()[0].files["pkg/data.bin"].excluded_software_package);
        assert!(engine.turn_off_folder(&id));
        assert!(engine.turn_on_folder(&id));
        assert!(engine.set_include_software_packages(&id, true));
        let (preview, _) = engine.preview_folder_with_items(&id, Span::All).unwrap();
        assert_eq!(preview.total_items, 0);
        engine.confirm_folder(&id, Span::All).unwrap();
        assert!(engine.folders()[0].pending.is_empty());
        assert!(!engine.folders()[0].files["pkg/data.bin"].excluded_software_package);

        // Subsequent edit still queues normally.
        let t4 = clock.now_ms() - 5_000;
        write_test_file(&root, "pkg/data.bin", b"v3-after-return", t4);
        engine.scan_all();
        assert!(
            engine.folders()[0]
                .pending
                .iter()
                .any(|e| e.rel_path == "pkg/data.bin" && e.verb == ActivityVerb::Edited)
        );
    }

    #[test]
    fn software_packages_off_to_on_span_kinds_arrival_unsettled_yield_paused_and_late_package() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Workspace");
        fs::create_dir_all(&root).unwrap();
        let state = tmp.path().join("state");
        let start = 1_795_689_610_000i64;
        let old_ms = start - 60 * DAY_MS;
        let recent_ms = start - 2 * DAY_MS;

        write_test_file(&root, "owner.md", b"# owner", recent_ms);
        write_test_file(&root, "pkg/boards.txt", b"board=1", recent_ms);
        write_test_file(&root, "pkg/platform.txt", b"plat=1", recent_ms);
        write_test_file(&root, "pkg/cores/a.c", b"int a;", recent_ms);
        write_test_file(&root, "pkg/variants/b.h", b"int b;", recent_ms);
        write_test_file(&root, "pkg/old.md", b"# old note", old_ms);
        write_test_file(&root, "pkg/recent.md", b"# recent note", recent_ms);
        write_test_file(&root, "pkg/guide.pdf", b"%PDF-1.7", recent_ms);
        write_test_file(&root, "pkg/unsettled.md", b"# writing", start);

        let clock = TestClock::new(start, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        assert!(engine.set_kinds(
            &id,
            FolderKinds {
                notes: true,
                documents: false,
                transcripts: false,
                screenshots: false,
                photos: false,
                other: true,
            }
        ));
        engine.confirm_folder(&id, Span::Last30Days).unwrap();
        assert!(engine.folders()[0].inventory.has_outside("pkg"));
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec!["pkg".to_owned()]
        );

        // Copy an old file outside the package, flip ON, and walk with an unrelated
        // unreachable sibling dir (`complete == false`) while `pkg/unsettled.md` is unsettled.
        write_test_file(&root, "outside.bin", b"copied-old", old_ms);
        assert!(engine.set_include_software_packages(&id, true));
        assert!(engine.folders()[0].software_span_prefixes.contains("pkg"));

        let mut walk1 = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            true,
        )
        .unwrap();
        walk1.complete = false;
        walk1
            .unreachable_prefixes
            .insert("unrelated_dir".to_owned());
        engine.apply_walk(&id, Ok(walk1));

        let folder = &engine.folders()[0];
        assert!(folder.files["pkg/old.md"].excluded_before_span);
        assert!(!folder.pending.iter().any(|e| e.rel_path == "pkg/old.md"));
        let pdf_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "pkg/guide.pdf")
            .unwrap();
        assert_eq!(pdf_ev.delivery, DeliveryMode::MetadataOnly);
        assert_eq!(pdf_ev.already_there, Some(true));
        let recent_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "pkg/recent.md")
            .unwrap();
        assert_eq!(recent_ev.already_there, Some(true));
        assert_eq!(recent_ev.event_ms, recent_ms);
        let outside_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "outside.bin")
            .unwrap();
        assert_eq!(outside_ev.already_there, Some(false));
        assert_eq!(outside_ev.event_ms, start);

        // `pkg/unsettled.md` is still unsettled -> `pkg` MUST remain in BOTH
        // `software_span_prefixes` AND `inventory.outside` even if `complete == true`.
        assert!(folder.software_span_prefixes.contains("pkg"));
        assert!(folder.inventory.has_outside("pkg"));
        let walk_complete_unsettled = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            true,
        )
        .unwrap();
        assert!(walk_complete_unsettled.complete);
        engine.apply_walk(&id, Ok(walk_complete_unsettled));
        assert!(engine.folders()[0].software_span_prefixes.contains("pkg"));
        assert!(engine.folders()[0].inventory.has_outside("pkg"));

        // Once settled, `pkg/unsettled.md` gets already_there=true and its own modified date,
        // and `pkg` clears from BOTH software_span_prefixes and inventory.outside despite
        // the unrelated unreachable sibling dir.
        clock.advance_ms(SETTLE_MS + 1_000);
        let mut walk2 = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            true,
        )
        .unwrap();
        walk2.complete = false;
        walk2
            .unreachable_prefixes
            .insert("unrelated_dir".to_owned());
        engine.apply_walk(&id, Ok(walk2));
        let folder = &engine.folders()[0];
        let settled_ev = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "pkg/unsettled.md")
            .unwrap();
        assert_eq!(settled_ev.already_there, Some(true));
        assert_eq!(settled_ev.event_ms, start);
        assert!(!folder.software_span_prefixes.contains("pkg"));
        assert!(!folder.inventory.has_outside("pkg"));

        // Mid-scan `is_called_away` yield retention on OFF -> ON with complete == true.
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        write_test_file(&root, "pkg/yield_old.md", b"# old while off", old_ms);
        write_test_file(&root, "pkg/yield_new.md", b"# new while off", recent_ms);
        assert!(engine.set_include_software_packages(&id, true));
        let called = Arc::new(AtomicBool::new(true));
        let called_flag = Arc::clone(&called);
        engine.set_called_away(Arc::new(move || CalledAway {
            command: called_flag.load(Ordering::Relaxed),
            quitting: false,
        }));
        engine.scan_all();
        assert!(engine.folders()[0].software_span_prefixes.contains("pkg"));
        assert!(engine.folders()[0].inventory.has_outside("pkg"));
        called.store(false, Ordering::Relaxed);
        engine.scan_all();
        let folder = &engine.folders()[0];
        assert!(folder.files["pkg/yield_old.md"].excluded_before_span);
        let yn = folder
            .pending
            .iter()
            .find(|e| e.rel_path == "pkg/yield_new.md")
            .unwrap();
        assert_eq!(yn.already_there, Some(true));
        assert_eq!(yn.event_ms, recent_ms);
        assert!(!folder.software_span_prefixes.contains("pkg"));
        assert!(!folder.inventory.has_outside("pkg"));

        // Paused folder parity: local scan/retirement still runs while delivery stays held.
        assert!(engine.pause_folder(&id));
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec!["pkg".to_owned()]
        );
        write_test_file(&root, "pkg/paused_recent.md", b"# paused", recent_ms);
        assert!(engine.set_include_software_packages(&id, true));
        engine.scan_all();
        let pe = engine.folders()[0]
            .pending
            .iter()
            .find(|e| e.rel_path == "pkg/paused_recent.md")
            .unwrap();
        assert_eq!(pe.already_there, Some(true));
        clock.advance_ms(310_000);
        assert!(engine.peek_delivery_check(false).is_none());
        assert!(
            engine
                .plan_mount_reads(false, HostReadConditions::default())
                .items
                .is_empty()
        );

        // A new software package landing later on an active folder while OFF is excluded silently.
        assert!(engine.resume_folder(&id));
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        write_test_file(
            &root,
            "late/node_modules/a.js",
            b"export {};",
            clock.now_ms() - 5_000,
        );
        engine.scan_all();
        let folder = &engine.folders()[0];
        assert!(
            folder
                .excluded_packages
                .contains(&"late/node_modules".to_owned())
        );
        assert!(
            !folder
                .pending
                .iter()
                .any(|e| e.rel_path.starts_with("late/node_modules/"))
        );
        assert!(folder.attention.is_none());
    }

    #[test]
    fn software_packages_photo_path_off_to_on_none_and_30d_restart_timeout() {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, FolderPhotoUpgradeState, PhotoCollectionCounts,
            PhotoCollectionRef, PhotoCollectionState, PhotoCollectionStatus,
        };
        use solstone_folder_sync::photo_metadata::{ExtractedPhotoMetadata, StillFormat};
        use solstone_folder_sync::photo_sync::PhotoEdgeMetadataResult;

        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("PhotoProj");
        fs::create_dir_all(&root).unwrap();
        let state = tmp.path().join("state");
        let now_ms = 1_795_689_610_000i64;
        let old_ms = now_ms - 10 * DAY_MS;

        write_test_file(&root, "pkg/boards.txt", b"a", old_ms);
        write_test_file(&root, "pkg/platform.txt", b"b", old_ms);
        write_test_file(&root, "pkg/cores/a.c", b"c", old_ms);
        write_test_file(&root, "pkg/variants/b.h", b"d", old_ms);
        write_test_file(&root, "pkg/icon.png", &minimal_png_bytes(), old_ms);
        write_test_file(&root, "outside.png", &minimal_png_bytes(), old_ms);

        let clock = TestClock::new(now_ms, 0);
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        let walk_init = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        )
        .unwrap();
        let (_, _, init_probes) = engine
            .plan_photo_metadata_probes(&id, &walk_init, false, HostReadConditions::default())
            .unwrap();
        assert_eq!(init_probes.len(), 1);
        assert_eq!(init_probes[0].rel_path, "outside.png");
        let make_probe_ok = |req: PhotoMetadataProbeRequest| PhotoMetadataProbeResult {
            request: req,
            outcome: PhotoEdgeMetadataResult::Extracted(Box::new(ExtractedPhotoMetadata {
                format: Some(StillFormat::Png),
                width: Some(1),
                height: Some(1),
                ..ExtractedPhotoMetadata::default()
            })),
        };
        engine
            .confirm_folder_from_walk_with_photo_probes(
                &id,
                Span::All,
                walk_init,
                init_probes.into_iter().map(make_probe_ok).collect(),
                false,
            )
            .unwrap();

        // Simulate completed initial scan with range="none" (!has_history).
        let base_status = |opted_in_history: bool| {
            let mut estimates = BTreeMap::new();
            estimates.insert(
                "30d".to_owned(),
                CollectionRangeEstimate {
                    photos: 1,
                    days: 1,
                    segments: 1,
                    thoughts: 1,
                    delta_photos: 1,
                    delta_days: 1,
                    delta_segments: 1,
                    delta_thoughts: 1,
                    covered: opted_in_history,
                    earliest_date: None,
                    left_out: 0,
                    left_out_reasons: BTreeMap::new(),
                },
            );
            PhotoCollectionStatus {
                contract_version: 1,
                collection: PhotoCollectionRef::Folder {
                    device_cid: "dev_1".to_owned(),
                    folder_id: id.clone(),
                },
                display_name: "PhotoProj".to_owned(),
                state: PhotoCollectionState::On,
                substate: "steady".to_owned(),
                interpretation: Some(FolderInterpretation::Mixed),
                keep_originals: false,
                selection_revision: Some("rev-1".to_owned()),
                attention: None,
                device_attention: Vec::new(),
                counts: PhotoCollectionCounts::default(),
                history_estimates: estimates,
                upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
                recognized_export: None,
            }
        };
        assert!(engine.next_photo_full_scan(&id, "linux").is_some());
        engine.mark_photo_full_scan_completed(&id, base_status(false));
        if let Some(ps) = engine.photo_states.get_mut(&id) {
            ps.pending_initial_range = None;
        }

        // Case 1: range == "none" -> flipping ON holds pkg/icon.png in pre_opt_in_excluded
        // BEFORE plan_metadata_probes -> 0 probes and 0 scan/changes!
        assert!(engine.set_include_software_packages(&id, true));
        let walk_on = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            true,
        )
        .unwrap();
        let (_, _, probes) = engine
            .plan_photo_metadata_probes(&id, &walk_on, false, HostReadConditions::default())
            .unwrap();
        assert!(
            !probes.iter().any(|p| p.rel_path == "pkg/icon.png"),
            "range=none must emit 0 EXIF/header probes for uncovered package PNGs"
        );
        engine.apply_walk_with_photo_probes(&id, Ok(walk_on), Vec::new(), false);
        assert!(
            engine
                .photo_state(&id)
                .unwrap()
                .is_pre_opt_in_excluded("pkg/icon.png")
        );
        assert!(engine.next_photo_changes(&id).iter().all(|c| {
            c.added_or_updated
                .iter()
                .all(|u| u.relative_path != "pkg/icon.png")
        }));

        // Case 2: range == "30d" (persisted history_opted_in across restart with last_status == None)
        assert!(engine.set_include_software_packages(&id, false));
        engine.scan_all();
        engine.mark_photo_status_reported(&id, "authorized".to_owned(), None, base_status(true));
        // Reopen engine from disk (simulates restart where `last_status` is skipped / None).
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock);
        engine.set_journal_lists_folder_photos(Some(true));
        assert!(engine.photo_state(&id).unwrap().last_status.is_none());
        assert!(
            engine
                .photo_state(&id)
                .unwrap()
                .has_photo_history_opted_in()
        );

        // Flip ON -> simulate probe timeout (0 probe results delivered).
        assert!(engine.set_include_software_packages(&id, true));
        let walk_on = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            true,
        )
        .unwrap();
        let (_, _, probes) = engine
            .plan_photo_metadata_probes(&id, &walk_on, false, HostReadConditions::default())
            .unwrap();
        let pkg_probe = probes
            .iter()
            .find(|p| p.rel_path == "pkg/icon.png")
            .cloned()
            .expect("range=30d must plan probe for uncovered package PNG");
        engine.apply_walk_with_photo_probes(&id, Ok(walk_on.clone()), Vec::new(), false);
        assert!(
            !engine
                .photo_state(&id)
                .unwrap()
                .uncovered_software_prefixes
                .is_empty(),
            "probe timeout must keep uncovered_software_prefixes active"
        );
        assert!(
            engine.next_photo_full_scan(&id, "linux").is_none(),
            "full scan must wait until uncovered package PNGs finish probing"
        );
        assert!(engine.next_photo_changes(&id).iter().all(|c| {
            c.added_or_updated
                .iter()
                .all(|u| u.relative_path != "pkg/icon.png")
        }));

        // Now complete the probe -> prefix clears and full scan includes pkg/icon.png!
        let probe_res = PhotoMetadataProbeResult {
            request: pkg_probe,
            outcome: PhotoEdgeMetadataResult::Extracted(Box::new(ExtractedPhotoMetadata {
                format: Some(StillFormat::Png),
                width: Some(1),
                height: Some(1),
                ..ExtractedPhotoMetadata::default()
            })),
        };
        engine.apply_walk_with_photo_probes(&id, Ok(walk_on), vec![probe_res], false);
        assert!(
            engine
                .photo_state(&id)
                .unwrap()
                .uncovered_software_prefixes
                .is_empty()
        );
        let (_start, batches, _finish) = engine
            .next_photo_full_scan(&id, "linux")
            .expect("full scan must fire once uncovered package PNGs are probed");
        assert!(
            batches
                .iter()
                .flat_map(|b| &b.candidates)
                .any(|item| item.relative_path == "pkg/icon.png")
        );
    }

    #[test]
    fn software_packages_stage1_to_3_zero_probes_on_tier2_with_negative_twin_and_entry_error() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("SdkProj");
        fs::create_dir_all(&root).unwrap();
        let now_ms = 1_795_689_610_000i64;
        let t = now_ms - 60_000;

        // Tier-2 SDK (bin/ + lib/ + include/, >= 30 files, NO Tier-1 markers) containing local PNGs
        for i in 0..12 {
            write_test_file(&root, &format!("sdk/bin/tool{i:02}"), b"elf", t);
            write_test_file(&root, &format!("sdk/lib/lib{i:02}.a"), b"arch", t);
            write_test_file(&root, &format!("sdk/include/h{i:02}.h"), b"#pragma once", t);
        }
        write_test_file(&root, "sdk/include/diagram.png", &minimal_png_bytes(), t);

        let cancel = AtomicBool::new(false);
        let cache = HashMap::new();
        let walk_pkg_only =
            walk_folder_system_with_options(&root, &Recents::default(), &cancel, &cache, false)
                .unwrap();
        assert_eq!(walk_pkg_only.excluded_packages, vec!["sdk".to_owned()]);
        assert!(walk_pkg_only.files.is_empty());
        assert_eq!(walk_pkg_only.png_mark_disk_probes, 0);
        assert_eq!(walk_pkg_only.xattr_probes, 0);
        assert!(!walk_pkg_only.limited_mount);

        // Negative twin 1: add one PNG outside sdk/ -> exactly 1 PNG probe & 1 xattr probe.
        write_test_file(&root, "owner.png", &minimal_png_bytes(), t);
        let walk_with_owner =
            walk_folder_system_with_options(&root, &Recents::default(), &cancel, &cache, false)
                .unwrap();
        assert_eq!(walk_with_owner.files.len(), 1);
        assert_eq!(walk_with_owner.files[0].rel_path, "owner.png");
        assert_eq!(walk_with_owner.png_mark_disk_probes, 1);
        assert_eq!(walk_with_owner.xattr_probes, 1);

        // Negative twin 2: toggle include_software_packages == true -> probes inside sdk/ run.
        let walk_included =
            walk_folder_system_with_options(&root, &Recents::default(), &cancel, &cache, true)
                .unwrap();
        assert!(walk_included.excluded_packages.is_empty());
        assert_eq!(walk_included.png_mark_disk_probes, 2);
        assert!(walk_included.xattr_probes >= 37);

        // An unreadable candidate directory and a single-entry open/stat error inside
        // a readable candidate directory both record the directory in
        // unreachable_prefixes (`complete == false`) and never classify it as excluded.
        let nm = root.join("node_modules");
        write_test_file(&root, "node_modules/a.js", b"1", t);
        fs::set_permissions(&nm, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&nm).is_err() {
            let walk_unreadable =
                walk_folder_system_with_options(&root, &Recents::default(), &cancel, &cache, false)
                    .unwrap();
            assert!(!walk_unreadable.complete);
            assert!(
                walk_unreadable
                    .unreachable_prefixes
                    .contains("node_modules")
            );
            assert!(
                !walk_unreadable
                    .excluded_packages
                    .contains(&"node_modules".to_owned())
            );
        }
        fs::set_permissions(&nm, fs::Permissions::from_mode(0o755)).unwrap();

        // Single-entry non-symlink open/stat error while readdir succeeds (mode 0o400
        // lets readdir list entries while openat2 fails with EACCES): must NOT
        // classify partial children when OFF, and must record the dir unreachable.
        let entry_err_dir = root.join("entry_err_pkg/node_modules");
        write_test_file(&root, "entry_err_pkg/node_modules/a.js", b"1", t);
        fs::set_permissions(&entry_err_dir, fs::Permissions::from_mode(0o400)).unwrap();
        if fs::metadata(entry_err_dir.join("a.js")).is_err() {
            let walk_entry_err =
                walk_folder_system_with_options(&root, &Recents::default(), &cancel, &cache, false)
                    .unwrap();
            assert!(!walk_entry_err.complete);
            assert!(
                walk_entry_err
                    .unreachable_prefixes
                    .contains("entry_err_pkg/node_modules")
            );
            assert!(
                !walk_entry_err
                    .excluded_packages
                    .contains(&"entry_err_pkg/node_modules".to_owned())
            );
            assert!(
                !walk_entry_err
                    .silent_excluded_packages
                    .contains(&"entry_err_pkg/node_modules".to_owned())
            );
        }
        fs::set_permissions(&entry_err_dir, fs::Permissions::from_mode(0o755)).unwrap();

        // A dangling symlink inside an ordinary project folder must not blind
        // sibling files or subdirectories under either toggle state.
        let proj = root.join("Projects");
        write_test_file(&root, "Projects/note.md", b"# note", t);
        write_test_file(&root, "Projects/sub/doc.md", b"# doc", t);
        std::os::unix::fs::symlink("missing_target", proj.join("broken_link")).unwrap();
        for include_sw in [false, true] {
            let walk_sym = walk_folder_system_with_options(
                &root,
                &Recents::default(),
                &cancel,
                &cache,
                include_sw,
            )
            .unwrap();
            assert!(!walk_sym.complete);
            assert!(
                walk_sym
                    .files
                    .iter()
                    .any(|f| f.rel_path == "Projects/note.md")
            );
            assert!(
                walk_sym
                    .files
                    .iter()
                    .any(|f| f.rel_path == "Projects/sub/doc.md")
            );
        }
        fs::remove_file(proj.join("broken_link")).unwrap();

        // A dangling symlink inside a Phase-A (`node_modules`) or Phase-B (`sdk`)
        // excluded package must not poison `complete` or `unreadable` for the folder.
        std::os::unix::fs::symlink("missing_bin", root.join("node_modules/broken_bin")).unwrap();
        std::os::unix::fs::symlink("missing_so", root.join("sdk/lib/broken.so")).unwrap();
        let walk_pkg_sym_off =
            walk_folder_system_with_options(&root, &Recents::default(), &cancel, &cache, false)
                .unwrap();
        assert!(walk_pkg_sym_off.complete);
        assert_eq!(walk_pkg_sym_off.unreadable, 0);
        let walk_pkg_sym_on =
            walk_folder_system_with_options(&root, &Recents::default(), &cancel, &cache, true)
                .unwrap();
        assert!(!walk_pkg_sym_on.complete);
        assert_eq!(walk_pkg_sym_on.unreadable, 2);
        fs::remove_file(root.join("node_modules/broken_bin")).unwrap();
        fs::remove_file(root.join("sdk/lib/broken.so")).unwrap();

        // Readable `my-cpp/include` (300 `.h`) + unreadable `my-cpp/src` (300 `.cpp`)
        // must not cause Phase B to classify `my-cpp` as a header SDK from a partial
        // listing or retire tracked/pending files under `my-cpp/src`.
        let cpp_root = tmp.path().join("CppProj");
        fs::create_dir_all(&cpp_root).unwrap();
        for i in 0..300 {
            write_test_file(
                &cpp_root,
                &format!("my-cpp/include/h{i:03}.h"),
                b"int x;",
                t,
            );
            write_test_file(&cpp_root, &format!("my-cpp/src/s{i:03}.cpp"), b"int y;", t);
        }
        let cpp_src = cpp_root.join("my-cpp/src");
        fs::set_permissions(&cpp_src, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&cpp_src).is_err() {
            let walk_cpp = walk_folder_system_with_options(
                &cpp_root,
                &Recents::default(),
                &cancel,
                &cache,
                false,
            )
            .unwrap();
            assert!(!walk_cpp.complete);
            assert!(walk_cpp.unreachable_prefixes.contains("my-cpp/src"));
            assert!(
                !walk_cpp.excluded_packages.contains(&"my-cpp".to_owned()),
                "Phase B must not exclude an ancestor of an unreachable directory"
            );
            assert!(
                !walk_cpp.retire_prefixes.contains(&"my-cpp".to_owned()),
                "Phase B must not retire an ancestor of an unreachable directory"
            );
        }
        fs::set_permissions(&cpp_src, fs::Permissions::from_mode(0o755)).unwrap();

        // A blocked parent directory preserves prior `excluded_packages` while OFF and
        // still-blocked `software_span_prefixes` when ON, across both regular scans
        // and "bring in older files" confirmation.
        let blocked_state = tmp.path().join("blocked_state");
        let blocked_root = tmp.path().join("BlockedRoot");
        write_test_file(&blocked_root, "drive/sdk/node_modules/a.js", b"1", t);
        let clock = TestClock::new(now_ms, 0);
        let mut engine = Engine::open(blocked_state, tmp.path().to_path_buf(), clock);
        let bid = engine.begin_setup(&blocked_root, None).unwrap();
        engine.confirm_folder(&bid, Span::Last30Days).unwrap();
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec!["drive/sdk/node_modules".to_owned()]
        );
        let blocked_walk = WalkOutcome {
            root_resident: true,
            complete: false,
            unreachable_prefixes: BTreeSet::from(["drive".to_owned()]),
            ..WalkOutcome::default()
        };
        engine.apply_walk(&bid, Ok(blocked_walk.clone()));
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec!["drive/sdk/node_modules".to_owned()]
        );
        assert!(
            engine.folders()[0]
                .inventory
                .has_outside("drive/sdk/node_modules")
        );
        engine
            .confirm_folder_from_walk_with_photo_probes(
                &bid,
                Span::All,
                blocked_walk.clone(),
                Vec::new(),
                false,
            )
            .unwrap();
        assert_eq!(
            engine.folders()[0].excluded_packages,
            vec!["drive/sdk/node_modules".to_owned()]
        );
        assert!(
            engine.folders()[0]
                .inventory
                .has_outside("drive/sdk/node_modules")
        );
        assert!(engine.set_include_software_packages(&bid, true));
        assert!(
            engine.folders()[0]
                .software_span_prefixes
                .contains("drive/sdk/node_modules")
        );
        engine
            .confirm_folder_from_walk_with_photo_probes(
                &bid,
                Span::Last30Days,
                blocked_walk,
                Vec::new(),
                false,
            )
            .unwrap();
        assert!(
            engine.folders()[0]
                .software_span_prefixes
                .contains("drive/sdk/node_modules")
        );
        assert!(
            engine.folders()[0]
                .inventory
                .has_outside("drive/sdk/node_modules")
        );

        // Previously-excluded Tier-2 package with an unreachable child subdir must keep "sdk"
        // excluded and filter readable sibling files/photos out of pending and photo_state.
        let sdk_state = tmp.path().join("sdk_blocked_state");
        let sdk_root = tmp.path().join("SdkBlockedRoot");
        for i in 0..12 {
            write_test_file(&sdk_root, &format!("sdk/bin/tool{i:02}"), b"exe", t);
            write_test_file(&sdk_root, &format!("sdk/lib/lib{i:02}.a"), b"lib", t);
            write_test_file(&sdk_root, &format!("sdk/include/h{i:02}.h"), b"h", t);
        }
        write_test_file(
            &sdk_root,
            "sdk/include/diagram.png",
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x00IEND\xaeB`\x82",
            t,
        );
        write_test_file(&sdk_root, "owner.md", b"# owner\n", t);

        let sdk_clock = TestClock::new(now_ms, 0);
        let mut sdk_engine = Engine::open(sdk_state, tmp.path().to_path_buf(), sdk_clock.clone());
        sdk_engine.set_journal_lists_folder_photos(Some(true));
        let sid = sdk_engine.begin_setup(&sdk_root, None).unwrap();
        assert!(sdk_engine.set_include_software_packages(&sid, true));
        sdk_engine.confirm_folder(&sid, Span::All).unwrap();
        sdk_clock.advance_ms(600_000);
        while let Some(d) = sdk_engine.next_delivery(false) {
            sdk_engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }
        assert!(sdk_engine.folders()[0].files["sdk/bin/tool00"].delivered_to_journal);
        assert!(sdk_engine.set_include_software_packages(&sid, false));
        sdk_engine.scan_all();
        assert_eq!(
            sdk_engine.folders()[0].excluded_packages,
            vec!["sdk".to_owned()]
        );
        assert!(sdk_engine.folders()[0].files["sdk/bin/tool00"].excluded_software_package);

        write_test_file(
            &sdk_root,
            "sdk/include/new_header.h",
            b"// new\n",
            t + 10_000,
        );
        let sdk_lib = sdk_root.join("sdk/lib");
        fs::set_permissions(&sdk_lib, fs::Permissions::from_mode(0o000)).unwrap();
        sdk_engine.scan_all();
        fs::set_permissions(&sdk_lib, fs::Permissions::from_mode(0o755)).unwrap();
        if fs::metadata(&sdk_lib).is_ok() && std::env::var_os("USER").is_none_or(|u| u != "root") {
            let folder = &sdk_engine.folders()[0];
            assert_eq!(folder.excluded_packages, vec!["sdk".to_owned()]);
            assert!(folder.files["sdk/bin/tool00"].excluded_software_package);
            assert!(
                !folder
                    .pending
                    .iter()
                    .any(|ev| ev.rel_path.starts_with("sdk/")),
                "readable sibling files under preserved sdk must never leak into pending"
            );
            assert!(
                !sdk_engine
                    .photo_state(&sid)
                    .unwrap()
                    .items
                    .values()
                    .any(|item| item.rel_path.starts_with("sdk/")),
                "readable images under preserved sdk must never leak into photo_state.items"
            );
        }
    }

    #[test]
    fn idle_walks_defer_inventory_through_saves_until_checkpoint_or_membership_change() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Watched");
        fs::create_dir_all(&root).unwrap();
        let t0: i64 = 1_798_500_000_000;
        write_test_file(&root, "note.md", b"# hello\n", t0 - 60_000);

        let clock = TestClock::new(t0, 0);
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                notes: true,
                documents: false,
                transcripts: false,
                photos: false,
                screenshots: false,
                other: false,
            },
        );
        engine.confirm_folder(&id, Span::Today).unwrap();

        let ledger_path = state.join(LEDGER_FILE);
        let bytes_initial = fs::read(&ledger_path).unwrap();
        let ino_initial = fs::metadata(&ledger_path).unwrap().ino();

        // 1. Five idle walks advancing 5s each (< 300s): 0 rewrites, apply_walk returns false,
        //    in-memory Inventory::through still advances to t0 + 25_000.
        for step in 1..=5 {
            clock.advance_ms(5_000);
            let walk = walk_folder_system_with_options(
                &root,
                &Recents::default(),
                &AtomicBool::new(false),
                &HashMap::new(),
                false,
            );
            assert!(
                !engine.apply_walk(&id, walk),
                "idle walk {step} must return false"
            );
            assert_eq!(fs::read(&ledger_path).unwrap(), bytes_initial);
            assert_eq!(fs::metadata(&ledger_path).unwrap().ino(), ino_initial);
            assert_eq!(
                engine.folders()[0].inventory.through(),
                Some(t0 + step * 5_000)
            );
        }

        // 2. Non-vacuous in-memory `through` freshness: drop a file whose modified_ms sits
        //    strictly in (persisted_through=t0, latest_walk_through=t0+25_000).
        let mid_mtime = t0 + 10_000;
        write_test_file(&root, "copied_old.md", b"# copied\n", mid_mtime);
        clock.advance_ms(5_000); // now = t0 + 30_000
        let walk_copy = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        assert!(engine.apply_walk(&id, walk_copy));
        let ev = engine.folders()[0]
            .pending
            .iter()
            .find(|e| e.rel_path == "copied_old.md")
            .expect("copied_old.md must be queued");
        assert_eq!(ev.already_there, Some(false));
        assert_eq!(ev.event_ms, t0 + 30_000);

        // 3. Five-minute checkpoint rewrites ledger.json, then post-checkpoint idle walk
        //    at +5_000 returns false and leaves bytes/inode unchanged (persisted_through updated).
        let bytes_before_cp = fs::read(&ledger_path).unwrap();
        clock.advance_ms(INVENTORY_THROUGH_CHECKPOINT_MS);
        let cp_time = clock.now_ms();
        let walk_cp = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        assert!(engine.apply_walk(&id, walk_cp));
        let bytes_after_cp = fs::read(&ledger_path).unwrap();
        let ino_after_cp = fs::metadata(&ledger_path).unwrap().ino();
        assert_ne!(bytes_after_cp, bytes_before_cp);
        let reopened_cp = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        assert_eq!(reopened_cp.folders()[0].inventory.through(), Some(cp_time));

        clock.advance_ms(5_000);
        let walk_post_cp = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        assert!(
            !engine.apply_walk(&id, walk_post_cp),
            "post-checkpoint idle walk must return false"
        );
        assert_eq!(fs::read(&ledger_path).unwrap(), bytes_after_cp);
        assert_eq!(fs::metadata(&ledger_path).unwrap().ino(), ino_after_cp);

        // 4. Negative twins (< 300s): every structural Inventory change or backward clock
        //    must rewrite ledger.json immediately and survive reopen.
        // 4a. Skipped file added.
        clock.advance_ms(5_000);
        write_test_file(&root, "ignored.bin", b"bin", clock.now_ms() - 10_000);
        let walk_skip = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        assert!(engine.apply_walk(&id, walk_skip));
        assert_ne!(fs::read(&ledger_path).unwrap(), bytes_after_cp);
        let bytes_after_skip = fs::read(&ledger_path).unwrap();
        let reopened_skip = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        assert_eq!(
            reopened_skip.folders()[0].inventory.through(),
            Some(clock.now_ms())
        );

        // 4b. Settling (freshly written) file added.
        clock.advance_ms(5_000);
        write_test_file(&root, "fresh.md", b"# fresh\n", clock.now_ms());
        let walk_settle = walk_folder_system_with_options(
            &root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        assert!(engine.apply_walk(&id, walk_settle));
        let bytes_after_settle = fs::read(&ledger_path).unwrap();
        assert_ne!(bytes_after_settle, bytes_after_skip);
        let reopened_settle = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        assert_eq!(
            reopened_settle.folders()[0].inventory.through(),
            Some(clock.now_ms())
        );
        assert!(
            !reopened_settle.folders()[0].files.contains_key("fresh.md"),
            "fresh.md must stay unsettled and out of folder.files"
        );
        assert!(
            serde_json::to_value(&reopened_settle.folders()[0].inventory).unwrap()["settling"]
                .get("fresh.md")
                .is_some(),
            "settling entry for fresh.md must survive Engine::open"
        );

        // 4c. Outside prefix added in isolation (only inventory.outside changes;
        //     files, excluded_packages, skipped, settling, and root identity stay unchanged).
        let iso_state = tmp.path().join("iso_outside_state");
        let iso_root = tmp.path().join("IsoOutside");
        fs::create_dir_all(&iso_root).unwrap();
        let mut iso_engine =
            Engine::open(iso_state.clone(), tmp.path().to_path_buf(), clock.clone());
        let iso_id = iso_engine.begin_setup(&iso_root, None).unwrap();
        iso_engine.confirm_folder(&iso_id, Span::Today).unwrap();
        let iso_seed = walk_folder_system_with_options(
            &iso_root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        let _ = iso_engine.apply_walk(&iso_id, iso_seed);
        let iso_ledger = iso_state.join(LEDGER_FILE);
        let bytes_before_outside = fs::read(&iso_ledger).unwrap();
        clock.advance_ms(5_000);
        let mut walk_outside = walk_folder_system_with_options(
            &iso_root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        )
        .unwrap();
        walk_outside
            .unreachable_prefixes
            .insert("unreadable_dir".to_owned());
        assert!(iso_engine.apply_walk(&iso_id, Ok(walk_outside)));
        assert_ne!(fs::read(&iso_ledger).unwrap(), bytes_before_outside);
        let reopened_outside = Engine::open(iso_state, tmp.path().to_path_buf(), clock.clone());
        assert!(
            reopened_outside.folders()[0]
                .inventory
                .has_outside("unreadable_dir")
        );
        assert_eq!(
            reopened_outside.folders()[0].inventory.through(),
            Some(clock.now_ms())
        );

        // 4d. Backward clock step in isolation (empty confirmed folder so no untracked
        //     file can become unsettled; same_membership stays true and only
        //     now_through < saved_through triggers the save).
        let back_state = tmp.path().join("iso_back_state");
        let back_root = tmp.path().join("IsoBack");
        fs::create_dir_all(&back_root).unwrap();
        let mut back_setup =
            Engine::open(back_state.clone(), tmp.path().to_path_buf(), clock.clone());
        let back_id = back_setup.begin_setup(&back_root, None).unwrap();
        back_setup.confirm_folder(&back_id, Span::Today).unwrap();
        let back_seed = walk_folder_system_with_options(
            &back_root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        let _ = back_setup.apply_walk(&back_id, back_seed);
        let back_ledger = back_state.join(LEDGER_FILE);
        let bytes_before_back = fs::read(&back_ledger).unwrap();
        let back_ms = clock.now_ms() - 60_000;
        let back_clock = TestClock::new(back_ms, 0);
        let mut back_engine =
            Engine::open(back_state.clone(), tmp.path().to_path_buf(), back_clock);
        let walk_back = walk_folder_system_with_options(
            &back_root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        assert!(back_engine.apply_walk(&back_id, walk_back));
        assert_ne!(fs::read(&back_ledger).unwrap(), bytes_before_back);
        let reopened_back = Engine::open(back_state, tmp.path().to_path_buf(), clock.clone());
        assert_eq!(
            reopened_back.folders()[0].inventory.through(),
            Some(back_ms)
        );

        // 4e. None -> Some(_) on upgraded legacy ledger in isolation (start from a
        //     confirmed empty folder's saved ledger with matching root_is_mountpoint and
        //     root_fs_type, stripping only the "inventory" key).
        let legacy_state = tmp.path().join("legacy_state");
        let legacy_root = tmp.path().join("IsoLegacy");
        fs::create_dir_all(&legacy_root).unwrap();
        let mut legacy_setup = Engine::open(
            legacy_state.clone(),
            tmp.path().to_path_buf(),
            clock.clone(),
        );
        let legacy_id = legacy_setup.begin_setup(&legacy_root, None).unwrap();
        legacy_setup
            .confirm_folder(&legacy_id, Span::Today)
            .unwrap();
        let legacy_seed = walk_folder_system_with_options(
            &legacy_root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        let _ = legacy_setup.apply_walk(&legacy_id, legacy_seed);
        let legacy_ledger_path = legacy_state.join(LEDGER_FILE);
        let mut legacy_val: serde_json::Value =
            serde_json::from_slice(&fs::read(&legacy_ledger_path).unwrap()).unwrap();
        legacy_val["folders"][0]
            .as_object_mut()
            .unwrap()
            .remove("inventory");
        let bytes_before_legacy = serde_json::to_vec(&legacy_val).unwrap();
        fs::write(&legacy_ledger_path, &bytes_before_legacy).unwrap();
        let mut legacy_engine = Engine::open(
            legacy_state.clone(),
            tmp.path().to_path_buf(),
            clock.clone(),
        );
        assert_eq!(legacy_engine.folders()[0].inventory.through(), None);
        let walk_legacy = walk_folder_system_with_options(
            &legacy_root,
            &Recents::default(),
            &AtomicBool::new(false),
            &HashMap::new(),
            false,
        );
        assert!(legacy_engine.apply_walk(&legacy_id, walk_legacy));
        assert_ne!(fs::read(&legacy_ledger_path).unwrap(), bytes_before_legacy);
        let reopened_legacy = Engine::open(legacy_state, tmp.path().to_path_buf(), clock.clone());
        assert_eq!(
            reopened_legacy.folders()[0].inventory.through(),
            Some(clock.now_ms())
        );

        // 5. Failed structural save (unwritable state_dir) sets unsaved, flush_pending_inventory
        //    is a no-op while unsaved, and next direct apply_walk persists once writable.
        if std::env::var_os("USER").is_none_or(|u| u != "root") {
            let mut rec_engine =
                Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
            let before_fail_bytes = fs::read(&ledger_path).unwrap();
            fs::set_permissions(&state, fs::Permissions::from_mode(0o555)).unwrap();
            clock.advance_ms(5_000);
            write_test_file(&root, "skipped_fail.bin", b"x", clock.now_ms() - 10_000);
            let walk_fail = walk_folder_system_with_options(
                &root,
                &Recents::default(),
                &AtomicBool::new(false),
                &HashMap::new(),
                false,
            );
            rec_engine.apply_walk(&id, walk_fail);
            assert!(
                rec_engine.unsaved.get(),
                "write into 0555 state_dir must fail"
            );
            assert_eq!(fs::read(&ledger_path).unwrap(), before_fail_bytes);
            // Restore permissions, verify flush_pending_inventory skips while unsaved == true.
            fs::set_permissions(&state, fs::Permissions::from_mode(0o755)).unwrap();
            rec_engine.flush_pending_inventory();
            assert_eq!(
                fs::read(&ledger_path).unwrap(),
                before_fail_bytes,
                "flush_pending_inventory must skip while unsaved is true"
            );
            // Direct apply_walk without calling save_what_is_owed must persist pending state.
            clock.advance_ms(5_000);
            let walk_recover = walk_folder_system_with_options(
                &root,
                &Recents::default(),
                &AtomicBool::new(false),
                &HashMap::new(),
                false,
            );
            rec_engine.apply_walk(&id, walk_recover);
            assert!(!rec_engine.unsaved.get());
            assert_ne!(fs::read(&ledger_path).unwrap(), before_fail_bytes);
            let reopened_rec = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
            assert_eq!(
                reopened_rec.folders()[0].inventory.through(),
                Some(clock.now_ms())
            );
            assert_eq!(
                reopened_rec.folders()[0]
                    .inventory
                    .sight("skipped_fail.bin", 0, clock.now_ms(), false)
                    .already_there,
                Some(true),
                "skipped_fail.bin membership must persist after recovery save"
            );
        }

        // 6. Corrupt ledger (list_fault.is_some()): flush_pending_inventory does 0 writes.
        let corrupt_state = tmp.path().join("corrupt_state");
        fs::create_dir_all(&corrupt_state).unwrap();
        let corrupt_path = corrupt_state.join(LEDGER_FILE);
        fs::write(&corrupt_path, b"{not valid json").unwrap();
        let corrupt_engine = Engine::open(corrupt_state, tmp.path().to_path_buf(), clock);
        assert!(corrupt_engine.list_fault.is_some());
        corrupt_engine.flush_pending_inventory();
        assert_eq!(fs::read(&corrupt_path).unwrap(), b"{not valid json");
    }

    #[test]
    fn confirm_folder_batched_pending_replace_matches_ordering_for_resident_nonresident_and_duplicates()
     {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("ConfirmOrder");
        fs::create_dir_all(&root).unwrap();
        let t0: i64 = 1_798_500_000_000;
        write_test_file(&root, "dup.pdf", b"pdf-1", t0 - 10_000);
        write_test_file(&root, "mid.pdf", b"pdf-2", t0 - 9_000);
        write_test_file(&root, "cloud.pdf", b"pdf-3", t0 - 8_000);

        let clock = TestClock::new(t0, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                notes: false,
                documents: true,
                transcripts: false,
                photos: false,
                screenshots: false,
                other: false,
            },
        );

        let stamp = clock.stamp_at(t0 - 20_000);
        let make_pending = |rel: &str, verb: ActivityVerb, delivery: DeliveryMode| PendingEvent {
            id: format!("pre-{rel}"),
            rel_path: rel.to_owned(),
            previous_path: (verb == ActivityVerb::Renamed).then(|| format!("old-{rel}")),
            verb,
            already_there: Some(true),
            kind: FileKind::Document,
            delivery,
            event_ms: t0 - 20_000,
            observed_ms: t0 - 20_000,
            offset_s: 0,
            window: stamp.window(),
            window_end_ms: stamp.window_end_ms(),
            metadata: PlatformMetadata {
                mime: None,
                extension: Some("pdf".to_owned()),
                size_bytes: 5,
                created_ms: Some(t0 - 20_000),
                modified_ms: t0 - 20_000,
                origin_url: None,
                referrer_url: None,
                origin_domain: None,
            },
            content_hash: None,
            note_payload: None,
            note_is_diff: false,
            is_revision: false,
            backfill: false,
            retry_at_ms: None,
            tries: 0,
            staged_file: None,
            from_mount_read: false,
        };
        // Pre-populate unrelated event + MetadataOnly Renamed events matching walked paths
        // (the one pending class waiting_paths does not skip).
        engine.ledger.folders[0].pending.push(make_pending(
            "unrelated.pdf",
            ActivityVerb::Added,
            DeliveryMode::MetadataOnly,
        ));
        engine.ledger.folders[0].pending.push(make_pending(
            "dup.pdf",
            ActivityVerb::Renamed,
            DeliveryMode::MetadataOnly,
        ));
        engine.ledger.folders[0].pending.push(make_pending(
            "cloud.pdf",
            ActivityVerb::Renamed,
            DeliveryMode::MetadataOnly,
        ));

        let make_walked = |rel: &str, resident: bool, mtime_ms: i64| WalkedFile {
            resident,
            rel_path: rel.to_owned(),
            inode: Some((1, mtime_ms as u64)),
            lasting_id: None,
            size_bytes: 5,
            mtime_ns: i128::from(mtime_ms) * 1_000_000,
            exact_mtime_ns: i128::from(mtime_ms) * 1_000_000,
            metadata: PlatformMetadata {
                mime: None,
                extension: Some("pdf".to_owned()),
                size_bytes: 5,
                created_ms: Some(mtime_ms),
                modified_ms: mtime_ms,
                origin_url: None,
                referrer_url: None,
                origin_domain: None,
            },
            is_screenshot: false,
        };
        // Duplicate `dup.pdf` with intervening `mid.pdf` plus non-resident metadata-only `cloud.pdf`
        // (with size > max_content_bytes so could_be_content returns false and it enters line 2986).
        let mut cloud = make_walked("cloud.pdf", false, t0 - 8_000);
        cloud.size_bytes = engine.supported.max_content_bytes + 1024;
        cloud.metadata.size_bytes = cloud.size_bytes;

        let walk = WalkOutcome {
            files: vec![
                make_walked("dup.pdf", true, t0 - 10_000),
                make_walked("mid.pdf", true, t0 - 9_000),
                cloud,
                make_walked("dup.pdf", true, t0 - 5_000),
            ],
            seen_dirs: BTreeSet::new(),
            mounted_subdirs: BTreeSet::new(),
            unreachable_prefixes: BTreeSet::new(),
            excluded_packages: Vec::new(),
            silent_excluded_packages: Vec::new(),
            retire_prefixes: Vec::new(),
            complete: true,
            unreadable: 0,
            deferred_partials: 0,
            limited_mount: true,
            root_resident: true,
            root_is_mountpoint: false,
            root_fs_type: None,
            png_marks_probed: Vec::new(),
            png_marks_cached: Vec::new(),
            #[cfg(test)]
            png_mark_disk_probes: 0,
            #[cfg(test)]
            xattr_probes: 0,
        };
        engine
            .confirm_folder_from_walk(&id, Span::All, walk)
            .unwrap();
        let pending_rels: Vec<&str> = engine.folders()[0]
            .pending
            .iter()
            .map(|e| e.rel_path.as_str())
            .collect();
        assert_eq!(
            pending_rels,
            vec!["unrelated.pdf", "mid.pdf", "cloud.pdf", "dup.pdf"],
            "batched retain must preserve move-to-end ordering for duplicates and replace MetadataOnly Renamed entries"
        );
        let dup_ev = engine.folders()[0]
            .pending
            .iter()
            .find(|e| e.rel_path == "dup.pdf")
            .unwrap();
        assert_eq!(dup_ev.verb, ActivityVerb::Added);
        assert_eq!(dup_ev.event_ms, t0 - 5_000);
        let cloud_ev = engine.folders()[0]
            .pending
            .iter()
            .find(|e| e.rel_path == "cloud.pdf")
            .unwrap();
        assert_eq!(cloud_ev.verb, ActivityVerb::Added);
        assert_eq!(cloud_ev.delivery, DeliveryMode::MetadataOnly);
    }

    #[test]
    fn photo_wanted_prep_context_returns_only_wanted_preps_without_cloning_unwanted_items() {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, FolderPhotoCandidate, PhotoCollectionRef, PhotoDeliveryMode,
        };
        use solstone_folder_sync::photo_sync::{PendingWantedLease, TrackedPhotoItem};

        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Photos");
        fs::create_dir_all(&root).unwrap();
        let clock = TestClock::new(1_798_500_000_000, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock);
        engine.set_journal_lists_folder_photos(Some(true));
        let id = engine.begin_setup(&root, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();

        let ps = engine.photo_states.entry(id.clone()).or_default();
        ps.scan_completed = true;
        ps.needs_full_scan = false;
        ps.needs_walk_before_full_scan = false;
        ps.pending_initial_range = None;
        ps.runtime_collection = Some(PhotoCollectionRef::Folder {
            device_cid: "dev1".to_owned(),
            folder_id: id.clone(),
        });
        ps.pre_opt_in_excluded.push(PreOptInEntry {
            rel_path: "excluded.jpg".to_owned(),
            inode: Some((1, 999)),
            lasting_id: None,
            size_bytes: Some(100),
            on_mount: false,
        });
        ps.rejected_headers.insert("bad.jpg".to_owned(), (100, 10));
        for i in 0..100usize {
            let cid = format!("cand_{i:03}");
            let rel = format!("img_{i:03}.jpg");
            let rev = format!("sz:100:mt:{i}");
            ps.items.insert(
                cid.clone(),
                TrackedPhotoItem {
                    candidate_id: cid.clone(),
                    rel_path: rel.clone(),
                    inode: Some((1, i as u64)),
                    size_bytes: 100,
                    mtime_ms: i as i64,
                    sidecar_path: None,
                    sidecar_sig: None,
                    revision: rev.clone(),
                    edited: false,
                    candidate: FolderPhotoCandidate {
                        candidate_id: cid.clone(),
                        item_id: cid.clone(),
                        relative_path: rel.clone(),
                        ..FolderPhotoCandidate::default()
                    },
                    synced_revision: Some(rev.clone()),
                    synced_rel_path: Some(rel),
                    synced_availability: None,
                    deferred_post_opt_in: false,
                    reprobe_required: false,
                },
            );
            if i < 2 {
                ps.pending_wanted.insert(
                    cid.clone(),
                    PendingWantedLease {
                        item: CollectionWantedItem {
                            candidate_id: cid,
                            submitter_local_id: None,
                            cloud_id: None,
                            relative_path: Some(format!("img_{i:03}.jpg")),
                            wanted_revision: format!("wrev_{i}"),
                            selection_revision: "srev_1".to_owned(),
                            delivery_mode: PhotoDeliveryMode::Preview512,
                            max_edge: Some(512),
                            max_bytes: 512 * 1024,
                            captured_at: None,
                            reason_kind: "keep".to_owned(),
                            can_report_gone: true,
                            lease_expires_at: None,
                        },
                        bound_revision: Some(rev),
                    },
                );
            }
        }

        let (_path, _allow_remote, healthy, preps) = engine
            .photo_wanted_prep_context(&id, false, HostReadConditions::default())
            .expect("prep context must be available");
        assert!(healthy);
        assert_eq!(preps.len(), 2);
        let cids: BTreeSet<&str> = preps
            .iter()
            .map(|p| p.item().candidate_id.as_str())
            .collect();
        assert_eq!(cids, BTreeSet::from(["cand_000", "cand_001"]));
    }

    #[test]
    fn walked_meta_releases_due_revisions_for_old_mtime_edits_and_renamed_cooldown_docs() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Docs");
        fs::create_dir_all(&root).unwrap();
        let t0: i64 = 1_798_500_000_000;
        write_test_file(&root, "edit_old.pdf", b"v1-old", t0 - 10_000);
        write_test_file(&root, "old.pdf", b"v1-rename", t0 - 10_000);

        let clock = TestClock::new(t0, 0);
        let mut engine = Engine::open(state, tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                notes: false,
                documents: true,
                transcripts: false,
                photos: false,
                screenshots: false,
                other: false,
            },
        );
        engine.confirm_folder(&id, Span::All).unwrap();
        // Deliver both initial PDFs so delivered_to_journal == true.
        clock.advance_ms(600_000);
        while let Some(d) = engine.next_delivery(false) {
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }
        assert!(engine.folders()[0].files["edit_old.pdf"].delivered_to_journal);
        assert!(engine.folders()[0].files["old.pdf"].delivered_to_journal);
        assert_eq!(engine.supported.document_revision_cooldown_ms, 3_600_000);

        // Case (a): Edit delivered doc with preserved old mtime <= now_ms - 3_600_000.
        let now_a = clock.now_ms();
        write_test_file(&root, "edit_old.pdf", b"v2-old-mtime", now_a - 3_600_001);
        engine.scan_all();
        assert!(
            engine.folders()[0]
                .pending
                .iter()
                .any(|e| e.rel_path == "edit_old.pdf" && e.verb == ActivityVerb::Revised),
            "old-mtime modified delivered doc must release ActivityVerb::Revised on the same walk"
        );

        // Case (b): Edit `old.pdf` to enter cooldown, advance past 1 hour, rename to `new.pdf`
        // (same inode) before the walk -> must emit ActivityVerb::Revised with rel_path == "new.pdf".
        let edit_t = clock.now_ms() - 5_000;
        write_test_file(&root, "old.pdf", b"v2-rename", edit_t);
        engine.scan_all();
        assert!(
            engine.folders()[0].files["old.pdf"]
                .pending_revision_save_ms
                .is_some()
        );
        clock.advance_ms(3_610_000);
        fs::rename(root.join("old.pdf"), root.join("new.pdf")).unwrap();
        engine.scan_all();
        assert!(
            engine.folders()[0]
                .pending
                .iter()
                .any(|e| e.rel_path == "new.pdf" && e.verb == ActivityVerb::Revised),
            "renamed cooldown-due doc must release ActivityVerb::Revised as new.pdf on the same walk"
        );
    }

    #[test]
    fn refused_files_survive_metadata_fallback_carry_rename_and_clear_on_resolution() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        let root = tmp.path().join("Docs");
        fs::create_dir_all(&root).unwrap();
        let t0: i64 = 1_798_500_000_000;
        write_test_file(&root, "bad.pdf", b"%PDF-1.4 refused", t0 - 10_000);

        let clock = TestClock::new(t0, 0);
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        let id = engine.begin_setup(&root, None).unwrap();
        engine.set_kinds(
            &id,
            FolderKinds {
                notes: true,
                documents: true,
                transcripts: false,
                photos: false,
                screenshots: false,
                other: false,
            },
        );
        engine.confirm_folder(&id, Span::All).unwrap();
        assert!(!engine.waiting_snapshot(Some(true)).has_refused);

        // 1. DeliveryOutcome::Refused marks bad.pdf refused; automatic MetadataOnly
        //    fallback acceptance MUST NOT clear refused_files!
        clock.advance_ms(600_000);
        let seg = engine.next_delivery(false).unwrap();
        assert_eq!(seg.events[0].delivery, DeliveryMode::Content);
        assert!(engine.record_outcome(
            &seg,
            DeliveryOutcome::Refused(BTreeSet::from([seg.events[0].id.clone()])),
        ));
        assert!(engine.waiting_snapshot(Some(true)).has_refused);

        let fallback = engine.next_delivery(false).unwrap();
        assert_eq!(fallback.events[0].delivery, DeliveryMode::MetadataOnly);
        assert!(engine.record_outcome(&fallback, DeliveryOutcome::Delivered));
        assert!(
            engine.waiting_snapshot(Some(true)).has_refused,
            "MetadataOnly fallback delivery must not erase refused_files"
        );

        // Reopening preserves refused_files from disk.
        let mut engine = Engine::open(state.clone(), tmp.path().to_path_buf(), clock.clone());
        assert!(engine.waiting_snapshot(Some(true)).has_refused);

        // 2. Rename carries refused_files from old_rel -> new_rel; deleting new_rel clears it.
        fs::rename(root.join("bad.pdf"), root.join("still_bad.pdf")).unwrap();
        engine.scan_all();
        assert!(engine.waiting_snapshot(Some(true)).has_refused);
        assert!(engine.folders()[0].refused_files.contains("still_bad.pdf"));
        assert!(!engine.folders()[0].refused_files.contains("bad.pdf"));

        fs::remove_file(root.join("still_bad.pdf")).unwrap();
        engine.scan_all();
        assert!(!engine.waiting_snapshot(Some(true)).has_refused);
        // Drain removal event before next subcase.
        clock.advance_ms(600_000);
        while let Some(d) = engine.next_delivery(false) {
            engine.record_outcome(&d, DeliveryOutcome::Delivered);
        }

        // 3. DeliveredWithDetails { skipped } and { refused } both set has_refused;
        //    editing the file clears it, and clean content delivery keeps it clear.
        let t1 = clock.now_ms();
        write_test_file(&root, "skip.md", b"# skipped note", t1 - 10_000);
        write_test_file(&root, "refused2.md", b"# refused note", t1 - 10_000);
        engine.scan_all();
        clock.advance_ms(600_000);
        let seg = engine.next_delivery(false).unwrap();
        let skip_id = seg
            .events
            .iter()
            .find(|e| e.rel_path == "skip.md")
            .unwrap()
            .id
            .clone();
        let ref_id = seg
            .events
            .iter()
            .find(|e| e.rel_path == "refused2.md")
            .unwrap()
            .id
            .clone();
        assert!(engine.record_outcome(
            &seg,
            DeliveryOutcome::DeliveredWithDetails {
                refused: BTreeSet::from([ref_id]),
                skipped: BTreeSet::from([skip_id]),
            },
        ));
        assert!(engine.folders()[0].refused_files.contains("skip.md"));
        assert!(engine.folders()[0].refused_files.contains("refused2.md"));
        assert!(engine.waiting_snapshot(Some(true)).has_refused);
        // Drain MetadataOnly retry for refused2.md -> still refused!
        let retry_seg = engine.next_delivery(false).unwrap();
        assert_eq!(retry_seg.events[0].delivery, DeliveryMode::MetadataOnly);
        assert!(engine.record_outcome(&retry_seg, DeliveryOutcome::Delivered));
        assert!(engine.folders()[0].refused_files.contains("refused2.md"));

        // Editing both files clears refused_files on scan.
        let t2 = clock.now_ms();
        write_test_file(&root, "skip.md", b"# edited ok 1", t2 - 5_000);
        write_test_file(&root, "refused2.md", b"# edited ok 2", t2 - 5_000);
        engine.scan_all();
        assert!(!engine.waiting_snapshot(Some(true)).has_refused);
        // Also test clean sent_content == true directly clearing a pre-existing refusal.
        engine.ledger.folders[0]
            .refused_files
            .insert("skip.md".to_owned());
        clock.advance_ms(600_000);
        let clean_seg = engine.next_delivery(false).unwrap();
        assert!(engine.record_outcome(&clean_seg, DeliveryOutcome::Delivered));
        assert!(!engine.waiting_snapshot(Some(true)).has_refused);

        // 4. InvalidPermanent marks non-Removed events refused; set_kinds disabling that
        //    FileKind clears it.
        let t3 = clock.now_ms();
        write_test_file(&root, "perm.pdf", b"%PDF-1.4 invalid", t3 - 10_000);
        engine.scan_all();
        clock.advance_ms(600_000);
        let seg = engine.next_delivery(false).unwrap();
        assert!(engine.record_outcome(&seg, DeliveryOutcome::InvalidPermanent));
        assert!(engine.folders()[0].refused_files.contains("perm.pdf"));
        assert!(engine.waiting_snapshot(Some(true)).has_refused);

        engine.set_kinds(
            &id,
            FolderKinds {
                notes: true,
                documents: false,
                transcripts: false,
                photos: false,
                screenshots: false,
                other: false,
            },
        );
        assert!(!engine.waiting_snapshot(Some(true)).has_refused);

        // 5. FolderMode::Off and restart_setup clear refused_files.
        engine.set_kinds(
            &id,
            FolderKinds {
                notes: true,
                documents: true,
                transcripts: false,
                photos: false,
                screenshots: false,
                other: false,
            },
        );
        let t4 = clock.now_ms();
        write_test_file(&root, "off_clear.md", b"# will turn off", t4 - 10_000);
        engine.scan_all();
        clock.advance_ms(600_000);
        let seg = engine.next_delivery(false).unwrap();
        assert!(engine.record_outcome(&seg, DeliveryOutcome::InvalidPermanent));
        assert!(engine.waiting_snapshot(Some(true)).has_refused);
        engine.turn_off_folder(&id);
        assert!(!engine.waiting_snapshot(Some(true)).has_refused);
        assert!(engine.folders()[0].refused_files.is_empty());

        engine.turn_on_folder(&id);
        engine.confirm_folder(&id, Span::All).unwrap();
        clock.advance_ms(600_000);
        let seg = engine
            .next_delivery(false)
            .expect("turned-on folder must queue a delivery before restart_setup");
        assert!(engine.record_outcome(&seg, DeliveryOutcome::InvalidPermanent));
        assert!(engine.waiting_snapshot(Some(true)).has_refused);
        engine.restart_setup();
        assert!(!engine.waiting_snapshot(Some(true)).has_refused);
        assert!(engine.folders()[0].refused_files.is_empty());
    }
}
