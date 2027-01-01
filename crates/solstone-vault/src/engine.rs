// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The source: turning it on and off, scanning, closing windows, offering files to
//! deliver and taking the journal's answers, and the status it all adds up to.

use crate::{
    clock::{Clock, Stamp, Window},
    discover::{self, Refusal},
    outbox::{Delivery, Outbox},
    pending::{Key, Meta, Pending, PendingTx},
    platform::{self, DirFileIds},
    scan::{self, Note, VaultUnreadable, Walked},
    store,
    table::{FirstSync, Intake, Row, Table},
    wire::{self, Answer, Change, Line, MAX_FILE_BYTES, MAX_NOTE_BYTES},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// A window closes this long after it ends.
const WINDOW_GRACE_MS: i64 = 90_000;
/// The usual pause between scans.
const SCAN_INTERVAL: Duration = Duration::from_secs(60);
/// Scans slower than this get proportionally rarer.
const SLOW_SCAN: Duration = Duration::from_millis(600);
const MAX_SCAN_INTERVAL: Duration = Duration::from_secs(15 * 60);
/// A held `obsidian_note_ahead` window is tried again after this long.
const AHEAD_RETRY_MS: i64 = 5 * 60_000;
const BACKOFF_INITIAL_MS: i64 = 30_000;
const BACKOFF_MAX_MS: i64 = 15 * 60_000;
/// A long scan checkpoints durably this often, so a crash or a turn-off loses
/// at most this much work.
const CHECKPOINT_NOTES: usize = 2_000;
const CHECKPOINT_BYTES: usize = 64 * 1024 * 1024;
/// How often a first sync's sent count is saved mid-delivery.
const PROGRESS_SAVE_INTERVAL_MS: i64 = 30_000;

/// How long until the next scan, given how long the last one took: scanning stays
/// near 1% of one core.
pub fn next_scan_delay(last_scan: Duration) -> Duration {
    if last_scan > SLOW_SCAN {
        (last_scan * 100).min(MAX_SCAN_INTERVAL)
    } else {
        SCAN_INTERVAL
    }
}

/// How the turned-on source is going.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Phase {
    /// Waiting to ask the journal whether it already has this vault.
    #[default]
    Checking,
    /// The journal has this vault from another device; the owner decides.
    Confirm {
        device: Option<String>,
        last_synced_at: Option<String>,
    },
    Active,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
struct SourceState {
    enabled: bool,
    vault_root: Option<String>,
    vault_name: Option<String>,
    phase: Phase,
}

/// A vault this journal has from another device.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ListedVault {
    pub vault: String,
    pub device: Option<String>,
    #[serde(default)]
    pub last_synced_at: Option<String>,
}

/// What a finished scan means for the caller's schedule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScanOutcome {
    NotActive,
    Unreadable,
    Cancelled,
    Done,
}

/// What needs the owner's attention.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Attention {
    VaultUnreadable,
    PartUnreadable,
    FileRefused,
    Storage,
}

/// The one thing the source is doing, for the owner.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Off,
    Checking,
    Confirm,
    On,
    Paused,
    WaitingForJournalUpdate,
    NeedsAttention,
}

/// What the owner sees.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Status {
    pub state: State,
    pub vault: Option<String>,
    pub warning: Option<ListedVault>,
    pub last_checked_ms: Option<i64>,
    pub waiting: u64,
    /// Sealed outbox files queued to deliver (excluding unclosed 90s pending and aside).
    #[serde(default)]
    pub sealed_waiting: u64,
    pub first_sync: Option<FirstSync>,
    pub not_on_device: u64,
    pub too_large: u64,
    /// Refused window files set aside under `aside/`.
    #[serde(default)]
    pub aside_count: u64,
    pub attention: Option<Attention>,
}

const PART_UNREADABLE_THRESHOLD: u8 = 2;

#[derive(Default)]
struct Runtime {
    last_checked_ms: Option<i64>,
    not_on_device: u64,
    too_large: u64,
    vault_unreadable: bool,
    part_unreadable: bool,
    part_unreadable_streak: u8,
    storage_fault: bool,
    last_scan: Duration,
}

enum ReadNote {
    Text {
        text: String,
        hash: String,
    },
    TooLarge,
    /// Gone since the walk.
    Gone,
    /// There, but it couldn't be read.
    Unreadable,
}

enum Emitted {
    /// Placed in pending at this time.
    Placed {
        at: Stamp,
        actual_first_sight: bool,
        adopted: Option<(String, Option<Window>)>,
        found_delta: i64,
        displaced_removed: Option<String>,
    },
    /// Its window has already gone for this note and the clock has not moved past it.
    Deferred,
    /// The line would not fit in a file.
    TooLarge,
}

struct Emission<'a> {
    change: Change,
    vault: &'a str,
    path: &'a str,
    previous_path: Option<&'a str>,
    changed_at: Stamp,
    observed_at: Stamp,
    text: Option<&'a str>,
    content_hash: Option<&'a str>,
    first_sight: bool,
    sent_window: Option<&'a Window>,
    row_incarnation: Option<u64>,
    row_is_new: bool,
    row_was_sealed: bool,
    displaced_sealed_paths: &'a [String],
    live_incarnations: &'a LiveIncarnations,
}

struct PlannedRemoval {
    origin: String,
    stamp: Stamp,
    observed: Stamp,
    replaces_sealed_window: Option<Window>,
    coalesce_key: Option<Key>,
}

struct PlannedRestamp {
    old_key: Key,
    new_stamp: Stamp,
    coalesce_removed: Option<Key>,
}

struct PlannedTransfer {
    occupant_path: String,
    origin: String,
    sent_window: Option<Window>,
    as_displaced: bool,
    preserve_origin: Option<String>,
    restamp: Option<PlannedRestamp>,
    restamped_ms: Option<i64>,
    mark_rereport: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct StagedFile {
    window: Window,
    name: String,
    lines: u32,
    first_sight: u32,
    relative_path: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct SentUpdate {
    incarnation: Option<u64>,
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_path: Option<String>,
    window: Window,
    is_removed: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct CloseCommit {
    close_tx: u64,
    table_id: Option<String>,
    vault_name: Option<String>,
    files: Vec<StagedFile>,
    sent: Vec<SentUpdate>,
    damaged: Vec<Meta>,
    closed_keys: Vec<Key>,
}

struct StagedClose {
    closed: usize,
    files: Vec<StagedFile>,
    sent: Vec<SentUpdate>,
    damaged: Vec<Meta>,
    closed_keys: Vec<Key>,
}

/// A note that moved, ready to place in pending.
struct Rename<'a> {
    old: &'a str,
    path: &'a str,
    note: &'a Note,
    text: &'a str,
    hash: String,
    changed_at: Stamp,
    observed: Stamp,
}

/// A rename whose content did not change. It is stamped from the notes changed in
/// the same scan, so it waits until they have all been read.
struct PureRename<'a> {
    old: String,
    path: &'a str,
    note: &'a Note,
}

/// The earliest mtime among notes changed in this scan and newer than the previous
/// scan: when a rename's own link edits began.
struct EarliestChange {
    previous_scan_ms: Option<i64>,
    earliest_ms: Option<i64>,
}

impl EarliestChange {
    fn note(&mut self, mtime_ms: i64, now_ms: i64) {
        if mtime_ms <= now_ms
            && self
                .previous_scan_ms
                .is_some_and(|previous| mtime_ms > previous)
        {
            self.earliest_ms = Some(self.earliest_ms.map_or(mtime_ms, |ms| ms.min(mtime_ms)));
        }
    }
}

/// Told when placed notes have been saved with the table. Returning true means
/// the caller kept them, and the engine then drops those rows.
pub type IntakeHook = Arc<dyn Fn(&[Intake]) -> bool + Send + Sync>;

/// The source's whole held state, under one private directory.
pub struct Engine {
    root: PathBuf,
    clock: Arc<dyn Clock>,
    source: SourceState,
    table: Option<Table>,
    pending: Pending,
    outbox: Outbox,
    runtime: Runtime,
    retry_after_ms: Option<i64>,
    retry_step: u32,
    table_saved_ms: i64,
    table_dirty: bool,
    dir_file_ids: Option<Arc<DirFileIds>>,
    inventory_walk: bool,
    /// Paths already on disk when the open listing began. `None` while that
    /// listing could not see the whole vault.
    listing_paths: Option<BTreeSet<String>>,
    intake_buf: Vec<Intake>,
    intake_hook: Option<IntakeHook>,
    close_recovery_needed: bool,
    #[cfg(test)]
    fail_after_remove_keys: bool,
}

impl Engine {
    pub fn open(root: PathBuf, clock: Arc<dyn Clock>) -> io::Result<Self> {
        store::ensure_dir(&root)?;
        store::ensure_dir(&root.join("tables"))?;
        let source = load_source(&root.join("source.json"))?;
        let committed = load_committed_txs(&root)?;
        let pending = Pending::open_with_tx(&root.join("pending.log"), &committed)?;
        let outbox = Outbox::open(&root.join("outbox"), &root.join("aside"))?;
        let mut engine = Self {
            root,
            clock,
            source,
            table: None,
            pending,
            outbox,
            runtime: Runtime::default(),
            retry_after_ms: None,
            retry_step: 0,
            table_saved_ms: 0,
            table_dirty: false,
            dir_file_ids: None,
            inventory_walk: false,
            listing_paths: None,
            intake_buf: Vec::new(),
            intake_hook: None,
            close_recovery_needed: true,
            #[cfg(test)]
            fail_after_remove_keys: false,
        };
        engine.recover_close_commit()?;
        engine.close_recovery_needed = false;
        engine.outbox.restore_aside()?;
        if engine.source.enabled {
            let mut table = Table::load(&engine.table_path())?;
            // A restart saves the table before the source: stopped between the
            // two, the vault still gets its check before the first send.
            if engine.source.phase == Phase::Active && !table.first_send_done {
                engine.source.phase = Phase::Checking;
            }
            raise_next_incarnation(&mut table, &engine.pending);
            engine.table = Some(table);
        }
        engine.reconcile_legacy_outbox_overlap()?;
        Ok(engine)
    }

    /// Read each directory's file ids this way where the platform's file metadata
    /// carries none, so a rename pairs by file id before content.
    pub fn with_dir_file_ids(mut self, read: Arc<DirFileIds>) -> Self {
        self.dir_file_ids = Some(read);
        self
    }

    pub fn set_intake_hook(&mut self, hook: IntakeHook) {
        self.intake_hook = Some(hook);
    }

