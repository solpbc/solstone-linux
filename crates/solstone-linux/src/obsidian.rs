// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The Obsidian vault source on Linux: the shared engine run as a background task,
//! delivering over the app's paired upload path as the `obsidian` source.

pub use solstone_vault::{Attention, FoundVault, Refusal, State, Status};

use crate::upload::{CapturedAssociation, UploadClient, UploadResult};
use serde::{Deserialize, Serialize};
use solstone_folder_sync::worker::Journal as FolderJournal;
use solstone_folder_sync::worker::{
    self as folder_worker, CapabilityCache, CheckSchedule, Event, Wake,
};
use solstone_folder_sync::worker::{BoxFuture, Capability};
use solstone_vault::{Answer, Delivery, Engine, ListedVault, Phase, ScanOutcome, SystemClock};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, watch};

pub const SOURCE: &str = "obsidian";
pub const CAPABILITY: &str = "obsidian_notes";
pub(crate) const INVALID_REASON: &str = "obsidian_note_invalid";

const TICK: Duration = Duration::from_secs(2);
const IDLE_WAIT: Duration = Duration::from_secs(3600);
/// Between tries to save that the source is off.
const OFF_RETRY: Duration = Duration::from_secs(30);
const CAPABILITY_RETRY: Duration = Duration::from_secs(30);
const VAULT_CHECK_RETRY: Duration = Duration::from_secs(30);
const CLOSE_BATCH: usize = 500;
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// What the app says about the source to its window.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ObsidianDocument {
    pub v: u32,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<Refusal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_chosen_vault: Option<bool>,
    /// A choice the owner made here isn't saved yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub choice_unsaved: bool,
    /// True when the unsaved choice is being retried automatically (turn off).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub save_retrying: bool,
}

impl ObsidianDocument {
    fn new(
        status: Status,
        refusal: Option<Refusal>,
        has_chosen_vault: Option<bool>,
        choice_unsaved: bool,
        save_retrying: bool,
    ) -> Self {
        Self {
            v: 1,
            status,
            refusal,
            has_chosen_vault,
            choice_unsaved,
            save_retrying,
        }
    }

    fn encoded(&self) -> String {
        serde_json::to_string(self).expect("a status document always serializes")
    }
}

pub fn decode_document(text: &str) -> Option<ObsidianDocument> {
    serde_json::from_str(text)
        .ok()
        .filter(|doc: &ObsidianDocument| doc.v == 1)
}

fn off_status() -> Status {
    Status {
        state: State::Off,
        vault: None,
        warning: None,
        last_checked_ms: None,
        waiting: 0,
        sealed_waiting: 0,
        first_sync: None,
        not_on_device: 0,
        too_large: 0,
        aside_count: 0,
        attention: None,
    }
}

fn storage_attention_status(vault: Option<String>) -> Status {
    Status {
        state: State::NeedsAttention,
        vault,
        warning: None,
        last_checked_ms: None,
        waiting: 0,
        sealed_waiting: 0,
        first_sync: None,
        not_on_device: 0,
        too_large: 0,
        aside_count: 0,
        attention: Some(solstone_vault::Attention::Storage),
    }
}

/// Inspect `<root>/source.json` when `Engine::open` failed.
/// Returns `Some(vault_name)` when the source was configured/enabled or the file
/// is unreadable/corrupt (meaning `Attention::Storage` must be surfaced rather
/// than a silent `State::Off`). Returns `None` when no `source.json` exists or
/// it parses cleanly with `enabled: false`.
fn source_json_needs_storage_attention(root: &std::path::Path) -> Option<Option<String>> {
    let path = root.join("source.json");
    match std::fs::symlink_metadata(&path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => return Some(None),
        Ok(_) => {}
    }
    let Ok(bytes) = std::fs::read(&path) else {
        return Some(None);
    };
    #[derive(Deserialize)]
    struct StrictSourceState {
        enabled: bool,
        #[serde(default)]
        vault_root: Option<String>,
        #[allow(dead_code)]
        #[serde(default)]
        vault_name: Option<String>,
        #[allow(dead_code)]
        phase: Phase,
    }
    let Ok(parsed) = serde_json::from_slice::<StrictSourceState>(&bytes) else {
        return Some(None);
    };
    if !parsed.enabled {
        return None;
    }
    let vault = parsed
        .vault_root
        .as_deref()
        .and_then(|p| std::path::Path::new(p).file_name())
        .and_then(|n| n.to_str())
        .map(str::to_owned);
    Some(vault)
}

fn disable_source_json_on_disk(root: &std::path::Path) -> std::io::Result<()> {
    let path = root.join("source.json");
    let existing = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| value.as_object().cloned());
    let vault_root = existing
        .as_ref()
        .and_then(|map| map.get("vault_root"))
        .and_then(|value| value.as_str())
        .map(str::to_owned);
    let vault_name = existing
        .as_ref()
        .and_then(|map| map.get("vault_name"))
        .and_then(|value| value.as_str())
        .map(str::to_owned);
    let phase = existing
        .as_ref()
        .and_then(|map| map.get("phase"))
        .and_then(|value| serde_json::from_value::<Phase>(value.clone()).ok())
        .unwrap_or(Phase::Checking);
    let doc = serde_json::json!({
        "enabled": false,
        "vault_root": vault_root,
        "vault_name": vault_name,
        "phase": phase,
    });
    std::fs::create_dir_all(root)?;
    let bytes = serde_json::to_vec(&doc).map_err(std::io::Error::other)?;
    crate::private_file::atomic_write_bytes(&path, &bytes)
        .map_err(|err| std::io::Error::other(err.to_string()))
}

/// The vaults Obsidian itself lists on this computer.
pub fn found_vaults() -> Vec<FoundVault> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    solstone_vault::found_vaults(&solstone_vault::linux_candidates(&home))
}

const DISCOVERY_DISMISSED_FILE: &str = "obsidian-discovery-dismissed.json";

#[derive(Deserialize)]
struct PersistedSourceState {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    vault_root: Option<String>,
}

fn read_persisted_source_state(base_dir: &std::path::Path) -> Option<PersistedSourceState> {
    let bytes = std::fs::read(base_dir.join("obsidian").join("source.json")).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Whether Obsidian is enabled on disk (`<base_dir>/obsidian/source.json`),
/// matching `crate::obsidian::start`. Used while the daemon is not answering.
#[must_use]
pub fn configured_on_disk(base_dir: &std::path::Path) -> bool {
    read_persisted_source_state(base_dir).is_some_and(|state| state.enabled)
}

/// Whether the owner has ever chosen an Obsidian vault on this computer, even
/// if Obsidian is currently turned off (since `turn_off` keeps `vault_root`).
#[must_use]
pub fn has_chosen_vault_on_disk(base_dir: &std::path::Path) -> bool {
    read_persisted_source_state(base_dir).is_some_and(|state| {
        state
            .vault_root
            .as_deref()
            .is_some_and(|root| !root.trim().is_empty())
    })
}

/// Whether the owner has dismissed the Home Obsidian discovery card locally.
#[must_use]
pub fn discovery_dismissed(state_dir: &std::path::Path) -> bool {
    std::fs::read(state_dir.join(DISCOVERY_DISMISSED_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|val| val["dismissed"] == true)
}

/// Persist dismissal of the Home Obsidian discovery card atomically.
pub fn dismiss_discovery(state_dir: &std::path::Path) -> std::io::Result<()> {
    crate::private_file::ensure_private_directory(state_dir)
        .map_err(|err| std::io::Error::other(err.to_string()))?;
    let bytes = serde_json::to_vec(&serde_json::json!({ "v": 1, "dismissed": true }))
        .map_err(std::io::Error::other)?;
    crate::private_file::atomic_write_bytes(&state_dir.join(DISCOVERY_DISMISSED_FILE), &bytes)
        .map_err(|err| std::io::Error::other(err.to_string()))
}

pub(crate) enum VaultList {
    Listed(Vec<ListedVault>),
    Unavailable,
}

/// The journal, as far as the source needs it.
pub(crate) trait Transport:
    FolderJournal<Upload = Delivery, Reply = Option<Answer>>
{
    fn vault_list(&self) -> BoxFuture<'_, VaultList>;
}

/// The real journal over the paired upload path.
struct LinkTransport {
    client: Arc<UploadClient>,
    asked: Mutex<Option<CapturedAssociation>>,
}

impl FolderJournal for LinkTransport {
    type Upload = Delivery;
    type Reply = Option<Answer>;

    fn capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            *self.asked.lock().unwrap_or_else(|p| p.into_inner()) =
                Some(self.client.capture_association());
            let Some(capability) = self.client.capability() else {
                return Capability::Unknown;
            };
            match capability.system_capabilities().await {
                Ok(listed) if listed.iter().any(|name| name == CAPABILITY) => Capability::Supported,
                Ok(_) => Capability::NotListed,
                Err(_) => Capability::Unknown,
            }
        })
    }

    fn deliver<'a>(&'a self, delivery: &'a Delivery) -> BoxFuture<'a, Option<Answer>> {
        Box::pin(async move {
            if !self.client.has_capability() || self.client.is_revoked() {
                return None;
            }
            let result = self
                .client
                .upload_source_segment(
                    &delivery.window.day,
                    &delivery.window.segment,
                    std::slice::from_ref(&delivery.path),
                    None,
                    Some(SOURCE),
                )
                .await;
            Some(answer_for(&result))
        })
    }

    fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            self.asked
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .is_some_and(|asked| self.client.association_is_current(asked))
        })
    }
}

impl Transport for LinkTransport {
    fn vault_list(&self) -> BoxFuture<'_, VaultList> {
        Box::pin(async move {
            let Some(capability) = self.client.capability() else {
                return VaultList::Unavailable;
            };
            use crate::private_link::LinkOutcome;
            match capability.obsidian_vaults().await {
                LinkOutcome::Success { status, body } if status == reqwest::StatusCode::OK => {
                    parse_vault_list(&body).map_or(VaultList::Unavailable, VaultList::Listed)
                }
                // An older journal without the route: no vault is known from elsewhere.
                LinkOutcome::LocalRejected { status }
                    if status == reqwest::StatusCode::NOT_FOUND =>
                {
                    VaultList::Listed(Vec::new())
                }
                _ => VaultList::Unavailable,
            }
        })
    }
}

