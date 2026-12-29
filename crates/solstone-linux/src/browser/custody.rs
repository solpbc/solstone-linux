// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! What the app holds for the journal from the browser, on this computer.
//!
//! - A batch is accepted only after its records and its receipt are on disk, so a
//!   replayed batch id is answered `duplicate` and nothing is taken in twice.
//! - Text is kept in five-minute periods, one `browser_pages.jsonl` each. A finished
//!   period becomes a capture segment under the `_browser` stream folder, and the sync
//!   service delivers it as the `browser` source.
//! - Accepted pages stay here across pairing changes. The extension re-stamps pending
//!   batches when a confirmed destination changes; generation is not an admission key.
//! - One bound covers everything held: past it, new batches are refused as
//!   `queue_full` and the extension is told custody is full.

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use native_browser_frame::{
    ACCEPTED_RETENTION_MS_MIN, FILE_MAX, FUTURE_SKEW_MS_MAX, SPOOL_BYTES_MAX, canonical_stringify,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use crate::local_time;

/// Sidecar naming the period. Dot files are never uploaded.
pub const PERIOD_FILE: &str = ".browser_period.json";
/// The receipts that cover the period's payload, for duplicate answers.
pub const RECEIPTS_FILE: &str = ".browser_receipts.jsonl";
pub const EVIDENCE_FILE: &str = "batch-evidence.jsonl";
const PERIOD_MINUTES: u32 = 5;
/// The longest a finished period can be, and so the ceiling of its segment length.
const PERIOD_MS: u64 = PERIOD_MINUTES as u64 * 60 * 1000;

#[derive(Clone, Debug)]
pub struct Layout {
    pub root: PathBuf,
    pub captures: PathBuf,
}

impl Layout {
    pub fn new(base_dir: &Path) -> Self {
        Self {
            root: super::custody_root(base_dir),
            captures: base_dir.join("captures"),
        }
    }
    fn open(&self) -> PathBuf {
        self.root.join("open")
    }
    // A skipped directory can still contain the receipts for an
    // interrupted unlink. Never infer completion from a failed listing.
    fn periods(&self) -> io::Result<Vec<PathBuf>> {
        let mut dirs = read_dirs(&self.open())?;
        for day in read_dirs(&self.captures)? {
            dirs.extend(
                read_dirs(&day.join(super::STREAM_DIR))?
                    .into_iter()
                    .filter(|p| is_segment(p)),
            );
        }
        Ok(dirs)
    }

    pub fn evidence(&self) -> PathBuf {
        self.root.join(EVIDENCE_FILE)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PeriodRecord {
    period_id: String,
    created_at_ms: u64,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ReceiptLine {
    inst: String,
    batch_id: String,
    end: u64,
    at_ms: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum EvidenceKind {
    Accepted,
    Removed,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct EvidenceLine {
    inst: String,
    batch_id: String,
    kind: EvidenceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at_ms: Option<u64>,
}

type Identity = (String, String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Pending,
    Removing,
    Removed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bucket {
    date: Date,
    index: u32,
}

impl Bucket {
    fn of(now: &Timestamp) -> Self {
        let local = now.to_zoned_datetime(local_time::zone());
        let minutes =
            u32::from(local.hour().unsigned_abs()) * 60 + u32::from(local.minute().unsigned_abs());
        Self {
            date: local.date(),
            index: minutes / PERIOD_MINUTES,
        }
    }
    fn start_ms(&self) -> Option<u64> {
        let minutes = self.index * PERIOD_MINUTES;
        let time = Time::new(
            i8::try_from(minutes / 60).ok()?,
            i8::try_from(minutes % 60).ok()?,
            0,
            0,
        )
        .ok()?;
        let local =
            local_time::from_local(&local_time::zone(), self.date.to_datetime(time)).earliest()?;
        u64::try_from(local_time::unix_millis(local.timestamp())).ok()
    }
    fn end_ms(&self) -> Option<i64> {
        let start = i64::try_from(self.start_ms()?).ok()?;
        Some(start.saturating_add(i64::from(PERIOD_MINUTES) * 60_000))
    }
}

#[derive(Debug)]
struct Period {
    id: String,
    bucket: Bucket,
    window_end_ms: Option<i64>,
    created_at_ms: u64,
    committed: u64,
    receipts_len: u64,
    contexts: HashSet<(String, String)>,
    has_dir: bool,
    uncertain_append: bool,
    published_parent: Option<PathBuf>,
}

#[derive(Clone, Debug)]
struct Receipt {
    state: State,
    period_id: Option<String>,
    at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Accepted { period_id: String },
    Duplicate { period_id: String },
    Rejected { reason: &'static str },
}

/// What the extension is told about capture and delivery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub capture: &'static str,
    pub delivery: &'static str,
    pub failure: Option<&'static str>,
    pub generation: Option<String>,
    pub period_id: Option<String>,
    pub full: bool,
    pub held_bytes: u64,
    /// Nobody is at this desktop; reported with the pause it causes.
    pub away: bool,
}

pub struct Custody {
    #[cfg(test)]
    pub(crate) fail_parent_sync: bool,
    #[cfg(test)]
    fail_receipt_sync: bool,
    #[cfg(test)]
    fail_period_tmp_write: bool,
    #[cfg(test)]
    fail_period_open_sync: bool,
    pub(crate) on_sealed: Option<Box<dyn Fn() + Send + Sync>>,
    layout: Layout,
    period: Option<Period>,
    // Pending proof remains bound to the whole period through removal.
    pending: HashMap<String, Vec<ReceiptLine>>,
    evidence: HashMap<Identity, Receipt>,
    order: Vec<Identity>,
    needs_rewrite: bool,
    next_expiry: u64,
    reserved_uploads: HashSet<PathBuf>,
    /// Finished periods that could not yet be turned into segments; retried each tick.
    unfinished: Vec<(Period, Timestamp)>,
    held_bytes: u64,
    bound: u64,
    #[cfg(test)]
    pub(crate) evidence_fault: Option<crate::private_file::DurableWriteStage>,
    #[cfg(test)]
    pub(super) discard_remove_fault: Option<PathBuf>,
    #[cfg(test)]
    pub(crate) refresh_held_calls: u64,
    #[cfg(test)]
    pub(crate) evidence_rewrite_calls: u64,
    #[cfg(test)]
    pub(crate) tick_calls: u64,
}

impl Custody {
    /// Recover all pending browser pages without binding them to a journal.
    pub fn open(layout: Layout, now: Timestamp) -> io::Result<Self> {
        create_private_dir(&layout.root)?;
        create_private_dir(&layout.open())?;
        // Legacy state is deliberately neither parsed nor imported. Failure to remove
        // it cannot prevent recovery of the current pending store.
        if let Err(error) = remove_dir_all_if_present(&layout.root.join("retired")) {
            tracing::warn!(%error, "Could not remove legacy retired browser pages");
        }
        if let Err(error) = fs::remove_file(layout.root.join("generation.json"))
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "Could not remove legacy browser generation file");
        }
        let mut custody = Self {
            #[cfg(test)]
            fail_parent_sync: false,
            #[cfg(test)]
            fail_receipt_sync: false,
            #[cfg(test)]
            fail_period_tmp_write: false,
            #[cfg(test)]
            fail_period_open_sync: false,
            on_sealed: None,
            layout,
            period: None,
            pending: HashMap::new(),
            evidence: HashMap::new(),
            order: Vec::new(),
            needs_rewrite: false,
            next_expiry: 0,
            reserved_uploads: HashSet::new(),
            unfinished: Vec::new(),
            held_bytes: 0,
            bound: SPOOL_BYTES_MAX as u64,
            #[cfg(test)]
            evidence_fault: None,
            #[cfg(test)]
            discard_remove_fault: None,
            #[cfg(test)]
            refresh_held_calls: 0,
            #[cfg(test)]
            evidence_rewrite_calls: 0,
            #[cfg(test)]
            tick_calls: 0,
        };
        custody.load_evidence(now_ms(&now))?;
        // Account for every accepted identity before shortening even one file.
        let pending = custody.reconcile_evidence()?;
        // Fence a previous replacement whose parent sync was interrupted
        // before allowing reuse of an identity absent from this snapshot.
        sync_dir(&custody.layout.root)?;
        custody.compact(now_ms(&now))?;
        custody.recover_open(now, pending)?;
        if custody.period.is_none() {
            custody.period = Some(new_period(&now));
        }
        custody.refresh_held();
        Ok(custody)
    }

    #[cfg(test)]
    pub(super) fn with_bound(mut self, bound: u64) -> Self {
        self.bound = bound;
        self
    }

    pub fn period_id(&self) -> Option<&str> {
        self.period.as_ref().map(|period| period.id.as_str())
    }

    pub(crate) fn has_unfinished(&self) -> bool {
        !self.unfinished.is_empty()
    }

    pub(crate) fn next_tick_due_ms(&self) -> i64 {
        self.period
            .as_ref()
            .and_then(|period| period.window_end_ms)
            .unwrap_or(0)
    }

    /// True when the 1 s browser clock loop has work to do without consulting the
    /// system timezone: unfinished periods to retry, a missing open period (`due == 0`),
    /// or a reached 5-minute bucket boundary.
    pub(crate) fn clock_tick_due(has_unfinished: bool, next_tick_due_ms: i64, now_ms: i64) -> bool {
        has_unfinished || next_tick_due_ms <= 0 || now_ms >= next_tick_due_ms
    }

    #[cfg(test)]
    pub(crate) fn push_unfinished_for_test(&mut self, now: Timestamp) {
        self.unfinished.push((new_period(&now), now));
    }

    pub fn facts(&self, generation: Option<&str>, paused: bool) -> Facts {
        let held = self.held_bytes > 0;
        let full = self.storage_bytes() >= self.bound
            || self.period.as_ref().is_some_and(|p| p.uncertain_append);
        let Some(generation) = generation else {
            return Facts {
                capture: "not_paired",
                delivery: if held { "kept_locally" } else { "unknown" },
                failure: full.then_some("queue_full"),
                generation: None,
                period_id: None,
                full,
                held_bytes: self.held_bytes,
                away: false,
            };
        };
        Facts {
            capture: if paused {
                "paused"
            } else if full {
                "intake_off"
            } else {
                "permitted"
            },
            delivery: if held { "kept_locally" } else { "idle" },
            failure: full.then_some("queue_full"),
            generation: Some(generation.to_owned()),
            period_id: self.period_id().map(str::to_owned),
            full,
            held_bytes: self.held_bytes,
            away: false,
        }
    }

    /// Start a new period when the five-minute local-clock bucket changes. Returns the
    /// new period id, which every connected browser must hear as a `boundary`.
    pub fn tick(&mut self, now: Timestamp) -> Option<String> {
        #[cfg(test)]
        {
            self.tick_calls = self.tick_calls.saturating_add(1);
        }
        if let Err(error) = self.repair_append() {
            tracing::warn!(%error, "Could not repair an interrupted browser append");
            return None;
        }
        if !self.unfinished.is_empty() {
            let pending = std::mem::take(&mut self.unfinished);
            for (mut period, end) in pending {
                if let Err(error) = self.finalize(&mut period, end) {
                    tracing::debug!(%error, "A browser period is still waiting to finish");
                    self.unfinished.push((period, end));
                }
            }
        }
        let bucket = Bucket::of(&now);
        if self
            .period
            .as_ref()
            .is_some_and(|period| period.bucket == bucket)
        {
            if self.storage_bytes() >= self.bound {
                self.try_compact(now_ms(&now));
            }
            return None;
        }
        self.rotate(now)
    }

    // A failed sync can leave a whole receipt visible. Before reusing its identity
    // or sealing the period, durably undo only the unacknowledged append. If we
    // crash first, normal startup recovery can still adopt a complete receipt.
    fn repair_append(&mut self) -> io::Result<()> {
        if !self.period.as_ref().is_some_and(|p| p.uncertain_append) {
            return Ok(());
        }
        let result = self.repair_append_inner();
        self.refresh_held();
        result
    }

    fn repair_append_inner(&mut self) -> io::Result<()> {
        let Some(period) = self.period.as_mut().filter(|p| p.uncertain_append) else {
            return Ok(());
        };
        let directory = self.layout.open().join(&period.id);
        if period.committed == 0 && !directory.try_exists()? {
            sync_dir(&self.layout.open())?;
            period.has_dir = false;
            period.uncertain_append = false;
            return Ok(());
        }
        check_period_files(&directory)?;
        // The receipt must stop referencing the tail before those pages disappear.
        for (name, len) in [
            (RECEIPTS_FILE, period.receipts_len),
            (super::PAGES_FILENAME, period.committed),
        ] {
            let path = directory.join(name);
            let file = match OpenOptions::new().write(true).open(path) {
                Err(e) if len == 0 && e.kind() == io::ErrorKind::NotFound => continue,
                result => result?,
            };
            if file.metadata()?.len() < len {
                return Err(io::Error::other("incomplete browser period"));
            }
            file.set_len(len)?;
            file.sync_data()?;
        }
        if period.committed == 0 {
            // Clear a stale period-file temp left by a failed initial setup write
            // before checking whether the setup directory is otherwise empty.
            match fs::remove_file(directory.join(format!(".{PERIOD_FILE}.tmp"))) {
                Ok(()) => sync_dir(&directory)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            if fs::read_dir(&directory)?.next().transpose()?.is_some() && !empty_setup(&directory)?
            {
                return Err(io::Error::other("unexpected browser setup"));
            }
            remove_empty_setup(&directory)?;
            period.has_dir = false;
        }
        period.uncertain_append = false;
        Ok(())
    }

    fn rotate(&mut self, now: Timestamp) -> Option<String> {
        if let Some(mut period) = self.period.take()
            && let Err(error) = self.finalize(&mut period, now)
        {
            tracing::warn!(%error, "Could not finish a browser period yet; it stays held");
            self.unfinished.push((period, now));
        }
        self.try_compact(now_ms(&now));
        let period = new_period(&now);
        let id = period.id.clone();
        self.period = Some(period);
        self.refresh_held();
        Some(id)
    }

    /// Accept one decoded batch. The second value is a new period id when accepting it
    /// had to start a new period.
    pub fn accept(&mut self, batch: &Value, now: Timestamp) -> (Outcome, Option<String>) {
        let field = |name: &str| batch.get(name).and_then(Value::as_str).unwrap_or_default();
        let (inst, batch_id) = (field("inst"), field("batch_id"));
        let key = (inst.to_owned(), batch_id.to_owned());
        if let Some(receipt) = self.evidence.get(&key) {
            return (
                Outcome::Duplicate {
                    period_id: receipt
                        .period_id
                        .clone()
                        .or_else(|| self.period_id().map(str::to_owned))
                        .unwrap_or_default(),
                },
                None,
            );
        }
        if let Err(error) = self.repair_append() {
            tracing::warn!(%error, "Could not repair an interrupted browser append");
            return (reject("queue_full"), None);
        }
        if self
            .period
            .as_ref()
            .is_some_and(|period| period.committed > 0 && self.active_proof(period).is_err())
        {
            return (reject("queue_full"), None);
        }
        let now_ms = now_ms(&now);
        let queued_at = batch
            .get("queued_at_ms")
            .and_then(native_browser_frame::codec::nonnegative_integer)
            .unwrap_or(0);
        if queued_at > now_ms.saturating_add(FUTURE_SKEW_MS_MAX) {
            return (reject("age_policy"), None);
        }
        let Some(records) = batch.get("records").and_then(Value::as_array) else {
            return (reject("malformed"), None);
        };
        if records.is_empty() {
            return (reject("malformed"), None);
        }
        let mut payload = String::new();
        for record in records {
            if canonical_stringify(record, &mut payload).is_err() {
                return (reject("malformed"), None);
            }
            payload.push('\n');
        }
        let bytes = payload.len() as u64;
        if bytes > FILE_MAX as u64 {
            return (reject("oversize"), None);
        }
        let mut rotated = None;
        if self.period.as_ref().is_some_and(|period| {
            period.committed > 0 && period.committed + bytes > FILE_MAX as u64
        }) {
            rotated = self.rotate(now);
        }
        let first = &records[0];
        let context = (
            inst.to_owned(),
            first
                .get("ctx")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        let snapshot = first.get("t").and_then(Value::as_str) == Some("segment_start");
        if self.period.is_none() {
            self.period = Some(new_period(&now));
        }
        let period = self.period.as_ref().expect("period initialized");
        if !snapshot && !period.contexts.contains(&context) {
            return (reject("snapshot_required"), rotated);
        }
        let evidence_line = EvidenceLine {
            inst: inst.to_owned(),
            batch_id: batch_id.to_owned(),
            kind: EvidenceKind::Accepted,
            at_ms: Some(now_ms),
        };
        let mut line = serde_json::to_vec(&evidence_line).expect("serializable browser identity");
        line.push(b'\n');
        let receipt_growth = self
            .period
            .as_ref()
            .and_then(|period| {
                serde_json::to_vec(&ReceiptLine {
                    inst: inst.to_owned(),
                    batch_id: batch_id.to_owned(),
                    end: period.committed + bytes,
                    at_ms: now_ms,
                })
                .ok()
            })
            .map_or(0, |line| line.len() as u64 + 1);
        let period_growth = self.period.as_ref().map_or(0, |period| {
            if period.has_dir {
                0
            } else {
                serde_json::to_vec(&PeriodRecord {
                    period_id: period.id.clone(),
                    created_at_ms: period.created_at_ms,
                })
                .map_or(0, |line| line.len() as u64)
            }
        });
        let growth = bytes + line.len() as u64 + receipt_growth + period_growth;
        if self.needs_rewrite || self.storage_bytes() + growth > self.bound {
            self.try_compact(now_ms);
            if self.needs_rewrite || self.storage_bytes() + growth > self.bound {
                return (reject("queue_full"), rotated);
            }
        }
        match self.commit(&payload, inst, batch_id, now_ms) {
            Ok((period_id, needs_full_refresh, added_bytes)) => {
                // The period receipt already commits the batch. Repair a failed
                // append before another write, or from that receipt on restart.
                if let Err(error) = self.append_acceptance(&line) {
                    tracing::warn!(%error, "Could not record a browser batch identity");
                    self.needs_rewrite = true;
                }
                let period = self.period.as_mut().expect("committed into a period");
                if snapshot {
                    period.contexts.insert(context);
                }
                self.next_expiry = 0;
                self.order.push(key.clone());
                self.evidence.insert(
                    key,
                    Receipt {
                        state: State::Pending,
                        period_id: Some(period_id.clone()),
                        at_ms: now_ms,
                    },
                );
                if needs_full_refresh {
                    self.refresh_held();
                } else {
                    self.held_bytes = self.held_bytes.saturating_add(added_bytes);
                }
                (Outcome::Accepted { period_id }, rotated)
            }
            Err(error) => {
                tracing::warn!(%error, "Could not keep a browser batch");
                self.refresh_held();
                (reject("queue_full"), rotated)
            }
        }
    }

    /// Write the records, then the receipt that covers them, each at the length this
    /// process knows is committed. Bytes past that length are never covered by a
    /// receipt, so a failed or torn write is overwritten by the next one, and a crash
    /// leaves them to be cut back on reopen.
    fn commit(
        &mut self,
        payload: &str,
        inst: &str,
        batch_id: &str,
        at_ms: u64,
    ) -> io::Result<(String, bool, u64)> {
        let open_root = self.layout.open();
        let period = self.period.as_mut().expect("commit needs a period");
        let directory = open_root.join(&period.id);
        let first = !period.has_dir;
        period.uncertain_append = true;
        if first {
            create_private_dir(&directory)?;
            #[cfg(test)]
            if self.fail_period_tmp_write {
                let tmp = directory.join(format!(".{PERIOD_FILE}.tmp"));
                fs::write(&tmp, b"{partial")?;
                return Err(io::Error::other("browser period tmp write fixture"));
            }
            write_atomic(
                &directory.join(PERIOD_FILE),
                &serde_json::to_vec(&PeriodRecord {
                    period_id: period.id.clone(),
                    created_at_ms: period.created_at_ms,
                })
                .map_err(io::Error::other)?,
            )?;
            #[cfg(test)]
            if self.fail_period_open_sync {
                return Err(io::Error::other("browser open dir sync fixture"));
            }
            sync_dir(&open_root)?;
            period.has_dir = true;
        }
        let end = period.committed + payload.len() as u64;
        let receipt = ReceiptLine {
            inst: inst.to_owned(),
            batch_id: batch_id.to_owned(),
            end,
            at_ms,
        };
        let mut line = serde_json::to_vec(&receipt).map_err(io::Error::other)?;
        line.push(b'\n');
        let pages_had_tail = write_at(
            &directory.join(super::PAGES_FILENAME),
            period.committed,
            payload.as_bytes(),
        )?;
        let receipts_had_tail =
            write_at(&directory.join(RECEIPTS_FILE), period.receipts_len, &line)?;
        #[cfg(test)]
        if self.fail_receipt_sync {
            return Err(io::Error::other("browser receipt sync fixture"));
        }
        if period.committed == 0 {
            // The payload and receipt files are new: make their names durable too.
            sync_dir(&directory)?;
        }
        self.pending
            .entry(period.id.clone())
            .or_default()
            .push(receipt);
        period.uncertain_append = false;
        period.committed = end;
        period.receipts_len += line.len() as u64;
        let added_bytes = payload.len() as u64 + line.len() as u64;
        let needs_full_refresh = first || pages_had_tail || receipts_had_tail;
        Ok((period.id.clone(), needs_full_refresh, added_bytes))
    }

    /// Turn a finished period into a capture segment the sync service delivers.
    fn finalize(&self, period: &mut Period, end: Timestamp) -> io::Result<()> {
        if let Some(parent) = &period.published_parent {
            // The rename already succeeded. Retry the sync, never the rename.
            return sync_dir(parent);
        }
        let directory = self.layout.open().join(&period.id);
        if !period.has_dir {
            return Ok(());
        }
        self.active_proof(period)?.trim_tail(&directory)?;
        let bucket_start = period.bucket.start_ms();
        let start_ms = bucket_start
            .unwrap_or(period.created_at_ms)
            .max(period.created_at_ms);
        // A period never runs past its own window, however late it is finished: the
        // first tick after a suspend can come hours after the window closed.
        let window_end = bucket_start
            .map(|bucket_start| bucket_start + PERIOD_MS)
            .filter(|window_end| *window_end > start_ms)
            .unwrap_or(start_ms + PERIOD_MS);
        let captures = &self.layout.captures;
        let parent = move_period(
            &directory,
            |day| captures.join(day).join(super::STREAM_DIR),
            start_ms,
            now_ms(&end).min(window_end),
        )?;
        period.published_parent = Some(parent.clone());
        // Rename publishes a nonempty segment even if the following sync fails.
        if let Some(notify) = &self.on_sealed {
            notify();
        }
        #[cfg(test)]
        if self.fail_parent_sync {
            return Err(io::Error::other("browser directory sync fixture"));
        }
        sync_dir(&parent)
    }

    fn active_proof(&self, period: &Period) -> io::Result<Proof> {
        let directory = self.layout.open().join(&period.id);
        let proof = Proof::read(&directory)?;
        proof.check_payload(&directory, true)?;
        if !self.matches_pending(&directory, &proof)
            || proof.end() != period.committed
            || proof.offset != period.receipts_len
            || self.removed(&proof)
        {
            return Err(io::Error::other("browser receipts changed"));
        }
        Ok(proof)
    }

    fn recover_open(
        &mut self,
        now: Timestamp,
        pending: Vec<(PathBuf, PeriodRecord, Proof)>,
    ) -> io::Result<()> {
        let bucket = Bucket::of(&now);
        for (directory, record, proof) in pending {
            proof.trim_tail(&directory)?;
            let committed = proof.end();
            let created = Timestamp::from_millisecond(record.created_at_ms as i64).unwrap_or(now);
            let created_bucket = Bucket::of(&created);
            let mut period = Period {
                id: record.period_id.clone(),
                window_end_ms: created_bucket.end_ms(),
                bucket: created_bucket,
                created_at_ms: record.created_at_ms,
                committed,
                receipts_len: proof.offset,
                contexts: snapshot_contexts(&directory.join(super::PAGES_FILENAME)),
                has_dir: true,
                uncertain_append: false,
                published_parent: None,
            };
            if period.bucket == bucket && self.period.is_none() {
                self.period = Some(period);
            } else {
                // The period ended no later than its last accepted batch. Reopening
                // can rewrite the pages file, so its modified time is only a fallback,
                // and the finish clamps the end to the period's window either way.
                let end = proof
                    .lines
                    .last()
                    .map(|r| r.at_ms)
                    .or_else(|| modified_ms(&directory.join(super::PAGES_FILENAME)))
                    .and_then(|ms| Timestamp::from_millisecond(ms as i64).ok())
                    .unwrap_or(now);
                if let Err(error) = self.finalize(&mut period, end) {
                    tracing::warn!(%error, "Could not finish a browser period yet");
                    self.unfinished.push((period, end));
                }
            }
        }
        Ok(())
    }

    fn try_compact(&mut self, now: u64) {
        if let Err(error) = self.compact(now) {
            tracing::warn!(%error, "Could not shorten browser replay history");
        }
    }

    fn compact(&mut self, now: u64) -> io::Result<()> {
        if !self.needs_rewrite && now < self.next_expiry {
            return Ok(());
        }
        // A browser retries its oldest unanswered batch first, even after
        // a long absence. Rank distinct acceptances, never removal retries
        // or wall-clock times, and protect each installation separately.
        let mut newer = HashMap::new();
        for (inst, _) in &self.order {
            newer.insert(inst.as_str(), 0usize);
        }
        let keep = (8192 / newer.len().max(1)).clamp(1, 2048);
        let mut expired = vec![false; self.order.len()];
        let mut next = u64::MAX;
        for (i, key) in self.order.iter().enumerate().rev() {
            let receipt = &self.evidence[key];
            let count = newer.get_mut(key.0.as_str()).unwrap();
            if *count >= keep && receipt.state == State::Removed {
                let deadline = receipt.at_ms.saturating_add(ACCEPTED_RETENTION_MS_MIN);
                if now > deadline {
                    expired[i] = true;
                } else {
                    next = next.min(deadline.saturating_add(1));
                }
            }
            *count += 1;
        }
        if expired.contains(&true) || self.needs_rewrite {
            // Keep answering duplicate until even the rename is durable.
            self.replace_evidence(&expired).map_err(io::Error::other)?;
            let mut flags = expired.into_iter();
            self.order.retain(|key| {
                if flags.next().unwrap() {
                    self.evidence.remove(key);
                    false
                } else {
                    true
                }
            });
            self.order.shrink_to_fit();
            self.evidence.shrink_to_fit();
        }
        // A full upgraded store can have millions of rows. Skip scanning
        // again until the first deadline or a change in rank or removal.
        self.next_expiry = next;
        Ok(())
    }

    /// Recount what is held for the journal: open periods plus finished browser
    /// segments not yet released by the sync service.
    pub fn refresh_held(&mut self) {
        #[cfg(test)]
        {
            self.refresh_held_calls = self.refresh_held_calls.saturating_add(1);
        }
        self.held_bytes = held_bytes(&self.layout);
    }

    /// Replay evidence uses storage but is not waiting to go into the journal.
    fn storage_bytes(&self) -> u64 {
        self.held_bytes + file_len(&self.layout.evidence())
    }

    fn load_evidence(&mut self, now: u64) -> io::Result<()> {
        let file = match File::open(self.layout.evidence()) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        let mut reader = BufReader::new(file);
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line)? != 0 {
            if line.last() != Some(&b'\n') {
                self.needs_rewrite = true;
                break;
            }
            let row: EvidenceLine = serde_json::from_slice(&line)?;
            if row.inst.is_empty() || row.batch_id.is_empty() {
                return Err(io::Error::other("invalid browser identity"));
            }
            let key = (row.inst, row.batch_id);
            match row.kind {
                EvidenceKind::Accepted => {
                    if let Some(previous) = self.evidence.get(&key) {
                        if previous.state != State::Pending {
                            return Err(io::Error::other("acceptance after browser removal"));
                        }
                    } else {
                        // Old evidence has no date. Start its protection on
                        // first observation and persist that across restarts.
                        self.needs_rewrite |= row.at_ms.is_none();
                        self.order.push(key.clone());
                        self.evidence.insert(
                            key,
                            Receipt {
                                period_id: None,
                                at_ms: row.at_ms.unwrap_or(now),
                                state: State::Pending,
                            },
                        );
                    }
                }
                EvidenceKind::Removed => {
                    let receipt = self
                        .evidence
                        .get_mut(&key)
                        .ok_or_else(|| io::Error::other("missing browser acceptance"))?;
                    // Reconciliation completes outstanding unlinks before pruning.
                    receipt.state = State::Removed;
                }
            }
            line.clear();
        }
        Ok(())
    }

    fn append_acceptance(&self, line: &[u8]) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .mode(0o600)
            .open(self.layout.evidence())?;
        #[cfg(test)]
        if self.evidence_fault == Some(crate::private_file::DurableWriteStage::Write) {
            file.write_all(&line[..line.len() / 2])?;
            return Err(io::Error::other("interrupted acceptance append"));
        }
        file.write_all(line)?;
        file.sync_data()?;
        if self.order.is_empty() {
            sync_dir(&self.layout.root)?;
        }
        Ok(())
    }

    // Snapshot the whole removal in one rename. A partial set of removal
    // lines must never become permission to erase part of a period.
    fn replace_evidence(
        &mut self,
        expired: &[bool],
    ) -> Result<(), crate::private_file::PrivateFileError> {
        let mut bytes = Vec::new();
        for (i, key) in self.order.iter().enumerate() {
            if expired.get(i) == Some(&true) {
                continue;
            }
            let receipt = &self.evidence[key];
            let mut row = EvidenceLine {
                inst: key.0.clone(),
                batch_id: key.1.clone(),
                kind: EvidenceKind::Accepted,
                at_ms: Some(receipt.at_ms),
            };
            serde_json::to_writer(&mut bytes, &row).expect("serializable browser identity");
            bytes.push(b'\n');
            if receipt.state != State::Pending {
                row.kind = EvidenceKind::Removed;
                row.at_ms = None;
                serde_json::to_writer(&mut bytes, &row).expect("serializable browser identity");
                bytes.push(b'\n');
            }
        }
        let fault: &dyn crate::private_file::DurableWriteFault = &crate::private_file::NoWriteFault;
        #[cfg(test)]
        let injected = self.evidence_fault.map(EvidenceWriteFault);
        #[cfg(test)]
        let fault = injected.as_ref().map_or(fault, |f| f as _);
        #[cfg(test)]
        {
            self.evidence_rewrite_calls += 1;
        }
        self.needs_rewrite = true;
        crate::private_file::atomic_write_bytes_with_fault(&self.layout.evidence(), &bytes, fault)?;
        self.needs_rewrite = false;
        Ok(())
    }

    fn matches_pending(&self, directory: &Path, proof: &Proof) -> bool {
        read_period(directory)
            .is_some_and(|record| self.pending.get(&record.period_id) == Some(&proof.lines))
    }

    fn removed(&self, proof: &Proof) -> bool {
        proof.lines.iter().any(|r| {
            self.evidence
                .get(&(r.inst.clone(), r.batch_id.clone()))
                .is_some_and(|entry| entry.state != State::Pending)
        })
    }

    fn validate_tombstone_directory(&self, directory: &Path) -> io::Result<ValidatedDirectory> {
        let proof = Proof::read(directory)?;
        check_period_files(directory)?;
        // A retry may find just the receipts after an interrupted unlink.
        let record = read_period(directory);
        if record
            .as_ref()
            .and_then(|r| self.pending.get(&r.period_id))
            .is_some_and(|lines| lines != &proof.lines)
        {
            return Err(io::Error::other("browser period proof changed"));
        }
        let retry = self.all_removed(&proof);
        if proof.torn || !retry {
            proof.check_payload(directory, false)?;
            if !self.matches_pending(directory, &proof) {
                return Err(io::Error::other("browser period proof changed"));
            }
            if self.removed(&proof) {
                return Err(io::Error::other("mixed browser removal proof"));
            }
        }
        let identities: Vec<_> = proof
            .lines
            .into_iter()
            .map(|r| (r.inst, r.batch_id))
            .collect();
        Ok(ValidatedDirectory {
            directory: directory.to_path_buf(),
            period_id: record.map(|r| r.period_id),
            identities,
            retry,
        })
    }

    fn tombstone_directory(&mut self, directory: &Path) -> io::Result<Vec<Identity>> {
        let validated = self.validate_tombstone_directory(directory)?;
        for key in &validated.identities {
            self.evidence.get_mut(key).expect("verified identity").state = State::Removing;
        }
        // Even if the parent sync fails after rename, the visible tombstone
        // must block further upload. Retry the whole commit before unlink.
        if let Err(error) = self.replace_evidence(&[]) {
            if !validated.retry
                && !matches!(
                    error,
                    crate::private_file::PrivateFileError::Io {
                        target: "directory",
                        operation: "fsync",
                        ..
                    }
                )
            {
                for key in &validated.identities {
                    self.evidence.get_mut(key).unwrap().state = State::Pending;
                }
            }
            return Err(io::Error::other(error));
        }
        if let Some(period_id) = validated.period_id {
            self.pending.remove(&period_id);
        }
        Ok(validated.identities)
    }

    fn all_removed(&self, proof: &Proof) -> bool {
        proof.lines.iter().all(|r| {
            self.evidence
                .get(&(r.inst.clone(), r.batch_id.clone()))
                .is_some_and(|entry| entry.state != State::Pending)
        })
    }

    fn remove_period(&mut self, directory: &Path) -> io::Result<()> {
        let identities = self.tombstone_directory(directory)?;
        #[cfg(test)]
        if self.discard_remove_fault.as_deref() == Some(directory) {
            return Err(io::Error::other("injected browser directory removal fault"));
        }
        remove_tombstoned_directory(directory)?;
        self.next_expiry = 0;
        for key in identities {
            self.evidence.get_mut(&key).unwrap().state = State::Removed;
        }
        Ok(())
    }

    /// Reserve a finalized browser segment while sync reads and uploads it.
    pub fn reserve_upload(&mut self, path: &Path) -> bool {
        let Ok(proof) = Proof::read(path) else {
            return false;
        };
        check_period_files(path).is_ok()
            && self.matches_pending(path, &proof)
            && !self.removed(&proof)
            && proof.check_payload(path, false).is_ok()
            && self.reserved_uploads.insert(path.to_path_buf())
    }

    pub fn release_upload(&mut self, path: &Path) {
        self.reserved_uploads.remove(path);
    }

    pub fn remove_confirmed_segment(&mut self, path: &Path) -> io::Result<()> {
        let result = self.remove_period(path);
        self.refresh_held();
        result
    }

    pub fn discard_pending(&mut self) -> io::Result<()> {
        self.repair_append()?;
        // Pass 1: read-only validation across all non-reserved periods before mutating
        // evidence or unlinking any directory.
        let mut validated = Vec::new();
        let mut seen_periods = HashSet::new();
        let mut seen_identities = HashSet::new();
        for directory in self.layout.periods()? {
            if self.reserved_uploads.contains(&directory) {
                continue;
            }
            let entry = self.validate_tombstone_directory(&directory)?;
            if let Some(period_id) = &entry.period_id
                && !seen_periods.insert(period_id.clone())
            {
                return Err(io::Error::other("duplicate browser period"));
            }
            for id in &entry.identities {
                if !seen_identities.insert(id.clone()) {
                    return Err(io::Error::other("duplicate browser batch identity"));
                }
            }
            validated.push(entry);
        }
        // Pass 2: commit all validated tombstones in a single atomic evidence rewrite.
        if !validated.is_empty() {
            for entry in &validated {
                for key in &entry.identities {
                    self.evidence.get_mut(key).expect("verified identity").state = State::Removing;
                }
            }
            if let Err(error) = self.replace_evidence(&[]) {
                if !matches!(
                    error,
                    crate::private_file::PrivateFileError::Io {
                        target: "directory",
                        operation: "fsync",
                        ..
                    }
                ) {
                    for entry in &validated {
                        if !entry.retry {
                            for key in &entry.identities {
                                self.evidence.get_mut(key).unwrap().state = State::Pending;
                            }
                        }
                    }
                }
                return Err(io::Error::other(error));
            }
            for entry in &validated {
                if let Some(period_id) = &entry.period_id {
                    self.pending.remove(period_id);
                }
            }
        }
        // Pass 3: unlink tombstoned directories; partial failure leaves remaining
        // entries durably tombstoned for in-process retry or reopen recovery.
        for entry in validated {
            #[cfg(test)]
            if self.discard_remove_fault.as_deref() == Some(entry.directory.as_path()) {
                self.refresh_held();
                return Err(io::Error::other("injected browser directory removal fault"));
            }
            if let Err(error) = remove_tombstoned_directory(&entry.directory) {
                self.refresh_held();
                return Err(error);
            }
            self.next_expiry = 0;
            for key in entry.identities {
                self.evidence.get_mut(&key).unwrap().state = State::Removed;
            }
            if self
                .period
                .as_ref()
                .is_some_and(|period| self.layout.open().join(&period.id) == entry.directory)
            {
                self.period = None;
            }
            self.unfinished
                .retain(|(period, _)| self.layout.open().join(&period.id) != entry.directory);
        }
        self.period = Some(new_period(&Timestamp::now()));
        self.refresh_held();
        Ok(())
    }

    fn reconcile_evidence(&mut self) -> io::Result<Vec<(PathBuf, PeriodRecord, Proof)>> {
        let mut pending = Vec::new();
        let mut unlinks = Vec::new();
        let mut empty = Vec::new();
        let mut found = HashSet::new();
        for directory in self.layout.periods()? {
            let open = directory.parent() == Some(self.layout.open().as_path());
            if open {
                // A period marker that never got its name. It precedes every
                // page and is never read.
                match fs::remove_file(directory.join(format!(".{PERIOD_FILE}.tmp"))) {
                    Ok(()) => sync_dir(&directory)?,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                }
            }
            if fs::read_dir(&directory)?.next().transpose()?.is_none()
                || (open && empty_setup(&directory)?)
            {
                empty.push(directory);
                continue;
            }
            let proof = Proof::read(&directory)?;
            if !proof.torn && self.all_removed(&proof) {
                unlinks.push(directory);
                continue;
            }
            proof.check_recovery(&directory, open)?;
            if self.removed(&proof) {
                return Err(io::Error::other("mixed browser removal proof"));
            }
            let record = read_period(&directory);
            if let Some(record) = &record
                && self
                    .pending
                    .insert(record.period_id.clone(), proof.lines.clone())
                    .is_some()
            {
                return Err(io::Error::other("duplicate browser period"));
            }
            for receipt in &proof.lines {
                let key = (receipt.inst.clone(), receipt.batch_id.clone());
                if !found.insert(key.clone()) {
                    return Err(io::Error::other("duplicate pending browser receipt"));
                }
                let entry = self.evidence.entry(key.clone()).or_insert_with(|| {
                    self.order.push(key);
                    self.needs_rewrite = true;
                    Receipt {
                        state: State::Pending,
                        period_id: None,
                        at_ms: receipt.at_ms,
                    }
                });
                entry.period_id = record.as_ref().map(|r| r.period_id.clone());
            }
            if open {
                let record = record.ok_or_else(|| io::Error::other("missing browser period"))?;
                if directory != self.layout.open().join(&record.period_id) {
                    return Err(io::Error::other("mismatched browser period"));
                }
                pending.push((directory, record, proof));
            }
        }
        if self
            .evidence
            .iter()
            .any(|(key, entry)| entry.state == State::Pending && !found.contains(key))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "accepted browser identity has no pending payload or removal tombstone",
            ));
        }
        // No disk changes to receipts, evidence or payloads before every
        // accepted identity is accounted for, including on unlink retries.
        if !unlinks.is_empty() {
            sync_dir(&self.layout.root)?;
            for directory in unlinks {
                remove_tombstoned_directory(&directory)?;
            }
        }
        for directory in empty {
            remove_empty_setup(&directory)?;
        }
        Ok(pending)
    }
}

pub fn held_bytes(layout: &Layout) -> u64 {
    let dirs = sorted_dirs(&layout.open())
        .into_iter()
        .chain(browser_segments(&layout.captures));
    dirs.fold(0_u64, |sum, directory| {
        sum + file_len(&directory.join(super::PAGES_FILENAME))
            + file_len(&directory.join(PERIOD_FILE))
            + file_len(&directory.join(RECEIPTS_FILE))
    })
}

/// Bytes in sealed, unacknowledged, non-refused browser segments waiting to sync.
/// Excludes open period directories (`layout.open()`), valid acks, and
/// pairing-matched refused segments, without altering quota [`held_bytes`].
pub fn sealed_waiting_bytes(
    layout: &Layout,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> u64 {
    browser_segments(&layout.captures)
        .into_iter()
        .filter(|directory| {
            crate::sync::is_segment_waiting_for_pairing(
                directory,
                current_identity,
                current_pairing,
            )
        })
        .fold(0_u64, |sum, directory| {
            sum + file_len(&directory.join(super::PAGES_FILENAME))
                + file_len(&directory.join(PERIOD_FILE))
                + file_len(&directory.join(RECEIPTS_FILE))
        })
}

fn new_period(now: &Timestamp) -> Period {
    let bucket = Bucket::of(now);
    Period {
        id: random_id().unwrap_or_else(|_| format!("{:032x}", now_ms(now))),
        window_end_ms: bucket.end_ms(),
        bucket,
        created_at_ms: now_ms(now),
        committed: 0,
        receipts_len: 0,
        contexts: HashSet::new(),
        has_dir: false,
        uncertain_append: false,
        published_parent: None,
    }
}

/// Move an open period directory to `<stream_root>/<day>/<HHMMSS_LEN>`, named by its
/// local start time like every capture segment.
fn move_period(
    directory: &Path,
    parent_for_day: impl Fn(&str) -> PathBuf,
    start_ms: u64,
    end_ms: u64,
) -> io::Result<PathBuf> {
    let start = local_time::at_millis(start_ms as i64)
        .ok_or_else(|| io::Error::other("period start is not a local time"))?;
    let day = format!("{:04}{:02}{:02}", start.year(), start.month(), start.day());
    let stem = format!(
        "{:02}{:02}{:02}",
        start.hour(),
        start.minute(),
        start.second()
    );
    let ceiling = PERIOD_MS / 1000;
    let length = (end_ms.saturating_sub(start_ms) / 1000).clamp(1, ceiling);
    let parent = parent_for_day(&day);
    // A taken name is resolved by ending the period a second earlier, never later,
    // so the length stays within the period.
    for length in (1..=length).rev().take(60) {
        let target = parent.join(format!("{stem}_{length}"));
        if target.exists() {
            continue;
        }
        // The sync service removes empty stream folders, so the folder can vanish
        // between creating it and the rename; create it again and retry.
        let mut attempts = 0;
        loop {
            fs::create_dir_all(&parent)?;
            match fs::rename(directory, &target) {
                Err(error) if error.kind() == io::ErrorKind::NotFound && attempts < 3 => {
                    attempts += 1;
                }
                result => {
                    result?;
                    break;
                }
            }
        }
        return Ok(parent);
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no free segment name for a browser period",
    ))
}

/// Complete receipt lines and their original byte boundary. A torn last
/// write is distinguishable from an unreadable or malformed committed line.
struct Proof {
    lines: Vec<ReceiptLine>,
    offset: u64,
    torn: bool,
}

impl Proof {
    fn read(directory: &Path) -> io::Result<Self> {
        let path = directory.join(RECEIPTS_FILE);
        if !fs::symlink_metadata(&path)?.is_file() {
            return Err(io::Error::other("invalid browser receipt file"));
        }
        let bytes = fs::read(path)?;
        let mut offset = 0;
        let mut lines = Vec::new();
        let mut end = 0;
        for line in bytes.split_inclusive(|b| *b == b'\n') {
            if line.last() != Some(&b'\n') {
                break;
            }
            let receipt: ReceiptLine = serde_json::from_slice(line)?;
            if receipt.end <= end || receipt.inst.is_empty() || receipt.batch_id.is_empty() {
                return Err(io::Error::other("invalid browser receipt"));
            }
            end = receipt.end;
            lines.push(receipt);
            offset += line.len();
        }
        if lines.is_empty() {
            return Err(io::Error::other("missing browser receipts"));
        }
        Ok(Self {
            lines,
            offset: offset as u64,
            torn: offset != bytes.len(),
        })
    }

    fn end(&self) -> u64 {
        self.lines.last().expect("nonempty receipt proof").end
    }

    fn check_payload(&self, directory: &Path, allow_tail: bool) -> io::Result<u64> {
        let path = directory.join(super::PAGES_FILENAME);
        let meta = fs::symlink_metadata(&path)?;
        if !meta.is_file()
            || meta.len() < self.end()
            || (!allow_tail && (meta.len() != self.end() || self.torn))
        {
            return Err(io::Error::other("browser payload and receipts disagree"));
        }
        Ok(meta.len())
    }

    // A plausible offset inside a record is not a commit boundary. Bytes past
    // the last receipt were never acknowledged (the payload, then the receipt,
    // are synced before the reply), so `recover_open` drops them.
    fn check_recovery(&self, directory: &Path, open: bool) -> io::Result<()> {
        let length = self.check_payload(directory, open)?;
        if length > FILE_MAX as u64 {
            return Err(io::Error::other("oversized browser payload"));
        }
        let pages = fs::read(directory.join(super::PAGES_FILENAME))?;
        if pages.len() as u64 != length
            || self
                .lines
                .iter()
                .any(|r| pages[r.end as usize - 1] != b'\n')
        {
            return Err(io::Error::other("unproven browser record boundary"));
        }
        Ok(())
    }

    fn trim_tail(&self, directory: &Path) -> io::Result<()> {
        let len = self.check_payload(directory, true)?;
        if len > self.end() {
            let file = OpenOptions::new()
                .write(true)
                .open(directory.join(super::PAGES_FILENAME))?;
            file.set_len(self.end())?;
            file.sync_data()?;
        }
        if self.torn {
            let file = OpenOptions::new()
                .write(true)
                .open(directory.join(RECEIPTS_FILE))?;
            file.set_len(self.offset)?;
            file.sync_data()?;
        }
        Ok(())
    }
}

fn snapshot_contexts(pages: &Path) -> HashSet<(String, String)> {
    let Ok(file) = File::open(pages) else {
        return HashSet::new();
    };
    BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_str::<Value>(&line).ok())
        .filter(|record| record.get("t").and_then(Value::as_str) == Some("segment_start"))
        .filter_map(|record| {
            Some((
                record.get("inst")?.as_str()?.to_owned(),
                record.get("ctx")?.as_str()?.to_owned(),
            ))
        })
        .collect()
}

fn read_period(directory: &Path) -> Option<PeriodRecord> {
    serde_json::from_slice(&fs::read(directory.join(PERIOD_FILE)).ok()?).ok()
}

fn browser_segments(captures: &Path) -> Vec<PathBuf> {
    sorted_dirs(captures)
        .into_iter()
        .flat_map(|day| sorted_dirs(&day.join(super::STREAM_DIR)))
        .filter(|p| is_segment(p))
        .collect()
}

fn is_segment(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    !name.ends_with(".incomplete") && !name.ends_with(".failed")
}

fn sorted_dirs(root: &Path) -> Vec<PathBuf> {
    read_dirs(root).unwrap_or_default()
}

fn read_dirs(root: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            paths.push(entry.path());
        }
    }
    paths.sort();
    Ok(paths)
}

