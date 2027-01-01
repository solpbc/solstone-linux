// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The folder source on Linux: watches one or more owner-chosen folders, sorts
//! files against the journal's supported list, tracks note edits and one-hour
//! document revisions, and delivers five-minute activity segments over the
//! paired upload path.

pub mod classify;
pub mod engine;
pub(crate) mod local;
pub mod metadata;
pub mod types;
pub mod wire;

pub use engine::{DeliveryOutcome, Engine, HostReadConditions, OverlapContext, SegmentDelivery};
pub use solstone_folder_sync::photo_contract::{FolderInterpretation, PhotoCollectionStatus};
pub use solstone_folder_sync::photo_sync::{PhotoEdge, PhotoIoCounters};
pub use types::{
    ActivityVerb, BackfillEstimate, DeliveryMode, EstimateItem, FacetOption, FacetsAvailability,
    FileKind, FolderAttention, FolderKinds, FolderMode, FolderSummary, FoldersDocument,
    MountHoldReason, OverlapTarget, PathCheckResult, PlatformMetadata, PreviewSummary,
    SupportedList, decode_document,
};
pub use wire::{CAPABILITY, FOLDER_PHOTOS_CAPABILITY, FolderTransport, PhotoRouteOutcome, SOURCE};

/// Subprocess flag passed to `solstone-linux-window` to decode, orient,
/// downscale, and strip metadata from a selected folder photo into a JPEG copy.
pub const PREPARE_PHOTO_PREVIEW_ARG: &str = "--prepare-photo-preview";

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use solstone_folder_sync::files::ListingError;
#[cfg(test)]
use solstone_folder_sync::photo_contract::CollectionWantedItem;
use solstone_folder_sync::photo_contract::{FolderPhotoConfigureRequest, WantedNonCopyStatus};
use solstone_folder_sync::photo_sync::{
    PhotoMetadataProbeRequest, PhotoMetadataProbeResult, WantedPhotoPrep, WantedPreparationOutcome,
};
use solstone_folder_sync::worker::{
    self as folder_worker, Capability, CapabilityCache, CheckSchedule, Event, Wake,
};
use solstone_vault::SystemClock;
use tokio::sync::{mpsc, oneshot, watch};

use crate::screenshots::Span;
use crate::shell_model::StateWord;
use crate::upload::{PhotoUploadOutcome, UploadClient};

#[cfg(test)]
use self::local::SystemFolderFs;
use self::local::{
    CountingFolderFs, FileCheck, FolderFs, FolderIoGate, IoBoundError, SystemPhotoEdge,
};

const LOOK_EVERY: Duration = Duration::from_secs(5);
const CAPABILITY_RETRY: Duration = Duration::from_secs(60);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a running send holds up quitting. It leaves time to save the last choices.
const QUIT_SEND_TIMEOUT: Duration = Duration::from_secs(3);
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const WALK_TIMEOUT: Duration = Duration::from_secs(15);
const MOUNT_READ_FILE_TIMEOUT: Duration = Duration::from_secs(10);
const CHECK_FILE_TIMEOUT: Duration = Duration::from_secs(5);
const PHOTO_PROBE_TIMEOUT: Duration = Duration::from_secs(30);
const PHOTO_PREPARE_TIMEOUT: Duration = Duration::from_secs(120);

const NETWORK_MANAGER_BUS: &str = "org.freedesktop.NetworkManager";
const NETWORK_MANAGER_PATH: &str = "/org/freedesktop/NetworkManager";
const UPOWER_PROFILES_BUS: &str = "org.freedesktop.UPower.PowerProfiles";
const UPOWER_PROFILES_PATH: &str = "/org/freedesktop/UPower/PowerProfiles";
const HADESS_PROFILES_BUS: &str = "net.hadess.PowerProfiles";
const HADESS_PROFILES_PATH: &str = "/net/hadess/PowerProfiles";

/// NetworkManager `NMMetered`: `1` = `YES`, `3` = `GUESS_YES`.
pub(crate) fn is_metered(value: u32) -> bool {
    matches!(value, 1 | 3)
}

/// `UPower.PowerProfiles` / `net.hadess.PowerProfiles` `ActiveProfile`.
pub(crate) fn is_power_saver(profile: &str) -> bool {
    profile == "power-saver"
}

#[derive(Clone, Copy, Debug)]
struct WorkerTimeouts {
    probe: Duration,
    walk: Duration,
    mount_read_file: Duration,
    mount_check_budget: Duration,
    check_file: Duration,
    look_every: Duration,
    quit_send: Duration,
}

impl Default for WorkerTimeouts {
    fn default() -> Self {
        Self {
            probe: PROBE_TIMEOUT,
            walk: WALK_TIMEOUT,
            mount_read_file: MOUNT_READ_FILE_TIMEOUT,
            mount_check_budget: engine::MOUNT_CHECK_BUDGET,
            check_file: CHECK_FILE_TIMEOUT,
            look_every: LOOK_EVERY,
            quit_send: QUIT_SEND_TIMEOUT,
        }
    }
}

/// Whether any folder is on, paused, or setting up on disk (`<state_dir>/folders/ledger.json`).
/// Used while the daemon is not answering so configured tiles keep their place.
#[must_use]
pub fn configured_on_disk(state_dir: &Path) -> bool {
    #[derive(serde::Deserialize)]
    struct PersistedFolder {
        #[serde(default)]
        mode: FolderMode,
    }
    #[derive(serde::Deserialize)]
    struct PersistedLedger {
        #[serde(default)]
        folders: Vec<PersistedFolder>,
    }
    std::fs::read(state_dir.join("folders").join("ledger.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<PersistedLedger>(&bytes).ok())
        .is_some_and(|ledger| ledger.folders.iter().any(|f| f.mode != FolderMode::Off))
}

/// Canonical state word for one configured folder.
#[must_use]
pub fn folder_word(folder: &FolderSummary) -> StateWord {
    if folder.attention.is_some() {
        return StateWord::NeedsAttention;
    }
    match folder.mode {
        FolderMode::SettingUp => StateWord::SettingUp,
        FolderMode::Off => StateWord::Off,
        FolderMode::Paused => StateWord::Paused,
        FolderMode::On if folder.paused_by_computer => StateWord::Paused,
        FolderMode::On => StateWord::On,
    }
}

/// Worst-signal-wins tile rollup across all configured folders.
#[must_use]
pub fn word(doc: &FoldersDocument) -> StateWord {
    if doc.folders.is_empty() {
        return StateWord::ReadyToSetUp;
    }
    if doc.folders.iter().any(|f| f.attention.is_some()) {
        return StateWord::NeedsAttention;
    }
    if doc.folders.iter().any(|f| f.mode == FolderMode::SettingUp) {
        return StateWord::SettingUp;
    }
    if doc
        .folders
        .iter()
        .any(|f| f.mode == FolderMode::On && !f.paused_by_computer)
    {
        return StateWord::On;
    }
    if doc
        .folders
        .iter()
        .any(|f| f.mode == FolderMode::Paused || (f.mode == FolderMode::On && f.paused_by_computer))
    {
        return StateWord::Paused;
    }
    StateWord::Off
}

/// Sub-line for the single `folders` tile on the home deck.
#[must_use]
pub fn tile_line(doc: &FoldersDocument) -> Option<String> {
    use crate::copy::folders as copy;
    use crate::screenshots::group;

    if doc.folders.is_empty() {
        return None;
    }
    let attn: Vec<&FolderSummary> = doc
        .folders
        .iter()
        .filter(|f| f.attention.is_some())
        .collect();
    if attn.len() >= 2 {
        return Some(copy::f20(&group(attn.len() as u64)));
    }
    if let Some(one) = attn.first() {
        return Some(match one.attention {
            Some(FolderAttention::Missing) => copy::e1(&one.name),
            Some(FolderAttention::Unmounted) => copy::e_unmounted(&one.name),
            Some(FolderAttention::Unreadable) | None => copy::e2(&one.name),
        });
    }
    if let Some(setup) = doc.folders.iter().find(|f| f.mode == FolderMode::SettingUp) {
        return Some(copy::f14(&setup.name));
    }
    if doc.computer_paused
        && doc
            .folders
            .iter()
            .any(|f| matches!(f.mode, FolderMode::On | FolderMode::Paused))
    {
        return Some(copy::f15b().to_owned());
    }
    let active: Vec<&FolderSummary> = doc
        .folders
        .iter()
        .filter(|f| f.mode == FolderMode::On)
        .collect();
    let paused: Vec<&FolderSummary> = doc
        .folders
        .iter()
        .filter(|f| f.mode == FolderMode::Paused)
        .collect();

    if let Some(bf) = active.iter().find(|f| f.progress.is_some())
        && let Some([done, total]) = bf.progress
    {
        return Some(copy::f9(&bf.name, done, total));
    }
    if !active.is_empty() && !doc.paired {
        return Some(copy::f12().to_owned());
    }
    if !active.is_empty() && !paused.is_empty() {
        return Some(copy::f8(active.len(), paused.len()));
    }
    match active.len() {
        1 => Some(active[0].name.clone()),
        2 => Some(copy::f7_two(&active[0].name, &active[1].name)),
        n if n >= 3 => Some(copy::f7_many(&group(n as u64))),
        _ => {
            if !paused.is_empty() {
                Some(copy::f15b().to_owned())
            } else {
                doc.folders.first().map(|f| f.name.clone())
            }
        }
    }
}

/// Note under a folder's facet picker.
#[must_use]
pub fn facet_note(doc: &FoldersDocument, facet: Option<&FacetOption>, setting_up: bool) -> String {
    use crate::copy::folders as copy;

    match doc.facets_state {
        FacetsAvailability::Unpaired => copy::facet_unpaired().to_owned(),
        // A journal that answers but doesn't list folders is too old for them, not offline.
        FacetsAvailability::Offline if doc.journal_lists == Some(false) => {
            copy::facet_journal_update().to_owned()
        }
        FacetsAvailability::Offline => copy::facet_offline().to_owned(),
        FacetsAvailability::Ready => match facet {
            None => copy::facet_help_none().to_owned(),
            Some(f) if setting_up => copy::facet_help_setup(&f.title),
            Some(f) => copy::facet_help_active(&f.title),
        },
    }
}

/// JSON request payload sent over D-Bus `FoldersAction`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FolderActionRequest {
    BeginSetup {
        path: String,
        #[serde(default)]
        overlap: Option<OverlapTarget>,
    },
    Repoint {
        id: String,
        path: String,
    },
    SetKinds {
        id: String,
        kinds: FolderKinds,
    },
    SetReadMountContents {
        id: String,
        enabled: bool,
    },
    SetIncludeSoftwarePackages {
        id: String,
        enabled: bool,
    },
    SetFacet {
        id: String,
        facet: Option<FacetOption>,
    },
    Preview {
        id: String,
        span: Span,
    },
    Confirm {
        id: String,
        span: Span,
    },
    Pause {
        id: String,
    },
    Resume {
        id: String,
    },
    TurnOff {
        id: String,
    },
    TurnOn {
        id: String,
    },
    Remove {
        id: String,
    },
    Retry {
        id: String,
    },
    SetPhotoPath {
        id: String,
        enabled: bool,
        #[serde(default)]
        include_history: bool,
    },
    SetPhotoInterpretation {
        id: String,
        interpretation: FolderInterpretation,
    },
    SetKeepOriginals {
        id: String,
        enabled: bool,
    },
    ScanOlderPhotoHistory {
        id: String,
    },
    RefreshFacets,
}

enum Command {
    CheckPath {
        path: String,
        reply: oneshot::Sender<PathCheckResult>,
    },
    Action {
        req: FolderActionRequest,
        reply: oneshot::Sender<FoldersDocument>,
    },
}

/// Handle to the running folder source worker.
#[derive(Clone, Default)]
pub struct FoldersHandle {
    inner: Option<Arc<HandleInner>>,
}

struct PublishedFolders {
    doc: FoldersDocument,
    waiting: engine::FolderWaitingSnapshot,
}

struct HandleInner {
    commands: mpsc::Sender<Command>,
    doc: Arc<Mutex<PublishedFolders>>,
    wake: Arc<Wake>,
    paused_tx: watch::Sender<bool>,
    shutdown_tx: watch::Sender<bool>,
}

impl FoldersHandle {
    /// Something is kept here that [`Self::sealed_waiting`] leaves out.
    #[must_use]
    pub fn holds_back(&self, now_ms: i64) -> bool {
        self.inner.as_ref().is_some_and(|inner| {
            inner
                .doc
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .waiting
                .holds_back(now_ms)
        })
    }

    /// A folder keeps a file whose content was refused, skipped, or permanently rejected.
    #[must_use]
    pub fn has_refused(&self) -> bool {
        self.inner.as_ref().is_some_and(|inner| {
            inner
                .doc
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .waiting
                .has_refused
        })
    }

    /// Samples `(sealed_waiting, holds_back, has_refused)` under one lock acquisition.
    #[must_use]
    pub(crate) fn sample_waiting(&self, now_ms: i64) -> (u64, bool, bool) {
        let Some(ref inner) = self.inner else {
            return (0, false, false);
        };
        let waiting = &inner.doc.lock().unwrap_or_else(|p| p.into_inner()).waiting;
        (
            waiting.sealed_waiting(now_ms),
            waiting.holds_back(now_ms),
            waiting.has_refused,
        )
    }

    #[cfg(test)]
    pub(crate) fn with_waiting_snapshot(waiting: engine::FolderWaitingSnapshot) -> Self {
        let (commands, _rx) = mpsc::channel(1);
        let (paused_tx, _paused_rx) = watch::channel(false);
        let (shutdown_tx, _shutdown_rx) = watch::channel(false);
        Self {
            inner: Some(Arc::new(HandleInner {
                commands,
                doc: Arc::new(Mutex::new(PublishedFolders {
                    doc: FoldersDocument {
                        v: 1,
                        ..FoldersDocument::default()
                    },
                    waiting,
                })),
                wake: Arc::new(Wake::default()),
                paused_tx,
                shutdown_tx,
            })),
        }
    }

    #[must_use]
    pub fn sealed_waiting(&self, now_ms: i64) -> u64 {
        let Some(ref inner) = self.inner else {
            return 0;
        };
        inner
            .doc
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .waiting
            .sealed_waiting(now_ms)
    }

    #[must_use]
    pub fn state_json(&self) -> String {
        let Some(ref inner) = self.inner else {
            return FoldersDocument {
                v: 1,
                ..FoldersDocument::default()
            }
            .encoded();
        };
        inner
            .doc
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .doc
            .encoded()
    }

    pub async fn check_path(&self, path: String) -> String {
        let Some(ref inner) = self.inner else {
            return serde_json::to_string(&PathCheckResult::Refused { path })
                .unwrap_or_else(|_| "{}".into());
        };
        let (tx, rx) = oneshot::channel();
        if inner
            .commands
            .send(Command::CheckPath {
                path: path.clone(),
                reply: tx,
            })
            .await
            .is_err()
        {
            return serde_json::to_string(&PathCheckResult::Refused { path })
                .unwrap_or_else(|_| "{}".into());
        }
        let result = rx.await.unwrap_or(PathCheckResult::Refused { path });
        serde_json::to_string(&result).unwrap_or_else(|_| "{}".into())
    }

    pub async fn action(&self, payload_json: &str) -> String {
        let Ok(req) = serde_json::from_str::<FolderActionRequest>(payload_json) else {
            return self.state_json();
        };
        let Some(ref inner) = self.inner else {
            return self.state_json();
        };
        let (tx, rx) = oneshot::channel();
        if inner
            .commands
            .send(Command::Action { req, reply: tx })
            .await
            .is_err()
        {
            return self.state_json();
        }
        rx.await
            .map(|doc| doc.encoded())
            .unwrap_or_else(|_| self.state_json())
    }

    pub fn set_computer_paused(&self, paused: bool) {
        if let Some(ref inner) = self.inner {
            let _ = inner.paused_tx.send(paused);
            inner.wake.nudge();
        }
    }

    pub fn restart_setup(&self) {
        if let Some(ref inner) = self.inner {
            inner.wake.restart();
        }
    }

    pub async fn shutdown(&self, task: tokio::task::JoinHandle<()>) {
        if let Some(ref inner) = self.inner {
            let _ = inner.shutdown_tx.send(true);
            inner.wake.nudge();
        }
        let _ = tokio::time::timeout(SHUTDOWN_TIMEOUT, task).await;
    }
}

/// Callback returning the current Obsidian vault & screenshots paths for
/// overlap detection.
pub type OverlapProvider = Arc<dyn Fn() -> OverlapContext + Send + Sync>;

/// Start the live folder source background worker.
pub fn start(
    upload: Arc<UploadClient>,
    state_dir: PathBuf,
    home: PathBuf,
    intake_state_dir: PathBuf,
    overlap_provider: OverlapProvider,
    sleep_rx: watch::Receiver<bool>,
) -> (FoldersHandle, Option<tokio::task::JoinHandle<()>>) {
    let transport: Arc<dyn FolderTransport> = Arc::new(wire::LinkTransport::new(upload));
    let clock = Arc::new(SystemClock);
    let initial = HostReadConditions {
        sleeping: *sleep_rx.borrow(),
        metered: false,
        power_saver: false,
    };
    let (cond_tx, cond_rx) = watch::channel(initial);
    let (ready_tx, ready_rx) = watch::channel(false);
    let (handle, task, wake, shutdown_rx) = start_inner_with_photo_edge(
        transport,
        state_dir,
        home,
        intake_state_dir,
        clock,
        overlap_provider,
        None,
        None,
        cond_rx,
        ready_rx,
        WorkerTimeouts::default(),
    );
    tokio::spawn(watch_host_conditions(
        sleep_rx,
        cond_tx,
        ready_tx,
        wake,
        shutdown_rx,
    ));
    (handle, Some(task))
}

pub fn start_with(
    transport: Arc<dyn FolderTransport>,
    state_dir: PathBuf,
    home: PathBuf,
    intake_state_dir: PathBuf,
    clock: Arc<dyn solstone_vault::Clock>,
    overlap_provider: OverlapProvider,
) -> (FoldersHandle, Option<tokio::task::JoinHandle<()>>) {
    let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
    let (_ready_tx, ready_rx) = watch::channel(true);
    let (handle, task, _wake, _shutdown_rx) = start_inner_with_photo_edge(
        transport,
        state_dir,
        home,
        intake_state_dir,
        clock,
        overlap_provider,
        None,
        None,
        cond_rx,
        ready_rx,
        WorkerTimeouts::default(),
    );
    (handle, Some(task))
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn start_inner(
    transport: Arc<dyn FolderTransport>,
    state_dir: PathBuf,
    home: PathBuf,
    intake_state_dir: PathBuf,
    clock: Arc<dyn solstone_vault::Clock>,
    overlap_provider: OverlapProvider,
    fs_impl: Arc<dyn FolderFs>,
    conditions_rx: watch::Receiver<HostReadConditions>,
    conditions_ready: watch::Receiver<bool>,
    timeouts: WorkerTimeouts,
) -> (
    FoldersHandle,
    tokio::task::JoinHandle<()>,
    Arc<Wake>,
    watch::Receiver<bool>,
) {
    start_inner_with_photo_edge(
        transport,
        state_dir,
        home,
        intake_state_dir,
        clock,
        overlap_provider,
        Some(fs_impl),
        None,
        conditions_rx,
        conditions_ready,
        timeouts,
    )
}

type PhotoEdgeFactory = Box<dyn FnOnce(Arc<PhotoIoCounters>) -> Arc<dyn PhotoEdge> + Send>;

#[allow(clippy::too_many_arguments)]
fn start_inner_with_photo_edge(
    transport: Arc<dyn FolderTransport>,
    state_dir: PathBuf,
    home: PathBuf,
    intake_state_dir: PathBuf,
    clock: Arc<dyn solstone_vault::Clock>,
    overlap_provider: OverlapProvider,
    fs_impl: Option<Arc<dyn FolderFs>>,
    photo_edge_factory: Option<PhotoEdgeFactory>,
    conditions_rx: watch::Receiver<HostReadConditions>,
    conditions_ready: watch::Receiver<bool>,
    timeouts: WorkerTimeouts,
) -> (
    FoldersHandle,
    tokio::task::JoinHandle<()>,
    Arc<Wake>,
    watch::Receiver<bool>,
) {
    let mut engine = Engine::open(state_dir, home, clock);
    let intake_dir = intake_state_dir;
    engine.set_intake_hook(Arc::new(move |id| {
        crate::source_intake::add_folder_item(&intake_dir, id);
    }));
    let counters = engine.photo_counters();
    let fs_impl: Arc<dyn FolderFs> =
        fs_impl.unwrap_or_else(|| Arc::new(CountingFolderFs::new(Arc::clone(&counters))));
    let photo_edge: Arc<dyn PhotoEdge> = match photo_edge_factory {
        Some(factory) => factory(counters),
        None => Arc::new(SystemPhotoEdge::new(counters)),
    };

    let initial_doc = engine.document_with_conditions(
        Vec::new(),
        FacetsAvailability::Unpaired,
        false,
        transport.is_paired(),
        transport.is_offline(),
        None,
        *conditions_rx.borrow(),
    );
    let initial_waiting = engine.waiting_snapshot(None);
    let doc = Arc::new(Mutex::new(PublishedFolders {
        doc: initial_doc,
        waiting: initial_waiting,
    }));
    let (cmd_tx, cmd_rx) = mpsc::channel(32);
    let wake = Arc::new(Wake::default());
    let (paused_tx, paused_rx) = watch::channel(false);
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    engine.set_called_away(called_away(cmd_tx.downgrade(), shutdown_rx.clone()));

    let handle = FoldersHandle {
        inner: Some(Arc::new(HandleInner {
            commands: cmd_tx,
            doc: Arc::clone(&doc),
            wake: Arc::clone(&wake),
            paused_tx,
            shutdown_tx,
        })),
    };

    let task = tokio::spawn(run_worker(
        engine,
        transport,
        doc,
        cmd_rx,
        Arc::clone(&wake),
        paused_rx,
        conditions_rx,
        conditions_ready,
        shutdown_rx.clone(),
        overlap_provider,
        fs_impl,
        photo_edge,
        timeouts,
    ));
    (handle, task, wake, shutdown_rx)
}

/// A choice, or quitting, doesn't wait for a long look to read every file.
fn called_away(
    commands: mpsc::WeakSender<Command>,
    quitting: watch::Receiver<bool>,
) -> engine::CalledAwayHook {
    Arc::new(move || engine::CalledAway {
        command: commands
            .upgrade()
            .is_some_and(|commands| commands.capacity() < commands.max_capacity()),
        quitting: *quitting.borrow(),
    })
}

struct ResetBoolOnDrop(watch::Sender<bool>);

impl Drop for ResetBoolOnDrop {
    fn drop(&mut self) {
        let _ = self.0.send(false);
    }
}

async fn watch_host_conditions(
    mut sleep_rx: watch::Receiver<bool>,
    cond_tx: watch::Sender<HostReadConditions>,
    ready_tx: watch::Sender<bool>,
    wake: Arc<Wake>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let (nm_tx, mut nm_rx) = watch::channel(false);
    let (pp_tx, mut pp_rx) = watch::channel(false);
    let (nm_ready_tx, nm_ready_rx) = oneshot::channel();
    let (pp_ready_tx, pp_ready_rx) = oneshot::channel();

    let nm_shutdown = shutdown_rx.clone();
    let pp_shutdown = shutdown_rx.clone();
    let nm_task = tokio::spawn(watch_network_metered(nm_tx, nm_ready_tx, nm_shutdown));
    let pp_task = tokio::spawn(watch_power_saver(pp_tx, pp_ready_tx, pp_shutdown));

    let wake_ready = Arc::clone(&wake);
    let ready_task = tokio::spawn(async move {
        let _ = nm_ready_rx.await;
        let _ = pp_ready_rx.await;
        let _ = ready_tx.send(true);
        wake_ready.nudge();
    });

    let publish = |sleeping: bool, metered: bool, power_saver: bool| {
        let next = HostReadConditions {
            sleeping,
            metered,
            power_saver,
        };
        if *cond_tx.borrow() != next {
            let _ = cond_tx.send(next);
            wake.nudge();
        }
    };

    let mut nm_open = true;
    let mut pp_open = true;
    loop {
        if *shutdown_rx.borrow() {
            break;
        }
        publish(*sleep_rx.borrow(), *nm_rx.borrow(), *pp_rx.borrow());
        tokio::select! {
            res = shutdown_rx.changed() => {
                if res.is_err() || *shutdown_rx.borrow() {
                    break;
                }
            }
            res = sleep_rx.changed() => {
                if res.is_err() {
                    break;
                }
            }
            res = nm_rx.changed(), if nm_open => {
                if res.is_err() {
                    nm_open = false;
                }
            }
            res = pp_rx.changed(), if pp_open => {
                if res.is_err() {
                    pp_open = false;
                }
            }
        }
    }
    nm_task.abort();
    pp_task.abort();
    ready_task.abort();
}

async fn watch_network_metered(
    tx: watch::Sender<bool>,
    ready_tx: oneshot::Sender<()>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let guard = ResetBoolOnDrop(tx);
    let Ok(connection) = zbus::Connection::system().await else {
        let _ = ready_tx.send(());
        return;
    };
    let Ok(proxy) = zbus::Proxy::new(
        &connection,
        NETWORK_MANAGER_BUS,
        NETWORK_MANAGER_PATH,
        NETWORK_MANAGER_BUS,
    )
    .await
    else {
        let _ = ready_tx.send(());
        return;
    };
    let mut changes = proxy.receive_property_changed::<u32>("Metered").await;
    if let Ok(value) = proxy.get_property::<u32>("Metered").await {
        let _ = guard.0.send(is_metered(value));
    }
    let _ = ready_tx.send(());
    loop {
        tokio::select! {
            res = shutdown_rx.changed() => {
                if res.is_err() || *shutdown_rx.borrow() {
                    break;
                }
            }
            change = changes.next() => {
                let Some(change) = change else {
                    break;
                };
                if let Ok(value) = change.get().await {
                    let _ = guard.0.send(is_metered(value));
                }
            }
        }
    }
}

async fn watch_power_saver(
    tx: watch::Sender<bool>,
    ready_tx: oneshot::Sender<()>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let guard = ResetBoolOnDrop(tx);
    let Ok(connection) = zbus::Connection::system().await else {
        let _ = ready_tx.send(());
        return;
    };
    let candidates = [
        (
            UPOWER_PROFILES_BUS,
            UPOWER_PROFILES_PATH,
            UPOWER_PROFILES_BUS,
        ),
        (
            HADESS_PROFILES_BUS,
            HADESS_PROFILES_PATH,
            HADESS_PROFILES_BUS,
        ),
    ];
    let mut active_proxy = None;
    let mut initial = None;
    for (bus, path, iface) in candidates {
        let Ok(proxy) = zbus::Proxy::new(&connection, bus, path, iface).await else {
            continue;
        };
        if let Ok(profile) = proxy.get_property::<String>("ActiveProfile").await {
            initial = Some(profile);
            active_proxy = Some(proxy);
            break;
        }
    }
    let Some(proxy) = active_proxy else {
        let _ = ready_tx.send(());
        return;
    };
    let mut changes = proxy
        .receive_property_changed::<String>("ActiveProfile")
        .await;
    if let Some(profile) = initial {
        let _ = guard.0.send(is_power_saver(&profile));
    }
    if let Ok(profile) = proxy.get_property::<String>("ActiveProfile").await {
        let _ = guard.0.send(is_power_saver(&profile));
    }
    let _ = ready_tx.send(());
    loop {
        tokio::select! {
            res = shutdown_rx.changed() => {
                if res.is_err() || *shutdown_rx.borrow() {
                    break;
                }
            }
            change = changes.next() => {
                let Some(change) = change else {
                    break;
                };
                if let Ok(profile) = change.get().await {
                    let _ = guard.0.send(is_power_saver(&profile));
                }
            }
        }
    }
}

async fn bounded_normalize(
    io_gate: &FolderIoGate,
    raw_path: PathBuf,
    timeout: Duration,
) -> PathBuf {
    let key = raw_path.clone();
    let fallback = raw_path.clone();
    io_gate
        .run(key, timeout, move |_cancel| {
            classify::normalize_path(&raw_path)
        })
        .await
        .unwrap_or(fallback)
}

async fn bounded_probe(
    io_gate: &FolderIoGate,
    fs_impl: &Arc<dyn FolderFs>,
    raw_path: PathBuf,
    timeout: Duration,
) -> Option<PathBuf> {
    let fs_ref = Arc::clone(fs_impl);
    let key = raw_path.clone();
    io_gate
        .run(key, timeout, move |_cancel| fs_ref.probe_path(&raw_path))
        .await
        .ok()
        .flatten()
}

async fn bounded_walk(
    io_gate: &FolderIoGate,
    fs_impl: &Arc<dyn FolderFs>,
    root: PathBuf,
    recents: crate::screenshots::proof::Recents,
    include_software_packages: bool,
    timeout: Duration,
) -> Result<Result<engine::WalkOutcome, ListingError>, IoBoundError> {
    let fs_ref = Arc::clone(fs_impl);
    let key = root.clone();
    io_gate
        .run(key, timeout, move |cancel| {
            let empty_cache = HashMap::new();
            fs_ref.walk_with_options(
                &root,
                &recents,
                &cancel,
                &empty_cache,
                include_software_packages,
            )
        })
        .await
}

async fn bounded_walk_cached(
    io_gate: &FolderIoGate,
    fs_impl: &Arc<dyn FolderFs>,
    root: PathBuf,
    recents: crate::screenshots::proof::Recents,
    png_cache: Arc<HashMap<engine::PngStamp, bool>>,
    include_software_packages: bool,
    timeout: Duration,
) -> Result<Result<engine::WalkOutcome, ListingError>, IoBoundError> {
    let fs_ref = Arc::clone(fs_impl);
    let key = root.clone();
    io_gate
        .run(key, timeout, move |cancel| {
            fs_ref.walk_with_options(
                &root,
                &recents,
                &cancel,
                &png_cache,
                include_software_packages,
            )
        })
        .await
}

async fn bounded_check_files(
    io_gate: &FolderIoGate,
    fs_impl: &Arc<dyn FolderFs>,
    root: PathBuf,
    paths: Vec<String>,
    timeout: Duration,
) -> HashMap<String, FileCheck> {
    if paths.is_empty() {
        return HashMap::new();
    }
    let fs_ref = Arc::clone(fs_impl);
    let key = root.clone();
    io_gate
        .run(key, timeout, move |cancel| {
            let mut out = HashMap::with_capacity(paths.len());
            for rel in paths {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    out.insert(rel, FileCheck::Unavailable);
                    continue;
                }
                let status = fs_ref.check_file(&root, &rel);
                out.insert(rel, status);
            }
            out
        })
        .await
        .unwrap_or_default()
}

fn local_device_name() -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && s.len() <= 64)
        .unwrap_or_else(|| "Linux".to_owned())
}

async fn bounded_photo_probes(
    io_gate: &FolderIoGate,
    photo_edge: &Arc<dyn PhotoEdge>,
    root: PathBuf,
    probes: Vec<PhotoMetadataProbeRequest>,
    allow_remote: bool,
    timeout: Duration,
) -> Vec<PhotoMetadataProbeResult> {
    if probes.is_empty() {
        return Vec::new();
    }
    let edge = Arc::clone(photo_edge);
    let key = root.clone();
    io_gate
        .run(key, timeout, move |cancel| {
            let mut results = Vec::with_capacity(probes.len());
            for req in probes {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                let outcome = edge.inspect_metadata(
                    &root,
                    &req.rel_path,
                    req.sidecar_path.as_deref(),
                    req.sidecar_state,
                    allow_remote,
                );
                results.push(PhotoMetadataProbeResult {
                    request: req,
                    outcome,
                });
            }
            results
        })
        .await
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
async fn bounded_prepare_photo_wanted(
    io_gate: &FolderIoGate,
    photo_edge: &Arc<dyn PhotoEdge>,
    root: PathBuf,
    prep: WantedPhotoPrep,
    allow_remote: bool,
    folder_healthy: bool,
    timeout: Duration,
) -> Option<WantedPreparationOutcome> {
    let edge = Arc::clone(photo_edge);
    let key = root.clone();
    io_gate
        .run(key, timeout, move |cancel| {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return WantedPreparationOutcome::HoldOffline;
            }
            prep.prepare_wanted_upload(&*edge, &root, allow_remote, folder_healthy)
        })
        .await
        .ok()
}

fn photo_sync_interrupted(
    shutdown_rx: &watch::Receiver<bool>,
    wake: &Wake,
    commands: &mpsc::Receiver<Command>,
) -> bool {
    *shutdown_rx.borrow() || wake.restart_pending() || !commands.is_empty() || commands.is_closed()
}

fn photo_delivery_stopped(
    shutdown_rx: &watch::Receiver<bool>,
    wake: &Wake,
    paused_rx: &watch::Receiver<bool>,
    commands: &mpsc::Receiver<Command>,
) -> bool {
    photo_sync_interrupted(shutdown_rx, wake, commands) || *paused_rx.borrow()
}