    pub fn known_note_paths(&self) -> Vec<String> {
        self.table
            .as_ref()
            .map(|table| table.rows.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn intakes(&self) -> Vec<Intake> {
        self.table
            .as_ref()
            .map(|table| table.intakes.clone())
            .unwrap_or_default()
    }

    /// Drop intakes that have already been counted. A failed save puts them back.
    pub fn ack_intakes(&mut self, through: u64) -> io::Result<()> {
        let path = self.table_path();
        let Some(table) = self.table.as_mut() else {
            return Ok(());
        };
        let previous = table.intakes.clone();
        table.intakes.retain(|intake| intake.id > through);
        if let Err(error) = table.save(&path) {
            table.intakes = previous;
            return Err(error);
        }
        Ok(())
    }

    fn vault_root(&self) -> Option<PathBuf> {
        self.source.vault_root.as_ref().map(PathBuf::from)
    }

    fn table_path_for(&self, root: &str) -> PathBuf {
        self.root
            .join("tables")
            .join(format!("{}.json", table_id_for(root)))
    }

    fn table_path_for_id(&self, id: &str) -> io::Result<PathBuf> {
        table_path_for_id_in(&self.root, id)
    }

    fn close_staging_dir(&self) -> PathBuf {
        self.root.join("close-staging")
    }

    fn close_commit_path(&self) -> PathBuf {
        self.root.join("close-commit.json")
    }

    fn table_path(&self) -> PathBuf {
        let root = self.source.vault_root.as_deref().unwrap_or_default();
        self.table_path_for(root)
    }

    /// Beside the table rather than in it: this changes every scan, and the table
    /// is only rewritten when a note did.
    fn last_scan_path(&self) -> PathBuf {
        self.table_path().with_extension("scan")
    }

    fn previous_scan_ms(&self) -> Option<i64> {
        std::fs::read_to_string(self.last_scan_path())
            .ok()?
            .trim()
            .parse()
            .ok()
    }

    fn save_source(&self) -> io::Result<()> {
        let bytes = serde_json::to_vec(&self.source).map_err(io::Error::other)?;
        store::atomic_write(&self.root.join("source.json"), &bytes)
    }

    fn save_table(&mut self) -> io::Result<()> {
        if let Some(table) = &self.table {
            table.save(&self.table_path())?;
            self.table_saved_ms = self.clock.now_ms();
            self.table_dirty = false;
        }
        Ok(())
    }

    // Turning on and off

    pub fn is_enabled(&self) -> bool {
        self.source.enabled
    }

    /// Turn the source on for a chosen folder. While healthy and already on,
    /// turning on again is idempotent; while in `NeedsAttention`, switches to
    /// the chosen folder cleanly after validating it and loading its table,
    /// leaving the current vault intact on any refusal or I/O error.
    pub fn turn_on(&mut self, folder: &Path) -> Result<(), TurnOnError> {
        if self.source.enabled {
            if self.status(false, None).state == State::NeedsAttention {
                return self.switch_vault(folder);
            }
            return Ok(());
        }
        self.activate_vault(folder)
    }

    /// Switch an active vault to a chosen folder without mutating the active
    /// vault if validation, table loading, or source persistence fails.
    pub fn switch_vault(&mut self, folder: &Path) -> Result<(), TurnOnError> {
        self.activate_vault(folder)
    }

    fn activate_vault(&mut self, folder: &Path) -> Result<(), TurnOnError> {
        if let Err(error) = self.ensure_recovered() {
            self.runtime.storage_fault = true;
            return Err(TurnOnError::Io(error));
        }
        let name = discover::check_vault_folder(folder).map_err(TurnOnError::Refused)?;
        let root = folder
            .to_str()
            .ok_or(TurnOnError::Refused(Refusal::UnusableName))?
            .to_owned();
        if self.source.enabled && self.table_dirty {
            let _ = self.save_table();
        }
        let mut table = Table::load(&self.table_path_for(&root)).map_err(TurnOnError::Io)?;
        raise_next_incarnation(&mut table, &self.pending);
        let next_source = SourceState {
            enabled: true,
            vault_root: Some(root),
            vault_name: Some(name),
            phase: if table.first_send_done {
                Phase::Active
            } else {
                Phase::Checking
            },
        };
        let bytes = serde_json::to_vec(&next_source)
            .map_err(io::Error::other)
            .map_err(TurnOnError::Io)?;
        self.outbox.restore_aside().map_err(TurnOnError::Io)?;
        store::atomic_write(&self.root.join("source.json"), &bytes).map_err(TurnOnError::Io)?;
        self.source = next_source;
        self.table = Some(table);
        self.table_dirty = false;
        self.runtime = Runtime::default();
        Ok(())
    }

    /// Stops everything. What is waiting stays and goes when the source is on again.
    /// Attempts best-effort table/source persistence without trapping the owner on
    /// under a storage fault.
    pub fn turn_off(&mut self) -> io::Result<()> {
        let recover_err = self.ensure_recovered().err();
        let table_err = if recover_err.is_none() {
            self.save_table().err()
        } else {
            None
        };
        self.source.enabled = false;
        self.table = None;
        self.table_dirty = false;
        self.runtime = Runtime::default();
        let source_err = self.save_source().err();
        if let Some(err) = recover_err.or(source_err).or(table_err) {
            return Err(err);
        }
        Ok(())
    }

    /// Send every vault's current notes again, once, as its first send. A source
    /// that is on keeps its vault and asks the journal about a vault of the same
    /// name before that send, as turning it on does. A source that is off stays
    /// off, and turning it on later runs the whole first setup. What is waiting
    /// to go stays and still goes.
    pub fn restart_send(&mut self) -> io::Result<()> {
        if let Err(error) = self.ensure_recovered() {
            self.runtime.storage_fault = true;
            return Err(error);
        }
        self.outbox.restore_aside()?;
        let current = self.table_path();
        if let Some(table) = &mut self.table {
            table.restart_send();
            raise_next_incarnation(table, &self.pending);
            table.save(&current)?;
            self.table_saved_ms = self.clock.now_ms();
            self.table_dirty = false;
        }
        if self.source.enabled {
            self.source.phase = Phase::Checking;
            self.save_source()?;
        }
        self.retry_after_ms = None;
        self.retry_step = 0;
        // Every other vault this source has held, for a later turn-on. A table
        // that can't be read already can't be turned on, so it is left as it is.
        for entry in std::fs::read_dir(self.root.join("tables"))? {
            let path = entry?.path();
            if (path == current && self.table.is_some())
                || path.extension().is_none_or(|ext| ext != "json")
            {
                continue;
            }
            let Ok(mut table) = Table::load(&path) else {
                continue;
            };
            table.restart_send();
            raise_next_incarnation(&mut table, &self.pending);
            table.save(&path)?;
        }
        Ok(())
    }

    pub fn is_on(&self) -> bool {
        self.source.enabled
    }

    pub fn phase(&self) -> Option<&Phase> {
        self.source.enabled.then_some(&self.source.phase)
    }

    /// The journal's list of vaults it holds from other devices, before the first send.
    /// The caller passes an empty list for a journal without the route.
    pub fn apply_vault_list(&mut self, listed: &[ListedVault]) -> io::Result<()> {
        if self.source.phase != Phase::Checking || !self.source.enabled {
            return Ok(());
        }
        let name = self.source.vault_name.clone().unwrap_or_default();
        match listed.iter().find(|vault| vault.vault == name) {
            Some(vault) => {
                self.source.phase = Phase::Confirm {
                    device: vault.device.clone(),
                    last_synced_at: vault.last_synced_at.clone(),
                };
                self.save_source()
            }
            None => self.mark_active(),
        }
    }

    pub fn continue_warning(&mut self) -> io::Result<()> {
        if matches!(self.source.phase, Phase::Confirm { .. }) && self.source.enabled {
            self.mark_active()?;
        }
        Ok(())
    }

    /// The owner cancelled: the source goes off and nothing was sent.
    pub fn cancel_warning(&mut self) -> io::Result<()> {
        if !self.source.enabled || !matches!(self.source.phase, Phase::Confirm { .. }) {
            return Ok(());
        }
        self.table = None;
        self.source = SourceState::default();
        self.save_source()
    }

    fn mark_active(&mut self) -> io::Result<()> {
        self.source.phase = Phase::Active;
        if let Some(table) = &mut self.table {
            table.first_send_done = true;
        }
        self.save_table()?;
        self.save_source()
    }

    // Scanning

    pub fn should_scan(&self) -> bool {
        self.source.enabled && self.source.phase == Phase::Active
    }

    pub fn last_scan_duration(&self) -> Duration {
        self.runtime.last_scan
    }

    /// One background scan. Nothing it concludes depends on a vault it couldn't read.
    pub fn scan(&mut self, cancel: &AtomicBool) -> io::Result<ScanOutcome> {
        self.scan_with_options(cancel, false)
    }

    /// One scan. When `interactive` is true (explicit owner retry), partial
    /// readability failures surface immediately; background scans require
    /// `PART_UNREADABLE_THRESHOLD` consecutive unreadable scans so transient locks stay quiet.
    pub fn scan_with_options(
        &mut self,
        cancel: &AtomicBool,
        interactive: bool,
    ) -> io::Result<ScanOutcome> {
        if let Err(error) = self.ensure_recovered() {
            self.runtime.storage_fault = true;
            return Err(error);
        }
        if !self.should_scan() {
            return Ok(ScanOutcome::NotActive);
        }
        if self.table.is_none() {
            match Table::load(&self.table_path()) {
                Ok(mut table) => {
                    raise_next_incarnation(&mut table, &self.pending);
                    self.table = Some(table);
                }
                Err(error) => {
                    self.runtime.storage_fault = true;
                    return Err(error);
                }
            }
        }
        let (Some(root), Some(vault)) = (self.vault_root(), self.source.vault_name.clone()) else {
            return Ok(ScanOutcome::NotActive);
        };
        let scan_began_ms = self.clock.now_ms();
        // Only the walk sets the pace: saving what it found waits on the disk,
        // and a stalled write says nothing about the size of the vault.
        let started = Instant::now();
        let walk_result = scan::walk_with_ids(&root, cancel, self.dir_file_ids.as_deref());
        let walk_time = started.elapsed();
        let walked = match walk_result {
            Err(VaultUnreadable) => {
                self.runtime.vault_unreadable = true;
                return Ok(ScanOutcome::Unreadable);
            }
            Ok(walked) => walked,
        };
        self.runtime.vault_unreadable = false;
        if walked.cancelled {
            return Ok(ScanOutcome::Cancelled);
        }
        let mut had_unreadable = !walked.unreadable_dirs.is_empty();
        let saved_listing_paths = self.listing_paths.clone();
        let saved_inventory_walk = self.inventory_walk;
        let mut table = self.table.take().expect("checked above");
        let table_id = table_id_for(root.to_str().unwrap_or_default());
        self.pending.set_tx(Some(PendingTx {
            table: table_id,
            seq: table.pending_tx.saturating_add(1).max(1),
        }));
        let outcome = self.apply_walk(
            &root,
            &vault,
            &walked,
            &mut table,
            cancel,
            &mut had_unreadable,
        );
        self.pending.set_tx(None);
        match outcome {
            Err(error) => {
                self.intake_buf.clear();
                self.listing_paths = saved_listing_paths;
                self.inventory_walk = saved_inventory_walk;
                self.runtime.storage_fault = true;
                let _ = self.rollback_pending();
                match Table::load(&self.table_path()) {
                    Ok(mut reloaded) => {
                        raise_next_incarnation(&mut reloaded, &self.pending);
                        self.table = Some(reloaded);
                        self.table_dirty = false;
                    }
                    Err(_) => {
                        self.table = None;
                    }
                }
                return Err(error);
            }
            Ok(cancelled) if cancelled => {
                self.table = Some(table);
                self.runtime.last_scan = walk_time;
                return Ok(ScanOutcome::Cancelled);
            }
            Ok(_) => {
                self.table = Some(table);
            }
        }
        if let Err(error) =
            store::atomic_write(&self.last_scan_path(), scan_began_ms.to_string().as_bytes())
        {
            self.runtime.storage_fault = true;
            return Err(error);
        }
        if had_unreadable {
            self.runtime.part_unreadable_streak = if interactive {
                PART_UNREADABLE_THRESHOLD
            } else {
                self.runtime.part_unreadable_streak.saturating_add(1)
            };
            self.runtime.part_unreadable =
                self.runtime.part_unreadable_streak >= PART_UNREADABLE_THRESHOLD;
        } else {
            self.runtime.part_unreadable_streak = 0;
            self.runtime.part_unreadable = false;
        }
        self.runtime.storage_fault = false;
        self.runtime.not_on_device = walked.placeholders.len() as u64;
        let _ = self.outbox.refresh_aside_count();
        self.runtime.last_checked_ms = Some(self.clock.now_ms());
        self.runtime.last_scan = walk_time;
        self.finish_first_sync_if_complete();
        Ok(ScanOutcome::Done)
    }

    fn apply_walk(
        &mut self,
        root: &Path,
        vault: &str,
        walked: &Walked,
        table: &mut Table,
        cancel: &AtomicBool,
        had_unreadable: &mut bool,
    ) -> io::Result<bool> {
        let table_id = table_id_for(root.to_str().unwrap_or_default());
        let mut changed = false;
        // The first listing stays open across checkpoints. `first_sync_started`
        // is saved on the first one, and that alone must not make the rest count.
        if !table.first_sync_started {
            table.first_sync_started = true;
            table.first_sync = Some(FirstSync { found: 0, sent: 0 });
            table.first_list_open = true;
            changed = true;
        }
        // Store the set once, on the first directory walk that could see every
        // directory. A later scan must not replace it. An unread directory
        // leaves the set missing, which is not the same as an empty vault.
        if table.first_list_open
            && table.listing_paths.is_none()
            && walked.unreadable_dirs.is_empty()
        {
            let mut paths: BTreeSet<String> = walked.notes.keys().cloned().collect();
            paths.extend(walked.placeholders.keys().cloned());
            paths.extend(walked.too_large.iter().cloned());
            table.listing_paths = Some(paths);
            for (path, note) in &walked.notes {
                if let Some(id) = &note.file_id {
                    table.listing_ids.insert(path.clone(), id.clone());
                }
            }
            table
                .listing_ids
                .extend(walked.too_large_id_by_path.clone());
            table
                .listing_ids
                .extend(walked.placeholder_id_by_path.clone());
            changed = true;
        }
        self.inventory_walk = table.first_list_open;
        self.listing_paths.clone_from(&table.listing_paths);
        let mut too_large = walked.too_large.len() as u64;
        let mut new_paths = Vec::new();
        let mut modified = Vec::new();
        for (path, note) in &walked.notes {
            match table.rows.get_mut(path) {
                None => new_paths.push(path.as_str()),
                Some(row) if row.mtime_ms == note.mtime_ms && row.size == note.size => {
                    if row.file_id != note.file_id {
                        row.file_id.clone_from(&note.file_id);
                        changed = true;
                    }
                }
                Some(_) => modified.push(path.as_str()),
            }
        }
        let missing: BTreeSet<String> = table
            .rows
            .iter()
            .filter(|(path, row)| {
                !walked.saw(path)
                    && !walked.under_unreadable_dir(path)
                    && row
                        .file_id
                        .as_ref()
                        .is_none_or(|id| !walked.too_large_ids.contains(id))
            })
            .map(|(path, _)| path.clone())
            .collect();
        // A rename of a listed path that has no row yet: the file id moved, so
        // the new path is the same note. Do this before deciding a path is gone.
        self.pair_unseen_listing(table, walked);
        // A path the walk could have seen, and did not, is not the note the
        // listing recorded. A row leaves the set now; the removal still waits
        // for the next scan. A path with no row waits one scan too, and is
        // forgotten on the second, with no hash written. A directory this walk
        // could not read keeps its paths.
        if let Some(paths) = self.listing_paths.clone() {
            for path in paths {
                if walked.saw(&path) || walked.under_unreadable_dir(&path) {
                    table.listing_absent.remove(&path);
                    continue;
                }
                if table.rows.contains_key(&path) || table.listing_absent.contains(&path) {
                    self.release_listed(&path);
                    table.listing_absent.remove(&path);
                    table.listing_ids.remove(&path);
                } else {
                    table.listing_absent.insert(path);
                }
            }
        }
        let held_before = table.held.len();
        table
            .held
            .retain(|path, _| missing.contains(path) || walked.under_unreadable_dir(path));
        changed |= table.held.len() != held_before;

        // Rename pairing: by file id first, across all new paths, before any reading.
        let by_id: BTreeMap<String, String> = missing
            .iter()
            .filter_map(|path| {
                table.rows[path]
                    .file_id
                    .clone()
                    .map(|id| (id, path.clone()))
            })
            .collect();
        let mut free = missing.clone();
        let mut renamed_by_id: BTreeMap<String, String> = BTreeMap::new();
        for path in &new_paths {
            if let Some(id) = &walked.notes[*path].file_id
                && let Some(old) = by_id.get(id)
                && free.remove(old)
            {
                renamed_by_id.insert((*path).to_owned(), old.clone());
            }
        }
        let mut by_hash: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for path in &free {
            by_hash
                .entry(table.rows[path].content_hash.clone())
                .or_default()
                .push(path.clone());
        }
        let mut since_checkpoint = (0_usize, 0_usize);
        let mut earliest = EarliestChange {
            previous_scan_ms: self.previous_scan_ms(),
            earliest_ms: None,
        };
        let mut pure_renames: Vec<PureRename<'_>> = Vec::new();
        // A new path this scan couldn't read may be where a missing note of its size went.
        let mut unreadable_sizes: BTreeSet<u64> = BTreeSet::new();
        let mut live_incarnations = LiveIncarnations::from_rows(&table.rows);

        for path in &modified {
            if self.checkpoint_due(&since_checkpoint, cancel) {
                self.checkpoint(table, &table_id)?;
                since_checkpoint = (0, 0);
                if cancel.load(Ordering::Relaxed) {
                    return Ok(true);
                }
            }
            let note = &walked.notes[*path];
            match read_note(&root.join(path), note.size) {
                ReadNote::Gone => {}
                ReadNote::Unreadable => *had_unreadable = true,
                ReadNote::TooLarge => too_large += 1,
                ReadNote::Text { text, hash } => {
                    let row = table.rows[*path].clone();
                    since_checkpoint.1 += text.len();
                    if hash == row.content_hash {
                        let entry = table.rows.get_mut(*path).expect("row exists");
                        entry.mtime_ms = note.mtime_ms;
                        entry.size = note.size;
                        entry.file_id.clone_from(&note.file_id);
                        changed = true;
                        continue;
                    }
                    let observed = self.clock.now();
                    let changed_at =
                        self.changed_rule(note.mtime_ms, observed, row.last_reported_ms);
                    let emitted = self.emit(Emission {
                        change: Change::Changed,
                        vault,
                        path,
                        previous_path: None,
                        changed_at,
                        observed_at: observed,
                        text: Some(&text),
                        content_hash: Some(&hash),
                        first_sight: false,
                        sent_window: max_window(
                            row.sent_window.as_ref(),
                            row.displaced_sent_window.as_ref(),
                        ),
                        row_incarnation: row.incarnation,
                        row_is_new: false,
                        row_was_sealed: false,
                        displaced_sealed_paths: &[],
                        live_incarnations: &live_incarnations,
                    })?;
                    match emitted {
                        Emitted::Placed { at, adopted, .. } => {
                            changed = true;
                            earliest.note(note.mtime_ms, observed.ms);
                            let entry = table.rows.get_mut(*path).expect("row exists");
                            entry.mtime_ms = note.mtime_ms;
                            entry.size = note.size;
                            entry.file_id.clone_from(&note.file_id);
                            entry.content_hash = hash;
                            entry.last_reported_ms = Some(at.ms);
                            if let Some((origin, sw)) = adopted {
                                adopt_sealed_slot(entry, &origin, sw.as_ref(), false);
                            }
                        }
                        Emitted::TooLarge => too_large += 1,
                        Emitted::Deferred => {}
                    }
                }
            }
            since_checkpoint.0 += 1;
        }

        for path in &new_paths {
            if self.checkpoint_due(&since_checkpoint, cancel) {
                self.checkpoint(table, &table_id)?;
                since_checkpoint = (0, 0);
                if cancel.load(Ordering::Relaxed) {
                    return Ok(true);
                }
            }
            let note = &walked.notes[*path];
            let (text, hash) = match read_note(&root.join(path), note.size) {
                ReadNote::Gone => continue,
                ReadNote::Unreadable => {
                    *had_unreadable = true;
                    unreadable_sizes.insert(note.size);
                    continue;
                }
                ReadNote::TooLarge => {
                    too_large += 1;
                    continue;
                }
                ReadNote::Text { text, hash } => (text, hash),
            };
            since_checkpoint.0 += 1;
            since_checkpoint.1 += text.len();
            let observed = self.clock.now();
            let old = renamed_by_id.remove(*path).or_else(|| {
                let olds = by_hash.get_mut(&hash)?;
                let position = olds.iter().position(|old| free.contains(old))?;
                let old = olds.remove(position);
                free.remove(&old);
                Some(old)
            });
            if let Some(old) = old {
                let row = &table.rows[&old];
                if hash == row.content_hash {
                    pure_renames.push(PureRename { old, path, note });
                    continue;
                }
                let changed_at = self.changed_rule(note.mtime_ms, observed, row.last_reported_ms);
                let emitted = self.place_rename(
                    vault,
                    table,
                    &live_incarnations,
                    Rename {
                        old: &old,
                        path,
                        note,
                        text: &text,
                        hash,
                        changed_at,
                        observed,
                    },
                )?;
                match emitted {
                    Emitted::Placed { .. } => {
                        changed = true;
                        earliest.note(note.mtime_ms, observed.ms);
                    }
                    Emitted::TooLarge => too_large += 1,
                    // Left as it is: the next scan pairs it again.
                    Emitted::Deferred => {}
                }
                continue;
            }
            let changed_at = self.changed_rule(note.mtime_ms, observed, None);
            let candidate_inc = table.next_incarnation.max(1);
            let emitted = self.emit(Emission {
                change: Change::Changed,
                vault,
                path,
                previous_path: None,
                changed_at,
                observed_at: observed,
                text: Some(&text),
                content_hash: Some(&hash),
                first_sight: true,
                sent_window: None,
                row_incarnation: Some(candidate_inc),
                row_is_new: true,
                row_was_sealed: false,
                displaced_sealed_paths: &[],
                live_incarnations: &live_incarnations,
            })?;
            match emitted {
                Emitted::Placed {
                    at,
                    actual_first_sight,
                    adopted,
                    ..
                } => {
                    table.next_incarnation = candidate_inc.saturating_add(1);
                    changed = true;
                    earliest.note(note.mtime_ms, observed.ms);
                    if actual_first_sight && let Some(first_sync) = &mut table.first_sync {
                        first_sync.found += 1;
                    }
                    let mut new_row = Row {
                        mtime_ms: note.mtime_ms,
                        size: note.size,
                        file_id: note.file_id.clone(),
                        content_hash: hash,
                        last_reported_ms: Some(at.ms),
                        sent_window: None,
                        incarnation: Some(candidate_inc),
                        sealed_path: None,
                        displaced_sealed_paths: Vec::new(),
                        displaced_sent_window: None,
                    };
                    if let Some((origin, sw)) = adopted {
                        adopt_sealed_slot(&mut new_row, &origin, sw.as_ref(), false);
                    }
                    table.rows.insert((*path).to_owned(), new_row);
                    live_incarnations.insert(Some(candidate_inc));
                }
                Emitted::TooLarge => too_large += 1,
                Emitted::Deferred => {}
            }
        }

        // Renames with unchanged content, now that every changed note has been seen.
        // Their text is read again here so a large move never sits in memory.
        for rename in &pure_renames {
            if self.checkpoint_due(&since_checkpoint, cancel) {
                self.checkpoint(table, &table_id)?;
                since_checkpoint = (0, 0);
                if cancel.load(Ordering::Relaxed) {
                    return Ok(true);
                }
            }
            let (text, hash) = match read_note(&root.join(rename.path), rename.note.size) {
                ReadNote::Gone => continue,
                ReadNote::Unreadable => {
                    *had_unreadable = true;
                    continue;
                }
                ReadNote::TooLarge => {
                    too_large += 1;
                    continue;
                }
                ReadNote::Text { text, hash } => (text, hash),
            };
            since_checkpoint.0 += 1;
            since_checkpoint.1 += text.len();
            let observed = self.clock.now();
            let row = &table.rows[&rename.old];
            let changed_at = if hash == row.content_hash {
                let candidate = earliest
                    .earliest_ms
                    .map_or(observed, |ms| self.clock.stamp_at(ms));
                // The journal drops anything earlier than the note's latest as stale.
                match row.last_reported_ms {
                    Some(last) if last > candidate.ms => self.clock.stamp_at(last),
                    _ => candidate,
                }
            } else {
                // Edited since it was first read this scan.
                self.changed_rule(rename.note.mtime_ms, observed, row.last_reported_ms)
            };
            let emitted = self.place_rename(
                vault,
                table,
                &live_incarnations,
                Rename {
                    old: &rename.old,
                    path: rename.path,
                    note: rename.note,
                    text: &text,
                    hash,
                    changed_at,
                    observed,
                },
            )?;
            match emitted {
                Emitted::Placed { .. } => changed = true,
                Emitted::TooLarge => too_large += 1,
                Emitted::Deferred => {}
            }
        }

        // Whatever is still unpaired: a held delete, or a new hold. A note the scan
        // couldn't look at may be where a missing note of the same size went.
        let unknown_folder = unreachable_folder_is_unknown(walked, &table.rows);
        let placeholder_sizes: BTreeSet<u64> = walked
            .placeholders
            .iter()
            .filter(|(path, _)| !table.rows.contains_key(*path))
            .map(|(_, size)| *size)
            .collect();
        let scan_now = self.clock.now();
        for path in free {
            let Some(size) = table.rows.get(&path).map(|row| row.size) else {
                continue;
            };
            if unreadable_sizes.contains(&size) {
                continue;
            }
            let Some(first_missing) = table.held.get(&path).copied() else {
                table.held.insert(path, scan_now);
                changed = true;
                continue;
            };
            if unknown_folder || placeholder_sizes.contains(&size) {
                continue;
            }
            if self.emit_removal(vault, &path, first_missing, scan_now, table)? {
                changed = true;
            }
        }

        self.runtime.too_large = too_large;
        if table.first_list_open && table.listing_paths != self.listing_paths {
            table.listing_paths.clone_from(&self.listing_paths);
            changed = true;
        }
        // Close only after a complete walk has been stored and this walk could
        // see every directory. An unread directory keeps an open listing open.
        // Paths that still have no row stay in the set after the flag clears:
        // a placeholder, a too-large note, or a note whose bytes could not be
        // read. They are recorded when they become readable. A path with no
        // row is held for one miss and forgotten on the second, with no hash
        // written, so a new note there can count.
        let close_list = table.first_list_open
            && table.listing_paths.is_some()
            && walked.unreadable_dirs.is_empty();
        let saved_open = table.first_list_open;
        let saved_paths = table.listing_paths.clone();
        let saved_absent = table.listing_absent.clone();
        let saved_ids = table.listing_ids.clone();
        if close_list {
            table.first_list_open = false;
            changed = true;
        }
        if !table.first_list_open {
            if let Some(paths) = &mut self.listing_paths {
                paths.retain(|path| !table.rows.contains_key(path));
            }
            if self
                .listing_paths
                .as_ref()
                .is_some_and(|paths| paths.is_empty())
            {
                self.listing_paths = None;
            }
            if table.listing_paths != self.listing_paths {
                table.listing_paths.clone_from(&self.listing_paths);
                changed = true;
            }
        }
        match &self.listing_paths {
            Some(paths) => {
                table.listing_ids.retain(|path, _| paths.contains(path));
                table.listing_absent.retain(|path| paths.contains(path));
            }
            None => {
                table.listing_ids.clear();
                table.listing_absent.clear();
            }
        }
        if table.listing_absent != saved_absent || table.listing_ids != saved_ids {
            changed = true;
        }
        if finish_first_sync_in(table, &self.pending, &self.outbox) {
            changed = true;
        }
        if (changed || self.table_dirty)
            && let Err(error) = self.checkpoint(table, &table_id)
        {
            table.first_list_open = saved_open;
            table.listing_paths = saved_paths;
            table.listing_absent = saved_absent;
            table.listing_ids = saved_ids;
            self.listing_paths.clone_from(&table.listing_paths);
            return Err(error);
        }
        Ok(false)
    }

    /// A listed file the walk did not see, found at a new path by its file id.
    fn pair_unseen_listing(&mut self, table: &mut Table, walked: &Walked) {
        if self.listing_paths.is_none() {
            return;
        }
        let ids = table.listing_ids.clone();
        for (old, id) in ids {
            if walked.saw(&old) || walked.under_unreadable_dir(&old) {
                continue;
            }
            let Some(new_path) = path_with_file_id(walked, &id, &old, &table.rows) else {
                continue;
            };
            self.release_listed(&old);
            if let Some(paths) = &mut self.listing_paths {
                paths.insert(new_path.clone());
            }
            table.listing_ids.remove(&old);
            table.listing_ids.insert(new_path, id);
            table.listing_absent.remove(&old);
        }
    }

    /// The note the listing recorded at this path is gone.
    fn release_listed(&mut self, path: &str) {
        if let Some(paths) = &mut self.listing_paths {
            paths.remove(path);
        }
    }

    /// A path still in the stored set is recorded, not counted. While the listing
    /// is open and no set has been stored, the walk has not seen the whole vault,
    /// so nothing counts yet. After the listing closes, a missing set means every
    /// listed path has a row or has since gone.
    fn opening_inventory(&self, path: &str) -> bool {
        match &self.listing_paths {
            Some(paths) if paths.contains(path) => true,
            None if self.inventory_walk => true,
            _ => false,
        }
    }

    /// Put a rename in pending and move the note's row to its new path.
    fn place_rename(
        &mut self,
        vault: &str,
        table: &mut Table,
        live_incarnations: &LiveIncarnations,
        rename: Rename<'_>,
    ) -> io::Result<Emitted> {
        let row = table.rows[rename.old].clone();
        let row_was_sealed = row.sent_window.is_some()
            || row.sealed_path.is_some()
            || (row.last_reported_ms.is_some()
                && !collect_row_pending(&self.pending, vault, rename.old, &row).1);
        let emitted = self.emit(Emission {
            change: Change::Renamed,
            vault,
            path: rename.path,
            previous_path: Some(rename.old),
            changed_at: rename.changed_at,
            observed_at: rename.observed,
            text: Some(rename.text),
            content_hash: Some(&rename.hash),
            first_sight: false,
            sent_window: max_window(row.sent_window.as_ref(), row.displaced_sent_window.as_ref()),
            row_incarnation: row.incarnation,
            row_is_new: false,
            row_was_sealed,
            displaced_sealed_paths: &row.displaced_sealed_paths,
            live_incarnations,
        })?;
        if let Emitted::Placed {
            at,
            adopted,
            found_delta,
            displaced_removed,
            actual_first_sight,
        } = emitted
        {
            let mut moved = table.rows.remove(rename.old).expect("row exists");
            table.held.remove(rename.old);
            moved.mtime_ms = rename.note.mtime_ms;
            moved.size = rename.note.size;
            moved.file_id.clone_from(&rename.note.file_id);
            moved.content_hash = rename.hash;
            moved.last_reported_ms = Some(at.ms);
            if let Some(old_displaced) = &displaced_removed {
                moved.displaced_sealed_paths.retain(|p| p != old_displaced);
                if moved.displaced_sealed_paths.is_empty() {
                    moved.displaced_sent_window = None;
                }
            }
            if let Some((origin, sw)) = &adopted {
                adopt_sealed_slot(&mut moved, origin, sw.as_ref(), false);
            }
            if found_delta < 0
                && let Some(sync) = &mut table.first_sync
            {
                sync.found = sync
                    .found
                    .saturating_sub(found_delta.unsigned_abs())
                    .max(sync.sent);
            }
            table.rows.insert(rename.path.to_owned(), moved);
            return Ok(Emitted::Placed {
                at,
                actual_first_sight,
                adopted,
                found_delta,
                displaced_removed,
            });
        }
        Ok(emitted)
    }

    fn checkpoint_due(&self, since: &(usize, usize), cancel: &AtomicBool) -> bool {
        since.0 >= CHECKPOINT_NOTES
            || since.1 >= CHECKPOINT_BYTES
            || (since.0 > 0 && since.0.is_multiple_of(256) && cancel.load(Ordering::Relaxed))
    }

    /// The pending log first, then the table: a change is never recorded as known
    /// before the change itself is durable.
    fn checkpoint(&mut self, table: &mut Table, table_id: &str) -> io::Result<()> {
        if table.first_list_open {
            table.listing_paths.clone_from(&self.listing_paths);
        }
        self.pending.sync()?;
        let wrote = self.pending.tx_wrote();
        if wrote {
            table.pending_tx = table.pending_tx.saturating_add(1).max(1);
        }
        if !self.intake_buf.is_empty() {
            // Zero means none assigned. The counter treats zero as "none applied".
            if table.next_intake_id == 0 {
                table.next_intake_id = 1;
            }
            for mut intake in self.intake_buf.drain(..) {
                intake.id = table.next_intake_id;
                table.next_intake_id = table.next_intake_id.saturating_add(1);
                table.intakes.push(intake);
            }
        }
        let path = self.table_path();
        table.save(&path)?;
        if wrote {
            self.pending.set_tx(Some(PendingTx {
                table: table_id.to_owned(),
                seq: table.pending_tx.saturating_add(1).max(1),
            }));
        }
        if let Some(hook) = self.intake_hook.clone()
            && !table.intakes.is_empty()
            && hook(&table.intakes)
        {
            let through = table
                .intakes
                .iter()
                .map(|intake| intake.id)
                .max()
                .unwrap_or(0);
            let previous = table.intakes.clone();
            table.intakes.retain(|intake| intake.id > through);
            // The note and these rows are already on disk. Failing this second
            // save must not stop the scan; the rows stay until a later save.
            if table.save(&path).is_err() {
                table.intakes = previous;
            }
        }
        self.table_saved_ms = self.clock.now_ms();
        self.table_dirty = false;
        Ok(())
    }

    /// The contract's rule: the file's mtime, unless it is later than now or isn't
    /// later than the note's last reported change while its content changed.
    fn changed_rule(&self, mtime_ms: i64, observed: Stamp, last_reported_ms: Option<i64>) -> Stamp {
        if mtime_ms > observed.ms || last_reported_ms.is_some_and(|last| mtime_ms <= last) {
            observed
        } else {
            self.clock.stamp_at(mtime_ms)
        }
    }

    /// The journal change was netted away. The counter still has to drop the path.
    fn remember_removal(&mut self, path: &str) {
        self.intake_buf.push(Intake {
            id: 0,
            path: path.to_owned(),
            previous_path: None,
            replaced: Vec::new(),
            first_sight: false,
            removed: true,
            inventory: false,
            at_ms: self.clock.now_ms(),
        });
    }

    /// Put one change or rename into pending, netting it against what the same
    /// window holds for the same note and honouring the note's already-sent window.
    fn emit(&mut self, change: Emission<'_>) -> io::Result<Emitted> {
        let mut changed_at = change.changed_at;
        let mut observed_at = change.observed_at;
        if let Some(sent) = change.sent_window
            && changed_at.window() <= *sent
        {
            // One line per note per window: a window already gone moves to the observed
            // time, and if even the clock hasn't moved past it, a later scan picks it up.
            changed_at = observed_at;
            if changed_at.window() <= *sent {
                changed_at = self.clock.now();
                observed_at = changed_at;
            }
            // A sent window later than now means the clock went back: waiting for it
            // could take any length of time, and this window is a different one.
            if changed_at.window() == *sent {
                return Ok(Emitted::Deferred);
            }
        }
        let mut candidates = vec![(changed_at, observed_at)];
        let mut push_candidate = |cand_changed: Stamp, cand_observed: Stamp| {
            let win = cand_changed.window();
            if change.sent_window.is_some_and(|sent| win == *sent) {
                return;
            }
            if candidates.iter().all(|(c, _)| c.window() != win) {
                candidates.push((cand_changed, cand_observed));
            }
        };
        push_candidate(observed_at, observed_at);
        let now = self.clock.now();
        push_candidate(now, now);

        for (cand_changed, cand_observed) in candidates {
            let line = Line {
                change: change.change,
                changed_at: cand_changed.rfc3339(),
                content_hash: change.content_hash.map(str::to_owned),
                observed_at: cand_observed.rfc3339(),
                path: change.path.to_owned(),
                previous_path: change.previous_path.map(str::to_owned),
                text: change.text.map(str::to_owned),
                v: 1,
                vault: change.vault.to_owned(),
            };
            if line.to_json().len() >= MAX_FILE_BYTES {
                return Ok(Emitted::TooLarge);
            }
            let window = cand_changed.window();
            // Set when the journal line collapses a rename but the counter still
            // has to move the hash off the old path.
            let mut counter_previous: Option<String> = None;
            let mut actual_first_sight = false;
            let mut adopted: Option<(String, Option<Window>)> = None;
            let mut found_delta: i64 = 0;
            let mut displaced_removed: Option<String> = None;
            let mut meta = Meta {
                change: change.change,
                vault: change.vault.to_owned(),
                path: change.path.to_owned(),
                previous_path: change.previous_path.map(str::to_owned),
                changed_at: cand_changed,
                observed_at: cand_observed,
                content_hash: change.content_hash.map(str::to_owned),
                first_sight: change.first_sight,
                incarnation: change.row_incarnation,
                replaces_sealed_window: None,
            };
            let here: Key = (
                window.clone(),
                change.vault.to_owned(),
                change.path.to_owned(),
            );
            let mut replace = Vec::new();
            match change.change {
                Change::Changed => {
                    if let Some(existing) = self.pending.get(&here).cloned() {
                        if existing.change == Change::Removed {
                            replace.push(here);
                            meta.first_sight = false;
                            adopted =
                                Some((change.path.to_owned(), existing.replaces_sealed_window));
                        } else if !change.row_is_new
                            && existing.incarnation == change.row_incarnation
                        {
                            replace.push(here);
                            meta.first_sight = existing.first_sight;
                            if existing.change == Change::Renamed {
                                meta.change = Change::Renamed;
                                meta.previous_path = existing.previous_path;
                            }
                        } else if change.row_is_new
                            && !change
                                .live_incarnations
                                .is_live_sibling(existing.incarnation)
                        {
                            // Orphaned prior entry (for example after restart_send):
                            // replace cleanly under the new incarnation.
                            replace.push(here);
                            meta.change = Change::Changed;
                            meta.previous_path = None;
                            meta.first_sight = true;
                            actual_first_sight = true;
                        } else {
                            continue;
                        }
                    } else {
                        actual_first_sight = change.first_sight;
                    }
                }
                Change::Renamed => {
                    let old = change.previous_path.unwrap_or("");
                    let from: Key = (window.clone(), change.vault.to_owned(), old.to_owned());
                    let matching_from = self
                        .pending
                        .get(&from)
                        .filter(|existing| {
                            existing.change != Change::Removed
                                && existing.incarnation == change.row_incarnation
                        })
                        .cloned();
                    match self.pending.get(&here).cloned() {
                        Some(eh) if eh.change == Change::Removed => {
                            let has_other_window = change.row_incarnation.is_some_and(|inc| {
                                self.pending
                                    .keys_for_incarnation(inc)
                                    .iter()
                                    .any(|key| key.1 == change.vault && key.0 != window)
                            });
                            if change.row_incarnation.is_some()
                                && !change.row_was_sealed
                                && change.displaced_sealed_paths.is_empty()
                                && !has_other_window
                                && let Some(ef) = matching_from
                            {
                                replace.push(from);
                                replace.push(here);
                                meta.change = Change::Changed;
                                meta.previous_path = None;
                                meta.first_sight = false;
                                counter_previous = Some(old.to_owned());
                                adopted = Some((change.path.to_owned(), eh.replaces_sealed_window));
                                if ef.first_sight {
                                    found_delta = -1;
                                }
                            } else {
                                continue;
                            }
                        }
                        Some(_) => continue,
                        None => {
                            if let Some(ef) = matching_from {
                                replace.push(from);
                                match ef.change {
                                    Change::Changed if ef.first_sight => {
                                        if !change.row_was_sealed
                                            && change.displaced_sealed_paths.is_empty()
                                        {
                                            // Never reached the journal under its old name:
                                            // first sight at the new one. The counter still
                                            // follows the file.
                                            meta.change = Change::Changed;
                                            meta.previous_path = None;
                                            meta.first_sight = true;
                                            counter_previous = Some(old.to_owned());
                                        } else {
                                            // Holds a sealed slot at the old name: emit a
                                            // rename so the journal keeps the slot link.
                                            meta.change = Change::Renamed;
                                            meta.previous_path = Some(old.to_owned());
                                            meta.first_sight = false;
                                            found_delta = -1;
                                        }
                                    }
                                    Change::Renamed
                                        if ef.previous_path.as_deref() == Some(change.path) =>
                                    {
                                        // Renamed away and back within the window: only the text matters.
                                        meta.change = Change::Changed;
                                        meta.previous_path = None;
                                        if change.displaced_sealed_paths.iter().any(|p| p == old) {
                                            displaced_removed = Some(old.to_owned());
                                        }
                                    }
                                    Change::Renamed => {
                                        meta.previous_path = ef.previous_path;
                                        if change.displaced_sealed_paths.iter().any(|p| p == old) {
                                            displaced_removed = Some(old.to_owned());
                                        }
                                    }
                                    Change::Changed | Change::Removed => {}
                                }
                            }
                        }
                    }
                }
                Change::Removed => unreachable!("removals use emit_removal"),
            }
            self.pending
                .put(&replace, Some((&window, &meta, change.text)))?;
            self.intake_buf.push(Intake {
                id: 0,
                path: meta.path.clone(),
                previous_path: counter_previous.or_else(|| meta.previous_path.clone()),
                replaced: replace.iter().map(|(_, _, path)| path.clone()).collect(),
                first_sight: meta.first_sight,
                removed: false,
                inventory: self.opening_inventory(&meta.path),
                at_ms: meta.observed_at.ms,
            });
            if let Some(old_path) = &displaced_removed {
                let rem_meta = Meta {
                    change: Change::Removed,
                    vault: change.vault.to_owned(),
                    path: old_path.clone(),
                    previous_path: None,
                    changed_at: cand_changed,
                    observed_at: cand_observed,
                    content_hash: None,
                    first_sight: false,
                    incarnation: None,
                    replaces_sealed_window: change.sent_window.cloned(),
                };
                self.pending.put(&[], Some((&window, &rem_meta, None)))?;
                self.remember_removal(old_path);
            }
            return Ok(Emitted::Placed {
                at: cand_changed,
                actual_first_sight,
                adopted,
                found_delta,
                displaced_removed,
            });
        }
        Ok(Emitted::Deferred)
    }

    /// Apply a confirmed deletion across all open pending windows for `path`.
    /// Returns `Ok(false)` without mutating state when any target must defer.
    fn emit_removal(
        &mut self,
        vault: &str,
        path: &str,
        first_missing: Stamp,
        scan_now: Stamp,
        table: &mut Table,
    ) -> io::Result<bool> {
        let Some(row) = table.rows.get(path).cloned() else {
            return Ok(false);
        };
        let (dropped_keys, hit_first_sight) = collect_row_pending(&self.pending, vault, path, &row);
        let dropped_first_sight = dropped_keys
            .iter()
            .filter(|key| self.pending.get(key).is_some_and(|meta| meta.first_sight))
            .count() as u64;
        let was_sealed = row.sent_window.is_some()
            || row.sealed_path.is_some()
            || (row.last_reported_ms.is_some() && !hit_first_sight);
        let effective_sw = max_window(row.sent_window.as_ref(), row.displaced_sent_window.as_ref());
        let mut targets: Vec<String> = Vec::new();
        if was_sealed {
            let primary = row
                .sealed_path
                .clone()
                .or_else(|| earliest_previous_path(&self.pending, &dropped_keys))
                .unwrap_or_else(|| path.to_owned());
            targets.push(primary);
        }
        for displaced in &row.displaced_sealed_paths {
            if !targets.iter().any(|existing| existing == displaced) {
                targets.push(displaced.clone());
            }
        }

        // All-or-nothing pre-check before mutating pending, table or intake_buf.
        let dropped_set: BTreeSet<Key> = dropped_keys.iter().cloned().collect();
        let mut slot_transfers: Vec<PlannedTransfer> = Vec::new();
        let mut removals: Vec<PlannedRemoval> = Vec::new();
        let scan_window = scan_now.window();
        for origin in &targets {
            if origin != path
                && let Some(o_row) = table.rows.get(origin)
                && o_row.last_reported_ms.is_some()
            {
                let (o_keys, o_hit_first_sight) =
                    collect_row_pending(&self.pending, vault, origin, o_row);
                let o_was_sealed = o_row.sent_window.is_some()
                    || o_row.sealed_path.is_some()
                    || !o_hit_first_sight;
                let preserve_origin = if o_was_sealed && o_row.sealed_path.is_none() {
                    Some(
                        earliest_previous_path(&self.pending, &o_keys)
                            .unwrap_or_else(|| origin.clone()),
                    )
                } else {
                    None
                };
                let mut restamp = None;
                let mut mark_rereport = false;
                if let Some(sw) = effective_sw {
                    let has_newer = o_keys.iter().any(|key| {
                        &key.0 > sw
                            && self
                                .pending
                                .get(key)
                                .is_some_and(|m| m.change != Change::Removed && m.path == *origin)
                    });
                    if !has_newer {
                        let highest_older = o_keys
                            .iter()
                            .filter(|key| {
                                &key.0 <= sw
                                    && self.pending.get(key).is_some_and(|m| {
                                        m.change != Change::Removed && m.path == *origin
                                    })
                            })
                            .max()
                            .cloned();
                        if let Some(old_key) = highest_older {
                            if scan_window <= *sw {
                                return Ok(false);
                            }
                            let dest_key = (scan_window.clone(), vault.to_owned(), origin.clone());
                            let mut coalesce_removed = None;
                            if !dropped_set.contains(&dest_key)
                                && let Some(existing) = self.pending.get(&dest_key)
                            {
                                if existing.change != Change::Removed {
                                    return Ok(false);
                                }
                                coalesce_removed = Some(dest_key);
                            }
                            restamp = Some(PlannedRestamp {
                                old_key,
                                new_stamp: scan_now,
                                coalesce_removed,
                            });
                        } else if o_row.sent_window.as_ref().is_none_or(|osw| osw <= sw) {
                            mark_rereport = true;
                        }
                    }
                }
                let as_displaced = !o_was_sealed
                    && o_keys.iter().any(|key| {
                        self.pending.get(key).is_some_and(|m| {
                            m.change != Change::Removed
                                && (m.path != *origin || m.change == Change::Renamed)
                        })
                    });
                slot_transfers.push(PlannedTransfer {
                    occupant_path: origin.clone(),
                    origin: origin.clone(),
                    sent_window: effective_sw.cloned(),
                    as_displaced,
                    preserve_origin,
                    restamp,
                    restamped_ms: None,
                    mark_rereport,
                });
                continue;
            }

            let is_blocked = |win: &Window| -> bool {
                let key = (win.clone(), vault.to_owned(), origin.clone());
                !dropped_set.contains(&key)
                    && self
                        .pending
                        .get(&key)
                        .is_some_and(|meta| meta.change != Change::Removed)
            };
            let mut candidate = first_missing;
            let mut win = candidate.window();
            if effective_sw.is_some_and(|sw| win <= *sw) || is_blocked(&win) {
                candidate = scan_now;
                win = candidate.window();
            }
            // Equal to sent_window defers; strictly earlier means the clock went
            // back and is allowed so deletion never stalls indefinitely.
            if effective_sw.is_some_and(|sw| win == *sw) || is_blocked(&win) {
                return Ok(false);
            }
            let key = (win, vault.to_owned(), origin.clone());
            let mut replaces_sw = effective_sw.cloned();
            let mut coalesce_key = None;
            if !dropped_set.contains(&key)
                && let Some(existing) = self.pending.get(&key)
                && existing.change == Change::Removed
            {
                if let Some(esw) = &existing.replaces_sealed_window
                    && replaces_sw.as_ref().is_none_or(|cur| esw > cur)
                {
                    replaces_sw = Some(esw.clone());
                }
                coalesce_key = Some(key);
            }
            removals.push(PlannedRemoval {
                origin: origin.clone(),
                stamp: candidate,
                observed: candidate,
                replaces_sealed_window: replaces_sw,
                coalesce_key,
            });
        }

        // Commit inside the active scan transaction.
        let mut removal_metas: Vec<(Window, Meta)> = Vec::with_capacity(removals.len());
        for rem in &removals {
            removal_metas.push((
                rem.stamp.window(),
                Meta {
                    change: Change::Removed,
                    vault: vault.to_owned(),
                    path: rem.origin.clone(),
                    previous_path: None,
                    changed_at: rem.stamp,
                    observed_at: rem.observed,
                    content_hash: None,
                    first_sight: false,
                    incarnation: None,
                    replaces_sealed_window: rem.replaces_sealed_window.clone(),
                },
            ));
        }
        let mut first_replace = dropped_keys;
        for rem in &removals {
            if let Some(ck) = &rem.coalesce_key {
                first_replace.push(ck.clone());
            }
        }
        if let Some(((first_win, first_meta), rest)) = removal_metas.split_first() {
            self.pending
                .put(&first_replace, Some((first_win, first_meta, None)))?;
            for (win, meta) in rest {
                self.pending.put(&[], Some((win, meta, None)))?;
            }
        } else if !first_replace.is_empty() {
            self.pending.put(&first_replace, None)?;
        }

        for transfer in &mut slot_transfers {
            if let Some(restamp) = transfer.restamp.take()
                && let Some(old_meta) = self.pending.get(&restamp.old_key).cloned()
            {
                match self.pending.read_line(&restamp.old_key) {
                    Ok((line, _)) => {
                        let mut new_meta = old_meta;
                        new_meta.changed_at = restamp.new_stamp;
                        new_meta.observed_at = restamp.new_stamp;
                        let mut rep = vec![restamp.old_key];
                        if let Some(ck) = restamp.coalesce_removed {
                            if let Some(cm) = self.pending.get(&ck)
                                && let Some(csw) = &cm.replaces_sealed_window
                                && transfer.sent_window.as_ref().is_none_or(|cur| csw > cur)
                            {
                                transfer.sent_window = Some(csw.clone());
                            }
                            rep.push(ck);
                        }
                        let new_win = restamp.new_stamp.window();
                        self.pending
                            .put(&rep, Some((&new_win, &new_meta, line.text.as_deref())))?;
                        transfer.restamped_ms = Some(restamp.new_stamp.ms);
                    }
                    Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                        transfer.mark_rereport = true;
                    }
                    Err(error) => return Err(error),
                }
            }
        }

        for transfer in slot_transfers {
            if let Some(occupant) = table.rows.get_mut(&transfer.occupant_path) {
                if let Some(orig) = transfer.preserve_origin
                    && occupant.sealed_path.is_none()
                {
                    occupant.sealed_path = Some(orig);
                }
                adopt_sealed_slot(
                    occupant,
                    &transfer.origin,
                    transfer.sent_window.as_ref(),
                    transfer.as_displaced,
                );
                if let Some(ms) = transfer.restamped_ms {
                    occupant.last_reported_ms = occupant.last_reported_ms.max(Some(ms));
                }
                if transfer.mark_rereport {
                    occupant.mtime_ms = i64::MIN;
                    occupant.content_hash.clear();
                }
            }
        }

        table.rows.remove(path);
        table.held.remove(path);
        if dropped_first_sight > 0
            && let Some(sync) = &mut table.first_sync
        {
            sync.found = sync
                .found
                .saturating_sub(dropped_first_sight)
                .max(sync.sent);
        }

        let mut emitted_removal_for_path = false;
        for (rem, (_, meta)) in removals.iter().zip(removal_metas.iter()) {
            if rem.origin == path {
                emitted_removal_for_path = true;
            }
            self.intake_buf.push(Intake {
                id: 0,
                path: meta.path.clone(),
                previous_path: None,
                replaced: Vec::new(),
                first_sight: false,
                removed: true,
                inventory: self.opening_inventory(&meta.path),
                at_ms: meta.observed_at.ms,
            });
        }
        if !emitted_removal_for_path {
            self.remember_removal(path);
        }
        finish_first_sync_in(table, &self.pending, &self.outbox);
        Ok(true)
    }

    fn finish_first_sync_if_complete(&mut self) {
        if let Some(table) = &mut self.table
            && finish_first_sync_in(table, &self.pending, &self.outbox)
        {
            self.table_dirty = true;
        }
    }

    fn outbox_counts(&self) -> (u64, u64) {
        outbox_counts_for(&self.outbox)
    }

    fn rollback_pending(&mut self) -> io::Result<()> {
        self.pending.discard_writer();
        let committed = load_committed_txs(&self.root)?;
        self.pending.rollback_tx(&committed)
    }

    /// Whether any unclosed note changes are waiting in `pending.log`.
    pub fn has_pending_windows(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Whether a prior pending transaction or close commit still needs recovery.
    pub fn needs_recovery(&self) -> bool {
        self.close_recovery_needed || self.pending.needs_rollback()
    }

    fn ensure_recovered(&mut self) -> io::Result<()> {
        if self.pending.needs_rollback() {
            self.rollback_pending()?;
        }
        // Arm before recover_close_commit so any failure leaves needs_recovery() == true.
        self.close_recovery_needed = true;
        self.recover_close_commit()?;
        self.close_recovery_needed = false;
        Ok(())
    }

    /// Roll forward an interrupted `close-commit.json` or clean up leftover
    /// pre-commit staging files.
    pub(crate) fn recover_close_commit(&mut self) -> io::Result<()> {
        let path = self.close_commit_path();
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return remove_dir_if_exists(&self.close_staging_dir());
            }
            Err(error) => return Err(error),
        };
        let commit: CloseCommit = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
        self.apply_close_commit(&commit)
    }