/// How the app takes what the upload client got back.
pub(crate) fn answer_for(result: &UploadResult) -> Answer {
    // An answer from a journal no longer paired means nothing to the current one.
    if result.stale_capability {
        return Answer::Retry;
    }
    if result.success {
        return Answer::Delivered;
    }
    Answer::from_reply(None, result.reason_code.as_deref())
}

pub(crate) fn parse_vault_list(body: &[u8]) -> Option<Vec<ListedVault>> {
    #[derive(Deserialize)]
    struct Listing {
        vaults: Vec<ListedVault>,
    }
    serde_json::from_slice::<Listing>(body)
        .ok()
        .map(|listing| listing.vaults)
}

enum Command {
    TurnOn {
        path: String,
        reply: oneshot::Sender<ObsidianDocument>,
    },
    TurnOff(oneshot::Sender<ObsidianDocument>),
    Continue(oneshot::Sender<ObsidianDocument>),
    Cancel(oneshot::Sender<ObsidianDocument>),
    TryAgain(oneshot::Sender<ObsidianDocument>),
}

/// The running source, as the rest of the app talks to it. Default is a source
/// that is not available.
#[derive(Clone, Default)]
pub struct ObsidianHandle {
    inner: Option<Arc<HandleInner>>,
}

struct HandleInner {
    commands: mpsc::Sender<Command>,
    status: Arc<Mutex<Status>>,
    holds_back: Arc<AtomicBool>,
    has_chosen_vault: Arc<Mutex<Option<bool>>>,
    choice_unsaved: Arc<AtomicBool>,
    save_retrying: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    cancel_notify: Arc<tokio::sync::Notify>,
    stop: Arc<AtomicBool>,
    stop_notify: Arc<tokio::sync::Notify>,
    wake: Arc<Wake>,
}

impl ObsidianHandle {
    /// Something is kept here that [`Self::sealed_waiting`] leaves out.
    #[must_use]
    pub fn holds_back(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|inner| inner.holds_back.load(Ordering::Acquire))
    }

    /// A note or window file was set aside as refused or skipped as too large.
    #[must_use]
    pub fn has_refused(&self) -> bool {
        let Some(inner) = &self.inner else {
            return false;
        };
        let status = inner.status.lock().unwrap_or_else(|p| p.into_inner());
        status.state != State::Off && (status.aside_count > 0 || status.too_large > 0)
    }

    #[cfg(test)]
    pub(crate) fn with_status(status: Status) -> Self {
        let (commands, _rx) = mpsc::channel(1);
        Self {
            inner: Some(Arc::new(HandleInner {
                commands,
                status: Arc::new(Mutex::new(status)),
                holds_back: Arc::new(AtomicBool::new(false)),
                has_chosen_vault: Arc::new(Mutex::new(None)),
                choice_unsaved: Arc::new(AtomicBool::new(false)),
                save_retrying: Arc::new(AtomicBool::new(false)),
                cancel: Arc::new(AtomicBool::new(false)),
                cancel_notify: Arc::new(tokio::sync::Notify::new()),
                stop: Arc::new(AtomicBool::new(false)),
                stop_notify: Arc::new(tokio::sync::Notify::new()),
                wake: Arc::new(Wake::default()),
            })),
        }
    }

    /// Files queued to go in.
    #[must_use]
    pub fn sealed_waiting(&self) -> u64 {
        let Some(inner) = &self.inner else {
            return 0;
        };
        inner
            .status
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .sealed_waiting
    }

    pub fn state_json(&self) -> String {
        let (status, has_chosen_vault) = self.inner.as_ref().map_or_else(
            || (off_status(), None),
            |inner| {
                let status = inner
                    .status
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone();
                let has_chosen_vault = *inner
                    .has_chosen_vault
                    .lock()
                    .unwrap_or_else(|p| p.into_inner());
                (status, has_chosen_vault)
            },
        );
        let choice_unsaved = self
            .inner
            .as_ref()
            .is_some_and(|inner| inner.choice_unsaved.load(Ordering::Acquire));
        let save_retrying = self
            .inner
            .as_ref()
            .is_some_and(|inner| inner.save_retrying.load(Ordering::Acquire));
        ObsidianDocument::new(
            status,
            None,
            has_chosen_vault,
            choice_unsaved,
            save_retrying,
        )
        .encoded()
    }

    async fn call(
        &self,
        build: impl FnOnce(oneshot::Sender<ObsidianDocument>) -> Command,
    ) -> String {
        let Some(inner) = &self.inner else {
            return self.state_json();
        };
        let (reply, answer) = oneshot::channel();
        if inner.commands.send(build(reply)).await.is_err() {
            return self.state_json();
        }
        match answer.await {
            Ok(document) => document.encoded(),
            Err(_) => self.state_json(),
        }
    }

    pub async fn turn_on(&self, path: String) -> String {
        self.call(|reply| Command::TurnOn { path, reply }).await
    }

    pub async fn turn_off(&self) -> String {
        if let Some(inner) = &self.inner {
            inner.cancel.store(true, Ordering::Release);
            inner.cancel_notify.notify_one();
        }
        self.call(Command::TurnOff).await
    }

    pub async fn continue_warning(&self) -> String {
        self.call(Command::Continue).await
    }

    pub async fn cancel_warning(&self) -> String {
        self.call(Command::Cancel).await
    }

    pub async fn try_again(&self) -> String {
        self.call(Command::TryAgain).await
    }

    /// The owner paired a journal: the vault's current notes go to it once, as
    /// their first send. Returns at once; the source does it with its own work,
    /// before it scans again.
    pub fn restart_send(&self) {
        let Some(inner) = &self.inner else { return };
        // A scan under way stops early, so the restart isn't kept waiting.
        inner.cancel.store(true, Ordering::Release);
        inner.wake.restart();
    }

    /// Stop the source and wait for it to save what it holds.
    pub(crate) async fn shutdown(&self, task: tokio::task::JoinHandle<()>) {
        let Some(inner) = &self.inner else {
            return;
        };
        inner.cancel.store(true, Ordering::Release);
        inner.cancel_notify.notify_one();
        inner.stop.store(true, Ordering::Release);
        inner.stop_notify.notify_one();
        let _ = tokio::time::timeout(SHUTDOWN_TIMEOUT, task).await;
    }
}

/// Start the source's background task. A failure to open leaves the rest of the app
/// running, with this source unavailable.
pub(crate) fn start(
    runtime: &tokio::runtime::Runtime,
    root: PathBuf,
    client: Arc<UploadClient>,
    paused: watch::Receiver<crate::observer::StateSnapshot>,
    state_dir: PathBuf,
) -> (ObsidianHandle, Option<tokio::task::JoinHandle<()>>) {
    let transport = LinkTransport {
        client,
        asked: Mutex::new(None),
    };
    let (handle, mut worker) = spawnable_with_paths(
        None,
        transport,
        paused,
        Some((root.clone(), state_dir.clone())),
    );
    // The first read of what's held can be long, so it happens with the source's
    // own work, never in the way of the app starting or of the window.
    let task = runtime.spawn(async move {
        let open_root = root.clone();
        let open_state_dir = state_dir.clone();
        match tokio::task::spawn_blocking(move || {
            Engine::open(open_root, Arc::new(SystemClock)).map(|mut engine| {
                crate::source_intake::attach_vault(&mut engine, open_state_dir);
                engine
            })
        })
        .await
        {
            Ok(Ok(engine)) => {
                worker.engine = Some(engine);
                worker.publish();
            }
            Ok(Err(error)) => {
                tracing::warn!(%error, "Obsidian vault source failed to open");
                if let Some(vault) = source_json_needs_storage_attention(&root) {
                    *worker.status.lock().unwrap_or_else(|p| p.into_inner()) =
                        storage_attention_status(vault);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "Obsidian vault source failed to open");
                if let Some(vault) = source_json_needs_storage_attention(&root) {
                    *worker.status.lock().unwrap_or_else(|p| p.into_inner()) =
                        storage_attention_status(vault);
                }
            }
        }
        // Keep the worker alive even when Engine::open failed so TryAgain, TurnOn,
        // and TurnOff remain responsive without restarting the daemon.
        worker.run().await;
    });
    (handle, Some(task))
}

#[cfg(test)]
fn spawnable<T: Transport>(
    engine: Option<Engine>,
    transport: T,
    paused: watch::Receiver<crate::observer::StateSnapshot>,
) -> (ObsidianHandle, Worker<T>) {
    spawnable_with_paths(engine, transport, paused, None)
}

fn spawnable_with_paths<T: Transport>(
    engine: Option<Engine>,
    transport: T,
    paused: watch::Receiver<crate::observer::StateSnapshot>,
    open_paths: Option<(PathBuf, PathBuf)>,
) -> (ObsidianHandle, Worker<T>) {
    let (commands, receiver) = mpsc::channel(8);
    let initial = engine
        .as_ref()
        .map_or_else(off_status, |engine| engine.status(false, None));
    let initial_chosen = engine.as_ref().map(Engine::has_chosen_vault);
    let status = Arc::new(Mutex::new(initial));
    let holds_back = Arc::new(AtomicBool::new(false));
    let has_chosen_vault = Arc::new(Mutex::new(initial_chosen));
    let choice_unsaved = Arc::new(AtomicBool::new(false));
    let save_retrying = Arc::new(AtomicBool::new(false));
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_notify = Arc::new(tokio::sync::Notify::new());
    let stop = Arc::new(AtomicBool::new(false));
    let stop_notify = Arc::new(tokio::sync::Notify::new());
    let wake = Arc::new(Wake::default());
    let handle = ObsidianHandle {
        inner: Some(Arc::new(HandleInner {
            commands,
            status: Arc::clone(&status),
            holds_back: Arc::clone(&holds_back),
            has_chosen_vault: Arc::clone(&has_chosen_vault),
            choice_unsaved: Arc::clone(&choice_unsaved),
            save_retrying: Arc::clone(&save_retrying),
            cancel: Arc::clone(&cancel),
            cancel_notify: Arc::clone(&cancel_notify),
            stop: Arc::clone(&stop),
            stop_notify: Arc::clone(&stop_notify),
            wake: Arc::clone(&wake),
        })),
    };
    let worker = Worker {
        engine,
        open_paths,
        transport,
        status,
        holds_back,
        has_chosen_vault,
        choice_unsaved,
        save_retrying,
        off_unsaved: false,
        paused,
        commands: receiver,
        cancel,
        cancel_notify,
        stop,
        stop_notify,
        wake,
        next_scan: CheckSchedule::default(),
        next_vault_check: CheckSchedule::default(),
        capability: CapabilityCache::default(),
        was_paused: false,
        last_scan_ok: true,
        #[cfg(test)]
        publish_count: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        #[cfg(test)]
        close_dispatch_count: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
    };
    (handle, worker)
}