#[allow(clippy::too_many_arguments)]
async fn sync_folder_photos(
    state: &mut Option<Engine>,
    transport: &Arc<dyn FolderTransport>,
    doc_slot: &Arc<Mutex<PublishedFolders>>,
    facets: &[FacetOption],
    facets_state: FacetsAvailability,
    paused_rx: &watch::Receiver<bool>,
    conditions_rx: &watch::Receiver<HostReadConditions>,
    shutdown_rx: &watch::Receiver<bool>,
    wake: &Arc<Wake>,
    commands: &mpsc::Receiver<Command>,
    io_gate: &FolderIoGate,
    photo_edge: &Arc<dyn PhotoEdge>,
    device_name: &str,
    folder_listed: Option<bool>,
    photo_cap: &mut Option<(Capability, Instant)>,
) {
    let disable_feature = |photo_cap: &mut Option<(Capability, Instant)>| {
        *photo_cap = Some((Capability::NotListed, Instant::now() + CAPABILITY_RETRY));
    };

    // 1. Flush pending turn-offs strictly scoped to each turned-off/removed folder.
    let turn_offs = folder_worker::with_state(state, |eng| eng.pending_photo_turn_offs())
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    for folder_id in turn_offs {
        if *shutdown_rx.borrow() || wake.restart_pending() {
            return;
        }
        let req = FolderPhotoConfigureRequest {
            folder_id: folder_id.clone(),
            turn_off: true,
            ..FolderPhotoConfigureRequest::default()
        };
        match transport.photo_configure(req).await {
            PhotoRouteOutcome::Ok(_)
            | PhotoRouteOutcome::Rejected {
                status: 400 | 404, ..
            } => {
                let id_done = folder_id.clone();
                let _ = folder_worker::with_state(state, move |eng| {
                    eng.mark_photo_turn_off_completed(&id_done);
                })
                .await;
            }
            PhotoRouteOutcome::Disabled => {
                disable_feature(photo_cap);
                let _ = folder_worker::with_state(state, |eng| {
                    eng.set_journal_lists_folder_photos(Some(false));
                })
                .await;
                return;
            }
            PhotoRouteOutcome::Forbidden => return,
            PhotoRouteOutcome::ScanBusy
            | PhotoRouteOutcome::ScanRestart
            | PhotoRouteOutcome::Transient
            | PhotoRouteOutcome::Rejected { .. } => {}
        }
    }

    let folder_ids = folder_worker::with_state(state, |eng| eng.photo_sync_folder_ids())
        .await
        .ok()
        .flatten()
        .unwrap_or_default();

    for folder_id in folder_ids {
        if photo_sync_interrupted(shutdown_rx, wake, commands) {
            break;
        }
        let paused_now = *paused_rx.borrow();
        let dev_name = device_name.to_owned();

        // 2. Status report (offline/attention, recovery, or post-restart device_cid hydration).
        let id_st = folder_id.clone();
        let dev_st = dev_name.clone();
        let status_req = folder_worker::with_state(state, move |eng| {
            eng.next_photo_status_report(&id_st, &dev_st, paused_now)
        })
        .await
        .ok()
        .flatten()
        .flatten();
        if let Some(req) = status_req {
            let access_state = req.access_state.clone();
            let attention_code = req.attention_code.clone();
            match transport.photo_status(req).await {
                PhotoRouteOutcome::Ok(resp) => {
                    let id_ok = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_status_reported(
                            &id_ok,
                            access_state,
                            attention_code,
                            resp.status,
                        );
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanBusy | PhotoRouteOutcome::Transient => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    continue;
                }
                PhotoRouteOutcome::ScanRestart => {
                    let id_rs = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_restart(&id_rs);
                    })
                    .await;
                }
                PhotoRouteOutcome::Rejected { .. } => {
                    let id_rj = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_initial_seed_reconcile_existing(&id_rj);
                    })
                    .await;
                }
            }
        }

        // 3. Initial, 0-item bootstrap, or restart full scan.
        if photo_sync_interrupted(shutdown_rx, wake, commands) {
            break;
        }
        let id_scan = folder_id.clone();
        let dev_scan = dev_name.clone();
        let full_scan = folder_worker::with_state(state, move |eng| {
            eng.next_photo_full_scan(&id_scan, &dev_scan)
        })
        .await
        .ok()
        .flatten()
        .flatten();
        if let Some((start_req, batches, finish_req)) = full_scan {
            let mut scan_ok = true;
            match transport.photo_scan_start(start_req).await {
                PhotoRouteOutcome::Ok(resp) => {
                    let id_hy = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_started(&id_hy, resp.collection);
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanBusy
                | PhotoRouteOutcome::Transient
                | PhotoRouteOutcome::ScanRestart
                | PhotoRouteOutcome::Rejected { .. } => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    scan_ok = false;
                }
            }
            if scan_ok {
                for batch in batches {
                    if *shutdown_rx.borrow() || wake.restart_pending() {
                        scan_ok = false;
                        break;
                    }
                    match transport.photo_scan_batch(batch).await {
                        PhotoRouteOutcome::Ok(_) => {}
                        PhotoRouteOutcome::Disabled => {
                            disable_feature(photo_cap);
                            let _ = folder_worker::with_state(state, |eng| {
                                eng.set_journal_lists_folder_photos(Some(false));
                            })
                            .await;
                            return;
                        }
                        PhotoRouteOutcome::Forbidden => return,
                        PhotoRouteOutcome::ScanRestart => {
                            let id_rs = folder_id.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_scan_restart(&id_rs);
                            })
                            .await;
                            scan_ok = false;
                            break;
                        }
                        PhotoRouteOutcome::ScanBusy
                        | PhotoRouteOutcome::Transient
                        | PhotoRouteOutcome::Rejected { .. } => {
                            let id_bo = folder_id.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_retry_backoff(&id_bo);
                            })
                            .await;
                            scan_ok = false;
                            break;
                        }
                    }
                }
            }
            if scan_ok {
                match transport.photo_scan_finish(finish_req).await {
                    PhotoRouteOutcome::Ok(resp) => {
                        let id_fin = folder_id.clone();
                        let _ = folder_worker::with_state(state, move |eng| {
                            eng.mark_photo_full_scan_completed(&id_fin, resp.status);
                        })
                        .await;
                    }
                    PhotoRouteOutcome::Disabled => {
                        disable_feature(photo_cap);
                        let _ = folder_worker::with_state(state, |eng| {
                            eng.set_journal_lists_folder_photos(Some(false));
                        })
                        .await;
                        return;
                    }
                    PhotoRouteOutcome::Forbidden => return,
                    PhotoRouteOutcome::ScanRestart => {
                        let id_rs = folder_id.clone();
                        let _ = folder_worker::with_state(state, move |eng| {
                            eng.mark_photo_scan_restart(&id_rs);
                        })
                        .await;
                        continue;
                    }
                    PhotoRouteOutcome::ScanBusy
                    | PhotoRouteOutcome::Transient
                    | PhotoRouteOutcome::Rejected { .. } => {
                        let id_bo = folder_id.clone();
                        let _ = folder_worker::with_state(state, move |eng| {
                            eng.mark_photo_retry_backoff(&id_bo);
                        })
                        .await;
                        continue;
                    }
                }
            } else {
                continue;
            }
        }

        // 4. Flush pending owner configuration (conditional initial_range, locally edited settings).
        if photo_sync_interrupted(shutdown_rx, wake, commands) {
            break;
        }
        let id_cfg = folder_id.clone();
        let cfg_req =
            folder_worker::with_state(state, move |eng| eng.next_photo_configure(&id_cfg))
                .await
                .ok()
                .flatten()
                .flatten();
        if let Some(req) = cfg_req {
            match transport.photo_configure(req.clone()).await {
                PhotoRouteOutcome::Ok(status) => {
                    let id_ok = folder_id.clone();
                    let sent = req;
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_configure_applied(&id_ok, &sent, status);
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanRestart => {
                    let id_rs = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_restart(&id_rs);
                    })
                    .await;
                    continue;
                }
                PhotoRouteOutcome::ScanBusy
                | PhotoRouteOutcome::Transient
                | PhotoRouteOutcome::Rejected { .. } => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    continue;
                }
            }
        }

        // 5. Push chunked incremental changes (arrivals, renames, edits, removals).
        if photo_sync_interrupted(shutdown_rx, wake, commands) {
            break;
        }
        let id_chg = folder_id.clone();
        let changes = folder_worker::with_state(state, move |eng| eng.next_photo_changes(&id_chg))
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut changes_ok = true;
        for chg in changes {
            if photo_sync_interrupted(shutdown_rx, wake, commands) {
                changes_ok = false;
                break;
            }
            match transport.photo_scan_changes(chg.clone()).await {
                PhotoRouteOutcome::Ok(resp) => {
                    let id_ok = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_changes_applied(&id_ok, &chg, resp.status);
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanRestart => {
                    let id_rs = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_restart(&id_rs);
                    })
                    .await;
                    changes_ok = false;
                    break;
                }
                PhotoRouteOutcome::ScanBusy
                | PhotoRouteOutcome::Transient
                | PhotoRouteOutcome::Rejected { .. } => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    changes_ok = false;
                    break;
                }
            }
        }
        if !changes_ok {
            continue;
        }

        // 6. Poll leased wanted items when active and unpaused.
        if photo_sync_interrupted(shutdown_rx, wake, commands) {
            break;
        }
        let paused_now = *paused_rx.borrow();
        let id_poll = folder_id.clone();
        let should_poll = folder_worker::with_state(state, move |eng| {
            eng.can_poll_photo_wanted(&id_poll, paused_now)
        })
        .await
        .ok()
        .flatten()
        .unwrap_or(false);
        if should_poll {
            match transport.photo_wanted(folder_id.clone(), 20).await {
                PhotoRouteOutcome::Ok(resp) => {
                    let id_w = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.record_photo_wanted(
                            &id_w,
                            resp.collection,
                            resp.selection_revision,
                            resp.paused,
                            resp.range,
                            resp.wanted,
                        );
                    })
                    .await;
                }
                PhotoRouteOutcome::Disabled => {
                    disable_feature(photo_cap);
                    let _ = folder_worker::with_state(state, |eng| {
                        eng.set_journal_lists_folder_photos(Some(false));
                    })
                    .await;
                    return;
                }
                PhotoRouteOutcome::Forbidden => return,
                PhotoRouteOutcome::ScanRestart => {
                    let id_rs = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_scan_restart(&id_rs);
                    })
                    .await;
                    continue;
                }
                PhotoRouteOutcome::ScanBusy
                | PhotoRouteOutcome::Transient
                | PhotoRouteOutcome::Rejected { .. } => {
                    let id_bo = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_retry_backoff(&id_bo);
                    })
                    .await;
                    continue;
                }
            }
        }

        // 7. Prepare and deliver leased wanted items outside Engine lock.
        if photo_sync_interrupted(shutdown_rx, wake, commands) {
            break;
        }
        let paused_now = *paused_rx.borrow();
        let cond_now = *conditions_rx.borrow();
        let id_prep = folder_id.clone();
        let prep_ctx = folder_worker::with_state(state, move |eng| {
            eng.photo_wanted_prep_context(&id_prep, paused_now, cond_now)
        })
        .await
        .ok()
        .flatten()
        .flatten();
        if let Some((root, allow_remote, folder_healthy, preps)) = prep_ctx {
            for prep in preps {
                if photo_delivery_stopped(shutdown_rx, wake, paused_rx, commands) {
                    break;
                }
                let cand_id_for_nw = prep.item().candidate_id.clone();
                let wrev_for_nw = prep.item().wanted_revision.clone();
                let allow_remote_now =
                    allow_remote && conditions_rx.borrow().hold_reason().is_none();
                let Some(prepared) = bounded_prepare_photo_wanted(
                    io_gate,
                    photo_edge,
                    root.clone(),
                    prep,
                    allow_remote_now,
                    folder_healthy,
                    PHOTO_PREPARE_TIMEOUT,
                )
                .await
                else {
                    break;
                };
                if photo_delivery_stopped(shutdown_rx, wake, paused_rx, commands) {
                    break;
                }
                match prepared {
                    WantedPreparationOutcome::NeedsCollectionHydration
                    | WantedPreparationOutcome::HoldOffline => {
                        break;
                    }
                    WantedPreparationOutcome::Upload {
                        filename,
                        bytes,
                        meta_photo,
                        captured_at,
                    } => {
                        let submitted_meta = meta_photo.clone();
                        match transport
                            .upload_collection_photo(filename, bytes, meta_photo, captured_at)
                            .await
                        {
                            PhotoUploadOutcome::Receipt(ack) => {
                                let id_rcpt = folder_id.clone();
                                let released = folder_worker::with_state(state, move |eng| {
                                    eng.apply_photo_receipt_ack(&id_rcpt, &submitted_meta, &ack)
                                })
                                .await
                                .ok()
                                .flatten()
                                .unwrap_or(false);
                                if !released {
                                    break;
                                }
                                let paused_snap = *paused_rx.borrow();
                                let cond_snap = *conditions_rx.borrow();
                                publish_snapshot(
                                    state,
                                    doc_slot,
                                    facets,
                                    facets_state,
                                    paused_snap,
                                    cond_snap,
                                    &**transport,
                                    folder_listed,
                                )
                                .await;
                            }
                            PhotoUploadOutcome::NotWanted { .. } => {
                                let id_nw = folder_id.clone();
                                let cand_id = cand_id_for_nw;
                                let wrev = wrev_for_nw;
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.release_photo_wanted_not_wanted(&id_nw, &cand_id, &wrev);
                                })
                                .await;
                            }
                            PhotoUploadOutcome::Hold { .. }
                            | PhotoUploadOutcome::StaleCapability => {
                                break;
                            }
                            PhotoUploadOutcome::Attention { .. } => {
                                let id_bo = folder_id.clone();
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.mark_photo_retry_backoff(&id_bo);
                                })
                                .await;
                                break;
                            }
                            PhotoUploadOutcome::Forbidden => return,
                        }
                    }
                    WantedPreparationOutcome::NonCopy(report) => {
                        let rep_status = report.status;
                        if rep_status == WantedNonCopyStatus::RevisionChanged {
                            let id_rc = folder_id.clone();
                            let cid = report.candidate_id.clone();
                            let cur_rev = report.current_revision.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_revision_changed(&id_rc, &cid, cur_rev.as_deref());
                            })
                            .await;
                        }
                        let cid = report.candidate_id.clone();
                        let wrev = report.wanted_revision.clone();
                        match transport.photo_non_copy(report).await {
                            PhotoRouteOutcome::Ok(_) => {
                                let id_nc = folder_id.clone();
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.release_photo_wanted_after_non_copy(
                                        &id_nc, &cid, &wrev, rep_status,
                                    );
                                })
                                .await;
                            }
                            PhotoRouteOutcome::Disabled => {
                                disable_feature(photo_cap);
                                let _ = folder_worker::with_state(state, |eng| {
                                    eng.set_journal_lists_folder_photos(Some(false));
                                })
                                .await;
                                return;
                            }
                            PhotoRouteOutcome::Forbidden => return,
                            PhotoRouteOutcome::ScanRestart => {
                                let id_rs = folder_id.clone();
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.mark_photo_scan_restart(&id_rs);
                                })
                                .await;
                                break;
                            }
                            PhotoRouteOutcome::ScanBusy
                            | PhotoRouteOutcome::Transient
                            | PhotoRouteOutcome::Rejected { .. } => {
                                let id_bo = folder_id.clone();
                                let _ = folder_worker::with_state(state, move |eng| {
                                    eng.mark_photo_retry_backoff(&id_bo);
                                })
                                .await;
                                break;
                            }
                        }
                    }
                }
            }
        }

        // 8. Immediate trailing status refresh when wanted-poll drift or landed
        //    receipts invalidated the cached PhotoCollectionStatus.
        if !photo_sync_interrupted(shutdown_rx, wake, commands) {
            let id_ref = folder_id.clone();
            let needs_refresh = folder_worker::with_state(state, move |eng| {
                eng.needs_immediate_photo_status_refresh(&id_ref)
            })
            .await
            .ok()
            .flatten()
            .unwrap_or(false);
            if needs_refresh {
                let paused_now = *paused_rx.borrow();
                let id_st = folder_id.clone();
                let dev_st = dev_name.clone();
                let status_req = folder_worker::with_state(state, move |eng| {
                    eng.next_photo_status_report(&id_st, &dev_st, paused_now)
                })
                .await
                .ok()
                .flatten()
                .flatten();
                if let Some(req) = status_req {
                    let access_state = req.access_state.clone();
                    let attention_code = req.attention_code.clone();
                    match transport.photo_status(req).await {
                        PhotoRouteOutcome::Ok(resp) => {
                            let id_ok = folder_id.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_status_reported(
                                    &id_ok,
                                    access_state,
                                    attention_code,
                                    resp.status,
                                );
                            })
                            .await;
                        }
                        PhotoRouteOutcome::Disabled => {
                            disable_feature(photo_cap);
                            let _ = folder_worker::with_state(state, |eng| {
                                eng.set_journal_lists_folder_photos(Some(false));
                            })
                            .await;
                            return;
                        }
                        PhotoRouteOutcome::Forbidden => return,
                        PhotoRouteOutcome::ScanRestart => {
                            let id_rs = folder_id.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.mark_photo_scan_restart(&id_rs);
                            })
                            .await;
                        }
                        PhotoRouteOutcome::ScanBusy
                        | PhotoRouteOutcome::Transient
                        | PhotoRouteOutcome::Rejected { .. } => {}
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_worker(
    engine: Engine,
    transport: Arc<dyn FolderTransport>,
    doc_slot: Arc<Mutex<PublishedFolders>>,
    mut commands: mpsc::Receiver<Command>,
    wake: Arc<Wake>,
    paused_rx: watch::Receiver<bool>,
    conditions_rx: watch::Receiver<HostReadConditions>,
    mut conditions_ready: watch::Receiver<bool>,
    shutdown_rx: watch::Receiver<bool>,
    overlap_provider: OverlapProvider,
    fs_impl: Arc<dyn FolderFs>,
    photo_edge: Arc<dyn PhotoEdge>,
    timeouts: WorkerTimeouts,
) {
    let mut state = Some(engine);
    let mut cap_cache = CapabilityCache::default();
    let mut photo_cap: Option<(Capability, Instant)> = None;
    let mut schedule = CheckSchedule::default();
    let mut facets: Vec<FacetOption> = Vec::new();
    let mut facets_state = FacetsAvailability::Unpaired;
    let mut supported_until = None;
    let io_gate = FolderIoGate::default();
    let mut last_conditions = *conditions_rx.borrow();
    let mut last_paused = *paused_rx.borrow();
    let device_name = local_device_name();

    loop {
        if *shutdown_rx.borrow() {
            break;
        }
        let computer_paused = *paused_rx.borrow();
        let conditions = *conditions_rx.borrow();
        if (last_paused && !computer_paused)
            || (last_conditions.hold_reason().is_some() && conditions.hold_reason().is_none())
        {
            schedule.defer(Duration::ZERO);
        }
        last_paused = computer_paused;
        last_conditions = conditions;

        if wake.take_restart() {
            cap_cache.clear();
            photo_cap = None;
            supported_until = None;
            facets.clear();
            let _ = folder_worker::with_state(&mut state, |eng| {
                eng.set_journal_lists_folder_photos(None);
                eng.restart_setup();
            })
            .await;
        }

        if schedule.due() {
            let is_back = folder_worker::with_state(&mut state, |eng| {
                eng.save_what_is_owed();
                eng.read_list_again()
            })
            .await;
            if matches!(is_back, Ok(Some(true))) {
                cap_cache.clear();
                photo_cap = None;
                supported_until = None;
            }
            let paired = transport.is_paired();
            let listed = if paired {
                let listed = cap_cache.check(&*transport, CAPABILITY_RETRY).await;
                let now_inst = Instant::now();
                let need_photo_cap = match photo_cap {
                    Some((Capability::Supported, _)) => false,
                    Some((_, until)) => now_inst >= until,
                    None => true,
                };
                if need_photo_cap {
                    let cap = transport.folder_photos_capability().await;
                    let listed_photos = match cap {
                        Capability::Supported => Some(true),
                        Capability::NotListed => Some(false),
                        Capability::Unknown => None,
                    };
                    photo_cap = Some((cap, now_inst + CAPABILITY_RETRY));
                    let _ = folder_worker::with_state(&mut state, move |eng| {
                        eng.set_journal_lists_folder_photos(listed_photos);
                    })
                    .await;
                }
                if listed
                    && supported_until.is_none_or(|until| Instant::now() >= until)
                    && let Some(sup) = transport.fetch_supported().await
                {
                    let _ = folder_worker::with_state(&mut state, move |eng| {
                        eng.set_supported_list(sup);
                    })
                    .await;
                    supported_until = Some(Instant::now() + Duration::from_secs(300));
                }
                listed
            } else {
                false
            };

            let _ = folder_worker::with_state(&mut state, |eng| eng.release_setting_up_revisions())
                .await;

            // Walk each active/paused folder outside `with_state`, bounded so a
            // stalled mount times out cleanly without stranding `Engine`.
            // Skip reading `recently-used.xbel` entirely when no folder is active/paused.
            let scan_inputs = folder_worker::with_state(&mut state, |eng| {
                let targets = eng.active_scan_targets();
                if targets.is_empty() {
                    return (Vec::new(), crate::screenshots::proof::Recents::default());
                }
                let recents = eng.load_recents();
                let targets_with_cache: Vec<_> = targets
                    .into_iter()
                    .map(|(id, root)| {
                        let png_cache = eng.png_mark_cache_snapshot(&id);
                        let include_sw = eng.includes_software_packages(&id);
                        (id, root, png_cache, include_sw)
                    })
                    .collect();
                (targets_with_cache, recents)
            })
            .await
            .ok()
            .flatten();
            if let Some((targets, recents)) = scan_inputs {
                for (folder_id, root, png_cache, include_sw) in targets {
                    if *shutdown_rx.borrow() || wake.restart_pending() {
                        break;
                    }
                    match bounded_walk_cached(
                        &io_gate,
                        &fs_impl,
                        root,
                        recents.clone(),
                        png_cache,
                        include_sw,
                        timeouts.walk,
                    )
                    .await
                    {
                        Ok(Ok(walk)) => {
                            let paused_probe = *paused_rx.borrow();
                            let cond_probe = *conditions_rx.borrow();
                            let id_plan = folder_id.clone();
                            let Some((walk, probe_plan)) =
                                folder_worker::with_state(&mut state, move |eng| {
                                    let plan = eng.plan_photo_metadata_probes(
                                        &id_plan,
                                        &walk,
                                        paused_probe,
                                        cond_probe,
                                    );
                                    (walk, plan)
                                })
                                .await
                                .ok()
                                .flatten()
                            else {
                                continue;
                            };
                            let (probes, allow_remote) = match probe_plan {
                                Some((probe_root, allow_remote, reqs)) => (
                                    bounded_photo_probes(
                                        &io_gate,
                                        &photo_edge,
                                        probe_root,
                                        reqs,
                                        allow_remote,
                                        PHOTO_PROBE_TIMEOUT,
                                    )
                                    .await,
                                    allow_remote,
                                ),
                                None => (Vec::new(), false),
                            };
                            let id_apply = folder_id.clone();
                            let _ = folder_worker::with_state(&mut state, move |eng| {
                                eng.apply_walk_with_photo_probes(
                                    &id_apply,
                                    Ok(walk),
                                    probes,
                                    allow_remote,
                                );
                            })
                            .await;
                        }
                        Ok(Err(walk_err)) => {
                            let id_apply = folder_id.clone();
                            let _ = folder_worker::with_state(&mut state, move |eng| {
                                eng.apply_walk(&id_apply, Err(walk_err));
                            })
                            .await;
                        }
                        Err(_) => {
                            let id_timeout = folder_id.clone();
                            let _ = folder_worker::with_state(&mut state, move |eng| {
                                eng.record_walk_timeout(&id_timeout, false);
                            })
                            .await;
                        }
                    }
                }
                let paused_snap = *paused_rx.borrow();
                let cond_snap = *conditions_rx.borrow();
                publish_snapshot(
                    &mut state,
                    &doc_slot,
                    &facets,
                    facets_state,
                    paused_snap,
                    cond_snap,
                    &*transport,
                    cap_cache.listed(),
                )
                .await;
            }

            // Bounded non-local mount reads when the owner has opted in, the
            // journal can accept folder uploads, and no host/folder hold applies.
            if paired && listed && supported_until.is_some() {
                if !*conditions_ready.borrow() {
                    let _ = tokio::time::timeout(
                        Duration::from_millis(500),
                        conditions_ready.changed(),
                    )
                    .await;
                }
                let paused_now = *paused_rx.borrow();
                let cond_now = *conditions_rx.borrow();
                if !*shutdown_rx.borrow()
                    && !wake.restart_pending()
                    && !paused_now
                    && cond_now.hold_reason().is_none()
                {
                    let plan = folder_worker::with_state(&mut state, move |eng| {
                        eng.plan_mount_reads(paused_now, cond_now)
                    })
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or_default();

                    if !plan.items.is_empty() {
                        let batch_start = Instant::now();
                        let mut attempted = 0usize;
                        let mut touched_folders: Vec<String> = Vec::new();
                        let mut backed_off_folders: HashSet<String> = HashSet::new();
                        for item in plan.items {
                            if *shutdown_rx.borrow()
                                || wake.restart_pending()
                                || *paused_rx.borrow()
                                || conditions_rx.borrow().hold_reason().is_some()
                                || !commands.is_empty()
                                || commands.is_closed()
                            {
                                break;
                            }
                            if backed_off_folders.contains(&item.folder_id) {
                                continue;
                            }
                            let Some(remaining) = timeouts
                                .mount_check_budget
                                .checked_sub(batch_start.elapsed())
                            else {
                                break;
                            };
                            if remaining.is_zero()
                                || (attempted > 0 && remaining < timeouts.mount_read_file)
                            {
                                break;
                            }
                            let file_timeout = timeouts.mount_read_file.min(remaining);
                            attempted += 1;
                            let fs_ref = Arc::clone(&fs_impl);
                            let root_for_io = item.folder_root.clone();
                            let rel_for_io = item.candidate.rel_path.clone();
                            let stage_for_io = item.stage_path.clone();
                            let max_bytes = item.max_bytes;
                            let read_res = io_gate
                                .run(item.folder_root.clone(), file_timeout, move |cancel| {
                                    fs_ref.stage_remote_file(
                                        &root_for_io,
                                        &rel_for_io,
                                        max_bytes,
                                        &stage_for_io,
                                        &cancel,
                                    )
                                })
                                .await;
                            match read_res {
                                Ok(Ok(staged)) => {
                                    let id_ok = item.folder_id.clone();
                                    let cand = item.candidate;
                                    let stage_name = item.stage_file_name;
                                    let stage_path = item.stage_path;
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.record_mount_read_success(
                                            &id_ok,
                                            &cand,
                                            stage_name,
                                            &stage_path,
                                            staged,
                                        );
                                    })
                                    .await;
                                    if !touched_folders.contains(&item.folder_id) {
                                        touched_folders.push(item.folder_id);
                                    }
                                    let paused_snap = *paused_rx.borrow();
                                    let cond_snap = *conditions_rx.borrow();
                                    publish_snapshot(
                                        &mut state,
                                        &doc_slot,
                                        &facets,
                                        facets_state,
                                        paused_snap,
                                        cond_snap,
                                        &*transport,
                                        cap_cache.listed(),
                                    )
                                    .await;
                                }
                                Ok(Err(_)) | Err(_) => {
                                    let _ = std::fs::remove_file(&item.stage_path);
                                    let id_fail = item.folder_id.clone();
                                    let rel_fail = item.candidate.rel_path.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.record_mount_read_failure(&id_fail, &rel_fail, true);
                                    })
                                    .await;
                                    backed_off_folders.insert(item.folder_id);
                                }
                            }
                        }
                        if !touched_folders.is_empty() {
                            let _ = folder_worker::with_state(&mut state, move |eng| {
                                eng.mark_mount_batch_finished(&touched_folders);
                            })
                            .await;
                        }
                    }
                }
            }

            if paired && listed && supported_until.is_some() {
                while !*shutdown_rx.borrow()
                    && !wake.restart_pending()
                    && commands.is_empty()
                    && !commands.is_closed()
                {
                    let paused_now = *paused_rx.borrow();
                    let plan = folder_worker::with_state(&mut state, move |eng| {
                        eng.peek_delivery_check(paused_now)
                    })
                    .await
                    .ok()
                    .flatten()
                    .flatten();
                    let Some(plan) = plan else {
                        break;
                    };
                    let checks = bounded_check_files(
                        &io_gate,
                        &fs_impl,
                        plan.folder_root,
                        plan.paths,
                        timeouts.check_file,
                    )
                    .await;
                    let folder_id_build = plan.folder_id;
                    let window_build = plan.window;
                    let next = folder_worker::with_state(&mut state, move |eng| {
                        eng.build_delivery_with_checks(
                            paused_now,
                            &folder_id_build,
                            window_build,
                            &checks,
                        )
                    })
                    .await
                    .ok()
                    .flatten()
                    .flatten();
                    let Some(delivery) = next else {
                        break;
                    };
                    // A choice made while this was being prepared may rule it out.
                    if !commands.is_empty() {
                        break;
                    }
                    let mut quitting = shutdown_rx.clone();
                    let reply = tokio::select! {
                        reply = folder_worker::deliver(&*transport, &delivery, None) => {
                            reply.flatten()
                        }
                        // What it was sending goes again next time.
                        Ok(()) = async {
                            quitting.wait_for(|is_quitting| *is_quitting).await?;
                            tokio::time::sleep(timeouts.quit_send).await;
                            Ok::<_, watch::error::RecvError>(())
                        } => break,
                    };
                    if wake.restart_pending() {
                        break;
                    }
                    let outcome = reply.unwrap_or(DeliveryOutcome::Hold);
                    let sender = Arc::clone(&transport);
                    let committed = folder_worker::with_state(&mut state, move |eng| {
                        sender.commit_delivery(eng, &delivery, outcome)
                    })
                    .await;
                    if !matches!(committed, Ok(Some(true)))
                        || !commands.is_empty()
                        || commands.is_closed()
                    {
                        break;
                    }
                    let cond_snap = *conditions_rx.borrow();
                    publish_snapshot(
                        &mut state,
                        &doc_slot,
                        &facets,
                        facets_state,
                        paused_now,
                        cond_snap,
                        &*transport,
                        cap_cache.listed(),
                    )
                    .await;
                }
            }

            if paired && matches!(photo_cap, Some((Capability::Supported, _))) {
                sync_folder_photos(
                    &mut state,
                    &transport,
                    &doc_slot,
                    &facets,
                    facets_state,
                    &paused_rx,
                    &conditions_rx,
                    &shutdown_rx,
                    &wake,
                    &commands,
                    &io_gate,
                    &photo_edge,
                    &device_name,
                    cap_cache.listed(),
                    &mut photo_cap,
                )
                .await;
            }
            schedule.defer(timeouts.look_every);
        }

        let paused_snap = *paused_rx.borrow();
        let cond_snap = *conditions_rx.borrow();
        publish_snapshot(
            &mut state,
            &doc_slot,
            &facets,
            facets_state,
            paused_snap,
            cond_snap,
            &*transport,
            cap_cache.listed(),
        )
        .await;

        let delay = schedule.remaining().min(timeouts.look_every);
        match folder_worker::wait(&mut commands, &wake, delay).await {
            Event::Closed => break,
            Event::Wake => continue,
            Event::Command(Command::CheckPath { path, reply }) => {
                let raw_ctx = overlap_provider();
                let raw = PathBuf::from(&path);
                let result = if let Some(canonical) =
                    bounded_probe(&io_gate, &fs_impl, raw, timeouts.probe).await
                {
                    let obsidian = match raw_ctx.obsidian {
                        Some((p, n)) => {
                            Some((bounded_normalize(&io_gate, p, timeouts.probe).await, n))
                        }
                        None => None,
                    };
                    let screenshots = match raw_ctx.screenshots {
                        Some((p, n)) => {
                            Some((bounded_normalize(&io_gate, p, timeouts.probe).await, n))
                        }
                        None => None,
                    };
                    let ctx = OverlapContext {
                        obsidian,
                        screenshots,
                    };
                    folder_worker::with_state(&mut state, move |eng| {
                        eng.check_probed_path(&canonical, &ctx)
                    })
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(PathCheckResult::Refused { path })
                } else {
                    PathCheckResult::Refused { path }
                };
                let _ = reply.send(result);
            }
            Event::Command(Command::Action { req, reply }) => {
                match req {
                    FolderActionRequest::RefreshFacets => {
                        let (st, list) = transport.fetch_facets().await;
                        facets_state = st;
                        facets = list;
                    }
                    FolderActionRequest::BeginSetup { path, overlap } => {
                        if let Some(canonical) =
                            bounded_probe(&io_gate, &fs_impl, PathBuf::from(path), timeouts.probe)
                                .await
                        {
                            let _ = folder_worker::with_state(&mut state, move |eng| {
                                let _ = eng.begin_setup_probed(canonical, overlap);
                            })
                            .await;
                            schedule.defer(Duration::ZERO);
                        }
                    }
                    FolderActionRequest::Repoint { id, path } => {
                        if let Some(canonical) =
                            bounded_probe(&io_gate, &fs_impl, PathBuf::from(path), timeouts.probe)
                                .await
                        {
                            let _ = folder_worker::with_state(&mut state, move |eng| {
                                let _ = eng.repoint_folder_probed(&id, canonical);
                            })
                            .await;
                            schedule.defer(Duration::ZERO);
                        }
                    }
                    FolderActionRequest::Preview { id, span } => {
                        let id_lookup = id.clone();
                        let target = folder_worker::with_state(&mut state, move |eng| {
                            eng.folder_path(&id_lookup).map(|root| {
                                (
                                    root,
                                    eng.load_recents(),
                                    eng.includes_software_packages(&id_lookup),
                                )
                            })
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        let preview = if let Some((root, recents, include_sw)) = target {
                            let walk = match bounded_walk(
                                &io_gate,
                                &fs_impl,
                                root,
                                recents,
                                include_sw,
                                timeouts.walk,
                            )
                            .await
                            {
                                Ok(res) => res,
                                Err(_) => Err(ListingError::Incomplete(io::Error::new(
                                    io::ErrorKind::TimedOut,
                                    "folder walk timed out",
                                ))),
                            };
                            let id_apply = id.clone();
                            folder_worker::with_state(&mut state, move |eng| {
                                eng.preview_from_walk(&id_apply, span, walk)
                            })
                            .await
                            .ok()
                            .flatten()
                            .flatten()
                        } else {
                            None
                        };
                        if let Some((_summary, items)) = preview
                            && transport.is_paired()
                            && !items.is_empty()
                            && let Some(journal_est) =
                                transport.fetch_estimate(id.clone(), items).await
                        {
                            let id_set = id.clone();
                            let _ = folder_worker::with_state(&mut state, move |eng| {
                                eng.set_journal_estimate(&id_set, journal_est);
                            })
                            .await;
                        }
                        if matches!(
                            facets_state,
                            FacetsAvailability::Unpaired | FacetsAvailability::Offline
                        ) && transport.is_paired()
                        {
                            let (st, list) = transport.fetch_facets().await;
                            facets_state = st;
                            facets = list;
                        }
                    }
                    FolderActionRequest::Confirm { id, span } => {
                        let id_lookup = id.clone();
                        let target = folder_worker::with_state(&mut state, move |eng| {
                            eng.folder_path(&id_lookup).map(|root| {
                                (
                                    root,
                                    eng.load_recents(),
                                    eng.includes_software_packages(&id_lookup),
                                )
                            })
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        if let Some((root, recents, include_sw)) = target {
                            match bounded_walk(
                                &io_gate,
                                &fs_impl,
                                root,
                                recents,
                                include_sw,
                                timeouts.walk,
                            )
                            .await
                            {
                                Ok(Ok(walk)) => {
                                    let paused_probe = *paused_rx.borrow();
                                    let cond_probe = *conditions_rx.borrow();
                                    let id_plan = id.clone();
                                    if let Some((walk, probe_plan)) =
                                        folder_worker::with_state(&mut state, move |eng| {
                                            let plan = eng.plan_photo_metadata_probes(
                                                &id_plan,
                                                &walk,
                                                paused_probe,
                                                cond_probe,
                                            );
                                            (walk, plan)
                                        })
                                        .await
                                        .ok()
                                        .flatten()
                                    {
                                        let (probes, allow_remote) = match probe_plan {
                                            Some((probe_root, allow_remote, reqs)) => (
                                                bounded_photo_probes(
                                                    &io_gate,
                                                    &photo_edge,
                                                    probe_root,
                                                    reqs,
                                                    allow_remote,
                                                    PHOTO_PROBE_TIMEOUT,
                                                )
                                                .await,
                                                allow_remote,
                                            ),
                                            None => (Vec::new(), false),
                                        };
                                        let id_confirm = id.clone();
                                        let _ = folder_worker::with_state(&mut state, move |eng| {
                                            let _ = eng.confirm_folder_from_walk_with_photo_probes(
                                                &id_confirm,
                                                span,
                                                walk,
                                                probes,
                                                allow_remote,
                                            );
                                        })
                                        .await;
                                        schedule.defer(Duration::ZERO);
                                    }
                                }
                                Ok(Err(walk_err)) => {
                                    let id_err = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.validate_setting_up_walk(&id_err, Err(walk_err));
                                    })
                                    .await;
                                }
                                Err(_) => {
                                    let id_timeout = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.record_walk_timeout(&id_timeout, true);
                                    })
                                    .await;
                                }
                            }
                        }
                    }
                    FolderActionRequest::Retry { id } => {
                        let id_lookup = id.clone();
                        let target = folder_worker::with_state(&mut state, move |eng| {
                            eng.folder_path(&id_lookup).map(|root| {
                                (
                                    root,
                                    eng.load_recents(),
                                    eng.is_setting_up(&id_lookup),
                                    eng.includes_software_packages(&id_lookup),
                                )
                            })
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        if let Some((root, recents, setting_up, include_sw)) = target {
                            match bounded_walk(
                                &io_gate,
                                &fs_impl,
                                root,
                                recents,
                                include_sw,
                                timeouts.walk,
                            )
                            .await
                            {
                                Ok(Ok(walk)) if setting_up => {
                                    let id_apply = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.validate_setting_up_walk(&id_apply, Ok(walk));
                                    })
                                    .await;
                                }
                                Ok(Ok(walk)) => {
                                    let paused_probe = *paused_rx.borrow();
                                    let cond_probe = *conditions_rx.borrow();
                                    let id_plan = id.clone();
                                    if let Some((walk, probe_plan)) =
                                        folder_worker::with_state(&mut state, move |eng| {
                                            let plan = eng.plan_photo_metadata_probes(
                                                &id_plan,
                                                &walk,
                                                paused_probe,
                                                cond_probe,
                                            );
                                            (walk, plan)
                                        })
                                        .await
                                        .ok()
                                        .flatten()
                                    {
                                        let (probes, allow_remote) = match probe_plan {
                                            Some((probe_root, allow_remote, reqs)) => (
                                                bounded_photo_probes(
                                                    &io_gate,
                                                    &photo_edge,
                                                    probe_root,
                                                    reqs,
                                                    allow_remote,
                                                    PHOTO_PROBE_TIMEOUT,
                                                )
                                                .await,
                                                allow_remote,
                                            ),
                                            None => (Vec::new(), false),
                                        };
                                        let id_apply = id.clone();
                                        let _ = folder_worker::with_state(&mut state, move |eng| {
                                            eng.clear_photo_retry_backoff(&id_apply);
                                            eng.apply_walk_with_photo_probes(
                                                &id_apply,
                                                Ok(walk),
                                                probes,
                                                allow_remote,
                                            );
                                        })
                                        .await;
                                    }
                                }
                                Ok(Err(walk_err)) if setting_up => {
                                    let id_apply = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.validate_setting_up_walk(&id_apply, Err(walk_err));
                                    })
                                    .await;
                                }
                                Ok(Err(walk_err)) => {
                                    let id_apply = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.apply_walk(&id_apply, Err(walk_err));
                                    })
                                    .await;
                                }
                                Err(_) => {
                                    let id_timeout = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.record_walk_timeout(&id_timeout, true);
                                    })
                                    .await;
                                }
                            }
                        }
                        schedule.defer(Duration::ZERO);
                    }
                    FolderActionRequest::SetPhotoPath {
                        id, enabled: true, ..
                    } => {
                        let id_lookup = id.clone();
                        let target = folder_worker::with_state(&mut state, move |eng| {
                            if eng.is_photo_path_opted_in(&id_lookup) {
                                None
                            } else {
                                eng.folder_path(&id_lookup).map(|root| {
                                    (
                                        root,
                                        eng.load_recents(),
                                        eng.includes_software_packages(&id_lookup),
                                    )
                                })
                            }
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        let listing = match target {
                            Some((root, recents, include_sw)) => bounded_walk(
                                &io_gate,
                                &fs_impl,
                                root,
                                recents,
                                include_sw,
                                timeouts.walk,
                            )
                            .await
                            .ok()
                            .and_then(Result::ok),
                            None => None,
                        };
                        let id_set = id.clone();
                        let _ = folder_worker::with_state(&mut state, move |eng| {
                            eng.set_photo_path_with_listing(&id_set, true, false, listing);
                        })
                        .await;
                        schedule.defer(Duration::ZERO);
                    }
                    other => {
                        let _ = folder_worker::with_state(&mut state, move |eng| {
                            apply_action(eng, other);
                        })
                        .await;
                        schedule.defer(Duration::ZERO);
                    }
                }
                let paused_snap = *paused_rx.borrow();
                let cond_snap = *conditions_rx.borrow();
                let snap = publish_snapshot(
                    &mut state,
                    &doc_slot,
                    &facets,
                    facets_state,
                    paused_snap,
                    cond_snap,
                    &*transport,
                    cap_cache.listed(),
                )
                .await;
                let _ = reply.send(snap);
            }
        }
    }
    // A choice made while a send or a look was running still counts.
    while let Ok(command) = commands.try_recv() {
        if let Command::Action { req, .. } = command {
            let _ = folder_worker::with_state(&mut state, move |eng| apply_action(eng, req)).await;
        }
    }
    let _ = folder_worker::with_state(&mut state, |eng| {
        eng.save_what_is_owed();
        eng.flush_pending_inventory();
    })
    .await;
}