    fn apply_close_commit(&mut self, commit: &CloseCommit) -> io::Result<()> {
        let staging = self.close_staging_dir();
        let outbox_root = self.outbox.root().to_path_buf();
        for file in &commit.files {
            let dest = relative_path_buf(&outbox_root, &file.relative_path)?;
            let staged = relative_path_buf(&staging, &file.relative_path)?;
            if dest.exists() {
                match std::fs::remove_file(&staged) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                }
            } else if staged.exists() {
                let rel_buf = relative_path_buf(Path::new(""), &file.relative_path)?;
                Outbox::ensure_parent_dirs(&outbox_root, &rel_buf)?;
                std::fs::rename(&staged, &dest)?;
                if let Some(parent) = dest.parent() {
                    store::sync_dir(parent);
                }
            }
            if dest.exists() {
                self.outbox.register_existing(Delivery {
                    window: file.window.clone(),
                    name: file.name.clone(),
                    path: dest,
                    lines: file.lines,
                    first_sight: file.first_sight,
                });
            }
        }
        if let Some(tid) = &commit.table_id {
            let table_path = self.table_path_for_id(tid)?;
            let is_active = self.source.enabled
                && self.table.is_some()
                && self
                    .source
                    .vault_root
                    .as_deref()
                    .map(table_id_for)
                    .as_deref()
                    == Some(tid.as_str());
            let mut candidate = if is_active {
                self.table.as_ref().expect("checked above").clone()
            } else {
                Table::load(&table_path)?
            };
            if candidate.close_tx < commit.close_tx {
                let mut by_inc: BTreeMap<u64, String> = BTreeMap::new();
                for (path, row) in &candidate.rows {
                    if let Some(inc) = row.incarnation {
                        by_inc.insert(inc, path.clone());
                    }
                }
                for update in &commit.sent {
                    if update.is_removed {
                        continue;
                    }
                    if let Some(row) =
                        find_row_mut(&mut candidate, &by_inc, update.incarnation, &update.path)
                    {
                        record_closed_non_removed(
                            row,
                            &update.window,
                            &update.path,
                            update.previous_path.as_deref(),
                        );
                    }
                }
                for meta in &commit.damaged {
                    if commit.vault_name.as_deref() != Some(meta.vault.as_str()) {
                        continue;
                    }
                    if let Some(row) =
                        find_row_mut(&mut candidate, &by_inc, meta.incarnation, &meta.path)
                    {
                        row.mtime_ms = i64::MIN;
                        row.content_hash.clear();
                    }
                    if meta.first_sight
                        && let Some(sync) = &mut candidate.first_sync
                    {
                        sync.found = sync.found.saturating_sub(1).max(sync.sent);
                    }
                }
                candidate.close_tx = commit.close_tx;
                candidate.save(&table_path)?;
                if is_active {
                    self.table = Some(candidate);
                    self.table_saved_ms = self.clock.now_ms();
                    self.table_dirty = false;
                }
            }
        }
        self.pending.remove_keys(&commit.closed_keys)?;
        self.pending.sync()?;
        #[cfg(test)]
        if self.fail_after_remove_keys {
            return Err(io::Error::other("injected post-remove_keys fault"));
        }
        match std::fs::remove_file(self.close_commit_path()) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        store::sync_dir(&self.root);
        remove_dir_if_exists(&staging)?;
        store::sync_dir(&self.root);
        Ok(())
    }

