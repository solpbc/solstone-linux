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
pub use types::{
    ActivityVerb, BackfillEstimate, DeliveryMode, EstimateItem, FacetOption, FacetsAvailability,
    FileKind, FolderAttention, FolderKinds, FolderMode, FolderSummary, FoldersDocument,
    MountHoldReason, OverlapTarget, PathCheckResult, PlatformMetadata, PreviewSummary,
    SupportedList, decode_document,
};
pub use wire::{CAPABILITY, FolderTransport, SOURCE};

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use solstone_folder_sync::files::ListingError;
use solstone_folder_sync::worker::{
    self as folder_worker, CapabilityCache, CheckSchedule, Event, Wake,
};
use solstone_vault::SystemClock;
use tokio::sync::{mpsc, oneshot, watch};

use crate::screenshots::Span;
use crate::shell_model::StateWord;
use crate::upload::UploadClient;

use self::local::{FileCheck, FolderFs, FolderIoGate, IoBoundError, SystemFolderFs};

const LOOK_EVERY: Duration = Duration::from_secs(5);
const CAPABILITY_RETRY: Duration = Duration::from_secs(60);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const WALK_TIMEOUT: Duration = Duration::from_secs(15);
const MOUNT_READ_FILE_TIMEOUT: Duration = Duration::from_secs(10);
const CHECK_FILE_TIMEOUT: Duration = Duration::from_secs(5);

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
    let (handle, task, wake, shutdown_rx) = start_inner(
        transport,
        state_dir,
        home,
        intake_state_dir,
        clock,
        overlap_provider,
        Arc::new(SystemFolderFs),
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
    let (handle, task, _wake, _shutdown_rx) = start_inner(
        transport,
        state_dir,
        home,
        intake_state_dir,
        clock,
        overlap_provider,
        Arc::new(SystemFolderFs),
        cond_rx,
        ready_rx,
        WorkerTimeouts::default(),
    );
    (handle, Some(task))
}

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
    let mut engine = Engine::open(state_dir, home, clock);
    let intake_dir = intake_state_dir;
    engine.set_intake_hook(Arc::new(move |id| {
        crate::source_intake::add_folder_item(&intake_dir, id);
    }));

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
    timeouts: WorkerTimeouts,
) {
    let mut state = Some(engine);
    let mut cap_cache = CapabilityCache::default();
    let mut schedule = CheckSchedule::default();
    let mut facets: Vec<FacetOption> = Vec::new();
    let mut facets_state = FacetsAvailability::Unpaired;
    let mut supported_until = None;
    let io_gate = FolderIoGate::default();
    let mut last_conditions = *conditions_rx.borrow();
    let mut last_paused = *paused_rx.borrow();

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
            supported_until = None;
            facets.clear();
            let _ = folder_worker::with_state(&mut state, |eng| eng.restart_setup()).await;
        }

        if schedule.due() {
            let paired = transport.is_paired();
            let listed = if paired {
                let listed = cap_cache.check(&*transport, CAPABILITY_RETRY).await;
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
                        Ok(walk_res) => {
                            let id_apply = folder_id.clone();
                            let _ = folder_worker::with_state(&mut state, move |eng| {
                                eng.apply_walk(&id_apply, walk_res);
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
                                    let id_confirm = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        let _ =
                                            eng.confirm_folder_from_walk(&id_confirm, span, walk);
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
                                Ok(walk_res) => {
                                    let id_apply = id.clone();
                                    let _ = folder_worker::with_state(&mut state, move |eng| {
                                        eng.apply_walk(&id_apply, walk_res);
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
}