// Metadata is durable before the first page is written, and nothing in a
// period is acknowledged until its first receipt line is whole, so until then
// its payload is as good as empty. `open` still refuses an accepted identity
// that has no payload, before any removal.
fn remove_empty_setup(directory: &Path) -> io::Result<()> {
    // Sync even already absent names on a retry after a failed directory sync.
    // A crash before the last unlink must still leave an identifiable setup.
    for name in [super::PAGES_FILENAME, RECEIPTS_FILE, PERIOD_FILE] {
        match fs::remove_file(directory.join(name)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => sync_dir(directory)?,
        }
    }
    fs::remove_dir(directory)?;
    sync_dir(directory.parent().unwrap())
}

struct ValidatedDirectory {
    directory: PathBuf,
    period_id: Option<String>,
    identities: Vec<Identity>,
    retry: bool,
}

fn empty_setup(directory: &Path) -> io::Result<bool> {
    let receipted = match fs::read(directory.join(RECEIPTS_FILE)) {
        Ok(bytes) => bytes.contains(&b'\n'),
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            return Ok(false);
        }
        let name = entry.file_name();
        if name != PERIOD_FILE && name != super::PAGES_FILENAME && name != RECEIPTS_FILE {
            return Ok(false);
        }
        if receipted && name != PERIOD_FILE && entry.metadata()?.len() != 0 {
            return Ok(false);
        }
    }
    Ok(read_period(directory)
        .is_some_and(|record| directory.file_name() == Some(record.period_id.as_ref())))
}