    fn stage_due_windows(
        &mut self,
        due: &[Window],
        max_windows: usize,
        staging: &Path,
    ) -> io::Result<StagedClose> {
        let mut closed_keys: Vec<Key> = Vec::new();
        let mut sent: Vec<SentUpdate> = Vec::new();
        let mut damaged: Vec<Meta> = Vec::new();
        let mut files: Vec<StagedFile> = Vec::new();
        let mut closed = 0;
        for window in due.iter().take(max_windows) {
            let keys = self.pending.window_keys_sorted(window);
            let mut builder = wire::FileBuilder::new(window.clone());
            for key in &keys {
                // A record that can't be decoded can't be sent, so the next scan
                // reports that note afresh. Any other failure leaves the whole window
                // pending for the next try.
                let incarnation = self.pending.get(key).and_then(|meta| meta.incarnation);
                let (line, first_sight) = match self.pending.read_line(key) {
                    Ok(read) => read,
                    Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                        damaged.extend(self.pending.get(key).cloned());
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                if self.source.vault_name.as_deref() == Some(line.vault.as_str()) {
                    sent.push(SentUpdate {
                        incarnation,
                        path: line.path.clone(),
                        previous_path: line.previous_path.clone(),
                        window: window.clone(),
                        is_removed: line.change == Change::Removed,
                    });
                }
                if let Some(file) = builder.push(&line.to_json(), first_sight) {
                    files.push(stage_file(staging, &self.root, &file)?);
                }
            }
            if let Some(file) = builder.finish() {
                files.push(stage_file(staging, &self.root, &file)?);
            }
            closed_keys.extend(keys);
            closed += 1;
        }
        Ok(StagedClose {
            closed,
            files,
            sent,
            damaged,
            closed_keys,
        })
    }

    /// Reconcile pending entries already written verbatim into legacy `outbox` or
    /// `aside` files before atomic close commits existed.
    fn reconcile_legacy_outbox_overlap(&mut self) -> io::Result<()> {
        let pending_windows = self.pending.windows();
        if pending_windows.is_empty() {
            return Ok(());
        }
        let mut deliveries: Vec<Delivery> = self
            .outbox
            .iter()
            .filter(|delivery| pending_windows.contains(&delivery.window))
            .cloned()
            .collect();
        if let Ok(aside) = self.outbox.list_aside() {
            for delivery in aside {
                if pending_windows.contains(&delivery.window) {
                    deliveries.push(delivery);
                }
            }
        }
        if deliveries.is_empty() {
            return Ok(());
        }
        deliveries.sort_by(|a, b| (&a.window, &a.name).cmp(&(&b.window, &b.name)));
        let mut to_drop: BTreeSet<Key> = BTreeSet::new();
        let mut backfill: Vec<(Option<u64>, String, Option<String>, Window)> = Vec::new();
        for delivery in deliveries {
            let Ok(bytes) = std::fs::read(&delivery.path) else {
                continue;
            };
            let Ok(text) = std::str::from_utf8(&bytes) else {
                continue;
            };
            let mut parsed: Vec<(Line, String)> = Vec::new();
            let mut valid = true;
            for raw in text.lines() {
                if raw.is_empty() {
                    continue;
                }
                let Ok(line) = serde_json::from_str::<Line>(raw) else {
                    valid = false;
                    break;
                };
                parsed.push((line, wire::sha256_hex(raw.as_bytes())));
            }
            if !valid {
                continue;
            }
            for (outbox_line, outbox_hash) in parsed {
                let key = (
                    delivery.window.clone(),
                    outbox_line.vault.clone(),
                    outbox_line.path.clone(),
                );
                let Some(incarnation) = self.pending.get(&key).map(|meta| meta.incarnation) else {
                    continue;
                };
                let Ok((pending_line, _)) = self.pending.read_line(&key) else {
                    continue;
                };
                if wire::sha256_hex(&pending_line.to_json()) != outbox_hash
                    || pending_line != outbox_line
                {
                    continue;
                }
                to_drop.insert(key);
                if outbox_line.change != Change::Removed
                    && self.source.vault_name.as_deref() == Some(outbox_line.vault.as_str())
                {
                    backfill.push((
                        incarnation,
                        outbox_line.path,
                        outbox_line.previous_path,
                        delivery.window.clone(),
                    ));
                }
            }
        }
        let mut modified = false;
        if !backfill.is_empty()
            && let Some(table) = &mut self.table
        {
            let mut by_inc: BTreeMap<u64, String> = BTreeMap::new();
            for (path, row) in &table.rows {
                if let Some(inc) = row.incarnation {
                    by_inc.insert(inc, path.clone());
                }
            }
            for (inc, path, previous_path, window) in backfill {
                if let Some(row) = find_row_mut(table, &by_inc, inc, &path) {
                    modified |=
                        record_closed_non_removed(row, &window, &path, previous_path.as_deref());
                }
            }
        }
        if modified {
            self.save_table()?;
        }
        if !to_drop.is_empty() {
            let keys: Vec<Key> = to_drop.into_iter().collect();
            self.pending.remove_keys(&keys)?;
            self.pending.sync()?;
        }
        Ok(())
    }

    // Windows and delivery

    /// Close windows that ended at least 90 s ago: their lines become files in the
    /// outbox, and the pending entries go. Bounded so a very long history doesn't
    /// hold up everything else.
    pub fn close_due_windows(&mut self, max_windows: usize) -> io::Result<usize> {
        if self.needs_recovery()
            && let Err(error) = self.ensure_recovered()
        {
            self.runtime.storage_fault = true;
            return Err(error);
        }
        if max_windows == 0 {
            return Ok(0);
        }
        let due = self
            .pending
            .due_windows(self.clock.now_ms(), WINDOW_GRACE_MS);
        if due.is_empty() {
            return Ok(0);
        }
        self.close_recovery_needed = true;
        let staging = self.close_staging_dir();
        remove_dir_if_exists(&staging)?;
        let staged = match self.stage_due_windows(&due, max_windows, &staging) {
            Ok(staged) => staged,
            Err(error) => {
                let _ = remove_dir_if_exists(&staging);
                return Err(error);
            }
        };
        if staged.closed == 0 {
            remove_dir_if_exists(&staging)?;
            self.close_recovery_needed = false;
            return Ok(0);
        }
        let (table_id, close_tx) = match &self.table {
            Some(table) => (
                self.source.vault_root.as_deref().map(table_id_for),
                table.close_tx.saturating_add(1).max(1),
            ),
            None => (None, 0),
        };
        let commit = CloseCommit {
            close_tx,
            table_id,
            vault_name: self.source.vault_name.clone(),
            files: staged.files,
            sent: staged.sent,
            damaged: staged.damaged,
            closed_keys: staged.closed_keys,
        };
        let bytes = serde_json::to_vec(&commit).map_err(io::Error::other)?;
        if let Err(error) = store::atomic_write(&self.close_commit_path(), &bytes) {
            let _ = remove_dir_if_exists(&staging);
            return Err(error);
        }
        self.apply_close_commit(&commit)?;
        self.close_recovery_needed = false;
        Ok(staged.closed)
    }

    #[cfg(test)]
    pub(crate) fn set_fail_after_remove_keys(&mut self, fail: bool) {
        self.fail_after_remove_keys = fail;
    }

    #[cfg(test)]
    pub(crate) fn pending_max_incarnation(&self) -> u64 {
        self.pending.max_incarnation()
    }

    #[cfg(test)]
    pub(crate) fn intake_buf_len(&self) -> usize {
        self.intake_buf.len()
    }

    #[cfg(test)]
    pub(crate) fn table_snapshot(&self) -> Option<Table> {
        self.table.clone()
    }

    #[cfg(all(test, unix))]
    pub(crate) fn pending_needs_rollback(&self) -> bool {
        self.pending.needs_rollback()
    }

    #[cfg(test)]
    pub(crate) fn compact_pending(&mut self) -> io::Result<()> {
        self.pending.compact_now()
    }

    /// The next file to deliver, oldest window first, if backoff allows.
    pub fn next_delivery(&self) -> Option<Delivery> {
        if self
            .retry_after_ms
            .is_some_and(|after| self.clock.now_ms() < after)
        {
            return None;
        }
        self.outbox.oldest().cloned()
    }

    /// Take the journal's answer for a file.
    pub fn record_answer(&mut self, delivery: &Delivery, answer: Answer) -> io::Result<()> {
        if let Err(error) = self.ensure_recovered() {
            self.runtime.storage_fault = true;
            return Err(error);
        }
        match answer {
            Answer::Delivered => {
                self.outbox.remove(delivery)?;
                self.retry_after_ms = None;
                self.retry_step = 0;
                if delivery.first_sight > 0 {
                    if let Some(sync) = self
                        .table
                        .as_mut()
                        .and_then(|table| table.first_sync.as_mut())
                    {
                        // A file waiting from before a restart carries notes this
                        // first send counts again.
                        sync.sent = sync
                            .sent
                            .saturating_add(u64::from(delivery.first_sight))
                            .min(sync.found);
                    }
                    self.table_dirty = true;
                }
                self.finish_first_sync_if_complete();
                self.flush_progress()?;
            }
            Answer::Ahead => {
                self.retry_after_ms = Some(self.clock.now_ms() + AHEAD_RETRY_MS);
            }
            Answer::Invalid => {
                self.outbox.set_aside(delivery)?;
                self.retry_after_ms = None;
            }
            Answer::Retry => {
                self.retry_step = self.retry_step.saturating_add(1);
                let backoff = BACKOFF_INITIAL_MS
                    .saturating_mul(1 << self.retry_step.min(16).saturating_sub(1))
                    .min(BACKOFF_MAX_MS);
                self.retry_after_ms = Some(self.clock.now_ms() + backoff);
            }
        }
        Ok(())
    }

    /// A file waiting in the outbox is gone: something outside the app removed it,
    /// antivirus for one. Its notes go back to unreported so the next scan sends
    /// them again, and the source says some couldn't go.
    pub fn record_file_missing(&mut self, delivery: &Delivery) -> io::Result<()> {
        if let Err(error) = self.ensure_recovered() {
            self.runtime.storage_fault = true;
            return Err(error);
        }
        self.outbox.remove(delivery)?;
        self.retry_after_ms = None;
        self.retry_step = 0;
        if let Some(table) = &mut self.table {
            for row in table.rows.values_mut() {
                if row.sent_window.as_ref() == Some(&delivery.window) {
                    row.sent_window = None;
                    row.sealed_path = None;
                    row.displaced_sealed_paths.clear();
                    row.displaced_sent_window = None;
                    row.mtime_ms = i64::MIN;
                    row.content_hash.clear();
                    row.last_reported_ms = None;
                }
            }
            if let Some(sync) = &mut table.first_sync {
                sync.found = sync.found.saturating_sub(u64::from(delivery.first_sight));
            }
        }
        self.finish_first_sync_if_complete();
        self.save_table()
    }

    /// Save first-sync progress, at most every so often.
    pub fn flush_progress(&mut self) -> io::Result<()> {
        if self.table_dirty
            && self.clock.now_ms() - self.table_saved_ms >= PROGRESS_SAVE_INTERVAL_MS
        {
            self.save_table()?;
        }
        Ok(())
    }

    /// Save anything left unsaved. For shutdown.
    pub fn flush(&mut self) -> io::Result<()> {
        if let Err(error) = self.ensure_recovered() {
            self.runtime.storage_fault = true;
            return Err(error);
        }
        if self.table_dirty {
            self.save_table()?;
        }
        self.pending.sync()
    }

    /// Whether a vault root is recorded on this engine, even when the source is off.
    pub fn has_chosen_vault(&self) -> bool {
        self.source
            .vault_root
            .as_deref()
            .is_some_and(|root| !root.trim().is_empty())
    }

    /// Sealed files only. The host decides which states display this count.
    pub fn sealed_files(&self) -> u64 {
        self.outbox.len() as u64
    }

    /// The status the owner sees. `paused` and `capability` are the caller's facts.
    pub fn status(&self, paused: bool, capability: Option<bool>) -> Status {
        let (outbox_lines, _) = self.outbox_counts();
        let waiting = self.pending.len() as u64 + outbox_lines;
        let attention = if self.runtime.vault_unreadable {
            Some(Attention::VaultUnreadable)
        } else if self.runtime.storage_fault {
            Some(Attention::Storage)
        } else if self.runtime.part_unreadable {
            Some(Attention::PartUnreadable)
        } else {
            None
        };
        let state = if !self.source.enabled {
            State::Off
        } else if matches!(self.source.phase, Phase::Confirm { .. }) {
            State::Confirm
        } else if self.source.phase == Phase::Checking {
            State::Checking
        } else if attention.is_some() {
            State::NeedsAttention
        } else if paused {
            State::Paused
        } else if capability == Some(false) {
            State::WaitingForJournalUpdate
        } else {
            State::On
        };
        let warning = match &self.source.phase {
            Phase::Confirm {
                device,
                last_synced_at,
            } if self.source.enabled => Some(ListedVault {
                vault: self.source.vault_name.clone().unwrap_or_default(),
                device: device.clone(),
                last_synced_at: last_synced_at.clone(),
            }),
            _ => None,
        };
        let sealed_waiting = match state {
            State::Checking if attention.is_some() || capability == Some(false) => 0,
            State::Checking | State::On | State::Paused => self.sealed_files(),
            State::Off
            | State::WaitingForJournalUpdate
            | State::Confirm
            | State::NeedsAttention => 0,
        };
        Status {
            state,
            vault: self
                .source
                .enabled
                .then(|| self.source.vault_name.clone())
                .flatten(),
            warning,
            last_checked_ms: self.runtime.last_checked_ms,
            waiting,
            sealed_waiting,
            first_sync: self.table.as_ref().and_then(|table| table.first_sync),
            not_on_device: self.runtime.not_on_device,
            too_large: self.runtime.too_large,
            aside_count: self.outbox.aside_count(),
            attention,
        }
    }
}

fn table_id_for(root: &str) -> String {
    wire::sha256_hex(root.as_bytes())[..16].to_owned()
}

fn table_path_for_id_in(root: &Path, id: &str) -> io::Result<PathBuf> {
    if id.is_empty()
        || id == "."
        || id == ".."
        || id.contains('/')
        || id.contains('\\')
        || id.contains('\0')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid table identifier",
        ));
    }
    Ok(root.join("tables").join(format!("{id}.json")))
}