struct Worker<T: Transport> {
    engine: Option<Engine>,
    open_paths: Option<(PathBuf, PathBuf)>,
    transport: T,
    status: Arc<Mutex<Status>>,
    holds_back: Arc<AtomicBool>,
    has_chosen_vault: Arc<Mutex<Option<bool>>>,
    /// The owner's last choice couldn't be saved.
    choice_unsaved: Arc<AtomicBool>,
    /// True when the unsaved choice is being retried automatically.
    save_retrying: Arc<AtomicBool>,
    /// That choice was to turn the source off, which is tried again.
    off_unsaved: bool,
    paused: watch::Receiver<crate::observer::StateSnapshot>,
    commands: mpsc::Receiver<Command>,
    cancel: Arc<AtomicBool>,
    cancel_notify: Arc<tokio::sync::Notify>,
    stop: Arc<AtomicBool>,
    stop_notify: Arc<tokio::sync::Notify>,
    wake: Arc<Wake>,
    next_scan: CheckSchedule,
    next_vault_check: CheckSchedule,
    capability: CapabilityCache,
    was_paused: bool,
    last_scan_ok: bool,
    #[cfg(test)]
    publish_count: Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(test)]
    close_dispatch_count: Arc<std::sync::atomic::AtomicUsize>,
}

impl<T: Transport> Worker<T> {
    /// Run the engine off the async runtime.
    async fn with_engine<R: Send + 'static>(
        &mut self,
        call: impl FnOnce(&mut Engine) -> R + Send + 'static,
    ) -> Option<R> {
        match folder_worker::with_state(&mut self.engine, call).await {
            Ok(result) => result,
            Err(error) => {
                tracing::error!(%error, "Obsidian vault source stopped");
                None
            }
        }
    }

    fn paused(&self) -> bool {
        self.paused.borrow().paused
    }

    async fn try_open_engine(&mut self) -> bool {
        if self.engine.is_some() {
            return true;
        }
        let Some((root, state_dir)) = self.open_paths.clone() else {
            return false;
        };
        let open_root = root.clone();
        match tokio::task::spawn_blocking(move || {
            Engine::open(open_root, Arc::new(SystemClock)).map(|mut engine| {
                crate::source_intake::attach_vault(&mut engine, state_dir);
                engine
            })
        })
        .await
        {
            Ok(Ok(engine)) => {
                self.engine = Some(engine);
                if self.off_unsaved {
                    self.turn_off().await;
                }
                self.publish();
                true
            }
            Ok(Err(error)) => {
                tracing::warn!(%error, "Obsidian vault source failed to reopen");
                let vault = source_json_needs_storage_attention(&root).flatten();
                *self.status.lock().unwrap_or_else(|p| p.into_inner()) =
                    storage_attention_status(vault);
                false
            }
            Err(error) => {
                tracing::warn!(%error, "Obsidian vault source failed to reopen");
                let vault = source_json_needs_storage_attention(&root).flatten();
                *self.status.lock().unwrap_or_else(|p| p.into_inner()) =
                    storage_attention_status(vault);
                false
            }
        }
    }

    async fn run(mut self) {
        loop {
            if self.stop.load(Ordering::Acquire) {
                break;
            }
            self.restart_if_asked().await;
            while let Ok(command) = self.commands.try_recv() {
                self.handle(command).await;
            }
            if self.off_unsaved {
                self.turn_off().await;
            }
            let busy = self.step().await;
            self.publish();
            if self.stop.load(Ordering::Acquire) {
                break;
            }
            let wait = if busy {
                Duration::ZERO
            } else if self.off_unsaved {
                OFF_RETRY
            } else if self.engine.as_ref().is_none_or(|e| !e.is_on()) {
                IDLE_WAIT
            } else {
                TICK
            };
            tokio::select! {
                () = self.stop_notify.notified() => break,
                event = folder_worker::wait(&mut self.commands, &self.wake, wait) => match event {
                    Event::Command(command) => self.handle(command).await,
                    Event::Closed => break,
                    Event::Wake => {}
                },
            }
        }
        // Turning the source off while a send was running still counts.
        while let Ok(command) = self.commands.try_recv() {
            self.off_unsaved |= matches!(command, Command::TurnOff(_));
        }
        if self.off_unsaved {
            self.turn_off().await;
        }
        if let Some(mut engine) = self.engine.take() {
            let _ = tokio::task::spawn_blocking(move || engine.flush()).await;
        }
    }

    fn publish(&self) {
        let Some(engine) = &self.engine else { return };
        #[cfg(test)]
        self.publish_count.fetch_add(1, Ordering::AcqRel);
        let mut status = engine.status(self.paused(), self.capability.listed());
        // Nothing is queued until the vault check is done and answered.
        let before_first_send = matches!(status.state, State::Checking | State::Confirm);
        // The vault check waits for a journal that takes notes.
        if status.state == State::Checking && self.capability.listed() == Some(false) {
            status.state = State::WaitingForJournalUpdate;
        }
        // Files kept here that `sealed_waiting` leaves out can't go in yet. Until
        // the vault check is answered, the whole vault is still kept here.
        let held = status.state != State::Off
            && status.sealed_waiting == 0
            && (before_first_send || engine.sealed_files() > 0);
        self.holds_back.store(held, Ordering::Release);
        *self.status.lock().unwrap_or_else(|p| p.into_inner()) = status;
        *self
            .has_chosen_vault
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some(engine.has_chosen_vault());
    }

    fn document(&self, refusal: Option<Refusal>) -> ObsidianDocument {
        self.publish();
        ObsidianDocument::new(
            self.status
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone(),
            refusal,
            *self
                .has_chosen_vault
                .lock()
                .unwrap_or_else(|p| p.into_inner()),
            self.choice_unsaved.load(Ordering::Acquire),
            self.save_retrying.load(Ordering::Acquire),
        )
    }

    /// Whether the source is off in what is saved, or nothing is saved.
    async fn is_off_on_disk(&self) -> bool {
        let Some((root, _)) = self.open_paths.clone() else {
            return false;
        };
        tokio::task::spawn_blocking(move || match std::fs::read(root.join("source.json")) {
            Ok(bytes) => serde_json::from_slice::<serde_json::Value>(&bytes)
                .is_ok_and(|saved| saved["enabled"] == false),
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        })
        .await
        .unwrap_or(false)
    }

    /// Turn the source off, and save that. It is off from now on either way.
    async fn turn_off(&mut self) {
        let result = if self.engine.is_some() {
            self.with_engine(|engine| engine.turn_off()).await
        } else if let Some((root, _)) = self.open_paths.clone() {
            tokio::task::spawn_blocking(move || disable_source_json_on_disk(&root))
                .await
                .ok()
        } else {
            Some(Ok(()))
        };
        // The engine also reports what it couldn't tidy up, with the choice saved.
        let is_saved = matches!(result, Some(Ok(()))) || self.is_off_on_disk().await;
        if let Some(Err(error)) = result {
            tracing::warn!(%error, "Couldn't save that the Obsidian source is off");
        }
        if self.engine.is_none() && is_saved {
            *self.status.lock().unwrap_or_else(|p| p.into_inner()) = off_status();
        }
        self.off_unsaved = !is_saved;
        self.choice_unsaved.store(!is_saved, Ordering::Release);
        self.save_retrying.store(!is_saved, Ordering::Release);
    }

    async fn handle(&mut self, command: Command) {
        self.cancel.store(false, Ordering::Release);
        match command {
            Command::TurnOn { path, reply } => {
                if self.engine.is_none() && !self.try_open_engine().await {
                    let _ = reply.send(self.document(None));
                    return;
                }
                let result = self
                    .with_engine(move |engine| {
                        let folder = std::path::Path::new(&path);
                        if engine.is_enabled() {
                            engine.switch_vault(folder)
                        } else {
                            engine.turn_on(folder)
                        }
                    })
                    .await;
                let couldnt_save = matches!(
                    result,
                    Some(Err(solstone_vault::engine::TurnOnError::Io(_)))
                );
                if matches!(result, Some(Ok(()))) {
                    self.off_unsaved = false;
                }
                self.choice_unsaved
                    .store(couldnt_save || self.off_unsaved, Ordering::Release);
                self.save_retrying
                    .store(!couldnt_save && self.off_unsaved, Ordering::Release);
                let refusal = match result {
                    Some(Err(solstone_vault::engine::TurnOnError::Refused(refusal))) => {
                        Some(refusal)
                    }
                    Some(Err(solstone_vault::engine::TurnOnError::Io(error))) => {
                        tracing::warn!(%error, "Couldn't turn on the Obsidian source");
                        None
                    }
                    _ => None,
                };
                if refusal.is_none() {
                    self.next_scan.defer(Duration::ZERO);
                    self.next_vault_check.defer(Duration::ZERO);
                    self.capability.clear();
                }
                let _ = reply.send(self.document(refusal));
            }
            Command::TurnOff(reply) => {
                self.turn_off().await;
                let _ = reply.send(self.document(None));
            }
            Command::Continue(reply) => {
                let _ = self.with_engine(|engine| engine.continue_warning()).await;
                self.next_scan.defer(Duration::ZERO);
                let _ = reply.send(self.document(None));
            }
            Command::Cancel(reply) => {
                if let Some(Err(_)) = self.with_engine(|engine| engine.cancel_warning()).await {
                    self.turn_off().await;
                }
                let _ = reply.send(self.document(None));
            }
            Command::TryAgain(reply) => {
                if self.engine.is_none() {
                    self.try_open_engine().await;
                }
                if self.engine.is_some() {
                    let cancel = Arc::clone(&self.cancel);
                    let outcome = self
                        .with_engine(move |engine| engine.scan_with_options(&cancel, true))
                        .await;
                    self.last_scan_ok = matches!(outcome, Some(Ok(ScanOutcome::Done)));
                    match outcome {
                        Some(Ok(ScanOutcome::Cancelled)) => {
                            self.cancel.store(false, Ordering::Release);
                        }
                        Some(Err(error)) => {
                            tracing::warn!(%error, "Obsidian retry scan failed");
                        }
                        _ => {}
                    }
                    self.next_scan.defer(Duration::ZERO);
                    self.next_vault_check.defer(Duration::ZERO);
                }
                let _ = reply.send(self.document(None));
            }
        }
    }

    async fn restart_if_asked(&mut self) {
        if !self.wake.take_restart() {
            return;
        }
        self.cancel.store(false, Ordering::Release);
        if let Some(Err(error)) = self.with_engine(Engine::restart_send).await {
            tracing::warn!(%error, "Couldn't start the Obsidian first send again");
        }
        self.next_scan.defer(Duration::ZERO);
        self.next_vault_check.defer(Duration::ZERO);
        self.capability.clear();
        self.publish();
    }

    /// One turn of the source. Returns whether there's more to do right away.
    async fn step(&mut self) -> bool {
        if self.engine.as_ref().is_none_or(|e| !e.is_on()) {
            return false;
        }
        if self.engine.as_ref().and_then(Engine::phase) == Some(&Phase::Checking) {
            // The first send is only worth warning about for a journal that can
            // take it, so the check waits until this one lists the capability.
            if !self.journal_supports_notes().await {
                return false;
            }
            return self.check_vault_list().await;
        }
        if !self.engine.as_ref().is_some_and(Engine::should_scan) {
            return false;
        }
        let paused = self.paused();
        if self.was_paused && !paused {
            self.next_scan.defer(Duration::ZERO);
        }
        self.was_paused = paused;
        let mut busy = false;
        if self.next_scan.due() {
            let cancel = Arc::clone(&self.cancel);
            let outcome = self.with_engine(move |engine| engine.scan(&cancel)).await;
            self.last_scan_ok = matches!(outcome, Some(Ok(ScanOutcome::Done)));
            match outcome {
                Some(Ok(ScanOutcome::Cancelled)) => self.cancel.store(false, Ordering::Release),
                Some(Err(error)) => tracing::warn!(%error, "Obsidian scan failed"),
                _ => {}
            }
            let duration = self
                .engine
                .as_ref()
                .map_or(Duration::ZERO, Engine::last_scan_duration);
            self.next_scan
                .defer(solstone_vault::next_scan_delay(duration));
        }
        let paused_now = self.paused();
        if paused_now {
            self.was_paused = true;
        }
        if !paused && !paused_now {
            if self.last_scan_ok
                && self
                    .engine
                    .as_ref()
                    .is_some_and(|e| e.has_pending_windows() || e.needs_recovery())
            {
                #[cfg(test)]
                self.close_dispatch_count.fetch_add(1, Ordering::AcqRel);
                let closed = self
                    .with_engine(|engine| engine.close_due_windows(CLOSE_BATCH))
                    .await;
                match closed {
                    Some(Ok(count)) if count == CLOSE_BATCH => busy = true,
                    Some(Err(error)) => tracing::warn!(%error, "Obsidian window close failed"),
                    _ => {}
                }
            }
            if self.journal_supports_notes().await {
                busy |= self.deliver_one().await;
            }
        }
        busy
    }

    async fn check_vault_list(&mut self) -> bool {
        if !self.next_vault_check.due() {
            return false;
        }
        self.next_vault_check.defer(VAULT_CHECK_RETRY);
        if let VaultList::Listed(listed) = self.transport.vault_list().await
            && !self.wake.restart_pending()
            && self.transport.pairing_unchanged().await
        {
            if let Some(Err(error)) = self
                .with_engine(move |engine| engine.apply_vault_list(&listed))
                .await
            {
                tracing::warn!(%error, "Couldn't save the Obsidian vault check");
            }
            self.next_scan.defer(Duration::ZERO);
            return true;
        }
        false
    }

    /// Whether the paired journal takes note changes, re-asking now and then or
    /// when the pairing has changed.
    async fn journal_supports_notes(&mut self) -> bool {
        self.capability
            .check(&self.transport, CAPABILITY_RETRY)
            .await
    }

    /// Deliver one file if the journal allows it. True if one went.
    async fn deliver_one(&mut self) -> bool {
        if self.cancel.load(Ordering::Acquire) {
            return false;
        }
        let Some(delivery) = self.engine.as_ref().and_then(Engine::next_delivery) else {
            return false;
        };
        // Something outside the app removed it. Its notes go back to the vault scan;
        // offering it to the journal again would only fail the same way.
        if matches!(tokio::fs::try_exists(&delivery.path).await, Ok(false)) {
            let recorded = self
                .with_engine(move |engine| engine.record_file_missing(&delivery))
                .await;
            return match recorded {
                Some(Ok(())) => true,
                Some(Err(error)) => {
                    tracing::warn!(%error, "Couldn't record a missing Obsidian file");
                    false
                }
                None => false,
            };
        }
        // Turning off doesn't wait on the journal. The file stays in the outbox, and
        // if the journal did take it, sending it again answers `duplicate`.
        let Some(answer) =
            folder_worker::deliver(&self.transport, &delivery, Some(&self.cancel_notify)).await
        else {
            return false;
        };
        if self.wake.restart_pending() {
            return false;
        }
        let Some(answer) = answer else {
            return false;
        };
        let recorded = self
            .with_engine(move |engine| engine.record_answer(&delivery, answer))
            .await;
        // Only a recorded answer has moved on: a failed delete would offer the same
        // file straight back.
        match recorded {
            Some(Ok(())) => matches!(answer, Answer::Delivered | Answer::Invalid),
            Some(Err(error)) => {
                tracing::warn!(%error, "Couldn't record an Obsidian delivery");
                false
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observer::{Mode, StateSnapshot};
    use solstone_vault::Clock;
    use std::{collections::VecDeque, fs, path::Path, sync::atomic::AtomicI64};

    const T0: i64 = 1_794_155_400_000;

    #[derive(Clone)]
    struct TestClock(Arc<AtomicI64>);
    impl Clock for TestClock {
        fn now_ms(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
        fn offset_s_at(&self, _ms: i64) -> i32 {
            -7 * 3600
        }
    }

    #[derive(Default)]
    struct FakeJournal {
        capability: Mutex<VecDeque<Capability>>,
        current_capability: Mutex<Option<Capability>>,
        vaults: Mutex<Option<VaultList>>,
        answers: Mutex<VecDeque<Answer>>,
        delivered: Mutex<Vec<Delivery>>,
        capability_calls: Mutex<u32>,
        pairing_changed: AtomicBool,
        /// Runs as an upload starts, which then never finishes.
        hang_after: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    }

    impl FolderJournal for FakeJournal {
        type Upload = Delivery;
        type Reply = Option<Answer>;

        fn capability(&self) -> BoxFuture<'_, Capability> {
            Box::pin(async move {
                *self.capability_calls.lock().unwrap() += 1;
                let next = self.capability.lock().unwrap().pop_front();
                if let Some(next) = next {
                    *self.current_capability.lock().unwrap() = Some(next);
                }
                self.current_capability
                    .lock()
                    .unwrap()
                    .unwrap_or(Capability::Supported)
            })
        }
        fn deliver<'a>(&'a self, delivery: &'a Delivery) -> BoxFuture<'a, Option<Answer>> {
            Box::pin(async move {
                self.delivered.lock().unwrap().push(delivery.clone());
                let hang = self.hang_after.lock().unwrap().take();
                if let Some(started) = hang {
                    started();
                    std::future::pending::<()>().await;
                }
                Some(
                    self.answers
                        .lock()
                        .unwrap()
                        .pop_front()
                        .unwrap_or(Answer::Delivered),
                )
            })
        }
        fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
            Box::pin(async move { !self.pairing_changed.swap(false, Ordering::AcqRel) })
        }
    }

    impl Transport for Arc<FakeJournal> {
        fn vault_list(&self) -> BoxFuture<'_, VaultList> {
            Box::pin(async move {
                self.vaults
                    .lock()
                    .unwrap()
                    .take()
                    .unwrap_or(VaultList::Listed(Vec::new()))
            })
        }
    }

    fn snapshot(paused: bool) -> StateSnapshot {
        StateSnapshot {
            mode: Mode::Idle,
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

    struct Fixture {
        _temp: tempfile::TempDir,
        vault: PathBuf,
        journal: Arc<FakeJournal>,
        worker: Worker<Arc<FakeJournal>>,
        handle: ObsidianHandle,
        paused: watch::Sender<StateSnapshot>,
        clock: Arc<AtomicI64>,
    }

    fn fixture() -> Fixture {
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("Notes");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let now = Arc::new(AtomicI64::new(T0));
        let clock = TestClock(Arc::clone(&now));
        let engine = Engine::open(temp.path().join("state"), Arc::new(clock)).unwrap();
        let journal = Arc::new(FakeJournal::default());
        let (paused, paused_rx) = watch::channel(snapshot(false));
        let (handle, worker) = spawnable(Some(engine), journal.clone(), paused_rx);
        Fixture {
            _temp: temp,
            vault,
            journal,
            worker,
            handle,
            paused,
            clock: now,
        }
    }

    fn write_note(vault: &Path, name: &str, text: &str, mtime_ms: i64) {
        let path = vault.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + Duration::from_millis(mtime_ms as u64))
            .unwrap();
    }

    /// Drive the worker through a turn-on: the vault check, then the first scan.
    async fn turn_on(f: &mut Fixture) {
        let (reply, answer) = oneshot::channel();
        f.worker
            .handle(Command::TurnOn {
                path: f.vault.to_str().unwrap().to_owned(),
                reply,
            })
            .await;
        answer.await.unwrap();
        f.worker.step().await;
        f.worker.step().await;
    }

    async fn steps_until_quiet(f: &mut Fixture) {
        for _ in 0..50 {
            f.worker.next_scan.defer(Duration::from_secs(3600));
            if !f.worker.step().await {
                return;
            }
        }
        panic!("the source never settled");
    }

    fn state(f: &Fixture) -> ObsidianDocument {
        f.worker.publish();
        decode_document(&f.handle.state_json()).unwrap()
    }

    #[tokio::test]
    async fn a_journal_without_the_capability_holds_and_delivers_later() {
        let mut f = fixture();
        *f.journal.current_capability.lock().unwrap() = Some(Capability::NotListed);
        write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
        turn_on(&mut f).await;
        f.worker.step().await;
        assert!(
            f.journal.delivered.lock().unwrap().is_empty(),
            "nothing sent"
        );
        assert_eq!(
            state(&f).status.state,
            State::WaitingForJournalUpdate,
            "waiting, not checking and not a fault"
        );
        assert!(f.handle.holds_back(), "the vault is still kept here");

        // The journal is updated: only now does the vault check happen, then the send.
        *f.journal.current_capability.lock().unwrap() = Some(Capability::Supported);
        f.worker.capability.clear();
        f.worker.step().await;
        f.worker.next_scan.defer(Duration::ZERO);
        f.worker.step().await;
        assert_eq!(
            f.journal.delivered.lock().unwrap().len(),
            1,
            "delivered now"
        );
        assert_eq!(state(&f).status.state, State::On);
        assert!(!f.handle.holds_back(), "nothing is kept back any more");
    }

    #[tokio::test]
    async fn the_vault_check_waits_for_a_journal_that_takes_notes() {
        let mut f = fixture();
        *f.journal.current_capability.lock().unwrap() = Some(Capability::NotListed);
        *f.journal.vaults.lock().unwrap() = Some(VaultList::Listed(vec![ListedVault {
            vault: "Notes".into(),
            device: Some("studio".into()),
            last_synced_at: None,
        }]));
        turn_on(&mut f).await;
        assert!(
            f.journal.vaults.lock().unwrap().is_some(),
            "the list wasn't asked for yet"
        );

        *f.journal.current_capability.lock().unwrap() = Some(Capability::Supported);
        f.worker.capability.clear();
        f.worker.step().await;
        assert_eq!(state(&f).status.state, State::Confirm);
        assert!(f.handle.holds_back(), "the vault is still kept here");
        assert!(f.journal.delivered.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_file_gone_from_the_outbox_is_sent_again_from_the_vault() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "alpha", T0 - 7_200_000);
        f.journal.answers.lock().unwrap().push_back(Answer::Retry);
        turn_on(&mut f).await;
        let first = f.journal.delivered.lock().unwrap()[0].clone();
        fs::remove_file(&first.path).unwrap();

        // Past the retry: the file is gone, so it isn't offered again.
        f.clock.fetch_add(60 * 60_000, Ordering::SeqCst);
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
        let doc = state(&f);
        assert_eq!(doc.status.attention, None);
        assert_eq!(doc.status.waiting, 0, "the entry was dropped");

        // The next scan reports the note again, and it goes through.
        f.worker.next_scan.defer(Duration::ZERO);
        f.clock.fetch_add(11 * 60_000, Ordering::SeqCst);
        f.worker.step().await;
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.clock.fetch_add(11 * 60_000, Ordering::SeqCst);
        f.worker.step().await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 2, "sent again");
        assert_eq!(state(&f).status.attention, None);
    }

    #[tokio::test]
    async fn pause_holds_windows_and_delivery_and_resume_delivers() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
        f.paused.send(snapshot(true)).unwrap();
        turn_on(&mut f).await;
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
        assert!(f.journal.delivered.lock().unwrap().is_empty());
        let doc = state(&f);
        assert_eq!(doc.status.state, State::Paused);
        assert_eq!(doc.status.waiting, 1, "scanned but held");

        f.paused.send(snapshot(false)).unwrap();
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_vault_listed_by_the_journal_sends_nothing_until_the_owner_continues() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
        *f.journal.vaults.lock().unwrap() = Some(VaultList::Listed(vec![ListedVault {
            vault: "Notes".into(),
            device: Some("studio".into()),
            last_synced_at: Some("2026-11-08T09:44:33-07:00".into()),
        }]));
        turn_on(&mut f).await;
        steps_until_quiet(&mut f).await;
        assert!(f.journal.delivered.lock().unwrap().is_empty());
        let doc = state(&f);
        assert_eq!(doc.status.state, State::Confirm);
        assert_eq!(
            doc.status.warning.unwrap().device.as_deref(),
            Some("studio")
        );

        let (reply, _answer) = oneshot::channel();
        f.worker.handle(Command::Continue(reply)).await;
        f.worker.step().await;
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
        assert_eq!(state(&f).status.state, State::On);
    }

    #[tokio::test]
    async fn cancelling_the_warning_leaves_the_source_off() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
        *f.journal.vaults.lock().unwrap() = Some(VaultList::Listed(vec![ListedVault {
            vault: "Notes".into(),
            device: None,
            last_synced_at: Some("2026-11-08T09:44:33-07:00".into()),
        }]));
        turn_on(&mut f).await;
        steps_until_quiet(&mut f).await;
        let (reply, answer) = oneshot::channel();
        f.worker.handle(Command::Cancel(reply)).await;
        assert_eq!(answer.await.unwrap().status.state, State::Off);
        assert!(f.journal.delivered.lock().unwrap().is_empty());
        assert_eq!(state(&f).status.waiting, 0);
    }

    #[tokio::test]
    async fn a_restart_sends_the_vault_again_after_the_same_name_check() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
        turn_on(&mut f).await;
        steps_until_quiet(&mut f).await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
        let asks = *f.journal.capability_calls.lock().unwrap();

        *f.journal.vaults.lock().unwrap() = Some(VaultList::Listed(vec![ListedVault {
            vault: "Notes".into(),
            device: Some("studio".into()),
            last_synced_at: None,
        }]));
        f.handle.restart_send();
        f.worker.restart_if_asked().await;
        assert_eq!(state(&f).status.state, State::Checking);
        assert_eq!(state(&f).status.vault.as_deref(), Some("Notes"));
        steps_until_quiet(&mut f).await;
        assert!(
            *f.journal.capability_calls.lock().unwrap() > asks,
            "the journal is asked again"
        );
        assert_eq!(state(&f).status.state, State::Confirm);
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1, "not yet");

        let (reply, _answer) = oneshot::channel();
        f.worker.handle(Command::Continue(reply)).await;
        f.worker.step().await;
        steps_until_quiet(&mut f).await;
        let delivered = f.journal.delivered.lock().unwrap().clone();
        assert_eq!(delivered.len(), 2, "the note went again");
        assert_eq!(delivered[1].first_sight, 1);
        let doc = state(&f);
        assert_eq!(doc.status.state, State::On);
        assert_eq!(doc.status.first_sync, None, "and the first send finished");

        // Nothing more to restart until asked again.
        f.worker.restart_if_asked().await;
        assert_eq!(state(&f).status.state, State::On);
    }

    #[tokio::test]
    async fn a_new_pairing_re_asks_the_journal_before_sending() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
        turn_on(&mut f).await;
        steps_until_quiet(&mut f).await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
        let asks = *f.journal.capability_calls.lock().unwrap();

        // A new file waits, and the pairing changed to a journal that doesn't take notes.
        write_note(&f.vault, "b.md", "bbb", T0 - 3_600_000);
        f.worker.next_scan.defer(Duration::ZERO);
        f.journal.pairing_changed.store(true, Ordering::Release);
        *f.journal.current_capability.lock().unwrap() = Some(Capability::NotListed);
        f.worker.step().await;
        assert_eq!(
            *f.journal.capability_calls.lock().unwrap(),
            asks + 1,
            "the new pairing is asked first"
        );
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1, "nothing went");
        assert_eq!(state(&f).status.state, State::WaitingForJournalUpdate);
    }

    #[tokio::test]
    async fn turning_off_does_not_wait_on_an_upload() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
        let cancel = Arc::clone(&f.worker.cancel);
        let notify = Arc::clone(&f.worker.cancel_notify);
        *f.journal.hang_after.lock().unwrap() = Some(Box::new(move || {
            cancel.store(true, Ordering::Release);
            notify.notify_one();
        }));
        // Reaches the upload, which hangs until the cancel wins the race.
        turn_on(&mut f).await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1, "it started");
        assert_eq!(state(&f).status.waiting, 1, "and the file is still held");

        // Cancelled before an upload starts, nothing is attempted.
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn an_off_that_cant_be_saved_counts_at_once_and_is_saved_later() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
        turn_on(&mut f).await;
        let saved = f._temp.path().join("state/source.json");
        let aside = f._temp.path().join("aside.json");
        // A folder with something in it can't be replaced by a file.
        fs::rename(&saved, &aside).unwrap();
        fs::create_dir_all(saved.join("in-the-way")).unwrap();

        let (reply, answer) = oneshot::channel();
        f.worker.handle(Command::TurnOff(reply)).await;
        let off = answer.await.unwrap();
        assert_eq!(off.status.state, State::Off);
        assert!(off.choice_unsaved);
        assert!(state(&f).choice_unsaved);

        fs::remove_dir_all(&saved).unwrap();
        fs::rename(&aside, &saved).unwrap();
        f.worker.stop.store(true, Ordering::Release);
        f.worker.run().await;
        assert!(
            !decode_document(&f.handle.state_json())
                .unwrap()
                .choice_unsaved
        );
        let clock = Arc::new(TestClock(Arc::clone(&f.clock)));
        let reopened = Engine::open(f._temp.path().join("state"), clock).unwrap();
        assert!(!reopened.is_on());
    }

    #[tokio::test]
    async fn an_on_that_cant_be_saved_is_said_until_the_next_choice() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
        let saved = f._temp.path().join("state/source.json");
        let _ = fs::remove_file(&saved);
        fs::create_dir_all(saved.join("in-the-way")).unwrap();
        let turn_on = |reply| Command::TurnOn {
            path: f.vault.to_str().unwrap().to_owned(),
            reply,
        };
        let (reply, answer) = oneshot::channel();
        f.worker.handle(turn_on(reply)).await;
        assert!(answer.await.unwrap().choice_unsaved);
        assert!(state(&f).choice_unsaved);

        fs::remove_dir_all(&saved).unwrap();
        let (reply, answer) = oneshot::channel();
        f.worker.handle(turn_on(reply)).await;
        assert!(!answer.await.unwrap().choice_unsaved);
        assert!(!state(&f).choice_unsaved);
    }

    #[tokio::test]
    async fn an_off_still_waiting_at_quit_is_saved() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
        turn_on(&mut f).await;
        let (reply, _answer) = oneshot::channel();
        let commands = &f.handle.inner.as_ref().unwrap().commands;
        commands.try_send(Command::TurnOff(reply)).unwrap();
        f.worker.stop.store(true, Ordering::Release);
        f.worker.run().await;
        let clock = Arc::new(TestClock(Arc::clone(&f.clock)));
        let reopened = Engine::open(f._temp.path().join("state"), clock).unwrap();
        assert!(!reopened.is_on());
    }

    #[tokio::test]
    async fn a_refused_folder_is_reported_and_leaves_the_source_off() {
        let mut f = fixture();
        let plain = f.vault.parent().unwrap().join("plain");
        fs::create_dir_all(&plain).unwrap();
        let (reply, answer) = oneshot::channel();
        f.worker
            .handle(Command::TurnOn {
                path: plain.to_str().unwrap().to_owned(),
                reply,
            })
            .await;
        let doc = answer.await.unwrap();
        assert_eq!(doc.refusal, Some(Refusal::NotAVault));
        assert_eq!(doc.status.state, State::Off);
    }

    #[tokio::test]
    async fn the_answers_table_is_honoured_end_to_end() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
        write_note(&f.vault, "b.md", "bbb", T0 - 3_600_000);
        // a.md's file: invalid, set aside. b.md's: segment_removed, so delivered.
        f.journal
            .answers
            .lock()
            .unwrap()
            .extend([Answer::Invalid, Answer::Delivered]);
        turn_on(&mut f).await;
        steps_until_quiet(&mut f).await;
        let delivered = f.journal.delivered.lock().unwrap().clone();
        assert_eq!(delivered.len(), 2, "the bad file doesn't stop the rest");
        let doc = state(&f);
        assert_eq!(doc.status.state, State::On);
        assert_eq!(doc.status.attention, None);
        assert_eq!(doc.status.waiting, 0);
    }

    #[test]
    fn upload_results_map_onto_answers() {
        let base = UploadResult {
            success: false,
            error_type: None,
            status_code: Some(409),
            stored_key: None,
            file_descriptors: None,
            metadata_ack: None,
            reason_code: None,
            is_local_failure: false,
            captured_identity_key: None,
            captured_pairing_id: None,
            association_epoch: None,
            stale_capability: false,
        };
        assert_eq!(
            answer_for(&UploadResult {
                success: true,
                ..base.clone()
            }),
            Answer::Delivered
        );
        assert_eq!(
            answer_for(&UploadResult {
                reason_code: Some("obsidian_note_ahead".into()),
                ..base.clone()
            }),
            Answer::Ahead
        );
        assert_eq!(
            answer_for(&UploadResult {
                reason_code: Some("obsidian_note_invalid".into()),
                ..base.clone()
            }),
            Answer::Invalid
        );
        assert_eq!(
            answer_for(&UploadResult {
                reason_code: Some("segment_removed".into()),
                ..base.clone()
            }),
            Answer::Delivered
        );
        assert_eq!(answer_for(&base), Answer::Retry);
        // Even a clean success from a journal no longer paired is not an answer.
        assert_eq!(
            answer_for(&UploadResult {
                success: true,
                stale_capability: true,
                ..base
            }),
            Answer::Retry
        );
    }

    #[test]
    fn the_status_document_and_vault_list_parse() {
        assert_eq!(
            crate::private_link::capabilities_from_status(&serde_json::json!({
                "capabilities": ["calendar_notes", "obsidian_notes", 7]
            })),
            vec!["calendar_notes", "obsidian_notes"]
        );
        assert!(crate::private_link::capabilities_from_status(&serde_json::json!({})).is_empty());
        let list =
            parse_vault_list(br#"{"vaults":[{"vault":"Notes","device":null,"last_synced_at":"2026-11-08T09:44:33-07:00"}]}"#)
                .unwrap();
        assert_eq!(list[0].device, None);
        assert!(parse_vault_list(b"nope").is_none());
    }

    /// The real upload path: the envelope carries the source, the file part is named
    /// by its hash, and the journal's refusal reasons come through.
    #[cfg(feature = "full-tests")]
    mod over_a_real_link {
        use super::*;
        use crate::config::Config;

        #[tokio::test]
        async fn uploads_go_as_the_obsidian_source_and_refusals_keep_their_reason() {
            let temp = tempfile::tempdir().unwrap();
            let server = crate::test_support::LinkedMockServer::new(Vec::new()).await;
            let config = Config {
                sync_max_retries: 1,
                sync_retry_delays: vec![0],
                base_dir: temp.path().to_path_buf(),
                config_dir: temp.path().join("config"),
                ..Config::default()
            };
            let clock = Arc::new(crate::run::SystemClock::new());
            let client = Arc::new(UploadClient::new(&config, server.capability(), clock));

            let file = temp
                .path()
                .join(format!("obsidian_{}.jsonl", "a".repeat(64)));
            fs::write(&file, b"{}\n").unwrap();
            let delivery = Delivery {
                window: solstone_vault::Window {
                    day: "20261108".into(),
                    segment: "094000_300".into(),
                },
                name: file.file_name().unwrap().to_string_lossy().into_owned(),
                path: file.clone(),
                lines: 1,
                first_sight: 1,
            };
            let transport = LinkTransport {
                client,
                asked: Mutex::new(None),
            };

            // The journal's own answers, which name its transcript rather than this
            // file, or nothing at all on a resend.
            server.enqueue_response(
                200,
                r#"{"status":"duplicate","existing_segment":"094000_300","message":"Nothing new in this file","file_descriptors":[],"meta":{}}"#,
            );
            assert_eq!(transport.deliver(&delivery).await, Some(Answer::Delivered));
            server.enqueue_response(
                200,
                r#"{"status":"ok","segment":"094000_300","files":["note_transcript.md"],"bytes":60,"file_descriptors":[{"submitted":"note_transcript.md","written":"note_transcript.md","size":60,"sha256":"0000000000000000000000000000000000000000000000000000000000000000","disposition":"written"}],"meta":{}}"#,
            );
            assert_eq!(transport.deliver(&delivery).await, Some(Answer::Delivered));
            let requests = server.requests();
            let upload = requests.last().unwrap();
            assert_eq!(upload.uri, "/app/devices/ingest");
            let body = String::from_utf8_lossy(&upload.body);
            assert!(body.contains("\"source\":\"obsidian\""), "{body}");
            assert!(body.contains("\"day\":\"20261108\""), "{body}");
            assert!(body.contains("\"segment\":\"094000_300\""), "{body}");
            assert!(
                body.contains(&format!("obsidian_{}.jsonl", "a".repeat(64))),
                "{body}"
            );

            server.enqueue_response(
                400,
                serde_json::json!({"reason_code": INVALID_REASON}).to_string(),
            );
            assert_eq!(transport.deliver(&delivery).await, Some(Answer::Invalid));

            server.enqueue_response(
                409,
                serde_json::json!({"reason_code": "obsidian_note_ahead"}).to_string(),
            );
            assert_eq!(transport.deliver(&delivery).await, Some(Answer::Ahead));

            server.enqueue_response(
                500,
                serde_json::json!({"status": "failed", "reason_code": "segment_removed"})
                    .to_string(),
            );
            assert_eq!(transport.deliver(&delivery).await, Some(Answer::Delivered));

            server.enqueue_response(404, "");
            assert!(matches!(
                transport.vault_list().await,
                VaultList::Listed(list) if list.is_empty()
            ));
            server.enqueue_response(
                200,
                serde_json::json!({"vaults": [{"vault": "Notes", "device": "studio", "last_synced_at": "2026-11-08T09:44:33-07:00"}]})
                    .to_string(),
            );
            assert!(matches!(
                transport.vault_list().await,
                VaultList::Listed(list) if list.len() == 1 && list[0].vault == "Notes"
            ));

            // `/api/system/status` is answered by the peer's fixture route.
            assert_eq!(transport.capability().await, Capability::NotListed);
        }
    }

    #[test]
    fn disk_probes_match_vault_engine_base_dir_and_distinguish_turned_off_from_fresh() {
        let temp = tempfile::tempdir().unwrap();
        let config = crate::config::Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..crate::config::Config::default()
        };
        assert!(!configured_on_disk(&config.base_dir));
        assert!(!has_chosen_vault_on_disk(&config.base_dir));

        let vault_dir = temp.path().join("NotesVault");
        std::fs::create_dir_all(vault_dir.join(".obsidian")).unwrap();
        std::fs::write(vault_dir.join("hello.md"), "# Hello\n").unwrap();

        let mut engine = Engine::open(
            config.base_dir.join("obsidian"),
            std::sync::Arc::new(SystemClock),
        )
        .unwrap();
        engine.turn_on(&vault_dir).unwrap();
        assert!(configured_on_disk(&config.base_dir));
        assert!(has_chosen_vault_on_disk(&config.base_dir));
        // Wrong dir (`state_dir`) must not claim configured.
        assert!(!configured_on_disk(&config.state_dir()));

        engine.turn_off().unwrap();
        assert!(!configured_on_disk(&config.base_dir));
        assert!(
            has_chosen_vault_on_disk(&config.base_dir),
            "turning off preserves vault_root so discovery does not re-nag"
        );

        assert!(!discovery_dismissed(&config.state_dir()));
        dismiss_discovery(&config.state_dir()).unwrap();
        assert!(discovery_dismissed(&config.state_dir()));
    }

    #[tokio::test]
    async fn worker_turn_on_switches_vault_even_when_healthy_and_keeps_current_on_refusal() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "aaa", T0 - 7_200_000);
        turn_on(&mut f).await;
        steps_until_quiet(&mut f).await;
        f.worker.publish();
        let first_doc = decode_document(&f.handle.state_json()).unwrap();
        assert_eq!(first_doc.status.state, State::On);
        let first_vault = first_doc.status.vault.clone();

        let bad_dir = f._temp.path().join("plain-folder");
        fs::create_dir_all(&bad_dir).unwrap();
        let (reply, answer) = oneshot::channel();
        f.worker
            .handle(Command::TurnOn {
                path: bad_dir.to_string_lossy().into_owned(),
                reply,
            })
            .await;
        let refused = answer.await.unwrap();
        assert!(refused.refusal.is_some());
        assert_eq!(refused.status.state, State::On);
        assert_eq!(refused.status.vault, first_vault);

        let second_vault = f._temp.path().join("SecondVault");
        fs::create_dir_all(second_vault.join(".obsidian")).unwrap();
        let (reply, answer) = oneshot::channel();
        f.worker
            .handle(Command::TurnOn {
                path: second_vault.to_string_lossy().into_owned(),
                reply,
            })
            .await;
        let switched = answer.await.unwrap();
        assert!(switched.refusal.is_none());
        assert_eq!(switched.status.vault.as_deref(), Some("SecondVault"));
    }

    #[tokio::test]
    async fn engine_open_failure_surfaces_storage_attention_and_recovers_via_commands() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("obsidian-root");
        let state_dir = temp.path().join("state");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&state_dir).unwrap();
        // Corrupt / truncated source.json (including `{}` and invalid `phase`) triggers storage attention.
        fs::write(root.join("source.json"), b"{}").unwrap();
        assert!(source_json_needs_storage_attention(&root).is_some());
        fs::write(
            root.join("source.json"),
            br#"{"enabled":false,"phase":"corrupt"}"#,
        )
        .unwrap();
        assert!(source_json_needs_storage_attention(&root).is_some());
        fs::write(root.join("source.json"), b"{corrupt json").unwrap();
        assert!(source_json_needs_storage_attention(&root).is_some());

        let journal = Arc::new(FakeJournal::default());
        let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
        let (handle, mut worker) = spawnable_with_paths(
            None,
            journal,
            paused_rx,
            Some((root.clone(), state_dir.clone())),
        );
        *worker.status.lock().unwrap() = storage_attention_status(None);

        // Read-only root keeps Storage attention when TurnOff cannot persist disabled source.json.
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o555)).unwrap();
            let (reply, answer) = oneshot::channel();
            worker.handle(Command::TurnOff(reply)).await;
            let ro_off = answer.await.unwrap();
            fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(ro_off.status.state, State::NeedsAttention);
            assert_eq!(ro_off.status.attention, Some(Attention::Storage));
        }

        // TryAgain while broken keeps Storage attention.
        let (reply, answer) = oneshot::channel();
        worker.handle(Command::TryAgain(reply)).await;
        let still_broken = answer.await.unwrap();
        assert_eq!(still_broken.status.state, State::NeedsAttention);
        assert_eq!(still_broken.status.attention, Some(Attention::Storage));

        // TurnOn while broken also keeps Storage attention instead of silent Off.
        let vault = temp.path().join("MyVault");
        fs::create_dir_all(vault.join(".obsidian")).unwrap();
        let (reply, answer) = oneshot::channel();
        worker
            .handle(Command::TurnOn {
                path: vault.to_string_lossy().into_owned(),
                reply,
            })
            .await;
        let turn_on_broken = answer.await.unwrap();
        assert_eq!(turn_on_broken.status.state, State::NeedsAttention);
        assert_eq!(turn_on_broken.status.attention, Some(Attention::Storage));

        // TurnOff writes disabled source.json and transitions cached status to Off.
        let (reply, answer) = oneshot::channel();
        worker.handle(Command::TurnOff(reply)).await;
        let turned_off = answer.await.unwrap();
        assert_eq!(turned_off.status.state, State::Off);

        // Now source.json is valid (disabled); TryAgain opens the engine cleanly.
        let (reply, answer) = oneshot::channel();
        worker.handle(Command::TryAgain(reply)).await;
        let reopened = answer.await.unwrap();
        assert_eq!(reopened.status.state, State::Off);
        assert!(worker.engine.is_some());

        // Syntactically valid JSON with corrupt field types (invalid phase, non-string vault_root)
        // must also be repaired cleanly by TurnOff so TryAgain opens Engine.
        let root2 = temp.path().join("obsidian-root-corrupt-fields");
        let state_dir2 = temp.path().join("state-2");
        fs::create_dir_all(&root2).unwrap();
        fs::create_dir_all(&state_dir2).unwrap();
        fs::write(
            root2.join("source.json"),
            br#"{"enabled":true,"phase":"corrupt","vault_root":123,"vault_name":["bad"]}"#,
        )
        .unwrap();
        assert!(source_json_needs_storage_attention(&root2).is_some());
        let (_paused_tx2, paused_rx2) = watch::channel(snapshot(false));
        let (_handle2, mut worker2) = spawnable_with_paths(
            None,
            Arc::new(FakeJournal::default()),
            paused_rx2,
            Some((root2.clone(), state_dir2)),
        );
        *worker2.status.lock().unwrap() = storage_attention_status(None);
        let (reply, answer) = oneshot::channel();
        worker2.handle(Command::TurnOff(reply)).await;
        assert_eq!(answer.await.unwrap().status.state, State::Off);
        assert!(source_json_needs_storage_attention(&root2).is_none());
        let (reply, answer) = oneshot::channel();
        worker2.handle(Command::TryAgain(reply)).await;
        let reopened2 = answer.await.unwrap();
        assert_eq!(reopened2.status.state, State::Off);
        assert!(worker2.engine.is_some());

        let _ = handle;
    }

    #[tokio::test]
    async fn unpausing_while_scan_deferred_scans_before_closing_due_windows() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "alpha", T0 - 3_600_000);
        f.paused.send(snapshot(true)).unwrap();
        turn_on(&mut f).await;
        assert_eq!(state(&f).status.waiting, 1);

        // Delete while paused and record the first miss.
        fs::remove_file(f.vault.join("a.md")).unwrap();
        f.clock.fetch_add(60_000, Ordering::SeqCst);
        f.worker.next_scan.defer(Duration::ZERO);
        f.worker.step().await;

        // Unpause while next_scan is deferred: step must scan (confirming delete)
        // before closing the already-due window.
        f.clock.fetch_add(60_000, Ordering::SeqCst);
        f.paused.send(snapshot(false)).unwrap();
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
        assert!(f.journal.delivered.lock().unwrap().is_empty());
        assert_eq!(state(&f).status.waiting, 0);
    }

    #[tokio::test]
    async fn a_delivered_file_that_cant_be_removed_waits_for_the_next_look() {
        let mut f = fixture();
        write_note(&f.vault, "a.md", "one", T0 - 7_200_000);
        f.paused.send(snapshot(true)).unwrap();
        turn_on(&mut f).await;
        *f.journal.current_capability.lock().unwrap() = Some(Capability::NotListed);
        f.worker.capability.clear();
        f.paused.send(snapshot(false)).unwrap();
        f.worker.step().await;
        let engine = f.worker.engine.as_ref().unwrap();
        let waiting = engine.next_delivery().unwrap().path;

        // A folder in its place can't be removed as a file.
        let parked = f._temp.path().join("parked");
        fs::rename(&waiting, &parked).unwrap();
        fs::create_dir(&waiting).unwrap();
        *f.journal.current_capability.lock().unwrap() = Some(Capability::Supported);
        f.worker.capability.clear();
        f.worker.next_scan.defer(Duration::from_secs(3600));
        assert!(!f.worker.step().await, "it isn't offered again at once");
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
        assert_eq!(state(&f).status.waiting, 1);

        fs::remove_dir(&waiting).unwrap();
        fs::rename(&parked, &waiting).unwrap();
        assert!(f.worker.step().await);
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 2);
        assert_eq!(state(&f).status.waiting, 0);
        assert!(!waiting.exists());
        assert!(!f.worker.step().await);
    }

    #[tokio::test]
    async fn failed_or_cancelled_scan_skips_close_but_delivers_already_packed_outbox() {
        let mut f = fixture();
        write_note(&f.vault, "packed.md", "already packed", T0 - 7_200_000);
        f.paused.send(snapshot(true)).unwrap();
        turn_on(&mut f).await;

        // Pack packed.md without delivering it.
        *f.journal.current_capability.lock().unwrap() = Some(Capability::NotListed);
        f.worker.capability.clear();
        f.paused.send(snapshot(false)).unwrap();
        f.worker.step().await;
        assert!(f.journal.delivered.lock().unwrap().is_empty());
        assert_eq!(state(&f).status.waiting, 1);

        // Pause and stage pending.md (due window, not yet packed).
        f.paused.send(snapshot(true)).unwrap();
        write_note(&f.vault, "pending.md", "still pending", T0 - 3_600_000);
        f.worker.next_scan.defer(Duration::ZERO);
        f.worker.step().await;
        assert_eq!(state(&f).status.waiting, 2);

        // Unreadable scan skips closing pending.md while still delivering packed.md.
        *f.journal.current_capability.lock().unwrap() = Some(Capability::Supported);
        f.worker.capability.clear();
        let parked = f._temp.path().join("parked");
        fs::rename(&f.vault, &parked).unwrap();
        f.paused.send(snapshot(false)).unwrap();
        f.worker.next_scan.defer(Duration::ZERO);
        f.worker.step().await;
        assert!(!f.worker.last_scan_ok);
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
        assert_eq!(state(&f).status.waiting, 1);

        // Deferred follow-up tick still skips close while last_scan_ok is false.
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
        assert_eq!(state(&f).status.waiting, 1);

        // Restore vault; storage Err(_) keeps last_scan_ok false and skips close.
        fs::rename(&parked, &f.vault).unwrap();
        write_note(&f.vault, "trigger.md", "triggers save", T0 - 1_800_000);
        let tid = &solstone_vault::wire::sha256_hex(f.vault.to_str().unwrap().as_bytes())[..16];
        let tmp = f
            ._temp
            .path()
            .join("state/tables")
            .join(format!(".{tid}.json.tmp"));
        fs::create_dir(&tmp).unwrap();
        f.worker.last_scan_ok = true;
        f.worker.next_scan.defer(Duration::ZERO);
        f.worker.step().await;
        fs::remove_dir(&tmp).unwrap();
        assert!(!f.worker.last_scan_ok);
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);

        // Cancelled scan also keeps last_scan_ok false and skips close.
        for i in 0..1200 {
            write_note(&f.vault, &format!("c{i:04}.md"), "c", T0 - 1_200_000);
        }
        f.worker.cancel.store(true, Ordering::Release);
        f.worker.last_scan_ok = true;
        f.worker.next_scan.defer(Duration::ZERO);
        f.worker.step().await;
        assert!(!f.worker.last_scan_ok);
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);

        // Once a clean scan completes, pending.md closes and delivers.
        for i in 0..1200 {
            fs::remove_file(f.vault.join(format!("c{i:04}.md"))).unwrap();
        }
        fs::remove_file(f.vault.join("trigger.md")).unwrap();
        f.worker.next_scan.defer(Duration::ZERO);
        f.worker.step().await;
        assert!(f.worker.last_scan_ok);
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn obsidian_document_reports_has_chosen_vault_and_preserves_legacy_decode() {
        // When worker.engine is None, has_chosen_vault stays None (never Some(false)).
        let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
        let (unopened_handle, unopened_worker) =
            spawnable(None, Arc::new(FakeJournal::default()), paused_rx);
        let unopened_doc = decode_document(&unopened_handle.state_json()).unwrap();
        assert_eq!(unopened_doc.has_chosen_vault, None);
        assert!(!unopened_handle.state_json().contains("has_chosen_vault"));
        drop(unopened_worker);

        // Legacy JSON without has_chosen_vault decodes cleanly as None.
        let legacy = serde_json::json!({
            "v": 1,
            "status": off_status(),
        })
        .to_string();
        let legacy_doc = decode_document(&legacy).unwrap();
        assert_eq!(legacy_doc.has_chosen_vault, None);

        // Open engine tracks false -> turn_on Some(true) -> turn_off Some(true) -> cancel Some(false).
        let mut f = fixture();
        assert_eq!(state(&f).has_chosen_vault, Some(false));

        turn_on(&mut f).await;
        assert_eq!(state(&f).has_chosen_vault, Some(true));

        let (reply, answer) = oneshot::channel();
        f.worker.handle(Command::TurnOff(reply)).await;
        let off_doc = answer.await.unwrap();
        assert_eq!(off_doc.status.state, State::Off);
        assert_eq!(off_doc.has_chosen_vault, Some(true));
        assert_eq!(state(&f).has_chosen_vault, Some(true));

        // Fresh vault against a conflicting remote vault enters Confirm; cancel_warning clears vault_root.
        let mut f2 = fixture();
        *f2.journal.vaults.lock().unwrap() = Some(VaultList::Listed(vec![ListedVault {
            vault: "Notes".into(),
            device: Some("other".into()),
            last_synced_at: None,
        }]));
        let (reply, answer) = oneshot::channel();
        f2.worker
            .handle(Command::TurnOn {
                path: f2.vault.to_str().unwrap().to_owned(),
                reply,
            })
            .await;
        let _ = answer.await.unwrap();
        f2.worker.step().await;
        assert_eq!(state(&f2).status.state, State::Confirm);
        assert_eq!(state(&f2).has_chosen_vault, Some(true));

        let (reply, answer) = oneshot::channel();
        f2.worker.handle(Command::Cancel(reply)).await;
        let cancelled_doc = answer.await.unwrap();
        assert_eq!(cancelled_doc.status.state, State::Off);
        assert_eq!(cancelled_doc.has_chosen_vault, Some(false));
        assert_eq!(state(&f2).has_chosen_vault, Some(false));
    }

    async fn wait_until_real(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            for _ in 0..8 {
                tokio::task::yield_now().await;
            }
            if pred() {
                return true;
            }
            if std::time::Instant::now() >= deadline {
                return false;
            }
            let _ =
                tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_millis(5))).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn off_worker_parks_and_wakes_on_restart_send_and_turn_on() {
        // Seed a vault whose table has `first_send_done: true` on disk, then turn it off
        // so we can verify `restart_send()` while `State::Off` actually mutates disk state.
        let mut f = fixture();
        write_note(&f.vault, "seed.md", "seed", T0 - 7_200_000);
        turn_on(&mut f).await;
        steps_until_quiet(&mut f).await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);
        let (reply, answer) = oneshot::channel();
        f.worker.handle(Command::TurnOff(reply)).await;
        assert_eq!(answer.await.unwrap().status.state, State::Off);

        let tables_dir = f._temp.path().join("state").join("tables");
        let table_file = fs::read_dir(&tables_dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .expect("persisted vault table json");
        let before_restart: serde_json::Value =
            serde_json::from_slice(&fs::read(&table_file).unwrap()).unwrap();
        assert_eq!(before_restart["first_send_done"], serde_json::json!(true));

        let publish_count = Arc::clone(&f.worker.publish_count);
        let handle = f.handle.clone();
        let vault = f.vault.clone();
        let task = tokio::spawn(f.worker.run());

        // Let boot step() + publish() complete and enter IDLE_WAIT.
        let initial_publishes = publish_count.load(Ordering::Acquire);
        assert!(
            wait_until_real(Duration::from_secs(2), || {
                publish_count.load(Ordering::Acquire) > initial_publishes
            })
            .await,
            "boot publish did not run"
        );
        let boot_publishes = publish_count.load(Ordering::Acquire);

        // Over 60 s (30 × TICK) while State::Off, zero post-boot publish/step ticks run.
        tokio::time::advance(Duration::from_secs(60)).await;
        for _ in 0..16 {
            tokio::task::yield_now().await;
        }
        assert_eq!(
            publish_count.load(Ordering::Acquire),
            boot_publishes,
            "State::Off worker must not wake every 2 s"
        );

        // restart_send while State::Off executes Engine::restart_send on disk (flipping
        // first_send_done -> false) and returns to IDLE_WAIT parking.
        handle.restart_send();
        assert!(
            wait_until_real(Duration::from_secs(2), || {
                fs::read(&table_file)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .is_some_and(|v| v["first_send_done"] == serde_json::json!(false))
            })
            .await,
            "restart_send while State::Off must persist first_send_done = false"
        );
        // Wait briefly for the post-restart step()+publish() to finish and park.
        let _ = wait_until_real(Duration::from_millis(50), || false).await;
        let after_restart = publish_count.load(Ordering::Acquire);
        tokio::time::advance(Duration::from_secs(60)).await;
        for _ in 0..16 {
            tokio::task::yield_now().await;
        }
        assert_eq!(
            publish_count.load(Ordering::Acquire),
            after_restart,
            "State::Off worker must return to IDLE_WAIT after restart_send"
        );

        // turn_on wakes immediately, settles into State::On (last_checked_ms.is_some()),
        // and then fires scheduled TICKs on each 2 s advance.
        let turned_on = handle.turn_on(vault.to_str().unwrap().to_owned()).await;
        let doc = decode_document(&turned_on).unwrap();
        assert_ne!(doc.status.state, State::Off);
        assert!(
            wait_until_real(Duration::from_secs(5), || {
                let d = decode_document(&handle.state_json()).unwrap();
                d.status.state == State::On && d.status.last_checked_ms.is_some()
            })
            .await,
            "worker did not settle into State::On after turn_on"
        );
        // Wait for publish_count to stabilize without advancing virtual time (confirming
        // the worker is now parked in folder_worker::wait(..., TICK), not mid-command).
        let mut settled_publishes = publish_count.load(Ordering::Acquire);
        for _ in 0..5 {
            let _ =
                tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_millis(10))).await;
            for _ in 0..8 {
                tokio::task::yield_now().await;
            }
            let now = publish_count.load(Ordering::Acquire);
            if now == settled_publishes {
                break;
            }
            settled_publishes = now;
        }

        // Advance paused clock by TICK twice; each TICK must drive a new loop iteration.
        tokio::time::advance(TICK).await;
        assert!(
            wait_until_real(Duration::from_secs(2), || {
                publish_count.load(Ordering::Acquire) > settled_publishes
            })
            .await,
            "State::On worker must fire first scheduled TICK"
        );
        let after_tick1 = publish_count.load(Ordering::Acquire);

        tokio::time::advance(TICK).await;
        assert!(
            wait_until_real(Duration::from_secs(2), || {
                publish_count.load(Ordering::Acquire) > after_tick1
            })
            .await,
            "State::On worker must fire second scheduled TICK"
        );

        handle.shutdown(task).await;
    }

    #[tokio::test(start_paused = true)]
    async fn active_idle_worker_skips_close_dispatch_until_pending_or_recovery() {
        let mut f = fixture();
        turn_on(&mut f).await;
        steps_until_quiet(&mut f).await;

        let engine = f.worker.engine.as_ref().unwrap();
        assert!(!engine.has_pending_windows());
        assert!(!engine.needs_recovery());

        // Clean active idle ticks perform 0 close_due_windows dispatches.
        f.worker.close_dispatch_count.store(0, Ordering::Release);
        for _ in 0..10 {
            f.worker.next_scan.defer(Duration::from_secs(3600));
            f.worker.step().await;
        }
        assert_eq!(
            f.worker.close_dispatch_count.load(Ordering::Acquire),
            0,
            "clean active idle vault must skip close_due_windows spawn_blocking dispatch"
        );

        // Writing a note + scanning creates pending windows -> close_due_windows dispatches,
        // closes & delivers, then returns to 0 dispatches once idle again.
        write_note(&f.vault, "note.md", "hello", T0 - 7_200_000);
        f.worker.next_scan.defer(Duration::ZERO);
        f.worker.step().await;
        assert!(
            f.worker.close_dispatch_count.load(Ordering::Acquire) >= 1,
            "pending windows must dispatch close_due_windows"
        );
        steps_until_quiet(&mut f).await;
        assert_eq!(f.journal.delivered.lock().unwrap().len(), 1);

        f.worker.close_dispatch_count.store(0, Ordering::Release);
        for _ in 0..5 {
            f.worker.next_scan.defer(Duration::from_secs(3600));
            f.worker.step().await;
        }
        assert_eq!(f.worker.close_dispatch_count.load(Ordering::Acquire), 0);

        // Isolated `|| e.needs_recovery()` falsification: arm needs_recovery() via a
        // failed ensure_recovered() on an empty-pending vault so has_pending_windows() == false
        // and ONLY needs_recovery() authorizes close_due_windows dispatch.
        let state_dir = f._temp.path().join("state");
        let commit_path = state_dir.join("close-commit.json");
        let staging_dir = state_dir.join("close-staging");
        fs::create_dir_all(&staging_dir).unwrap();
        fs::write(&commit_path, b"{corrupt").unwrap();
        assert!(
            f.worker
                .engine
                .as_mut()
                .unwrap()
                .scan(&AtomicBool::new(false))
                .is_err()
        );
        let engine = f.worker.engine.as_ref().unwrap();
        assert!(
            !engine.has_pending_windows(),
            "test must isolate needs_recovery() with zero pending windows"
        );
        assert!(
            engine.needs_recovery(),
            "failed recovery during scan must leave needs_recovery() armed"
        );

        // Remove corrupt commit while leaving close-staging behind; step() must dispatch
        // close_due_windows via needs_recovery(), remove close-staging, and clear the flag.
        fs::remove_file(&commit_path).unwrap();
        f.worker.last_scan_ok = true;
        f.worker.close_dispatch_count.store(0, Ordering::Release);
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
        assert_eq!(
            f.worker.close_dispatch_count.load(Ordering::Acquire),
            1,
            "needs_recovery() must dispatch close_due_windows even with zero pending windows"
        );
        assert!(!f.worker.engine.as_ref().unwrap().needs_recovery());
        assert!(!staging_dir.exists());

        // Back to clean idle -> 0 dispatches again.
        f.worker.close_dispatch_count.store(0, Ordering::Release);
        f.worker.next_scan.defer(Duration::from_secs(3600));
        f.worker.step().await;
        assert_eq!(f.worker.close_dispatch_count.load(Ordering::Acquire), 0);
    }
}
