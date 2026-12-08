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
pub mod note_diff;
mod structured_exports;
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
use solstone_folder_sync::photo_contract::{
    CollectionWantedItem, FolderPhotoConfigureRequest, WantedNonCopyStatus,
};
use solstone_folder_sync::photo_sync::{
    PhotoFolderState, PhotoMetadataProbeRequest, PhotoMetadataProbeResult, WantedPreparationOutcome,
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
        return Some(copy::f9(&bf.name, &group(done), &group(total)));
    }
    if !active.is_empty() && !doc.paired {
        return Some(copy::f12().to_owned());
    }
    let total_waiting: u64 = active.iter().map(|f| f.waiting).sum();
    if total_waiting > 0 && (doc.offline || doc.journal_lists == Some(false)) {
        return Some(copy::f11(&group(total_waiting)));
    }
    if !active.is_empty() && !paused.is_empty() {
        return Some(copy::f8(
            &group(active.len() as u64),
            &group(paused.len() as u64),
        ));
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
    IncludePhotoHistory {
        id: String,
        span: Span,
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

struct HandleInner {
    commands: mpsc::Sender<Command>,
    doc: Arc<Mutex<FoldersDocument>>,
    wake: Arc<Wake>,
    paused_tx: watch::Sender<bool>,
    shutdown_tx: watch::Sender<bool>,
}

impl FoldersHandle {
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
    let doc = Arc::new(Mutex::new(initial_doc));
    let (cmd_tx, cmd_rx) = mpsc::channel(32);
    let wake = Arc::new(Wake::default());
    let (paused_tx, paused_rx) = watch::channel(false);
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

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
    timeout: Duration,
) -> Result<Result<engine::WalkOutcome, ListingError>, IoBoundError> {
    let fs_ref = Arc::clone(fs_impl);
    let key = root.clone();
    io_gate
        .run(key, timeout, move |cancel| {
            fs_ref.walk(&root, &recents, &cancel)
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
    mut photo_state: PhotoFolderState,
    item: CollectionWantedItem,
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
            photo_state.prepare_wanted_upload(&*edge, &root, &item, allow_remote, folder_healthy)
        })
        .await
        .ok()
}

#[allow(clippy::too_many_arguments)]
async fn sync_folder_photos(
    state: &mut Option<Engine>,
    transport: &Arc<dyn FolderTransport>,
    doc_slot: &Arc<Mutex<FoldersDocument>>,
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
        if *shutdown_rx.borrow()
            || wake.restart_pending()
            || !commands.is_empty()
            || commands.is_closed()
        {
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
                PhotoRouteOutcome::Rejected { .. } => {}
            }
        }

        // 3. Initial, 0-item bootstrap, or restart full scan.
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
                        eng.hydrate_photo_collection(&id_hy, resp.collection);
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

        // 4. Flush pending owner configuration (interpretation, keep_originals, range, pause).
        let id_cfg = folder_id.clone();
        let cfg_req = folder_worker::with_state(state, move |eng| {
            eng.next_photo_configure(&id_cfg, paused_now)
        })
        .await
        .ok()
        .flatten()
        .flatten();
        if let Some(req) = cfg_req {
            match transport.photo_configure(req).await {
                PhotoRouteOutcome::Ok(status) => {
                    let id_ok = folder_id.clone();
                    let _ = folder_worker::with_state(state, move |eng| {
                        eng.mark_photo_configure_applied(&id_ok, status);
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
        let id_chg = folder_id.clone();
        let changes = folder_worker::with_state(state, move |eng| eng.next_photo_changes(&id_chg))
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut changes_ok = true;
        for chg in changes {
            if *shutdown_rx.borrow() || wake.restart_pending() {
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
                        eng.record_photo_wanted(&id_w, resp.collection, resp.wanted);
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
                    continue;
                }
            }
        }

        // 7. Prepare and deliver leased wanted items outside Engine lock.
        let cond_now = *conditions_rx.borrow();
        let id_prep = folder_id.clone();
        let prep_ctx = folder_worker::with_state(state, move |eng| {
            eng.photo_wanted_prep_context(&id_prep, paused_now, cond_now)
        })
        .await
        .ok()
        .flatten()
        .flatten();
        let Some((root, allow_remote, folder_healthy, ps_snapshot, items)) = prep_ctx else {
            continue;
        };
        for item in items {
            if *shutdown_rx.borrow()
                || wake.restart_pending()
                || *paused_rx.borrow()
                || !commands.is_empty()
                || commands.is_closed()
            {
                break;
            }
            let Some(prepared) = bounded_prepare_photo_wanted(
                io_gate,
                photo_edge,
                root.clone(),
                ps_snapshot.clone(),
                item.clone(),
                allow_remote,
                folder_healthy,
                PHOTO_PREPARE_TIMEOUT,
            )
            .await
            else {
                break;
            };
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
                    match transport
                        .upload_collection_photo(filename, bytes, meta_photo, captured_at)
                        .await
                    {
                        PhotoUploadOutcome::Receipt(ack) => {
                            let id_rcpt = folder_id.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.apply_photo_receipt_ack(&id_rcpt, &ack);
                            })
                            .await;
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
                            let cand_id = item.candidate_id.clone();
                            let wrev = item.wanted_revision.clone();
                            let _ = folder_worker::with_state(state, move |eng| {
                                eng.release_photo_wanted_not_wanted(&id_nw, &cand_id, &wrev);
                            })
                            .await;
                        }
                        PhotoUploadOutcome::Hold { .. } | PhotoUploadOutcome::StaleCapability => {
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
                        PhotoRouteOutcome::ScanBusy
                        | PhotoRouteOutcome::Transient
                        | PhotoRouteOutcome::ScanRestart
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
}

#[allow(clippy::too_many_arguments)]
async fn run_worker(
    engine: Engine,
    transport: Arc<dyn FolderTransport>,
    doc_slot: Arc<Mutex<FoldersDocument>>,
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
            let scan_inputs = folder_worker::with_state(&mut state, |eng| {
                (eng.active_scan_targets(), eng.load_recents())
            })
            .await
            .ok()
            .flatten();
            if let Some((targets, recents)) = scan_inputs {
                for (folder_id, root) in targets {
                    if *shutdown_rx.borrow() || wake.restart_pending() {
                        break;
                    }
                    match bounded_walk(&io_gate, &fs_impl, root, recents.clone(), timeouts.walk)
                        .await
                    {
                        Ok(Ok(walk)) => {
                            let paused_probe = *paused_rx.borrow();
                            let cond_probe = *conditions_rx.borrow();
                            let id_plan = folder_id.clone();
                            let walk_for_plan = walk.clone();
                            let probe_plan = folder_worker::with_state(&mut state, move |eng| {
                                eng.plan_photo_metadata_probes(
                                    &id_plan,
                                    &walk_for_plan,
                                    paused_probe,
                                    cond_probe,
                                )
                            })
                            .await
                            .ok()
                            .flatten()
                            .flatten();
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
                                eng.record_walk_timeout(&id_timeout);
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
                    let reply = folder_worker::deliver(&*transport, &delivery, None)
                        .await
                        .flatten();
                    if wake.restart_pending() {
                        break;
                    }
                    let outcome = reply.unwrap_or(DeliveryOutcome::Hold);
                    let held = matches!(outcome, DeliveryOutcome::Hold);
                    let _ = folder_worker::with_state(&mut state, move |eng| {
                        eng.record_outcome(&delivery, outcome);
                    })
                    .await;
                    if held || !commands.is_empty() || commands.is_closed() {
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
                            eng.folder_path(&id_lookup)
                                .map(|root| (root, eng.load_recents()))
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        let preview = if let Some((root, recents)) = target {
                            let walk = match bounded_walk(
                                &io_gate,
                                &fs_impl,
                                root,
                                recents,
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
                            eng.folder_path(&id_lookup)
                                .map(|root| (root, eng.load_recents()))
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        if let Some((root, recents)) = target {
                            match bounded_walk(&io_gate, &fs_impl, root, recents, timeouts.walk)
                                .await
                            {
                                Ok(Ok(walk)) => {
                                    let paused_probe = *paused_rx.borrow();
                                    let cond_probe = *conditions_rx.borrow();
                                    let id_plan = id.clone();
                                    let walk_for_plan = walk.clone();
                                    let probe_plan =
                                        folder_worker::with_state(&mut state, move |eng| {
                                            eng.plan_photo_metadata_probes(
                                                &id_plan,
                                                &walk_for_plan,
                                                paused_probe,
                                                cond_probe,
                                            )
                                        })
                                        .await
                                        .ok()
                                        .flatten()
                                        .flatten();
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
                                Ok(Err(_)) | Err(_) => {
                                    let id_timeout = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.record_walk_timeout(&id_timeout);
                                    })
                                    .await;
                                }
                            }
                        }
                    }
                    FolderActionRequest::Retry { id } => {
                        let id_lookup = id.clone();
                        let target = folder_worker::with_state(&mut state, move |eng| {
                            eng.folder_path(&id_lookup)
                                .map(|root| (root, eng.load_recents()))
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        if let Some((root, recents)) = target {
                            match bounded_walk(&io_gate, &fs_impl, root, recents, timeouts.walk)
                                .await
                            {
                                Ok(Ok(walk)) => {
                                    let paused_probe = *paused_rx.borrow();
                                    let cond_probe = *conditions_rx.borrow();
                                    let id_plan = id.clone();
                                    let walk_for_plan = walk.clone();
                                    let probe_plan =
                                        folder_worker::with_state(&mut state, move |eng| {
                                            eng.plan_photo_metadata_probes(
                                                &id_plan,
                                                &walk_for_plan,
                                                paused_probe,
                                                cond_probe,
                                            )
                                        })
                                        .await
                                        .ok()
                                        .flatten()
                                        .flatten();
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
                                    let id_apply = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.apply_walk(&id_apply, Err(walk_err));
                                    })
                                    .await;
                                }
                                Err(_) => {
                                    let id_timeout = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.record_walk_timeout(&id_timeout);
                                    })
                                    .await;
                                }
                            }
                        }
                        schedule.defer(Duration::ZERO);
                    }
                    FolderActionRequest::SetPhotoPath {
                        id,
                        enabled: true,
                        include_history: false,
                    } => {
                        let id_lookup = id.clone();
                        let target = folder_worker::with_state(&mut state, move |eng| {
                            eng.folder_path(&id_lookup)
                                .map(|root| (root, eng.load_recents()))
                        })
                        .await
                        .ok()
                        .flatten()
                        .flatten();
                        let extra_existing = if let Some((root, recents)) = target {
                            match bounded_walk(&io_gate, &fs_impl, root, recents, timeouts.walk)
                                .await
                            {
                                Ok(Ok(walk)) => walk
                                    .files
                                    .into_iter()
                                    .map(|f| (f.rel_path, f.inode))
                                    .collect(),
                                _ => Vec::new(),
                            }
                        } else {
                            Vec::new()
                        };
                        let id_set = id.clone();
                        let _ = folder_worker::with_state(&mut state, move |eng| {
                            eng.set_photo_path_with_existing(&id_set, true, false, extra_existing);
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
}

fn apply_action(engine: &mut Engine, req: FolderActionRequest) {
    match req {
        FolderActionRequest::SetKinds { id, kinds } => {
            engine.set_kinds(&id, kinds);
        }
        FolderActionRequest::SetReadMountContents { id, enabled } => {
            engine.set_read_mount_contents(&id, enabled);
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
        FolderActionRequest::IncludePhotoHistory { id, span } => {
            engine.include_photo_history(&id, span);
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
    doc_slot: &Arc<Mutex<FoldersDocument>>,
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
    let snap = folder_worker::with_state(state, move |eng| {
        eng.document_with_conditions(
            facets_owned,
            facets_state,
            computer_paused,
            paired,
            offline,
            journal_lists,
            conditions,
        )
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_else(|| FoldersDocument {
        v: 1,
        ..FoldersDocument::default()
    });
    *doc_slot.lock().unwrap_or_else(|p| p.into_inner()) = snap.clone();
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

        let doc: FoldersDocument = serde_json::from_str(&handle.state_json()).unwrap();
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
                            size_bytes: 16,
                            mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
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
                            size_bytes: 32,
                            mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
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
        // SOF0 64x48
        out.extend_from_slice(&[
            0xff, 0xc0, 0x00, 0x11, 8, 0x00, 48, 0x00, 64, 3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1,
        ]);
        // SOS + opaque scan body + EOI
        out.extend_from_slice(&[0xff, 0xda, 0x00, 0x0c, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);
        out.resize(out.len() + pad_bytes, 0x33);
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
        fail_next_upload_with_write_conflict: bool,
        next_upload_not_wanted: bool,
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
                let col = solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
                    device_cid: st.device_cid.clone(),
                    folder_id: req.folder_id.clone(),
                };
                st.scan_starts.push(req);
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
                let status = Self::make_status(&st.device_cid, &req.folder_id);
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
                let status = Self::make_status(&st.device_cid, &req.folder_id);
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
                let status = Self::make_status(&st.device_cid, &req.folder_id);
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
                if !st.folder_photos_supported {
                    return PhotoRouteOutcome::Disabled;
                }
                let col = solstone_folder_sync::photo_contract::PhotoCollectionRef::Folder {
                    device_cid: st.device_cid.clone(),
                    folder_id,
                };
                let wanted = std::mem::take(&mut st.wanted_queue);
                PhotoRouteOutcome::Ok(
                    solstone_folder_sync::photo_contract::FolderPhotoWantedResponse {
                        collection: col,
                        selection_revision: Some("srev-1".to_owned()),
                        backpressured: false,
                        paused: false,
                        range: None,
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
                let ack = solstone_folder_sync::photo_contract::PixelReceiptAck {
                    ack_kind: solstone_folder_sync::photo_contract::PIXEL_RECEIPT_ACK_KIND
                        .to_owned(),
                    collection: meta_photo.collection.clone(),
                    candidate_id: meta_photo.asset_id.clone(),
                    wanted_revision: meta_photo.wanted_revision.clone(),
                    rendition: solstone_folder_sync::photo_contract::RenditionIdentity {
                        rendition_kind: meta_photo.rendition_kind,
                        revision: None,
                        edit_id: None,
                        parent_original_sha256: None,
                        transform_reason: None,
                    },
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
                st.configures[0].range,
                Some(solstone_folder_sync::photo_contract::RangeSpec::none())
            );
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

        // Explicit history opt-in unlocks old_photo_renamed.jpg cleanly!
        let history_req = serde_json::to_string(&FolderActionRequest::IncludePhotoHistory {
            id: folder_id.clone(),
            span: Span::All,
        })
        .unwrap();
        let _ = handle.action(&history_req).await;

        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let done = {
                    let st = mock.lock().unwrap();
                    st.scan_batches.iter().any(|b| {
                        b.candidates
                            .iter()
                            .any(|c| c.relative_path == "old_photo_renamed.jpg")
                    }) && st.configures.iter().any(|c| {
                        c.widen_range
                            == Some(solstone_folder_sync::photo_contract::RangeSpec::all())
                    })
                };
                if done {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("explicit history opt-in must scan pre-existing photos and widen range");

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
            assert_eq!(st.configures[0].keep_originals, Some(true));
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
                        size_bytes: 50_000,
                        mtime_ns: i128::from(self.now_ms - 600_000) * 1_000_000,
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
}
