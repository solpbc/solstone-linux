// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Native journal export download manager for Linux.
//!
//! Streams ready journal export archives over the paired private link into a
//! sibling `.solstone-export-<id>.part` file (`0600`, `O_NOFOLLOW`), supports
//! 64-bit `Range` + `If-Range` resume, holds `SleepInhibit` while transferring
//! (pausing cleanly on `PrepareForSleep`), pauses on LAN-to-relay switch,
//! verifies full-file SHA-256 on disk before atomically renaming into the
//! owner's chosen destination, and preserves preexisting destination files on
//! failure or cancellation.

use std::{
    fs::{self, File},
    future::Future,
    io::{self, Read, Seek, SeekFrom, Write},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::watch;

use crate::{
    private_link::{
        ExportDownloadStream, ExportOpenError, PrivateLinkCapability, is_export_download_path,
    },
    sleep_inhibit::{AcquireOutcome, SleepInhibit},
    upload::UploadClient,
};

const PLATFORM: &str = "linux";
const MAX_PAYLOAD_BYTES: usize = 32 * 1024;
const MAX_ERROR_BODY_BYTES: usize = 8 * 1024;
const HASH_READ_BUFFER_BYTES: usize = 256 * 1024;
const FILE_MANAGER_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) struct OpenedExportStream {
    pub(crate) status: u16,
    pub(crate) content_length: Option<u64>,
    pub(crate) content_range: Option<String>,
    pub(crate) etag: Option<String>,
    pub(crate) transport: &'static str,
    pub(crate) body: Box<dyn ExportByteStream>,
}

pub(crate) type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub(crate) trait ExportByteStream: Send {
    fn next_chunk<'a>(&'a mut self) -> BoxFuture<'a, Result<Option<Vec<u8>>, ()>>;

    fn read_bounded<'a>(&'a mut self, max_bytes: usize) -> BoxFuture<'a, Vec<u8>>;
}

struct LiveExportByteStream {
    inner: ExportDownloadStream,
}

impl ExportByteStream for LiveExportByteStream {
    fn next_chunk<'a>(&'a mut self) -> BoxFuture<'a, Result<Option<Vec<u8>>, ()>> {
        Box::pin(async move { self.inner.next_chunk().await })
    }

    fn read_bounded<'a>(&'a mut self, max_bytes: usize) -> BoxFuture<'a, Vec<u8>> {
        Box::pin(async move { self.inner.read_bounded(max_bytes).await })
    }
}

pub(crate) trait ExportStreamOpener: Send + Sync {
    fn current_link_token(&self) -> Option<LinkToken>;

    fn open<'a>(
        &'a self,
        expected_link: &'a LinkToken,
        download_path: &'a str,
        range_header: Option<String>,
        if_range_header: Option<String>,
    ) -> BoxFuture<'a, Result<OpenedExportStream, ExportOpenError>>;
}

#[derive(Clone)]
pub(crate) enum LinkToken {
    Live(PrivateLinkCapability),
    #[cfg(test)]
    Test(u64),
}

impl LinkToken {
    fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Live(a), Self::Live(b)) => a.same_instance(b),
            #[cfg(test)]
            (Self::Test(a), Self::Test(b)) => a == b,
            #[cfg(test)]
            _ => false,
        }
    }
}

struct UploadExportOpener {
    upload: Arc<UploadClient>,
}

impl ExportStreamOpener for UploadExportOpener {
    fn current_link_token(&self) -> Option<LinkToken> {
        self.upload.capability().map(LinkToken::Live)
    }

    fn open<'a>(
        &'a self,
        expected_link: &'a LinkToken,
        download_path: &'a str,
        range_header: Option<String>,
        if_range_header: Option<String>,
    ) -> Pin<Box<dyn Future<Output = Result<OpenedExportStream, ExportOpenError>> + Send + 'a>>
    {
        Box::pin(async move {
            let Some(current) = self.upload.capability() else {
                return Err(ExportOpenError::Forbidden);
            };
            let current_token = LinkToken::Live(current.clone());
            if !current_token.same_as(expected_link) {
                return Err(ExportOpenError::Forbidden);
            }
            let stream = current
                .export_download_open(
                    download_path,
                    range_header.as_deref(),
                    if_range_header.as_deref(),
                )
                .await?;
            Ok(OpenedExportStream {
                status: stream.status.as_u16(),
                content_length: stream.content_length,
                content_range: stream.content_range.clone(),
                etag: stream.etag.clone(),
                transport: stream.transport,
                body: Box::new(LiveExportByteStream { inner: stream }),
            })
        })
    }
}

struct NoopExportOpener;

impl ExportStreamOpener for NoopExportOpener {
    fn current_link_token(&self) -> Option<LinkToken> {
        None
    }

    fn open<'a>(
        &'a self,
        _expected_link: &'a LinkToken,
        _download_path: &'a str,
        _range_header: Option<String>,
        _if_range_header: Option<String>,
    ) -> Pin<Box<dyn Future<Output = Result<OpenedExportStream, ExportOpenError>> + Send + 'a>>
    {
        Box::pin(async { Err(ExportOpenError::TransportUnavailable) })
    }
}

type SpaceProbe = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

#[derive(Clone, Debug, Serialize)]
struct ExportStatusReply {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    export_id: Option<String>,
    phase: String,
    bytes_written: u64,
    total_bytes: u64,
    destination_display: Option<String>,
    pause_reason: Option<String>,
    error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    required_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    available_bytes: Option<u64>,
    can_reveal: bool,
    verified: bool,
    platform: &'static str,
}

impl ExportStatusReply {
    fn idle(id: Option<String>) -> Self {
        Self {
            id,
            export_id: None,
            phase: "idle".to_owned(),
            bytes_written: 0,
            total_bytes: 0,
            destination_display: None,
            pause_reason: None,
            error_code: None,
            required_bytes: None,
            available_bytes: None,
            can_reveal: false,
            verified: false,
            platform: PLATFORM,
        }
    }

    fn with_id(&self, id: Option<String>) -> Self {
        let mut copy = self.clone();
        copy.id = id;
        copy
    }
}

#[derive(Deserialize)]
struct StartPayload {
    #[serde(default)]
    id: Option<String>,
    export_id: String,
    download_path: String,
    #[serde(default)]
    filename: Option<String>,
    size_bytes: u64,
    sha256: String,
    etag: String,
    #[serde(default)]
    destination_path: String,
}

#[derive(Deserialize)]
struct ControlPayload {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    export_id: Option<String>,
}

#[derive(Deserialize)]
struct DeviceSpacePayload {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    destination_path: Option<String>,
}

struct ActiveTransfer {
    generation: u64,
    export_id: String,
    download_path: String,
    size_bytes: u64,
    sha256: String,
    etag: String,
    destination_path: PathBuf,
    part_path: PathBuf,
    part_file: Option<File>,
    destination_display: String,
    link_token: LinkToken,
    initial_transport: Option<&'static str>,
    allow_relay: bool,
    stop: watch::Sender<bool>,
}

impl ActiveTransfer {
    // Keep a descriptor across Pause so even reuse of an inode number
    // cannot transfer ownership to a replacement at the same path.
    fn owns_file(&self, meta: &fs::Metadata) -> bool {
        self.part_file
            .as_ref()
            .and_then(|f| f.metadata().ok())
            .is_some_and(|held| {
                meta.is_file()
                    && meta.nlink() == 1
                    && held.dev() == meta.dev()
                    && held.ino() == meta.ino()
            })
    }