fn file_len(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |meta| meta.len())
}

fn modified_ms(path: &Path) -> Option<u64> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    let since = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

fn now_ms(now: &Timestamp) -> u64 {
    u64::try_from(local_time::unix_millis(*now)).unwrap_or(0)
}

fn reject(reason: &'static str) -> Outcome {
    Outcome::Rejected { reason }
}

fn random_id() -> io::Result<String> {
    let mut bytes = [0_u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn create_private_dir(path: &Path) -> io::Result<()> {
    match fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(path)
    {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => Ok(()),
        Err(error) => Err(error),
    }
}

/// Write `bytes` at `offset`, drop anything after them, and make it durable.
/// Returns `true` if the file's prior length differed from `offset` (e.g., an
/// unreceipted tail from a previous failed write was overwritten or truncated).
fn write_at(path: &Path, offset: u64, bytes: &[u8]) -> io::Result<bool> {
    use std::os::unix::fs::FileExt;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path)?;
    let had_tail = file.metadata()?.len() != offset;
    file.write_all_at(bytes, offset)?;
    file.set_len(offset + bytes.len() as u64)?;
    file.sync_data()?;
    Ok(had_tail)
}

fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("path has no parent"))?;
    let temporary = directory.join(format!(
        ".{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    {
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(contents)?;
        file.sync_all()?;
    }
    fs::rename(&temporary, path)?;
    sync_dir(directory)
}