fn load_committed_txs(root: &Path) -> io::Result<BTreeMap<String, u64>> {
    let referenced = Pending::referenced_tables(&root.join("pending.log"))?;
    let mut committed = BTreeMap::new();
    for tid in referenced {
        let path = table_path_for_id_in(root, &tid)?;
        let table = Table::load(&path)?;
        committed.insert(tid, table.pending_tx);
    }
    Ok(committed)
}

fn raise_next_incarnation(table: &mut Table, pending: &Pending) {
    let floor = pending.max_incarnation().saturating_add(1).max(1);
    if table.next_incarnation < floor {
        table.next_incarnation = floor;
    }
}

fn max_window<'a>(a: Option<&'a Window>, b: Option<&'a Window>) -> Option<&'a Window> {
    a.max(b)
}

fn record_closed_non_removed(
    row: &mut Row,
    window: &Window,
    path: &str,
    previous_path: Option<&str>,
) -> bool {
    let before = (
        row.sent_window.clone(),
        row.sealed_path.clone(),
        row.displaced_sealed_paths.clone(),
        row.displaced_sent_window.clone(),
    );
    let prev_displaced_len = row.displaced_sealed_paths.len();
    row.displaced_sealed_paths
        .retain(|p| p != path && previous_path != Some(p.as_str()));
    let consumed_displaced = row.displaced_sealed_paths.len() < prev_displaced_len;
    if row.sent_window.as_ref().is_none_or(|sent| window >= sent) {
        row.sent_window = Some(window.clone());
        if let Some(old_sealed) = row.sealed_path.as_deref()
            && old_sealed != path
            && previous_path != Some(old_sealed)
        {
            if !row.displaced_sealed_paths.iter().any(|p| p == old_sealed) {
                row.displaced_sealed_paths.push(old_sealed.to_owned());
            }
            if let Some(old_sent) = before.0.as_ref()
                && row
                    .displaced_sent_window
                    .as_ref()
                    .is_none_or(|cur| old_sent > cur)
            {
                row.displaced_sent_window = Some(old_sent.clone());
            }
        }
        row.sealed_path = Some(path.to_owned());
    } else if row.sealed_path.is_none() || row.sealed_path.as_deref() == previous_path {
        row.sealed_path = Some(path.to_owned());
    } else if row.sealed_path.as_deref() != Some(path) {
        if !row.displaced_sealed_paths.iter().any(|p| p == path) {
            row.displaced_sealed_paths.push(path.to_owned());
        }
        if row
            .displaced_sent_window
            .as_ref()
            .is_none_or(|cur| window > cur)
        {
            row.displaced_sent_window = Some(window.clone());
        }
    }
    if consumed_displaced
        && row.sealed_path.as_deref() == Some(path)
        && let Some(prev_dsw) = before.3.as_ref()
        && row.sent_window.as_ref().is_none_or(|cur| prev_dsw > cur)
    {
        row.sent_window = Some(prev_dsw.clone());
    }
    if row.displaced_sealed_paths.is_empty() {
        row.displaced_sent_window = None;
    }
    row.sent_window != before.0
        || row.sealed_path != before.1
        || row.displaced_sealed_paths != before.2
        || row.displaced_sent_window != before.3
}