    fn discard(&self) -> io::Result<()> {
        if self.part_file.is_none() {
            return Ok(());
        }
        let result = fs::symlink_metadata(&self.part_path).and_then(|meta| {
            if !self.owns_file(&meta) {
                return Err(io::Error::other("export partial changed"));
            }
            fs::remove_file(&self.part_path)
        });
        match result {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

#[cfg(test)]
type VerifyChunkHook = Arc<dyn Fn(u64) + Send + Sync>;

struct ExportInner {
    opener: Arc<dyn ExportStreamOpener>,
    sleep: SleepInhibit,
    space_probe: SpaceProbe,
    state: Mutex<ExportState>,
    #[cfg(test)]
    worker: Mutex<Option<tokio::task::JoinHandle<()>>>,
    #[cfg(test)]
    verify_chunk_hook: Mutex<Option<VerifyChunkHook>>,
}

struct ExportState {
    next_generation: u64,
    snapshot: ExportStatusReply,
    active: Option<ActiveTransfer>,
    saved_export_id: Option<String>,
    saved_destination: Option<PathBuf>,
    saved_display: Option<String>,
}

// The daemon owns one transfer. Order every mutation of its partial file
// with the command that hands that file to the next attempt. Never hold
// this lock while waiting on the network, syncing the file or hashing it.
impl ExportState {
    fn owns(&self, generation: u64, phase: &str) -> bool {
        self.snapshot.phase == phase
            && self
                .active
                .as_ref()
                .is_some_and(|a| a.generation == generation)
    }

    fn finish_unsaved(&mut self, error: Option<&str>) {
        let active = self.active.take().expect("active transfer");
        active.stop.send_replace(true);
        let removed = active.discard().is_ok();
        let error = error.or_else(|| (!removed).then_some("dest_write_failed"));
        self.snapshot.phase = if error.is_some() {
            "error"
        } else {
            "cancelled"
        }
        .into();
        if removed {
            self.snapshot.bytes_written = 0;
        }
        self.snapshot.pause_reason = None;
        self.snapshot.error_code = error.map(str::to_owned);
    }
}

impl Default for ExportState {
    fn default() -> Self {
        Self {
            next_generation: 0,
            snapshot: ExportStatusReply::idle(None),
            active: None,
            saved_export_id: None,
            saved_destination: None,
            saved_display: None,
        }
    }
}

#[derive(Clone)]
pub struct ExportTransferHandle {
    inner: Arc<ExportInner>,
}

impl Default for ExportTransferHandle {
    fn default() -> Self {
        Self {
            inner: Arc::new(ExportInner {
                opener: Arc::new(NoopExportOpener),
                sleep: SleepInhibit::disabled(),
                space_probe: Arc::new(statvfs_available_bytes),
                state: Mutex::new(ExportState::default()),
                #[cfg(test)]
                worker: Mutex::new(None),
                #[cfg(test)]
                verify_chunk_hook: Mutex::new(None),
            }),
        }
    }
}

impl ExportTransferHandle {
    pub(crate) fn new(upload: Arc<UploadClient>, sleep: SleepInhibit) -> Self {
        Self {
            inner: Arc::new(ExportInner {
                opener: Arc::new(UploadExportOpener { upload }),
                sleep,
                space_probe: Arc::new(statvfs_available_bytes),
                state: Mutex::new(ExportState::default()),
                #[cfg(test)]
                worker: Mutex::new(None),
                #[cfg(test)]
                verify_chunk_hook: Mutex::new(None),
            }),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_opener_for_test(
        opener: Arc<dyn ExportStreamOpener>,
        sleep: SleepInhibit,
        space_probe: SpaceProbe,
    ) -> Self {
        Self {
            inner: Arc::new(ExportInner {
                opener,
                sleep,
                space_probe,
                state: Mutex::new(ExportState::default()),
                worker: Mutex::new(None),
                #[cfg(test)]
                verify_chunk_hook: Mutex::new(None),
            }),
        }
    }

    #[cfg(test)]
    fn set_verify_chunk_hook(&self, hook: Option<VerifyChunkHook>) {
        *self
            .inner
            .verify_chunk_hook
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = hook;
    }

    pub async fn start(&self, payload: &str) -> String {
        if payload.len() > MAX_PAYLOAD_BYTES {
            return serialize_reply(&failed_reply(None, None, "invalid_request"));
        }
        let Ok(req) = serde_json::from_str::<StartPayload>(payload) else {
            return serialize_reply(&failed_reply(None, None, "invalid_request"));
        };
        if !valid_export_id(&req.export_id)
            || req.download_path != format!("/app/export/api/ready/{}/download", req.export_id)
            || !is_export_download_path(&req.download_path)
            || !valid_sha256_hex(&req.sha256)
            || req.size_bytes == 0
            || req.etag.trim().is_empty()
        {
            return serialize_reply(&failed_reply(
                req.id,
                Some(req.export_id),
                "invalid_request",
            ));
        }

        let destination_path = PathBuf::from(&req.destination_path);
        if !destination_path.is_absolute()
            || destination_path.file_name().is_none()
            || destination_path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(reserved_part_name)
            || destination_path.is_dir()
        {
            return serialize_reply(&failed_reply(
                req.id,
                Some(req.export_id),
                "invalid_destination",
            ));
        }
        let Some(parent) = destination_path.parent() else {
            return serialize_reply(&failed_reply(
                req.id,
                Some(req.export_id),
                "invalid_destination",
            ));
        };
        if !parent.is_dir() {
            return serialize_reply(&failed_reply(
                req.id,
                Some(req.export_id),
                "invalid_destination",
            ));
        }

        let destination_display = destination_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
            .or_else(|| req.filename.clone().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "solstone-journal.zip".to_owned());

        let mut state = self.lock_state();
        if let Some(existing) = &state.active
            && matches!(state.snapshot.phase.as_str(), "transferring" | "verifying")
        {
            if existing.export_id == req.export_id {
                return serialize_reply(&state.snapshot.with_id(req.id));
            }
            return serialize_reply(&failed_reply(
                req.id,
                Some(req.export_id),
                "export_already_running",
            ));
        }

        let previous = state
            .active
            .as_ref()
            .filter(|a| a.export_id == req.export_id && a.destination_path == destination_path);
        let (part_path, existing_part_len) = if let Some(prev) = previous {
            (Some(prev.part_path.clone()), partial_len(&prev.part_path))
        } else if state.active.is_none() {
            discover_existing_part_file(parent, &req.export_id, req.size_bytes, &destination_path)
                .map(|(path, len)| (Some(path), len))
                .unwrap_or((None, 0))
        } else {
            (None, 0)
        };
        let remaining_needed = req.size_bytes.saturating_sub(existing_part_len);
        let required = required_device_bytes(remaining_needed);
        if let Some(available) = (self.inner.space_probe)(parent)
            && available < required
        {
            let mut fail = failed_reply(req.id, Some(req.export_id), "insufficient_device_space");
            fail.total_bytes = req.size_bytes;
            fail.required_bytes = Some(required);
            fail.available_bytes = Some(available);
            fail.destination_display = Some(destination_display);
            return serialize_reply(&fail);
        }

        let Some(link_token) = self.inner.opener.current_link_token() else {
            return serialize_reply(&failed_reply(
                req.id,
                Some(req.export_id),
                "export_requester_revoked",
            ));
        };

        let initial_transport = previous.and_then(|a| a.initial_transport);
        let part_file = if let Some(prev) = state.active.take() {
            prev.stop.send_replace(true);
            if part_path.is_some() {
                prev.part_file
            } else {
                if !same_file(&prev.part_path, &destination_path) && prev.discard().is_err() {
                    state.active = Some(prev);
                    return serialize_reply(&failed_reply(
                        req.id,
                        Some(req.export_id),
                        "dest_write_failed",
                    ));
                }
                None
            }
        } else if let Some(path) = &part_path {
            match rustix::fs::openat(
                rustix::fs::CWD,
                path,
                rustix::fs::OFlags::PATH
                    | rustix::fs::OFlags::CLOEXEC
                    | rustix::fs::OFlags::NOFOLLOW,
                rustix::fs::Mode::empty(),
            ) {
                Ok(fd) => Some(File::from(fd)),
                Err(_) => {
                    return serialize_reply(&failed_reply(
                        req.id,
                        Some(req.export_id),
                        "dest_write_failed",
                    ));
                }
            }
        } else {
            None
        };
        state.next_generation = state.next_generation.wrapping_add(1);
        let generation = state.next_generation;
        let chosen_part_path = part_path.unwrap_or_else(|| {
            let mut suffix = generation;
            loop {
                let candidate = sibling_part_path(parent, &req.export_id, suffix);
                if candidate != destination_path && fs::symlink_metadata(&candidate).is_err() {
                    break candidate;
                }
                suffix = suffix.wrapping_add(1);
            }
        });
        state.active = Some(ActiveTransfer {
            generation,
            export_id: req.export_id.clone(),
            download_path: req.download_path,
            size_bytes: req.size_bytes,
            sha256: req.sha256.to_ascii_lowercase(),
            etag: req.etag,
            destination_path,
            part_path: chosen_part_path,
            part_file,
            destination_display: destination_display.clone(),
            link_token,
            initial_transport,
            allow_relay: false,
            stop: watch::channel(false).0,
        });
        state.snapshot = ExportStatusReply {
            id: None,
            export_id: Some(req.export_id),
            phase: "transferring".to_owned(),
            bytes_written: existing_part_len.min(req.size_bytes),
            total_bytes: req.size_bytes,
            destination_display: Some(destination_display),
            pause_reason: None,
            error_code: None,
            required_bytes: None,
            available_bytes: None,
            can_reveal: false,
            verified: false,
            platform: PLATFORM,
        };
        let reply = state.snapshot.with_id(req.id);
        drop(state);
        self.spawn_transfer_attempt(generation);
        serialize_reply(&reply)
    }

    pub fn status(&self, payload: &str) -> String {
        let req = serde_json::from_str::<ControlPayload>(payload).ok();
        let req_id = req.as_ref().and_then(|r| r.id.clone());
        let filter_export_id = req.as_ref().and_then(|r| r.export_id.clone());
        let state = self.lock_state();
        if let Some(wanted) = filter_export_id
            && state.snapshot.export_id.as_deref() != Some(wanted.as_str())
        {
            return serialize_reply(&ExportStatusReply::idle(req_id));
        }
        serialize_reply(&state.snapshot.with_id(req_id))
    }

    pub async fn pause(&self, payload: &str) -> String {
        let req = serde_json::from_str::<ControlPayload>(payload).ok();
        let req_id = req.as_ref().and_then(|r| r.id.clone());
        let target_id = req.as_ref().and_then(|r| r.export_id.clone());
        let reply = {
            let mut state = self.lock_state();
            if let Some(active) = &state.active
                && target_id.as_deref().is_none_or(|id| id == active.export_id)
                && matches!(state.snapshot.phase.as_str(), "transferring" | "paused")
            {
                active.stop.send_replace(true);
                state.snapshot.phase = "paused".to_owned();
                state.snapshot.pause_reason = Some("owner".to_owned());
                state.snapshot.error_code = None;
            }
            state.snapshot.with_id(req_id)
        };
        serialize_reply(&reply)
    }

    pub async fn resume(&self, payload: &str) -> String {
        let req = serde_json::from_str::<ControlPayload>(payload).ok();
        let req_id = req.as_ref().and_then(|r| r.id.clone());
        let target_id = req.as_ref().and_then(|r| r.export_id.clone());
        let (spawn_gen, reply) = {
            let mut state = self.lock_state();
            let can_resume = state.active.as_ref().is_some_and(|active| {
                target_id.as_deref().is_none_or(|id| id == active.export_id)
                    && state.snapshot.phase == "paused"
            });
            if can_resume {
                let was_relay_pause =
                    state.snapshot.pause_reason.as_deref() == Some("relay_switched");
                state.next_generation = state.next_generation.wrapping_add(1);
                let next_gen = state.next_generation;
                let active = state.active.as_mut().expect("paused transfer");
                active.generation = next_gen;
                if was_relay_pause {
                    active.allow_relay = true;
                    active.initial_transport = Some("relay");
                }
                active.stop = watch::channel(false).0;
                state.snapshot.bytes_written =
                    partial_len(&active.part_path).min(active.size_bytes);
                state.snapshot.phase = "transferring".to_owned();
                state.snapshot.pause_reason = None;
                state.snapshot.error_code = None;
                (Some(next_gen), state.snapshot.with_id(req_id))
            } else {
                (None, state.snapshot.with_id(req_id))
            }
        };
        if let Some(generation) = spawn_gen {
            self.spawn_transfer_attempt(generation);
        }
        serialize_reply(&reply)
    }

    pub async fn cancel(&self, payload: &str) -> String {
        let req = serde_json::from_str::<ControlPayload>(payload).ok();
        let req_id = req.as_ref().and_then(|r| r.id.clone());
        let target_id = req.as_ref().and_then(|r| r.export_id.clone());

        let mut state = self.lock_state();
        if state
            .active
            .as_ref()
            .is_some_and(|active| target_id.as_deref().is_none_or(|id| id == active.export_id))
        {
            state.finish_unsaved(None);
        }
        serialize_reply(&state.snapshot.with_id(req_id))
    }

    pub async fn reveal(&self, payload: &str) -> String {
        let req = serde_json::from_str::<ControlPayload>(payload).ok();
        let req_id = req.as_ref().and_then(|r| r.id.clone());
        let target_id = req.as_ref().and_then(|r| r.export_id.clone());
        let (saved_path, display) = {
            let state = self.lock_state();
            let matches = target_id
                .as_deref()
                .is_none_or(|id| state.saved_export_id.as_deref() == Some(id));
            if matches {
                (state.saved_destination.clone(), state.saved_display.clone())
            } else {
                (None, None)
            }
        };
        let revealed = match saved_path {
            Some(path) if path.is_file() => reveal_saved_file(&path).await,
            _ => false,
        };
        serde_json::json!({
            "id": req_id.unwrap_or_default(),
            "revealed": revealed,
            "destination_display": display,
            "platform": PLATFORM,
        })
        .to_string()
    }

    pub fn device_space(&self, payload: &str) -> String {
        let req = serde_json::from_str::<DeviceSpacePayload>(payload).ok();
        let req_id = req.as_ref().and_then(|r| r.id.clone()).unwrap_or_default();
        let probe_path = req
            .as_ref()
            .and_then(|r| r.destination_path.as_deref())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .and_then(|p| {
                if p.is_dir() {
                    Some(p)
                } else {
                    p.parent().map(Path::to_path_buf)
                }
            })
            .filter(|p| p.is_dir())
            .or_else(default_space_probe_dir);
        let free_bytes = probe_path
            .as_deref()
            .and_then(|p| (self.inner.space_probe)(p));
        serde_json::json!({
            "id": req_id,
            "free_bytes": free_bytes,
            "platform": PLATFORM,
        })
        .to_string()
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, ExportState> {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn spawn_transfer_attempt(&self, generation: u64) {
        let handle = self.clone();
        let _worker = tokio::spawn(async move {
            handle.run_transfer_attempt(generation).await;
        });
        #[cfg(test)]
        {
            *self.inner.worker.lock().unwrap() = Some(_worker);
        }
    }

    async fn run_transfer_attempt(&self, generation: u64) {
        let Some(params) = self.snapshot_active_params(generation) else {
            return;
        };

        let hold = match self
            .inner
            .sleep
            .acquire_with_reason(solstone_i18n::text!("linux.export.savingfromjournal"))
            .await
        {
            AcquireOutcome::Held(hold) => hold,
            AcquireOutcome::Sleeping => {
                self.mark_paused_if_current(generation, "sleep", None);
                return;
            }
        };

        self.download(generation, params).await;
        hold.release().await;
    }

    async fn download(&self, generation: u64, mut params: RunParams) {
        let mut sleep_rx = self.inner.sleep.subscribe();
        let sleeping_now = *sleep_rx.borrow();
        if sleeping_now {
            self.mark_paused_if_current(generation, "sleep", None);
            return;
        }

        let mut reset_and_retry_once = false;
        loop {
            if self.check_pairing_lost(generation, &params.link_token) {
                return;
            }
            let part_len = {
                let state = self.lock_state();
                if !state.owns(generation, "transferring") {
                    return;
                }
                partial_len(&params.part_path)
            };

            use solstone_import_transfer::download::{Action, Request as Download};
            // Keep the existing prefix until a clean retry has been accepted.
            let saved = if reset_and_retry_once { 0 } else { part_len };
            let Some(request) = Download::new(params.size_bytes, saved, true, &params.etag) else {
                self.mark_paused_if_current(generation, "disconnected", Some(part_len));
                return;
            };
            let range_header = request.range();
            let if_range_header = range_header.as_ref().map(|_| params.etag.clone());

            let opened = tokio::select! {
                biased;
                _ = params.stop.changed() => return,
                _ = wait_sleep_start(&mut sleep_rx) => {
                    self.mark_paused_if_current(generation, "sleep", None);
                    return;
                }
                res = self.inner.opener.open(
                    &params.link_token,
                    &params.download_path,
                    range_header,
                    if_range_header,
                ) => res,
            };

            let mut stream = match opened {
                Ok(stream) => stream,
                Err(ExportOpenError::Forbidden) => {
                    self.fail_and_cleanup(generation, "export_requester_revoked");
                    return;
                }
                Err(ExportOpenError::InvalidPath) => {
                    self.fail_and_cleanup(generation, "invalid_request");
                    return;
                }
                Err(ExportOpenError::TransportUnavailable) => {
                    self.mark_paused_if_current(generation, "disconnected", Some(part_len));
                    return;
                }
            };

            // Enforce LAN-to-relay transition pause unless the owner explicitly resumed on relay.
            if self.record_transport_and_check_relay_pause(generation, stream.transport) {
                self.mark_paused_if_current(generation, "relay_switched", Some(part_len));
                return;
            }

            let action = request.response(
                stream.status,
                stream.etag.as_deref(),
                stream.content_range.as_deref(),
                stream.content_length,
                true,
            );
            let start_offset = match action {
                Action::WriteFromZero => 0,
                Action::Append => saved,
                Action::VerifyLocal => {
                    drop(stream);
                    self.verify_and_finalize(generation, &params).await;
                    return;
                }
                Action::ReadOne => {
                    let mut probe_bytes: usize = 0;
                    loop {
                        let next = tokio::select! {
                            biased;
                            _ = params.stop.changed() => return,
                            _ = wait_sleep_start(&mut sleep_rx) => {
                                drop(stream);
                                self.mark_paused_if_current(generation, "sleep", Some(part_len));
                                return;
                            }
                            chunk = stream.body.next_chunk() => chunk,
                        };
                        match next {
                            Ok(Some(bytes)) => {
                                probe_bytes = probe_bytes.saturating_add(bytes.len());
                                if probe_bytes > 1 {
                                    drop(stream);
                                    self.fail_and_cleanup(generation, "checksum_mismatch");
                                    return;
                                }
                            }
                            Ok(None) => break,
                            Err(()) => {
                                drop(stream);
                                self.mark_paused_if_current(
                                    generation,
                                    "disconnected",
                                    Some(part_len),
                                );
                                return;
                            }
                        }
                    }
                    drop(stream);
                    if probe_bytes != 1 {
                        self.mark_paused_if_current(generation, "disconnected", Some(part_len));
                        return;
                    }
                    self.verify_and_finalize(generation, &params).await;
                    return;
                }
                Action::Unconfirmed => {
                    self.fail_and_cleanup(generation, "export_copy_unconfirmed");
                    return;
                }
                Action::BadValidator | Action::Unsatisfied => {
                    if !reset_and_retry_once {
                        reset_and_retry_once = true;
                        continue;
                    }
                    let code = if action == Action::Unsatisfied {
                        "export_range_error"
                    } else {
                        "checksum_mismatch"
                    };
                    self.fail_and_cleanup(generation, code);
                    return;
                }
                Action::BadRange => {
                    self.mark_paused_if_current(generation, "disconnected", Some(part_len));
                    return;
                }
                Action::OtherStatus => match stream.status {
                    404 | 410 => {
                        let body = tokio::select! {
                            biased;
                            _ = params.stop.changed() => return,
                            _ = wait_sleep_start(&mut sleep_rx) => {
                                self.mark_paused_if_current(generation,"sleep",None);
                                return;
                            }
                            body = stream.body.read_bounded(MAX_ERROR_BODY_BYTES) => body,
                        };
                        let code = parse_error_code(&body).unwrap_or_else(|| {
                            if stream.status == 410 {
                                "export_invalidated_by_erasure".to_owned()
                            } else {
                                "export_not_found".to_owned()
                            }
                        });
                        self.fail_and_cleanup(generation, &code);
                        return;
                    }
                    401 | 403 => {
                        self.fail_and_cleanup(generation, "export_requester_revoked");
                        return;
                    }
                    _ => {
                        self.mark_paused_if_current(generation, "disconnected", None);
                        return;
                    }
                },
            };
            let mut file = {
                let mut state = self.lock_state();
                if !state.owns(generation, "transferring") {
                    return;
                }
                match open_part_file(state.active.as_mut().expect("transferring"), start_offset) {
                    Ok(file) => {
                        state.snapshot.bytes_written = start_offset;
                        file
                    }
                    Err(error) => {
                        state.finish_unsaved(Some(write_error(&error)));
                        return;
                    }
                }
            };
            let mut written = start_offset;
            loop {
                if self.check_pairing_lost(generation, &params.link_token) {
                    drop(file);
                    return;
                }
                let next = tokio::select! {
                    biased;
                    _ = params.stop.changed() => return,
                    _ = wait_sleep_start(&mut sleep_rx) => {
                        drop(file);
                        self.mark_paused_if_current(generation, "sleep", Some(written));
                        return;
                    }
                    chunk = stream.body.next_chunk() => chunk,
                };

                match next {
                    Ok(Some(bytes)) => {
                        if bytes.is_empty() {
                            continue;
                        }
                        let mut state = self.lock_state();
                        if !state.owns(generation, "transferring") {
                            return;
                        }
                        if bytes.len() as u64 > params.size_bytes - written {
                            state.finish_unsaved(Some("export_size_mismatch"));
                            return;
                        }
                        if let Err(error) = file.write_all(&bytes) {
                            state.finish_unsaved(Some(write_error(&error)));
                            return;
                        }
                        written += bytes.len() as u64;
                        state.snapshot.bytes_written = written;
                    }
                    Ok(None) => break,
                    Err(()) => {
                        drop(file);
                        self.mark_paused_if_current(generation, "disconnected", Some(written));
                        return;
                    }
                }
            }

            if written < params.size_bytes {
                drop(file);
                self.mark_paused_if_current(generation, "disconnected", Some(written));
                return;
            }
            if let Err(error) = file.sync_all() {
                self.fail_and_cleanup(generation, write_error(&error));
                return;
            }
            drop(file);
            self.verify_and_finalize(generation, &params).await;
            return;
        }
    }

    async fn verify_and_finalize(&self, generation: u64, params: &RunParams) {
        {
            let mut state = self.lock_state();
            if !state.owns(generation, "transferring") {
                return;
            }
            state.snapshot.phase = "verifying".to_owned();
            state.snapshot.bytes_written = params.size_bytes;
            state.snapshot.pause_reason = None;
            state.snapshot.error_code = None;
        }

        let part_path = params.part_path.clone();
        let expected_size = params.size_bytes;
        let expected_sha = params.sha256.clone();
        let stop = params.stop.clone();
        #[cfg(test)]
        let chunk_hook = self
            .inner
            .verify_chunk_hook
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let verify_result = tokio::task::spawn_blocking(move || {
            hash_and_check_file(
                &part_path,
                expected_size,
                &expected_sha,
                &stop,
                #[cfg(test)]
                chunk_hook.as_deref(),
            )
        })
        .await;

        let verified = match verify_result {
            Ok(Ok(VerifyOutcome::Matched(meta))) => meta,
            Ok(Ok(VerifyOutcome::Cancelled)) => return,
            Ok(Ok(VerifyOutcome::Mismatched)) => {
                self.fail_and_cleanup(generation, "checksum_mismatch");
                return;
            }
            Ok(Err(_)) | Err(_) => {
                self.fail_and_cleanup(generation, "dest_write_failed");
                return;
            }
        };

        if self.check_pairing_lost(generation, &params.link_token) {
            return;
        }
        let mut state = self.lock_state();
        if !state.owns(generation, "verifying") {
            return;
        }
        let active = state.active.as_ref().expect("verifying transfer");
        if !active.owns_file(&verified)
            || !fs::symlink_metadata(&active.part_path).is_ok_and(|entry| {
                active.owns_file(&entry)
                    && entry.len() == verified.len()
                    && (entry.ctime(), entry.ctime_nsec())
                        == (verified.ctime(), verified.ctime_nsec())
            })
        {
            state.finish_unsaved(Some("dest_write_failed"));
            return;
        }
        if let Err(error) = fs::rename(&active.part_path, &active.destination_path) {
            state.finish_unsaved(Some(write_error(&error)));
            return;
        }
        let active = state.active.take().expect("verifying transfer");
        state.saved_export_id = Some(active.export_id);
        state.saved_destination = Some(active.destination_path);
        state.saved_display = Some(active.destination_display);
        state.snapshot.phase = "saved".to_owned();
        state.snapshot.can_reveal = true;
        state.snapshot.verified = true;
    }

    fn snapshot_active_params(&self, generation: u64) -> Option<RunParams> {
        let state = self.lock_state();
        let active = state.active.as_ref()?;
        if !state.owns(generation, "transferring") {
            return None;
        }
        Some(RunParams {
            download_path: active.download_path.clone(),
            size_bytes: active.size_bytes,
            sha256: active.sha256.clone(),
            etag: active.etag.clone(),
            part_path: active.part_path.clone(),
            link_token: active.link_token.clone(),
            stop: active.stop.subscribe(),
        })
    }

    fn record_transport_and_check_relay_pause(
        &self,
        generation: u64,
        transport: &'static str,
    ) -> bool {
        let mut state = self.lock_state();
        if !state.owns(generation, "transferring") {
            return true;
        }
        let active = state.active.as_mut().expect("transferring");
        if active.initial_transport.is_none() {
            active.initial_transport = Some(transport);
            return false;
        }
        active.initial_transport == Some("local") && transport == "relay" && !active.allow_relay
    }

    fn check_pairing_lost(&self, generation: u64, expected: &LinkToken) -> bool {
        let still_valid = self
            .inner
            .opener
            .current_link_token()
            .is_some_and(|current| current.same_as(expected));
        if still_valid {
            return false;
        }
        let mut state = self.lock_state();
        if state.owns(generation, "transferring") || state.owns(generation, "verifying") {
            state.finish_unsaved(None);
        }
        true
    }

    fn mark_paused_if_current(&self, generation: u64, reason: &str, bytes_written: Option<u64>) {
        let mut state = self.lock_state();
        if !state.owns(generation, "transferring") {
            return;
        }
        state.snapshot.phase = "paused".to_owned();
        if let Some(written) = bytes_written {
            state.snapshot.bytes_written = written;
        }
        state.snapshot.pause_reason = Some(reason.to_owned());
        state.snapshot.error_code = None;
    }

    fn fail_and_cleanup(&self, generation: u64, error_code: &str) {
        let mut state = self.lock_state();
        if state.owns(generation, "transferring") || state.owns(generation, "verifying") {
            state.finish_unsaved(Some(error_code));
        }
    }
}

struct RunParams {
    download_path: String,
    size_bytes: u64,
    sha256: String,
    etag: String,
    part_path: PathBuf,
    link_token: LinkToken,
    stop: watch::Receiver<bool>,
}

async fn wait_sleep_start(rx: &mut watch::Receiver<bool>) {
    loop {
        if *rx.borrow() {
            return;
        }
        if rx.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((fs::metadata(a),fs::metadata(b)),(Ok(a),Ok(b)) if (a.dev(),a.ino()) == (b.dev(),b.ino()))
}

fn partial_len(path: &Path) -> u64 {
    fs::symlink_metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .map_or(0, |m| m.len())
}

fn write_error(error: &io::Error) -> &'static str {
    if is_disk_space_io_error(error) {
        "insufficient_device_space"
    } else {
        "dest_write_failed"
    }
}

fn open_part_file(active: &mut ActiveTransfer, start_offset: u64) -> io::Result<File> {
    use rustix::fs::OFlags;
    let part_path = &active.part_path;
    let create = match fs::symlink_metadata(part_path) {
        Ok(meta) if active.owns_file(&meta) => false,
        Ok(_) => return Err(io::Error::other("export partial changed")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => true,
        Err(e) => return Err(e),
    };
    let flags = OFlags::RDWR
        | if create {
            OFlags::CREATE | OFlags::EXCL
        } else {
            OFlags::empty()
        }
        | rustix::fs::OFlags::CLOEXEC
        | rustix::fs::OFlags::NOFOLLOW;
    let mode = rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR;
    let fd =
        rustix::fs::openat(rustix::fs::CWD, part_path, flags, mode).map_err(io::Error::from)?;
    let mut file = File::from(fd);
    let meta = file.metadata()?;
    if create {
        active.part_file = Some(file.try_clone()?);
    }
    if !active.owns_file(&meta) {
        return Err(io::Error::other("export partial changed"));
    }
    if start_offset == 0 {
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
    } else {
        if meta.len() != start_offset {
            return Err(io::Error::other("export partial changed"));
        }
        file.seek(SeekFrom::Start(start_offset))?;
    }
    Ok(file)
}

enum VerifyOutcome {
    Matched(fs::Metadata),
    Mismatched,
    Cancelled,
}

fn hash_and_check_file(
    part_path: &Path,
    expected_size: u64,
    expected_sha: &str,
    stop: &watch::Receiver<bool>,
    #[cfg(test)] on_chunk: Option<&(dyn Fn(u64) + Send + Sync)>,
) -> io::Result<VerifyOutcome> {
    if *stop.borrow() {
        return Ok(VerifyOutcome::Cancelled);
    }
    let fd = rustix::fs::openat(
        rustix::fs::CWD,
        part_path,
        rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NOFOLLOW,
        rustix::fs::Mode::empty(),
    )
    .map_err(io::Error::from)?;
    let mut file = File::from(fd);
    let verified = file.metadata()?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; HASH_READ_BUFFER_BYTES];
    let mut total = 0u64;
    loop {
        if *stop.borrow() {
            return Ok(VerifyOutcome::Cancelled);
        }
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        hasher.update(&buf[..n]);
        #[cfg(test)]
        if let Some(hook) = on_chunk {
            hook(total);
        }
        if *stop.borrow() {
            return Ok(VerifyOutcome::Cancelled);
        }
    }
    if total != expected_size {
        return Ok(VerifyOutcome::Mismatched);
    }
    let digest = encode_hex(&hasher.finalize());
    if digest.eq_ignore_ascii_case(expected_sha) {
        Ok(VerifyOutcome::Matched(verified))
    } else {
        Ok(VerifyOutcome::Mismatched)
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn reserved_part_name(name: &str) -> bool {
    let Some(stem) = name
        .strip_prefix(".solstone-export-")
        .and_then(|s| s.strip_suffix(".part"))
    else {
        return false;
    };
    valid_export_id(stem)
        || stem.rsplit_once('-').is_some_and(|(id, suffix)| {
            valid_export_id(id) && !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
        })
}

fn sibling_part_path(parent: &Path, export_id: &str, generation: u64) -> PathBuf {
    parent.join(format!(".solstone-export-{export_id}-{generation}.part"))
}

/// Discover a preserved regular non-symlink partial file for `export_id` written by
/// a prior daemon process (supporting both generation-suffixed and unsuffixed legacy
/// names). Picks the largest candidate strictly `<= expected_size` and cleans up
/// any stale smaller duplicates for the same `export_id`.
fn discover_existing_part_file(
    parent: &Path,
    export_id: &str,
    expected_size: u64,
    destination: &Path,
) -> Option<(PathBuf, u64)> {
    let exact_legacy = format!(".solstone-export-{export_id}.part");
    let gen_prefix = format!(".solstone-export-{export_id}-");
    let mut best: Option<(PathBuf, u64)> = None;
    let mut extras: Vec<PathBuf> = Vec::new();
    let entries = fs::read_dir(parent).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        let matches = if name_str == exact_legacy {
            true
        } else if let Some(rest) = name_str
            .strip_prefix(&gen_prefix)
            .and_then(|s| s.strip_suffix(".part"))
        {
            !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
        } else {
            false
        };
        if !matches {
            continue;
        }
        let path = entry.path();
        if path == destination || same_file(&path, destination) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.file_type().is_file() || meta.nlink() != 1 {
            continue;
        }
        let len = meta.len();
        if len == 0 || len > expected_size {
            extras.push(path);
            continue;
        }
        match &best {
            Some((_, best_len)) if len <= *best_len => extras.push(path),
            Some((prev_path, _)) => {
                extras.push(prev_path.clone());
                best = Some((path, len));
            }
            None => best = Some((path, len)),
        }
    }
    for stale in extras {
        let _ = fs::remove_file(stale);
    }
    best
}

pub(crate) fn required_device_bytes(remaining_bytes: u64) -> u64 {
    let headroom = (remaining_bytes / 100).clamp(1024 * 1024, 64 * 1024 * 1024);
    remaining_bytes.saturating_add(headroom)
}

fn statvfs_available_bytes(path: &Path) -> Option<u64> {
    let stat = rustix::fs::statvfs(path).ok()?;
    let bytes = (stat.f_bavail as u128).saturating_mul(stat.f_frsize as u128);
    Some(bytes.min(u64::MAX as u128) as u64)
}

fn default_space_probe_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| {
            let tmp = std::env::temp_dir();
            tmp.is_dir().then_some(tmp)
        })
}

fn valid_export_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn valid_sha256_hex(hex: &str) -> bool {
    hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parse_error_code(body: &[u8]) -> Option<String> {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("code")?.as_str().map(str::to_owned))
        .filter(|s| !s.is_empty())
}

fn is_disk_space_io_error(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(28 | 122))
}

fn failed_reply(
    id: Option<String>,
    export_id: Option<String>,
    error_code: &str,
) -> ExportStatusReply {
    ExportStatusReply {
        id,
        export_id,
        phase: "error".to_owned(),
        bytes_written: 0,
        total_bytes: 0,
        destination_display: None,
        pause_reason: None,
        error_code: Some(error_code.to_owned()),
        required_bytes: None,
        available_bytes: None,
        can_reveal: false,
        verified: false,
        platform: PLATFORM,
    }
}

fn serialize_reply(reply: &ExportStatusReply) -> String {
    serde_json::to_string(reply).unwrap_or_else(|_| {
        "{\"phase\":\"error\",\"error_code\":\"serialization_error\",\"platform\":\"linux\"}"
            .to_owned()
    })
}

fn file_uri_for_path(path: &Path) -> String {
    let raw = path.as_os_str().as_encoded_bytes();
    let mut uri = String::from("file://");
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in raw {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            uri.push(b as char);
        } else {
            uri.push('%');
            uri.push(HEX[(b >> 4) as usize] as char);
            uri.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    uri
}

pub(crate) async fn reveal_saved_file(path: &Path) -> bool {
    let uri = file_uri_for_path(path);
    let dbus_result = tokio::time::timeout(FILE_MANAGER_TIMEOUT, async move {
        let connection = zbus::Connection::session().await?;
        let proxy = zbus::Proxy::new(
            &connection,
            "org.freedesktop.FileManager1",
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1",
        )
        .await?;
        let uris = vec![uri];
        proxy.call::<_, _, ()>("ShowItems", &(uris, "")).await
    })
    .await;
    if matches!(dbus_result, Ok(Ok(()))) {
        return true;
    }
    if let Some(parent) = path.parent() {
        let parent = parent.to_path_buf();
        return tokio::task::spawn_blocking(move || open::that(parent).is_ok())
            .await
            .unwrap_or(false);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct ScriptedStream {
        chunks: VecDeque<Result<Vec<u8>, ()>>,
    }

    impl ExportByteStream for ScriptedStream {
        fn next_chunk<'a>(
            &'a mut self,
        ) -> Pin<Box<dyn Future<Output = Result<Option<Vec<u8>>, ()>> + Send + 'a>> {
            let item = self.chunks.pop_front();
            Box::pin(async move {
                match item {
                    Some(Ok(bytes)) => Ok(Some(bytes)),
                    Some(Err(())) => Err(()),
                    None => Ok(None),
                }
            })
        }

        fn read_bounded<'a>(
            &'a mut self,
            max_bytes: usize,
        ) -> Pin<Box<dyn Future<Output = Vec<u8>> + Send + 'a>> {
            let mut out = Vec::new();
            while out.len() < max_bytes {
                match self.chunks.pop_front() {
                    Some(Ok(bytes)) => {
                        let take = bytes.len().min(max_bytes - out.len());
                        out.extend_from_slice(&bytes[..take]);
                    }
                    _ => break,
                }
            }
            Box::pin(async move { out })
        }
    }

    struct ScriptedOpener {
        link: Mutex<Option<LinkToken>>,
        seen_ranges: Mutex<Vec<(Option<String>, Option<String>)>>,
        responses: Mutex<VecDeque<Result<OpenedExportStream, ExportOpenError>>>,
        open_count: AtomicUsize,
    }

    impl ScriptedOpener {
        fn new(responses: Vec<Result<OpenedExportStream, ExportOpenError>>) -> Self {
            Self {
                link: Mutex::new(Some(LinkToken::Test(1))),
                seen_ranges: Mutex::new(Vec::new()),
                responses: Mutex::new(VecDeque::from(responses)),
                open_count: AtomicUsize::new(0),
            }
        }
    }

    impl ExportStreamOpener for ScriptedOpener {
        fn current_link_token(&self) -> Option<LinkToken> {
            self.link.lock().unwrap().clone()
        }

        fn open<'a>(
            &'a self,
            expected_link: &'a LinkToken,
            _download_path: &'a str,
            range_header: Option<String>,
            if_range_header: Option<String>,
        ) -> Pin<Box<dyn Future<Output = Result<OpenedExportStream, ExportOpenError>> + Send + 'a>>
        {
            self.open_count.fetch_add(1, Ordering::AcqRel);
            self.seen_ranges
                .lock()
                .unwrap()
                .push((range_header, if_range_header));
            let current = self.link.lock().unwrap().clone();
            let resp = if !current.as_ref().is_some_and(|c| c.same_as(expected_link)) {
                Err(ExportOpenError::Forbidden)
            } else {
                self.responses
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or(Err(ExportOpenError::TransportUnavailable))
            };
            Box::pin(async move { resp })
        }
    }

    fn sha_hex(bytes: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(bytes);
        encode_hex(&h.finalize())
    }

    async fn wait_for_phase(
        handle: &ExportTransferHandle,
        export_id: &str,
        wanted: &str,
    ) -> serde_json::Value {
        // Long enough for a busy machine. A phase that arrives returns at once.
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while std::time::Instant::now() < deadline {
            let raw =
                handle.status(&serde_json::json!({"id": "st", "export_id": export_id}).to_string());
            let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
            if v["phase"].as_str() == Some(wanted) {
                return v;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let raw =
            handle.status(&serde_json::json!({"id": "st", "export_id": export_id}).to_string());
        panic!("timed out waiting for phase {wanted}; last status: {raw}");
    }

    impl ExportTransferHandle {
        fn worker(&self) -> tokio::task::JoinHandle<()> {
            self.inner.worker.lock().unwrap().take().unwrap()
        }
    }

    async fn finish(worker: tokio::task::JoinHandle<()>) {
        tokio::time::timeout(Duration::from_secs(5), worker)
            .await
            .unwrap()
            .unwrap();
    }

    #[cfg(feature = "full-tests")]
    mod interleavings {
        use super::*;

        fn reply(raw: String) -> serde_json::Value {
            serde_json::from_str(&raw).unwrap()
        }

        fn setup(dest: &Path) -> (ExportTransferHandle, Arc<ScriptedOpener>, String) {
            fs::write(dest, b"original").unwrap();
            let opener = Arc::new(ScriptedOpener::new(vec![]));
            let handle = ExportTransferHandle::with_opener_for_test(
                opener.clone(),
                SleepInhibit::disabled(),
                Arc::new(|_| Some(1 << 24)),
            );
            let req = serde_json::json!({
                "export_id":"exp_race","download_path":"/app/export/api/ready/exp_race/download",
                "size_bytes":7,"sha256":sha_hex(b"archive"),"etag":"\"a\"","destination_path":dest
            })
            .to_string();
            (handle, opener, req)
        }

        fn response(start: usize, bytes: &[u8]) -> OpenedExportStream {
            OpenedExportStream {
                status: if start == 0 { 200 } else { 206 },
                content_length: None,
                content_range: (start > 0).then(|| format!("bytes {start}-6/7")),
                etag: Some("\"a\"".into()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from([Ok(bytes.to_vec())]),
                }),
            }
        }

        // Run a command inside the poll that returns a chunk or EOF, after
        // select has polled its stop branch. A pending poll parks the old reader.
        struct Interleave {
            prefix: Option<Vec<u8>>,
            next: Option<BoxFuture<'static, Result<Option<Vec<u8>>, ()>>>,
        }
        impl ExportByteStream for Interleave {
            fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, ()>> {
                if let Some(bytes) = self.prefix.take() {
                    return Box::pin(async { Ok(Some(bytes)) });
                }
                self.next
                    .take()
                    .unwrap_or_else(|| Box::pin(async { Ok(None) }))
            }
            fn read_bounded(&mut self, _: usize) -> BoxFuture<'_, Vec<u8>> {
                Box::pin(async { self.next_chunk().await.unwrap().unwrap() })
            }
        }

        #[tokio::test]
        async fn immediate_pause_stops_start_and_resume_before_open() {
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join("out.zip");
            let (handle, opener, req) = setup(&dest);
            let part = sibling_part_path(tmp.path(), "exp_race", 1);
            fs::write(&part, b"arc").unwrap();
            opener
                .responses
                .lock()
                .unwrap()
                .push_back(Ok(response(3, b"hive")));
            for first in [true, false] {
                let started = if first {
                    handle.start(&req).await
                } else {
                    handle.resume("{}").await
                };
                assert_eq!(reply(started)["bytes_written"], 3);
                assert_eq!(reply(handle.pause("{}").await)["phase"], "paused");
                finish(handle.worker()).await;
                assert_eq!(opener.open_count.load(Ordering::Acquire), 0);
                assert_eq!(reply(handle.status("{}"))["pause_reason"], "owner");
                assert_eq!(fs::read(&part).unwrap(), b"arc");
                assert_eq!(fs::read(&dest).unwrap(), b"original");
            }
            handle.resume("{}").await;
            finish(handle.worker()).await;
            assert_eq!(fs::read(dest).unwrap(), b"archive");
        }

        #[tokio::test]
        async fn pause_wins_against_selected_chunk_and_final_eof() {
            for eof in [false, true] {
                let tmp = tempfile::tempdir().unwrap();
                let dest = tmp.path().join("out.zip");
                let (handle, opener, req) = setup(&dest);
                let prefix = if eof { &b"archive"[..] } else { b"arc" };
                let mut first = response(0, b"");
                let control = handle.clone();
                first.body = Box::new(Interleave {
                    prefix: Some(prefix.to_vec()),
                    next: Some(Box::pin(async move {
                        assert_eq!(reply(control.pause("{}").await)["phase"], "paused");
                        Ok((!eof).then(|| b"hive".to_vec()))
                    })),
                });
                let start = if eof { 6 } else { 3 };
                opener
                    .responses
                    .lock()
                    .unwrap()
                    .extend([Ok(first), Ok(response(start, &b"archive"[start..]))]);
                handle.start(&req).await;
                finish(handle.worker()).await;
                assert_eq!(reply(handle.status("{}"))["pause_reason"], "owner");
                assert_eq!(fs::read(&dest).unwrap(), b"original");
                assert_eq!(
                    fs::read(sibling_part_path(tmp.path(), "exp_race", 1)).unwrap(),
                    prefix
                );
                handle.resume("{}").await;
                finish(handle.worker()).await;
                let range = if eof { "bytes=6-6" } else { "bytes=3-" };
                assert_eq!(
                    opener.seen_ranges.lock().unwrap()[1],
                    (Some(range.into()), Some("\"a\"".into()))
                );
                assert_eq!(reply(handle.status("{}"))["verified"], true);
                assert_eq!(fs::read(dest).unwrap(), b"archive");
            }
        }

        #[tokio::test]
        async fn old_reader_cannot_remove_resumed_bytes_or_skip_relay_consent() {
            for restart in [false, true] {
                let tmp = tempfile::tempdir().unwrap();
                let dest = tmp.path().join("out.zip");
                let (handle, opener, req) = setup(&dest);
                let (entered, ready) = tokio::sync::oneshot::channel();
                let mut first = response(0, b"");
                first.body = Box::new(Interleave {
                    prefix: Some(b"arc".to_vec()),
                    next: Some(Box::pin(async move {
                        entered.send(()).unwrap();
                        std::future::pending().await
                    })),
                });
                let mut relay = response(3, b"hive");
                relay.transport = "relay";
                let mut confirmed = response(3, b"hive");
                confirmed.transport = "relay";
                opener
                    .responses
                    .lock()
                    .unwrap()
                    .extend([Ok(first), Ok(relay), Ok(confirmed)]);
                handle.start(&req).await;
                let old = handle.worker();
                tokio::time::timeout(Duration::from_secs(5), ready)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(reply(handle.start(&req).await)["bytes_written"], 3);
                let other = req.replace("exp_race", "exp_other");
                assert_eq!(
                    reply(handle.start(&other).await)["error_code"],
                    "export_already_running"
                );
                handle.pause("{}").await;
                let started = if restart {
                    handle.start(&req).await
                } else {
                    handle.resume("{}").await
                };
                assert_eq!(reply(started)["bytes_written"], 3);
                finish(old).await;
                finish(handle.worker()).await;
                assert_eq!(reply(handle.status("{}"))["pause_reason"], "relay_switched");
                assert_eq!(fs::read(&dest).unwrap(), b"original");
                handle.resume("{}").await;
                finish(handle.worker()).await;
                for i in [1, 2] {
                    assert_eq!(
                        opener.seen_ranges.lock().unwrap()[i],
                        (Some("bytes=3-".into()), Some("\"a\"".into()))
                    );
                }
                assert_eq!(reply(handle.status("{}"))["verified"], true);
                assert_eq!(sha_hex(&fs::read(dest).unwrap()), sha_hex(b"archive"));
            }
        }

        #[tokio::test]
        async fn stalled_error_body_stops_on_pause_cancel_and_sleep() {
            for command in ["pause", "cancel", "sleep"] {
                let tmp = tempfile::tempdir().unwrap();
                let dest = tmp.path().join("out.zip");
                let (handle, opener, req) = setup(&dest);
                let mut error = response(0, b"");
                error.status = 410;
                let (entered, ready) = tokio::sync::oneshot::channel();
                error.body = Box::new(Interleave {
                    prefix: None,
                    next: Some(Box::pin(async move {
                        entered.send(()).unwrap();
                        std::future::pending().await
                    })),
                });
                opener.responses.lock().unwrap().push_back(Ok(error));
                handle.start(&req).await;
                tokio::time::timeout(Duration::from_secs(5), ready)
                    .await
                    .unwrap()
                    .unwrap();
                match command {
                    "pause" => {
                        handle.pause("{}").await;
                    }
                    "cancel" => {
                        handle.cancel("{}").await;
                    }
                    _ => handle.inner.sleep.on_prepare_for_sleep(true, || {}).await,
                }
                finish(handle.worker()).await;
                let status = reply(handle.status("{}"));
                match command {
                    "pause" => assert_eq!(status["pause_reason"], "owner"),
                    "cancel" => assert_eq!(status["phase"], "cancelled"),
                    _ => assert_eq!(status["pause_reason"], "sleep"),
                }
                assert_eq!(fs::read(dest).unwrap(), b"original");
            }
        }

        #[tokio::test]
        async fn missing_prefix_resumes_from_zero_and_lost_pairing_discards_partial() {
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join("out.zip");
            let (handle, opener, req) = setup(&dest);
            opener
                .responses
                .lock()
                .unwrap()
                .extend([Ok(response(0, b"arc")), Ok(response(0, b"arc"))]);
            handle.start(&req).await;
            finish(handle.worker()).await;
            assert_eq!(reply(handle.status("{}"))["bytes_written"], 3);
            fs::remove_file(sibling_part_path(tmp.path(), "exp_race", 1)).unwrap();
            assert_eq!(reply(handle.resume("{}").await)["bytes_written"], 0);
            finish(handle.worker()).await;
            assert_eq!(opener.seen_ranges.lock().unwrap()[1], (None, None));
            *opener.link.lock().unwrap() = None;
            handle.resume("{}").await;
            finish(handle.worker()).await;
            assert_eq!(reply(handle.status("{}"))["phase"], "cancelled");
            assert!(!has_any_part_file(tmp.path(), "exp_race"));
            assert_eq!(fs::read(dest).unwrap(), b"original");
        }

        #[tokio::test]
        async fn delayed_cancel_cleanup_cannot_delete_a_recovered_prefix() {
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join("out.zip");
            let (handle, opener, req) = setup(&dest);
            let (entered, ready) = tokio::sync::oneshot::channel();
            let mut first = response(0, b"");
            first.body = Box::new(Interleave {
                prefix: Some(b"old".to_vec()),
                next: Some(Box::pin(async move {
                    entered.send(()).unwrap();
                    std::future::pending().await
                })),
            });
            opener
                .responses
                .lock()
                .unwrap()
                .extend([Ok(first), Ok(response(3, b"hive"))]);
            handle.start(&req).await;
            let old = handle.worker();
            tokio::time::timeout(Duration::from_secs(5), ready)
                .await
                .unwrap()
                .unwrap();
            let part = sibling_part_path(tmp.path(), "exp_race", 1);
            assert_eq!(fs::read(&part).unwrap(), b"old");
            assert_eq!(reply(handle.cancel("{}").await)["phase"], "cancelled");
            assert!(!part.exists());
            fs::write(&part, b"arc").unwrap();
            assert_eq!(reply(handle.start(&req).await)["bytes_written"], 3);
            finish(old).await;
            finish(handle.worker()).await;
            assert_eq!(fs::read(dest).unwrap(), b"archive");
        }

        #[tokio::test]
        async fn reserved_destinations_are_rejected_before_discovery() {
            let tmp = tempfile::tempdir().unwrap();
            let keep = sibling_part_path(tmp.path(), "exp_race", 3);
            fs::write(&keep, b"oversized").unwrap();
            for stem in [
                "exp_race",
                "exp_other-1",
                &format!("{}-123", "z".repeat(128)),
            ] {
                let dest = tmp.path().join(format!(".solstone-export-{stem}.part"));
                let (handle, _, req) = setup(&dest);
                assert_eq!(
                    reply(handle.start(&req).await)["error_code"],
                    "invalid_destination"
                );
                assert_eq!(fs::read(&keep).unwrap(), b"oversized");
                assert_eq!(fs::read(dest).unwrap(), b"original");
            }
        }

        #[tokio::test]
        async fn mismatch_preserves_neighbors_and_allows_similar_names() {
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join(".solstone-export-exp_race.1.part");
            let (handle, opener, req) = setup(&dest);
            let neighbor = tmp.path().join(".solstone-export-exp_race-other.part");
            fs::write(&neighbor, b"neighbor").unwrap();
            opener
                .responses
                .lock()
                .unwrap()
                .extend([Ok(response(0, b"damaged")), Ok(response(0, b"archive"))]);
            handle.start(&req).await;
            finish(handle.worker()).await;
            assert_eq!(
                reply(handle.status("{}"))["error_code"],
                "checksum_mismatch"
            );
            assert_eq!(fs::read(&dest).unwrap(), b"original");
            handle.start(&req).await;
            finish(handle.worker()).await;
            assert_eq!(fs::read(dest).unwrap(), b"archive");
            assert_eq!(fs::read(neighbor).unwrap(), b"neighbor");
        }

        #[tokio::test]
        async fn cancel_reports_unlink_failure_but_accepts_a_missing_file() {
            use std::os::unix::fs::PermissionsExt;
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join("out.zip");
            let (handle, opener, req) = setup(&dest);
            opener
                .responses
                .lock()
                .unwrap()
                .push_back(Ok(response(0, b"arc")));
            handle.start(&req).await;
            finish(handle.worker()).await;
            let part = sibling_part_path(tmp.path(), "exp_race", 1);
            fs::set_permissions(tmp.path(), fs::Permissions::from_mode(0o500)).unwrap();
            let cancelled = reply(handle.cancel("{}").await);
            fs::set_permissions(tmp.path(), fs::Permissions::from_mode(0o700)).unwrap();
            assert_eq!(cancelled["error_code"], "dest_write_failed");
            assert_eq!(cancelled["bytes_written"], 3);
            assert_eq!(fs::read(&part).unwrap(), b"arc");
            handle.start(&req).await;
            fs::remove_file(part).unwrap();
            assert_eq!(reply(handle.cancel("{}").await)["phase"], "cancelled");
            finish(handle.worker()).await;
            assert_eq!(fs::read(dest).unwrap(), b"original");
        }

        #[tokio::test]
        async fn never_publish_or_remove_a_replacement_during_hash() {
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join("out.zip");
            let (handle, opener, req) = setup(&dest);
            let part = sibling_part_path(tmp.path(), "exp_race", 1);
            let swap = part.clone();
            handle.set_verify_chunk_hook(Some(Arc::new(move |_| {
                fs::rename(&swap, swap.with_extension("aside")).unwrap();
                fs::write(&swap, b"changed").unwrap();
            })));
            opener
                .responses
                .lock()
                .unwrap()
                .push_back(Ok(response(0, b"archive")));
            handle.start(&req).await;
            finish(handle.worker()).await;
            assert_eq!(
                reply(handle.status("{}"))["error_code"],
                "dest_write_failed"
            );
            assert_eq!(fs::read(dest).unwrap(), b"original");
            assert_eq!(fs::read(part).unwrap(), b"changed");
        }

        #[tokio::test]
        async fn never_truncate_or_append_to_a_replaced_prefix() {
            for restart in [false, true] {
                let tmp = tempfile::tempdir().unwrap();
                let dest = tmp.path().join("out.zip");
                let (handle, opener, req) = setup(&dest);
                let second = if restart {
                    response(0, b"archive")
                } else {
                    response(3, b"hive")
                };
                opener
                    .responses
                    .lock()
                    .unwrap()
                    .extend([Ok(response(0, b"arc")), Ok(second)]);
                handle.start(&req).await;
                finish(handle.worker()).await;
                let part = sibling_part_path(tmp.path(), "exp_race", 1);
                fs::remove_file(&part).unwrap();
                fs::write(&part, b"new").unwrap();
                if restart {
                    handle.start(&req).await;
                } else {
                    handle.resume("{}").await;
                }
                finish(handle.worker()).await;
                assert_eq!(
                    reply(handle.status("{}"))["error_code"],
                    "dest_write_failed"
                );
                assert_eq!(fs::read(dest).unwrap(), b"original");
                assert_eq!(fs::read(part).unwrap(), b"new");
            }
        }

        #[tokio::test]
        async fn selected_chunk_after_handoff_cannot_write_or_fail_the_new_attempt() {
            for restart in [false, true] {
                let tmp = tempfile::tempdir().unwrap();
                let dest = tmp.path().join("out.zip");
                let (handle, opener, req) = setup(&dest);
                let mut first = response(0, b"");
                let control = handle.clone();
                let again = req.clone();
                first.body = Box::new(Interleave {
                    prefix: Some(b"arc".to_vec()),
                    next: Some(Box::pin(async move {
                        control.pause("{}").await;
                        if restart {
                            control.start(&again).await;
                        } else {
                            control.resume("{}").await;
                        }
                        Ok(Some(if restart {
                            b"overrun".to_vec()
                        } else {
                            b"junk".to_vec()
                        }))
                    })),
                });
                opener
                    .responses
                    .lock()
                    .unwrap()
                    .extend([Ok(first), Ok(response(3, b"hive"))]);
                handle.start(&req).await;
                finish(handle.worker()).await;
                finish(handle.worker()).await;
                assert_eq!(reply(handle.status("{}"))["verified"], true);
                assert_eq!(fs::read(dest).unwrap(), b"archive");
            }
        }
    }

    #[tokio::test]
    async fn full_download_verifies_sha256_and_atomically_replaces_destination() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("solstone-journal-2026-11-26.zip");
        fs::write(&dest, b"preexisting-file-bytes").unwrap();

        let payload: Vec<u8> = (0..(128 * 1024 + 37)).map(|i| (i % 251) as u8).collect();
        let sha = sha_hex(&payload);
        let etag = format!("\"sha256-{sha}\"");

        let opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
            status: 200,
            content_length: None,
            content_range: None,
            etag: Some(etag.clone()),
            transport: "local",
            body: Box::new(ScriptedStream {
                chunks: VecDeque::from(vec![
                    Ok(payload[..65536].to_vec()),
                    Ok(payload[65536..].to_vec()),
                ]),
            }),
        })]));
        let handle = ExportTransferHandle::with_opener_for_test(
            opener,
            SleepInhibit::disabled(),
            Arc::new(|_| Some(500 * 1024 * 1024)),
        );

        let start_req = serde_json::json!({
            "id": "s1",
            "export_id": "exp_full_1",
            "download_path": "/app/export/api/ready/exp_full_1/download",
            "filename": "solstone-journal-2026-11-26.zip",
            "size_bytes": payload.len(),
            "sha256": sha,
            "etag": etag,
            "destination_path": dest.to_string_lossy(),
        })
        .to_string();
        let reply: serde_json::Value =
            serde_json::from_str(&handle.start(&start_req).await).unwrap();
        assert_eq!(reply["phase"], "transferring");

        let done = wait_for_phase(&handle, "exp_full_1", "saved").await;
        assert_eq!(done["verified"], true);
        assert_eq!(done["can_reveal"], true);
        assert_eq!(done["bytes_written"], payload.len() as u64);
        assert_eq!(fs::read(&dest).unwrap(), payload);
        assert!(!has_any_part_file(tmp.path(), "exp_full_1"));
    }

    #[tokio::test]
    async fn resume_uses_range_and_if_range_and_cancel_preserves_preexisting_destination() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("existing.zip");
        fs::write(&dest, b"keep-me-intact").unwrap();

        let payload: Vec<u8> = (0..(192 * 1024 + 13))
            .map(|i| ((i * 7) % 256) as u8)
            .collect();
        let sha = sha_hex(&payload);
        let etag = format!("\"sha256-{sha}\"");
        let split = 65536usize;

        let opener = Arc::new(ScriptedOpener::new(vec![
            Ok(OpenedExportStream {
                status: 200,
                content_length: None,
                content_range: None,
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload[..split].to_vec()), Err(())]),
                }),
            }),
            Ok(OpenedExportStream {
                status: 206,
                content_length: None,
                content_range: Some(format!(
                    "bytes {split}-{}/{}",
                    payload.len() - 1,
                    payload.len()
                )),
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload[split..].to_vec())]),
                }),
            }),
        ]));
        let handle = ExportTransferHandle::with_opener_for_test(
            opener.clone(),
            SleepInhibit::disabled(),
            Arc::new(|_| Some(500 * 1024 * 1024)),
        );

        let start_req = serde_json::json!({
            "id": "s2",
            "export_id": "exp_res_1",
            "download_path": "/app/export/api/ready/exp_res_1/download",
            "size_bytes": payload.len(),
            "sha256": sha,
            "etag": etag,
            "destination_path": dest.to_string_lossy(),
        })
        .to_string();
        let _ = handle.start(&start_req).await;
        let paused = wait_for_phase(&handle, "exp_res_1", "paused").await;
        assert_eq!(paused["pause_reason"], "disconnected");
        assert_eq!(paused["bytes_written"], split as u64);
        assert_eq!(fs::read(&dest).unwrap(), b"keep-me-intact");

        let _ = handle
            .resume(&serde_json::json!({"id": "r1", "export_id": "exp_res_1"}).to_string())
            .await;
        let saved = wait_for_phase(&handle, "exp_res_1", "saved").await;
        assert_eq!(saved["verified"], true);
        assert_eq!(fs::read(&dest).unwrap(), payload);

        let ranges = opener.seen_ranges.lock().unwrap().clone();
        assert_eq!(ranges.len(), 2);
        assert_eq!(ranges[0], (None, None));
        assert_eq!(ranges[1], (Some(format!("bytes={split}-")), Some(etag)));
    }

    #[tokio::test]
    async fn lan_to_relay_switch_pauses_then_resumes_on_owner_confirmation() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("relay.zip");
        let payload: Vec<u8> = (0..(96 * 1024 + 5))
            .map(|i| ((i * 3) % 256) as u8)
            .collect();
        let sha = sha_hex(&payload);
        let etag = format!("\"sha256-{sha}\"");
        let split = 32768usize;

        let opener = Arc::new(ScriptedOpener::new(vec![
            Ok(OpenedExportStream {
                status: 200,
                content_length: None,
                content_range: None,
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload[..split].to_vec()), Err(())]),
                }),
            }),
            Ok(OpenedExportStream {
                status: 206,
                content_length: None,
                content_range: Some(format!(
                    "bytes {split}-{}/{}",
                    payload.len() - 1,
                    payload.len()
                )),
                etag: Some(etag.clone()),
                transport: "relay",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload[split..].to_vec())]),
                }),
            }),
            Ok(OpenedExportStream {
                status: 206,
                content_length: None,
                content_range: Some(format!(
                    "bytes {split}-{}/{}",
                    payload.len() - 1,
                    payload.len()
                )),
                etag: Some(etag.clone()),
                transport: "relay",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload[split..].to_vec())]),
                }),
            }),
        ]));
        let handle = ExportTransferHandle::with_opener_for_test(
            opener,
            SleepInhibit::disabled(),
            Arc::new(|_| Some(500 * 1024 * 1024)),
        );
        let start_req = serde_json::json!({
            "id": "s3",
            "export_id": "exp_relay_1",
            "download_path": "/app/export/api/ready/exp_relay_1/download",
            "size_bytes": payload.len(),
            "sha256": sha,
            "etag": etag,
            "destination_path": dest.to_string_lossy(),
        })
        .to_string();
        let _ = handle.start(&start_req).await;
        let _ = wait_for_phase(&handle, "exp_relay_1", "paused").await;

        let _ = handle
            .resume(&serde_json::json!({"id": "r1", "export_id": "exp_relay_1"}).to_string())
            .await;
        let relay_paused = wait_for_phase(&handle, "exp_relay_1", "paused").await;
        assert_eq!(relay_paused["pause_reason"], "relay_switched");

        let _ = handle
            .resume(&serde_json::json!({"id": "r2", "export_id": "exp_relay_1"}).to_string())
            .await;
        let saved = wait_for_phase(&handle, "exp_relay_1", "saved").await;
        assert_eq!(saved["verified"], true);
        assert_eq!(fs::read(&dest).unwrap(), payload);
    }

    #[tokio::test]
    async fn erasure_410_and_insufficient_space_preserve_preexisting_destination() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("important.zip");
        fs::write(&dest, b"original-archive").unwrap();

        let opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
            status: 410,
            content_length: None,
            content_range: None,
            etag: None,
            transport: "local",
            body: Box::new(ScriptedStream {
                chunks: VecDeque::from(vec![Ok(
                    br#"{"code":"export_invalidated_by_erasure"}"#.to_vec()
                )]),
            }),
        })]));

        // Pre-flight space refusal
        let low_space = ExportTransferHandle::with_opener_for_test(
            opener.clone(),
            SleepInhibit::disabled(),
            Arc::new(|_| Some(1024)),
        );
        let start_req = serde_json::json!({
            "id": "s4",
            "export_id": "exp_err_1",
            "download_path": "/app/export/api/ready/exp_err_1/download",
            "size_bytes": 10 * 1024 * 1024,
            "sha256": "a".repeat(64),
            "etag": "\"e1\"",
            "destination_path": dest.to_string_lossy(),
        })
        .to_string();
        let resp: serde_json::Value =
            serde_json::from_str(&low_space.start(&start_req).await).unwrap();
        assert_eq!(resp["phase"], "error");
        assert_eq!(resp["error_code"], "insufficient_device_space");
        assert_eq!(resp["available_bytes"], 1024);
        assert_eq!(fs::read(&dest).unwrap(), b"original-archive");

        // 410 erasure refusal
        let handle = ExportTransferHandle::with_opener_for_test(
            opener,
            SleepInhibit::disabled(),
            Arc::new(|_| Some(500 * 1024 * 1024)),
        );
        let _ = handle.start(&start_req).await;
        let failed = wait_for_phase(&handle, "exp_err_1", "error").await;
        assert_eq!(failed["error_code"], "export_invalidated_by_erasure");
        assert_eq!(fs::read(&dest).unwrap(), b"original-archive");
        assert!(!has_any_part_file(tmp.path(), "exp_err_1"));
    }

    #[tokio::test]
    async fn resume_206_with_mismatched_etag_resets_part_instead_of_appending() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("etag.zip");
        let payload: Vec<u8> = (0..(64 * 1024 + 19)).map(|i| (i % 241) as u8).collect();
        let sha = sha_hex(&payload);
        let etag = format!("\"sha256-{sha}\"");
        let split = 16384usize;

        let opener = Arc::new(ScriptedOpener::new(vec![
            Ok(OpenedExportStream {
                status: 200,
                content_length: None,
                content_range: None,
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload[..split].to_vec()), Err(())]),
                }),
            }),
            Ok(OpenedExportStream {
                status: 206,
                content_length: None,
                content_range: Some(format!(
                    "bytes {split}-{}/{}",
                    payload.len() - 1,
                    payload.len()
                )),
                etag: Some("\"different-etag\"".to_owned()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(vec![0xee; payload.len() - split])]),
                }),
            }),
            Ok(OpenedExportStream {
                status: 200,
                content_length: None,
                content_range: None,
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload.clone())]),
                }),
            }),
        ]));
        let handle = ExportTransferHandle::with_opener_for_test(
            opener.clone(),
            SleepInhibit::disabled(),
            Arc::new(|_| Some(500 * 1024 * 1024)),
        );
        let start_req = serde_json::json!({
            "id": "se",
            "export_id": "exp_etag_1",
            "download_path": "/app/export/api/ready/exp_etag_1/download",
            "size_bytes": payload.len(),
            "sha256": sha,
            "etag": etag,
            "destination_path": dest.to_string_lossy(),
        })
        .to_string();
        let _ = handle.start(&start_req).await;
        let _ = wait_for_phase(&handle, "exp_etag_1", "paused").await;
        let _ = handle
            .resume(&serde_json::json!({"id": "re", "export_id": "exp_etag_1"}).to_string())
            .await;
        let saved = wait_for_phase(&handle, "exp_etag_1", "saved").await;
        assert_eq!(saved["verified"], true);
        let requests = opener.seen_ranges.lock().unwrap();
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[1].0.as_deref(), Some("bytes=16384-"));
        assert_eq!(requests[2], (None, None));
        assert_eq!(fs::read(&dest).unwrap(), payload);
    }

    #[tokio::test]
    async fn short_range_with_complete_body_leaves_partial_for_resume() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("archive.zip");
        fs::write(&dest, b"previous").unwrap();
        let part = sibling_part_path(tmp.path(), "exp_short", 1);
        fs::write(&part, b"arc").unwrap();
        let opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
            status: 206,
            content_length: None,
            content_range: Some("bytes 3-5/7".into()),
            etag: Some("\"a\"".into()),
            transport: "local",
            body: Box::new(ScriptedStream {
                chunks: VecDeque::from([Ok(b"hive".to_vec())]),
            }),
        })]));
        let handle = ExportTransferHandle::with_opener_for_test(
            opener.clone(),
            SleepInhibit::disabled(),
            Arc::new(|_| Some(500 * 1024 * 1024)),
        );
        let request = serde_json::json!({
            "id":"1","export_id":"exp_short","download_path":"/app/export/api/ready/exp_short/download",
            "size_bytes":7,"sha256":sha_hex(b"archive"),"etag":"\"a\"","destination_path": dest,
        });
        let _ = handle.start(&request.to_string()).await;
        let _ = wait_for_phase(&handle, "exp_short", "paused").await;
        assert_eq!(
            *opener.seen_ranges.lock().unwrap(),
            vec![(Some("bytes=3-".into()), Some("\"a\"".into()))]
        );
        assert_eq!(fs::read(part).unwrap(), b"arc");
        assert_eq!(fs::read(dest).unwrap(), b"previous");
    }

    fn has_any_part_file(dir: &Path, export_id: &str) -> bool {
        let prefix = format!(".solstone-export-{export_id}");
        fs::read_dir(dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".part"))
            })
    }

    #[tokio::test]
    async fn cancel_during_verification_stops_promptly_preserves_destination_and_allows_fresh_save()
    {
        use std::sync::atomic::AtomicU64;

        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("verified-cancel.zip");
        fs::write(&dest, b"keep-original-owner-file").unwrap();

        // 16 MiB payload so verification takes multiple 256 KiB chunks.
        let payload: Vec<u8> = (0..(16 * 1024 * 1024))
            .map(|i| ((i * 29 + (i >> 8)) & 0xff) as u8)
            .collect();
        let sha = sha_hex(&payload);
        let etag = format!("\"sha256-{sha}\"");

        let opener = Arc::new(ScriptedOpener::new(vec![
            Ok(OpenedExportStream {
                status: 200,
                content_length: None,
                content_range: None,
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload.clone())]),
                }),
            }),
            Ok(OpenedExportStream {
                status: 200,
                content_length: None,
                content_range: None,
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload.clone())]),
                }),
            }),
        ]));

        let handle = ExportTransferHandle::with_opener_for_test(
            opener,
            SleepInhibit::disabled(),
            Arc::new(|_| Some(500 * 1024 * 1024)),
        );

        let bytes_hashed_first = Arc::new(AtomicU64::new(0));
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel::<()>();
        let entered_tx = Arc::new(Mutex::new(Some(entered_tx)));
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let release_rx = Arc::new(Mutex::new(release_rx));
        let bytes_ref = Arc::clone(&bytes_hashed_first);
        let entered_ref = Arc::clone(&entered_tx);
        let release_ref = Arc::clone(&release_rx);
        handle.set_verify_chunk_hook(Some(Arc::new(move |total| {
            bytes_ref.store(total, Ordering::Release);
            if let Some(tx) = entered_ref.lock().unwrap().take() {
                let _ = tx.send(());
                let _ = release_ref
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5));
            }
        })));

        let start_req = serde_json::json!({
            "id": "cv1",
            "export_id": "exp_vcan_1",
            "download_path": "/app/export/api/ready/exp_vcan_1/download",
            "size_bytes": payload.len(),
            "sha256": sha,
            "etag": etag,
            "destination_path": dest.to_string_lossy(),
        })
        .to_string();

        let _ = handle.start(&start_req).await;
        // Wait until verification has read the first 256 KiB chunk.
        tokio::time::timeout(Duration::from_secs(10), entered_rx)
            .await
            .expect("verification entered")
            .unwrap();

        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&handle.pause("{}").await).unwrap()["phase"],
            "verifying"
        );
        // Cancel while verification is paused right after byte 262,144.
        let cancelled: serde_json::Value = serde_json::from_str(
            &handle
                .cancel(&serde_json::json!({"id": "c1", "export_id": "exp_vcan_1"}).to_string())
                .await,
        )
        .unwrap();
        assert_eq!(cancelled["phase"], "cancelled");

        // Unblock the hook; cooperative cancellation must exit immediately without reading the 16 MiB file.
        let _ = release_tx.send(());
        finish(handle.worker()).await;
        let hashed = bytes_hashed_first.load(Ordering::Acquire);
        assert!(
            hashed <= 512 * 1024,
            "cancelled verification must stop promptly at <= 512 KiB, read {hashed} bytes"
        );
        assert_eq!(fs::read(&dest).unwrap(), b"keep-original-owner-file");
        assert!(!has_any_part_file(tmp.path(), "exp_vcan_1"));

        // Clear hook and immediately start a fresh save to the exact same destination; must succeed cleanly.
        handle.set_verify_chunk_hook(None);
        let _ = handle.start(&start_req).await;
        let saved = wait_for_phase(&handle, "exp_vcan_1", "saved").await;
        assert_eq!(saved["verified"], true);
        assert_eq!(fs::read(&dest).unwrap(), payload);
        assert!(!has_any_part_file(tmp.path(), "exp_vcan_1"));
    }

    #[tokio::test]
    async fn restart_recovers_on_disk_partial_from_first_and_later_generations_under_tight_space() {
        let payload: Vec<u8> = (0..(16 * 1024 * 1024))
            .map(|i| ((i * 41 + (i >> 7)) & 0xff) as u8)
            .collect();
        let sha = sha_hex(&payload);
        let etag = format!("\"sha256-{sha}\"");
        let split = 12 * 1024 * 1024usize;
        let remaining = (payload.len() - split) as u64; // 4 MiB
        // Tight free space: 5 MiB (4 MiB outstanding + 1 MiB reserve). Fails if full 16 MiB is demanded!
        let tight_free = remaining + 1024 * 1024;

        for (case_label, pre_cancel_first) in [("gen1", false), ("later_gen", true)] {
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join(format!("restart-{case_label}.zip"));
            let export_id = format!("exp_rst_{case_label}");
            let mut streams = Vec::new();
            if pre_cancel_first {
                // Burn generation 1 via a quick pause/cancel so the disconnected partial
                // is written by a later generation (> 1) in the first daemon instance.
                streams.push(Ok(OpenedExportStream {
                    status: 200,
                    content_length: None,
                    content_range: None,
                    etag: Some(etag.clone()),
                    transport: "local",
                    body: Box::new(ScriptedStream {
                        chunks: VecDeque::from(vec![Ok(payload[..64 * 1024].to_vec()), Err(())]),
                    }),
                }));
            }
            streams.push(Ok(OpenedExportStream {
                status: 200,
                content_length: None,
                content_range: None,
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload[..split].to_vec()), Err(())]),
                }),
            }));

            let daemon1_opener = Arc::new(ScriptedOpener::new(streams));
            let daemon1 = ExportTransferHandle::with_opener_for_test(
                daemon1_opener,
                SleepInhibit::disabled(),
                Arc::new(|_| Some(500 * 1024 * 1024)),
            );
            let start_req = serde_json::json!({
                "id": "rs1",
                "export_id": export_id,
                "download_path": format!("/app/export/api/ready/{export_id}/download"),
                "size_bytes": payload.len(),
                "sha256": sha,
                "etag": etag,
                "destination_path": dest.to_string_lossy(),
            })
            .to_string();

            if pre_cancel_first {
                let _ = daemon1.start(&start_req).await;
                let _ = wait_for_phase(&daemon1, &export_id, "paused").await;
                let _ = daemon1
                    .cancel(&serde_json::json!({"id": "c0", "export_id": export_id}).to_string())
                    .await;
            }

            let _ = daemon1.start(&start_req).await;
            let paused = wait_for_phase(&daemon1, &export_id, "paused").await;
            assert_eq!(paused["bytes_written"], split as u64, "case={case_label}");
            drop(daemon1); // Simulate daemon restart: in-memory active state is gone.

            // Fresh daemon manager with only 5 MiB free must discover the 12 MiB on-disk partial,
            // pass preflight (4 MiB remaining + 1 MiB reserve = 5 MiB), resume from bytes=12582912-,
            // verify SHA-256, publish dest, and leave zero .part files behind.
            let daemon2_opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
                status: 206,
                content_length: None,
                content_range: Some(format!(
                    "bytes {split}-{}/{}",
                    payload.len() - 1,
                    payload.len()
                )),
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(payload[split..].to_vec())]),
                }),
            })]));
            let daemon2 = ExportTransferHandle::with_opener_for_test(
                daemon2_opener.clone(),
                SleepInhibit::disabled(),
                Arc::new(move |_| Some(tight_free)),
            );
            // The restored prefix must also be hashed. Wait for the verifier
            // before using the short status deadline for publication.
            let (signal, mut hashed) = watch::channel(0);
            daemon2.set_verify_chunk_hook(Some(Arc::new(move |total| {
                signal.send_replace(total);
            })));
            let resp: serde_json::Value =
                serde_json::from_str(&daemon2.start(&start_req).await).unwrap();
            assert_eq!(resp["phase"], "transferring", "case={case_label}: {resp}");
            assert_eq!(resp["bytes_written"], split as u64, "case={case_label}");

            let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
            while *hashed.borrow_and_update() < payload.len() as u64 {
                let stall = tokio::time::Instant::now() + Duration::from_secs(2);
                let progress = tokio::time::timeout_at(deadline.min(stall), hashed.changed()).await;
                if !matches!(progress, Ok(Ok(()))) {
                    let last = daemon2.status(&start_req);
                    panic!(
                        "verification stalled after {} bytes; last status: {last}",
                        *hashed.borrow()
                    );
                }
            }
            let saved = wait_for_phase(&daemon2, &export_id, "saved").await;
            assert_eq!(saved["verified"], true, "case={case_label}");
            assert_eq!(fs::read(&dest).unwrap(), payload, "case={case_label}");
            assert!(
                !has_any_part_file(tmp.path(), &export_id),
                "case={case_label}"
            );

            let seen = daemon2_opener.seen_ranges.lock().unwrap().clone();
            assert_eq!(seen.len(), 1, "case={case_label}");
            assert_eq!(
                seen[0].0.as_deref(),
                Some(format!("bytes={split}-").as_str()),
                "case={case_label}"
            );
            assert_eq!(
                seen[0].1.as_deref(),
                Some(etag.as_str()),
                "case={case_label}"
            );
        }
    }

    #[tokio::test]
    async fn recovered_full_partial_probes_live_journal_eligibility_and_preserves_destination() {
        use std::sync::atomic::AtomicU64;
        struct CountingStream {
            chunks: VecDeque<Result<Vec<u8>, ()>>,
            body_chunks_read: Arc<AtomicU64>,
            body_bytes_read: Arc<AtomicU64>,
        }
        impl ExportByteStream for CountingStream {
            fn next_chunk<'a>(&'a mut self) -> BoxFuture<'a, Result<Option<Vec<u8>>, ()>> {
                Box::pin(async move {
                    match self.chunks.pop_front() {
                        Some(Ok(bytes)) => {
                            self.body_chunks_read.fetch_add(1, Ordering::SeqCst);
                            self.body_bytes_read
                                .fetch_add(bytes.len() as u64, Ordering::SeqCst);
                            Ok(Some(bytes))
                        }
                        Some(Err(())) => Err(()),
                        None => Ok(None),
                    }
                })
            }

            fn read_bounded<'a>(&'a mut self, max_bytes: usize) -> BoxFuture<'a, Vec<u8>> {
                Box::pin(async move {
                    let mut out = Vec::new();
                    while out.len() < max_bytes {
                        match self.chunks.pop_front() {
                            Some(Ok(bytes)) => {
                                let take = bytes.len().min(max_bytes - out.len());
                                out.extend_from_slice(&bytes[..take]);
                            }
                            _ => break,
                        }
                    }
                    out
                })
            }
        }

        let payload: Vec<u8> = (0usize..(4 * 1024 * 1024))
            .map(|i| ((i.wrapping_mul(37) + 19) % 251) as u8)
            .collect();
        let sha = sha_hex(&payload);
        let etag = format!("\"{sha}\"");
        let sentinel = b"existing-owner-zip-must-be-preserved".to_vec();
        let last_byte = payload.len() - 1;
        let expected_range = format!("bytes={last_byte}-{last_byte}");

        // 1. 206 1-byte matching validator -> verifies local partial & publishes without redownload.
        {
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join("export-206.zip");
            fs::write(&dest, &sentinel).unwrap();
            let export_id = "exp_full_206";
            let part = tmp
                .path()
                .join(format!(".solstone-export-{export_id}-1.part"));
            fs::write(&part, &payload).unwrap();

            let chunks_read = Arc::new(AtomicU64::new(0));
            let bytes_read = Arc::new(AtomicU64::new(0));
            let opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
                status: 206,
                content_length: Some(1),
                content_range: Some(format!("bytes {last_byte}-{last_byte}/{}", payload.len())),
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(CountingStream {
                    chunks: VecDeque::from(vec![Ok(vec![payload[last_byte]])]),
                    body_chunks_read: Arc::clone(&chunks_read),
                    body_bytes_read: Arc::clone(&bytes_read),
                }),
            })]));
            let handle = ExportTransferHandle::with_opener_for_test(
                opener.clone(),
                SleepInhibit::disabled(),
                Arc::new(|_| Some(2 * 1024 * 1024)),
            );
            let req = serde_json::json!({
                "id": "fp-206",
                "export_id": export_id,
                "download_path": format!("/app/export/api/ready/{export_id}/download"),
                "filename": "export-206.zip",
                "size_bytes": payload.len() as u64,
                "sha256": sha,
                "etag": etag,
                "destination_path": dest.to_string_lossy(),
            })
            .to_string();
            let _ = handle.start(&req).await;
            let done = wait_for_phase(&handle, export_id, "saved").await;
            assert_eq!(done["verified"], true);
            assert_eq!(fs::read(&dest).unwrap(), payload);
            assert_eq!(bytes_read.load(Ordering::SeqCst), 1);
            assert!(!has_any_part_file(tmp.path(), export_id));
            let seen = opener.seen_ranges.lock().unwrap().clone();
            assert_eq!(seen.len(), 1);
            assert_eq!(seen[0].0.as_deref(), Some(expected_range.as_str()));
            assert_eq!(seen[0].1.as_deref(), Some(etag.as_str()));
        }

        // 2. 410 erasure & 410 expired -> removes .part, preserves original destination.
        for (case_id, expected_code) in [
            ("exp_full_410_erased", "export_invalidated_by_erasure"),
            ("exp_full_410_expired", "export_expired"),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join(format!("{case_id}.zip"));
            fs::write(&dest, &sentinel).unwrap();
            let part = tmp
                .path()
                .join(format!(".solstone-export-{case_id}-1.part"));
            fs::write(&part, &payload).unwrap();

            let opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
                status: 410,
                content_length: None,
                content_range: None,
                etag: None,
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(
                        format!(r#"{{"code":"{expected_code}"}}"#).into_bytes()
                    )]),
                }),
            })]));
            let handle = ExportTransferHandle::with_opener_for_test(
                opener.clone(),
                SleepInhibit::disabled(),
                Arc::new(|_| Some(2 * 1024 * 1024)),
            );
            let req = serde_json::json!({
                "id": case_id,
                "export_id": case_id,
                "download_path": format!("/app/export/api/ready/{case_id}/download"),
                "filename": format!("{case_id}.zip"),
                "size_bytes": payload.len() as u64,
                "sha256": sha,
                "etag": etag,
                "destination_path": dest.to_string_lossy(),
            })
            .to_string();
            let _ = handle.start(&req).await;
            let err = wait_for_phase(&handle, case_id, "error").await;
            assert_eq!(err["error_code"], expected_code);
            assert_eq!(fs::read(&dest).unwrap(), sentinel);
            assert!(!has_any_part_file(tmp.path(), case_id));
        }

        // 3. Range-ignoring 200 with MATCHING strong ETag: cancels at headers (0 body bytes read)
        //    and validates local partial (valid -> saved; 1 flipped byte -> checksum_mismatch preserving dest).
        for corrupt_local in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let export_id = if corrupt_local {
                "exp_full_200_corrupt"
            } else {
                "exp_full_200_match"
            };
            let dest = tmp.path().join(format!("{export_id}.zip"));
            fs::write(&dest, &sentinel).unwrap();
            let part = tmp
                .path()
                .join(format!(".solstone-export-{export_id}-1.part"));
            let mut local_bytes = payload.clone();
            if corrupt_local {
                local_bytes[0] ^= 0xFF;
            }
            fs::write(&part, &local_bytes).unwrap();

            let chunks_read = Arc::new(AtomicU64::new(0));
            let bytes_read = Arc::new(AtomicU64::new(0));
            let opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
                status: 200,
                content_length: Some(payload.len() as u64),
                content_range: None,
                etag: Some(etag.clone()),
                transport: "local",
                body: Box::new(CountingStream {
                    chunks: VecDeque::from(vec![Ok(payload.clone())]),
                    body_chunks_read: Arc::clone(&chunks_read),
                    body_bytes_read: Arc::clone(&bytes_read),
                }),
            })]));
            let handle = ExportTransferHandle::with_opener_for_test(
                opener,
                SleepInhibit::disabled(),
                Arc::new(|_| Some(2 * 1024 * 1024)),
            );
            let req = serde_json::json!({
                "id": export_id,
                "export_id": export_id,
                "download_path": format!("/app/export/api/ready/{export_id}/download"),
                "filename": format!("{export_id}.zip"),
                "size_bytes": payload.len() as u64,
                "sha256": sha,
                "etag": etag,
                "destination_path": dest.to_string_lossy(),
            })
            .to_string();
            let _ = handle.start(&req).await;
            if corrupt_local {
                let err = wait_for_phase(&handle, export_id, "error").await;
                assert_eq!(err["error_code"], "checksum_mismatch");
                assert_eq!(fs::read(&dest).unwrap(), sentinel);
            } else {
                let done = wait_for_phase(&handle, export_id, "saved").await;
                assert_eq!(done["verified"], true);
                assert_eq!(fs::read(&dest).unwrap(), payload);
            }
            assert_eq!(chunks_read.load(Ordering::SeqCst), 0);
            assert_eq!(bytes_read.load(Ordering::SeqCst), 0);
            assert!(!has_any_part_file(tmp.path(), export_id));
        }

        // 4. Range-ignoring 200 with CHANGED strong ETag, WEAK ETag, or mismatched length ->
        //    0 body bytes read, fails export_copy_unconfirmed, preserves destination.
        for (export_id, server_etag, server_len) in [
            (
                "exp_full_200_changed",
                Some("\"different-etag\"".to_owned()),
                Some(payload.len() as u64),
            ),
            (
                "exp_full_200_weak",
                Some(format!("W/{etag}")),
                Some(payload.len() as u64),
            ),
            (
                "exp_full_200_badlen",
                Some(etag.clone()),
                Some((payload.len() + 17) as u64),
            ),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let dest = tmp.path().join(format!("{export_id}.zip"));
            fs::write(&dest, &sentinel).unwrap();
            let part = tmp
                .path()
                .join(format!(".solstone-export-{export_id}-1.part"));
            fs::write(&part, &payload).unwrap();

            let chunks_read = Arc::new(AtomicU64::new(0));
            let bytes_read = Arc::new(AtomicU64::new(0));
            let opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
                status: 200,
                content_length: server_len,
                content_range: None,
                etag: server_etag,
                transport: "local",
                body: Box::new(CountingStream {
                    chunks: VecDeque::from(vec![Ok(payload.clone())]),
                    body_chunks_read: Arc::clone(&chunks_read),
                    body_bytes_read: Arc::clone(&bytes_read),
                }),
            })]));
            let handle = ExportTransferHandle::with_opener_for_test(
                opener,
                SleepInhibit::disabled(),
                Arc::new(|_| Some(2 * 1024 * 1024)),
            );
            let req = serde_json::json!({
                "id": export_id,
                "export_id": export_id,
                "download_path": format!("/app/export/api/ready/{export_id}/download"),
                "filename": format!("{export_id}.zip"),
                "size_bytes": payload.len() as u64,
                "sha256": sha,
                "etag": etag,
                "destination_path": dest.to_string_lossy(),
            })
            .to_string();
            let _ = handle.start(&req).await;
            let err = wait_for_phase(&handle, export_id, "error").await;
            assert_eq!(err["error_code"], "export_copy_unconfirmed");
            assert_eq!(chunks_read.load(Ordering::SeqCst), 0);
            assert_eq!(bytes_read.load(Ordering::SeqCst), 0);
            assert_eq!(fs::read(&dest).unwrap(), sentinel);
            assert!(!has_any_part_file(tmp.path(), export_id));
        }

        // 5. Range-ignoring 200 with ABSENT ETag + stale local partial -> streams fresh 200 from 0 & saves.
        {
            let tmp = tempfile::tempdir().unwrap();
            let export_id = "exp_full_200_absent";
            let dest = tmp.path().join(format!("{export_id}.zip"));
            fs::write(&dest, &sentinel).unwrap();
            let part = tmp
                .path()
                .join(format!(".solstone-export-{export_id}-1.part"));
            let mut stale = payload.clone();
            stale[0] ^= 0xAA;
            fs::write(&part, &stale).unwrap();

            let bytes_read = Arc::new(AtomicU64::new(0));
            let opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
                status: 200,
                content_length: Some(payload.len() as u64),
                content_range: None,
                etag: None,
                transport: "local",
                body: Box::new(CountingStream {
                    chunks: VecDeque::from(vec![Ok(payload.clone())]),
                    body_chunks_read: Arc::new(AtomicU64::new(0)),
                    body_bytes_read: Arc::clone(&bytes_read),
                }),
            })]));
            let handle = ExportTransferHandle::with_opener_for_test(
                opener,
                SleepInhibit::disabled(),
                Arc::new(|_| Some(2 * 1024 * 1024)),
            );
            let req = serde_json::json!({
                "id": export_id,
                "export_id": export_id,
                "download_path": format!("/app/export/api/ready/{export_id}/download"),
                "filename": format!("{export_id}.zip"),
                "size_bytes": payload.len() as u64,
                "sha256": sha,
                "etag": etag,
                "destination_path": dest.to_string_lossy(),
            })
            .to_string();
            let _ = handle.start(&req).await;
            let done = wait_for_phase(&handle, export_id, "saved").await;
            assert_eq!(done["verified"], true);
            assert_eq!(bytes_read.load(Ordering::SeqCst), payload.len() as u64);
            assert_eq!(fs::read(&dest).unwrap(), payload);
            assert!(!has_any_part_file(tmp.path(), export_id));
        }

        // 6. 206 probe with mismatched/weak ETag -> fails export_copy_unconfirmed, preserves dest.
        {
            let tmp = tempfile::tempdir().unwrap();
            let export_id = "exp_full_206_badetag";
            let dest = tmp.path().join(format!("{export_id}.zip"));
            fs::write(&dest, &sentinel).unwrap();
            let part = tmp
                .path()
                .join(format!(".solstone-export-{export_id}-1.part"));
            fs::write(&part, &payload).unwrap();

            let opener = Arc::new(ScriptedOpener::new(vec![Ok(OpenedExportStream {
                status: 206,
                content_length: Some(1),
                content_range: Some(format!("bytes {last_byte}-{last_byte}/{}", payload.len())),
                etag: Some("\"other-etag\"".to_owned()),
                transport: "local",
                body: Box::new(ScriptedStream {
                    chunks: VecDeque::from(vec![Ok(vec![payload[last_byte]])]),
                }),
            })]));
            let handle = ExportTransferHandle::with_opener_for_test(
                opener,
                SleepInhibit::disabled(),
                Arc::new(|_| Some(2 * 1024 * 1024)),
            );
            let req = serde_json::json!({
                "id": export_id,
                "export_id": export_id,
                "download_path": format!("/app/export/api/ready/{export_id}/download"),
                "filename": format!("{export_id}.zip"),
                "size_bytes": payload.len() as u64,
                "sha256": sha,
                "etag": etag,
                "destination_path": dest.to_string_lossy(),
            })
            .to_string();
            let _ = handle.start(&req).await;
            let err = wait_for_phase(&handle, export_id, "error").await;
            assert_eq!(err["error_code"], "export_copy_unconfirmed");
            assert_eq!(fs::read(&dest).unwrap(), sentinel);
            assert!(!has_any_part_file(tmp.path(), export_id));
        }
    }

    #[test]
    fn device_space_probe_reports_positive_free_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let handle = ExportTransferHandle::default();
        let raw = handle.device_space(
            &serde_json::json!({
                "id": "sp1",
                "destination_path": tmp.path().to_string_lossy(),
            })
            .to_string(),
        );
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["id"], "sp1");
        assert_eq!(v["platform"], "linux");
        assert!(v["free_bytes"].as_u64().unwrap_or(0) > 0);
    }
}