fn sync_dir(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(test)]
struct EvidenceWriteFault(crate::private_file::DurableWriteStage);

#[cfg(test)]
impl crate::private_file::DurableWriteFault for EvidenceWriteFault {
    fn before(&self, stage: crate::private_file::DurableWriteStage) -> io::Result<()> {
        if stage == self.0 {
            Err(io::Error::other("injected evidence write fault"))
        } else {
            Ok(())
        }
    }
}

fn remove_dir_all_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn check_period_files(directory: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(directory)?.is_dir() {
        return Err(io::Error::other("invalid browser directory"));
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        if !entry.file_type()?.is_file()
            || (name != super::PAGES_FILENAME
                && !name.to_str().is_some_and(crate::sync::is_bookkeeping_file))
        {
            return Err(io::Error::other("unexpected file in a browser period"));
        }
    }
    Ok(())
}

fn remove_tombstoned_directory(directory: &Path) -> io::Result<()> {
    check_period_files(directory)?;
    let receipts = directory.join(RECEIPTS_FILE);
    match fs::remove_file(directory.join(super::PAGES_FILENAME)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    sync_dir(directory)?;
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if path == receipts {
            continue;
        }
        if !entry
            .file_name()
            .to_str()
            .is_some_and(crate::sync::is_bookkeeping_file)
        {
            return Err(io::Error::other("browser files changed during removal"));
        }
        fs::remove_file(path)?;
    }
    sync_dir(directory)?;
    match fs::remove_file(receipts) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    fs::remove_dir(directory)?;
    sync_dir(directory.parent().expect("period has a parent"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(hour: i8, minute: i8, second: i8) -> Timestamp {
        local_time::wall_for_test(2026, 10, 2, hour, minute, second)
    }

    fn layout(temp: &tempfile::TempDir) -> Layout {
        Layout::new(temp.path())
    }

    fn batch(_custody: &Custody, id: u8, records: Value, now: Timestamp) -> Value {
        json!({
            "type": "batch",
            "destination_generation": "g1",
            "inst": "inst-a",
            "batch_id": format!("{id:032x}"),
            "queued_at_ms": now_ms(&now) - 1000,
            "records": records,
        })
    }

    fn snapshot(ctx: &str, text: &str) -> Value {
        json!([{"t": "segment_start", "ts": 1, "ctx": ctx, "inst": "inst-a", "site": "example.org",
                "blocks": [{"id": "b1", "text": text}]}])
    }

    fn delta(ctx: &str, text: &str) -> Value {
        json!([{"t": "delta", "ts": 2, "ctx": ctx, "inst": "inst-a", "op": "add",
                "block": {"id": "b2", "text": text}}])
    }

    fn accepted(outcome: (Outcome, Option<String>)) -> String {
        match outcome.0 {
            Outcome::Accepted { period_id } => period_id,
            other => panic!("expected accepted, got {other:?}"),
        }
    }

    fn segment_files(captures: &Path) -> Vec<PathBuf> {
        browser_segments(captures)
            .into_iter()
            .map(|segment| segment.join(crate::browser::PAGES_FILENAME))
            .collect()
    }

    #[test]
    fn failed_first_append_can_be_discarded_or_recovered_mid_cleanup() {
        for removed in 0..=4 {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let now = at(10, 1, 0);
            let later = at(10, 6, 0);
            let mut store = Custody::open(layout.clone(), now).unwrap();
            let old = batch(&store, 1, snapshot("old", "kept"), now);
            accepted(store.accept(&old, now));
            store.tick(later);
            let failed = batch(&store, 2, snapshot("new", "retry"), later);
            store.fail_receipt_sync = true;
            assert!(matches!(
                store.accept(&failed, later).0,
                Outcome::Rejected { .. }
            ));
            let dir = layout.open().join(store.period_id().unwrap());
            if removed > 0 {
                fs::write(dir.join(RECEIPTS_FILE), b"").unwrap();
                for name in [crate::browser::PAGES_FILENAME, RECEIPTS_FILE, PERIOD_FILE]
                    .iter()
                    .take(removed)
                {
                    fs::remove_file(dir.join(name)).unwrap();
                }
                if removed == 4 {
                    fs::remove_dir(dir).unwrap();
                    store.repair_append().unwrap();
                }
                drop(store);
                store = Custody::open(layout.clone(), later).unwrap();
            }
            assert_eq!(browser_segments(&layout.captures).len(), 1);
            store.discard_pending().unwrap();
            assert!(layout.periods().unwrap().is_empty());
            drop(store);
            Custody::open(layout, later).unwrap();
        }
    }

    #[test]
    fn failed_receipt_sync_cannot_duplicate_a_retry_across_periods() {
        for earlier in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let now = at(10, 1, 0);
            let later = at(10, 6, 0);
            let mut store = Custody::open(layout.clone(), now).unwrap();
            let old = batch(&store, 1, snapshot("old", "kept"), now);
            if earlier {
                accepted(store.accept(&old, now));
            }
            let retry = batch(&store, 2, snapshot("new", "retry"), now);
            store.fail_receipt_sync = true;
            assert!(matches!(
                store.accept(&retry, now).0,
                Outcome::Rejected { .. }
            ));
            let dir = layout.open().join(store.period_id().unwrap());
            assert_eq!(
                Proof::read(&dir).unwrap().lines.len(),
                if earlier { 2 } else { 1 }
            );
            store.fail_receipt_sync = false;
            let blocker = dir.join("unexpected");
            fs::write(&blocker, b"").unwrap();
            assert!(store.tick(later).is_none());
            assert!(matches!(
                store.accept(&retry, later).0,
                Outcome::Rejected { .. }
            ));
            assert_eq!(store.facts(Some("g1"), false).failure, Some("queue_full"));
            if earlier {
                assert!(matches!(
                    store.accept(&old, later).0,
                    Outcome::Duplicate { .. }
                ));
            }
            fs::remove_file(blocker).unwrap();
            assert!(store.tick(later).is_some());
            assert!(!store.facts(Some("g1"), false).full);
            accepted(store.accept(&retry, later));
            drop(store);
            let mut store = Custody::open(layout.clone(), at(10, 11, 0)).unwrap();
            assert!(matches!(
                store.accept(&retry, later).0,
                Outcome::Duplicate { .. }
            ));
            if earlier {
                assert!(matches!(
                    store.accept(&old, later).0,
                    Outcome::Duplicate { .. }
                ));
            }
            let segments = browser_segments(&layout.captures);
            assert_eq!(segments.len(), if earlier { 2 } else { 1 });
            for segment in segments {
                assert!(store.reserve_upload(&segment));
                store.release_upload(&segment);
                store.remove_confirmed_segment(&segment).unwrap();
            }
            drop(store);
            Custody::open(layout, at(10, 12, 0)).unwrap();
        }
    }

    #[test]
    fn unpaired_custody_reports_not_paired_and_accepts_valid_batches() {
        let temp = tempfile::tempdir().unwrap();
        let mut custody = Custody::open(layout(&temp), at(10, 1, 0)).unwrap();
        let now = at(10, 1, 0);
        let facts = custody.facts(None, false);
        assert_eq!((facts.capture, facts.delivery), ("not_paired", "unknown"));
        assert_eq!(facts.generation, None);
        let batch = batch(&custody, 1, snapshot("c1", "kept"), now);
        assert_eq!(
            custody.accept(&batch, now).0,
            Outcome::Accepted {
                period_id: custody.period_id().unwrap().to_owned()
            }
        );
        assert!(custody.tick(at(10, 6, 0)).is_some());
    }

    #[test]
    fn a_batch_is_kept_once_and_a_replay_is_a_duplicate() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let first = batch(&custody, 1, snapshot("c1", "hello"), now);
        let period = accepted(custody.accept(&first, now));
        assert_eq!(
            custody.accept(&first, now).0,
            Outcome::Duplicate {
                period_id: period.clone()
            }
        );
        let facts = custody.facts(Some("g1"), false);
        assert_eq!(
            (facts.capture, facts.delivery),
            ("permitted", "kept_locally")
        );
        // A reopen (an app restart) still knows the receipt.
        drop(custody);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        assert_eq!(custody.period_id(), Some(period.as_str()));
        assert_eq!(
            custody.accept(&first, now).0,
            Outcome::Duplicate { period_id: period }
        );
    }

    #[test]
    fn old_1_1_shaped_batches_are_accepted_and_pending_identity_survives_receipt_pruning() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let mut old_shape = batch(&custody, 9, snapshot("old-context", "held"), now);
        old_shape["destination_generation"] = json!("generation-from-journal-a");
        old_shape["queued_at_ms"] = json!(now_ms(&now).saturating_sub(60 * 60 * 1000));
        let period = accepted(custody.accept(&old_shape, now));
        custody.tick(at(10, 5, 0));
        let later = at(12, 2, 0);
        custody.tick(later);
        let mut replay = old_shape;
        replay["destination_generation"] = json!("generation-from-journal-b");
        assert_eq!(
            custody.accept(&replay, later).0,
            Outcome::Duplicate { period_id: period }
        );
    }

    #[test]
    fn with_bound_keeps_known_ids_duplicate_before_refusing_new_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let known = batch(&custody, 1, snapshot("c1", "known"), now);
        let period = accepted(custody.accept(&known, now));
        let held = custody.facts(Some("live-generation"), false).held_bytes;
        custody = custody.with_bound(held);
        let mut replay = known;
        replay["destination_generation"] = json!("old-generation");
        assert_eq!(
            custody.accept(&replay, now).0,
            Outcome::Duplicate { period_id: period }
        );
        assert_eq!(
            custody
                .accept(&batch(&custody, 2, snapshot("c2", "new"), now), now)
                .0,
            reject("queue_full")
        );
    }

    #[test]
    fn discard_tombstone_survives_restart_and_late_replay() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let batch = batch(&custody, 5, snapshot("c1", "discarded"), now);
        let period = accepted(custody.accept(&batch, now));
        let open_dir = custody.layout.open().join(&period);
        custody.discard_pending().unwrap();
        assert!(!open_dir.exists());
        drop(custody);

        let late_ms =
            now.as_millisecond() + i64::try_from(3 * ACCEPTED_RETENTION_MS_MIN + 1).unwrap();
        let late = Timestamp::from_millisecond(late_ms).unwrap();
        let mut custody = Custody::open(layout(&temp), late).unwrap();
        let mut replay = batch;
        replay["destination_generation"] = json!("different-live-generation");
        replay["queued_at_ms"] = json!(now_ms(&now));
        assert!(matches!(
            custody.accept(&replay, late).0,
            Outcome::Duplicate { .. }
        ));
        assert!(
            custody
                .evidence
                .values()
                .any(|entry| entry.state == State::Removed)
        );
    }

    #[test]
    fn recovery_finishes_tombstoned_unlink_without_dropping_other_periods() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let removed_batch = batch(&custody, 1, snapshot("c1", "removed"), now);
        accepted(custody.accept(&removed_batch, now));
        custody.tick(at(10, 5, 0));

        let pending_batch = batch(&custody, 2, snapshot("c2", "pending"), at(10, 6, 0));
        let pending_period = accepted(custody.accept(&pending_batch, at(10, 6, 0)));
        let pending_dir = custody.layout.open().join(&pending_period);
        let segment = custody.layout.captures.join("20261002/_browser/100100_240");
        custody.tombstone_directory(&segment).unwrap();
        fs::remove_file(segment.join(crate::browser::PAGES_FILENAME)).unwrap();
        drop(custody);

        let mut recovered = Custody::open(layout(&temp), at(10, 7, 0)).unwrap();
        assert!(!segment.exists());
        assert!(pending_dir.join(crate::browser::PAGES_FILENAME).is_file());

        let mut replay = removed_batch;
        replay["destination_generation"] = json!("different-generation");
        assert!(matches!(
            recovered.accept(&replay, at(10, 7, 0)).0,
            Outcome::Duplicate { .. }
        ));
    }

    #[test]
    fn discard_skips_reserved_browser_segments_and_clears_open_contexts() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let pending = batch(&custody, 1, snapshot("c1", "open"), now);
        let open_id = accepted(custody.accept(&pending, now));
        assert!(custody.tick(at(10, 5, 0)).is_some());
        let segment = temp.path().join("captures/20261002/_browser/100100_240");
        assert!(custody.reserve_upload(&segment));
        custody.discard_pending().unwrap();
        assert!(segment.join(crate::browser::PAGES_FILENAME).is_file());
        assert!(custody.period.as_ref().unwrap().contexts.is_empty());
        custody.release_upload(&segment);
        custody.discard_pending().unwrap();
        assert!(!segment.exists());
        let next = at(10, 6, 0);
        assert_eq!(
            custody
                .accept(
                    &batch(&custody, 2, delta("c1", "needs snapshot"), next),
                    next
                )
                .0,
            reject("snapshot_required")
        );
        assert!(!custody.layout.open().join(open_id).exists());
    }

    #[test]
    fn failed_open_discard_cannot_mix_removed_bytes_with_new_intake() {
        let temp = tempfile::tempdir().unwrap();
        let now = Timestamp::now();
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let first = batch(&custody, 201, snapshot("c1", "removed-before-unlink"), now);
        let period = accepted(custody.accept(&first, now));
        custody.discard_remove_fault = Some(custody.layout.open().join(period));
        assert!(custody.discard_pending().is_err());
        let next = batch(&custody, 202, snapshot("c1", "fresh-after-discard"), now);
        let _ = custody.accept(&next, now);
        custody.tick(now + jiff::SignedDuration::from_mins(6));
        for pages in segment_files(&custody.layout.captures) {
            let text = fs::read_to_string(pages).unwrap();
            assert!(!text.contains("removed-before-unlink"));
        }
        custody.discard_remove_fault = None;
        custody.discard_pending().unwrap();
        let fresh = batch(&custody, 203, snapshot("c1", "fresh-after-retry"), now);
        accepted(custody.accept(&fresh, now));
        custody.tick(now + jiff::SignedDuration::from_mins(12));
        let text = segment_files(&custody.layout.captures)
            .into_iter()
            .map(|pages| fs::read_to_string(pages).unwrap())
            .collect::<String>();
        assert!(text.contains("fresh-after-retry"));
        assert!(!text.contains("removed-before-unlink"));
    }

    #[test]
    fn partial_unlink_cannot_reopen_a_removed_period_for_intake() {
        let temp = tempfile::tempdir().unwrap();
        let now = Timestamp::now();
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let first = batch(
            &custody,
            207,
            snapshot("c1", "removed-before-partial-unlink"),
            now,
        );
        let period = accepted(custody.accept(&first, now));
        let directory = custody.layout.open().join(period);
        custody.discard_remove_fault = Some(directory.clone());
        assert!(custody.discard_pending().is_err());
        fs::remove_file(directory.join(super::super::PAGES_FILENAME)).unwrap();
        let fresh = batch(&custody, 208, snapshot("c1", "new-payload"), now);
        assert_eq!(custody.accept(&fresh, now).0, reject("queue_full"));
        custody.discard_remove_fault = None;
        custody.discard_pending().unwrap();
        accepted(custody.accept(&fresh, now));
    }

    #[test]
    fn failed_finalized_discard_prevents_upload_reservation() {
        let temp = tempfile::tempdir().unwrap();
        let now = Timestamp::now();
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let first = batch(&custody, 204, snapshot("c1", "removed-finalized"), now);
        accepted(custody.accept(&first, now));
        custody.tick(now + jiff::SignedDuration::from_mins(6));
        let segment = segment_files(&custody.layout.captures)[0]
            .parent()
            .unwrap()
            .to_path_buf();
        custody.discard_remove_fault = Some(segment.clone());
        assert!(custody.discard_pending().is_err());
        assert!(segment.is_dir());
        assert!(!custody.reserve_upload(&segment));
    }

    #[test]
    fn failed_removal_directory_sync_prevents_old_bytes_from_rotation() {
        let temp = tempfile::tempdir().unwrap();
        let now = Timestamp::now();
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let first = batch(
            &custody,
            205,
            snapshot("c1", "removed-before-dir-sync"),
            now,
        );
        accepted(custody.accept(&first, now));
        custody.evidence_fault = Some(crate::private_file::DurableWriteStage::DirSync);
        assert!(custody.discard_pending().is_err());
        assert!(custody.discard_pending().is_err());
        let next = batch(&custody, 206, snapshot("c1", "fresh-after-dir-sync"), now);
        assert_eq!(custody.accept(&next, now).0, reject("queue_full"));
        custody.tick(now + jiff::SignedDuration::from_mins(6));
        assert!(segment_files(&custody.layout.captures).is_empty());
        custody.evidence_fault = None;
        custody.discard_pending().unwrap();
        assert_eq!(held_bytes(&custody.layout), 0);
    }

    #[test]
    fn partial_discard_keeps_failed_segment_and_a_retry_finishes_it() {
        let temp = tempfile::tempdir().unwrap();
        let mut custody = Custody::open(layout(&temp), at(10, 1, 0)).unwrap();
        let first = batch(&custody, 1, snapshot("c1", "first"), at(10, 1, 0));
        accepted(custody.accept(&first, at(10, 1, 0)));
        custody.tick(at(10, 5, 0));
        let second = batch(&custody, 2, snapshot("c2", "second"), at(10, 6, 0));
        accepted(custody.accept(&second, at(10, 6, 0)));
        custody.tick(at(10, 10, 0));

        let segments = segment_files(&temp.path().join("captures"));
        assert_eq!(segments.len(), 2);
        let failed = segments[1].parent().unwrap().to_path_buf();
        custody.discard_remove_fault = Some(failed.clone());
        assert!(custody.discard_pending().is_err());
        assert!(!segments[0].exists());
        assert!(failed.exists());

        custody.discard_remove_fault = None;
        custody.discard_pending().unwrap();
        assert!(!failed.exists());
        drop(custody);

        let mut recovered = Custody::open(layout(&temp), at(10, 11, 0)).unwrap();
        assert!(matches!(
            recovered.accept(&second, at(10, 11, 0)).0,
            Outcome::Duplicate { .. }
        ));
    }

    #[test]
    fn removal_commit_faults_never_leave_payload_gone_without_identity_evidence() {
        for stage in [
            crate::private_file::DurableWriteStage::Create,
            crate::private_file::DurableWriteStage::Write,
            crate::private_file::DurableWriteStage::Fsync,
            crate::private_file::DurableWriteStage::Rename,
            crate::private_file::DurableWriteStage::DirSync,
        ] {
            let temp = tempfile::tempdir().unwrap();
            let now = at(10, 1, 0);
            let mut custody = Custody::open(layout(&temp), now).unwrap();
            let batch = batch(&custody, 7, snapshot("c1", "durable"), now);
            let period = accepted(custody.accept(&batch, now));
            let pages = custody
                .layout
                .open()
                .join(&period)
                .join(crate::browser::PAGES_FILENAME);
            let expected_payload = fs::read(&pages).unwrap();
            custody.evidence_fault = Some(stage);
            assert!(custody.discard_pending().is_err(), "{stage:?}");
            assert!(
                pages.exists(),
                "{stage:?}: payload removed before durable tombstone"
            );
            drop(custody);

            let mut recovered = Custody::open(layout(&temp), at(12, 2, 0)).unwrap();

            let still_held = sorted_dirs(&recovered.layout.open())
                .into_iter()
                .chain(browser_segments(&recovered.layout.captures))
                .any(|directory| {
                    fs::read(directory.join(crate::browser::PAGES_FILENAME))
                        .is_ok_and(|payload| payload == expected_payload)
                });
            if !still_held {
                assert!(
                    recovered
                        .evidence
                        .get(&("inst-a".into(), format!("{:032x}", 7)))
                        .is_some_and(|entry| entry.state == State::Removed),
                    "{stage:?}: payload gone without tombstone"
                );
            }
            let mut replay = batch;
            replay["destination_generation"] = json!("replacement-generation");
            assert!(
                matches!(
                    recovered.accept(&replay, at(12, 2, 0)).0,
                    Outcome::Duplicate { .. }
                ),
                "{stage:?}"
            );
        }
    }

    #[test]
    fn a_delta_needs_a_snapshot_of_its_context_in_the_same_period() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let orphan = batch(&custody, 1, delta("c1", "x"), now);
        assert_eq!(custody.accept(&orphan, now).0, reject("snapshot_required"));
        // Nothing was recorded, so the same batch id can come back as a snapshot.
        accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "x"), now), now));
        accepted(custody.accept(&batch(&custody, 2, delta("c1", "y"), now), now));
        // A new period needs a new snapshot.
        let later = at(10, 6, 0);
        assert!(custody.tick(later).is_some());
        assert_eq!(
            custody
                .accept(&batch(&custody, 3, delta("c1", "z"), later), later)
                .0,
            reject("snapshot_required")
        );
    }

    #[test]
    fn a_finished_period_becomes_one_browser_segment_named_by_its_start() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 2, 30);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "alpha"), now), now));
        accepted(custody.accept(&batch(&custody, 2, delta("c1", "beta"), now), now));
        assert!(custody.tick(at(10, 4, 59)).is_none());
        let next = custody.tick(at(10, 5, 0)).unwrap();
        assert_eq!(custody.period_id(), Some(next.as_str()));
        let segment = temp.path().join("captures/20261002/_browser/100230_150");
        let pages = fs::read_to_string(segment.join(crate::browser::PAGES_FILENAME)).unwrap();
        assert_eq!(pages.lines().count(), 2);
        assert!(pages.contains("alpha") && pages.contains("beta"));
        // An empty period leaves nothing behind.
        assert!(custody.tick(at(10, 10, 0)).is_some());
        assert_eq!(segment_files(&temp.path().join("captures")).len(), 1);
        assert!(sorted_dirs(&temp.path().join("browser/open")).is_empty());
    }

    #[test]
    fn pairing_independent_open_and_finalized_pages_survive_reopen() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let finished = batch(&custody, 1, snapshot("c1", "for-finished"), now);
        let finished_period = accepted(custody.accept(&finished, now));
        custody.tick(at(10, 5, 0));
        let later = at(10, 6, 0);
        let open = batch(&custody, 2, snapshot("c2", "for-open"), later);
        let open_period = accepted(custody.accept(&open, later));
        drop(custody);

        let mut custody = Custody::open(layout(&temp), at(10, 7, 0)).unwrap();
        assert_eq!(segment_files(&temp.path().join("captures")).len(), 1);
        assert!(custody.facts(None, false).held_bytes > 0);
        let mut replay = finished.clone();
        replay["destination_generation"] = json!("generation-for-journal-b");
        assert_eq!(
            custody.accept(&replay, at(10, 7, 0)).0,
            Outcome::Duplicate {
                period_id: finished_period
            }
        );
        let mut replay = open.clone();
        replay["destination_generation"] = json!("generation-for-journal-b");
        assert_eq!(
            custody.accept(&replay, at(10, 7, 0)).0,
            Outcome::Duplicate {
                period_id: open_period
            }
        );
    }

    #[test]
    fn leftover_retired_pages_are_deleted_without_importing_them() {
        let temp = tempfile::tempdir().unwrap();
        let legacy = temp.path().join("browser/retired/old/20260101/100000_300");
        create_private_dir(&legacy).unwrap();
        fs::write(legacy.join(crate::browser::PAGES_FILENAME), "old pages").unwrap();
        let custody = Custody::open(layout(&temp), at(10, 1, 0)).unwrap();
        assert!(segment_files(&temp.path().join("captures")).is_empty());
        assert!(custody.evidence.is_empty());
        assert!(!temp.path().join("browser/retired").exists());
    }

    #[test]
    fn stale_generation_and_old_batches_are_accepted_but_future_skew_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let mut stale = batch(&custody, 1, snapshot("c1", "x"), now);
        stale["destination_generation"] = json!("someone-else");
        accepted(custody.accept(&stale, now));
        let mut old = batch(&custody, 2, snapshot("c2", "old"), now);
        old["queued_at_ms"] = json!(now_ms(&now).saturating_sub(60 * 60 * 1000));
        accepted(custody.accept(&old, now));
        let mut future = batch(&custody, 3, snapshot("c1", "x"), now);
        future["queued_at_ms"] = json!(now_ms(&now) + FUTURE_SKEW_MS_MAX + 1);
        assert_eq!(custody.accept(&future, now).0, reject("age_policy"));
    }

    #[test]
    fn malformed_and_file_oversize_batches_are_refused_with_current_reasons() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let mut malformed = batch(&custody, 1, snapshot("c1", "ok"), now);
        malformed["records"] = json!([]);
        assert_eq!(custody.accept(&malformed, now).0, reject("malformed"));

        let large = "x".repeat(FILE_MAX + 1);
        let oversized = batch(
            &custody,
            2,
            json!([{"t":"segment_start", "ts":1, "ctx":"c1", "inst":"inst-a",
                    "blocks":[{"id":"b1", "text":large}]}]),
            now,
        );
        assert_eq!(custody.accept(&oversized, now).0, reject("oversize"));
    }

    #[test]
    fn a_full_queue_refuses_new_intake_by_name() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "first"), now), now));
        let stored = custody.storage_bytes();
        custody = custody.with_bound(stored + 50);
        assert_eq!(
            custody
                .accept(
                    &batch(&custody, 2, snapshot("c2", &"y".repeat(200)), now),
                    now
                )
                .0,
            reject("queue_full")
        );
        assert_eq!(custody.facts(Some("g1"), false).capture, "permitted");
        custody = custody.with_bound(stored);
        let facts = custody.facts(Some("g1"), false);
        assert!(facts.full);
        assert_eq!(
            (facts.capture, facts.delivery, facts.failure),
            ("intake_off", "kept_locally", Some("queue_full"))
        );
        assert_eq!(custody.facts(Some("g1"), true).capture, "paused");
    }

    #[test]
    fn replay_evidence_uses_storage_bound_without_reporting_pending_pages() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let first = batch(&custody, 1, snapshot("c1", "first"), now);
        accepted(custody.accept(&first, now));
        custody.discard_pending().unwrap();
        let evidence_bytes = file_len(&custody.layout.evidence());
        assert!(evidence_bytes > 0);
        custody = custody.with_bound(evidence_bytes);
        let facts = custody.facts(Some("g1"), false);
        assert_eq!(facts.held_bytes, 0);
        assert!(facts.full);
        assert_eq!(
            (facts.capture, facts.delivery, facts.failure),
            ("intake_off", "idle", Some("queue_full"))
        );
        assert!(matches!(
            custody.accept(&first, now).0,
            Outcome::Duplicate { .. }
        ));
        let next = batch(&custody, 2, snapshot("c2", "next"), now);
        assert_eq!(custody.accept(&next, now).0, reject("queue_full"));
    }

    #[test]
    fn bytes_no_receipt_covers_are_dropped_on_reopen() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let period =
            accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "kept"), now), now));
        drop(custody);
        let pages = temp
            .path()
            .join("browser/open")
            .join(&period)
            .join(crate::browser::PAGES_FILENAME);
        let committed = fs::read(&pages).unwrap();
        OpenOptions::new()
            .append(true)
            .open(&pages)
            .unwrap()
            .write_all(b"{\"t\":\"segme")
            .unwrap();
        let custody = Custody::open(layout(&temp), now).unwrap();
        assert_eq!(fs::read(&pages).unwrap(), committed);
        assert_eq!(
            custody.facts(Some("g1"), false).held_bytes,
            held_bytes(&layout(&temp))
        );
        assert!(custody.facts(Some("g1"), false).held_bytes >= committed.len() as u64);
    }

    #[test]
    fn a_complete_record_without_a_receipt_is_dropped_on_reopen() {
        // What a kill between the payload write and the receipt write leaves.
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let period =
            accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "kept"), now), now));
        drop(custody);
        let pages = temp
            .path()
            .join("browser/open")
            .join(&period)
            .join(crate::browser::PAGES_FILENAME);
        let committed = fs::read(&pages).unwrap();
        OpenOptions::new()
            .append(true)
            .open(&pages)
            .unwrap()
            .write_all(b"{\"t\":\"segment\"}\n")
            .unwrap();
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        assert_eq!(fs::read(&pages).unwrap(), committed);
        accepted(custody.accept(&batch(&custody, 2, snapshot("c1", "after"), now), now));
    }

    #[test]
    fn a_first_write_without_its_receipt_does_not_stop_the_store() {
        for receipts in [None, Some(&b""[..]), Some(&b"{\"inst"[..])] {
            let temp = tempfile::tempdir().unwrap();
            let now = at(10, 1, 0);
            let mut custody = Custody::open(layout(&temp), now).unwrap();
            let period =
                accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "first"), now), now));
            drop(custody);
            let directory = temp.path().join("browser/open").join(&period);
            // Before the receipt is whole, nothing has been accepted either.
            fs::remove_file(layout(&temp).evidence()).unwrap();
            fs::remove_file(directory.join(RECEIPTS_FILE)).unwrap();
            if let Some(partial) = receipts {
                fs::write(directory.join(RECEIPTS_FILE), partial).unwrap();
            }
            let mut custody = Custody::open(layout(&temp), now).unwrap();
            assert!(!directory.exists());
            accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "resent"), now), now));
        }
    }

    #[test]
    fn an_accepted_batch_that_lost_its_receipt_is_still_refused_and_kept() {
        for partial in [None, Some(&b"{\"inst"[..])] {
            let temp = tempfile::tempdir().unwrap();
            let now = at(10, 1, 0);
            let mut custody = Custody::open(layout(&temp), now).unwrap();
            let period =
                accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "accepted"), now), now));
            drop(custody);
            let directory = temp.path().join("browser/open").join(&period);
            let pages = directory.join(crate::browser::PAGES_FILENAME);
            let held = fs::read(&pages).unwrap();
            fs::remove_file(directory.join(RECEIPTS_FILE)).unwrap();
            if let Some(bytes) = partial {
                fs::write(directory.join(RECEIPTS_FILE), bytes).unwrap();
            }
            assert!(Custody::open(layout(&temp), now).is_err());
            assert_eq!(fs::read(&pages).unwrap(), held);
        }
    }

    #[test]
    fn bytes_left_by_a_failed_write_are_overwritten_and_never_covered() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let period =
            accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "first"), now), now));
        let directory = temp.path().join("browser/open").join(&period);
        // What an interrupted write leaves: a partial record and a partial receipt.
        for (name, junk) in [
            (
                crate::browser::PAGES_FILENAME,
                &b"{\"t\":\"delta\",\"ts\""[..],
            ),
            (RECEIPTS_FILE, &b"{\"inst\":\"inst-a\",\"batch_"[..]),
        ] {
            OpenOptions::new()
                .append(true)
                .open(directory.join(name))
                .unwrap()
                .write_all(junk)
                .unwrap();
        }
        accepted(custody.accept(&batch(&custody, 2, delta("c1", "second"), now), now));
        drop(custody);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let pages = fs::read_to_string(directory.join(crate::browser::PAGES_FILENAME)).unwrap();
        assert_eq!(pages.lines().count(), 2);
        assert!(
            pages
                .lines()
                .all(|line| serde_json::from_str::<Value>(line).is_ok())
        );
        for id in [1, 2] {
            assert!(matches!(
                custody
                    .accept(&batch(&custody, id, snapshot("c1", "replay"), now), now)
                    .0,
                Outcome::Duplicate { .. }
            ));
        }
    }

    #[test]
    fn a_complete_receipt_past_the_payload_holds_the_period() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        let period =
            accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "first"), now), now));
        drop(custody);
        let directory = temp.path().join("browser/open").join(&period);
        let mut line = serde_json::to_vec(&ReceiptLine {
            inst: "inst-a".into(),
            batch_id: format!("{:032x}", 2),
            end: 1_000_000,
            at_ms: now_ms(&now),
        })
        .unwrap();
        line.push(b'\n');
        OpenOptions::new()
            .append(true)
            .open(directory.join(RECEIPTS_FILE))
            .unwrap()
            .write_all(&line)
            .unwrap();
        let pages = directory.join(super::super::PAGES_FILENAME);
        let before = fs::read(&pages).unwrap();
        assert!(Custody::open(layout(&temp), now).is_err());
        assert_eq!(fs::read(pages).unwrap(), before);
    }

    fn segment_names(captures: &Path) -> Vec<String> {
        browser_segments(captures)
            .iter()
            .map(|segment| segment.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    fn assert_lengths_within_ceiling(names: &[String]) {
        for name in names {
            let (_, length) = name.split_once('_').unwrap();
            let length: u64 = length.parse().unwrap();
            assert!((1..=PERIOD_MS / 1000).contains(&length), "{name}");
        }
    }

    #[test]
    fn a_period_finished_late_after_a_suspend_stays_within_its_window() {
        let temp = tempfile::tempdir().unwrap();
        let captures = temp.path().join("captures");
        let opened = at(10, 2, 30);
        let mut custody = Custody::open(layout(&temp), opened).unwrap();
        accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "alpha"), opened), opened));
        // The computer sleeps through the end of the window; the next tick is hours later.
        assert!(custody.tick(at(18, 0, 0)).is_some());
        assert_eq!(segment_names(&captures), ["100230_150"]);

        let opened = at(18, 0, 0);
        accepted(custody.accept(&batch(&custody, 2, snapshot("c2", "beta"), opened), opened));
        assert!(custody.tick(at(23, 59, 0)).is_some());
        let names = segment_names(&captures);
        assert_eq!(names, ["100230_150", "180000_300"]);
        assert_lengths_within_ceiling(&names);
    }

    #[test]
    fn a_taken_segment_name_never_lengthens_a_period() {
        let temp = tempfile::tempdir().unwrap();
        let captures = temp.path().join("captures");
        let opened = at(10, 0, 0);
        let mut custody = Custody::open(layout(&temp), opened).unwrap();
        accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "alpha"), opened), opened));
        fs::create_dir_all(captures.join("20261002/_browser/100000_300")).unwrap();
        assert!(custody.tick(at(18, 0, 0)).is_some());
        let names = segment_names(&captures);
        assert_eq!(names, ["100000_299", "100000_300"]);
        assert_lengths_within_ceiling(&names);
    }

    #[test]
    fn a_period_recovered_after_a_suspend_ends_at_its_last_batch() {
        let temp = tempfile::tempdir().unwrap();
        let captures = temp.path().join("captures");
        let opened = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), opened).unwrap();
        accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "alpha"), opened), opened));
        let last = at(10, 3, 20);
        accepted(custody.accept(&batch(&custody, 2, delta("c1", "beta"), last), last));
        drop(custody);
        // The pages file's time says nothing about when the period ended: here it was
        // touched long after the window closed.
        let open = sorted_dirs(&temp.path().join("browser/open"));
        let late = std::time::UNIX_EPOCH + std::time::Duration::from_millis(now_ms(&at(18, 0, 0)));
        File::options()
            .write(true)
            .open(open[0].join(crate::browser::PAGES_FILENAME))
            .unwrap()
            .set_modified(late)
            .unwrap();
        Custody::open(layout(&temp), at(18, 0, 0)).unwrap();
        let names = segment_names(&captures);
        assert_eq!(names, ["100100_140"]);
        assert_lengths_within_ceiling(&names);
    }

    #[test]
    fn a_period_without_a_known_end_is_bounded_by_its_window() {
        let temp = tempfile::tempdir().unwrap();
        let captures = temp.path().join("captures");
        let opened = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), opened).unwrap();
        accepted(custody.accept(
            &batch(&custody, 1, snapshot("test", "page"), opened),
            opened,
        ));
        let mut period = custody.period.take().unwrap();
        // Recovery falls back to the time it runs when nothing else is known.
        custody.finalize(&mut period, at(18, 0, 0)).unwrap();
        let names = segment_names(&captures);
        assert_eq!(names, ["100100_240"]);
        assert_lengths_within_ceiling(&names);
    }

    #[test]
    fn an_old_open_period_is_finished_on_reopen() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), now).unwrap();
        accepted(custody.accept(&batch(&custody, 1, snapshot("c1", "kept"), now), now));
        drop(custody);
        let custody = Custody::open(layout(&temp), at(12, 0, 0)).unwrap();
        assert_eq!(segment_files(&temp.path().join("captures")).len(), 1);
        assert!(custody.period_id().is_some());
    }

    #[test]
    fn clock_tick_due_matches_bucket_boundary_unfinished_and_missing_period() {
        let temp = tempfile::tempdir().unwrap();
        let opened = at(10, 1, 0);
        let mut custody = Custody::open(layout(&temp), opened).unwrap();

        // Inside the same 5-minute bucket (10:00..10:05): no tick needed and tick() is a no-op.
        assert!(!Custody::clock_tick_due(
            custody.has_unfinished(),
            custody.next_tick_due_ms(),
            at(10, 4, 59).as_millisecond(),
        ));
        assert_eq!(custody.tick(at(10, 4, 59)), None);

        // Exactly at the next 5-minute boundary (10:05:00): tick is due.
        assert!(Custody::clock_tick_due(
            custody.has_unfinished(),
            custody.next_tick_due_ms(),
            at(10, 5, 0).as_millisecond(),
        ));

        // Unfinished period forces 1 Hz retries inside the same bucket.
        custody.push_unfinished_for_test(opened);
        assert!(Custody::clock_tick_due(
            custody.has_unfinished(),
            custody.next_tick_due_ms(),
            at(10, 1, 1).as_millisecond(),
        ));
        custody.unfinished.clear();
        assert!(!Custody::clock_tick_due(
            custody.has_unfinished(),
            custody.next_tick_due_ms(),
            at(10, 1, 1).as_millisecond(),
        ));

        // Missing open period (reachable after a partial discard_pending failure): tick is due.
        custody.period = None;
        assert!(Custody::clock_tick_due(
            custody.has_unfinished(),
            custody.next_tick_due_ms(),
            at(10, 1, 1).as_millisecond(),
        ));
    }

    #[test]
    fn failed_receipt_read_preserves_pages() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut c = Custody::open(layout(&temp), now).unwrap();
        let id = accepted(c.accept(&batch(&c, 1, snapshot("c1", "alpha"), now), now));
        let d = layout(&temp).open().join(id);
        drop(c);
        let r = d.join(RECEIPTS_FILE);
        let p = d.join(super::super::PAGES_FILENAME);
        let before = fs::metadata(&p).unwrap().len();
        assert!(before > 0);
        let hidden = d.join("unreadable");
        fs::rename(&r, &hidden).unwrap();
        fs::create_dir(&r).unwrap();
        assert!(Custody::open(layout(&temp), now).is_err());
        fs::remove_dir(&r).unwrap();
        assert!(Custody::open(layout(&temp), now).is_err());
        assert_eq!(fs::metadata(&p).unwrap().len(), before);
        fs::rename(hidden, r).unwrap();
        assert!(Custody::open(layout(&temp), now).is_ok());
    }

    #[test]
    fn all_accepted_identities_must_survive_before_trimming_or_discard() {
        for tail in [&b""[..], b"{", b"{\n"] {
            let temp = tempfile::tempdir().unwrap();
            let now = at(10, 1, 0);
            let mut c = Custody::open(layout(&temp), now).unwrap();
            let id = accepted(c.accept(&batch(&c, 1, snapshot("c", "one"), now), now));
            let d = c.layout.open().join(id);
            let r = d.join(RECEIPTS_FILE);
            let mut damaged = fs::read(&r).unwrap();
            accepted(c.accept(&batch(&c, 2, delta("c", "two"), now), now));
            let p = d.join(crate::browser::PAGES_FILENAME);
            let before = fs::read(&p).unwrap();
            damaged.extend_from_slice(tail);
            fs::write(&r, &damaged).unwrap();
            assert!(c.discard_pending().is_err());
            c.tick(at(10, 6, 0));
            assert!(d.is_dir());
            drop(c);
            assert!(Custody::open(layout(&temp), now).is_err());
            assert_eq!(fs::read(p).unwrap(), before);
            assert_eq!(fs::read(r).unwrap(), damaged);
        }
    }

    #[test]
    fn restart_appends_after_the_actual_receipt_offset_and_keeps_both_batches() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut c = Custody::open(layout(&temp), now).unwrap();
        let first = batch(&c, 1, snapshot("c", "one"), now);
        let second = batch(&c, 2, delta("c", "two"), now);
        let id = accepted(c.accept(&first, now));
        let d = c.layout.open().join(id);
        let path = d.join(RECEIPTS_FILE);
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, [b"   ".as_slice(), &bytes, b"{\"inst\":"].concat()).unwrap();
        drop(c);
        let mut c = Custody::open(layout(&temp), now).unwrap();
        accepted(c.accept(&second, now));
        drop(c);
        let mut c = Custody::open(layout(&temp), now).unwrap();
        for b in [first, second] {
            assert!(matches!(c.accept(&b, now).0, Outcome::Duplicate { .. }));
        }
        assert_eq!(Proof::read(&d).unwrap().lines.len(), 2);
    }

    #[test]
    fn an_offset_inside_an_accepted_record_cannot_shorten_it() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut c = Custody::open(layout(&temp), now).unwrap();
        let id = accepted(c.accept(&batch(&c, 1, snapshot("c", "original"), now), now));
        let d = c.layout.open().join(id);
        let p = d.join(crate::browser::PAGES_FILENAME);
        let before = fs::read(&p).unwrap();
        let r = d.join(RECEIPTS_FILE);
        let mut receipt = Proof::read(&d).unwrap().lines.remove(0);
        receipt.end = 1;
        let bad = serde_json::to_string(&receipt).unwrap() + "\n";
        fs::write(&r, &bad).unwrap();
        drop(c);
        assert!(Custody::open(layout(&temp), now).is_err());
        assert_eq!(fs::read_to_string(r).unwrap(), bad);
        assert_eq!(fs::read(p).unwrap(), before);
    }

    #[test]
    fn substituted_receipt_cannot_authorize_upload_or_removal() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut c = Custody::open(layout(&temp), now).unwrap();
        let first = batch(&c, 1, snapshot("c", "original"), now);
        accepted(c.accept(&first, now));
        c.tick(at(10, 5, 0));
        let d = browser_segments(&c.layout.captures).remove(0);
        let r = d.join(RECEIPTS_FILE);
        let original = fs::read_to_string(&r).unwrap();
        fs::write(
            &r,
            original.replace(&format!("{:032x}", 1), &format!("{:032x}", 2)),
        )
        .unwrap();
        assert!(!c.reserve_upload(&d));
        assert!(c.discard_pending().is_err());
        assert!(c.remove_confirmed_segment(&d).is_err());
        fs::write(r, original).unwrap();
        assert!(c.reserve_upload(&d));
        c.remove_confirmed_segment(&d).unwrap();
        drop(c);
        let mut c = Custody::open(layout(&temp), now).unwrap();
        assert!(matches!(c.accept(&first, now).0, Outcome::Duplicate { .. }));
    }

    #[test]
    fn a_removed_neighbors_receipt_cannot_erase_an_accepted_page() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut c = Custody::open(layout(&temp), now).unwrap();
        let id = accepted(c.accept(&batch(&c, 1, snapshot("c", "removed"), now), now));
        let receipt = fs::read(c.layout.open().join(id).join(RECEIPTS_FILE)).unwrap();
        c.discard_pending().unwrap();
        let id = accepted(c.accept(&batch(&c, 2, snapshot("c", "pending"), now), now));
        let d = c.layout.open().join(id);
        let r = d.join(RECEIPTS_FILE);
        let good = fs::read(&r).unwrap();
        fs::write(&r, receipt).unwrap();
        assert!(c.discard_pending().is_err());
        drop(c);
        assert!(Custody::open(layout(&temp), now).is_err());
        assert!(d.join(crate::browser::PAGES_FILENAME).exists());
        fs::write(r, good).unwrap();
        assert!(Custody::open(layout(&temp), now).is_ok());
    }

    #[test]
    fn unexpected_contents_prevent_browser_removal() {
        let temp = tempfile::tempdir().unwrap();
        let now = at(10, 1, 0);
        let mut c = Custody::open(layout(&temp), now).unwrap();
        let id = accepted(c.accept(&batch(&c, 1, snapshot("c", "original"), now), now));
        let d = c.layout.open().join(id);
        fs::create_dir(d.join("other")).unwrap();
        assert!(c.discard_pending().is_err());
        assert!(d.join(crate::browser::PAGES_FILENAME).exists());
        assert!(!c.removed(&Proof::read(&d).unwrap()));
    }

    fn history(layout: &Layout, installs: usize, count: usize, time: Option<u64>) {
        create_private_dir(&layout.root).unwrap();
        let mut file = io::BufWriter::new(File::create(layout.evidence()).unwrap());
        for i in 0..count {
            for inst in 0..installs {
                for kind in ["accepted", "removed"] {
                    let mut line = json!({"inst": format!("i{inst}"), "batch_id":format!("{i:032x}"), "kind":kind});
                    if let Some(ms) = time
                        && kind == "accepted"
                    {
                        line["at_ms"] = json!(ms);
                    }
                    writeln!(file, "{line}").unwrap();
                }
            }
        }
        file.flush().unwrap();
    }

    #[test]
    fn full_undated_history_recovers_without_new_intake() {
        let temp = tempfile::tempdir().unwrap();
        let layout = layout(&temp);
        let now = at(10, 0, 0);
        history(&layout, 1, 4096, None);
        let bound = file_len(&layout.evidence());
        let mut custody = Custody::open(layout.clone(), now)
            .unwrap()
            .with_bound(bound);
        let new = batch(&custody, 2, snapshot("c", "new"), now);
        assert!(custody.facts(Some("g"), false).full);
        assert_eq!(custody.accept(&new, now).0, reject("queue_full"));
        drop(custody);
        let mut custody = Custody::open(layout.clone(), at(10, 10, 0))
            .unwrap()
            .with_bound(bound);
        custody.tick(at(10, 20, 0));
        assert!(custody.facts(Some("g"), false).full);
        custody.tick(at(10, 25, 0));
        assert!(!custody.facts(Some("g"), false).full);
        assert_eq!(custody.evidence.len(), 2048);
        accepted(custody.accept(&new, at(10, 25, 0)));
    }

    #[test]
    fn a_first_setup_without_a_whole_receipt_recovers() {
        for (payload, receipts) in [
            (None, None),
            (Some(""), None),
            (Some(""), Some("")),
            (None, Some("")),
            (Some("partial"), None),
            (Some("{}\n"), None),
            (None, Some("{")),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let dir = layout.open().join("period");
            create_private_dir(&dir).unwrap();
            let now = at(10, 0, 0);
            fs::write(
                dir.join(PERIOD_FILE),
                json!({"period_id":"period","created_at_ms":now_ms(&now)}).to_string(),
            )
            .unwrap();
            let pages = dir.join(super::super::PAGES_FILENAME);
            if let Some(bytes) = payload {
                fs::write(&pages, bytes).unwrap();
            }
            if let Some(bytes) = receipts {
                fs::write(dir.join(RECEIPTS_FILE), bytes).unwrap();
            }
            let mut custody = Custody::open(layout, now).unwrap();
            let new = batch(&custody, 2, snapshot("c", "new"), now);
            accepted(custody.accept(&new, now));
            assert!(!dir.exists());
        }
    }

    #[test]
    fn a_period_marker_that_was_never_named_does_not_stop_the_store() {
        for partial in [&b""[..], &b"{\"period_id\":"[..]] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let dir = layout.open().join("period");
            create_private_dir(&dir).unwrap();
            fs::write(dir.join(format!(".{PERIOD_FILE}.tmp")), partial).unwrap();
            let now = at(10, 0, 0);
            let mut custody = Custody::open(layout, now).unwrap();
            assert!(!dir.exists());
            accepted(custody.accept(&batch(&custody, 1, snapshot("c", "new"), now), now));
        }
    }

    fn replay(c: &Custody, install: usize, id: usize, now: Timestamp) -> Value {
        let mut page = batch(c, 0, snapshot("c", "page"), now);
        page["inst"] = json!(format!("i{install}"));
        page["batch_id"] = json!(format!("{id:032x}"));
        page
    }

    #[test]
    fn each_install_keeps_its_own_recent_acceptances_in_insertion_order() {
        for (installs, keep) in [(2, 2048), (5, 1638)] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let now = at(10, 0, 0);
            history(&layout, installs, keep, Some(now_ms(&now)));
            let mut store = Custody::open(layout.clone(), now).unwrap();
            let newer = replay(&store, 0, keep, now);
            // Later insertion with an earlier wall clock, still pending.
            accepted(store.accept(&newer, at(9, 59, 59)));
            let before = store.storage_bytes();
            drop(store);
            let late = at(11, 0, 0);
            let mut store = Custody::open(layout.clone(), late)
                .unwrap()
                .with_bound(before);
            assert!(store.storage_bytes() < before);
            assert!(!store.facts(Some("g"), false).full);
            for inst in 0..installs {
                let oldest = replay(&store, inst, usize::from(inst == 0), late);
                assert!(matches!(
                    store.accept(&oldest, late).0,
                    Outcome::Duplicate { .. }
                ));
            }
            assert!(matches!(
                store.accept(&newer, late).0,
                Outcome::Duplicate { .. }
            ));
            assert_eq!(store.evidence.len(), installs * keep);
            store.bound = SPOOL_BYTES_MAX as u64;
            let retired = replay(&store, 0, 0, late);
            accepted(store.accept(&retired, late));
            drop(store);
            let mut store = Custody::open(layout, late).unwrap();
            assert!(matches!(
                store.accept(&retired, late).0,
                Outcome::Duplicate { .. }
            ));
        }
    }

    #[test]
    fn partial_removal_and_pending_pages_cannot_age_out() {
        let temp = tempfile::tempdir().unwrap();
        let layout = layout(&temp);
        let now = at(10, 0, 0);
        let mut store = Custody::open(layout.clone(), now).unwrap();
        let first = replay(&store, 0, 5000, now);
        accepted(store.accept(&first, now));
        store.tick(at(10, 5, 0));
        let next = replay(&store, 0, 5001, now);
        accepted(store.accept(&next, at(10, 5, 0)));
        drop(store);
        let old = fs::read(layout.evidence()).unwrap();
        history(&layout, 1, 2048, Some(now_ms(&now)));
        fs::write(
            layout.evidence(),
            [old, fs::read(layout.evidence()).unwrap()].concat(),
        )
        .unwrap();
        let late = at(11, 0, 0);
        let mut store = Custody::open(layout.clone(), late).unwrap();
        let segments = segment_files(&layout.captures);
        let held = segments[0].parent().unwrap();
        assert!(store.reserve_upload(held));
        let failing = segments[1].parent().unwrap();
        store.discard_remove_fault = Some(failing.into());
        assert!(store.discard_pending().is_err());
        fs::remove_file(&segments[1]).unwrap();
        accepted(store.accept(&replay(&store, 0, 5002, late), late));
        store.tick(at(11, 5, 0));
        assert!(matches!(
            store.accept(&next, late).0,
            Outcome::Duplicate { .. }
        ));
        assert!(matches!(
            store.accept(&first, late).0,
            Outcome::Duplicate { .. }
        ));
        drop(store);
        let mut store = Custody::open(layout, late).unwrap();
        assert!(!failing.exists());
        assert!(segments[0].exists());
        assert!(matches!(
            store.accept(&first, late).0,
            Outcome::Duplicate { .. }
        ));
        accepted(store.accept(&next, late));
    }

    #[test]
    fn replacement_failure_keeps_replay_safe_across_both_crash_images() {
        use crate::private_file::DurableWriteStage::{DirSync, Rename};
        for fault in [Rename, DirSync] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let now = at(10, 0, 0);
            history(&layout, 1, 2049, Some(now_ms(&now)));
            let original = fs::read(layout.evidence()).unwrap();
            let mut store = Custody::open(layout.clone(), now).unwrap();
            store.evidence_fault = Some(fault);
            let late = at(10, 25, 0);
            store.tick(late);
            assert_eq!(
                fs::read(layout.evidence()).unwrap() == original,
                fault == Rename
            );
            let page = replay(&store, 0, 0, late);
            assert!(matches!(
                store.accept(&page, late).0,
                Outcome::Duplicate { .. }
            ));
            assert_eq!(store.evidence.len(), 2049);
            drop(store);
            let mut recovered = Custody::open(layout.clone(), late).unwrap();
            assert_eq!(recovered.evidence.len(), 2048);
            accepted(recovered.accept(&page, late));
            drop(recovered);
            let mut reopened = Custody::open(layout, late).unwrap();
            assert!(reopened.facts(Some("g"), false).held_bytes > 0);
            assert!(matches!(
                reopened.accept(&page, late).0,
                Outcome::Duplicate { .. }
            ));
        }
    }

    #[test]
    fn interrupted_append_preserves_both_batches_and_repairs_the_tail() {
        for restart in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let now = at(10, 0, 0);
            let mut store = Custody::open(layout.clone(), now).unwrap();
            let first = batch(&store, 1, snapshot("c", "first"), now);
            store.evidence_fault = Some(crate::private_file::DurableWriteStage::Write);
            accepted(store.accept(&first, now));
            assert!(!fs::read(layout.evidence()).unwrap().ends_with(b"\n"));
            assert!(matches!(
                store.accept(&first, now).0,
                Outcome::Duplicate { .. }
            ));
            store.evidence_fault = None;
            if restart {
                store = Custody::open(layout.clone(), now).unwrap();
            }
            let second = batch(&store, 2, snapshot("c", "second"), now);
            accepted(store.accept(&second, now));
            drop(store);
            OpenOptions::new()
                .append(true)
                .open(layout.evidence())
                .unwrap()
                .write_all(b"{")
                .unwrap();
            let mut store = Custody::open(layout.clone(), now).unwrap();
            let third = batch(&store, 3, snapshot("c", "third"), now);
            accepted(store.accept(&third, now));
            drop(store);
            let mut store = Custody::open(layout, now).unwrap();
            for page in [first, second, third] {
                assert!(matches!(
                    store.accept(&page, now).0,
                    Outcome::Duplicate { .. }
                ));
            }
        }
    }

    #[cfg(feature = "full-tests")]
    #[test]
    fn offline_discard_respects_daemon_startup() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let endpoint = base.join("absent/socket");
        let discard = || {
            crate::browser::discard_waiting_at(base, &endpoint, rustix::process::geteuid().as_raw())
        };
        let lock = crate::private_link::CaptureRootLock::try_acquire(base)
            .unwrap()
            .unwrap();
        let now = at(10, 0, 0);
        let mut store = Custody::open(layout(&temp), now).unwrap();
        let page = batch(&store, 1, snapshot("c", "keep"), now);
        accepted(store.accept(&page, now));
        assert_eq!(discard().unwrap_err().kind(), io::ErrorKind::WouldBlock);
        assert!(held_bytes(&layout(&temp)) > 0);
        drop(store);
        drop(lock);
        discard().unwrap();
        assert_eq!(held_bytes(&layout(&temp)), 0);
        let mut store = Custody::open(layout(&temp), now).unwrap();
        assert!(matches!(
            store.accept(&page, now).0,
            Outcome::Duplicate { .. }
        ));
    }

    #[test]
    fn quota_reclaims_only_after_the_deadline_without_a_tick() {
        let temp = tempfile::tempdir().unwrap();
        let layout = layout(&temp);
        let now = at(10, 0, 0);
        history(&layout, 1, 2100, Some(now_ms(&now)));
        let bound = file_len(&layout.evidence());
        let deadline = at(10, 20, 0);
        let mut store = Custody::open(layout.clone(), deadline)
            .unwrap()
            .with_bound(bound);
        let page = replay(&store, 0, 3000, deadline);
        assert_eq!(store.accept(&page, deadline).0, reject("queue_full"));
        let late = deadline + jiff::SignedDuration::from_millis(1);
        accepted(store.accept(&page, late));
        let retry = replay(&store, 0, 52, late);
        assert!(matches!(
            store.accept(&retry, late).0,
            Outcome::Duplicate { .. }
        ));
        drop(store);
        let mut store = Custody::open(layout, late).unwrap();
        assert!(matches!(
            store.accept(&page, late).0,
            Outcome::Duplicate { .. }
        ));
    }

    #[test]
    fn contradictory_removal_never_authorizes_unlink() {
        let temp = tempfile::tempdir().unwrap();
        let layout = layout(&temp);
        let now = at(10, 0, 0);
        let mut store = Custody::open(layout.clone(), now).unwrap();
        let page = replay(&store, 0, 0, now);
        let period = accepted(store.accept(&page, now));
        let pages = layout
            .open()
            .join(period)
            .join(crate::browser::PAGES_FILENAME);
        let saved = fs::read(&pages).unwrap();
        let accepted = fs::read(layout.evidence()).unwrap();
        drop(store);
        history(&layout, 1, 1, None);
        let mut file = OpenOptions::new()
            .append(true)
            .open(layout.evidence())
            .unwrap();
        file.write_all(&accepted).unwrap();
        assert!(Custody::open(layout, now).is_err());
        assert_eq!(fs::read(pages).unwrap(), saved);
    }

    #[test]
    fn repair_append_commit_err_if_first_and_mid_repair_keep_held_bytes_exact() {
        let large_text = "x".repeat(2400);
        let now = at(10, 0, 0);

        // 1a & 1b: fail_receipt_sync with tight bound (4096) for both committed == 0
        // and committed > 0.
        for pre_seed in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let mut store = Custody::open(layout.clone(), now).unwrap().with_bound(4096);
            if pre_seed {
                let small = batch(&store, 1, snapshot("seed", "ok"), now);
                accepted(store.accept(&small, now));
            }
            store.fail_receipt_sync = true;
            let b1 = batch(&store, 2, snapshot("c1", &large_text), now);
            assert_eq!(store.accept(&b1, now).0, reject("queue_full"));
            assert_eq!(
                store.facts(None, false).held_bytes,
                held_bytes(&layout),
                "accept Err must refresh held_bytes (pre_seed={pre_seed})"
            );
            assert!(store.facts(None, false).held_bytes > 0);

            store.fail_receipt_sync = false;
            store.refresh_held();
            let b2 = batch(&store, 3, snapshot("c2", &large_text), now);
            assert!(
                matches!(store.accept(&b2, now).0, Outcome::Accepted { .. }),
                "repair_append must drop stale held_bytes before quota check (pre_seed={pre_seed})"
            );
            assert_eq!(store.facts(None, false).held_bytes, held_bytes(&layout));
        }

        // 2: repair_append via tick(), early !directory.try_exists(), and mid-repair Err.
        {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let mut store = Custody::open(layout.clone(), now).unwrap();
            store.fail_receipt_sync = true;
            let b1 = batch(&store, 1, snapshot("c1", &large_text), now);
            assert_eq!(store.accept(&b1, now).0, reject("queue_full"));
            store.fail_receipt_sync = false;
            let _ = store.tick(now);
            assert_eq!(store.facts(None, false).held_bytes, held_bytes(&layout));
            assert_eq!(store.facts(None, false).held_bytes, 0);
        }
        {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let mut store = Custody::open(layout.clone(), now).unwrap();
            store.fail_receipt_sync = true;
            let b1 = batch(&store, 1, snapshot("c1", &large_text), now);
            assert_eq!(store.accept(&b1, now).0, reject("queue_full"));
            let dir = layout.open().join(store.period_id().unwrap());
            fs::remove_dir_all(&dir).unwrap();
            store.fail_receipt_sync = false;
            store.repair_append().unwrap();
            assert_eq!(store.facts(None, false).held_bytes, held_bytes(&layout));
            assert_eq!(store.facts(None, false).held_bytes, 0);
        }
        {
            // Mid-repair Err after truncating partial bytes must still refresh held_bytes.
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let mut store = Custody::open(layout.clone(), now).unwrap();
            store.fail_receipt_sync = true;
            let b1 = batch(&store, 1, snapshot("c1", &large_text), now);
            assert_eq!(store.accept(&b1, now).0, reject("queue_full"));
            let dir = layout.open().join(store.period_id().unwrap());
            // Inject an unexpected file so repair truncates RECEIPTS_FILE + PAGES_FILENAME
            // to 0 bytes and then returns Err("unexpected browser setup").
            let stray = dir.join("stray-note.txt");
            fs::write(&stray, b"stray").unwrap();
            assert!(store.repair_append().is_err());
            assert_eq!(
                store.facts(None, false).held_bytes,
                held_bytes(&layout),
                "mid-repair Err after truncation must still refresh held_bytes"
            );
            fs::remove_file(&stray).unwrap();
            store.repair_append().unwrap();
            assert_eq!(store.facts(None, false).held_bytes, 0);
        }

        // 3: Real accept() failures inside commit()'s `if first` setup leaving
        //    .{PERIOD_FILE}.tmp or PERIOD_FILE alone before has_dir = true.
        for tmp_only in [true, false] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let mut store = Custody::open(layout.clone(), now).unwrap();
            let open_dir = layout.open().join(store.period_id().unwrap());
            if tmp_only {
                store.fail_period_tmp_write = true;
            } else {
                store.fail_period_open_sync = true;
            }
            let b1 = batch(&store, 1, snapshot("c1", "first"), now);
            assert_eq!(store.accept(&b1, now).0, reject("queue_full"));
            assert!(
                store.facts(None, false).full,
                "failed if-first commit must mark uncertain_append -> facts().full (tmp_only={tmp_only})"
            );
            assert_eq!(store.facts(None, false).held_bytes, held_bytes(&layout));
            if tmp_only {
                assert!(open_dir.join(format!(".{PERIOD_FILE}.tmp")).exists());
            } else {
                assert!(held_bytes(&layout) > 0);
            }
            store.fail_period_tmp_write = false;
            store.fail_period_open_sync = false;
            store.repair_append().unwrap();
            assert!(
                !open_dir.exists(),
                "repair_append must remove failed if-first dir (tmp_only={tmp_only})"
            );
            assert!(!store.facts(None, false).full);
            assert_eq!(store.facts(None, false).held_bytes, 0);
            let b2 = batch(&store, 2, snapshot("c2", "second"), now);
            accepted(store.accept(&b2, now));
            assert_eq!(store.facts(None, false).held_bytes, held_bytes(&layout));
            store.discard_pending().unwrap();
            assert_eq!(store.facts(None, false).held_bytes, 0);
        }
    }

    #[test]
    fn incremental_held_bytes_matches_disk_across_clean_appends_and_short_and_long_tails() {
        let temp = tempfile::tempdir().unwrap();
        let layout = layout(&temp);
        let now = at(10, 0, 0);
        let mut store = Custody::open(layout.clone(), now).unwrap();

        let b1 = batch(&store, 1, snapshot("c1", "batch-1"), now);
        accepted(store.accept(&b1, now));
        assert_eq!(store.facts(None, false).held_bytes, held_bytes(&layout));
        let refreshes_after_first = store.refresh_held_calls;

        // Batches 2..=10, a duplicate, and an early reject must keep held_bytes exact
        // with 0 additional refresh_held() spool walks.
        for id in 2_u8..=10 {
            let b = batch(&store, id, delta("c1", &format!("item-{id}")), now);
            accepted(store.accept(&b, now));
            assert_eq!(
                store.facts(None, false).held_bytes,
                held_bytes(&layout),
                "batch {id} held_bytes drift"
            );
            assert_eq!(store.refresh_held_calls, refreshes_after_first);
        }
        assert!(matches!(
            store.accept(&b1, now).0,
            Outcome::Duplicate { .. }
        ));
        let bad = batch(&store, 99, delta("unseen-ctx", "no-snapshot"), now);
        assert!(matches!(
            store.accept(&bad, now).0,
            Outcome::Rejected { .. }
        ));
        assert_eq!(store.refresh_held_calls, refreshes_after_first);

        // Overwriting both a shorter unreceipted tail (20 B < ~140 B batch) and a longer
        // unreceipted tail (600 B > ~140 B batch) observed by refresh_held() must trigger
        // full refresh so held_bytes stays exact.
        let open_dir = layout.open().join(store.period_id().unwrap());
        let pages_path = open_dir.join(crate::browser::PAGES_FILENAME);
        for (idx, tail_len) in [(11_u8, 20_usize), (12_u8, 600_usize)] {
            {
                let mut f = OpenOptions::new().append(true).open(&pages_path).unwrap();
                f.write_all(&vec![b'z'; tail_len]).unwrap();
                f.sync_data().unwrap();
            }
            store.refresh_held();
            let before_calls = store.refresh_held_calls;
            let b = batch(&store, idx, delta("c1", &format!("tail-{tail_len}")), now);
            accepted(store.accept(&b, now));
            assert_eq!(
                store.refresh_held_calls,
                before_calls + 1,
                "pre-write tail_len={tail_len} must trigger full refresh"
            );
            assert_eq!(
                store.facts(None, false).held_bytes,
                held_bytes(&layout),
                "held_bytes must match disk after overwriting tail_len={tail_len}"
            );
        }
    }

    #[test]
    fn batched_discard_pending_single_rewrite_partial_retry_open_receipts_only_validation_and_rollback()
     {
        let make_ten_periods = |layout: &Layout| -> (Custody, Vec<(Value, Timestamp)>) {
            let mut t = at(10, 0, 0);
            let mut store = Custody::open(layout.clone(), t).unwrap();
            let mut batches = Vec::new();
            for i in 1_u8..=10 {
                let b = batch(&store, i, snapshot(&format!("c{i}"), &format!("p{i}")), t);
                accepted(store.accept(&b, t));
                batches.push((b, t));
                if i < 10 {
                    t += jiff::SignedDuration::from_mins(5);
                    store.tick(t);
                }
            }
            (store, batches)
        };

        // 1. Clean discard of 10 periods (9 sealed in captures/ + 1 open) uses 1 rewrite.
        {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let (mut store, batches) = make_ten_periods(&layout);
            assert_eq!(layout.periods().unwrap().len(), 10);
            let before_rewrites = store.evidence_rewrite_calls;
            store.discard_pending().unwrap();
            assert_eq!(
                store.evidence_rewrite_calls - before_rewrites,
                1,
                "discard_pending must batch all 10 periods into 1 evidence rewrite"
            );
            assert!(layout.periods().unwrap().is_empty());
            assert_eq!(store.facts(None, false).held_bytes, 0);
            for (b, t) in &batches {
                assert!(matches!(store.accept(b, *t).0, Outcome::Duplicate { .. }));
            }
        }

        // 2. Partial unlink fault on period 5 of 10: unreached period 6 refuses reserve_upload,
        //    and BOTH in-process retry AND Custody::open reopen finish cleanly.
        for use_reopen in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let (mut store, batches) = make_ten_periods(&layout);
            let periods = layout.periods().unwrap();
            assert_eq!(periods.len(), 10);
            let fault_dir = periods[4].clone();
            let unreached_dir = periods[5].clone();
            store.discard_remove_fault = Some(fault_dir.clone());
            assert!(store.discard_pending().is_err());
            assert_eq!(store.facts(None, false).held_bytes, held_bytes(&layout));
            assert_eq!(layout.periods().unwrap().len(), 6);
            assert!(
                !store.reserve_upload(&unreached_dir),
                "unreached period 6 must refuse reserve_upload after durable tombstone"
            );
            store.discard_remove_fault = None;
            let mut resumed = if use_reopen {
                drop(store);
                Custody::open(layout.clone(), at(11, 0, 0)).unwrap()
            } else {
                store
            };
            if !use_reopen {
                resumed.discard_pending().unwrap();
            }
            assert!(layout.periods().unwrap().is_empty());
            for (b, t) in &batches {
                assert!(matches!(resumed.accept(b, *t).0, Outcome::Duplicate { .. }));
            }
        }

        // 3. Receipts-only open-period retry (PAGES_FILENAME + PERIOD_FILE removed so
        //    read_period == None) while a later captures/ period faults in Pass 3:
        //    must clear self.period so subsequent accept() starts a fresh period cleanly.
        {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let t0 = at(10, 0, 0);
            let t1 = at(10, 5, 0);
            let mut store = Custody::open(layout.clone(), t0).unwrap();
            let b1 = batch(&store, 1, snapshot("c1", "sealed"), t0);
            accepted(store.accept(&b1, t0));
            store.tick(t1);
            let b2 = batch(&store, 2, snapshot("c2", "open"), t1);
            let open_id = accepted(store.accept(&b2, t1));
            let open_dir = layout.open().join(&open_id);
            let sealed_dir = browser_segments(&layout.captures)[0].clone();

            // First discard faults on open_dir right after Pass 2 tombstones both.
            store.discard_remove_fault = Some(open_dir.clone());
            assert!(store.discard_pending().is_err());
            // Reduce open_dir to RECEIPTS_FILE only (read_period == None).
            fs::remove_file(open_dir.join(crate::browser::PAGES_FILENAME)).unwrap();
            fs::remove_file(open_dir.join(PERIOD_FILE)).unwrap();
            assert!(read_period(&open_dir).is_none());

            // Now fault on sealed_dir so open_dir unlinks cleanly before Pass 3 returns Err.
            // Ensure open_dir precedes sealed_dir in layout.periods() (open() comes first).
            let ordered = layout.periods().unwrap();
            assert_eq!(ordered[0], open_dir);
            assert_eq!(ordered[1], sealed_dir);
            store.discard_remove_fault = Some(sealed_dir.clone());
            assert!(store.discard_pending().is_err());
            assert!(
                store.period_id().is_none(),
                "unlinking receipts-only open period must clear self.period by directory path"
            );
            // Subsequent accept() starts a fresh period instead of rejecting queue_full.
            let b3 = batch(&store, 3, snapshot("c3", "fresh"), t1);
            let fresh_id = accepted(store.accept(&b3, t1));
            assert_ne!(fresh_id, open_id);
        }

        // 4. Pass-1 validation failure (corrupt period, cross-directory duplicate period,
        //    intra-directory duplicate identity, and cross-directory duplicate identity without
        //    PERIOD_FILE): 0 unlinks, 0 rewrites, 0 evidence changes, exact guard error.
        for kind in ["corrupt", "dup_dir", "intra_dup", "cross_dup"] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let (mut store, _) = make_ten_periods(&layout);
            if matches!(kind, "intra_dup" | "cross_dup") {
                // Tombstone period 0 without unlinking so it is a `retry == true` entry
                // (bypassing matches_pending and reaching Pass 1's seen_identities guard).
                let first_dir = layout.periods().unwrap()[0].clone();
                store.discard_remove_fault = Some(first_dir);
                assert!(store.discard_pending().is_err());
                store.discard_remove_fault = None;
            }
            let before_periods = layout.periods().unwrap();
            let before_evidence = fs::read(layout.evidence()).unwrap();
            let before_rewrites = store.evidence_rewrite_calls;
            match kind {
                "corrupt" => {
                    fs::write(before_periods[4].join("stray.bin"), b"bad").unwrap();
                }
                "dup_dir" => {
                    let dup = layout.open().join("dup-copy");
                    fs::create_dir_all(&dup).unwrap();
                    for name in [crate::browser::PAGES_FILENAME, PERIOD_FILE, RECEIPTS_FILE] {
                        fs::copy(before_periods[1].join(name), dup.join(name)).unwrap();
                    }
                }
                "intra_dup" => {
                    let target = &before_periods[0];
                    let _ = fs::remove_file(target.join(PERIOD_FILE));
                    let _ = fs::remove_file(target.join(crate::browser::PAGES_FILENAME));
                    let receipts_path = target.join(RECEIPTS_FILE);
                    let first_line: ReceiptLine =
                        serde_json::from_slice(&fs::read(&receipts_path).unwrap()).unwrap();
                    let second_line = ReceiptLine {
                        end: first_line.end + 10,
                        ..first_line.clone()
                    };
                    let mut buf = serde_json::to_vec(&first_line).unwrap();
                    buf.push(b'\n');
                    buf.extend_from_slice(&serde_json::to_vec(&second_line).unwrap());
                    buf.push(b'\n');
                    fs::write(&receipts_path, buf).unwrap();
                }
                "cross_dup" => {
                    // Copy only RECEIPTS_FILE (no PERIOD_FILE -> period_id == None) so
                    // seen_periods cannot pre-empt Pass 1's seen_identities guard.
                    let dup = layout.open().join("dup-ident-copy");
                    fs::create_dir_all(&dup).unwrap();
                    fs::copy(
                        before_periods[0].join(RECEIPTS_FILE),
                        dup.join(RECEIPTS_FILE),
                    )
                    .unwrap();
                }
                _ => unreachable!(),
            }
            let err = store
                .discard_pending()
                .expect_err(&format!("Pass 1 must reject {kind}"));
            match kind {
                "dup_dir" => assert!(
                    err.to_string().contains("duplicate browser period"),
                    "unexpected dup_dir err: {err}"
                ),
                "intra_dup" | "cross_dup" => assert!(
                    err.to_string().contains("duplicate browser batch identity"),
                    "unexpected {kind} err: {err}"
                ),
                _ => {}
            }
            assert_eq!(
                store.evidence_rewrite_calls, before_rewrites,
                "Pass 1 failure ({kind}) must do 0 evidence rewrites"
            );
            assert_eq!(
                fs::read(layout.evidence()).unwrap(),
                before_evidence,
                "Pass 1 failure ({kind}) must not mutate evidence file"
            );
            for dir in &before_periods {
                assert!(dir.exists(), "Pass 1 failure ({kind}) must unlink 0 dirs");
            }
        }

        // 5. Mixed-batch replace_evidence fault (Rename vs DirSync):
        //    - retry segment stays State::Removing (reserve_upload == false) in both cases
        //    - non-retry segment rolls back to State::Pending on Rename (reserve_upload == true)
        //      and stays State::Removing on DirSync (reserve_upload == false).
        for stage in [
            crate::private_file::DurableWriteStage::Rename,
            crate::private_file::DurableWriteStage::DirSync,
        ] {
            let temp = tempfile::tempdir().unwrap();
            let layout = layout(&temp);
            let t0 = at(10, 0, 0);
            let t1 = at(10, 5, 0);
            let t2 = at(10, 10, 0);
            let mut store = Custody::open(layout.clone(), t0).unwrap();
            let b1 = batch(&store, 1, snapshot("c1", "retry-seg"), t0);
            accepted(store.accept(&b1, t0));
            store.tick(t1);
            let retry_dir = browser_segments(&layout.captures)[0].clone();
            // Tombstone retry_dir and fault its unlink so it becomes an already-`retry` entry.
            store.discard_remove_fault = Some(retry_dir.clone());
            assert!(store.discard_pending().is_err());
            store.discard_remove_fault = None;

            // Add a fresh non-retry sealed segment.
            let b2 = batch(&store, 2, snapshot("c2", "fresh-seg"), t1);
            accepted(store.accept(&b2, t1));
            store.tick(t2);
            let fresh_dir = browser_segments(&layout.captures)
                .into_iter()
                .find(|p| p != &retry_dir)
                .unwrap();

            store.evidence_fault = Some(stage);
            assert!(store.discard_pending().is_err());
            store.evidence_fault = None;

            assert!(
                !store.reserve_upload(&retry_dir),
                "retry_dir must stay Removing after {stage:?}"
            );
            let fresh_reservable = store.reserve_upload(&fresh_dir);
            if stage == crate::private_file::DurableWriteStage::Rename {
                assert!(
                    fresh_reservable,
                    "non-retry fresh_dir must roll back to Pending on Rename fault"
                );
                store.release_upload(&fresh_dir);
            } else {
                assert!(
                    !fresh_reservable,
                    "non-retry fresh_dir must stay Removing on DirSync fault"
                );
            }
            store.discard_pending().unwrap();
            assert!(layout.periods().unwrap().is_empty());
        }
    }
}