fn adopt_sealed_slot(
    row: &mut Row,
    origin: &str,
    sent_window: Option<&Window>,
    as_displaced: bool,
) {
    if as_displaced {
        if row.sealed_path.as_deref() != Some(origin) {
            if !row.displaced_sealed_paths.iter().any(|p| p == origin) {
                row.displaced_sealed_paths.push(origin.to_owned());
            }
            if let Some(sw) = sent_window
                && row
                    .displaced_sent_window
                    .as_ref()
                    .is_none_or(|cur| sw > cur)
            {
                row.displaced_sent_window = Some(sw.clone());
            }
        }
        return;
    }
    if let Some(sw) = sent_window
        && row.sent_window.as_ref().is_none_or(|cur| sw > cur)
    {
        row.sent_window = Some(sw.clone());
    }
    match row.sealed_path.as_deref() {
        None => {
            row.sealed_path = Some(origin.to_owned());
            let prev_len = row.displaced_sealed_paths.len();
            row.displaced_sealed_paths.retain(|p| p != origin);
            if row.displaced_sealed_paths.len() < prev_len
                && let Some(dsw) = row.displaced_sent_window.as_ref()
                && row.sent_window.as_ref().is_none_or(|cur| dsw > cur)
            {
                row.sent_window = Some(dsw.clone());
            }
            if row.displaced_sealed_paths.is_empty() {
                row.displaced_sent_window = None;
            }
        }
        Some(existing) if existing == origin => {}
        Some(_) => {
            if !row.displaced_sealed_paths.iter().any(|p| p == origin) {
                row.displaced_sealed_paths.push(origin.to_owned());
            }
        }
    }
}