fn apply_action(engine: &mut Engine, req: FolderActionRequest) {
    match req {
        FolderActionRequest::SetKinds { id, kinds } => {
            engine.set_kinds(&id, kinds);
        }
        FolderActionRequest::SetReadMountContents { id, enabled } => {
            engine.set_read_mount_contents(&id, enabled);
        }
        FolderActionRequest::SetIncludeSoftwarePackages { id, enabled } => {
            engine.set_include_software_packages(&id, enabled);
        }
        FolderActionRequest::SetFacet { id, facet } => {
            engine.set_facet(&id, facet);
        }
        FolderActionRequest::Pause { id } => {
            engine.pause_folder(&id);
        }
        FolderActionRequest::Resume { id } => {
            engine.resume_folder(&id);
        }
        FolderActionRequest::TurnOff { id } => {
            engine.turn_off_folder(&id);
        }
        FolderActionRequest::TurnOn { id } => {
            engine.turn_on_folder(&id);
        }
        FolderActionRequest::Remove { id } => {
            engine.remove_folder(&id);
        }
        FolderActionRequest::SetPhotoPath {
            id,
            enabled,
            include_history,
        } => {
            engine.set_photo_path(&id, enabled, include_history);
        }
        FolderActionRequest::SetPhotoInterpretation { id, interpretation } => {
            engine.set_photo_interpretation(&id, interpretation);
        }
        FolderActionRequest::SetKeepOriginals { id, enabled } => {
            engine.set_keep_originals(&id, enabled);
        }
        FolderActionRequest::ScanOlderPhotoHistory { id } => {
            engine.scan_older_photo_history(&id);
        }
        FolderActionRequest::BeginSetup { .. }
        | FolderActionRequest::Repoint { .. }
        | FolderActionRequest::Confirm { .. }
        | FolderActionRequest::Retry { .. }
        | FolderActionRequest::Preview { .. }
        | FolderActionRequest::RefreshFacets => {}
    }
}