struct LiveIncarnations {
    ids: BTreeSet<u64>,
    legacy_count: usize,
}

impl LiveIncarnations {
    fn from_rows(rows: &BTreeMap<String, Row>) -> Self {
        let mut live = Self {
            ids: BTreeSet::new(),
            legacy_count: 0,
        };
        for row in rows.values() {
            live.insert(row.incarnation);
        }
        live
    }

    fn insert(&mut self, inc: Option<u64>) {
        match inc {
            Some(id) => {
                self.ids.insert(id);
            }
            None => self.legacy_count += 1,
        }
    }

    fn is_live_sibling(&self, inc: Option<u64>) -> bool {
        match inc {
            Some(id) => self.ids.contains(&id),
            None => self.legacy_count > 0,
        }
    }
}

fn collect_row_pending(pending: &Pending, vault: &str, path: &str, row: &Row) -> (Vec<Key>, bool) {
    if let Some(inc) = row.incarnation {
        let keys: Vec<Key> = pending
            .keys_for_incarnation(inc)
            .into_iter()
            .filter(|key| key.1 == vault)
            .collect();
        let hit_first_sight = keys
            .iter()
            .any(|key| pending.get(key).is_some_and(|meta| meta.first_sight));
        return (keys, hit_first_sight);
    }
    let entries: Vec<(&Key, &Meta)> = pending.iter().filter(|(key, _)| key.1 == vault).collect();
    let mut keys = Vec::new();
    let mut hit_first_sight = false;
    let mut cursor = path.to_owned();
    let mut bound: Option<(Window, i64)> = None;
    loop {
        let next = entries
            .iter()
            .filter(|(key, meta)| {
                key.2 == cursor
                    && bound
                        .as_ref()
                        .is_none_or(|(bw, bm)| key.0 < *bw && meta.changed_at.ms <= *bm)
            })
            .max_by(|(ka, ma), (kb, mb)| {
                ka.0.cmp(&kb.0)
                    .then_with(|| ma.changed_at.ms.cmp(&mb.changed_at.ms))
            });
        let Some(&(key, meta)) = next else {
            break;
        };
        if meta.incarnation.is_some()
            || meta.change == Change::Removed
            || row.sent_window.as_ref() == Some(&key.0)
        {
            break;
        }
        keys.push(key.clone());
        if meta.first_sight {
            hit_first_sight = true;
            break;
        }
        bound = Some((key.0.clone(), meta.changed_at.ms));
        if meta.change == Change::Renamed {
            let Some(previous) = &meta.previous_path else {
                break;
            };
            cursor.clone_from(previous);
        }
    }
    (keys, hit_first_sight)
}

fn earliest_previous_path(pending: &Pending, keys: &[Key]) -> Option<String> {
    let mut ordered: Vec<&Key> = keys.iter().collect();
    ordered.sort_by(|a, b| {
        let ma = pending.get(a).map_or(i64::MAX, |m| m.changed_at.ms);
        let mb = pending.get(b).map_or(i64::MAX, |m| m.changed_at.ms);
        ma.cmp(&mb).then_with(|| a.0.cmp(&b.0))
    });
    ordered
        .into_iter()
        .find_map(|key| pending.get(key).and_then(|meta| meta.previous_path.clone()))
}

fn find_row_mut<'a>(
    table: &'a mut Table,
    by_inc: &BTreeMap<u64, String>,
    incarnation: Option<u64>,
    path: &str,
) -> Option<&'a mut Row> {
    match incarnation {
        Some(inc) => {
            let current_path = by_inc.get(&inc)?;
            let row = table.rows.get_mut(current_path)?;
            (row.incarnation == Some(inc)).then_some(row)
        }
        None => {
            let row = table.rows.get_mut(path)?;
            row.incarnation.is_none().then_some(row)
        }
    }
}

fn stage_file(staging: &Path, root: &Path, file: &wire::NoteFile) -> io::Result<StagedFile> {
    if !staging.is_dir() {
        store::ensure_dir(staging)?;
        store::sync_dir(root);
    }
    Outbox::write_into(staging, file)?;
    let relative_path = format!(
        "{}/{}/{}-{}/{}",
        file.window.day, file.window.segment, file.lines, file.first_sight, file.name
    );
    Ok(StagedFile {
        window: file.window.clone(),
        name: file.name.clone(),
        lines: file.lines,
        first_sight: file.first_sight,
        relative_path,
    })
}

fn relative_path_buf(base: &Path, relative: &str) -> io::Result<PathBuf> {
    let mut path = base.to_path_buf();
    for part in relative.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains('\\') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid relative path in close commit",
            ));
        }
        path.push(part);
    }
    Ok(path)
}

fn remove_dir_if_exists(path: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn outbox_counts_for(outbox: &Outbox) -> (u64, u64) {
    let mut lines = 0;
    let mut first_sight = 0;
    for delivery in outbox.iter() {
        lines += u64::from(delivery.lines);
        first_sight += u64::from(delivery.first_sight);
    }
    (lines, first_sight)
}

fn finish_first_sync_in(table: &mut Table, pending: &Pending, outbox: &Outbox) -> bool {
    let done = table.first_sync.is_some_and(|sync| {
        sync.sent >= sync.found
            && pending.first_sight_count() == 0
            && outbox_counts_for(outbox).1 == 0
    });
    if done {
        table.first_sync = None;
    }
    done
}

/// Where a listed file went, when the walk saw its file id at another path.
fn path_with_file_id(
    walked: &Walked,
    id: &str,
    except: &str,
    rows: &BTreeMap<String, Row>,
) -> Option<String> {
    let free = |path: &str| path != except && !rows.contains_key(path);
    for (path, note) in &walked.notes {
        if free(path) && note.file_id.as_deref() == Some(id) {
            return Some(path.clone());
        }
    }
    for (path, stored) in &walked.too_large_id_by_path {
        if free(path) && stored == id {
            return Some(path.clone());
        }
    }
    for (path, stored) in &walked.placeholder_id_by_path {
        if free(path) && stored == id {
            return Some(path.clone());
        }
    }
    None
}

/// Whether a directory this scan couldn't reach is one the table knows nothing
/// about, so a missing note may have moved into it.
fn unreachable_folder_is_unknown(walked: &Walked, rows: &BTreeMap<String, Row>) -> bool {
    walked.unreadable_dirs.iter().any(|prefix| {
        rows.range(prefix.clone()..)
            .next()
            .is_none_or(|(path, _)| !path.starts_with(prefix.as_str()))
    })
}

/// Read the configured vault without opening its delivery queue or starting a scan.
pub fn configured_vault(root: &Path) -> Option<(String, Option<Phase>)> {
    let source = load_source(&root.join("source.json")).ok()?;
    Some((source.vault_name?, source.enabled.then_some(source.phase)))
}

fn load_source(path: &Path) -> io::Result<SourceState> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(SourceState::default()),
        Err(error) => Err(error),
    }
}