#[allow(clippy::too_many_arguments)]
async fn publish_snapshot(
    state: &mut Option<Engine>,
    doc_slot: &Arc<Mutex<PublishedFolders>>,
    facets: &[FacetOption],
    facets_state: FacetsAvailability,
    computer_paused: bool,
    conditions: HostReadConditions,
    transport: &dyn FolderTransport,
    journal_lists: Option<bool>,
) -> FoldersDocument {
    let facets_owned = facets.to_vec();
    let paired = transport.is_paired();
    let offline = transport.is_offline();
    let published = folder_worker::with_state(state, move |eng| PublishedFolders {
        doc: eng.document_with_conditions(
            facets_owned,
            facets_state,
            computer_paused,
            paired,
            offline,
            journal_lists,
            conditions,
        ),
        waiting: eng.waiting_snapshot(journal_lists),
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_else(|| PublishedFolders {
        doc: FoldersDocument {
            v: 1,
            ..FoldersDocument::default()
        },
        waiting: engine::FolderWaitingSnapshot::default(),
    });
    let snap = published.doc.clone();
    *doc_slot.lock().unwrap_or_else(|p| p.into_inner()) = published;
    snap
}

/// Read configured folders directly from disk without starting the worker
/// (used by `solstone-linux status` when the daemon is not running).
#[must_use]
pub fn read_disk_document(state_dir: &Path, home: PathBuf, paired: bool) -> FoldersDocument {
    let engine = Engine::open_readonly(state_dir.to_path_buf(), home, Arc::new(SystemClock));
    engine.document(
        Vec::new(),
        if paired {
            FacetsAvailability::Offline
        } else {
            FacetsAvailability::Unpaired
        },
        false,
        paired,
        false,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copy::folders as copy;

    struct ReceiptTransport(mpsc::UnboundedSender<oneshot::Sender<()>>);

    use solstone_folder_sync::worker::{BoxFuture, Capability, Journal};

    impl Journal for ReceiptTransport {
        type Upload = SegmentDelivery;
        type Reply = Option<DeliveryOutcome>;

        fn capability(&self) -> BoxFuture<'_, Capability> {
            Box::pin(async { Capability::Supported })
        }
        fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
            Box::pin(async { true })
        }
        fn deliver<'a>(&'a self, upload: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
            Box::pin(async move {
                assert_eq!(upload.content_files[0].kind, FileKind::Photo);
                let (send, receive) = oneshot::channel();
                self.0.send(send).unwrap();
                receive.await.unwrap();
                Some(DeliveryOutcome::Delivered)
            })
        }
    }

    impl FolderTransport for ReceiptTransport {
        fn is_paired(&self) -> bool {
            true
        }
        fn is_offline(&self) -> bool {
            false
        }
        fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
            Box::pin(async { Some(SupportedList::default()) })
        }
        fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
            Box::pin(async { (FacetsAvailability::Ready, Vec::new()) })
        }
        fn fetch_estimate(
            &self,
            _: String,
            _: Vec<EstimateItem>,
        ) -> BoxFuture<'_, Option<BackfillEstimate>> {
            Box::pin(async { None })
        }
    }

    #[tokio::test]
    async fn folder_backfill_publishes_each_receipt_and_services_pause_before_next_send() {
        tokio::time::timeout(Duration::from_secs(10), async {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            let photos = home.join("photos");
            std::fs::create_dir(&photos).unwrap();
            for i in 1..=3 {
                let file = std::fs::File::create(photos.join(format!("{i}.jpg"))).unwrap();
                file.set_len(20).unwrap();
                file.set_modified(std::time::SystemTime::now() - Duration::from_secs(i * 600))
                    .unwrap();
            }
            let state = home.join("state");
            let mut engine = Engine::open(state.clone(), home.to_owned(), Arc::new(SystemClock));
            let id = engine.begin_setup(&photos, None).unwrap();
            engine.confirm_folder(&id, Span::All).unwrap();
            drop(engine);

            let (send, mut receipts) = mpsc::unbounded_channel();
            let (handle, task) = start_with(
                Arc::new(ReceiptTransport(send)),
                state,
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
            );
            let first = receipts.recv().await.unwrap();
            first.send(()).unwrap();
            let second = receipts.recv().await.unwrap();
            let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
            assert_eq!(doc.folders[0].progress, Some([1, 3]));

            let (reply, recv) = oneshot::channel();
            handle
                .inner
                .as_ref()
                .unwrap()
                .commands
                .send(Command::Action {
                    req: FolderActionRequest::Pause { id },
                    reply,
                })
                .await
                .unwrap();
            second.send(()).unwrap();
            let paused = recv.await.unwrap();
            assert_eq!(paused.folders[0].mode, FolderMode::Paused);
            assert_eq!(paused.folders[0].progress, Some([2, 3]));
            assert!(receipts.try_recv().is_err());
            handle.shutdown(task.unwrap()).await;
        })
        .await
        .expect("folder worker stalled while processing a receipt or pause");
    }

    #[test]
    fn a_journal_that_answers_without_listing_folders_needs_an_update() {
        let too_old = FoldersDocument {
            paired: true,
            facets_state: FacetsAvailability::Offline,
            journal_lists: Some(false),
            ..FoldersDocument::default()
        };
        assert_eq!(
            facet_note(&too_old, None, true),
            copy::facet_journal_update()
        );

        let unreachable = FoldersDocument {
            journal_lists: None,
            ..too_old.clone()
        };
        assert_eq!(facet_note(&unreachable, None, true), copy::facet_offline());
    }

    #[test]
    fn host_condition_helpers_classify_metered_and_power_saver() {
        assert!(is_metered(1));
        assert!(is_metered(3));
        assert!(!is_metered(0));
        assert!(!is_metered(2));
        assert!(!is_metered(4));

        assert!(is_power_saver("power-saver"));
        assert!(!is_power_saver("balanced"));
        assert!(!is_power_saver("performance"));
    }

    struct RecordingTransport {
        delivered: Arc<Mutex<Vec<SegmentDelivery>>>,
        notify: Arc<tokio::sync::Notify>,
    }

    impl RecordingTransport {
        fn new() -> (
            Self,
            Arc<Mutex<Vec<SegmentDelivery>>>,
            Arc<tokio::sync::Notify>,
        ) {
            let delivered = Arc::new(Mutex::new(Vec::new()));
            let notify = Arc::new(tokio::sync::Notify::new());
            (
                Self {
                    delivered: Arc::clone(&delivered),
                    notify: Arc::clone(&notify),
                },
                delivered,
                notify,
            )
        }
    }

    impl Journal for RecordingTransport {
        type Upload = SegmentDelivery;
        type Reply = Option<DeliveryOutcome>;

        fn capability(&self) -> BoxFuture<'_, Capability> {
            Box::pin(async { Capability::Supported })
        }
        fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
            Box::pin(async { true })
        }
        fn deliver<'a>(&'a self, upload: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
            Box::pin(async move {
                self.delivered.lock().unwrap().push(upload.clone());
                // Each transport has one observer. Keep a permit if it is between checks.
                self.notify.notify_one();
                Some(DeliveryOutcome::Delivered)
            })
        }
    }

    impl FolderTransport for RecordingTransport {
        fn is_paired(&self) -> bool {
            true
        }
        fn is_offline(&self) -> bool {
            false
        }
        fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
            Box::pin(async { Some(SupportedList::default()) })
        }
        fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
            Box::pin(async { (FacetsAvailability::Ready, Vec::new()) })
        }
        fn fetch_estimate(
            &self,
            _: String,
            _: Vec<EstimateItem>,
        ) -> BoxFuture<'_, Option<BackfillEstimate>> {
            Box::pin(async { None })
        }
    }

    #[tokio::test]
    async fn hung_mount_times_out_without_stranding_worker_or_blocking_healthy_folder() {
        use std::sync::Condvar;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        struct HungFs {
            hung_root: PathBuf,
            gate: Arc<(Mutex<bool>, Condvar)>,
            hung_walks: Arc<AtomicUsize>,
        }

        impl FolderFs for HungFs {
            fn probe_path(&self, raw_path: &Path) -> Option<PathBuf> {
                SystemFolderFs.probe_path(raw_path)
            }
            fn walk(
                &self,
                root: &Path,
                recents: &crate::screenshots::proof::Recents,
                cancel: &AtomicBool,
            ) -> Result<engine::WalkOutcome, ListingError> {
                if root == self.hung_root {
                    self.hung_walks.fetch_add(1, Ordering::SeqCst);
                    let (lock, cvar) = &*self.gate;
                    let mut released = lock.lock().unwrap();
                    while !*released {
                        released = cvar.wait(released).unwrap();
                    }
                    if cancel.load(Ordering::Relaxed) {
                        return Err(ListingError::Incomplete(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "cancelled",
                        )));
                    }
                }
                SystemFolderFs.walk(root, recents, cancel)
            }
            fn stage_remote_file(
                &self,
                root: &Path,
                rel_path: &str,
                limit: u64,
                dest: &Path,
                cancel: &AtomicBool,
            ) -> io::Result<local::StagedRead> {
                SystemFolderFs.stage_remote_file(root, rel_path, limit, dest, cancel)
            }
            fn check_file(&self, root: &Path, rel_path: &str) -> FileCheck {
                SystemFolderFs.check_file(root, rel_path)
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let healthy = home.join("Healthy");
        let hung = home.join("HungMount");
        std::fs::create_dir_all(&healthy).unwrap();
        std::fs::create_dir_all(&hung).unwrap();
        let note = healthy.join("good.md");
        std::fs::write(&note, "hello").unwrap();
        let old_time = std::time::SystemTime::now() - Duration::from_secs(600);
        std::fs::File::options()
            .write(true)
            .open(&note)
            .unwrap()
            .set_modified(old_time)
            .unwrap();

        let state = home.join("state");
        let mut engine = Engine::open(state.clone(), home.to_owned(), Arc::new(SystemClock));
        let hung_id = engine.begin_setup(&hung, None).unwrap();
        engine.confirm_folder(&hung_id, Span::All).unwrap();
        let healthy_id = engine.begin_setup(&healthy, None).unwrap();
        engine.confirm_folder(&healthy_id, Span::All).unwrap();
        drop(engine);

        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let hung_walks = Arc::new(AtomicUsize::new(0));
        let fs_impl = Arc::new(HungFs {
            hung_root: hung.canonicalize().unwrap(),
            gate: Arc::clone(&gate),
            hung_walks: Arc::clone(&hung_walks),
        });
        let (transport, delivered, notify) = RecordingTransport::new();
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner(
            Arc::new(transport),
            state,
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            fs_impl,
            cond_rx,
            ready_rx,
            WorkerTimeouts {
                probe: Duration::from_millis(100),
                walk: Duration::from_millis(120),
                mount_read_file: Duration::from_millis(120),
                mount_check_budget: Duration::from_millis(500),
                check_file: Duration::from_millis(120),
                look_every: Duration::from_millis(80),
                quit_send: Duration::from_millis(100),
            },
        );

        // Healthy folder must still deliver even while the hung mount is stalled.
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !delivered.lock().unwrap().is_empty() {
                    break;
                }
                notify.notified().await;
            }
        })
        .await
        .expect("healthy folder must deliver while another folder is hung");

        // A single background timeout stays debounced; an explicit Retry (or second
        // timeout) surfaces Unreadable immediately without stranding the worker.
        let retry_payload = serde_json::to_string(&FolderActionRequest::Retry {
            id: hung_id.clone(),
        })
        .unwrap();
        let retry_reply =
            tokio::time::timeout(Duration::from_secs(2), handle.action(&retry_payload))
                .await
                .expect("retry command must complete promptly on hung mount");
        let doc: FoldersDocument = serde_json::from_str(&retry_reply).unwrap();
        let hung_row = doc.folders.iter().find(|f| f.id == hung_id).unwrap();
        assert_eq!(hung_row.attention, Some(FolderAttention::Unreadable));

        // D-Bus commands must still answer promptly (Engine was not stranded).
        let pause_payload = serde_json::to_string(&FolderActionRequest::Pause {
            id: healthy_id.clone(),
        })
        .unwrap();
        let reply_json =
            tokio::time::timeout(Duration::from_secs(2), handle.action(&pause_payload))
                .await
                .expect("commands must respond while mount is hung");
        let after_pause: FoldersDocument = serde_json::from_str(&reply_json).unwrap();
        assert_eq!(
            after_pause
                .folders
                .iter()
                .find(|f| f.id == healthy_id)
                .unwrap()
                .mode,
            FolderMode::Paused
        );

        // Repeated ticks while hung must not spawn additional blocked threads.
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert_eq!(
            hung_walks.load(Ordering::SeqCst),
            1,
            "hung mount must stay capped at one blocked thread"
        );

        // Unblock the mount and verify it recovers cleanly.
        {
            let (lock, cvar) = &*gate;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc
                    .folders
                    .iter()
                    .find(|f| f.id == hung_id)
                    .is_some_and(|f| f.attention.is_none())
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
        })
        .await
        .expect("unblocked mount must recover cleanly");

        handle.shutdown(task).await;
    }

    #[tokio::test]
    async fn worker_reads_non_local_files_once_on_choice_and_holds_on_metered() {
        use std::collections::BTreeSet;
        use std::sync::atomic::AtomicBool;

        struct RemoteMountFs {
            root: PathBuf,
            now_ms: i64,
            reads: Arc<Mutex<Vec<String>>>,
        }

        impl FolderFs for RemoteMountFs {
            fn probe_path(&self, raw_path: &Path) -> Option<PathBuf> {
                SystemFolderFs.probe_path(raw_path)
            }
            fn walk(
                &self,
                root: &Path,
                _recents: &crate::screenshots::proof::Recents,
                _cancel: &AtomicBool,
            ) -> Result<engine::WalkOutcome, ListingError> {
                assert_eq!(root, self.root);
                Ok(engine::WalkOutcome {
                    limited_mount: true,
                    root_is_mountpoint: true,
                    root_fs_type: Some(0x6573_5546),
                    root_resident: false,
                    seen_dirs: BTreeSet::new(),
                    mounted_subdirs: BTreeSet::new(),
                    files: vec![
                        engine::WalkedFile {
                            resident: false,
                            rel_path: "doc.pdf".into(),
                            inode: Some((125, 1)),
                            lasting_id: None,
                            size_bytes: 16,
                            mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
                            exact_mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
                            metadata: PlatformMetadata {
                                size_bytes: 16,
                                modified_ms: self.now_ms - 600_000,
                                created_ms: None,
                                extension: Some("pdf".into()),
                                mime: Some("application/pdf".into()),
                                origin_url: None,
                                referrer_url: None,
                                origin_domain: None,
                            },
                            is_screenshot: false,
                        },
                        engine::WalkedFile {
                            resident: false,
                            rel_path: "data.bin".into(),
                            inode: Some((125, 2)),
                            lasting_id: None,
                            size_bytes: 32,
                            mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
                            exact_mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
                            metadata: PlatformMetadata {
                                size_bytes: 32,
                                modified_ms: self.now_ms - 600_000,
                                created_ms: None,
                                extension: Some("bin".into()),
                                mime: None,
                                origin_url: None,
                                referrer_url: None,
                                origin_domain: None,
                            },
                            is_screenshot: false,
                        },
                    ],
                    unreadable: 0,
                    deferred_partials: 0,
                    complete: true,
                    png_marks_probed: Vec::new(),
                    png_marks_cached: Vec::new(),
                    png_mark_disk_probes: 0,
                    ..Default::default()
                })
            }
            fn stage_remote_file(
                &self,
                _root: &Path,
                rel_path: &str,
                _limit: u64,
                dest: &Path,
                _cancel: &AtomicBool,
            ) -> io::Result<local::StagedRead> {
                self.reads.lock().unwrap().push(rel_path.to_owned());
                std::fs::create_dir_all(dest.parent().unwrap())?;
                let bytes = b"%PDF-1.4 content";
                std::fs::write(dest, bytes)?;
                Ok(local::StagedRead {
                    size_bytes: bytes.len() as u64,
                    mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
                    content_hash: solstone_folder_sync::files::sha256_hex(bytes),
                    is_gnome_screenshot: false,
                })
            }
            fn check_file(&self, _root: &Path, _rel_path: &str) -> FileCheck {
                FileCheck::File { resident: false }
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let mount = home.join("Drive");
        std::fs::create_dir_all(&mount).unwrap();
        let state = home.join("state");
        let now_ms = solstone_vault::Clock::now_ms(&SystemClock);
        let reads = Arc::new(Mutex::new(Vec::new()));
        let fs_impl = Arc::new(RemoteMountFs {
            root: mount.canonicalize().unwrap(),
            now_ms,
            reads: Arc::clone(&reads),
        });
        let (transport, delivered, notify) = RecordingTransport::new();
        let (cond_tx, cond_rx) = watch::channel(HostReadConditions {
            metered: true,
            ..Default::default()
        });
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, wake, _shutdown) = start_inner(
            Arc::new(transport),
            state.clone(),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            fs_impl,
            cond_rx,
            ready_rx,
            WorkerTimeouts {
                probe: Duration::from_secs(1),
                walk: Duration::from_secs(1),
                mount_read_file: Duration::from_secs(1),
                mount_check_budget: Duration::from_secs(5),
                check_file: Duration::from_secs(1),
                look_every: Duration::from_millis(60),
                quit_send: Duration::from_millis(100),
            },
        );

        let setup = serde_json::to_string(&FolderActionRequest::BeginSetup {
            path: mount.display().to_string(),
            overlap: None,
        })
        .unwrap();
        let doc: FoldersDocument = serde_json::from_str(&handle.action(&setup).await).unwrap();
        let id = doc.folders[0].id.clone();

        let confirm = serde_json::to_string(&FolderActionRequest::Confirm {
            id: id.clone(),
            span: Span::All,
        })
        .unwrap();
        let _ = handle.action(&confirm).await;

        // With choice OFF: data.bin delivers metadata-only, zero mount reads occur.
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if delivered
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|s| s.events.iter().any(|e| e.rel_path == "data.bin"))
                {
                    break;
                }
                notify.notified().await;
            }
        })
        .await
        .expect("details-only file must deliver with choice off");
        assert!(reads.lock().unwrap().is_empty());

        // Turn choice ON while metered: still 0 reads, mount_hold reports Metered.
        let enable = serde_json::to_string(&FolderActionRequest::SetReadMountContents {
            id: id.clone(),
            enabled: true,
        })
        .unwrap();
        let enabled_doc: FoldersDocument =
            serde_json::from_str(&handle.action(&enable).await).unwrap();
        assert_eq!(
            enabled_doc.folders[0].mount_hold,
            Some(MountHoldReason::Metered)
        );
        tokio::time::sleep(Duration::from_millis(180)).await;
        assert!(
            reads.lock().unwrap().is_empty(),
            "metered connection must hold remote mount reads"
        );

        // Clear metered hold and wake: doc.pdf is read exactly once, delivered, and stage cleared.
        let _ = cond_tx.send(HostReadConditions::default());
        wake.nudge();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if delivered
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|s| s.content_files.iter().any(|c| c.rel_path == "doc.pdf"))
                {
                    break;
                }
                notify.notified().await;
            }
        })
        .await
        .expect("eligible remote file must deliver once metered hold clears");

        assert_eq!(
            *reads.lock().unwrap(),
            vec!["doc.pdf".to_owned()],
            "eligible remote file must be read at most once"
        );
        // The transport records the delivery before the worker applies its reply, and the
        // staged copy is removed when the reply is applied, so wait for that rather than race it.
        let stage_dir = state.join("mount_stage").join(&id);
        let stage_is_empty = || {
            std::fs::read_dir(&stage_dir)
                .map(|mut entries| entries.next().is_none())
                .unwrap_or(true)
        };
        tokio::time::timeout(Duration::from_secs(5), async {
            while !stage_is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("staged remote copy must be removed after delivery");

        handle.shutdown(task).await;
    }

    #[test]
    fn configured_on_disk_reads_folders_ledger_under_state_dir() {
        let temp = tempfile::tempdir().unwrap();
        let state_dir = temp.path().join("state");
        assert!(!configured_on_disk(&state_dir));

        let folders_dir = state_dir.join("folders");
        std::fs::create_dir_all(&folders_dir).unwrap();
        std::fs::write(
            folders_dir.join("ledger.json"),
            br#"{"v":1,"folders":[{"id":"f1","mode":"off"}]}"#,
        )
        .unwrap();
        assert!(!configured_on_disk(&state_dir));

        std::fs::write(
            folders_dir.join("ledger.json"),
            br#"{"v":1,"folders":[{"id":"f1","mode":"on"}]}"#,
        )
        .unwrap();
        assert!(configured_on_disk(&state_dir));

        std::fs::write(
            folders_dir.join("ledger.json"),
            br#"{"v":1,"folders":[{"id":"f1","mode":"paused"}]}"#,
        )
        .unwrap();
        assert!(configured_on_disk(&state_dir));

        std::fs::write(
            folders_dir.join("ledger.json"),
            br#"{"v":1,"folders":[{"id":"f1","mode":"setting_up"}]}"#,
        )
        .unwrap();
        assert!(configured_on_disk(&state_dir));
    }

    // ── Shared folder-photo production-sender integration tests (ACs 3-7) ──

    fn build_exif_jpeg_with_large_body(
        date_time_original: Option<&str>,
        pad_bytes: usize,
    ) -> Vec<u8> {
        build_exif_jpeg_with_fill(date_time_original, pad_bytes, 0x33, None)
    }

    fn build_exif_jpeg_with_fill(
        date_time_original: Option<&str>,
        pad_bytes: usize,
        fill: u8,
        xmp_rating: Option<i32>,
    ) -> Vec<u8> {
        let mut out = vec![0xff, 0xd8]; // SOI
        if let Some(dt) = date_time_original {
            // Build little-endian TIFF APP1 EXIF with IFD0 -> ExifIFD (0x8769) -> DateTimeOriginal (0x9003).
            let mut tiff = Vec::new();
            tiff.extend_from_slice(b"II");
            tiff.extend_from_slice(&42u16.to_le_bytes());
            tiff.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset = 8
            // IFD0: 1 entry (ExifIFDPointer = 0x8769, LONG, count=1, value=26) + next_ifd=0
            tiff.extend_from_slice(&1u16.to_le_bytes());
            tiff.extend_from_slice(&0x8769u16.to_le_bytes());
            tiff.extend_from_slice(&4u16.to_le_bytes());
            tiff.extend_from_slice(&1u32.to_le_bytes());
            tiff.extend_from_slice(&26u32.to_le_bytes());
            tiff.extend_from_slice(&0u32.to_le_bytes());
            assert_eq!(tiff.len(), 26);
            // ExifIFD: 1 entry (DateTimeOriginal = 0x9003, ASCII, count=20, offset=44) + next_ifd=0
            let mut dt_bytes = dt.as_bytes().to_vec();
            dt_bytes.push(0);
            tiff.extend_from_slice(&1u16.to_le_bytes());
            tiff.extend_from_slice(&0x9003u16.to_le_bytes());
            tiff.extend_from_slice(&2u16.to_le_bytes());
            tiff.extend_from_slice(&(dt_bytes.len() as u32).to_le_bytes());
            tiff.extend_from_slice(&44u32.to_le_bytes());
            tiff.extend_from_slice(&0u32.to_le_bytes());
            assert_eq!(tiff.len(), 44);
            tiff.extend_from_slice(&dt_bytes);

            let mut app1 = Vec::from(b"Exif\0\0".as_slice());
            app1.extend_from_slice(&tiff);
            let seg_len = (app1.len() + 2) as u16;
            out.extend_from_slice(&[0xff, 0xe1]);
            out.extend_from_slice(&seg_len.to_be_bytes());
            out.extend_from_slice(&app1);
        }
        if let Some(rating) = xmp_rating {
            let xmp = format!(
                r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="{rating}"/></rdf:RDF></x:xmpmeta>"#
            );
            let mut app1 = Vec::from(b"http://ns.adobe.com/xap/1.0/\0".as_slice());
            app1.extend_from_slice(xmp.as_bytes());
            let seg_len = (app1.len() + 2) as u16;
            out.extend_from_slice(&[0xff, 0xe1]);
            out.extend_from_slice(&seg_len.to_be_bytes());
            out.extend_from_slice(&app1);
        }
        // SOF0 64x48
        out.extend_from_slice(&[
            0xff, 0xc0, 0x00, 0x11, 8, 0x00, 48, 0x00, 64, 3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1,
        ]);
        // SOS + opaque scan body + EOI
        out.extend_from_slice(&[0xff, 0xda, 0x00, 0x0c, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);
        out.resize(out.len() + pad_bytes, fill);
        out.extend_from_slice(&[0xff, 0xd9]);
        out
    }

    fn build_png(gnome_screenshot: bool) -> Vec<u8> {
        fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
            let mut out = Vec::with_capacity(12 + data.len());
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out.extend_from_slice(&[0u8; 4]); // placeholder CRC (headers/tEXt parser ignores CRC)
            out
        }
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&32u32.to_be_bytes());
        ihdr.extend_from_slice(&24u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        png.extend_from_slice(&chunk(b"IHDR", &ihdr));
        if gnome_screenshot {
            png.extend_from_slice(&chunk(b"tEXt", b"Software\0gnome-screenshot"));
        }
        png.extend_from_slice(&chunk(b"IDAT", &[0u8; 32]));
        png.extend_from_slice(&chunk(b"IEND", &[]));
        png
    }

    fn build_minimal_heic() -> Vec<u8> {
        fn bmff_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
            let mut b = Vec::with_capacity(8 + payload.len());
            b.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
            b.extend_from_slice(kind);
            b.extend_from_slice(payload);
            b
        }
        let mut ispe_payload = vec![0u8; 4]; // FullBox version+flags
        ispe_payload.extend_from_slice(&400u32.to_be_bytes());
        ispe_payload.extend_from_slice(&300u32.to_be_bytes());
        let ispe = bmff_box(b"ispe", &ispe_payload);
        let ipco = bmff_box(b"ipco", &ispe);
        let iprp = bmff_box(b"iprp", &ipco);
        let mut meta_payload = vec![0u8; 4]; // FullBox version+flags
        meta_payload.extend_from_slice(&iprp);
        let meta = bmff_box(b"meta", &meta_payload);

        let mut ftyp_payload = Vec::new();
        ftyp_payload.extend_from_slice(b"heic");
        ftyp_payload.extend_from_slice(&0u32.to_be_bytes());
        ftyp_payload.extend_from_slice(b"heicmif1");
        let ftyp = bmff_box(b"ftyp", &ftyp_payload);

        let mut out = ftyp;
        out.extend_from_slice(&meta);
        out
    }

    fn backdate_file(path: &Path, secs_ago: u64) {
        let t = std::time::SystemTime::now() - Duration::from_secs(secs_ago);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }

    struct ScanChangesGate {
        entered_tx: tokio::sync::oneshot::Sender<
            solstone_folder_sync::photo_contract::FolderPhotoScanChangesRequest,
        >,
        release_rx: tokio::sync::oneshot::Receiver<()>,
    }

    #[derive(Default)]
    struct MockPhotoJournalState {
        folder_photos_supported: bool,
        device_cid: String,
        folder_deliveries: Vec<SegmentDelivery>,
        scan_starts: Vec<solstone_folder_sync::photo_contract::FolderPhotoScanStartRequest>,
        scan_batches: Vec<solstone_folder_sync::photo_contract::FolderPhotoScanBatchRequest>,
        scan_finishes: Vec<solstone_folder_sync::photo_contract::FolderPhotoScanFinishRequest>,
        scan_changes: Vec<solstone_folder_sync::photo_contract::FolderPhotoScanChangesRequest>,
        statuses: Vec<solstone_folder_sync::photo_contract::FolderPhotoStatusRequest>,
        configures: Vec<FolderPhotoConfigureRequest>,
        wanted_queue: Vec<CollectionWantedItem>,
        non_copies: Vec<solstone_folder_sync::photo_contract::WantedNonCopyReport>,
        photo_uploads: Vec<(
            String,
            Vec<u8>,
            solstone_folder_sync::photo_contract::MetaPhotoUpload,
        )>,
        fail_next_changes_with_restart: bool,
        fail_next_wanted_with_restart: bool,
        fail_next_non_copy_with_restart: bool,
        fail_next_upload_with_write_conflict: bool,
        next_upload_not_wanted: bool,
        swapped_ack_once: Option<(String, String)>,
        override_ack_rendition_for_candidate: std::collections::BTreeMap<
            String,
            solstone_folder_sync::photo_contract::RenditionIdentity,
        >,
        live_status_override: Option<PhotoCollectionStatus>,
        live_wanted_revision_and_range: Option<(
            String,
            Option<solstone_folder_sync::photo_contract::RangeSpec>,
        )>,
        turned_off_tombstone: bool,
        drop_next_scan_start_reply_and_turn_off: bool,
        drop_next_scan_start_reply_after_apply: bool,
        drop_next_scan_start_before_arrival: bool,
        report_never_set_up_when_uncreated: bool,
        live_facet: Option<String>,
        h_facet_after_scan_start: Option<String>,
        journal_paused: bool,
        h_edit_after_scan_start: Option<(FolderInterpretation, bool)>,
        fail_next_scan_finish: bool,
        collection_created: bool,
        legacy_15_9_unconditional_scan_originals: bool,
        hold_upload_wanted_revisions: std::collections::BTreeSet<String>,
        held_upload_attempts: Vec<String>,
        wanted_polls: usize,
        block_next_scan_changes: Option<ScanChangesGate>,
        events: Vec<String>,
    }

    struct MockPhotoJournal {
        state: Arc<Mutex<MockPhotoJournalState>>,
    }

    impl MockPhotoJournal {
        fn new(folder_photos_supported: bool) -> (Self, Arc<Mutex<MockPhotoJournalState>>) {
            let state = Arc::new(Mutex::new(MockPhotoJournalState {
                folder_photos_supported,
                device_cid: "dev-cid-linux-test".to_owned(),
                ..MockPhotoJournalState::default()
            }));
            (
                Self {
                    state: Arc::clone(&state),
                },
                state,
            )
        }

        fn make_status(device_cid: &str, folder_id: &str) -> PhotoCollectionStatus {
            use solstone_folder_sync::photo_contract::{
                FolderPhotoUpgradeState, PHOTO_COLLECTION_CONTRACT_VERSION, PhotoCollectionCounts,
                PhotoCollectionRef, PhotoCollectionState,
            };
            PhotoCollectionStatus {
                contract_version: PHOTO_COLLECTION_CONTRACT_VERSION,
                collection: PhotoCollectionRef::Folder {
                    device_cid: device_cid.to_owned(),
                    folder_id: folder_id.to_owned(),
                },
                display_name: folder_id.to_owned(),
                state: PhotoCollectionState::On,
                substate: "ready".to_owned(),
                interpretation: Some(FolderInterpretation::Mixed),
                keep_originals: false,
                selection_revision: Some("srev-1".to_owned()),
                attention: None,
                device_attention: Vec::new(),
                counts: PhotoCollectionCounts::default(),
                history_estimates: Default::default(),
                upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
                recognized_export: None,
            }
        }
    }

    impl Journal for MockPhotoJournal {
        type Upload = SegmentDelivery;
        type Reply = Option<DeliveryOutcome>;

        fn capability(&self) -> BoxFuture<'_, Capability> {
            Box::pin(async { Capability::Supported })
        }

        fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
            Box::pin(async { true })
        }

        fn deliver<'a>(&'a self, upload: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
            Box::pin(async move {
                self.state
                    .lock()
                    .unwrap()
                    .folder_deliveries
                    .push(upload.clone());
                Some(DeliveryOutcome::Delivered)
            })
        }
    }

    impl FolderTransport for MockPhotoJournal {
        fn is_paired(&self) -> bool {
            true
        }
        fn is_offline(&self) -> bool {
            false
        }
        fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
            Box::pin(async move {
                self.state
                    .lock()
                    .unwrap()
                    .events
                    .push("fetch_facets".to_owned());
                (FacetsAvailability::Ready, Vec::new())
            })
        }
        fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
            Box::pin(async { Some(SupportedList::default()) })
        }
        fn fetch_estimate(
            &self,
            _: String,
            _: Vec<EstimateItem>,
        ) -> BoxFuture<'_, Option<BackfillEstimate>> {
            Box::pin(async { None })
        }
        fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
            Box::pin(async move {
                if self.state.lock().unwrap().folder_photos_supported {
                    Capability::Supported
                } else {
                    Capability::NotListed
                }
            })
        }
        fn photo_scan_start(
            &self,
            req: solstone_folder_sync::photo_contract::FolderPhotoScanStartRequest,
        ) -> BoxFuture<
            '_,
            PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoScanStartResponse>,
        > {
            Box::pin(async move {
                let mut st = self.state.lock().unwrap();
                if !st.folder_photos_supported {
                    return PhotoRouteOutcome::Disabled;
                }
                if st.fail_next_wanted_with_restart {
                    st.fail_next_wanted_with_restart = false;
                    st.events.push("wanted_scan_restart".to_owned());
                    return PhotoRouteOutcome::ScanRestart;
                }
                if st.drop_next_scan_start_before_arrival {
                    st.drop_next_scan_start_before_arrival = false;
                    st.events
                        .push("scan_start_dropped_before_arrival".to_owned());
                    return PhotoRouteOutcome::Transient;
                }
                let activate = req.activate;
                st.scan_starts.push(req.clone());
                if !activate && st.turned_off_tombstone {
                    st.events.push("scan_start_rejected_turned_off".to_owned());
                    return PhotoRouteOutcome::Rejected {
                        status: 400,
                        reason_code: Some("photo_collection_turned_off".to_owned()),
                    };
                }
                if activate {
                    st.turned_off_tombstone = false;
                }
                if st.drop_next_scan_start_reply_and_turn_off {
                    st.drop_next_scan_start_reply_and_turn_off = false;
                    // Journal accepted scan/start (clearing any prior tombstone), then reply
                    // was lost in transit AND H immediately turned the folder off again!
                    st.turned_off_tombstone = true;
                    st.events
                        .push("scan_start_reply_lost_then_h_off".to_owned());
                    return PhotoRouteOutcome::Transient;
                }
                let is_fresh = !st.collection_created;
                st.collection_created = true;
                if is_fresh || st.legacy_15_9_unconditional_scan_originals {
                    let mut initial = st
                        .live_status_override
                        .clone()
                        .unwrap_or_else(|| Self::make_status(&st.device_cid, &req.folder_id));
                    if is_fresh && let Some(interp) = req.interpretation {
                        initial.interpretation = Some(interp);
                    }
                    if let Some(ko) = req.keep_originals {
                        initial.keep_originals = ko;
                    }
                    if let Some(ref f) = req.facet {
                        st.live_facet = Some(f.clone());
                    }
                    st.live_status_override = Some(initial);
                }
                if let Some((h_interp, h_keep_orig)) = st.h_edit_after_scan_start.take() {
                    // Simulate H editing interpretation/keep_originals between scan/start and configure.
                    let mut edited = Self::make_status(&st.device_cid, &req.folder_id);
                    edited.interpretation = Some(h_interp);
                    edited.keep_originals = h_keep_orig;
                    st.live_status_override = Some(edited);
                }
                if let Some(h_facet) = st.h_facet_after_scan_start.take() {
                    st.live_facet = Some(h_facet);
                }
                if st.drop_next_scan_start_reply_after_apply {
                    st.drop_next_scan_start_reply_after_apply = false;
                    st.events
                        .push("scan_start_reply_lost_after_apply".to_owned());
                    return PhotoRouteOutcome::Transient;
                }
                let col = solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
                    device_cid: st.device_cid.clone(),
                    folder_id: req.folder_id.clone(),
                };
                PhotoRouteOutcome::Ok(
                    solstone_folder_sync::photo_contract::FolderPhotoScanStartResponse {
                        ok: true,
                        collection: col,
                    },
                )
            })
        }
        fn photo_scan_batch(
            &self,
            req: solstone_folder_sync::photo_contract::FolderPhotoScanBatchRequest,
        ) -> BoxFuture<
            '_,
            PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoScanBatchResponse>,
        > {
            Box::pin(async move {
                let mut st = self.state.lock().unwrap();
                if !st.folder_photos_supported {
                    return PhotoRouteOutcome::Disabled;
                }
                let accepted = req.candidates.len() as u64;
                st.scan_batches.push(req);
                PhotoRouteOutcome::Ok(
                    solstone_folder_sync::photo_contract::FolderPhotoScanBatchResponse {
                        ok: true,
                        accepted,
                    },
                )
            })
        }
        fn photo_scan_finish(
            &self,
            req: solstone_folder_sync::photo_contract::FolderPhotoScanFinishRequest,
        ) -> BoxFuture<
            '_,
            PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoScanFinishResponse>,
        > {
            Box::pin(async move {
                let mut st = self.state.lock().unwrap();
                if !st.folder_photos_supported {
                    return PhotoRouteOutcome::Disabled;
                }
                if st.fail_next_scan_finish {
                    st.fail_next_scan_finish = false;
                    st.events.push("scan_finish_interrupted".to_owned());
                    return PhotoRouteOutcome::Transient;
                }
                let status = st
                    .live_status_override
                    .clone()
                    .unwrap_or_else(|| Self::make_status(&st.device_cid, &req.folder_id));
                st.scan_finishes.push(req);
                PhotoRouteOutcome::Ok(
                    solstone_folder_sync::photo_contract::FolderPhotoScanFinishResponse {
                        ok: true,
                        selection_revision: "srev-1".to_owned(),
                        status,
                    },
                )
            })
        }
        fn photo_scan_changes(
            &self,
            req: solstone_folder_sync::photo_contract::FolderPhotoScanChangesRequest,
        ) -> BoxFuture<
            '_,
            PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoScanChangesResponse>,
        > {
            Box::pin(async move {
                let gate = self.state.lock().unwrap().block_next_scan_changes.take();
                if let Some(gate) = gate {
                    let _ = gate.entered_tx.send(req.clone());
                    let _ = gate.release_rx.await;
                }
                let mut st = self.state.lock().unwrap();
                if !st.folder_photos_supported {
                    return PhotoRouteOutcome::Disabled;
                }
                if !req.complete_listing && !req.removed_ids.is_empty() {
                    return PhotoRouteOutcome::Rejected {
                        status: 400,
                        reason_code: Some("incomplete_listing_removal".to_owned()),
                    };
                }
                if st.fail_next_changes_with_restart {
                    st.fail_next_changes_with_restart = false;
                    return PhotoRouteOutcome::ScanRestart;
                }
                let status = Self::make_status(&st.device_cid, &req.folder_id);
                st.events.push("scan_changes".to_owned());
                st.scan_changes.push(req);
                PhotoRouteOutcome::Ok(
                    solstone_folder_sync::photo_contract::FolderPhotoScanChangesResponse {
                        ok: true,
                        selection_revision: "srev-2".to_owned(),
                        status,
                    },
                )
            })
        }
        fn photo_status(
            &self,
            req: solstone_folder_sync::photo_contract::FolderPhotoStatusRequest,
        ) -> BoxFuture<
            '_,
            PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoStatusResponse>,
        > {
            Box::pin(async move {
                let mut st = self.state.lock().unwrap();
                if !st.folder_photos_supported {
                    return PhotoRouteOutcome::Disabled;
                }
                if st.turned_off_tombstone {
                    return PhotoRouteOutcome::Rejected {
                        status: 400,
                        reason_code: Some("photo_collection_turned_off".to_owned()),
                    };
                }
                let status = if st.report_never_set_up_when_uncreated && !st.collection_created {
                    let mut never = Self::make_status(&st.device_cid, &req.folder_id);
                    never.state =
                        solstone_folder_sync::photo_contract::PhotoCollectionState::ReadyToSetUp;
                    never.substate = "never_set_up".to_owned();
                    never.interpretation = None;
                    never.keep_originals = false;
                    never.selection_revision = None;
                    never
                } else {
                    st.live_status_override
                        .clone()
                        .unwrap_or_else(|| Self::make_status(&st.device_cid, &req.folder_id))
                };
                st.statuses.push(req);
                PhotoRouteOutcome::Ok(
                    solstone_folder_sync::photo_contract::FolderPhotoStatusResponse {
                        ok: true,
                        status,
                    },
                )
            })
        }
        fn photo_configure(
            &self,
            req: FolderPhotoConfigureRequest,
        ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
            Box::pin(async move {
                let mut st = self.state.lock().unwrap();
                if !st.folder_photos_supported {
                    return PhotoRouteOutcome::Disabled;
                }
                let mut status = st
                    .live_status_override
                    .clone()
                    .unwrap_or_else(|| Self::make_status(&st.device_cid, &req.folder_id));
                if let Some(interp) = req.interpretation {
                    status.interpretation = Some(interp);
                }
                if let Some(ko) = req.keep_originals {
                    status.keep_originals = ko;
                }
                if st.live_status_override.is_some() {
                    st.live_status_override = Some(status.clone());
                }
                st.configures.push(req);
                PhotoRouteOutcome::Ok(status)
            })
        }
        fn photo_wanted(
            &self,
            folder_id: String,
            _limit: usize,
        ) -> BoxFuture<
            '_,
            PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoWantedResponse>,
        > {
            Box::pin(async move {
                let mut st = self.state.lock().unwrap();
                st.wanted_polls += 1;
                if !st.folder_photos_supported {
                    return PhotoRouteOutcome::Disabled;
                }
                if st.fail_next_wanted_with_restart {
                    st.fail_next_wanted_with_restart = false;
                    st.events.push("wanted_scan_restart".to_owned());
                    return PhotoRouteOutcome::ScanRestart;
                }
                let col = solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
                    device_cid: st.device_cid.clone(),
                    folder_id,
                };
                let paused = st.journal_paused;
                let wanted = if paused {
                    Vec::new()
                } else {
                    std::mem::take(&mut st.wanted_queue)
                };
                let (selection_revision, range) = st
                    .live_wanted_revision_and_range
                    .clone()
                    .map_or((Some("srev-1".to_owned()), None), |(rev, rng)| {
                        (Some(rev), rng)
                    });
                PhotoRouteOutcome::Ok(
                    solstone_folder_sync::photo_contract::FolderPhotoWantedResponse {
                        collection: col,
                        selection_revision,
                        backpressured: false,
                        paused,
                        range,
                        remaining: 0,
                        wanted,
                    },
                )
            })
        }
        fn photo_non_copy(
            &self,
            req: solstone_folder_sync::photo_contract::WantedNonCopyReport,
        ) -> BoxFuture<
            '_,
            PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoNonCopyResponse>,
        > {
            Box::pin(async move {
                let mut st = self.state.lock().unwrap();
                if !st.folder_photos_supported {
                    return PhotoRouteOutcome::Disabled;
                }
                if st.fail_next_non_copy_with_restart {
                    st.fail_next_non_copy_with_restart = false;
                    st.events.push("non_copy_scan_restart".to_owned());
                    return PhotoRouteOutcome::ScanRestart;
                }
                // Enforce B's mTLS device_cid check: empty/mismatched cid -> 403 Forbidden!
                match &req.collection {
                    solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
                        device_cid,
                        ..
                    } if device_cid == &st.device_cid => {}
                    _ => return PhotoRouteOutcome::Forbidden,
                }
                let cid = req.candidate_id.clone();
                let wrev = req.wanted_revision.clone();
                st.events.push(format!("non_copy:{wrev}:{:?}", req.status));
                st.non_copies.push(req);
                PhotoRouteOutcome::Ok(
                    solstone_folder_sync::photo_contract::FolderPhotoNonCopyResponse {
                        ok: true,
                        status: "recorded".to_owned(),
                        candidate_id: cid,
                        wanted_revision: wrev,
                    },
                )
            })
        }
        fn upload_collection_photo(
            &self,
            submitted_filename: String,
            bytes: Vec<u8>,
            meta_photo: solstone_folder_sync::photo_contract::MetaPhotoUpload,
            _captured_at: Option<String>,
        ) -> BoxFuture<'_, PhotoUploadOutcome> {
            Box::pin(async move {
                let mut st = self.state.lock().unwrap();
                match &meta_photo.collection {
                    solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
                        device_cid,
                        ..
                    } if device_cid == &st.device_cid => {}
                    _ => return PhotoUploadOutcome::Forbidden,
                }
                if st
                    .hold_upload_wanted_revisions
                    .contains(&meta_photo.wanted_revision)
                {
                    st.held_upload_attempts
                        .push(meta_photo.wanted_revision.clone());
                    st.events
                        .push(format!("hold:{}", meta_photo.wanted_revision));
                    return PhotoUploadOutcome::Hold {
                        status_code: Some(503),
                        reason_code: Some("transient_hold".to_owned()),
                    };
                }
                if st.fail_next_upload_with_write_conflict {
                    st.fail_next_upload_with_write_conflict = false;
                    return PhotoUploadOutcome::Hold {
                        status_code: Some(409),
                        reason_code: Some("journal_write_failed".to_owned()),
                    };
                }
                if st.next_upload_not_wanted {
                    st.next_upload_not_wanted = false;
                    return PhotoUploadOutcome::NotWanted {
                        reason_code: Some("photo_not_wanted".to_owned()),
                    };
                }
                let (ack_candidate_id, ack_wanted_revision) =
                    if let Some((swap_cid, swap_wrev)) = st.swapped_ack_once.take() {
                        (swap_cid, swap_wrev)
                    } else {
                        (
                            meta_photo.asset_id.clone(),
                            meta_photo.wanted_revision.clone(),
                        )
                    };
                let rendition = st
                    .override_ack_rendition_for_candidate
                    .get(&ack_candidate_id)
                    .cloned()
                    .unwrap_or(solstone_folder_sync::photo_contract::RenditionIdentity {
                        rendition_kind: meta_photo.rendition_kind,
                        revision: None,
                        edit_id: None,
                        parent_original_sha256: None,
                        transform_reason: None,
                    });
                let ack = solstone_folder_sync::photo_contract::PixelReceiptAck {
                    ack_kind: solstone_folder_sync::photo_contract::PIXEL_RECEIPT_ACK_KIND
                        .to_owned(),
                    collection: meta_photo.collection.clone(),
                    candidate_id: ack_candidate_id,
                    wanted_revision: ack_wanted_revision,
                    rendition,
                    receipt_id: Some("rcpt-mock-1".to_owned()),
                    coordinate: Some(
                        solstone_folder_sync::photo_contract::PhotoSegmentCoordinate {
                            day: "20260715".to_owned(),
                            stream: "photos".to_owned(),
                            segment: "120000_1".to_owned(),
                        },
                    ),
                    digests: None,
                    client_class:
                        solstone_folder_sync::photo_contract::PixelReceiptClientClass::Delivered,
                };
                st.events
                    .push(format!("upload:{}", meta_photo.wanted_revision));
                st.photo_uploads
                    .push((submitted_filename, bytes, meta_photo));
                PhotoUploadOutcome::Receipt(Box::new(ack))
            })
        }
    }

    fn fast_worker_timeouts() -> WorkerTimeouts {
        WorkerTimeouts {
            probe: Duration::from_secs(2),
            walk: Duration::from_secs(5),
            mount_read_file: Duration::from_secs(2),
            mount_check_budget: Duration::from_secs(5),
            check_file: Duration::from_secs(2),
            look_every: Duration::from_millis(40),
            quit_send: Duration::from_millis(100),
        }
    }

    fn test_preview_edge_factory(
        counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>>,
    ) -> PhotoEdgeFactory {
        Box::new(move |counters| {
            *counter_slot.lock().unwrap() = Some(Arc::clone(&counters));
            Arc::new(SystemPhotoEdge::with_encoder(
                counters,
                Arc::new(|_src, dst, _max_edge, _max_bytes| {
                    // Clean metadata-stripped JPEG output.
                    std::fs::write(dst, [0xff, 0xd8, 0xff, 0xd9]).map_err(|e| e.to_string())
                }),
            ))
        })
    }

    #[tokio::test]
    async fn shared_photo_path_mixed_folder_proves_zero_unselected_full_reads_and_exact_receipt_separation()
     {
        use solstone_folder_sync::photo_contract::{
            CaptureTimeEvidence, CollectionWantedItem, PhotoDeliveryMode,
        };

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let mixed = home.join("Mixed");
        std::fs::create_dir_all(mixed.join("Apple.photoslibrary/originals")).unwrap();

        let sel_bytes = build_exif_jpeg_with_large_body(Some("2026:07:15 09:14:22"), 128 * 1024);
        let unsel_bytes = build_exif_jpeg_with_large_body(Some("2026:07:14 08:00:00"), 128 * 1024);
        let undated_bytes = build_exif_jpeg_with_large_body(None, 128 * 1024);
        let gnome_png = build_png(true);
        let camera_png = build_png(false);

        std::fs::write(mixed.join("note.md"), b"trip journal note").unwrap();
        std::fs::write(mixed.join("vacation_selected.jpg"), &sel_bytes).unwrap();
        std::fs::write(mixed.join("vacation_unselected.jpg"), &unsel_bytes).unwrap();
        std::fs::write(mixed.join("undated_unselected.jpg"), &undated_bytes).unwrap();
        std::fs::write(mixed.join("gnome_shot.png"), &gnome_png).unwrap();
        std::fs::write(mixed.join("camera_photo.png"), &camera_png).unwrap();
        std::fs::write(
            mixed.join("Apple.photoslibrary/originals/inside.jpg"),
            &sel_bytes,
        )
        .unwrap();

        for rel in [
            "note.md",
            "vacation_selected.jpg",
            "vacation_unselected.jpg",
            "undated_unselected.jpg",
            "gnome_shot.png",
            "camera_photo.png",
            "Apple.photoslibrary/originals/inside.jpg",
        ] {
            backdate_file(&mixed.join(rel), 600);
        }

        let (transport, mock) = MockPhotoJournal::new(true);
        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            home.join("state"),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot))),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );

        // Wait until capability poll completes so journal_lists_folder_photos == Some(true).
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        // Setup and confirm brand-new folder.
        let begin_json = serde_json::to_string(&FolderActionRequest::BeginSetup {
            path: mixed.display().to_string(),
            overlap: None,
        })
        .unwrap();
        let after_begin: FoldersDocument =
            serde_json::from_str(&handle.action(&begin_json).await).unwrap();
        let folder_id = after_begin.folders[0].id.clone();
        assert!(after_begin.folders[0].photo_path_opted_in);

        let confirm_json = serde_json::to_string(&FolderActionRequest::Confirm {
            id: folder_id.clone(),
            span: Span::All,
        })
        .unwrap();
        let _ = handle.action(&confirm_json).await;

        // Wait for initial full scan + configure + folder delivery to complete.
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    !st.scan_finishes.is_empty()
                        && !st.configures.is_empty()
                        && !st.folder_deliveries.is_empty()
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("initial scan, configure, and folder delivery must complete");

        // Verify scan candidates, exclusion of .photoslibrary & GNOME screenshot, undated truthfulness,
        // and ZERO inline photo content parts on the folder stream.
        let selected_cand_id = {
            let st = mock.lock().unwrap();
            let all_cands: Vec<_> = st
                .scan_batches
                .iter()
                .flat_map(|b| b.candidates.iter())
                .collect();
            assert_eq!(all_cands.len(), 4, "expected 4 non-screenshot still photos");
            assert!(
                all_cands
                    .iter()
                    .all(|c| !c.relative_path.contains(".photoslibrary"))
            );
            assert!(
                all_cands
                    .iter()
                    .all(|c| c.relative_path != "gnome_shot.png")
            );
            assert!(
                all_cands
                    .iter()
                    .any(|c| c.relative_path == "camera_photo.png")
            );
            let undated = all_cands
                .iter()
                .find(|c| c.relative_path == "undated_unselected.jpg")
                .unwrap();
            assert_eq!(undated.capture_time, CaptureTimeEvidence::Missing);

            // Folder stream must NEVER carry FileKind::Photo in content_files, while keeping Note & Screenshot!
            for del in &st.folder_deliveries {
                assert!(
                    del.content_files.iter().all(|c| c.kind != FileKind::Photo),
                    "shared photo path must never send inline photo content on folder stream"
                );
            }
            assert!(st.folder_deliveries.iter().any(|d| {
                d.content_files
                    .iter()
                    .any(|c| c.rel_path == "note.md" && c.kind == FileKind::Note)
            }));
            assert!(st.folder_deliveries.iter().any(|d| {
                d.content_files
                    .iter()
                    .any(|c| c.rel_path == "gnome_shot.png" && c.kind == FileKind::Screenshot)
            }));

            all_cands
                .iter()
                .find(|c| c.relative_path == "vacation_selected.jpg")
                .unwrap()
                .candidate_id
                .clone()
        };

        // Before ANY item is selected, unified PhotoIoCounters MUST prove ZERO full reads/hashes!
        let counters = counter_slot.lock().unwrap().clone().unwrap();
        let before_select = counters.snapshot();
        assert_eq!(before_select.header_reads, 4);
        assert!(before_select.header_bytes < 16 * 1024);
        assert_eq!(before_select.full_reads, 0);
        assert_eq!(before_select.original_hashes, 0);
        assert_eq!(before_select.remote_hydrations, 0);

        // Server leases ONLY vacation_selected.jpg with opaque wanted_revision token.
        {
            let mut st = mock.lock().unwrap();
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: selected_cand_id.clone(),
                submitter_local_id: Some(selected_cand_id.clone()),
                relative_path: Some("vacation_selected.jpg".to_owned()),
                wanted_revision: "wrev-0011223344556677".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Preview512,
                max_edge: Some(512),
                max_bytes: 2 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:14:22Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
        }

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock.lock().unwrap().photo_uploads.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("selected photo preview must upload");

        {
            let st = mock.lock().unwrap();
            assert_eq!(st.photo_uploads.len(), 1);
            let (filename, bytes, meta) = &st.photo_uploads[0];
            assert_eq!(filename, "library_photo.jpg");
            assert_eq!(bytes, &[0xff, 0xd8, 0xff, 0xd9]);
            assert_eq!(meta.asset_id, selected_cand_id);
            assert_eq!(meta.wanted_revision, "wrev-0011223344556677");
            assert_eq!(meta.delivery_mode, PhotoDeliveryMode::Preview512);
            assert_eq!(
                meta.sender_original_sha256.as_deref(),
                Some(solstone_folder_sync::files::sha256_hex(&sel_bytes).as_str())
            );
        }

        // Unified counter proof: ONLY the 1 selected photo was read/hashed!
        let after_select = counters.snapshot();
        assert_eq!(after_select.full_reads, 2); // 1 original hash + 1 preview encode for the 1 selected photo
        assert_eq!(after_select.original_hashes, 1);
        assert_eq!(after_select.preview_preparations, 1);
        assert_eq!(after_select.remote_hydrations, 0);

        // Rename unselected photo (same inode) -> scan/changes updates path with ZERO extra full reads!
        std::fs::rename(
            mixed.join("vacation_unselected.jpg"),
            mixed.join("vacation_unselected_renamed.jpg"),
        )
        .unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if mock.lock().unwrap().scan_changes.iter().any(|chg| {
                    chg.added_or_updated
                        .iter()
                        .any(|c| c.relative_path == "vacation_unselected_renamed.jpg")
                }) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("rename must sync via scan/changes");
        assert_eq!(counters.snapshot().full_reads, 2);
        assert_eq!(counters.snapshot().original_hashes, 1);

        handle.shutdown(task).await;
    }

    #[tokio::test]
    async fn existing_folder_opt_in_is_prospective_keeps_renamed_pre_existing_out_and_unlocks_history_explicitly()
     {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let folder = home.join("Existing");
        std::fs::create_dir_all(&folder).unwrap();
        let old_bytes = build_exif_jpeg_with_large_body(Some("2025:01:10 10:00:00"), 8 * 1024);
        std::fs::write(folder.join("old_photo.jpg"), &old_bytes).unwrap();
        backdate_file(&folder.join("old_photo.jpg"), 600);

        // Pre-configure as an existing legacy folder (photo_path_opted_in == None).
        let state_dir = home.join("state");
        let folder_id = {
            let mut eng = Engine::open(state_dir.clone(), home.to_owned(), Arc::new(SystemClock));
            let id = eng.begin_setup(&folder, None).unwrap();
            eng.confirm_folder(&id, Span::All).unwrap();
            id
        };

        let (transport, mock) = MockPhotoJournal::new(true);
        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            state_dir,
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot))),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );

        tokio::time::sleep(Duration::from_millis(200)).await;
        // Existing folder MUST NOT silently call /folder/photos/* before opt-in!
        assert!(mock.lock().unwrap().scan_starts.is_empty());

        // Owner opts in prospectively (include_history = false).
        let opt_in = serde_json::to_string(&FolderActionRequest::SetPhotoPath {
            id: folder_id.clone(),
            enabled: true,
            include_history: false,
        })
        .unwrap();
        let _ = handle.action(&opt_in).await;

        // Wait for 0-item bootstrap scan + configure(range: "none").
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    !st.scan_starts.is_empty()
                        && !st.scan_finishes.is_empty()
                        && !st.configures.is_empty()
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("0-item opt-in bootstrap must complete");

        {
            let st = mock.lock().unwrap();
            assert_eq!(st.scan_starts[0].total_items, 0);
            assert!(st.scan_batches.is_empty());
            assert_eq!(st.scan_finishes[0].items_checked, 0);
            assert_eq!(
                st.configures[0].initial_range,
                Some(solstone_folder_sync::photo_contract::RangeSpec::none())
            );
            assert!(st.configures[0].range.is_none());
            assert!(st.configures[0].widen_range.is_none());
            assert!(st.configures[0].interpretation.is_none());
            assert!(st.configures[0].keep_originals.is_none());
            assert!(st.configures[0].paused.is_none());
        }

        // Rename pre-existing file (same inode) AND add a new arrival with an older EXIF date!
        std::fs::rename(
            folder.join("old_photo.jpg"),
            folder.join("old_photo_renamed.jpg"),
        )
        .unwrap();
        let arrived_bytes = build_exif_jpeg_with_large_body(Some("2024:06:01 11:00:00"), 8 * 1024);
        std::fs::write(folder.join("arrived_today.jpg"), &arrived_bytes).unwrap();
        backdate_file(&folder.join("arrived_today.jpg"), 10);

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if mock.lock().unwrap().scan_changes.iter().any(|chg| {
                    chg.added_or_updated
                        .iter()
                        .any(|c| c.relative_path == "arrived_today.jpg")
                }) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("post-opt-in arrival must sync via scan/changes");

        {
            let st = mock.lock().unwrap();
            assert!(
                st.scan_changes.iter().all(|chg| {
                    chg.added_or_updated
                        .iter()
                        .all(|c| c.relative_path != "old_photo_renamed.jpg")
                }),
                "renamed pre-opt-in photo must stay excluded"
            );
        }

        // Explicit ScanOlderPhotoHistory scans held-out old_photo_renamed.jpg metadata-only
        // WITHOUT sending any explicit historical range or widen_range!
        let history_req = serde_json::to_string(&FolderActionRequest::ScanOlderPhotoHistory {
            id: folder_id.clone(),
        })
        .unwrap();
        let _ = handle.action(&history_req).await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                    st.scan_batches.iter().any(|b| {
                        b.candidates
                            .iter()
                            .any(|c| c.relative_path == "old_photo_renamed.jpg")
                    }) && doc.folders[0].older_photo_history_scanned
                        && !doc.folders[0].has_held_out_photo_history
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("ScanOlderPhotoHistory must scan pre-existing photos metadata-only");

        {
            let st = mock.lock().unwrap();
            assert!(
                st.configures
                    .iter()
                    .all(|c| c.range.is_none() && c.widen_range.is_none()),
                "desktop worker must NEVER send explicit range or widen_range"
            );
        }

        handle.shutdown(task).await;
    }

    #[tokio::test]
    async fn originals_unsupported_original_conflicts_restart_hydration_and_turn_off_work_end_to_end()
     {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, PhotoDeliveryMode, WantedNonCopyStatus,
        };

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let folder = home.join("Camera");
        std::fs::create_dir_all(&folder).unwrap();
        let jpg_bytes = build_exif_jpeg_with_large_body(Some("2026:07:15 10:00:00"), 4 * 1024);
        let heic_bytes = build_minimal_heic();
        std::fs::write(folder.join("keep_me.jpg"), &jpg_bytes).unwrap();
        std::fs::write(folder.join("iphone.heic"), &heic_bytes).unwrap();
        backdate_file(&folder.join("keep_me.jpg"), 600);
        backdate_file(&folder.join("iphone.heic"), 600);

        let state_dir = home.join("state");
        let (transport, mock) = MockPhotoJournal::new(true);
        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            state_dir.clone(),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot))),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let begin = serde_json::to_string(&FolderActionRequest::BeginSetup {
            path: folder.display().to_string(),
            overlap: None,
        })
        .unwrap();
        let doc: FoldersDocument = serde_json::from_str(&handle.action(&begin).await).unwrap();
        let folder_id = doc.folders[0].id.clone();

        let set_orig = serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
            id: folder_id.clone(),
            enabled: true,
        })
        .unwrap();
        let _ = handle.action(&set_orig).await;

        let confirm = serde_json::to_string(&FolderActionRequest::Confirm {
            id: folder_id.clone(),
            span: Span::All,
        })
        .unwrap();
        let _ = handle.action(&confirm).await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    !st.scan_finishes.is_empty() && !st.configures.is_empty()
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .unwrap();

        let (jpg_cid, heic_cid) = {
            let st = mock.lock().unwrap();
            assert_eq!(st.scan_starts[0].keep_originals, Some(true));
            assert!(
                st.configures[0].keep_originals.is_none(),
                "setup keep_originals already sent via scan/start must not be replayed in configure"
            );
            let cands: Vec<_> = st
                .scan_batches
                .iter()
                .flat_map(|b| b.candidates.iter())
                .collect();
            let jpg = cands
                .iter()
                .find(|c| c.relative_path == "keep_me.jpg")
                .unwrap()
                .candidate_id
                .clone();
            let heic = cands
                .iter()
                .find(|c| c.relative_path == "iphone.heic")
                .unwrap()
                .candidate_id
                .clone();
            (jpg, heic)
        };

        // Simulate 409 journal_write_failed on first attempt (must hold & retry!),
        // plus UnsupportedOriginal for HEIC original lease.
        {
            let mut st = mock.lock().unwrap();
            st.fail_next_upload_with_write_conflict = true;
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: jpg_cid.clone(),
                submitter_local_id: Some(jpg_cid.clone()),
                relative_path: Some("keep_me.jpg".to_owned()),
                wanted_revision: "wrev-orig-jpg".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Original,
                max_edge: None,
                max_bytes: 64 * 1024 * 1024,
                captured_at: Some("2026-07-15T10:00:00Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: heic_cid.clone(),
                submitter_local_id: Some(heic_cid.clone()),
                relative_path: Some("iphone.heic".to_owned()),
                wanted_revision: "wrev-orig-heic".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Original,
                max_edge: None,
                max_bytes: 64 * 1024 * 1024,
                captured_at: None,
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
        }

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    !st.photo_uploads.is_empty() && !st.non_copies.is_empty()
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("original jpg must retry after 409 write conflict and heic must report unsupported_original");

        {
            let st = mock.lock().unwrap();
            let (fname, bytes, meta) = &st.photo_uploads[0];
            assert_eq!(fname, "photo_original.jpg");
            assert_eq!(bytes, &jpg_bytes);
            assert_eq!(meta.delivery_mode, PhotoDeliveryMode::Original);
            assert_eq!(meta.wanted_revision, "wrev-orig-jpg");
            assert_eq!(
                st.non_copies[0].status,
                WantedNonCopyStatus::UnsupportedOriginal
            );
            assert_eq!(st.non_copies[0].wanted_revision, "wrev-orig-heic");
        }

        // Shutdown, verify zero device_cid persisted on disk, restart, and verify status hydrates
        // runtime_collection BEFORE sending any upload/non-copy (never triggering 403!).
        handle.shutdown(task).await;
        let persisted =
            std::fs::read_to_string(state_dir.join("photos").join(format!("{folder_id}.json")))
                .unwrap();
        assert!(!persisted.contains("dev-cid-linux-test"));

        let (transport2, mock2) = MockPhotoJournal::new(true);
        {
            let mut st = mock2.lock().unwrap();
            st.fail_next_changes_with_restart = true;
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: jpg_cid.clone(),
                submitter_local_id: Some(jpg_cid.clone()),
                relative_path: Some("keep_me.jpg".to_owned()),
                wanted_revision: "wrev-after-restart".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Original,
                max_edge: None,
                max_bytes: 64 * 1024 * 1024,
                captured_at: Some("2026-07-15T10:00:00Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
        }
        // Also add a new file so scan/changes hits 409 photos_scan_restart and recovers via full scan!
        std::fs::write(folder.join("fresh_after_restart.jpg"), &jpg_bytes).unwrap();
        backdate_file(&folder.join("fresh_after_restart.jpg"), 10);

        let (_cond_tx2, cond_rx2) = watch::channel(HostReadConditions::default());
        let (_ready_tx2, ready_rx2) = watch::channel(true);
        let (handle2, task2, _wake2, _shutdown2) = start_inner_with_photo_edge(
            Arc::new(transport2),
            state_dir,
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot))),
            cond_rx2,
            ready_rx2,
            fast_worker_timeouts(),
        );

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock2.lock().unwrap();
                    !st.statuses.is_empty()
                        && !st.scan_finishes.is_empty()
                        && !st.photo_uploads.is_empty()
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("restarted worker must hydrate status, recover 409 scan_restart, and upload");

        // Turn off folder -> flushes configure { turn_off: true } strictly scoped to this folder.
        let turn_off = serde_json::to_string(&FolderActionRequest::TurnOff {
            id: folder_id.clone(),
        })
        .unwrap();
        let _ = handle2.action(&turn_off).await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if mock2
                    .lock()
                    .unwrap()
                    .configures
                    .iter()
                    .any(|c| c.folder_id == folder_id && c.turn_off)
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("turn_off must flush configure(turn_off=true)");

        handle2.shutdown(task2).await;
    }

    #[tokio::test]
    async fn offline_unmount_cloud_only_and_legacy_fallback_preserve_safety_invariants() {
        use solstone_folder_sync::photo_contract::{
            CloudAvailability, CollectionWantedItem, PhotoDeliveryMode, WantedNonCopyStatus,
        };
        use std::collections::BTreeSet;
        use std::sync::atomic::{AtomicBool, Ordering};

        struct CloudAndOfflineFs {
            unmounted: Arc<AtomicBool>,
            now_ms: i64,
        }

        impl FolderFs for CloudAndOfflineFs {
            fn probe_path(&self, raw_path: &Path) -> Option<PathBuf> {
                SystemFolderFs.probe_path(raw_path)
            }
            fn walk(
                &self,
                _root: &Path,
                _recents: &crate::screenshots::proof::Recents,
                _cancel: &AtomicBool,
            ) -> Result<engine::WalkOutcome, ListingError> {
                if self.unmounted.load(Ordering::SeqCst) {
                    return Err(ListingError::Missing);
                }
                Ok(engine::WalkOutcome {
                    limited_mount: true,
                    root_is_mountpoint: true,
                    root_fs_type: Some(0x6573_5546),
                    root_resident: false,
                    seen_dirs: BTreeSet::new(),
                    mounted_subdirs: BTreeSet::new(),
                    files: vec![engine::WalkedFile {
                        resident: false,
                        rel_path: "cloud_still.jpg".to_owned(),
                        inode: Some((777, 1)),
                        lasting_id: None,
                        size_bytes: 50_000,
                        mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
                        exact_mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
                        metadata: PlatformMetadata {
                            size_bytes: 50_000,
                            modified_ms: self.now_ms - 600_000,
                            created_ms: None,
                            extension: Some("jpg".to_owned()),
                            mime: Some("image/jpeg".to_owned()),
                            origin_url: None,
                            referrer_url: None,
                            origin_domain: None,
                        },
                        is_screenshot: false,
                    }],
                    unreadable: 0,
                    deferred_partials: 0,
                    complete: true,
                    png_marks_probed: Vec::new(),
                    png_marks_cached: Vec::new(),
                    png_mark_disk_probes: 0,
                    ..Default::default()
                })
            }
            fn stage_remote_file(
                &self,
                _root: &Path,
                _rel_path: &str,
                _limit: u64,
                _dest: &Path,
                _cancel: &AtomicBool,
            ) -> io::Result<local::StagedRead> {
                panic!("cloud photo must NEVER trigger inline folder mount read!");
            }
            fn check_file(&self, _root: &Path, _rel_path: &str) -> FileCheck {
                FileCheck::File { resident: false }
            }
        }

        struct CloudOnlyPhotoEdge {
            counters: Arc<PhotoIoCounters>,
            now_ms: i64,
        }

        impl PhotoEdge for CloudOnlyPhotoEdge {
            fn inspect_metadata(
                &self,
                _root: &Path,
                _rel_path: &str,
                _sidecar_path: Option<&str>,
                _sidecar_state: solstone_folder_sync::photo_contract::SidecarPairingState,
                _allow_remote: bool,
            ) -> solstone_folder_sync::photo_sync::PhotoEdgeMetadataResult {
                panic!(
                    "inspect_metadata must NEVER be called for cloud-only photo while allow_remote=false"
                );
            }
            fn stat_photo(
                &self,
                _root: &Path,
                _rel_path: &str,
            ) -> solstone_folder_sync::photo_sync::PhotoFileStat {
                solstone_folder_sync::photo_sync::PhotoFileStat::Present {
                    inode: Some((777, 1)),
                    size_bytes: 50_000,
                    mtime_ms: self.now_ms - 600_000,
                    resident: false,
                    is_placeholder: true,
                }
            }
            fn hash_accessible_original(
                &self,
                _root: &Path,
                _rel_path: &str,
                _max_bytes: u64,
                _allow_remote: bool,
            ) -> Result<(String, u64), solstone_folder_sync::photo_sync::PhotoPrepareFailure>
            {
                self.counters.record_remote_hydration();
                Err(solstone_folder_sync::photo_sync::PhotoPrepareFailure::CloudWaiting)
            }
            fn prepare_preview_512(
                &self,
                _root: &Path,
                _rel_path: &str,
                _max_edge: u32,
                _max_bytes: u64,
                _allow_remote: bool,
            ) -> Result<Vec<u8>, solstone_folder_sync::photo_sync::PhotoPrepareFailure>
            {
                self.counters.record_remote_hydration();
                Err(solstone_folder_sync::photo_sync::PhotoPrepareFailure::CloudWaiting)
            }
            fn read_original_for_upload(
                &self,
                _root: &Path,
                _rel_path: &str,
                _max_bytes: u64,
                _allow_remote: bool,
            ) -> Result<
                solstone_folder_sync::photo_sync::PreparedPhotoBytes,
                solstone_folder_sync::photo_sync::PhotoPrepareFailure,
            > {
                self.counters.record_remote_hydration();
                Err(solstone_folder_sync::photo_sync::PhotoPrepareFailure::CloudWaiting)
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let mount = home.join("CloudDrive");
        std::fs::create_dir_all(&mount).unwrap();

        let now_ms = solstone_vault::Clock::now_ms(&SystemClock);
        let unmounted = Arc::new(AtomicBool::new(false));
        let (transport, mock) = MockPhotoJournal::new(true);
        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let counter_slot_factory = Arc::clone(&counter_slot);
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            home.join("state"),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            Some(Arc::new(CloudAndOfflineFs {
                unmounted: Arc::clone(&unmounted),
                now_ms,
            })),
            Some(Box::new(move |counters| {
                *counter_slot_factory.lock().unwrap() = Some(Arc::clone(&counters));
                Arc::new(CloudOnlyPhotoEdge { counters, now_ms })
            })),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let begin = serde_json::to_string(&FolderActionRequest::BeginSetup {
            path: mount.display().to_string(),
            overlap: None,
        })
        .unwrap();
        let doc: FoldersDocument = serde_json::from_str(&handle.action(&begin).await).unwrap();
        let folder_id = doc.folders[0].id.clone();

        let confirm = serde_json::to_string(&FolderActionRequest::Confirm {
            id: folder_id.clone(),
            span: Span::All,
        })
        .unwrap();
        let _ = handle.action(&confirm).await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock.lock().unwrap().scan_finishes.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .unwrap();

        let cloud_cid = {
            let st = mock.lock().unwrap();
            let cand = &st.scan_batches[0].candidates[0];
            assert_eq!(cand.relative_path, "cloud_still.jpg");
            assert_eq!(cand.availability, CloudAvailability::CloudOnly);
            cand.candidate_id.clone()
        };

        // Lease the cloud-only item while read_mount_contents is false -> must report cloud_waiting
        // with ZERO remote hydrations!
        {
            let mut st = mock.lock().unwrap();
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: cloud_cid.clone(),
                submitter_local_id: Some(cloud_cid.clone()),
                relative_path: Some("cloud_still.jpg".to_owned()),
                wanted_revision: "wrev-cloud-1".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Preview512,
                max_edge: Some(512),
                max_bytes: 2 * 1024 * 1024,
                captured_at: None,
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
        }
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock.lock().unwrap().non_copies.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("cloud-only item must report cloud_waiting");
        assert_eq!(
            mock.lock().unwrap().non_copies[0].status,
            WantedNonCopyStatus::CloudWaiting
        );
        let counters = counter_slot.lock().unwrap().clone().unwrap();
        assert_eq!(counters.snapshot().remote_hydrations, 0);

        // Unmount the volume -> status reports volume_offline, ZERO gone or removed_ids!
        unmounted.store(true, Ordering::SeqCst);
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if mock.lock().unwrap().statuses.iter().any(|s| {
                    s.access_state == "unavailable"
                        && s.attention_code.as_deref() == Some("volume_offline")
                }) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("unmounted volume must report volume_offline status");
        {
            let st = mock.lock().unwrap();
            assert!(
                st.non_copies
                    .iter()
                    .all(|n| n.status != WantedNonCopyStatus::Gone),
                "unmounted volume must never emit non-copy gone"
            );
            assert!(
                st.scan_changes.iter().all(|c| c.removed_ids.is_empty()),
                "unmounted volume must never emit removed_ids"
            );
        }

        handle.shutdown(task).await;

        // Legacy journal without `folder_photos` capability degrades cleanly to inline folder upload.
        let legacy_dir = tempfile::tempdir().unwrap();
        let legacy_home = legacy_dir.path();
        let legacy_folder = legacy_home.join("LegacyPhotos");
        std::fs::create_dir_all(&legacy_folder).unwrap();
        std::fs::write(
            legacy_folder.join("legacy.jpg"),
            build_exif_jpeg_with_large_body(Some("2026:07:15 09:00:00"), 1024),
        )
        .unwrap();
        backdate_file(&legacy_folder.join("legacy.jpg"), 600);
        let (legacy_transport, legacy_mock) = MockPhotoJournal::new(false);
        let (_c_tx, c_rx) = watch::channel(HostReadConditions::default());
        let (_r_tx, r_rx) = watch::channel(true);
        let (l_handle, l_task, _lw, _ls) = start_inner_with_photo_edge(
            Arc::new(legacy_transport),
            legacy_home.join("state"),
            legacy_home.to_owned(),
            legacy_home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            None,
            c_rx,
            r_rx,
            fast_worker_timeouts(),
        );
        let begin_l = serde_json::to_string(&FolderActionRequest::BeginSetup {
            path: legacy_folder.display().to_string(),
            overlap: None,
        })
        .unwrap();
        let doc_l: FoldersDocument =
            serde_json::from_str(&l_handle.action(&begin_l).await).unwrap();
        let confirm_l = serde_json::to_string(&FolderActionRequest::Confirm {
            id: doc_l.folders[0].id.clone(),
            span: Span::All,
        })
        .unwrap();
        let _ = l_handle.action(&confirm_l).await;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !legacy_mock.lock().unwrap().folder_deliveries.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("legacy journal must receive inline photo delivery");
        {
            let st = legacy_mock.lock().unwrap();
            assert!(st.scan_starts.is_empty());
            assert!(st.folder_deliveries.iter().any(|d| {
                d.content_files
                    .iter()
                    .any(|c| c.rel_path == "legacy.jpg" && c.kind == FileKind::Photo)
            }));
        }
        l_handle.shutdown(l_task).await;
    }

    fn test_hash_preview_edge_factory(
        counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>>,
    ) -> PhotoEdgeFactory {
        Box::new(move |counters| {
            *counter_slot.lock().unwrap() = Some(Arc::clone(&counters));
            Arc::new(SystemPhotoEdge::with_encoder(
                counters,
                Arc::new(|src, dst, _max_edge, _max_bytes| {
                    let raw = std::fs::read(src).map_err(|e| e.to_string())?;
                    let hash = solstone_folder_sync::files::sha256_hex(&raw);
                    let mut out = vec![
                        0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x10, 0x00, 0x10, 0x01,
                        0x01, 0x11, 0x00, 0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f,
                        0x00,
                    ];
                    out.extend_from_slice(hash.as_bytes());
                    out.extend_from_slice(&[0xff, 0xd9]);
                    std::fs::write(dst, out).map_err(|e| e.to_string())
                }),
            ))
        })
    }

    fn set_exact_mtime_ms(path: &Path, epoch_ms: i64) {
        let t = std::time::UNIX_EPOCH + Duration::from_millis(epoch_ms as u64);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }

    #[tokio::test]
    async fn production_worker_same_length_pixel_edit_rejects_old_lease_and_delivers_fresh_lease() {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, PhotoDeliveryMode, RenditionKind, WantedNonCopyStatus,
        };
        use solstone_folder_sync::photo_sync::build_revision;

        for mode in [PhotoDeliveryMode::Preview512, PhotoDeliveryMode::Original] {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            let folder = home.join("Photos");
            std::fs::create_dir_all(&folder).unwrap();

            let bytes_a =
                build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 16 * 1024, 0x33, Some(4));
            let bytes_b =
                build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 16 * 1024, 0x77, Some(4));
            assert_eq!(bytes_a.len(), bytes_b.len());
            let sha_b = solstone_folder_sync::files::sha256_hex(&bytes_b);
            let now_ms = solstone_vault::Clock::now_ms(&SystemClock);
            let t1_ms = now_ms - 600_000;
            let t2_ms = now_ms - 300_000;
            let rev_a = build_revision(bytes_a.len() as u64, t1_ms, None);
            let rev_b = build_revision(bytes_b.len() as u64, t2_ms, None);

            let photo_path = folder.join("trip.jpg");
            std::fs::write(&photo_path, &bytes_a).unwrap();
            set_exact_mtime_ms(&photo_path, t1_ms);

            let (transport, mock) = MockPhotoJournal::new(true);
            let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
            let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
            let (_ready_tx, ready_rx) = watch::channel(true);
            let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
                Arc::new(transport),
                home.join("state"),
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&counter_slot))),
                cond_rx,
                ready_rx,
                fast_worker_timeouts(),
            );

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                    if doc.journal_lists_folder_photos == Some(true) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();

            let begin = serde_json::to_string(&FolderActionRequest::BeginSetup {
                path: folder.display().to_string(),
                overlap: None,
            })
            .unwrap();
            let doc: FoldersDocument = serde_json::from_str(&handle.action(&begin).await).unwrap();
            let folder_id = doc.folders[0].id.clone();
            if mode == PhotoDeliveryMode::Original {
                let set_orig = serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                    id: folder_id.clone(),
                    enabled: true,
                })
                .unwrap();
                let _ = handle.action(&set_orig).await;
            }
            let confirm = serde_json::to_string(&FolderActionRequest::Confirm {
                id: folder_id.clone(),
                span: Span::All,
            })
            .unwrap();
            let _ = handle.action(&confirm).await;

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = mock.lock().unwrap();
                        !st.scan_finishes.is_empty() && !st.configures.is_empty()
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();

            let cand_a = {
                let st = mock.lock().unwrap();
                st.scan_batches[0].candidates[0].clone()
            };
            assert_eq!(cand_a.revision.as_deref(), Some(rev_a.as_str()));
            assert!(cand_a.width.is_some() && cand_a.height.is_some() && cand_a.rating.is_some());

            let counters = counter_slot.lock().unwrap().clone().unwrap();
            assert_eq!(counters.snapshot().full_reads, 0);
            assert_eq!(counters.snapshot().original_hashes, 0);

            // Lease A and hold its upload so lease A stays kept in pending_wanted.
            let lease_a = CollectionWantedItem {
                candidate_id: cand_a.candidate_id.clone(),
                submitter_local_id: Some(cand_a.candidate_id.clone()),
                relative_path: Some("trip.jpg".to_owned()),
                wanted_revision: "wrev-lease-a".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: mode,
                max_edge: (mode == PhotoDeliveryMode::Preview512).then_some(512),
                max_bytes: if mode == PhotoDeliveryMode::Preview512 {
                    2 * 1024 * 1024
                } else {
                    64 * 1024 * 1024
                },
                captured_at: Some("2026-07-15T09:14:22Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            };
            {
                let mut st = mock.lock().unwrap();
                st.hold_upload_wanted_revisions
                    .insert("wrev-lease-a".to_owned());
                st.wanted_queue.push(lease_a.clone());
            }

            // Wait until lease A has been fetched and held once.
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !mock.lock().unwrap().held_upload_attempts.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();

            // Pause folder cleanly so no pre-edit full read can race our edit snapshot.
            let pause = serde_json::to_string(&FolderActionRequest::Pause {
                id: folder_id.clone(),
            })
            .unwrap();
            let _ = handle.action(&pause).await;
            let full_before_edit = counters.snapshot().full_reads;
            let headers_before_edit = counters.snapshot().header_reads;

            // Perform equal-length pixel edit with changed mtime and unchanged extracted metadata,
            // and stop holding wrev-lease-a so any unguarded retry would erroneously upload B under A!
            std::fs::write(&photo_path, &bytes_b).unwrap();
            set_exact_mtime_ms(&photo_path, t2_ms);
            {
                let mut st = mock.lock().unwrap();
                st.hold_upload_wanted_revisions.clear();
            }
            let resume = serde_json::to_string(&FolderActionRequest::Resume {
                id: folder_id.clone(),
            })
            .unwrap();
            let _ = handle.action(&resume).await;

            // Wait until scan/changes acknowledges rev_b AND non-copy(RevisionChanged) rejects wrev-lease-a.
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = mock.lock().unwrap();
                        let has_b = st.scan_changes.iter().any(|c| {
                            c.added_or_updated
                                .iter()
                                .any(|cand| cand.revision.as_deref() == Some(rev_b.as_str()))
                        });
                        let rejected_a = st.non_copies.iter().any(|nc| {
                            nc.wanted_revision == "wrev-lease-a"
                                && nc.status == WantedNonCopyStatus::RevisionChanged
                        });
                        has_b && rejected_a
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap_or_else(|_| {
                panic!("mode={mode:?}: must report rev_b via scan/changes and reject stale lease A")
            });

            // Assert ZERO new full reads during edit re-probe & old-lease rejection,
            // exactly +1 header read for the edit, and zero redundant scan/changes on idle ticks.
            let snap_after_reject = counters.snapshot();
            assert_eq!(
                snap_after_reject.full_reads, full_before_edit,
                "mode={mode:?}: edit re-probe and old-lease rejection must perform ZERO new full reads"
            );
            assert_eq!(
                snap_after_reject.header_reads,
                headers_before_edit + 1,
                "mode={mode:?}: equal-length edit must incur exactly one header re-probe"
            );
            let changes_count_after_reject = mock.lock().unwrap().scan_changes.len();
            tokio::time::sleep(Duration::from_millis(120)).await;
            assert_eq!(
                mock.lock().unwrap().scan_changes.len(),
                changes_count_after_reject,
                "mode={mode:?}: rejecting stale lease A must not emit redundant scan/changes"
            );
            assert_eq!(
                counters.snapshot().header_reads,
                snap_after_reject.header_reads,
                "mode={mode:?}: header_reads must stay flat once edit is acknowledged"
            );

            {
                let st = mock.lock().unwrap();
                assert!(
                    st.photo_uploads.is_empty(),
                    "mode={mode:?}: stale lease A must produce ZERO pixel uploads, got {:?}",
                    st.photo_uploads
                        .iter()
                        .map(|(_, _, m)| &m.wanted_revision)
                        .collect::<Vec<_>>()
                );
                let cand_b = st
                    .scan_changes
                    .iter()
                    .flat_map(|c| c.added_or_updated.iter())
                    .find(|c| c.revision.as_deref() == Some(rev_b.as_str()))
                    .unwrap();
                assert_eq!(cand_b.capture_time, cand_a.capture_time);
                assert_eq!(cand_b.width, cand_a.width);
                assert_eq!(cand_b.height, cand_a.height);
                assert_eq!(cand_b.rating, cand_a.rating);
            }

            // Issue fresh lease B and prove it delivers B's pixels exactly once.
            {
                let mut lease_b = lease_a.clone();
                lease_b.wanted_revision = "wrev-lease-b".to_owned();
                lease_b.selection_revision = "srev-2".to_owned();
                mock.lock().unwrap().wanted_queue.push(lease_b);
            }
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !mock.lock().unwrap().photo_uploads.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();

            // Let two more ticks pass to confirm zero duplicate uploads and flat header_reads.
            let headers_after_b = counters.snapshot().header_reads;
            tokio::time::sleep(Duration::from_millis(140)).await;
            assert_eq!(
                counters.snapshot().header_reads,
                headers_after_b,
                "steady state must not re-probe headers after equal-length edit is synced"
            );

            {
                let st = mock.lock().unwrap();
                assert_eq!(st.photo_uploads.len(), 1);
                let (fname, bytes, meta) = &st.photo_uploads[0];
                assert_eq!(meta.wanted_revision, "wrev-lease-b");
                assert_eq!(meta.sender_original_sha256.as_deref(), Some(sha_b.as_str()));
                match mode {
                    PhotoDeliveryMode::Original => {
                        assert_eq!(fname, "photo_original.jpg");
                        assert_eq!(bytes, &bytes_b);
                        assert_eq!(meta.rendition_kind, RenditionKind::Edited);
                    }
                    PhotoDeliveryMode::Preview512 => {
                        assert_eq!(fname, "library_photo.jpg");
                        assert!(
                            bytes.windows(sha_b.len()).any(|w| w == sha_b.as_bytes()),
                            "preview bytes must come from edited file B"
                        );
                        assert_eq!(meta.rendition_kind, RenditionKind::Preview);
                    }
                }
            }

            handle.shutdown(task).await;
        }
    }

    #[tokio::test]
    async fn production_worker_kept_lease_a_rejects_after_newer_metadata_b_acked() {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, PhotoDeliveryMode, WantedNonCopyStatus,
        };
        use solstone_folder_sync::photo_sync::build_revision;

        // Uses a different-length edit so unmodified code reaches scan/changes ACK for B
        // before retrying kept lease A (isolating lease-binding from scan reconciliation).
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let folder = home.join("Photos");
        std::fs::create_dir_all(&folder).unwrap();

        let bytes_a =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 8 * 1024, 0x33, Some(4));
        let bytes_b =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 12 * 1024, 0x77, Some(4));
        let sha_b = solstone_folder_sync::files::sha256_hex(&bytes_b);
        let now_ms = solstone_vault::Clock::now_ms(&SystemClock);
        let t1_ms = now_ms - 600_000;
        let t2_ms = now_ms - 300_000;
        let rev_b = build_revision(bytes_b.len() as u64, t2_ms, None);

        let photo_path = folder.join("trip.jpg");
        std::fs::write(&photo_path, &bytes_a).unwrap();
        set_exact_mtime_ms(&photo_path, t1_ms);

        let (transport, mock) = MockPhotoJournal::new(true);
        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            home.join("state"),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_hash_preview_edge_factory(Arc::clone(&counter_slot))),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let begin = serde_json::to_string(&FolderActionRequest::BeginSetup {
            path: folder.display().to_string(),
            overlap: None,
        })
        .unwrap();
        let doc: FoldersDocument = serde_json::from_str(&handle.action(&begin).await).unwrap();
        let folder_id = doc.folders[0].id.clone();
        let confirm = serde_json::to_string(&FolderActionRequest::Confirm {
            id: folder_id.clone(),
            span: Span::All,
        })
        .unwrap();
        let _ = handle.action(&confirm).await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    !st.scan_finishes.is_empty() && !st.configures.is_empty()
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let cid = mock.lock().unwrap().scan_batches[0].candidates[0]
            .candidate_id
            .clone();
        let lease_a = CollectionWantedItem {
            candidate_id: cid.clone(),
            submitter_local_id: Some(cid.clone()),
            relative_path: Some("trip.jpg".to_owned()),
            wanted_revision: "wrev-kept-a".to_owned(),
            selection_revision: "srev-1".to_owned(),
            delivery_mode: PhotoDeliveryMode::Preview512,
            max_edge: Some(512),
            max_bytes: 2 * 1024 * 1024,
            captured_at: Some("2026-07-15T09:14:22Z".to_owned()),
            cloud_id: None,
            reason_kind: "keep".to_owned(),
            can_report_gone: true,
            lease_expires_at: None,
        };
        {
            let mut st = mock.lock().unwrap();
            st.hold_upload_wanted_revisions
                .insert("wrev-kept-a".to_owned());
            st.wanted_queue.push(lease_a.clone());
        }
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock.lock().unwrap().held_upload_attempts.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        // Pause cleanly before replacing with B so full_reads snapshot has zero pre-edit race.
        let pause = serde_json::to_string(&FolderActionRequest::Pause {
            id: folder_id.clone(),
        })
        .unwrap();
        let _ = handle.action(&pause).await;
        let counters = counter_slot.lock().unwrap().clone().unwrap();
        let full_before_edit = counters.snapshot().full_reads;

        // Replace with B, clear Hold, and also re-queue wrev-kept-a to verify re-polling the same
        // lease token after scan/changes(B) preserves A's old binding rather than re-binding A to B.
        std::fs::write(&photo_path, &bytes_b).unwrap();
        set_exact_mtime_ms(&photo_path, t2_ms);
        {
            let mut st = mock.lock().unwrap();
            st.hold_upload_wanted_revisions.clear();
            st.wanted_queue.push(lease_a.clone());
        }
        let resume = serde_json::to_string(&FolderActionRequest::Resume {
            id: folder_id.clone(),
        })
        .unwrap();
        let _ = handle.action(&resume).await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    let b_acked = st.scan_changes.iter().any(|c| {
                        c.added_or_updated
                            .iter()
                            .any(|cand| cand.revision.as_deref() == Some(rev_b.as_str()))
                    });
                    let a_rejected = st.non_copies.iter().any(|nc| {
                        nc.wanted_revision == "wrev-kept-a"
                            && nc.status == WantedNonCopyStatus::RevisionChanged
                    });
                    let wrong_upload = !st.photo_uploads.is_empty();
                    wrong_upload || (b_acked && a_rejected)
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        assert_eq!(
            counters.snapshot().full_reads,
            full_before_edit,
            "retrying kept lease A after B acked must incur ZERO new full reads"
        );
        let changes_count_after_reject = mock.lock().unwrap().scan_changes.len();
        tokio::time::sleep(Duration::from_millis(120)).await;
        assert_eq!(
            mock.lock().unwrap().scan_changes.len(),
            changes_count_after_reject,
            "rejecting kept lease A after B acked must not cause redundant scan/changes"
        );

        {
            let st = mock.lock().unwrap();
            assert!(
                st.photo_uploads.is_empty(),
                "retrying kept lease A after B acked must produce ZERO pixel uploads, got {:?}",
                st.photo_uploads
                    .iter()
                    .map(|(_, _, m)| &m.wanted_revision)
                    .collect::<Vec<_>>()
            );
            assert!(st.non_copies.iter().any(|nc| {
                nc.wanted_revision == "wrev-kept-a"
                    && nc.status == WantedNonCopyStatus::RevisionChanged
                    && nc.current_revision.as_deref() == Some(rev_b.as_str())
            }));
        }

        // Now queue fresh lease B -> delivers B once.
        let mut lease_b = lease_a;
        lease_b.wanted_revision = "wrev-fresh-b".to_owned();
        lease_b.selection_revision = "srev-2".to_owned();
        mock.lock().unwrap().wanted_queue.push(lease_b);
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock.lock().unwrap().photo_uploads.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_millis(120)).await;
        {
            let st = mock.lock().unwrap();
            assert_eq!(st.photo_uploads.len(), 1);
            assert_eq!(st.photo_uploads[0].2.wanted_revision, "wrev-fresh-b");
            assert_eq!(
                st.photo_uploads[0].2.sender_original_sha256.as_deref(),
                Some(sha_b.as_str())
            );
        }

        handle.shutdown(task).await;
    }

    #[tokio::test]
    async fn production_worker_recovers_saved_pending_lease_with_absent_synced_revision_across_restart()
     {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, PhotoDeliveryMode, RenditionKind, WantedNonCopyStatus,
        };
        use solstone_folder_sync::photo_sync::build_revision;

        for leave_stale_bound_revision in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            let state_dir = home.join("state");
            let folder = home.join("Photos");
            std::fs::create_dir_all(&folder).unwrap();

            let bytes =
                build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 8 * 1024, 0x55, Some(4));
            let sha = solstone_folder_sync::files::sha256_hex(&bytes);
            let now_ms = solstone_vault::Clock::now_ms(&SystemClock);
            let t1_ms = now_ms - 600_000;
            let expected_rev = build_revision(bytes.len() as u64, t1_ms, None);
            let photo_path = folder.join("trip.jpg");
            std::fs::write(&photo_path, &bytes).unwrap();
            set_exact_mtime_ms(&photo_path, t1_ms);

            // Run 1: confirm folder, scan, hold a lease so it persists to disk, then shut down.
            let (transport1, mock1) = MockPhotoJournal::new(true);
            let counter_slot1: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> =
                Arc::new(Mutex::new(None));
            let (_c1, crx1) = watch::channel(HostReadConditions::default());
            let (_r1, rrx1) = watch::channel(true);
            let (handle1, task1, _w1, _s1) = start_inner_with_photo_edge(
                Arc::new(transport1),
                state_dir.clone(),
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&counter_slot1))),
                crx1,
                rrx1,
                fast_worker_timeouts(),
            );
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let doc: FoldersDocument = serde_json::from_str(&handle1.state_json()).unwrap();
                    if doc.journal_lists_folder_photos == Some(true) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            let begin = serde_json::to_string(&FolderActionRequest::BeginSetup {
                path: folder.display().to_string(),
                overlap: None,
            })
            .unwrap();
            let doc: FoldersDocument = serde_json::from_str(&handle1.action(&begin).await).unwrap();
            let folder_id = doc.folders[0].id.clone();
            let set_orig = serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                id: folder_id.clone(),
                enabled: true,
            })
            .unwrap();
            let _ = handle1.action(&set_orig).await;
            let confirm = serde_json::to_string(&FolderActionRequest::Confirm {
                id: folder_id.clone(),
                span: Span::All,
            })
            .unwrap();
            let _ = handle1.action(&confirm).await;

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = mock1.lock().unwrap();
                        !st.scan_finishes.is_empty() && !st.configures.is_empty()
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();

            let cid = mock1.lock().unwrap().scan_batches[0].candidates[0]
                .candidate_id
                .clone();
            let saved_lease = CollectionWantedItem {
                candidate_id: cid.clone(),
                submitter_local_id: Some(cid.clone()),
                relative_path: Some("trip.jpg".to_owned()),
                wanted_revision: "wrev-saved-pre-restart".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Original,
                max_edge: None,
                max_bytes: 64 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:14:22Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            };
            {
                let mut st = mock1.lock().unwrap();
                st.hold_upload_wanted_revisions
                    .insert("wrev-saved-pre-restart".to_owned());
                st.wanted_queue.push(saved_lease.clone());
            }
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !mock1.lock().unwrap().held_upload_attempts.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            handle1.shutdown(task1).await;

            // Mutate persisted JSON on disk to remove synced_revision (either also removing
            // bound_revision for legacy flat JSON or leaving a stale bound_revision to verify
            // load-time sanitization).
            let photo_json_path = state_dir.join("photos").join(format!("{folder_id}.json"));
            let mut raw_state: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&photo_json_path).unwrap()).unwrap();
            raw_state["items"][&cid]
                .as_object_mut()
                .unwrap()
                .remove("synced_revision");
            if !leave_stale_bound_revision
                && let Some(pw) = raw_state["pending_wanted"][&cid].as_object_mut()
            {
                pw.remove("bound_revision");
            }
            std::fs::write(
                &photo_json_path,
                serde_json::to_vec_pretty(&raw_state).unwrap(),
            )
            .unwrap();

            // Run 2: restart worker against fresh mock. Withhold fresh lease until after
            // scan/changes re-acknowledgement AND non-copy(RevisionChanged) for saved lease.
            let (transport2, mock2) = MockPhotoJournal::new(true);
            let counter_slot2: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> =
                Arc::new(Mutex::new(None));
            let (_c2, crx2) = watch::channel(HostReadConditions::default());
            let (_r2, rrx2) = watch::channel(true);
            let (handle2, task2, _w2, _s2) = start_inner_with_photo_edge(
                Arc::new(transport2),
                state_dir.clone(),
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&counter_slot2))),
                crx2,
                rrx2,
                fast_worker_timeouts(),
            );

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = mock2.lock().unwrap();
                        let re_acked = !st.scan_changes.is_empty();
                        let rejected_saved = st.non_copies.iter().any(|nc| {
                            nc.wanted_revision == "wrev-saved-pre-restart"
                                && nc.status == WantedNonCopyStatus::RevisionChanged
                        });
                        let wrong_upload = !st.photo_uploads.is_empty();
                        wrong_upload || (re_acked && rejected_saved)
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();

            let counters2 = counter_slot2.lock().unwrap().clone().unwrap();
            {
                let st = mock2.lock().unwrap();
                assert!(
                    st.photo_uploads.is_empty(),
                    "leave_stale_bound_revision={leave_stale_bound_revision}: saved pre-restart lease with absent synced_revision must produce ZERO pixel uploads, got {:?}",
                    st.photo_uploads
                        .iter()
                        .map(|(_, _, m)| &m.wanted_revision)
                        .collect::<Vec<_>>()
                );
                assert!(!st.scan_changes.is_empty());
                assert!(st.non_copies.iter().any(|nc| {
                    nc.wanted_revision == "wrev-saved-pre-restart"
                        && nc.status == WantedNonCopyStatus::RevisionChanged
                }));
            }
            assert_eq!(counters2.snapshot().full_reads, 0);

            // Shut down Run 2 and inspect persisted JSON: stale lease removed, synced_revision
            // restored, and ZERO device_cid persisted on disk!
            handle2.shutdown(task2).await;
            let persisted_after_recovery = std::fs::read_to_string(&photo_json_path).unwrap();
            assert!(!persisted_after_recovery.contains("device_cid"));
            assert!(!persisted_after_recovery.contains("dev-cid-linux-test"));
            let repaired_val: serde_json::Value =
                serde_json::from_str(&persisted_after_recovery).unwrap();
            assert!(
                repaired_val["pending_wanted"]
                    .as_object()
                    .is_none_or(|m| m.is_empty()),
                "stale saved lease must be removed from persisted pending_wanted"
            );
            assert_eq!(
                repaired_val["items"][&cid]["synced_revision"].as_str(),
                Some(expected_rev.as_str()),
                "re-acknowledged synced_revision must be persisted across restart"
            );

            // Run 3: restart again to confirm repaired state persists cleanly across restart,
            // then deliver fresh lease once with RenditionKind::Original.
            let (transport3, mock3) = MockPhotoJournal::new(true);
            let counter_slot3: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> =
                Arc::new(Mutex::new(None));
            let (_c3, crx3) = watch::channel(HostReadConditions::default());
            let (_r3, rrx3) = watch::channel(true);
            let (handle3, task3, _w3, _s3) = start_inner_with_photo_edge(
                Arc::new(transport3),
                state_dir.clone(),
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&counter_slot3))),
                crx3,
                rrx3,
                fast_worker_timeouts(),
            );
            tokio::time::sleep(Duration::from_millis(120)).await;
            {
                let st = mock3.lock().unwrap();
                assert!(
                    st.non_copies.is_empty(),
                    "repaired state after restart must not resurrect stale pre-restart lease"
                );
                assert!(st.photo_uploads.is_empty());
            }

            let mut fresh_lease = saved_lease;
            fresh_lease.wanted_revision = "wrev-fresh-after-reack".to_owned();
            fresh_lease.selection_revision = "srev-2".to_owned();
            mock3.lock().unwrap().wanted_queue.push(fresh_lease);

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !mock3.lock().unwrap().photo_uploads.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;

            {
                let st = mock3.lock().unwrap();
                assert_eq!(st.photo_uploads.len(), 1);
                let (fname, uploaded_bytes, meta) = &st.photo_uploads[0];
                assert_eq!(fname, "photo_original.jpg");
                assert_eq!(uploaded_bytes, &bytes);
                assert_eq!(meta.wanted_revision, "wrev-fresh-after-reack");
                assert_eq!(meta.sender_original_sha256.as_deref(), Some(sha.as_str()));
                assert_eq!(meta.rendition_kind, RenditionKind::Original);
            }
            handle3.shutdown(task3).await;
        }
    }

    #[tokio::test]
    async fn production_worker_persists_bound_lease_across_restart_for_unchanged_retry_and_stopped_edit_and_preserves_rename()
     {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, PhotoDeliveryMode, RenditionKind, WantedNonCopyStatus,
        };
        use solstone_folder_sync::photo_sync::build_revision;

        let bytes_a =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 12 * 1024, 0x33, Some(4));
        let bytes_b =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 12 * 1024, 0x77, Some(4));
        assert_eq!(bytes_a.len(), bytes_b.len());
        let sha_a = solstone_folder_sync::files::sha256_hex(&bytes_a);
        let sha_b = solstone_folder_sync::files::sha256_hex(&bytes_b);
        let now_ms = solstone_vault::Clock::now_ms(&SystemClock);
        let t1_ms = now_ms - 600_000;
        let t2_ms = now_ms - 300_000;
        let rev_a = build_revision(bytes_a.len() as u64, t1_ms, None);
        let rev_b = build_revision(bytes_b.len() as u64, t2_ms, None);

        // (a) Unchanged retry across restart delivers once with RenditionKind::Original and zero device_cid on disk.
        {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            let state_dir = home.join("state");
            let folder = home.join("Photos");
            std::fs::create_dir_all(&folder).unwrap();
            let photo_path = folder.join("trip.jpg");
            std::fs::write(&photo_path, &bytes_a).unwrap();
            set_exact_mtime_ms(&photo_path, t1_ms);

            let (t1, m1) = MockPhotoJournal::new(true);
            let cs1: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
            let (_c1, crx1) = watch::channel(HostReadConditions::default());
            let (_r1, rrx1) = watch::channel(true);
            let (h1, task1, _w1, _s1) = start_inner_with_photo_edge(
                Arc::new(t1),
                state_dir.clone(),
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&cs1))),
                crx1,
                rrx1,
                fast_worker_timeouts(),
            );
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let doc: FoldersDocument = serde_json::from_str(&h1.state_json()).unwrap();
                    if doc.journal_lists_folder_photos == Some(true) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            let doc: FoldersDocument = serde_json::from_str(
                &h1.action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
            )
            .unwrap();
            let folder_id = doc.folders[0].id.clone();
            let _ = h1
                .action(
                    &serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                        id: folder_id.clone(),
                        enabled: true,
                    })
                    .unwrap(),
                )
                .await;
            let _ = h1
                .action(
                    &serde_json::to_string(&FolderActionRequest::Confirm {
                        id: folder_id.clone(),
                        span: Span::All,
                    })
                    .unwrap(),
                )
                .await;
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = m1.lock().unwrap();
                        !st.scan_finishes.is_empty() && !st.configures.is_empty()
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            let cid = m1.lock().unwrap().scan_batches[0].candidates[0]
                .candidate_id
                .clone();
            let lease_a = CollectionWantedItem {
                candidate_id: cid.clone(),
                submitter_local_id: Some(cid.clone()),
                relative_path: Some("trip.jpg".to_owned()),
                wanted_revision: "wrev-unchanged-a".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Original,
                max_edge: None,
                max_bytes: 64 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:14:22Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            };
            {
                let mut st = m1.lock().unwrap();
                st.hold_upload_wanted_revisions
                    .insert("wrev-unchanged-a".to_owned());
                st.wanted_queue.push(lease_a);
            }
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !m1.lock().unwrap().held_upload_attempts.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            h1.shutdown(task1).await;

            // Verify persisted JSON carries bound_revision and zero device_cid.
            let photo_json_path = state_dir.join("photos").join(format!("{folder_id}.json"));
            let persisted = std::fs::read_to_string(&photo_json_path).unwrap();
            assert!(!persisted.contains("device_cid"));
            assert!(!persisted.contains("dev-cid-linux-test"));
            let val: serde_json::Value = serde_json::from_str(&persisted).unwrap();
            assert_eq!(
                val["pending_wanted"][&cid]["bound_revision"].as_str(),
                Some(rev_a.as_str())
            );

            // Restart worker without hold -> bound unchanged lease A delivers once!
            let (t2, m2) = MockPhotoJournal::new(true);
            let cs2: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
            let (_c2, crx2) = watch::channel(HostReadConditions::default());
            let (_r2, rrx2) = watch::channel(true);
            let (h2, task2, _w2, _s2) = start_inner_with_photo_edge(
                Arc::new(t2),
                state_dir,
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&cs2))),
                crx2,
                rrx2,
                fast_worker_timeouts(),
            );
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !m2.lock().unwrap().photo_uploads.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
            {
                let st = m2.lock().unwrap();
                assert_eq!(st.photo_uploads.len(), 1);
                assert_eq!(st.photo_uploads[0].2.wanted_revision, "wrev-unchanged-a");
                assert_eq!(
                    st.photo_uploads[0].2.sender_original_sha256.as_deref(),
                    Some(sha_a.as_str())
                );
                assert_eq!(
                    st.photo_uploads[0].2.rendition_kind,
                    RenditionKind::Original
                );
                assert!(st.non_copies.is_empty());
            }
            h2.shutdown(task2).await;
        }

        // (b) Same-length edit while worker is stopped -> rejects lease A with 0 full reads,
        // persists removal + rev_b across a second restart, then delivers fresh lease B once.
        {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            let state_dir = home.join("state");
            let folder = home.join("Photos");
            std::fs::create_dir_all(&folder).unwrap();
            let photo_path = folder.join("trip.jpg");
            std::fs::write(&photo_path, &bytes_a).unwrap();
            set_exact_mtime_ms(&photo_path, t1_ms);

            let (t1, m1) = MockPhotoJournal::new(true);
            let cs1: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
            let (_c1, crx1) = watch::channel(HostReadConditions::default());
            let (_r1, rrx1) = watch::channel(true);
            let (h1, task1, _w1, _s1) = start_inner_with_photo_edge(
                Arc::new(t1),
                state_dir.clone(),
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&cs1))),
                crx1,
                rrx1,
                fast_worker_timeouts(),
            );
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let doc: FoldersDocument = serde_json::from_str(&h1.state_json()).unwrap();
                    if doc.journal_lists_folder_photos == Some(true) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            let doc: FoldersDocument = serde_json::from_str(
                &h1.action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
            )
            .unwrap();
            let folder_id = doc.folders[0].id.clone();
            let _ = h1
                .action(
                    &serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                        id: folder_id.clone(),
                        enabled: true,
                    })
                    .unwrap(),
                )
                .await;
            let _ = h1
                .action(
                    &serde_json::to_string(&FolderActionRequest::Confirm {
                        id: folder_id.clone(),
                        span: Span::All,
                    })
                    .unwrap(),
                )
                .await;
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = m1.lock().unwrap();
                        !st.scan_finishes.is_empty() && !st.configures.is_empty()
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            let cid = m1.lock().unwrap().scan_batches[0].candidates[0]
                .candidate_id
                .clone();
            let lease_a = CollectionWantedItem {
                candidate_id: cid.clone(),
                submitter_local_id: Some(cid.clone()),
                relative_path: Some("trip.jpg".to_owned()),
                wanted_revision: "wrev-stopped-a".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Original,
                max_edge: None,
                max_bytes: 64 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:14:22Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            };
            {
                let mut st = m1.lock().unwrap();
                st.hold_upload_wanted_revisions
                    .insert("wrev-stopped-a".to_owned());
                st.wanted_queue.push(lease_a.clone());
            }
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !m1.lock().unwrap().held_upload_attempts.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            h1.shutdown(task1).await;

            // Edit photo in-place with equal length and T2 while worker is stopped.
            std::fs::write(&photo_path, &bytes_b).unwrap();
            set_exact_mtime_ms(&photo_path, t2_ms);

            // Restart worker 2 without hold -> 0 uploads, 0 full reads, scan/changes(B) + non-copy(A).
            let (t2, m2) = MockPhotoJournal::new(true);
            let cs2: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
            let (_c2, crx2) = watch::channel(HostReadConditions::default());
            let (_r2, rrx2) = watch::channel(true);
            let (h2, task2, _w2, _s2) = start_inner_with_photo_edge(
                Arc::new(t2),
                state_dir.clone(),
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&cs2))),
                crx2,
                rrx2,
                fast_worker_timeouts(),
            );
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = m2.lock().unwrap();
                        let has_b = st.scan_changes.iter().any(|c| {
                            c.added_or_updated
                                .iter()
                                .any(|cand| cand.revision.as_deref() == Some(rev_b.as_str()))
                        });
                        let rejected_a = st.non_copies.iter().any(|nc| {
                            nc.wanted_revision == "wrev-stopped-a"
                                && nc.status == WantedNonCopyStatus::RevisionChanged
                        });
                        !st.photo_uploads.is_empty() || (has_b && rejected_a)
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            let c2 = cs2.lock().unwrap().clone().unwrap();
            assert_eq!(c2.snapshot().full_reads, 0);
            assert!(m2.lock().unwrap().photo_uploads.is_empty());
            h2.shutdown(task2).await;

            // Persisted state removed lease A and saved synced_revision == rev_b.
            let photo_json_path = state_dir.join("photos").join(format!("{folder_id}.json"));
            let val: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&photo_json_path).unwrap()).unwrap();
            assert!(
                val["pending_wanted"]
                    .as_object()
                    .is_none_or(|m| m.is_empty())
            );
            assert_eq!(
                val["items"][&cid]["synced_revision"].as_str(),
                Some(rev_b.as_str())
            );

            // Restart worker 3 -> queue fresh lease B -> delivers B once with RenditionKind::Edited.
            let (t3, m3) = MockPhotoJournal::new(true);
            let cs3: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
            let (_c3, crx3) = watch::channel(HostReadConditions::default());
            let (_r3, rrx3) = watch::channel(true);
            let (h3, task3, _w3, _s3) = start_inner_with_photo_edge(
                Arc::new(t3),
                state_dir,
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&cs3))),
                crx3,
                rrx3,
                fast_worker_timeouts(),
            );
            let mut lease_b = lease_a;
            lease_b.wanted_revision = "wrev-stopped-b".to_owned();
            lease_b.selection_revision = "srev-2".to_owned();
            m3.lock().unwrap().wanted_queue.push(lease_b);
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !m3.lock().unwrap().photo_uploads.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
            {
                let st = m3.lock().unwrap();
                assert_eq!(st.photo_uploads.len(), 1);
                assert_eq!(st.photo_uploads[0].2.wanted_revision, "wrev-stopped-b");
                assert_eq!(
                    st.photo_uploads[0].2.sender_original_sha256.as_deref(),
                    Some(sha_b.as_str())
                );
                assert_eq!(st.photo_uploads[0].2.rendition_kind, RenditionKind::Edited);
                assert!(st.non_copies.is_empty());
            }
            h3.shutdown(task3).await;
        }

        // (c) Unchanged rename preservation: 0 new header_reads, 0 new full_reads pre-delivery,
        // 0 RevisionChanged, and held bound lease delivers cleanly from renamed path.
        {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            let folder = home.join("Photos");
            std::fs::create_dir_all(&folder).unwrap();
            let orig_path = folder.join("orig.jpg");
            std::fs::write(&orig_path, &bytes_a).unwrap();
            set_exact_mtime_ms(&orig_path, t1_ms);

            let (t1, m1) = MockPhotoJournal::new(true);
            let cs1: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
            let (_c1, crx1) = watch::channel(HostReadConditions::default());
            let (_r1, rrx1) = watch::channel(true);
            let (h1, task1, _w1, _s1) = start_inner_with_photo_edge(
                Arc::new(t1),
                home.join("state"),
                home.to_owned(),
                home.join("intake"),
                Arc::new(SystemClock),
                Arc::new(OverlapContext::default),
                None,
                Some(test_hash_preview_edge_factory(Arc::clone(&cs1))),
                crx1,
                rrx1,
                fast_worker_timeouts(),
            );
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let doc: FoldersDocument = serde_json::from_str(&h1.state_json()).unwrap();
                    if doc.journal_lists_folder_photos == Some(true) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            let doc: FoldersDocument = serde_json::from_str(
                &h1.action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
            )
            .unwrap();
            let folder_id = doc.folders[0].id.clone();
            let _ = h1
                .action(
                    &serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                        id: folder_id.clone(),
                        enabled: true,
                    })
                    .unwrap(),
                )
                .await;
            let _ = h1
                .action(
                    &serde_json::to_string(&FolderActionRequest::Confirm {
                        id: folder_id.clone(),
                        span: Span::All,
                    })
                    .unwrap(),
                )
                .await;
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = m1.lock().unwrap();
                        !st.scan_finishes.is_empty() && !st.configures.is_empty()
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            let cid = m1.lock().unwrap().scan_batches[0].candidates[0]
                .candidate_id
                .clone();
            let counters = cs1.lock().unwrap().clone().unwrap();
            assert_eq!(counters.snapshot().header_reads, 1);
            assert_eq!(counters.snapshot().full_reads, 0);

            // Rename before selection -> 0 new header_reads and 0 full_reads!
            let renamed_pre = folder.join("renamed_pre.jpg");
            std::fs::rename(&orig_path, &renamed_pre).unwrap();
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if m1.lock().unwrap().scan_changes.iter().any(|c| {
                        c.added_or_updated
                            .iter()
                            .any(|cand| cand.relative_path == "renamed_pre.jpg")
                    }) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            assert_eq!(counters.snapshot().header_reads, 1);
            assert_eq!(counters.snapshot().full_reads, 0);

            // Hold bound lease, pause, rename again preserving (size, mtime, inode), clear hold, resume
            // -> delivers cleanly from new path with 0 extra header_reads and 0 RevisionChanged!
            let lease_r = CollectionWantedItem {
                candidate_id: cid.clone(),
                submitter_local_id: Some(cid),
                relative_path: Some("renamed_pre.jpg".to_owned()),
                wanted_revision: "wrev-rename-1".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Original,
                max_edge: None,
                max_bytes: 64 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:14:22Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            };
            {
                let mut st = m1.lock().unwrap();
                st.hold_upload_wanted_revisions
                    .insert("wrev-rename-1".to_owned());
                st.wanted_queue.push(lease_r);
            }
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !m1.lock().unwrap().held_upload_attempts.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            let _ = h1
                .action(
                    &serde_json::to_string(&FolderActionRequest::Pause {
                        id: folder_id.clone(),
                    })
                    .unwrap(),
                )
                .await;
            std::fs::rename(&renamed_pre, folder.join("renamed_leased.jpg")).unwrap();
            m1.lock().unwrap().hold_upload_wanted_revisions.clear();
            let _ = h1
                .action(
                    &serde_json::to_string(&FolderActionRequest::Resume { id: folder_id }).unwrap(),
                )
                .await;
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = m1.lock().unwrap();
                        let synced_rename = st.scan_changes.iter().any(|c| {
                            c.added_or_updated
                                .iter()
                                .any(|cand| cand.relative_path == "renamed_leased.jpg")
                        });
                        synced_rename && !st.photo_uploads.is_empty()
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            assert_eq!(
                counters.snapshot().header_reads,
                1,
                "unchanged rename must not re-probe headers"
            );
            {
                let st = m1.lock().unwrap();
                assert!(
                    st.non_copies.is_empty(),
                    "unchanged rename must not trigger RevisionChanged, got {:?}",
                    st.non_copies
                );
                assert_eq!(st.photo_uploads.len(), 1);
                assert_eq!(st.photo_uploads[0].2.wanted_revision, "wrev-rename-1");
                assert_eq!(
                    st.photo_uploads[0].2.sender_original_sha256.as_deref(),
                    Some(sha_a.as_str())
                );
                assert_eq!(
                    st.photo_uploads[0].2.rendition_kind,
                    RenditionKind::Original
                );
            }
            h1.shutdown(task1).await;
        }
    }

    #[tokio::test]
    async fn production_worker_scan_restart_on_wanted_and_non_copy_recovers_via_full_scan() {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, PhotoDeliveryMode, WantedNonCopyStatus,
        };

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let folder = home.join("Photos");
        std::fs::create_dir_all(&folder).unwrap();

        let bytes_a =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 8 * 1024, 0x33, Some(4));
        let bytes_b =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 8 * 1024, 0x77, Some(4));
        let now_ms = solstone_vault::Clock::now_ms(&SystemClock);
        let t1_ms = now_ms - 600_000;
        let t2_ms = now_ms - 300_000;
        let photo_path = folder.join("trip.jpg");
        std::fs::write(&photo_path, &bytes_a).unwrap();
        set_exact_mtime_ms(&photo_path, t1_ms);

        let (transport, mock) = MockPhotoJournal::new(true);
        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            home.join("state"),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_hash_preview_edge_factory(Arc::clone(&counter_slot))),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
        let doc: FoldersDocument = serde_json::from_str(
            &handle
                .action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
        )
        .unwrap();
        let folder_id = doc.folders[0].id.clone();
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: folder_id.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    !st.scan_finishes.is_empty() && !st.configures.is_empty()
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        // 1. Step 6 photo_wanted returning ScanRestart triggers full scan recovery.
        let finishes_before_wanted = mock.lock().unwrap().scan_finishes.len();
        mock.lock().unwrap().fail_next_wanted_with_restart = true;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    st.scan_finishes.len() > finishes_before_wanted
                        && !st.fail_next_wanted_with_restart
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("Step 6 photo_wanted ScanRestart must recover via full scan");

        // 2. Step 7 photo_non_copy returning ScanRestart triggers full scan recovery and then succeeds.
        let cid = mock.lock().unwrap().scan_batches[0].candidates[0]
            .candidate_id
            .clone();
        let lease_a = CollectionWantedItem {
            candidate_id: cid.clone(),
            submitter_local_id: Some(cid),
            relative_path: Some("trip.jpg".to_owned()),
            wanted_revision: "wrev-nc-restart".to_owned(),
            selection_revision: "srev-1".to_owned(),
            delivery_mode: PhotoDeliveryMode::Preview512,
            max_edge: Some(512),
            max_bytes: 2 * 1024 * 1024,
            captured_at: Some("2026-07-15T09:14:22Z".to_owned()),
            cloud_id: None,
            reason_kind: "keep".to_owned(),
            can_report_gone: true,
            lease_expires_at: None,
        };
        {
            let mut st = mock.lock().unwrap();
            st.hold_upload_wanted_revisions
                .insert("wrev-nc-restart".to_owned());
            st.wanted_queue.push(lease_a);
        }
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock.lock().unwrap().held_upload_attempts.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Pause {
                    id: folder_id.clone(),
                })
                .unwrap(),
            )
            .await;
        let finishes_before_nc = mock.lock().unwrap().scan_finishes.len();
        std::fs::write(&photo_path, &bytes_b).unwrap();
        set_exact_mtime_ms(&photo_path, t2_ms);
        {
            let mut st = mock.lock().unwrap();
            st.hold_upload_wanted_revisions.clear();
            st.fail_next_non_copy_with_restart = true;
        }
        let _ = handle
            .action(&serde_json::to_string(&FolderActionRequest::Resume { id: folder_id }).unwrap())
            .await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    let restarted = st.scan_finishes.len() > finishes_before_nc
                        && !st.fail_next_non_copy_with_restart;
                    let non_copy_sent = st.non_copies.iter().any(|nc| {
                        nc.wanted_revision == "wrev-nc-restart"
                            && nc.status == WantedNonCopyStatus::RevisionChanged
                    });
                    restarted && non_copy_sent
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect(
            "Step 7 photo_non_copy ScanRestart must recover via full scan and complete non-copy",
        );
        assert!(mock.lock().unwrap().photo_uploads.is_empty());

        handle.shutdown(task).await;
    }

    struct PhotoPrepGate {
        target_rel_path: String,
        entered_tx: Option<tokio::sync::oneshot::Sender<()>>,
        release_rx: std::sync::mpsc::Receiver<()>,
    }

    #[derive(Default)]
    struct BlockingPhotoEdgeState {
        full_reads_by_path: Mutex<HashMap<String, usize>>,
        gate: Mutex<Option<PhotoPrepGate>>,
    }

    impl BlockingPhotoEdgeState {
        fn full_reads_for(&self, rel_path: &str) -> usize {
            *self
                .full_reads_by_path
                .lock()
                .unwrap()
                .get(rel_path)
                .unwrap_or(&0)
        }

        fn arm_gate(
            &self,
            target_rel_path: &str,
        ) -> (
            tokio::sync::oneshot::Receiver<()>,
            std::sync::mpsc::Sender<()>,
        ) {
            let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
            let (release_tx, release_rx) = std::sync::mpsc::channel();
            *self.gate.lock().unwrap() = Some(PhotoPrepGate {
                target_rel_path: target_rel_path.to_owned(),
                entered_tx: Some(entered_tx),
                release_rx,
            });
            (entered_rx, release_tx)
        }

        fn record_full_read(&self, rel_path: &str) {
            *self
                .full_reads_by_path
                .lock()
                .unwrap()
                .entry(rel_path.to_owned())
                .or_insert(0) += 1;
        }

        fn wait_if_gated(&self, rel_path: &str) {
            let taken = {
                let mut guard = self.gate.lock().unwrap();
                if guard
                    .as_ref()
                    .is_some_and(|g| g.target_rel_path == rel_path)
                {
                    guard.take()
                } else {
                    None
                }
            };
            if let Some(mut gate) = taken {
                if let Some(tx) = gate.entered_tx.take() {
                    let _ = tx.send(());
                }
                let _ = gate.release_rx.recv_timeout(Duration::from_secs(10));
            }
        }
    }

    struct BlockingPhotoEdge {
        inner: SystemPhotoEdge,
        state: Arc<BlockingPhotoEdgeState>,
    }

    impl PhotoEdge for BlockingPhotoEdge {
        fn inspect_metadata(
            &self,
            root: &Path,
            rel_path: &str,
            sidecar_path: Option<&str>,
            sidecar_state: solstone_folder_sync::photo_contract::SidecarPairingState,
            allow_remote: bool,
        ) -> solstone_folder_sync::photo_sync::PhotoEdgeMetadataResult {
            self.inner
                .inspect_metadata(root, rel_path, sidecar_path, sidecar_state, allow_remote)
        }

        fn stat_photo(
            &self,
            root: &Path,
            rel_path: &str,
        ) -> solstone_folder_sync::photo_sync::PhotoFileStat {
            self.inner.stat_photo(root, rel_path)
        }

        fn hash_accessible_original(
            &self,
            root: &Path,
            rel_path: &str,
            max_bytes: u64,
            allow_remote: bool,
        ) -> Result<(String, u64), solstone_folder_sync::photo_sync::PhotoPrepareFailure> {
            self.state.record_full_read(rel_path);
            self.inner
                .hash_accessible_original(root, rel_path, max_bytes, allow_remote)
        }

        fn prepare_preview_512(
            &self,
            root: &Path,
            rel_path: &str,
            max_edge: u32,
            max_bytes: u64,
            allow_remote: bool,
        ) -> Result<Vec<u8>, solstone_folder_sync::photo_sync::PhotoPrepareFailure> {
            self.state.record_full_read(rel_path);
            let res =
                self.inner
                    .prepare_preview_512(root, rel_path, max_edge, max_bytes, allow_remote);
            self.state.wait_if_gated(rel_path);
            res
        }

        fn read_original_for_upload(
            &self,
            root: &Path,
            rel_path: &str,
            max_bytes: u64,
            allow_remote: bool,
        ) -> Result<
            solstone_folder_sync::photo_sync::PreparedPhotoBytes,
            solstone_folder_sync::photo_sync::PhotoPrepareFailure,
        > {
            self.state.record_full_read(rel_path);
            let res = self
                .inner
                .read_original_for_upload(root, rel_path, max_bytes, allow_remote);
            self.state.wait_if_gated(rel_path);
            res
        }
    }

    fn blocking_hash_preview_edge_factory(
        counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>>,
        edge_state: Arc<BlockingPhotoEdgeState>,
    ) -> PhotoEdgeFactory {
        Box::new(move |counters| {
            *counter_slot.lock().unwrap() = Some(Arc::clone(&counters));
            let inner = SystemPhotoEdge::with_encoder(
                counters,
                Arc::new(|src, dst, _max_edge, _max_bytes| {
                    let raw = std::fs::read(src).map_err(|e| e.to_string())?;
                    let hash = solstone_folder_sync::files::sha256_hex(&raw);
                    let mut out = vec![
                        0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x10, 0x00, 0x10, 0x01,
                        0x01, 0x11, 0x00, 0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f,
                        0x00,
                    ];
                    out.extend_from_slice(hash.as_bytes());
                    out.extend_from_slice(&[0xff, 0xd9]);
                    std::fs::write(dst, out).map_err(|e| e.to_string())
                }),
            );
            Arc::new(BlockingPhotoEdge {
                inner,
                state: edge_state,
            })
        })
    }

    async fn poll_action_pending<F>(fut: &mut F)
    where
        F: std::future::Future<Output = String> + Unpin,
    {
        let mut polled = false;
        let ready = std::future::poll_fn(|cx| {
            if polled {
                return std::task::Poll::Ready(false);
            }
            polled = true;
            match std::pin::Pin::new(&mut *fut).poll(cx) {
                std::task::Poll::Pending => std::task::Poll::Ready(false),
                std::task::Poll::Ready(_) => std::task::Poll::Ready(true),
            }
        })
        .await;
        assert!(
            !ready,
            "expected queued folder action to remain pending while worker is blocked"
        );
    }

    fn make_test_wanted_lease(
        candidate_id: &str,
        rel_path: &str,
        wanted_revision: &str,
        mode: solstone_folder_sync::photo_contract::PhotoDeliveryMode,
    ) -> CollectionWantedItem {
        CollectionWantedItem {
            candidate_id: candidate_id.to_owned(),
            submitter_local_id: Some(candidate_id.to_owned()),
            relative_path: Some(rel_path.to_owned()),
            wanted_revision: wanted_revision.to_owned(),
            selection_revision: "srev-1".to_owned(),
            delivery_mode: mode,
            max_edge: match mode {
                solstone_folder_sync::photo_contract::PhotoDeliveryMode::Preview512 => Some(512),
                solstone_folder_sync::photo_contract::PhotoDeliveryMode::Original => None,
            },
            max_bytes: match mode {
                solstone_folder_sync::photo_contract::PhotoDeliveryMode::Preview512 => {
                    2 * 1024 * 1024
                }
                solstone_folder_sync::photo_contract::PhotoDeliveryMode::Original => {
                    64 * 1024 * 1024
                }
            },
            captured_at: Some("2026-07-15T09:14:22Z".to_owned()),
            cloud_id: None,
            reason_kind: "keep".to_owned(),
            can_report_gone: true,
            lease_expires_at: None,
        }
    }

    #[tokio::test]
    async fn the_worker_saves_an_off_choice_later_even_for_its_only_folder() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let state_dir = home.join("state");
        let folder = home.join("Notes");
        std::fs::create_dir_all(&folder).unwrap();
        let (transport, _mock) = MockPhotoJournal::new(true);
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            state_dir.clone(),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            None,
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );
        let act = async |req: FolderActionRequest| -> FoldersDocument {
            let text = serde_json::to_string(&req).unwrap();
            serde_json::from_str(&handle.action(&text).await).unwrap()
        };
        let set_savable = |is_savable: bool| {
            let mode = if is_savable { 0o700 } else { 0o500 };
            std::fs::set_permissions(&state_dir, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        let saved_mode = || {
            let bytes = std::fs::read(state_dir.join("ledger.json")).unwrap();
            let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            list["folders"][0]["mode"].as_str().unwrap().to_owned()
        };
        let doc = act(FolderActionRequest::BeginSetup {
            path: folder.display().to_string(),
            overlap: None,
        })
        .await;
        let id = doc.folders[0].id.clone();
        let doc = act(FolderActionRequest::Confirm {
            id: id.clone(),
            span: Span::Today,
        })
        .await;
        assert!(!doc.choice_unsaved);
        let on = saved_mode();

        set_savable(false);
        let doc = act(FolderActionRequest::TurnOff { id: id.clone() }).await;
        assert!(doc.choice_unsaved);
        assert_eq!(saved_mode(), on);
        set_savable(true);
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if !doc.choice_unsaved {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the choice is saved at a later look");
        let off = saved_mode();
        assert_ne!(off, on);

        // Quitting tries once more.
        set_savable(false);
        assert!(act(FolderActionRequest::Remove { id }).await.choice_unsaved);
        set_savable(true);
        handle.shutdown(task).await;
        let bytes = std::fs::read(state_dir.join("ledger.json")).unwrap();
        let list: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(list["folders"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn an_off_still_waiting_at_quit_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let state_dir = home.join("state");
        let folder = home.join("Notes");
        std::fs::create_dir_all(&folder).unwrap();
        let open = || Engine::open(state_dir.clone(), home.to_owned(), Arc::new(SystemClock));
        let mut engine = open();
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();
        drop(engine);
        assert_eq!(open().folders()[0].mode, FolderMode::On);

        let (transport, _mock) = MockPhotoJournal::new(true);
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            state_dir.clone(),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            None,
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );
        // Both are waiting before the worker first runs.
        let (reply, _answer) = oneshot::channel();
        let req = FolderActionRequest::TurnOff { id };
        let commands = &handle.inner.as_ref().unwrap().commands;
        assert!(commands.try_send(Command::Action { req, reply }).is_ok());
        handle.shutdown(task).await;
        assert_eq!(open().folders()[0].mode, FolderMode::Off);
    }

    #[tokio::test]
    async fn an_off_chosen_during_a_send_that_outlasts_quitting_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let state_dir = home.join("state");
        let folder = home.join("Pictures");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.jpg"), b"a picture").unwrap();
        let open = || Engine::open(state_dir.clone(), home.to_owned(), Arc::new(SystemClock));
        let mut engine = open();
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::All).unwrap();
        drop(engine);
        let list = state_dir.join("ledger.json");
        let mut saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
        // Its five minutes are over.
        saved["folders"][0]["pending"][0]["window_end_ms"] = 1.into();
        std::fs::write(&list, saved.to_string()).unwrap();

        let (send, mut sends) = mpsc::unbounded_channel();
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(ReceiptTransport(send)),
            state_dir.clone(),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            None,
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );
        // The journal never answers this one.
        let _unanswered = tokio::time::timeout(Duration::from_secs(5), sends.recv())
            .await
            .unwrap()
            .unwrap();
        let (reply, _answer) = oneshot::channel();
        let req = FolderActionRequest::TurnOff { id };
        let commands = &handle.inner.as_ref().unwrap().commands;
        assert!(commands.try_send(Command::Action { req, reply }).is_ok());
        handle.shutdown(task).await;
        assert_eq!(open().folders()[0].mode, FolderMode::Off);
    }

    /// A look needs a while for each file saved more than half a minute ago.
    struct SlowClock(mpsc::UnboundedSender<()>);

    impl solstone_vault::Clock for SlowClock {
        fn now_ms(&self) -> i64 {
            SystemClock.now_ms()
        }

        fn offset_s_at(&self, ms: i64) -> i32 {
            if self.now_ms() - ms > 30_000 {
                let _ = self.0.send(());
                std::thread::sleep(Duration::from_millis(200));
            }
            SystemClock.offset_s_at(ms)
        }
    }

    async fn off_during_a_long_read(brings_in_older: bool) {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let state_dir = home.join("state");
        let folder = home.join("Notes");
        std::fs::create_dir_all(&folder).unwrap();
        let open = || Engine::open(state_dir.clone(), home.to_owned(), Arc::new(SystemClock));
        let mut engine = open();
        let id = engine.begin_setup(&folder, None).unwrap();
        engine.confirm_folder(&id, Span::Today).unwrap();
        drop(engine);
        // An upgraded list has no successful inventory yet. Its old dates
        // exercise the slow clock even when the files are new to this scan.
        let path = state_dir.join("ledger.json");
        let mut ledger: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        ledger["folders"][0]
            .as_object_mut()
            .unwrap()
            .remove("inventory");
        std::fs::write(path, serde_json::to_vec(&ledger).unwrap()).unwrap();
        let day = Duration::from_secs(86_400);
        let age = if brings_in_older {
            10 * day
        } else {
            Duration::from_secs(60)
        };
        let settled = std::time::SystemTime::now() - age;
        for n in 0..40 {
            let note = std::fs::File::create(folder.join(format!("{n}.md"))).unwrap();
            note.set_modified(settled).unwrap();
        }

        let (started, mut looks) = mpsc::unbounded_channel();
        let (transport, _mock) = MockPhotoJournal::new(true);
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            state_dir.clone(),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SlowClock(started)),
            Arc::new(OverlapContext::default),
            None,
            None,
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );
        let commands = &handle.inner.as_ref().unwrap().commands;
        if brings_in_older {
            let (reply, _answer) = oneshot::channel();
            let req = FolderActionRequest::Confirm {
                id: id.clone(),
                span: Span::All,
            };
            assert!(commands.try_send(Command::Action { req, reply }).is_ok());
        }
        // It's a few files in.
        for _ in 0..3 {
            tokio::time::timeout(Duration::from_secs(5), looks.recv())
                .await
                .unwrap()
                .unwrap();
        }
        let (reply, _answer) = oneshot::channel();
        let req = FolderActionRequest::TurnOff { id };
        assert!(commands.try_send(Command::Action { req, reply }).is_ok());
        handle.shutdown(task).await;
        assert_eq!(open().folders()[0].mode, FolderMode::Off);
    }

    #[tokio::test]
    async fn an_off_chosen_during_a_look_that_outlasts_quitting_is_saved() {
        off_during_a_long_read(false).await;
    }

    #[tokio::test]
    async fn an_off_chosen_while_older_files_are_read_is_saved_at_quit() {
        off_during_a_long_read(true).await;
    }

    struct TwoPhotoWorkerHarness {
        _dir: tempfile::TempDir,
        state_dir: PathBuf,
        folder: PathBuf,
        folder_id: String,
        handle: FoldersHandle,
        task: tokio::task::JoinHandle<()>,
        mock: Arc<Mutex<MockPhotoJournalState>>,
        counters: Arc<PhotoIoCounters>,
        edge_state: Arc<BlockingPhotoEdgeState>,
        item_1: (String, String),
        item_2: (String, String),
    }

    async fn setup_two_photo_worker(
        mode: solstone_folder_sync::photo_contract::PhotoDeliveryMode,
        bytes_1: &[u8],
        bytes_2: &[u8],
        mtime_ms: i64,
    ) -> TwoPhotoWorkerHarness {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let state_dir = home.join("state");
        let folder = home.join("Photos");
        std::fs::create_dir_all(&folder).unwrap();

        let p1 = folder.join("p1.jpg");
        let p2 = folder.join("p2.jpg");
        std::fs::write(&p1, bytes_1).unwrap();
        std::fs::write(&p2, bytes_2).unwrap();
        set_exact_mtime_ms(&p1, mtime_ms);
        set_exact_mtime_ms(&p2, mtime_ms);

        let (transport, mock) = MockPhotoJournal::new(true);
        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let edge_state = Arc::new(BlockingPhotoEdgeState::default());
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            state_dir.clone(),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(blocking_hash_preview_edge_factory(
                Arc::clone(&counter_slot),
                Arc::clone(&edge_state),
            )),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let doc: FoldersDocument = serde_json::from_str(
            &handle
                .action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
        )
        .unwrap();
        let folder_id = doc.folders[0].id.clone();
        if mode == solstone_folder_sync::photo_contract::PhotoDeliveryMode::Original {
            let _ = handle
                .action(
                    &serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                        id: folder_id.clone(),
                        enabled: true,
                    })
                    .unwrap(),
                )
                .await;
        }
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: folder_id.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    !st.scan_finishes.is_empty() && !st.configures.is_empty()
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let mut cands: Vec<(String, String)> = mock
            .lock()
            .unwrap()
            .scan_batches
            .iter()
            .flat_map(|b| {
                b.candidates
                    .iter()
                    .map(|c| (c.candidate_id.clone(), c.relative_path.clone()))
            })
            .collect();
        cands.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(cands.len(), 2, "expected 2 scanned photo candidates");
        let item_1 = cands[0].clone();
        let item_2 = cands[1].clone();
        let counters = counter_slot.lock().unwrap().clone().unwrap();

        TwoPhotoWorkerHarness {
            _dir: dir,
            state_dir,
            folder,
            folder_id,
            handle,
            task,
            mock,
            counters,
            edge_state,
            item_1,
            item_2,
        }
    }

    #[tokio::test]
    async fn production_worker_whole_app_pause_during_photo_preparation_stops_upload_and_resumes_once()
     {
        use solstone_folder_sync::photo_contract::PhotoDeliveryMode;

        for mode in [PhotoDeliveryMode::Preview512, PhotoDeliveryMode::Original] {
            let bytes_1 =
                build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 12 * 1024, 0x21, Some(4));
            let bytes_2 =
                build_exif_jpeg_with_fill(Some("2026:07:15 09:15:22"), 12 * 1024, 0x42, Some(4));
            let sha_by_path: HashMap<&str, String> = HashMap::from([
                ("p1.jpg", solstone_folder_sync::files::sha256_hex(&bytes_1)),
                ("p2.jpg", solstone_folder_sync::files::sha256_hex(&bytes_2)),
            ]);
            let bytes_by_path: HashMap<&str, &[u8]> = HashMap::from([
                ("p1.jpg", bytes_1.as_slice()),
                ("p2.jpg", bytes_2.as_slice()),
            ]);
            let t1_ms = solstone_vault::Clock::now_ms(&SystemClock) - 600_000;

            let TwoPhotoWorkerHarness {
                _dir,
                state_dir,
                folder_id,
                handle,
                task,
                mock,
                counters,
                edge_state,
                item_1: (cid_1, rel_1),
                item_2: (cid_2, rel_2),
                ..
            } = setup_two_photo_worker(mode, &bytes_1, &bytes_2, t1_ms).await;

            let (entered_rx, release_tx) = edge_state.arm_gate(&rel_1);
            {
                let mut st = mock.lock().unwrap();
                st.wanted_queue
                    .push(make_test_wanted_lease(&cid_1, &rel_1, "wrev-pause-1", mode));
                st.wanted_queue
                    .push(make_test_wanted_lease(&cid_2, &rel_2, "wrev-pause-2", mode));
            }

            tokio::time::timeout(Duration::from_secs(5), entered_rx)
                .await
                .expect("worker must enter photo preparation for first leased item")
                .unwrap();

            handle.set_computer_paused(true);
            release_tx.send(()).unwrap();

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                    if doc.computer_paused {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            // Let multiple fast-worker ticks elapse while paused.
            tokio::time::sleep(Duration::from_millis(200)).await;

            {
                let st = mock.lock().unwrap();
                assert!(
                    st.photo_uploads.is_empty(),
                    "mode={mode:?}: no transport upload may start after pause during prep, got {:?}",
                    st.photo_uploads
                        .iter()
                        .map(|u| u.2.wanted_revision.as_str())
                        .collect::<Vec<_>>()
                );
                assert!(st.non_copies.is_empty());
            }
            assert_eq!(
                edge_state.full_reads_for(&rel_2),
                0,
                "mode={mode:?}: subsequent item must receive 0 full reads while paused"
            );
            let snap_paused = counters.snapshot();
            match mode {
                PhotoDeliveryMode::Preview512 => {
                    assert_eq!(snap_paused.full_reads, 2);
                    assert_eq!(snap_paused.original_hashes, 1);
                    assert_eq!(snap_paused.preview_preparations, 1);
                }
                PhotoDeliveryMode::Original => {
                    assert_eq!(snap_paused.full_reads, 1);
                    assert_eq!(snap_paused.original_hashes, 1);
                }
            }

            let photo_json_path = state_dir.join("photos").join(format!("{folder_id}.json"));
            let val: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&photo_json_path).unwrap()).unwrap();
            assert_eq!(
                val["pending_wanted"][&cid_1]["wanted_revision"].as_str(),
                Some("wrev-pause-1")
            );
            assert_eq!(
                val["pending_wanted"][&cid_2]["wanted_revision"].as_str(),
                Some("wrev-pause-2")
            );

            handle.set_computer_paused(false);
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if mock.lock().unwrap().photo_uploads.len() >= 2 {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("retained leases must deliver after resume");
            tokio::time::sleep(Duration::from_millis(160)).await;

            {
                let st = mock.lock().unwrap();
                assert_eq!(
                    st.photo_uploads.len(),
                    2,
                    "mode={mode:?}: retained leases must each deliver exactly once"
                );
                let mut by_wrev: HashMap<String, (&[u8], Option<&str>)> = HashMap::new();
                for (_fname, bytes, meta) in &st.photo_uploads {
                    by_wrev.insert(
                        meta.wanted_revision.clone(),
                        (bytes.as_slice(), meta.sender_original_sha256.as_deref()),
                    );
                }
                assert_eq!(
                    by_wrev.get("wrev-pause-1").and_then(|v| v.1),
                    Some(sha_by_path[rel_1.as_str()].as_str())
                );
                assert_eq!(
                    by_wrev.get("wrev-pause-2").and_then(|v| v.1),
                    Some(sha_by_path[rel_2.as_str()].as_str())
                );
                if mode == PhotoDeliveryMode::Original {
                    assert_eq!(
                        by_wrev.get("wrev-pause-1").map(|v| v.0),
                        Some(bytes_by_path[rel_1.as_str()])
                    );
                    assert_eq!(
                        by_wrev.get("wrev-pause-2").map(|v| v.0),
                        Some(bytes_by_path[rel_2.as_str()])
                    );
                }
            }
            assert!(
                edge_state.full_reads_for(&rel_2) >= 1,
                "mode={mode:?}: second item should be read after resume"
            );
            let after_val: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&photo_json_path).unwrap()).unwrap();
            assert!(
                after_val["pending_wanted"]
                    .as_object()
                    .is_none_or(|m| m.is_empty()),
                "mode={mode:?}: pending_wanted must be empty after delivery"
            );

            handle.shutdown(task).await;
        }
    }

    #[tokio::test]
    async fn production_worker_photo_opt_out_during_preparation_stops_upload_and_clears_old_leases()
    {
        use solstone_folder_sync::photo_contract::PhotoDeliveryMode;

        for mode in [PhotoDeliveryMode::Preview512, PhotoDeliveryMode::Original] {
            let bytes_1 =
                build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 12 * 1024, 0x31, Some(4));
            let bytes_2 =
                build_exif_jpeg_with_fill(Some("2026:07:15 09:15:22"), 12 * 1024, 0x52, Some(4));
            let bytes_3 =
                build_exif_jpeg_with_fill(Some("2026:07:16 10:00:00"), 12 * 1024, 0x73, Some(4));
            let sha_1 = solstone_folder_sync::files::sha256_hex(&bytes_1);
            let sha_2 = solstone_folder_sync::files::sha256_hex(&bytes_2);
            let sha_3 = solstone_folder_sync::files::sha256_hex(&bytes_3);
            assert_ne!(sha_3, sha_1);
            assert_ne!(sha_3, sha_2);
            let t1_ms = solstone_vault::Clock::now_ms(&SystemClock) - 600_000;

            let TwoPhotoWorkerHarness {
                _dir,
                state_dir,
                folder,
                folder_id,
                handle,
                task,
                mock,
                edge_state,
                item_1: (cid_1, rel_1),
                item_2: (cid_2, rel_2),
                ..
            } = setup_two_photo_worker(mode, &bytes_1, &bytes_2, t1_ms).await;

            let (entered_rx, release_tx) = edge_state.arm_gate(&rel_1);
            {
                let mut st = mock.lock().unwrap();
                st.wanted_queue
                    .push(make_test_wanted_lease(&cid_1, &rel_1, "wrev-off-1", mode));
                st.wanted_queue
                    .push(make_test_wanted_lease(&cid_2, &rel_2, "wrev-off-2", mode));
            }

            tokio::time::timeout(Duration::from_secs(5), entered_rx)
                .await
                .expect("worker must enter photo preparation for first leased item")
                .unwrap();

            let off_payload = serde_json::to_string(&FolderActionRequest::SetPhotoPath {
                id: folder_id.clone(),
                enabled: false,
                include_history: false,
            })
            .unwrap();
            let mut off_fut = Box::pin(handle.action(&off_payload));
            poll_action_pending(&mut off_fut).await;

            release_tx.send(()).unwrap();
            let off_doc: FoldersDocument = serde_json::from_str(
                &tokio::time::timeout(Duration::from_secs(5), off_fut)
                    .await
                    .expect("SetPhotoPath(enabled=false) must complete"),
            )
            .unwrap();
            assert_eq!(off_doc.folders[0].mode, FolderMode::On);
            assert!(!off_doc.folders[0].photo_path_opted_in);

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let turned_off = mock
                        .lock()
                        .unwrap()
                        .configures
                        .iter()
                        .any(|c| c.folder_id == folder_id && c.turn_off);
                    if turned_off {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("turn_off configure must flush after SetPhotoPath(enabled=false)");
            tokio::time::sleep(Duration::from_millis(160)).await;

            {
                let st = mock.lock().unwrap();
                assert!(
                    st.photo_uploads.is_empty(),
                    "mode={mode:?}: no transport upload may start after SetPhotoPath(enabled=false), got {:?}",
                    st.photo_uploads
                        .iter()
                        .map(|u| u.2.wanted_revision.as_str())
                        .collect::<Vec<_>>()
                );
                assert!(st.non_copies.is_empty());
            }
            assert_eq!(
                edge_state.full_reads_for(&rel_2),
                0,
                "mode={mode:?}: second item must have 0 full reads after opt-out"
            );
            let p1_reads_at_opt_out = edge_state.full_reads_for(&rel_1);
            let photo_json_path = state_dir.join("photos").join(format!("{folder_id}.json"));
            assert!(
                !photo_json_path.exists(),
                "mode={mode:?}: old photo state and leases must be removed on opt-out"
            );

            // Re-enable prospectively (include_history = false) and verify old leases stay gone.
            let finishes_before_reenable = mock.lock().unwrap().scan_finishes.len();
            let configures_before_reenable = mock.lock().unwrap().configures.len();
            let on_payload = serde_json::to_string(&FolderActionRequest::SetPhotoPath {
                id: folder_id.clone(),
                enabled: true,
                include_history: false,
            })
            .unwrap();
            let on_doc: FoldersDocument =
                serde_json::from_str(&handle.action(&on_payload).await).unwrap();
            assert_eq!(on_doc.folders[0].mode, FolderMode::On);
            assert!(on_doc.folders[0].photo_path_opted_in);

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = mock.lock().unwrap();
                        st.scan_finishes.len() > finishes_before_reenable
                            && st.configures.len() > configures_before_reenable
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("bootstrap scan and configure must run after re-enable");
            tokio::time::sleep(Duration::from_millis(160)).await;

            assert!(mock.lock().unwrap().photo_uploads.is_empty());
            assert_eq!(edge_state.full_reads_for(&rel_1), p1_reads_at_opt_out);
            assert_eq!(edge_state.full_reads_for(&rel_2), 0);
            let reenabled_val: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&photo_json_path).unwrap()).unwrap();
            assert!(
                reenabled_val["pending_wanted"]
                    .as_object()
                    .is_none_or(|m| m.is_empty()),
                "mode={mode:?}: pending_wanted must be empty after re-enable"
            );

            // Add a newly authorized photo p3.jpg -> only wrev-new-3 delivers once.
            let p3 = folder.join("p3.jpg");
            std::fs::write(&p3, &bytes_3).unwrap();
            set_exact_mtime_ms(&p3, t1_ms + 60_000);

            let cid_3 = tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let found = mock.lock().unwrap().scan_changes.iter().find_map(|c| {
                        c.added_or_updated
                            .iter()
                            .find(|cand| cand.relative_path == "p3.jpg")
                            .map(|cand| cand.candidate_id.clone())
                    });
                    if let Some(cid) = found {
                        break cid;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("newly added p3.jpg must appear in scan/changes after re-enable");

            mock.lock()
                .unwrap()
                .wanted_queue
                .push(make_test_wanted_lease(&cid_3, "p3.jpg", "wrev-new-3", mode));

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !mock.lock().unwrap().photo_uploads.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("newly authorized p3.jpg must deliver after re-enable");
            tokio::time::sleep(Duration::from_millis(160)).await;

            {
                let st = mock.lock().unwrap();
                assert_eq!(st.photo_uploads.len(), 1);
                assert_eq!(st.photo_uploads[0].2.wanted_revision, "wrev-new-3");
                assert_eq!(
                    st.photo_uploads[0].2.sender_original_sha256.as_deref(),
                    Some(sha_3.as_str())
                );
                if mode == PhotoDeliveryMode::Original {
                    assert_eq!(st.photo_uploads[0].1.as_slice(), bytes_3.as_slice());
                }
            }
            assert_eq!(edge_state.full_reads_for(&rel_1), p1_reads_at_opt_out);
            assert_eq!(edge_state.full_reads_for(&rel_2), 0);

            handle.shutdown(task).await;
        }
    }

    #[tokio::test]
    async fn production_worker_non_copy_after_preparation_honors_pause_and_photo_opt_out() {
        use solstone_folder_sync::photo_contract::{PhotoDeliveryMode, WantedNonCopyStatus};
        use solstone_folder_sync::photo_sync::build_revision;

        let bytes_1 =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 12 * 1024, 0x22, Some(4));
        let bytes_1_edited =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 12 * 1024, 0x88, Some(4));
        let bytes_2 =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:15:22"), 12 * 1024, 0x44, Some(4));
        assert_eq!(bytes_1.len(), bytes_1_edited.len());
        let now_ms = solstone_vault::Clock::now_ms(&SystemClock);
        let t1_ms = now_ms - 600_000;
        let t2_ms = now_ms - 300_000;
        let rev_1 = build_revision(bytes_1.len() as u64, t1_ms, None);
        let rev_2 = build_revision(bytes_1_edited.len() as u64, t2_ms, None);

        // (a) Pause branch: NonCopy(RevisionChanged) must not fire or mutate lease binding while paused.
        {
            let TwoPhotoWorkerHarness {
                _dir,
                state_dir,
                folder,
                folder_id,
                handle,
                task,
                mock,
                edge_state,
                item_1: (cid_1, rel_1),
                item_2: (cid_2, rel_2),
                ..
            } = setup_two_photo_worker(PhotoDeliveryMode::Original, &bytes_1, &bytes_2, t1_ms)
                .await;

            let (entered_rx, release_tx) = edge_state.arm_gate(&rel_1);
            {
                let mut st = mock.lock().unwrap();
                st.wanted_queue.push(make_test_wanted_lease(
                    &cid_1,
                    &rel_1,
                    "wrev-nc-pause-1",
                    PhotoDeliveryMode::Original,
                ));
                st.wanted_queue.push(make_test_wanted_lease(
                    &cid_2,
                    &rel_2,
                    "wrev-nc-pause-2",
                    PhotoDeliveryMode::Original,
                ));
            }
            tokio::time::timeout(Duration::from_secs(5), entered_rx)
                .await
                .unwrap()
                .unwrap();

            // Mutate item_1 on disk mid-prep so post-read stat yields NonCopy(RevisionChanged).
            let path_1 = folder.join(&rel_1);
            std::fs::write(&path_1, &bytes_1_edited).unwrap();
            set_exact_mtime_ms(&path_1, t2_ms);
            handle.set_computer_paused(true);
            release_tx.send(()).unwrap();

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                    if doc.computer_paused {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_millis(200)).await;

            {
                let st = mock.lock().unwrap();
                assert!(
                    st.non_copies.is_empty(),
                    "pause during prep must stop before photo_non_copy, got {:?}",
                    st.non_copies
                );
                assert!(st.photo_uploads.is_empty());
            }
            assert_eq!(edge_state.full_reads_for(&rel_2), 0);
            let p1_reads_while_paused = edge_state.full_reads_for(&rel_1);

            let photo_json_path = state_dir.join("photos").join(format!("{folder_id}.json"));
            let val: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&photo_json_path).unwrap()).unwrap();
            assert_eq!(
                val["pending_wanted"][&cid_1]["bound_revision"].as_str(),
                Some(rev_1.as_str()),
                "mark_photo_revision_changed must not clear bound_revision while paused"
            );
            assert_eq!(
                val["pending_wanted"][&cid_2]["wanted_revision"].as_str(),
                Some("wrev-nc-pause-2")
            );

            handle.set_computer_paused(false);
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let done = {
                        let st = mock.lock().unwrap();
                        !st.non_copies.is_empty() && !st.photo_uploads.is_empty()
                    };
                    if done {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("resume must report RevisionChanged for item_1 and deliver item_2");
            tokio::time::sleep(Duration::from_millis(160)).await;

            {
                let st = mock.lock().unwrap();
                assert_eq!(st.non_copies.len(), 1);
                assert_eq!(st.non_copies[0].wanted_revision, "wrev-nc-pause-1");
                assert_eq!(
                    st.non_copies[0].status,
                    WantedNonCopyStatus::RevisionChanged
                );
                assert_eq!(
                    st.non_copies[0].current_revision.as_deref(),
                    Some(rev_2.as_str())
                );
                assert_eq!(st.photo_uploads.len(), 1);
                assert_eq!(st.photo_uploads[0].2.wanted_revision, "wrev-nc-pause-2");
            }
            assert_eq!(
                edge_state.full_reads_for(&rel_1),
                p1_reads_while_paused,
                "stale item_1 rejection on resume must incur 0 additional full reads"
            );

            handle.shutdown(task).await;
        }

        // (b) SetPhotoPath(enabled=false) branch: NonCopy(RevisionChanged) must not fire after opt-out.
        {
            let TwoPhotoWorkerHarness {
                _dir,
                state_dir,
                folder,
                folder_id,
                handle,
                task,
                mock,
                edge_state,
                item_1: (cid_1, rel_1),
                item_2: (cid_2, rel_2),
                ..
            } = setup_two_photo_worker(PhotoDeliveryMode::Original, &bytes_1, &bytes_2, t1_ms)
                .await;

            let (entered_rx, release_tx) = edge_state.arm_gate(&rel_1);
            {
                let mut st = mock.lock().unwrap();
                st.wanted_queue.push(make_test_wanted_lease(
                    &cid_1,
                    &rel_1,
                    "wrev-nc-off-1",
                    PhotoDeliveryMode::Original,
                ));
                st.wanted_queue.push(make_test_wanted_lease(
                    &cid_2,
                    &rel_2,
                    "wrev-nc-off-2",
                    PhotoDeliveryMode::Original,
                ));
            }
            tokio::time::timeout(Duration::from_secs(5), entered_rx)
                .await
                .unwrap()
                .unwrap();

            let path_1 = folder.join(&rel_1);
            std::fs::write(&path_1, &bytes_1_edited).unwrap();
            set_exact_mtime_ms(&path_1, t2_ms);

            let off_payload = serde_json::to_string(&FolderActionRequest::SetPhotoPath {
                id: folder_id.clone(),
                enabled: false,
                include_history: false,
            })
            .unwrap();
            let mut off_fut = Box::pin(handle.action(&off_payload));
            poll_action_pending(&mut off_fut).await;

            release_tx.send(()).unwrap();
            let off_doc: FoldersDocument = serde_json::from_str(
                &tokio::time::timeout(Duration::from_secs(5), off_fut)
                    .await
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(off_doc.folders[0].mode, FolderMode::On);
            assert!(!off_doc.folders[0].photo_path_opted_in);

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let turned_off = mock
                        .lock()
                        .unwrap()
                        .configures
                        .iter()
                        .any(|c| c.folder_id == folder_id && c.turn_off);
                    if turned_off {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_millis(160)).await;

            {
                let st = mock.lock().unwrap();
                assert!(
                    st.non_copies.is_empty(),
                    "SetPhotoPath(enabled=false) during prep must stop before photo_non_copy, got {:?}",
                    st.non_copies
                );
                assert!(st.photo_uploads.is_empty());
            }
            assert_eq!(edge_state.full_reads_for(&rel_2), 0);
            let photo_json_path = state_dir.join("photos").join(format!("{folder_id}.json"));
            assert!(!photo_json_path.exists());

            handle.shutdown(task).await;
        }
    }

    #[tokio::test]
    async fn production_worker_unrelated_ui_command_during_preparation_yields_and_preserves_pending_work()
     {
        use solstone_folder_sync::photo_contract::PhotoDeliveryMode;

        let bytes_1 =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 12 * 1024, 0x15, Some(4));
        let bytes_2 =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:15:22"), 12 * 1024, 0x25, Some(4));
        let t1_ms = solstone_vault::Clock::now_ms(&SystemClock) - 600_000;

        let TwoPhotoWorkerHarness {
            _dir,
            handle,
            task,
            mock,
            edge_state,
            item_1: (cid_1, rel_1),
            item_2: (cid_2, rel_2),
            ..
        } = setup_two_photo_worker(PhotoDeliveryMode::Preview512, &bytes_1, &bytes_2, t1_ms).await;

        let (entered_rx, release_tx) = edge_state.arm_gate(&rel_1);
        {
            let mut st = mock.lock().unwrap();
            st.events.clear();
            st.wanted_queue.push(make_test_wanted_lease(
                &cid_1,
                &rel_1,
                "wrev-ui-1",
                PhotoDeliveryMode::Preview512,
            ));
            st.wanted_queue.push(make_test_wanted_lease(
                &cid_2,
                &rel_2,
                "wrev-ui-2",
                PhotoDeliveryMode::Preview512,
            ));
        }

        tokio::time::timeout(Duration::from_secs(5), entered_rx)
            .await
            .unwrap()
            .unwrap();

        let refresh_payload = serde_json::to_string(&FolderActionRequest::RefreshFacets).unwrap();
        let mut refresh_fut = Box::pin(handle.action(&refresh_payload));
        poll_action_pending(&mut refresh_fut).await;

        release_tx.send(()).unwrap();
        let _refresh_doc: FoldersDocument = serde_json::from_str(
            &tokio::time::timeout(Duration::from_secs(5), refresh_fut)
                .await
                .expect("RefreshFacets must reply promptly"),
        )
        .unwrap();
        assert_eq!(
            edge_state.full_reads_for(&rel_2),
            0,
            "second item must not be read before RefreshFacets finishes"
        );

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if mock.lock().unwrap().photo_uploads.len() >= 2 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("both pending leases must deliver after unrelated UI command");
        tokio::time::sleep(Duration::from_millis(160)).await;

        {
            let st = mock.lock().unwrap();
            let facets_pos = st
                .events
                .iter()
                .position(|e| e == "fetch_facets")
                .expect("fetch_facets event must be recorded");
            let upload_1_pos = st
                .events
                .iter()
                .position(|e| e == "upload:wrev-ui-1")
                .expect("upload:wrev-ui-1 event must be recorded");
            assert!(
                facets_pos < upload_1_pos,
                "RefreshFacets must preempt upload:wrev-ui-1, events={:?}",
                st.events
            );
            assert_eq!(st.photo_uploads.len(), 2);
            let wrevs: std::collections::BTreeSet<&str> = st
                .photo_uploads
                .iter()
                .map(|u| u.2.wanted_revision.as_str())
                .collect();
            assert_eq!(
                wrevs,
                std::collections::BTreeSet::from(["wrev-ui-1", "wrev-ui-2"])
            );
        }

        handle.shutdown(task).await;
    }

    #[tokio::test]
    async fn production_worker_stop_during_step5_scan_changes_skips_step6_wanted_poll() {
        use solstone_folder_sync::photo_contract::PhotoDeliveryMode;

        let bytes_1 =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:14:22"), 12 * 1024, 0x19, Some(4));
        let bytes_2 =
            build_exif_jpeg_with_fill(Some("2026:07:15 09:15:22"), 12 * 1024, 0x29, Some(4));
        let bytes_new =
            build_exif_jpeg_with_fill(Some("2026:07:16 11:00:00"), 12 * 1024, 0x39, Some(4));
        let t1_ms = solstone_vault::Clock::now_ms(&SystemClock) - 600_000;

        // (a) Pause during Step 5 scan/changes -> 0 delta wanted polls, 0 full reads, 0 uploads; resume delivers once.
        {
            let TwoPhotoWorkerHarness {
                _dir,
                state_dir,
                folder,
                folder_id,
                handle,
                task,
                mock,
                counters,
                ..
            } = setup_two_photo_worker(PhotoDeliveryMode::Preview512, &bytes_1, &bytes_2, t1_ms)
                .await;

            let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
            let (release_tx, release_rx) = tokio::sync::oneshot::channel();
            mock.lock().unwrap().block_next_scan_changes = Some(ScanChangesGate {
                entered_tx,
                release_rx,
            });

            let new_path = folder.join("p_new.jpg");
            std::fs::write(&new_path, &bytes_new).unwrap();
            set_exact_mtime_ms(&new_path, t1_ms + 60_000);

            let blocked_req = tokio::time::timeout(Duration::from_secs(5), entered_rx)
                .await
                .expect("worker must enter Step 5 photo_scan_changes for p_new.jpg")
                .unwrap();
            let new_cid = blocked_req
                .added_or_updated
                .iter()
                .find(|c| c.relative_path == "p_new.jpg")
                .expect("p_new.jpg must be in blocked scan/changes")
                .candidate_id
                .clone();

            let wanted_polls_at_barrier = {
                let mut st = mock.lock().unwrap();
                st.wanted_queue.push(make_test_wanted_lease(
                    &new_cid,
                    "p_new.jpg",
                    "wrev-step5-pause",
                    PhotoDeliveryMode::Preview512,
                ));
                st.wanted_polls
            };
            handle.set_computer_paused(true);
            release_tx.send(()).unwrap();

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                    if doc.computer_paused {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_millis(200)).await;

            {
                let st = mock.lock().unwrap();
                assert_eq!(
                    st.wanted_polls, wanted_polls_at_barrier,
                    "pause during Step 5 must skip Step 6 photo_wanted poll"
                );
                assert!(st.photo_uploads.is_empty());
            }
            assert_eq!(counters.snapshot().full_reads, 0);
            let photo_json_path = state_dir.join("photos").join(format!("{folder_id}.json"));
            let val: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&photo_json_path).unwrap()).unwrap();
            assert!(
                val["pending_wanted"]
                    .as_object()
                    .is_none_or(|m| m.is_empty()),
                "pending_wanted must remain empty while paused after Step 5"
            );

            handle.set_computer_paused(false);
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if !mock.lock().unwrap().photo_uploads.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("resume must poll and deliver p_new.jpg");
            tokio::time::sleep(Duration::from_millis(160)).await;
            {
                let st = mock.lock().unwrap();
                assert_eq!(st.photo_uploads.len(), 1);
                assert_eq!(st.photo_uploads[0].2.wanted_revision, "wrev-step5-pause");
            }

            handle.shutdown(task).await;
        }

        // (b) SetPhotoPath(enabled=false) during Step 5 -> 0 delta wanted polls, 0 full reads, 0 uploads, turn_off flushes.
        {
            let TwoPhotoWorkerHarness {
                _dir,
                state_dir,
                folder,
                folder_id,
                handle,
                task,
                mock,
                counters,
                ..
            } = setup_two_photo_worker(PhotoDeliveryMode::Preview512, &bytes_1, &bytes_2, t1_ms)
                .await;

            let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
            let (release_tx, release_rx) = tokio::sync::oneshot::channel();
            mock.lock().unwrap().block_next_scan_changes = Some(ScanChangesGate {
                entered_tx,
                release_rx,
            });

            let new_path = folder.join("p_new.jpg");
            std::fs::write(&new_path, &bytes_new).unwrap();
            set_exact_mtime_ms(&new_path, t1_ms + 60_000);

            let blocked_req = tokio::time::timeout(Duration::from_secs(5), entered_rx)
                .await
                .unwrap()
                .unwrap();
            let new_cid = blocked_req
                .added_or_updated
                .iter()
                .find(|c| c.relative_path == "p_new.jpg")
                .unwrap()
                .candidate_id
                .clone();

            let wanted_polls_at_barrier = {
                let mut st = mock.lock().unwrap();
                st.wanted_queue.push(make_test_wanted_lease(
                    &new_cid,
                    "p_new.jpg",
                    "wrev-step5-off",
                    PhotoDeliveryMode::Preview512,
                ));
                st.wanted_polls
            };
            let off_payload = serde_json::to_string(&FolderActionRequest::SetPhotoPath {
                id: folder_id.clone(),
                enabled: false,
                include_history: false,
            })
            .unwrap();
            let mut off_fut = Box::pin(handle.action(&off_payload));
            poll_action_pending(&mut off_fut).await;

            release_tx.send(()).unwrap();
            let off_doc: FoldersDocument = serde_json::from_str(
                &tokio::time::timeout(Duration::from_secs(5), off_fut)
                    .await
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(off_doc.folders[0].mode, FolderMode::On);
            assert!(!off_doc.folders[0].photo_path_opted_in);

            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let turned_off = mock
                        .lock()
                        .unwrap()
                        .configures
                        .iter()
                        .any(|c| c.folder_id == folder_id && c.turn_off);
                    if turned_off {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap();
            tokio::time::sleep(Duration::from_millis(160)).await;

            {
                let st = mock.lock().unwrap();
                assert_eq!(
                    st.wanted_polls, wanted_polls_at_barrier,
                    "SetPhotoPath(enabled=false) during Step 5 must skip Step 6 photo_wanted poll"
                );
                assert!(st.photo_uploads.is_empty());
            }
            assert_eq!(counters.snapshot().full_reads, 0);
            let photo_json_path = state_dir.join("photos").join(format!("{folder_id}.json"));
            assert!(!photo_json_path.exists());

            handle.shutdown(task).await;
        }
    }

    #[tokio::test]
    async fn production_worker_swapped_receipt_ack_rejects_mismatch_then_recovers_on_retry_and_preserves_duplicate_rendition()
     {
        use solstone_folder_sync::photo_contract::{
            CollectionWantedItem, PhotoDeliveryMode, RenditionIdentity, RenditionKind,
        };

        let bytes_1 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:00:00"), 12 * 1024);
        let bytes_2 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:05:00"), 14 * 1024);
        let mtime_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            - 600_000;

        let h = setup_two_photo_worker(PhotoDeliveryMode::Preview512, &bytes_1, &bytes_2, mtime_ms)
            .await;

        // Wait for any initial folder metadata-only segment to settle before measuring photo receipt count.
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&h.handle.state_json()).unwrap();
                if doc.folders[0].waiting == 0 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
        let items_before = {
            let doc: FoldersDocument = serde_json::from_str(&h.handle.state_json()).unwrap();
            doc.folders[0].items_taken_in
        };

        let (cid_a, rel_a) = h.item_1.clone();
        let (cid_b, rel_b) = h.item_2.clone();
        let wrev_a = "wrev-swap-a".to_owned();
        let wrev_b = "wrev-swap-b".to_owned();

        // First upload of A receives a swapped ACK naming pending item B!
        // Also configure B's eventual valid ACK to carry canonical RenditionKind::Original
        // (duplicate receipt returning canonical stored rendition metadata for a Preview512 upload).
        {
            let mut st = h.mock.lock().unwrap();
            st.swapped_ack_once = Some((cid_b.clone(), wrev_b.clone()));
            st.override_ack_rendition_for_candidate.insert(
                cid_b.clone(),
                RenditionIdentity {
                    rendition_kind: RenditionKind::Original,
                    revision: Some("canonical-orig-rev".to_owned()),
                    edit_id: None,
                    parent_original_sha256: None,
                    transform_reason: None,
                },
            );
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: cid_a.clone(),
                submitter_local_id: Some(cid_a.clone()),
                relative_path: Some(rel_a.clone()),
                wanted_revision: wrev_a.clone(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Preview512,
                max_edge: Some(512),
                max_bytes: 2 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:00:00Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: cid_b.clone(),
                submitter_local_id: Some(cid_b.clone()),
                relative_path: Some(rel_b.clone()),
                wanted_revision: wrev_b.clone(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Preview512,
                max_edge: Some(512),
                max_bytes: 2 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:05:00Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
        }

        // Wait until upload A has been retried and BOTH A and B have completed valid uploads.
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let uploads = h.mock.lock().unwrap().photo_uploads.clone();
                let doc: FoldersDocument = serde_json::from_str(&h.handle.state_json()).unwrap();
                let a_count = uploads
                    .iter()
                    .filter(|(_, _, m)| m.asset_id == cid_a)
                    .count();
                let b_count = uploads
                    .iter()
                    .filter(|(_, _, m)| m.asset_id == cid_b)
                    .count();
                if a_count >= 2 && b_count >= 1 && doc.folders[0].items_taken_in >= items_before + 2
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("swapped ACK on A must not release B; retry must upload A again AND upload B");

        let uploads = h.mock.lock().unwrap().photo_uploads.clone();
        let uploaded_ids: Vec<&str> = uploads
            .iter()
            .map(|(_, _, m)| m.asset_id.as_str())
            .collect();
        assert_eq!(
            uploaded_ids,
            vec![cid_a.as_str(), cid_a.as_str(), cid_b.as_str()],
            "upload 1 (A, swapped ACK naming B) must release neither -> retry uploads A then B once each"
        );
        let doc: FoldersDocument = serde_json::from_str(&h.handle.state_json()).unwrap();
        assert_eq!(
            doc.folders[0].items_taken_in,
            items_before + 2,
            "swapped ACK must not increment items_taken_in; final delta must be exactly +2"
        );
        let photo_json = std::fs::read_to_string(
            h.state_dir
                .join("photos")
                .join(format!("{}.json", h.folder_id)),
        )
        .unwrap();
        let saved: solstone_folder_sync::photo_sync::PhotoFolderState =
            solstone_folder_sync::photo_sync::PhotoFolderState::parse_json_bytes(
                photo_json.as_bytes(),
            )
            .unwrap();
        assert!(saved.pending_wanted.is_empty());

        h.handle.shutdown(h.task).await;
    }

    #[tokio::test]
    async fn production_worker_15_9_0_http_boundary_fails_closed_without_range_fallback() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let folder = home.join("Trips159");
        std::fs::create_dir_all(&folder).unwrap();
        let bytes = build_exif_jpeg_with_large_body(Some("2025:01:10 10:00:00"), 8 * 1024);
        std::fs::write(folder.join("old_180d.jpg"), &bytes).unwrap();
        backdate_file(&folder.join("old_180d.jpg"), 600);

        // Real local TCP/HTTP server modeling a 15.9.0 (f9e5cbaf1139) journal:
        // ConfigureBody has NO `initial_range` field so serde ignores it, leaving chosen_range=None
        // and returning 200 OK with substate="choose" and all history_estimates covered=false!
        #[derive(serde::Deserialize)]
        struct Legacy159ConfigureBody {
            folder_id: String,
            #[serde(default)]
            range: Option<serde_json::Value>,
            #[serde(default)]
            widen_range: Option<serde_json::Value>,
        }

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let raw_configures: Arc<Mutex<Vec<serde_json::Value>>> = Arc::new(Mutex::new(Vec::new()));
        let raw_configures_srv = Arc::clone(&raw_configures);
        let saw_legacy_range = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let saw_legacy_range_srv = Arc::clone(&saw_legacy_range);
        let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel::<()>();

        let device_cid =
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned();
        let cid_srv = device_cid.clone();
        let server_task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut stop_rx => break,
                    accept = listener.accept() => {
                        let Ok((mut stream, _)) = accept else { break; };
                        let mut buf = Vec::new();
                        let mut tmp = [0u8; 4096];
                        let mut header_end = None;
                        let mut content_len = 0usize;
                        loop {
                            let n = match stream.read(&mut tmp).await {
                                Ok(0) | Err(_) => break,
                                Ok(n) => n,
                            };
                            buf.extend_from_slice(&tmp[..n]);
                            if header_end.is_none()
                                && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                            {
                                header_end = Some(pos + 4);
                                let hdrs = String::from_utf8_lossy(&buf[..pos]);
                                for line in hdrs.lines() {
                                    if let Some((k, v)) = line.split_once(':')
                                        && k.trim().eq_ignore_ascii_case("content-length")
                                    {
                                        content_len = v.trim().parse().unwrap_or(0);
                                    }
                                }
                            }
                            if let Some(end) = header_end
                                && buf.len() >= end + content_len
                            {
                                break;
                            }
                        }
                        let Some(end) = header_end else { continue; };
                        let head = String::from_utf8_lossy(&buf[..end]);
                        let path = head
                            .lines()
                            .next()
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or("/");
                        let body = &buf[end..buf.len().min(end + content_len)];
                        let make_choose_status = |fid: &str| {
                            serde_json::json!({
                                "contract_version": 1,
                                "collection": {
                                    "kind": "folder",
                                    "device_cid": cid_srv,
                                    "folder_id": fid,
                                },
                                "display_name": "Trips159",
                                "state": "setting_up",
                                "substate": "choose",
                                "interpretation": "mixed",
                                "keep_originals": false,
                                "selection_revision": "srev-159",
                                "device_attention": [],
                                "counts": {
                                    "scanned_total": 1,
                                    "selected": 0,
                                    "received": 0,
                                    "pending_analysis": 0,
                                    "in_journal": 0,
                                    "waiting_on_device": 0,
                                    "available": 1,
                                    "left_out": 0,
                                    "undated": 0,
                                    "unavailable": 0,
                                    "selected_originals": 0,
                                    "moved_to_trash_by_owner": 0
                                },
                                "history_estimates": {
                                    "none": { "photos": 0, "days": 0, "segments": 0, "thoughts": 0, "delta_photos": 0, "delta_days": 0, "delta_segments": 0, "delta_thoughts": 0, "covered": false, "left_out": 0 },
                                    "all": { "photos": 1, "days": 1, "segments": 1, "thoughts": 1, "delta_photos": 1, "delta_days": 1, "delta_segments": 1, "delta_thoughts": 1, "covered": false, "left_out": 0 }
                                },
                                "upgrade_state": "pending_choice"
                            })
                        };
                        let resp_json = if path.ends_with("/scan/start") {
                            let val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let fid = val["folder_id"].as_str().unwrap();
                            serde_json::json!({
                                "ok": true,
                                "collection": { "kind": "folder", "device_cid": cid_srv, "folder_id": fid }
                            })
                        } else if path.ends_with("/scan/batch") {
                            let val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let n = val["candidates"].as_array().map_or(0, Vec::len);
                            serde_json::json!({ "ok": true, "accepted": n })
                        } else if path.ends_with("/scan/finish") {
                            let val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let fid = val["folder_id"].as_str().unwrap();
                            serde_json::json!({
                                "ok": true,
                                "selection_revision": "srev-159",
                                "status": make_choose_status(fid)
                            })
                        } else if path.ends_with("/configure") {
                            let raw_val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            raw_configures_srv.lock().unwrap().push(raw_val);
                            let parsed: Legacy159ConfigureBody =
                                serde_json::from_slice(body).unwrap();
                            if parsed.range.is_some() || parsed.widen_range.is_some() {
                                saw_legacy_range_srv.store(true, std::sync::atomic::Ordering::SeqCst);
                            }
                            make_choose_status(&parsed.folder_id)
                        } else if path.ends_with("/status") {
                            let val: serde_json::Value = serde_json::from_slice(body).unwrap();
                            let fid = val["folder_id"].as_str().unwrap();
                            serde_json::json!({ "ok": true, "status": make_choose_status(fid) })
                        } else if path.contains("/wanted") {
                            let fid = path
                                .split("folder_id=")
                                .nth(1)
                                .and_then(|s| s.split('&').next())
                                .unwrap_or("unknown");
                            serde_json::json!({
                                "collection": { "kind": "folder", "device_cid": cid_srv, "folder_id": fid },
                                "selection_revision": "srev-159",
                                "backpressured": false,
                                "paused": false,
                                "range": null,
                                "remaining": 0,
                                "wanted": []
                            })
                        } else {
                            serde_json::json!({ "ok": true })
                        };
                        let resp_bytes = serde_json::to_vec(&resp_json).unwrap();
                        let http = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            resp_bytes.len()
                        );
                        let _ = stream.write_all(http.as_bytes()).await;
                        let _ = stream.write_all(&resp_bytes).await;
                        let _ = stream.shutdown().await;
                    }
                }
            }
        });

        struct Http159Transport {
            base_url: String,
            client: reqwest::Client,
            uploads: Arc<Mutex<usize>>,
        }
        impl Journal for Http159Transport {
            type Upload = SegmentDelivery;
            type Reply = Option<DeliveryOutcome>;
            fn capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
                Box::pin(async { true })
            }
            fn deliver<'a>(&'a self, _: &'a SegmentDelivery) -> BoxFuture<'a, Self::Reply> {
                Box::pin(async { Some(DeliveryOutcome::Delivered) })
            }
        }
        impl FolderTransport for Http159Transport {
            fn is_paired(&self) -> bool {
                true
            }
            fn is_offline(&self) -> bool {
                false
            }
            fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
                Box::pin(async { (FacetsAvailability::Ready, Vec::new()) })
            }
            fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
                Box::pin(async { Some(SupportedList::default()) })
            }
            fn fetch_estimate(
                &self,
                _: String,
                _: Vec<EstimateItem>,
            ) -> BoxFuture<'_, Option<BackfillEstimate>> {
                Box::pin(async { None })
            }
            fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
                Box::pin(async { Capability::Supported })
            }
            fn photo_scan_start(
                &self,
                req: solstone_folder_sync::photo_contract::FolderPhotoScanStartRequest,
            ) -> BoxFuture<
                '_,
                PhotoRouteOutcome<
                    solstone_folder_sync::photo_contract::FolderPhotoScanStartResponse,
                >,
            > {
                let url = format!(
                    "{}/app/devices/ingest/folder/photos/scan/start",
                    self.base_url
                );
                let client = self.client.clone();
                Box::pin(async move {
                    let resp = client.post(url).json(&req).send().await.unwrap();
                    PhotoRouteOutcome::Ok(resp.json().await.unwrap())
                })
            }
            fn photo_scan_batch(
                &self,
                req: solstone_folder_sync::photo_contract::FolderPhotoScanBatchRequest,
            ) -> BoxFuture<
                '_,
                PhotoRouteOutcome<
                    solstone_folder_sync::photo_contract::FolderPhotoScanBatchResponse,
                >,
            > {
                let url = format!(
                    "{}/app/devices/ingest/folder/photos/scan/batch",
                    self.base_url
                );
                let client = self.client.clone();
                Box::pin(async move {
                    let resp = client.post(url).json(&req).send().await.unwrap();
                    PhotoRouteOutcome::Ok(resp.json().await.unwrap())
                })
            }
            fn photo_scan_finish(
                &self,
                req: solstone_folder_sync::photo_contract::FolderPhotoScanFinishRequest,
            ) -> BoxFuture<
                '_,
                PhotoRouteOutcome<
                    solstone_folder_sync::photo_contract::FolderPhotoScanFinishResponse,
                >,
            > {
                let url = format!(
                    "{}/app/devices/ingest/folder/photos/scan/finish",
                    self.base_url
                );
                let client = self.client.clone();
                Box::pin(async move {
                    let resp = client.post(url).json(&req).send().await.unwrap();
                    PhotoRouteOutcome::Ok(resp.json().await.unwrap())
                })
            }
            fn photo_scan_changes(
                &self,
                req: solstone_folder_sync::photo_contract::FolderPhotoScanChangesRequest,
            ) -> BoxFuture<
                '_,
                PhotoRouteOutcome<
                    solstone_folder_sync::photo_contract::FolderPhotoScanChangesResponse,
                >,
            > {
                let url = format!(
                    "{}/app/devices/ingest/folder/photos/scan/changes",
                    self.base_url
                );
                let client = self.client.clone();
                Box::pin(async move {
                    let resp = client.post(url).json(&req).send().await.unwrap();
                    PhotoRouteOutcome::Ok(resp.json().await.unwrap())
                })
            }
            fn photo_status(
                &self,
                req: solstone_folder_sync::photo_contract::FolderPhotoStatusRequest,
            ) -> BoxFuture<
                '_,
                PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoStatusResponse>,
            > {
                let url = format!("{}/app/devices/ingest/folder/photos/status", self.base_url);
                let client = self.client.clone();
                Box::pin(async move {
                    let resp = client.post(url).json(&req).send().await.unwrap();
                    PhotoRouteOutcome::Ok(resp.json().await.unwrap())
                })
            }
            fn photo_configure(
                &self,
                req: FolderPhotoConfigureRequest,
            ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
                let url = format!(
                    "{}/app/devices/ingest/folder/photos/configure",
                    self.base_url
                );
                let client = self.client.clone();
                Box::pin(async move {
                    let resp = client.post(url).json(&req).send().await.unwrap();
                    PhotoRouteOutcome::Ok(resp.json().await.unwrap())
                })
            }
            fn photo_wanted(
                &self,
                folder_id: String,
                limit: usize,
            ) -> BoxFuture<
                '_,
                PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoWantedResponse>,
            > {
                let url = format!(
                    "{}/app/devices/ingest/folder/photos/wanted?folder_id={folder_id}&limit={limit}",
                    self.base_url
                );
                let client = self.client.clone();
                Box::pin(async move {
                    let resp = client.get(url).send().await.unwrap();
                    PhotoRouteOutcome::Ok(resp.json().await.unwrap())
                })
            }
            fn photo_non_copy(
                &self,
                req: solstone_folder_sync::photo_contract::WantedNonCopyReport,
            ) -> BoxFuture<
                '_,
                PhotoRouteOutcome<solstone_folder_sync::photo_contract::FolderPhotoNonCopyResponse>,
            > {
                let url = format!(
                    "{}/app/devices/ingest/folder/photos/non-copy",
                    self.base_url
                );
                let client = self.client.clone();
                Box::pin(async move {
                    let resp = client.post(url).json(&req).send().await.unwrap();
                    PhotoRouteOutcome::Ok(resp.json().await.unwrap())
                })
            }
            fn upload_collection_photo(
                &self,
                _: String,
                _: Vec<u8>,
                _: solstone_folder_sync::photo_contract::MetaPhotoUpload,
                _: Option<String>,
            ) -> BoxFuture<'_, PhotoUploadOutcome> {
                *self.uploads.lock().unwrap() += 1;
                Box::pin(async {
                    PhotoUploadOutcome::Hold {
                        status_code: Some(500),
                        reason_code: None,
                    }
                })
            }
        }

        let uploads = Arc::new(Mutex::new(0usize));
        let transport = Http159Transport {
            base_url: format!("http://{addr}"),
            client: reqwest::Client::new(),
            uploads: Arc::clone(&uploads),
        };
        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            home.join("state"),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot))),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let after_begin: FoldersDocument = serde_json::from_str(
            &handle
                .action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
        )
        .unwrap();
        let fid = after_begin.folders[0].id.clone();
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: fid.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !raw_configures.lock().unwrap().is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("bootstrap configure must hit 15.9.0 HTTP server");

        // Let several ticks elapse: MUST NOT retry configure or fall back to unconditional range!
        tokio::time::sleep(Duration::from_millis(250)).await;
        let sent_cfgs = raw_configures.lock().unwrap().clone();
        assert_eq!(
            sent_cfgs.len(),
            1,
            "15.9.0 ignored initial_range must fail closed after 1 attempt with zero retry/fallback: {sent_cfgs:?}"
        );
        assert_eq!(sent_cfgs[0]["initial_range"], "none");
        assert!(sent_cfgs[0].get("range").is_none());
        assert!(sent_cfgs[0].get("widen_range").is_none());
        assert!(sent_cfgs[0].get("paused").is_none());
        assert!(sent_cfgs[0].get("keep_originals").is_none());
        assert!(sent_cfgs[0].get("interpretation").is_none());
        assert!(!saw_legacy_range.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(*uploads.lock().unwrap(), 0);

        let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
        assert!(!doc.folders[0].photo_history_opted_in);
        assert_eq!(
            doc.folders[0]
                .photo_status
                .as_ref()
                .map(|s| s.substate.as_str()),
            Some("choose")
        );

        handle.shutdown(task).await;
        let _ = stop_tx.send(());
        let _ = server_task.await;
    }

    #[tokio::test]
    async fn production_worker_live_h_confirmation_refreshes_folder_summary_without_restart() {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, FolderPhotoUpgradeState, PhotoCollectionRef,
            PhotoCollectionState, RangeSpec,
        };

        let bytes_1 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:00:00"), 10 * 1024);
        let bytes_2 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:05:00"), 10 * 1024);
        let mtime_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            - 600_000;

        let h = setup_two_photo_worker(
            solstone_folder_sync::photo_contract::PhotoDeliveryMode::Preview512,
            &bytes_1,
            &bytes_2,
            mtime_ms,
        )
        .await;

        let before: FoldersDocument = serde_json::from_str(&h.handle.state_json()).unwrap();
        assert!(!before.folders[0].photo_history_opted_in);

        // Simulate H confirming 30d + PersonalPhotoCollection + keep_originals=true in the journal!
        {
            let mut st = h.mock.lock().unwrap();
            let cid = st.device_cid.clone();
            st.live_status_override = Some(PhotoCollectionStatus {
                contract_version: 1,
                collection: PhotoCollectionRef::Folder {
                    device_cid: cid,
                    folder_id: h.folder_id.clone(),
                },
                display_name: "Photos".to_owned(),
                state: PhotoCollectionState::On,
                substate: "steady".to_owned(),
                interpretation: Some(FolderInterpretation::PersonalPhotoCollection),
                keep_originals: true,
                selection_revision: Some("srev-h-30d".to_owned()),
                attention: None,
                device_attention: Vec::new(),
                counts: Default::default(),
                history_estimates: std::collections::BTreeMap::from([
                    (
                        "none".to_owned(),
                        CollectionRangeEstimate {
                            covered: false,
                            ..Default::default()
                        },
                    ),
                    (
                        "30d".to_owned(),
                        CollectionRangeEstimate {
                            covered: true,
                            ..Default::default()
                        },
                    ),
                ]),
                upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
                recognized_export: None,
            });
            st.live_wanted_revision_and_range =
                Some(("srev-h-30d".to_owned(), Some(RangeSpec::days_30())));
        }

        // Without restarting the worker, FolderSummary MUST refresh live from H's confirmation!
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&h.handle.state_json()).unwrap();
                let f = &doc.folders[0];
                if f.photo_history_opted_in
                    && f.keep_originals
                    && f.photo_interpretation == FolderInterpretation::PersonalPhotoCollection
                    && f.photo_status
                        .as_ref()
                        .and_then(|s| s.history_estimates.get("30d"))
                        .is_some_and(|e| e.covered)
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("live H confirmation must refresh FolderSummary without restart");

        h.handle.shutdown(h.task).await;
    }

    #[tokio::test]
    async fn production_worker_routine_rescan_preserves_h_turn_off_tombstone_until_explicit_reenable()
     {
        use solstone_folder_sync::photo_contract::{CollectionWantedItem, PhotoDeliveryMode};

        let bytes_1 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:00:00"), 10 * 1024);
        let bytes_2 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:05:00"), 10 * 1024);
        let mtime_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            - 600_000;

        let h = setup_two_photo_worker(PhotoDeliveryMode::Preview512, &bytes_1, &bytes_2, mtime_ms)
            .await;

        // Brand-new collection setup works with activate: false (no journal tombstone).
        {
            let st = h.mock.lock().unwrap();
            assert_eq!(st.scan_starts.len(), 1);
            assert!(
                !st.scan_starts[0].activate,
                "brand-new collection scan/start must send activate: false"
            );
        }

        // Simulate H clicking Sources -> Turn off (writes journal tombstone) racing a
        // routine full rescan triggered by server 409 ScanRestart!
        {
            let mut st = h.mock.lock().unwrap();
            st.turned_off_tombstone = true;
            st.fail_next_wanted_with_restart = true;
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: h.item_1.0.clone(),
                submitter_local_id: Some(h.item_1.0.clone()),
                relative_path: Some(h.item_1.1.clone()),
                wanted_revision: "wrev-should-not-upload".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Preview512,
                max_edge: Some(512),
                max_bytes: 2 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:00:00Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
        }

        // Wait for the routine rescan scan/start to fire and get rejected while preserving tombstone!
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let rejected = h
                    .mock
                    .lock()
                    .unwrap()
                    .events
                    .iter()
                    .any(|e| e == "scan_start_rejected_turned_off");
                if rejected {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect(
            "routine rescan must fire scan/start with activate: false and hit turned_off tombstone",
        );

        {
            let st = h.mock.lock().unwrap();
            assert!(
                st.turned_off_tombstone,
                "routine full rescan must NEVER delete H's turned_off tombstone"
            );
            assert!(
                !st.scan_starts.last().unwrap().activate,
                "routine full rescan scan/start must send activate: false"
            );
            assert!(
                st.photo_uploads.is_empty(),
                "zero pixels may upload while H's turned_off tombstone stands"
            );
        }

        // Explicit device re-enable (TurnOff -> TurnOn -> Confirm) sends activate: true,
        // clears the tombstone, completes full scan, and resumes cleanly!
        let _ = h
            .handle
            .action(
                &serde_json::to_string(&FolderActionRequest::TurnOff {
                    id: h.folder_id.clone(),
                })
                .unwrap(),
            )
            .await;
        let _ = h
            .handle
            .action(
                &serde_json::to_string(&FolderActionRequest::TurnOn {
                    id: h.folder_id.clone(),
                })
                .unwrap(),
            )
            .await;
        let _ = h
            .handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: h.folder_id.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let resumed = {
                    let st = h.mock.lock().unwrap();
                    !st.turned_off_tombstone
                        && st.scan_starts.len() >= 3
                        && st.scan_starts.last().is_some_and(|s| s.activate)
                        && st.scan_finishes.len() >= 2
                };
                if resumed {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("explicit device TurnOff -> TurnOn -> Confirm must send activate: true and resume");

        h.handle.shutdown(h.task).await;
    }

    #[tokio::test]
    async fn production_worker_spent_activate_lost_reply_legacy_migration_and_repoint_preserve_h_tombstone()
     {
        use solstone_folder_sync::photo_contract::{CollectionWantedItem, PhotoDeliveryMode};

        let bytes_1 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:00:00"), 10 * 1024);
        let bytes_2 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:05:00"), 10 * 1024);
        let mtime_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            - 600_000;

        let h = setup_two_photo_worker(PhotoDeliveryMode::Preview512, &bytes_1, &bytes_2, mtime_ms)
            .await;

        // Case 1: Explicit TurnOff -> TurnOn -> Confirm spends activate:true durably BEFORE
        // sending scan/start. When the reply is lost AND H immediately turns the folder off,
        // the retry MUST send activate:false, leave H's tombstone intact, and upload 0 pixels!
        {
            let mut st = h.mock.lock().unwrap();
            st.turned_off_tombstone = true;
            st.drop_next_scan_start_reply_and_turn_off = true;
        }
        let _ = h
            .handle
            .action(
                &serde_json::to_string(&FolderActionRequest::TurnOff {
                    id: h.folder_id.clone(),
                })
                .unwrap(),
            )
            .await;
        let _ = h
            .handle
            .action(
                &serde_json::to_string(&FolderActionRequest::TurnOn {
                    id: h.folder_id.clone(),
                })
                .unwrap(),
            )
            .await;
        let _ = h
            .handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: h.folder_id.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;

        // Wait for first attempt (activate:true, reply lost + H turned off) AND retry (activate:false -> rejected)!
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = h.mock.lock().unwrap();
                    st.events
                        .iter()
                        .any(|e| e == "scan_start_reply_lost_then_h_off")
                        && st
                            .events
                            .iter()
                            .any(|e| e == "scan_start_rejected_turned_off")
                };
                if done {
                    break;
                }
                // Retry command clears backoff wait in fast test.
                let _ = h
                    .handle
                    .action(
                        &serde_json::to_string(&FolderActionRequest::Retry {
                            id: h.folder_id.clone(),
                        })
                        .unwrap(),
                    )
                    .await;
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("lost reply after activate:true must retry with activate:false and preserve H tombstone");

        {
            let st = h.mock.lock().unwrap();
            let starts = &st.scan_starts;
            assert!(starts.len() >= 3);
            assert!(
                starts[1].activate,
                "first attempt after explicit TurnOn must send activate: true"
            );
            assert!(
                !starts.last().unwrap().activate,
                "retry after lost reply must send activate: false (intent spent durably before send)"
            );
            assert!(
                st.turned_off_tombstone,
                "lost-reply retry must NEVER delete H's subsequent turned_off tombstone"
            );
            assert!(st.photo_uploads.is_empty());
        }

        // Case 2: Ordinary Repoint while H tombstone stands MUST send activate:false and preserve tombstone!
        let moved_dir = h._dir.path().join("TripsRepointed");
        std::fs::create_dir_all(&moved_dir).unwrap();
        std::fs::write(moved_dir.join("a.jpg"), &bytes_1).unwrap();
        backdate_file(&moved_dir.join("a.jpg"), 600);
        let rejected_before = h
            .mock
            .lock()
            .unwrap()
            .events
            .iter()
            .filter(|e| *e == "scan_start_rejected_turned_off")
            .count();
        let _ = h
            .handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Repoint {
                    id: h.folder_id.clone(),
                    path: moved_dir.display().to_string(),
                })
                .unwrap(),
            )
            .await;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let rejected_now = h
                    .mock
                    .lock()
                    .unwrap()
                    .events
                    .iter()
                    .filter(|e| *e == "scan_start_rejected_turned_off")
                    .count();
                if rejected_now > rejected_before {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("ordinary Repoint must send activate:false and hit H's turned_off tombstone");
        {
            let st = h.mock.lock().unwrap();
            assert!(st.turned_off_tombstone);
            assert!(!st.scan_starts.last().unwrap().activate);
            assert!(st.photo_uploads.is_empty());
        }

        let state_dir = h._dir.path().join("state");
        let folder_id = h.folder_id.clone();
        h.handle.shutdown(h.task).await;

        // Case 3: Legacy pre-fix `!scan_completed` state on disk with H tombstone standing MUST
        // NOT infer activate:true on startup!
        std::fs::write(
            state_dir.join("photos").join(format!("{folder_id}.json")),
            serde_json::to_vec(&serde_json::json!({
                "schema": 1,
                "next_seq": 1,
                "scan_completed": false,
                "needs_full_scan": true,
                "bootstrap_zero_scan_pending": false,
                "config_dirty": true,
                "pending_range": "all"
            }))
            .unwrap(),
        )
        .unwrap();

        let (transport2, mock2) = MockPhotoJournal::new(true);
        {
            let mut st = mock2.lock().unwrap();
            st.turned_off_tombstone = true;
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: "fp-1".to_owned(),
                submitter_local_id: Some("fp-1".to_owned()),
                relative_path: Some("a.jpg".to_owned()),
                wanted_revision: "wrev-never".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Preview512,
                max_edge: Some(512),
                max_bytes: 2 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:00:00Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
        }
        let counter_slot2: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle2, task2, _wake2, _shutdown2) = start_inner_with_photo_edge(
            Arc::new(transport2),
            state_dir,
            h._dir.path().to_path_buf(),
            h._dir.path().join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot2))),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let rejected = mock2
                    .lock()
                    .unwrap()
                    .events
                    .iter()
                    .any(|e| e == "scan_start_rejected_turned_off");
                if rejected {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect(
            "legacy !scan_completed migration must send activate:false and preserve H tombstone",
        );
        {
            let st = mock2.lock().unwrap();
            assert!(st.turned_off_tombstone);
            assert!(!st.scan_starts[0].activate);
            assert!(st.photo_uploads.is_empty());
        }
        handle2.shutdown(task2).await;
    }

    #[tokio::test]
    async fn production_worker_journal_wanted_paused_stops_step7_reads_and_uploads_then_resumes_retained_lease()
     {
        use solstone_folder_sync::photo_contract::{CollectionWantedItem, PhotoDeliveryMode};

        let bytes_1 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:00:00"), 10 * 1024);
        let bytes_2 = build_exif_jpeg_with_large_body(Some("2026:07:15 09:05:00"), 10 * 1024);
        let mtime_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            - 600_000;

        let h = setup_two_photo_worker(PhotoDeliveryMode::Preview512, &bytes_1, &bytes_2, mtime_ms)
            .await;

        // Enqueue a wanted lease for item_1, hold its first upload transiently so the lease
        // stays retained in pending_wanted, AND immediately have /wanted report paused:true, wanted:[]!
        {
            let mut st = h.mock.lock().unwrap();
            st.hold_upload_wanted_revisions
                .insert("wrev-pause-1".to_owned());
            st.wanted_queue.push(CollectionWantedItem {
                candidate_id: h.item_1.0.clone(),
                submitter_local_id: Some(h.item_1.0.clone()),
                relative_path: Some(h.item_1.1.clone()),
                wanted_revision: "wrev-pause-1".to_owned(),
                selection_revision: "srev-1".to_owned(),
                delivery_mode: PhotoDeliveryMode::Preview512,
                max_edge: Some(512),
                max_bytes: 2 * 1024 * 1024,
                captured_at: Some("2026-07-15T09:00:00Z".to_owned()),
                cloud_id: None,
                reason_kind: "keep".to_owned(),
                can_report_gone: true,
                lease_expires_at: None,
            });
        }

        // Wait until first upload attempt is held (lease retained in pending_wanted).
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !h.mock.lock().unwrap().held_upload_attempts.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(15)).await;
            }
        })
        .await
        .expect("first upload attempt must be held");

        // Now H pauses the folder (/wanted returns paused:true, wanted:[]) and stops holding uploads!
        let polls_when_paused = {
            let mut st = h.mock.lock().unwrap();
            st.hold_upload_wanted_revisions.clear();
            st.journal_paused = true;
            st.wanted_polls
        };

        // Wait for at least 1 wanted poll seeing paused:true so journal_paused latches, then
        // snapshot counters and assert ZERO further reads/preps/uploads across multiple polls!
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if h.mock.lock().unwrap().wanted_polls >= polls_when_paused + 2 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let snap_paused = h.counters.snapshot();
        let uploads_paused = h.mock.lock().unwrap().photo_uploads.len();
        let polls_mid = h.mock.lock().unwrap().wanted_polls;

        // Wait several more wanted polls while journal_paused=true -> ZERO reads, ZERO preps, ZERO uploads!
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if h.mock.lock().unwrap().wanted_polls >= polls_mid + 3 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let snap_still_paused = h.counters.snapshot();
        assert_eq!(
            snap_still_paused.preview_preparations, snap_paused.preview_preparations,
            "Step 7 must NOT prepare retained leases while /wanted reports paused:true"
        );
        assert_eq!(
            snap_still_paused.original_hashes, snap_paused.original_hashes,
            "Step 7 must NOT read/hash retained leases while /wanted reports paused:true"
        );
        assert_eq!(
            h.mock.lock().unwrap().photo_uploads.len(),
            uploads_paused,
            "Step 7 must NOT upload retained leases while /wanted reports paused:true"
        );

        // Now H unpauses (/wanted returns paused:false, wanted:[] — empty wanted proves the
        // RETAINED lease resumes without needing a fresh lease from the server!).
        h.mock.lock().unwrap().journal_paused = false;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if h.mock
                    .lock()
                    .unwrap()
                    .photo_uploads
                    .iter()
                    .any(|(_, _, m)| m.asset_id == h.item_1.0)
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("retained lease must resume and deliver once /wanted reports paused:false");

        h.handle.shutdown(h.task).await;
    }

    #[tokio::test]
    async fn production_worker_first_setup_clears_sent_fields_on_scan_start_ack_preserving_newer_h_edit()
     {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let folder = home.join("SetupRace");
        std::fs::create_dir_all(&folder).unwrap();
        let bytes = build_exif_jpeg_with_large_body(Some("2026:07:15 09:00:00"), 10 * 1024);
        std::fs::write(folder.join("a.jpg"), &bytes).unwrap();
        backdate_file(&folder.join("a.jpg"), 600);

        let (transport, mock) = MockPhotoJournal::new(true);
        // Simulate H editing interpretation -> Mixed and keep_originals -> false right after
        // scan/start succeeds and BEFORE configure arrives!
        mock.lock().unwrap().h_edit_after_scan_start = Some((FolderInterpretation::Mixed, false));

        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            home.join("state"),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot))),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let after_begin: FoldersDocument = serde_json::from_str(
            &handle
                .action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
        )
        .unwrap();
        let fid = after_begin.folders[0].id.clone();

        // Owner picks PersonalPhotoCollection + keep_originals=true before Confirm!
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::SetPhotoInterpretation {
                    id: fid.clone(),
                    interpretation: FolderInterpretation::PersonalPhotoCollection,
                })
                .unwrap(),
            )
            .await;
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                    id: fid.clone(),
                    enabled: true,
                })
                .unwrap(),
            )
            .await;
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: fid.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock.lock().unwrap().configures.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("bootstrap configure must run");

        {
            let st = mock.lock().unwrap();
            assert_eq!(st.scan_starts.len(), 1);
            assert!(!st.scan_starts[0].activate);
            assert_eq!(
                st.scan_starts[0].interpretation,
                Some(FolderInterpretation::PersonalPhotoCollection)
            );
            assert_eq!(st.scan_starts[0].keep_originals, Some(true));

            // Configure MUST NOT re-send interpretation or keep_originals after scan/start ACK!
            assert_eq!(st.configures.len(), 1);
            assert_eq!(
                st.configures[0].initial_range,
                Some(solstone_folder_sync::photo_contract::RangeSpec::none())
            );
            assert!(
                st.configures[0].interpretation.is_none(),
                "configure must not replay interpretation over newer H edit"
            );
            assert!(
                st.configures[0].keep_originals.is_none(),
                "configure must not replay keep_originals over newer H edit"
            );
            assert!(st.configures[0].paused.is_none());
            // H's newer edit (Mixed, keep_originals=false) MUST remain intact on the journal!
            let live = st.live_status_override.as_ref().unwrap();
            assert_eq!(live.interpretation, Some(FolderInterpretation::Mixed));
            assert!(!live.keep_originals);
        }

        // Wait for snapshot to publish H's newer values into FolderSummary!
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.folders[0].photo_interpretation == FolderInterpretation::Mixed
                    && !doc.folders[0].keep_originals
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("FolderSummary must reflect H's newer edit");

        handle.shutdown(task).await;
    }

    #[tokio::test]
    async fn production_worker_interrupted_scan_finish_preserves_device_originals_edit_via_configure()
     {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let folder = home.join("InterruptedFinish");
        std::fs::create_dir_all(&folder).unwrap();
        let bytes = build_exif_jpeg_with_large_body(Some("2026:07:15 09:00:00"), 10 * 1024);
        std::fs::write(folder.join("a.jpg"), &bytes).unwrap();
        backdate_file(&folder.join("a.jpg"), 600);

        let (transport, mock) = MockPhotoJournal::new(true);
        // First scan/start creates the collection (keep_originals=false), then scan/finish fails!
        mock.lock().unwrap().fail_next_scan_finish = true;

        let counter_slot: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let (handle, task, _wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            home.join("state"),
            home.to_owned(),
            home.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot))),
            cond_rx,
            ready_rx,
            fast_worker_timeouts(),
        );

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();

        let after_begin: FoldersDocument = serde_json::from_str(
            &handle
                .action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
        )
        .unwrap();
        let fid = after_begin.folders[0].id.clone();

        // Confirm with default keep_originals=false -> scan/start creates collection, scan/finish fails.
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: fid.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if mock
                    .lock()
                    .unwrap()
                    .events
                    .iter()
                    .any(|e| e == "scan_finish_interrupted")
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("first scan/finish interruption must occur");

        // While scan_completed == false on an existing journal collection, owner explicitly turns
        // keep_originals ON on the device and triggers retry!
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                    id: fid.clone(),
                    enabled: true,
                })
                .unwrap(),
            )
            .await;
        let _ = handle
            .action(
                &serde_json::to_string(&FolderActionRequest::Retry { id: fid.clone() }).unwrap(),
            )
            .await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock.lock().unwrap().configures.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("configure must run after retry scan/finish");

        {
            let st = mock.lock().unwrap();
            assert_eq!(st.scan_starts.len(), 2);
            assert!(
                st.scan_starts[0].keep_originals.is_none(),
                "fresh default keep_originals=false must be omitted on scan/start"
            );
            assert!(
                st.scan_starts[1].keep_originals.is_none(),
                "retry scan/start must omit keep_originals so it flows once via configure"
            );
            assert_eq!(st.configures.len(), 1);
            assert_eq!(
                st.configures[0].initial_range,
                Some(solstone_folder_sync::photo_contract::RangeSpec::none())
            );
            assert_eq!(
                st.configures[0].keep_originals,
                Some(true),
                "explicit device originals edit during scan_completed=false MUST be sent via configure"
            );
            assert!(
                st.live_status_override
                    .as_ref()
                    .is_some_and(|s| s.keep_originals),
                "journal live status must reflect keep_originals=true after configure"
            );
        }

        handle.shutdown(task).await;

        // Pass 2 (15.9 prior-journal behavior): scan/start applies Some(keep_originals)
        // unconditionally on EVERY scan/start; H edits keep_originals=true after interrupted
        // setup (NO device edit). Retry scan/start + configure MUST omit keep_originals so
        // H's choice survives on 15.9!
        let dir2 = tempfile::tempdir().unwrap();
        let home2 = dir2.path();
        let folder2 = home2.join("Prior159Interrupted");
        std::fs::create_dir_all(&folder2).unwrap();
        std::fs::write(folder2.join("b.jpg"), &bytes).unwrap();
        backdate_file(&folder2.join("b.jpg"), 600);
        let (transport2, mock2) = MockPhotoJournal::new(true);
        {
            let mut st = mock2.lock().unwrap();
            st.fail_next_scan_finish = true;
            st.legacy_15_9_unconditional_scan_originals = true;
            // H turns keep_originals=true right after first scan/start creates collection.
            st.h_edit_after_scan_start = Some((FolderInterpretation::Mixed, true));
        }
        let counter_slot2: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx2, cond_rx2) = watch::channel(HostReadConditions::default());
        let (_ready_tx2, ready_rx2) = watch::channel(true);
        let (handle2, task2, _wake2, _shutdown2) = start_inner_with_photo_edge(
            Arc::new(transport2),
            home2.join("state"),
            home2.to_owned(),
            home2.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot2))),
            cond_rx2,
            ready_rx2,
            fast_worker_timeouts(),
        );
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle2.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
        let begin2: FoldersDocument = serde_json::from_str(
            &handle2
                .action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder2.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
        )
        .unwrap();
        let fid2 = begin2.folders[0].id.clone();
        let _ = handle2
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: fid2.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if mock2
                    .lock()
                    .unwrap()
                    .events
                    .iter()
                    .any(|e| e == "scan_finish_interrupted")
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("15.9 pass scan/finish interruption must occur");
        // No device edit — retry directly!
        let _ = handle2
            .action(
                &serde_json::to_string(&FolderActionRequest::Retry { id: fid2.clone() }).unwrap(),
            )
            .await;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock2.lock().unwrap().configures.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("15.9 pass configure must run after retry");
        {
            let st2 = mock2.lock().unwrap();
            assert_eq!(st2.scan_starts.len(), 2);
            assert!(st2.scan_starts[0].keep_originals.is_none());
            assert!(st2.scan_starts[1].keep_originals.is_none());
            assert!(st2.scan_starts[1].interpretation.is_none());
            assert!(st2.scan_starts[1].facet.is_none());
            assert_eq!(st2.configures.len(), 1);
            assert!(st2.configures[0].keep_originals.is_none());
            assert!(st2.configures[0].interpretation.is_none());
            assert!(
                st2.live_status_override
                    .as_ref()
                    .is_some_and(|s| s.keep_originals),
                "H originals=true edit after interrupted setup must survive retry on 15.9"
            );
        }
        handle2.shutdown(task2).await;
    }

    #[tokio::test]
    async fn production_worker_atomic_initial_seed_lost_reply_on_15_9_and_never_arrived_reconcile()
    {
        let bytes = build_exif_jpeg_with_large_body(Some("2026:07:15 09:00:00"), 10 * 1024);

        // Pass 1 (15.9 lost reply): initial non-default keep_originals=true + facet="Work" is
        // applied by 15.9 journal, first reply drops, H switches keep_originals=false and
        // facet="Family". On retry, Step 2 POST .../status sees the existing collection so retry
        // scan/start omits keep_originals/facet/interpretation and H's choices survive on 15.9!
        let dir1 = tempfile::tempdir().unwrap();
        let home1 = dir1.path();
        let folder1 = home1.join("LostReply159");
        std::fs::create_dir_all(&folder1).unwrap();
        std::fs::write(folder1.join("a.jpg"), &bytes).unwrap();
        backdate_file(&folder1.join("a.jpg"), 600);
        let (transport1, mock1) = MockPhotoJournal::new(true);
        {
            let mut st = mock1.lock().unwrap();
            st.legacy_15_9_unconditional_scan_originals = true;
            st.report_never_set_up_when_uncreated = true;
            st.drop_next_scan_start_reply_after_apply = true;
            st.h_edit_after_scan_start =
                Some((FolderInterpretation::PersonalPhotoCollection, false));
            st.h_facet_after_scan_start = Some("Family".to_owned());
        }
        let counter_slot1: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx1, cond_rx1) = watch::channel(HostReadConditions::default());
        let (_ready_tx1, ready_rx1) = watch::channel(true);
        let (handle1, task1, _wake1, _shutdown1) = start_inner_with_photo_edge(
            Arc::new(transport1),
            home1.join("state"),
            home1.to_owned(),
            home1.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot1))),
            cond_rx1,
            ready_rx1,
            fast_worker_timeouts(),
        );
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle1.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
        let begin1: FoldersDocument = serde_json::from_str(
            &handle1
                .action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder1.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
        )
        .unwrap();
        let fid1 = begin1.folders[0].id.clone();
        // Pre-confirm non-default settings: PersonalPhotoCollection, keep_originals=true, facet="Work".
        let _ = handle1
            .action(
                &serde_json::to_string(&FolderActionRequest::SetPhotoInterpretation {
                    id: fid1.clone(),
                    interpretation: FolderInterpretation::PersonalPhotoCollection,
                })
                .unwrap(),
            )
            .await;
        let _ = handle1
            .action(
                &serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                    id: fid1.clone(),
                    enabled: true,
                })
                .unwrap(),
            )
            .await;
        let _ = handle1
            .action(
                &serde_json::to_string(&FolderActionRequest::SetFacet {
                    id: fid1.clone(),
                    facet: Some(FacetOption {
                        name: "Work".to_owned(),
                        title: "Work".to_owned(),
                        color: None,
                    }),
                })
                .unwrap(),
            )
            .await;
        let _ = handle1
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: fid1.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if mock1
                    .lock()
                    .unwrap()
                    .events
                    .iter()
                    .any(|e| e == "scan_start_reply_lost_after_apply")
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("first scan/start lost reply must occur");
        let _ = handle1
            .action(
                &serde_json::to_string(&FolderActionRequest::Retry { id: fid1.clone() }).unwrap(),
            )
            .await;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock1.lock().unwrap().configures.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("retry after lost reply must complete via status reconcile + scan + configure");
        {
            let st1 = mock1.lock().unwrap();
            assert_eq!(st1.scan_starts.len(), 2);
            assert_eq!(st1.scan_starts[0].keep_originals, Some(true));
            assert_eq!(st1.scan_starts[0].facet.as_deref(), Some("Work"));
            assert!(
                !st1.statuses.is_empty(),
                "lost-reply retry must reconcile via POST .../status"
            );
            assert!(st1.scan_starts[1].keep_originals.is_none());
            assert!(st1.scan_starts[1].facet.is_none());
            assert!(st1.scan_starts[1].interpretation.is_none());
            assert_eq!(st1.configures.len(), 1);
            assert_eq!(
                st1.configures[0].initial_range,
                Some(solstone_folder_sync::photo_contract::RangeSpec::none())
            );
            assert!(st1.configures[0].keep_originals.is_none());
            assert!(st1.configures[0].facet.is_none());
            assert!(st1.configures[0].interpretation.is_none());
            assert!(
                !st1.live_status_override.as_ref().unwrap().keep_originals,
                "H keep_originals=false after lost reply must survive 15.9 retry"
            );
            assert_eq!(
                st1.live_facet.as_deref(),
                Some("Family"),
                "H facet edit after lost reply must survive 15.9 retry"
            );
        }
        handle1.shutdown(task1).await;

        // Pass 2 (first scan/start never arrived): Step 2 POST .../status returns
        // ReadyToSetUp / "never_set_up" with interpretation: None -> safely re-arms
        // initial_seed_pending so retry scan/start delivers initial keep_originals=true + facet!
        let dir2 = tempfile::tempdir().unwrap();
        let home2 = dir2.path();
        let folder2 = home2.join("NeverArrived159");
        std::fs::create_dir_all(&folder2).unwrap();
        std::fs::write(folder2.join("b.jpg"), &bytes).unwrap();
        backdate_file(&folder2.join("b.jpg"), 600);
        let (transport2, mock2) = MockPhotoJournal::new(true);
        {
            let mut st = mock2.lock().unwrap();
            st.legacy_15_9_unconditional_scan_originals = true;
            st.report_never_set_up_when_uncreated = true;
            st.drop_next_scan_start_before_arrival = true;
        }
        let counter_slot2: Arc<Mutex<Option<Arc<PhotoIoCounters>>>> = Arc::new(Mutex::new(None));
        let (_cond_tx2, cond_rx2) = watch::channel(HostReadConditions::default());
        let (_ready_tx2, ready_rx2) = watch::channel(true);
        let (handle2, task2, _wake2, _shutdown2) = start_inner_with_photo_edge(
            Arc::new(transport2),
            home2.join("state"),
            home2.to_owned(),
            home2.join("intake"),
            Arc::new(SystemClock),
            Arc::new(OverlapContext::default),
            None,
            Some(test_preview_edge_factory(Arc::clone(&counter_slot2))),
            cond_rx2,
            ready_rx2,
            fast_worker_timeouts(),
        );
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle2.state_json()).unwrap();
                if doc.journal_lists_folder_photos == Some(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
        let begin2: FoldersDocument = serde_json::from_str(
            &handle2
                .action(
                    &serde_json::to_string(&FolderActionRequest::BeginSetup {
                        path: folder2.display().to_string(),
                        overlap: None,
                    })
                    .unwrap(),
                )
                .await,
        )
        .unwrap();
        let fid2 = begin2.folders[0].id.clone();
        let _ = handle2
            .action(
                &serde_json::to_string(&FolderActionRequest::SetPhotoInterpretation {
                    id: fid2.clone(),
                    interpretation: FolderInterpretation::PersonalPhotoCollection,
                })
                .unwrap(),
            )
            .await;
        let _ = handle2
            .action(
                &serde_json::to_string(&FolderActionRequest::SetKeepOriginals {
                    id: fid2.clone(),
                    enabled: true,
                })
                .unwrap(),
            )
            .await;
        let _ = handle2
            .action(
                &serde_json::to_string(&FolderActionRequest::SetFacet {
                    id: fid2.clone(),
                    facet: Some(FacetOption {
                        name: "Work".to_owned(),
                        title: "Work".to_owned(),
                        color: None,
                    }),
                })
                .unwrap(),
            )
            .await;
        let _ = handle2
            .action(
                &serde_json::to_string(&FolderActionRequest::Confirm {
                    id: fid2.clone(),
                    span: Span::All,
                })
                .unwrap(),
            )
            .await;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if mock2
                    .lock()
                    .unwrap()
                    .events
                    .iter()
                    .any(|e| e == "scan_start_dropped_before_arrival")
                {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("first scan/start drop before arrival must occur");
        let _ = handle2
            .action(
                &serde_json::to_string(&FolderActionRequest::Retry { id: fid2.clone() }).unwrap(),
            )
            .await;
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if !mock2.lock().unwrap().configures.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("retry after never_set_up must re-arm seed and complete");
        {
            let st2 = mock2.lock().unwrap();
            assert_eq!(st2.scan_starts.len(), 1);
            assert!(
                !st2.statuses.is_empty(),
                "never-arrived retry must reconcile via POST .../status"
            );
            assert_eq!(
                st2.scan_starts[0].interpretation,
                Some(FolderInterpretation::PersonalPhotoCollection)
            );
            assert_eq!(st2.scan_starts[0].keep_originals, Some(true));
            assert_eq!(st2.scan_starts[0].facet.as_deref(), Some("Work"));
            assert_eq!(st2.configures.len(), 1);
            assert_eq!(
                st2.configures[0].initial_range,
                Some(solstone_folder_sync::photo_contract::RangeSpec::none())
            );
            assert!(st2.configures[0].keep_originals.is_none());
            assert!(st2.configures[0].facet.is_none());
            assert!(st2.configures[0].interpretation.is_none());
            assert!(
                st2.live_status_override.as_ref().unwrap().keep_originals,
                "initial keep_originals=true must land after never_set_up reconciliation"
            );
            assert_eq!(
                st2.live_facet.as_deref(),
                Some("Work"),
                "initial facet must land after never_set_up reconciliation"
            );
        }
        handle2.shutdown(task2).await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn worker_clean_shutdown_flushes_deferred_inventory_through() {
        use solstone_vault::Clock;
        use std::sync::atomic::{AtomicI64, Ordering};

        struct StepClock(AtomicI64);
        impl Clock for StepClock {
            fn now_ms(&self) -> i64 {
                self.0.load(Ordering::Acquire)
            }
            fn offset_s_at(&self, _unix_ms: i64) -> i32 {
                0
            }
        }

        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let state_dir = home.join("state");
        let watched = home.join("EmptyWatched");
        std::fs::create_dir_all(&watched).unwrap();

        let t0: i64 = 1_798_500_000_000;
        let clock = Arc::new(StepClock(AtomicI64::new(t0)));
        let (transport, _mock) = MockPhotoJournal::new(false); // unpaired -> zero deliveries
        let (_cond_tx, cond_rx) = watch::channel(HostReadConditions::default());
        let (_ready_tx, ready_rx) = watch::channel(true);
        let timeouts = WorkerTimeouts {
            look_every: Duration::from_millis(50),
            ..fast_worker_timeouts()
        };
        let (handle, task, wake, _shutdown) = start_inner_with_photo_edge(
            Arc::new(transport),
            state_dir.clone(),
            home.to_path_buf(),
            home.join("intake"),
            Arc::clone(&clock) as Arc<dyn Clock>,
            Arc::new(OverlapContext::default),
            None,
            None,
            cond_rx,
            ready_rx,
            timeouts,
        );

        let begin_json = serde_json::to_string(&FolderActionRequest::BeginSetup {
            path: watched.display().to_string(),
            overlap: None,
        })
        .unwrap();
        let after_begin: FoldersDocument =
            serde_json::from_str(&handle.action(&begin_json).await).unwrap();
        let fid = after_begin.folders[0].id.clone();

        let confirm_json = serde_json::to_string(&FolderActionRequest::Confirm {
            id: fid.clone(),
            span: Span::Today,
        })
        .unwrap();
        let _ = handle.action(&confirm_json).await;

        let ledger_path = state_dir.join("ledger.json");
        let bytes_after_confirm = std::fs::read(&ledger_path).unwrap();

        // Advance clock by 15s (< 300s checkpoint), wake worker, and synchronize deterministically
        // until last_checked_ms reaches t0 + 15_000 via a round-trip snapshot/action.
        let t1 = t0 + 15_000;
        clock.0.store(t1, Ordering::Release);
        wake.nudge();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
                if doc.folders.first().and_then(|f| f.last_checked_ms) == Some(t1) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("idle walk at t1 must complete");
        // Round-trip command guarantees apply_walk_with_photo_probes finished before checking disk.
        let _ = handle.check_path(watched.display().to_string()).await;
        assert_eq!(
            std::fs::read(&ledger_path).unwrap(),
            bytes_after_confirm,
            "idle walk at +15s must not rewrite ledger.json on disk"
        );

        // Clean shutdown must flush the deferred in-memory Inventory::through (t1) to disk.
        handle.shutdown(task).await;
        assert_ne!(
            std::fs::read(&ledger_path).unwrap(),
            bytes_after_confirm,
            "clean shutdown must flush deferred Inventory::through to ledger.json"
        );

        // Reopen Engine at t1 + 5_000 and add a file whose modified_ms sits strictly in (t0, t1):
        // must be dated to t1 + 5_000 (proving t1 survived restart).
        let t2 = t1 + 5_000;
        clock.0.store(t2, Ordering::Release);
        let note_path = watched.join("arrived.md");
        std::fs::write(&note_path, b"# arrived\n").unwrap();
        let mtime = std::time::UNIX_EPOCH + Duration::from_millis((t0 + 5_000) as u64);
        std::fs::File::options()
            .write(true)
            .open(&note_path)
            .unwrap()
            .set_modified(mtime)
            .unwrap();

        let mut reopened = Engine::open(
            state_dir,
            home.to_path_buf(),
            Arc::clone(&clock) as Arc<dyn Clock>,
        );
        assert_eq!(reopened.folders()[0].inventory.through(), Some(t1));
        reopened.scan_all();
        let ev = reopened.folders()[0]
            .pending
            .iter()
            .find(|e| e.rel_path == "arrived.md")
            .expect("arrived.md must be queued");
        assert_eq!(ev.already_there, Some(false));
        assert_eq!(ev.event_ms, t2);
    }
}