fn read_note(path: &Path, size: u64) -> ReadNote {
    if size > MAX_NOTE_BYTES as u64 {
        return ReadNote::TooLarge;
    }
    let file = match platform::open_for_read(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return ReadNote::Gone,
        Err(_) => return ReadNote::Unreadable,
    };
    let mut bytes = Vec::with_capacity(size as usize);
    if file
        .take((MAX_NOTE_BYTES as u64) + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return ReadNote::Unreadable;
    }
    if bytes.len() > MAX_NOTE_BYTES {
        return ReadNote::TooLarge;
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if text.len() > MAX_NOTE_BYTES {
        return ReadNote::TooLarge;
    }
    let hash = wire::sha256_hex(text.as_bytes());
    ReadNote::Text { text, hash }
}

/// A folder couldn't become the source, and why.
#[derive(Debug)]
pub enum TurnOnError {
    Refused(Refusal),
    Io(io::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Row {
        Row {
            mtime_ms: 0,
            size: 0,
            file_id: None,
            content_hash: String::new(),
            last_reported_ms: None,
            sent_window: None,
            incarnation: None,
            sealed_path: None,
            displaced_sealed_paths: Vec::new(),
            displaced_sent_window: None,
        }
    }

    #[test]
    fn consuming_displaced_path_lifts_sent_window() {
        let w = |seg: &str| Window {
            day: "20261108".to_owned(),
            segment: seg.to_owned(),
        };
        let w0 = w("090000_300");
        let w0b = w("090500_300");
        let w1 = w("091000_300");

        let mut r = row();
        adopt_sealed_slot(&mut r, "a.md", Some(&w1), true);
        assert!(record_closed_non_removed(&mut r, &w0, "c.md", None));
        assert_eq!(r.sent_window.as_ref(), Some(&w0));
        assert_eq!(r.displaced_sent_window.as_ref(), Some(&w1));
        assert!(record_closed_non_removed(
            &mut r,
            &w0b,
            "a.md",
            Some("c.md")
        ));
        assert_eq!(r.sealed_path.as_deref(), Some("a.md"));
        assert_eq!(r.sent_window.as_ref(), Some(&w1));
        assert!(r.displaced_sealed_paths.is_empty());
        assert_eq!(r.displaced_sent_window, None);

        let mut r2 = row();
        adopt_sealed_slot(&mut r2, "a.md", Some(&w1), true);
        adopt_sealed_slot(&mut r2, "a.md", None, false);
        assert_eq!(r2.sealed_path.as_deref(), Some("a.md"));
        assert_eq!(r2.sent_window.as_ref(), Some(&w1));
        assert!(r2.displaced_sealed_paths.is_empty());
        assert_eq!(r2.displaced_sent_window, None);

        let mut r3 = row();
        adopt_sealed_slot(&mut r3, "a.md", Some(&w1), true);
        adopt_sealed_slot(&mut r3, "a.md", Some(&w0), false);
        assert_eq!(r3.sent_window.as_ref(), Some(&w1));
        assert_eq!(r3.displaced_sent_window, None);
    }

    #[test]
    fn only_an_unreachable_folder_with_no_rows_is_unknown() {
        let mut rows = BTreeMap::new();
        rows.insert("known/a.md".to_owned(), row());

        let mut walked = Walked::default();
        assert!(!unreachable_folder_is_unknown(&walked, &rows));
        walked.unreadable_dirs.push("known/".to_owned());
        assert!(!unreachable_folder_is_unknown(&walked, &rows), "has a row");
        walked.unreadable_dirs.push("new/".to_owned());
        assert!(unreachable_folder_is_unknown(&walked, &rows));
    }

    fn ready(root: &Path, vault: &Path) -> Engine {
        std::fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let mut engine = Engine::open(root.to_path_buf(), Arc::new(crate::SystemClock)).unwrap();
        engine.turn_on(vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        engine
    }

    fn table_file(root: &Path) -> PathBuf {
        std::fs::read_dir(root.join("tables"))
            .unwrap()
            .find_map(|entry| {
                let path = entry.unwrap().path();
                (path.extension().is_some_and(|ext| ext == "json")).then_some(path)
            })
            .unwrap()
    }

    fn table_value(root: &Path) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(table_file(root)).unwrap()).unwrap()
    }

    #[test]
    fn a_false_hook_leaves_the_row_and_the_scan_succeeds() {
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("Notes");
        let mut engine = ready(temp.path(), &vault);
        std::fs::write(vault.join("one.md"), "one").unwrap();
        engine.set_intake_hook(Arc::new(|_| false));
        assert!(matches!(
            engine.scan(&AtomicBool::new(false)).unwrap(),
            ScanOutcome::Done
        ));
        assert_eq!(engine.intakes().len(), 1);
        assert_eq!(engine.intakes()[0].id, 1);
    }

    #[test]
    fn the_first_two_ids_are_one_and_two_and_a_stored_four_stays_four() {
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("Notes");
        let root = temp.path().join("engine");
        let mut engine = ready(&root, &vault);
        std::fs::write(vault.join("a.md"), "a").unwrap();
        std::fs::write(vault.join("b.md"), "b").unwrap();
        engine.set_intake_hook(Arc::new(|_| false));
        engine.scan(&AtomicBool::new(false)).unwrap();
        let mut ids: Vec<u64> = engine.intakes().iter().map(|intake| intake.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, vec![1, 2]);

        let stored = table_file(&root);
        let mut value = table_value(&root);
        value["intakes"] = serde_json::json!([]);
        value["next_intake_id"] = serde_json::json!(4);
        std::fs::write(&stored, serde_json::to_vec(&value).unwrap()).unwrap();
        drop(engine);
        let mut engine = Engine::open(root, Arc::new(crate::SystemClock)).unwrap();
        std::fs::write(vault.join("c.md"), "c").unwrap();
        engine.set_intake_hook(Arc::new(|_| false));
        engine.scan(&AtomicBool::new(false)).unwrap();
        assert_eq!(
            engine
                .intakes()
                .iter()
                .map(|intake| intake.id)
                .collect::<Vec<_>>(),
            vec![4]
        );
    }

    #[test]
    fn a_failed_acknowledgement_leaves_the_row_and_the_scan_succeeds() {
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("Notes");
        let root = temp.path().join("engine");
        let mut engine = ready(&root, &vault);
        let blocked = {
            let json = table_file(&root);
            json.with_file_name(format!(
                ".{}.tmp",
                json.file_name().unwrap().to_string_lossy()
            ))
        };
        engine.set_intake_hook(Arc::new(move |_| {
            let _ = std::fs::create_dir(&blocked);
            true
        }));
        std::fs::write(vault.join("one.md"), "one").unwrap();
        assert!(matches!(
            engine.scan(&AtomicBool::new(false)).unwrap(),
            ScanOutcome::Done
        ));
        assert_eq!(engine.intakes().len(), 1);
        let on_disk = table_value(&root);
        assert_eq!(on_disk["intakes"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_stopped_first_walk_still_records_the_rest() {
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("Notes");
        std::fs::create_dir_all(vault.join(".obsidian")).unwrap();
        for index in 0..300 {
            std::fs::write(vault.join(format!("n{index:04}.md")), "n").unwrap();
        }
        let root = temp.path().join("engine");
        let mut engine = ready(&root, &vault);
        engine.set_intake_hook(Arc::new(|_| false));
        assert!(matches!(
            engine.scan(&AtomicBool::new(true)).unwrap(),
            ScanOutcome::Cancelled
        ));
        let partial = table_value(&root);
        assert_eq!(partial["first_list_open"], true);
        assert_eq!(partial["listing_paths"].as_array().unwrap().len(), 300);
        let partial_rows = partial["rows"].as_object().unwrap().len();
        assert!(partial_rows < 300, "{partial_rows}");
        assert!(partial_rows >= 256, "{partial_rows}");
        assert!(
            partial["intakes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|intake| intake["inventory"] == true)
        );

        std::fs::write(vault.join("during.md"), "during").unwrap();
        assert!(matches!(
            engine.scan(&AtomicBool::new(false)).unwrap(),
            ScanOutcome::Done
        ));
        let finished = table_value(&root);
        assert_eq!(finished["first_list_open"], false);
        assert!(finished["listing_paths"].is_null());
        assert_eq!(finished["rows"].as_object().unwrap().len(), 301);
        let intakes = finished["intakes"].as_array().unwrap();
        assert!(
            intakes
                .iter()
                .any(|intake| { intake["path"] == "n0000.md" && intake["inventory"] == true })
        );
        let during = intakes
            .iter()
            .find(|intake| intake["path"] == "during.md")
            .unwrap();
        assert_eq!(during["inventory"], false);
        assert_eq!(during["first_sight"], true);

        std::fs::write(vault.join("after.md"), "after").unwrap();
        engine.scan(&AtomicBool::new(false)).unwrap();
        let intakes = engine.intakes();
        let added = intakes
            .iter()
            .find(|intake| intake.path == "after.md")
            .unwrap();
        assert!(!added.inventory);
        assert!(added.first_sight);
    }

    #[test]
    fn sealed_waiting_counts_only_outbox_files_and_gates_on_active_state() {
        struct StepClock(std::sync::atomic::AtomicI64);
        impl crate::Clock for StepClock {
            fn now_ms(&self) -> i64 {
                self.0.load(std::sync::atomic::Ordering::SeqCst)
            }
            fn offset_s_at(&self, _ms: i64) -> i32 {
                0
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("Notes");
        std::fs::create_dir_all(vault.join(".obsidian")).unwrap();
        std::fs::write(vault.join("a.md"), "hello").unwrap();
        std::fs::write(vault.join("b.md"), "second note").unwrap();
        let root = temp.path().join("engine");
        let clock = Arc::new(StepClock(std::sync::atomic::AtomicI64::new(
            1_760_000_000_000,
        )));
        let mut engine = Engine::open(root, clock.clone()).unwrap();
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        engine.scan(&AtomicBool::new(false)).unwrap();
        // Still inside open pending window -> sealed_waiting is 0 while waiting > 0.
        let before = engine.status(false, Some(true));
        assert!(before.waiting > 0);
        assert_eq!(before.sealed_waiting, 0);
        // Advance past window close and seal into outbox.
        clock
            .0
            .fetch_add(600_000, std::sync::atomic::Ordering::SeqCst);
        assert!(engine.close_due_windows(10).unwrap() >= 1);
        let sealed = engine.status(false, Some(true));
        assert_eq!(sealed.waiting, 2);
        assert_eq!(sealed.sealed_waiting, 1);
        engine.runtime.part_unreadable = true;
        let part = engine.status(false, Some(true));
        assert_eq!(part.state, State::NeedsAttention);
        assert_eq!(part.attention, Some(Attention::PartUnreadable));
        assert_eq!(part.sealed_waiting, 0);
        assert_eq!(engine.sealed_files(), 1);
        engine.restart_send().unwrap();
        assert_eq!(engine.status(false, Some(true)).sealed_waiting, 0);
        engine.runtime.part_unreadable = false;
        assert_eq!(engine.status(false, Some(false)).sealed_waiting, 0);
        let checking = engine.status(false, Some(true));
        assert_eq!(checking.state, State::Checking);
        assert_eq!(checking.sealed_waiting, 1);
        engine.source.phase = Phase::Active;
        // Unsupported journal or Off -> 0.
        assert_eq!(engine.status(false, Some(false)).sealed_waiting, 0);
        engine.turn_off().unwrap();
        assert_eq!(engine.status(false, Some(true)).sealed_waiting, 0);
    }

    #[test]
    fn has_chosen_vault_tracks_turn_on_turn_off_and_cancel_warning() {
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("Notes");
        std::fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let root = temp.path().join("engine");
        let mut engine = Engine::open(root, Arc::new(crate::SystemClock)).unwrap();
        assert!(!engine.has_chosen_vault());

        engine.turn_on(&vault).unwrap();
        assert!(engine.has_chosen_vault());

        // turn_off retains vault_root so discovery stays suppressed.
        engine.turn_off().unwrap();
        assert!(engine.has_chosen_vault());

        // Confirm warning + cancel_warning clears vault_root back to false.
        engine.turn_on(&vault).unwrap();
        engine
            .apply_vault_list(&[ListedVault {
                vault: "Notes".into(),
                device: Some("other-box".into()),
                last_synced_at: None,
            }])
            .unwrap();
        assert_eq!(engine.status(false, Some(true)).state, State::Confirm);
        engine.cancel_warning().unwrap();
        assert!(!engine.has_chosen_vault());

        // Whitespace-only vault_root counts as not chosen.
        engine.source.vault_root = Some("   ".into());
        assert!(!engine.has_chosen_vault());
    }

    #[test]
    fn clean_idle_skips_close_commit_reads_and_faults_keep_recovery_armed() {
        struct StepClock(std::sync::atomic::AtomicI64);
        impl crate::Clock for StepClock {
            fn now_ms(&self) -> i64 {
                self.0.load(std::sync::atomic::Ordering::SeqCst)
            }
            fn offset_s_at(&self, _ms: i64) -> i32 {
                0
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("state");
        let vault = temp.path().join("vault");
        std::fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let clock = Arc::new(StepClock(std::sync::atomic::AtomicI64::new(
            1_760_000_000_000,
        )));

        // 1. Clean open clears recovery flag; planting a sentinel close-commit.json
        // afterward is untouched by close_due_windows (zero disk reads).
        let mut engine = Engine::open(root.clone(), clock.clone()).unwrap();
        assert!(!engine.needs_recovery());
        assert!(!engine.has_pending_windows());
        let sentinel_commit = root.join("close-commit.json");
        let sentinel_staging = root.join("close-staging");
        std::fs::write(&sentinel_commit, b"{invalid-json-sentinel").unwrap();
        std::fs::create_dir_all(&sentinel_staging).unwrap();
        assert_eq!(engine.close_due_windows(10).unwrap(), 0);
        assert!(sentinel_commit.exists());
        assert!(sentinel_staging.exists());
        std::fs::remove_file(&sentinel_commit).unwrap();
        std::fs::remove_dir_all(&sentinel_staging).unwrap();

        // 2. Fault inside apply_close_commit BEFORE remove_keys (table.save fails;
        // runtime.storage_fault stays false) leaves needs_recovery() == true and rolls forward on retry.
        engine.turn_on(&vault).unwrap();
        engine.apply_vault_list(&[]).unwrap();
        std::fs::write(vault.join("a.md"), "hello").unwrap();
        engine.scan(&AtomicBool::new(false)).unwrap();
        assert!(engine.has_pending_windows());
        clock
            .0
            .fetch_add(600_000, std::sync::atomic::Ordering::SeqCst);
        let tid = table_id_for(engine.source.vault_root.as_deref().unwrap());
        let table_tmp = root.join("tables").join(format!(".{tid}.json.tmp"));
        std::fs::create_dir_all(&table_tmp).unwrap();
        assert!(engine.close_due_windows(10).is_err());
        assert!(!engine.runtime.storage_fault);
        assert!(engine.needs_recovery());
        assert!(sentinel_commit.exists());
        std::fs::remove_dir(&table_tmp).unwrap();
        assert_eq!(engine.close_due_windows(10).unwrap(), 0);
        assert!(!engine.has_pending_windows());
        assert!(!engine.needs_recovery());
        assert!(!sentinel_commit.exists());
        assert!(engine.next_delivery().is_some());

        // 3. Fault AFTER remove_keys (close-commit.json removal fails because it is a directory):
        // has_pending_windows() becomes false while needs_recovery() remains true.
        std::fs::write(vault.join("b.md"), "world").unwrap();
        engine.scan(&AtomicBool::new(false)).unwrap();
        assert!(engine.has_pending_windows());
        clock
            .0
            .fetch_add(600_000, std::sync::atomic::Ordering::SeqCst);
        let keys = engine.pending.due_windows(clock.now_ms(), WINDOW_GRACE_MS);
        let staged = engine
            .stage_due_windows(&keys, 10, &sentinel_staging)
            .unwrap();
        let commit = CloseCommit {
            close_tx: engine.table.as_ref().unwrap().close_tx + 1,
            table_id: Some(tid),
            vault_name: engine.source.vault_name.clone(),
            files: staged.files,
            sent: staged.sent,
            damaged: staged.damaged,
            closed_keys: staged.closed_keys,
        };
        engine.close_recovery_needed = true;
        std::fs::create_dir_all(&sentinel_commit).unwrap();
        assert!(engine.apply_close_commit(&commit).is_err());
        assert!(!engine.has_pending_windows());
        assert!(engine.needs_recovery());
        std::fs::remove_dir(&sentinel_commit).unwrap();
        assert_eq!(engine.close_due_windows(10).unwrap(), 0);
        assert!(!engine.needs_recovery());
        assert!(!sentinel_staging.exists());

        // 4. Double-fault: rollback_pending() succeeds (clearing needs_rollback) and
        // recover_close_commit() fails when close_recovery_needed started false ->
        // needs_recovery() stays true so the next call retries recovery cleanly.
        engine.close_recovery_needed = false;
        engine.pending.discard_writer();
        assert!(engine.pending.needs_rollback());
        std::fs::write(&sentinel_commit, b"{").unwrap();
        assert!(engine.ensure_recovered().is_err());
        assert!(!engine.pending.needs_rollback());
        assert!(engine.needs_recovery());
        std::fs::remove_file(&sentinel_commit).unwrap();
        engine.ensure_recovered().unwrap();
        assert!(!engine.needs_recovery());
    }
}
