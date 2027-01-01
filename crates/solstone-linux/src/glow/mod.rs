// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Personal input. The daemon owns both the ordinary capture hold and the send queue.
mod link;
mod scene;
mod store;
pub(crate) mod visibility;

use serde::Serialize;
use std::{
    fs::{self, File},
    io,
    path::Path,
};

fn ensure(path: &Path) -> io::Result<()> {
    crate::private_file::ensure_private_directory(path).map_err(io::Error::other)
}
fn sync(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}
fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    link::invalidate_path(path);
    crate::private_file::invalidate_cached_regular(&SETTINGS_FILES, path);
    let result = crate::private_file::atomic_write_bytes(path, data).map_err(|e| match e {
        crate::private_file::PrivateFileError::Io { kind, .. } => io::Error::from(kind),
        _ => io::Error::other(e),
    });
    link::invalidate_path(path);
    crate::private_file::invalidate_cached_regular(&SETTINGS_FILES, path);
    result
}
fn save(path: &Path, value: &impl Serialize) -> io::Result<()> {
    write(path, &serde_json::to_vec(value)?)
}

fn bounded(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut buf = Vec::new();
    File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut buf)?;
    if buf.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(buf)
}

pub(crate) fn connected() {
    if let Some(service) = SERVICE.get() {
        service.wake.notify_one();
    }
}
pub(crate) fn forget(state: &Path) {
    let glow_dir = state.join("glow");
    for name in ["cache", "settings", "progress", "conflicts"] {
        let path = glow_dir.join(name);
        link::invalidate_path(&path);
        crate::private_file::invalidate_cached_regular(&SETTINGS_FILES, &path);
        if let Err(e) = fs::remove_file(&path)
            && e.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!("Could not clear local scene state");
        }
        link::invalidate_path(&path);
        crate::private_file::invalidate_cached_regular(&SETTINGS_FILES, &path);
    }
    let _ = sync(&glow_dir);
    if let Some(service) = SERVICE.get()
        && service.root == glow_dir
    {
        service.wake.notify_one();
    }
}

mod live;
pub use crate::audio::pulse::glow_devices;
use crate::{tray::TrayCommand, upload::UploadClient};
use serde::Deserialize;
use serde_json::json;
use solstone_i18n::{message, text};
use std::{
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};
use tokio::sync::Notify;

#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    pub pair: String,
    pub garden: bool,
    pub sensitivity: f32,
    pub microphone: Option<String>,
    pub guided: bool,
}

struct Service {
    root: PathBuf,
    client: Arc<UploadClient>,
    tx: mpsc::Sender<TrayCommand>,
    wake: Arc<Notify>,
    busy: AtomicBool,
    failed: AtomicBool,
    save_failed: AtomicBool,
    full: AtomicBool,
    /// Asked for from the tray, where no window shows what went wrong.
    from_tray: AtomicBool,
    /// What keeps glow from opening on this computer, once a start has failed.
    obstacle: std::sync::Mutex<Option<crate::windows::Obstacle>>,
    /// What was asked about the screen lock, once a start was refused because
    /// nothing answers. See `Observer::glow_lock_unseen`.
    lock_unseen: std::sync::Mutex<Option<String>>,
}
static SERVICE: OnceLock<Service> = OnceLock::new();

impl Service {
    fn peer(&self) -> Option<link::Peer> {
        link::Peer::current(&self.client, &self.root)
    }

    /// What the app's window shows for the same failure, in the same order.
    fn failure(&self) -> String {
        let obstacle = self.obstacle.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(notice) = obstacle.as_ref().and_then(crate::windows::Obstacle::notice) {
            return notice;
        }
        if self.full.load(Ordering::Acquire) {
            text!("linux.glow.state.savefailed.storagefull").to_owned()
        } else if self.save_failed.load(Ordering::Acquire) {
            text!("linux.glow.state.savefailed.generic").to_owned()
        } else if self.lock_unseen().is_some() {
            text!("linux.glow.state.nolock.notice").to_owned()
        } else {
            text!("linux.glow.state.openfailed").to_owned()
        }
    }

    fn lock_unseen(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.lock_unseen.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// What the glow page says about this computer, and whether it is about the
    /// screen lock.
    fn explanation(&self) -> (Option<String>, bool) {
        let window = self
            .obstacle
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .and_then(|obstacle| obstacle.explain(""));
        if window.is_some() {
            return (window, false);
        }
        let said = self.lock_unseen().as_ref().map(|report| {
            format!(
                "{}\n\n{}\n{report}",
                message!("linux.glow.state.nolock.explain", "url" => "support.solstone.app"),
                text!("linux.glow.state.nolock.details")
            )
        });
        let lock = said.is_some();
        (said, lock)
    }

    /// What the window reads.
    fn status(
        &self,
        settings: Option<Settings>,
        ready: bool,
        online: bool,
        conflict: bool,
    ) -> serde_json::Value {
        let (obstacle, lock) = self.explanation();
        json!({
            "settings":settings,
            "ready":ready,
            "busy":self.busy.load(Ordering::Acquire),
            "failed":settings.is_none() || self.failed.load(Ordering::Acquire),
            "obstacle":obstacle,
            "lock":lock,
            "full":self.full.load(Ordering::Acquire),
            "online":online,
            "conflict":conflict,
            "storage":self.save_failed.load(Ordering::Acquire) || (self.root.join("live").exists() && !self.busy.load(Ordering::Acquire)),
        })
    }

    /// Glow asked for, from the tray or the window. `None` when the app is
    /// going away.
    fn press(&self, from_tray: bool) -> Option<String> {
        // Already opening or open: this press didn't fail.
        if self.busy.swap(true, Ordering::AcqRel) {
            return Some("ok".into());
        }
        self.from_tray.store(from_tray, Ordering::Release);
        // What an earlier start said is over.
        self.failed.store(false, Ordering::Release);
        self.full.store(false, Ordering::Release);
        *self.obstacle.lock().unwrap_or_else(|p| p.into_inner()) = None;
        *self.lock_unseen() = None;
        if self.tx.send(TrayCommand::Glow).is_err() {
            self.busy.store(false, Ordering::Release);
            return None;
        }
        Some("ok".into())
    }

    fn settle(&self, ok: bool) {
        if ok {
            self.save_failed.store(false, Ordering::Release);
        }
        self.failed.store(!ok, Ordering::Release);
        if !ok && self.from_tray.load(Ordering::Acquire) {
            crate::tile_view::notify(self.failure());
        }
        self.busy.store(false, Ordering::Release);
    }

    /// Glow didn't start. The reason is set first, so the tray says it.
    fn refuse(&self, lock_unseen: Option<String>) {
        *self.lock_unseen() = lock_unseen;
        self.settle(false);
    }
}

const SETTINGS_LIMIT: usize = 8192;

static SETTINGS_FILES: std::sync::Mutex<crate::private_file::StampCache<Arc<Settings>>> =
    std::sync::Mutex::new(crate::private_file::StampCache::new());

impl Settings {
    fn persist(
        &self,
        root: &Path,
        fault: &dyn crate::private_file::DurableWriteFault,
    ) -> io::Result<()> {
        use crate::private_file::{
            PrivateFileError, atomic_write_bytes_with_fault, invalidate_cached_regular,
        };
        let path = root.join("settings");
        let bytes = serde_json::to_vec(self)?;
        invalidate_cached_regular(&SETTINGS_FILES, &path);
        let result = match atomic_write_bytes_with_fault(&path, &bytes, fault) {
            Ok(()) => Ok(()),
            // The rename has already happened. Confirm durability before admitting input.
            Err(PrivateFileError::Io {
                target: "directory",
                operation: "fsync",
                ..
            }) => sync(root),
            Err(error) => Err(io::Error::other(error)),
        };
        invalidate_cached_regular(&SETTINGS_FILES, &path);
        result
    }

    fn read(root: &Path, pair: &str) -> io::Result<Self> {
        use crate::private_file::{CachedRead, load_cached_regular};
        let path = root.join("settings");
        match load_cached_regular(&SETTINGS_FILES, &path, Some(SETTINGS_LIMIT), |bytes| {
            serde_json::from_slice::<Self>(bytes).ok().map(Arc::new)
        }) {
            CachedRead::Present(saved) if saved.pair == pair => Ok((*saved).clone()),
            CachedRead::Present(_) | CachedRead::Absent => Ok(Self {
                pair: pair.into(),
                garden: false,
                sensitivity: 3.0,
                microphone: None,
                guided: false,
            }),
            CachedRead::Unusable => Err(io::ErrorKind::InvalidData.into()),
        }
    }
}

pub(crate) fn start(
    runtime: &tokio::runtime::Runtime,
    state: PathBuf,
    client: Arc<UploadClient>,
    tx: mpsc::Sender<TrayCommand>,
) -> io::Result<()> {
    let root = state.join("glow");
    ensure(&root)?;
    for entry in fs::read_dir(&root)?.flatten() {
        if entry.file_name().to_string_lossy().starts_with("done-") {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    visibility::set(&root, false)?;
    let failed = store::recover(&root).is_err();
    let wake = Arc::new(Notify::new());
    // The pairing supervisor installs the saved capability asynchronously.
    if client.is_revoked() {
        forget(&state);
    }
    let service = Service {
        root: root.clone(),
        client: client.clone(),
        tx,
        wake: wake.clone(),
        busy: false.into(),
        failed: failed.into(),
        save_failed: failed.into(),
        full: false.into(),
        from_tray: false.into(),
        obstacle: None.into(),
        lock_unseen: None.into(),
    };
    if SERVICE.set(service).is_ok() {
        runtime.spawn(link::worker(client, root, wake));
    }
    Ok(())
}

pub(crate) fn sealed_waiting_in(root: &Path, pair: &str, active: bool) -> u64 {
    if !active {
        return 0;
    }
    let conflicts = link::conflicts_for_pair(root, pair);
    let conflict_set: Option<std::collections::HashSet<&str>> = conflicts
        .as_ref()
        .filter(|entry| !entry.1.is_empty())
        .map(|entry| entry.1.iter().map(String::as_str).collect());
    fs::read_dir(root)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            entry
                .file_name()
                .to_str()
                .and_then(|n| n.strip_prefix("ready-"))
                .map(str::to_owned)
        })
        .filter(|id| {
            !conflict_set
                .as_ref()
                .is_some_and(|set| set.contains(id.as_str()))
        })
        .count() as u64
}

/// Glow items are kept here that [`sealed_waiting`] leaves out, because the
/// journal doesn't take them yet.
pub(crate) fn holds_back() -> bool {
    let Some(service) = SERVICE.get() else {
        return false;
    };
    let Some(peer) = service.peer() else {
        return false;
    };
    !peer.active() && sealed_waiting_in(&service.root, &peer.pair, true) > 0
}

pub(crate) fn has_refused_in(root: &Path, pair: &str) -> bool {
    let Some(conflicts) = link::conflicts_for_pair(root, pair) else {
        return false;
    };
    if conflicts.1.is_empty() {
        return false;
    }
    let conflict_set: std::collections::HashSet<&str> =
        conflicts.1.iter().map(String::as_str).collect();
    fs::read_dir(root)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            entry
                .file_name()
                .to_str()
                .and_then(|n| n.strip_prefix("ready-"))
                .map(str::to_owned)
        })
        .any(|id| conflict_set.contains(id.as_str()))
}

/// Glow items on disk were refused as conflicts by the paired journal.
pub(crate) fn has_refused() -> bool {
    let Some(service) = SERVICE.get() else {
        return false;
    };
    let Some(peer) = service.peer() else {
        return false;
    };
    has_refused_in(&service.root, &peer.pair)
}

pub(crate) fn sealed_waiting() -> u64 {
    let Some(service) = SERVICE.get() else {
        return 0;
    };
    let Some(peer) = service.peer() else {
        return 0;
    };
    sealed_waiting_in(&service.root, &peer.pair, peer.active())
}

struct Availability {
    settings: Option<Settings>,
    ready: bool,
}

fn evaluate_availability_with(
    root: &Path,
    pair: &str,
    mut load_cache: impl FnMut(&Path, &str) -> Option<Arc<link::CachedGlow>>,
) -> Option<Availability> {
    let cached = load_cache(&root.join("cache"), pair)?;
    if !cached.is_active() {
        return None;
    }
    // Keep the settings row visible on read failure, but never substitute a device.
    let settings = Settings::read(root, pair).ok();
    let ready = settings.as_ref().is_some_and(|v| cached.is_ready(v.garden));
    Some(Availability { settings, ready })
}

pub(crate) fn available() -> bool {
    action("available").is_some()
}

pub(crate) fn action(request: &str) -> Option<String> {
    let s = SERVICE.get()?;
    let peer = s.peer()?;
    let Availability { settings, ready } =
        evaluate_availability_with(&s.root, &peer.pair, |_, _| peer.cached())?;
    let ready = ready && peer.valid();
    match request {
        "available" if ready => Some("ok".into()),
        "retry" => {
            s.wake.notify_one();
            Some("ok".into())
        }
        "status" => Some(
            s.status(settings, ready, peer.online(), !peer.conflicts().is_empty())
                .to_string(),
        ),
        "open" | "tray" if ready => s.press(request == "tray"),
        _ => {
            let mut new: Settings = serde_json::from_str(request).ok()?;
            if new.pair != peer.pair
                || request.len() > 8192
                || !(0.5..=8.0).contains(&new.sensitivity)
            {
                return None;
            }
            peer.update_settings(|current| {
                new.guided = current.guided;
                *current = new;
            })?;
            Some("ok".into())
        }
    }
}

pub(crate) struct Running {
    cancel: Arc<AtomicBool>,
    task: tokio::task::JoinHandle<io::Result<()>>,
    pub epoch: u64,
}
impl Running {
    pub(crate) fn launch(runtime: &tokio::runtime::Runtime, epoch: u64) -> Option<Self> {
        let service = SERVICE.get()?;
        let peer = service.peer()?;
        let settings = Settings::read(&service.root, &peer.pair).ok()?;
        // A previous acknowledgement may have failed after rename.
        if settings.guided {
            sync(&service.root).ok()?;
        }
        if store::recover(&service.root).is_err() {
            service.save_failed.store(true, Ordering::Release);
            return None;
        }
        let scene = peer.scene(settings.garden)?;
        visibility::set(&service.root, true).ok()?;
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let task = runtime.spawn(async move {
            let result = live::run(&service.root, peer, scene, settings, stop).await;
            visibility::set(&service.root, false)?;
            store::freeze(&service.root)?;
            service.wake.notify_one();
            result
        });
        Some(Self {
            cancel,
            task,
            epoch,
        })
    }
    pub(crate) fn done(&self) -> bool {
        self.task.is_finished()
    }
    pub(crate) fn finish(self, runtime: &tokio::runtime::Runtime) {
        self.cancel.store(true, Ordering::Release);
        let result = runtime.block_on(self.task);
        if let Some(service) = SERVICE.get() {
            service.full.store(
                matches!(&result,Ok(Err(e)) if e.kind()==io::ErrorKind::StorageFull),
                Ordering::Release,
            );
        }
        if matches!(&result, Ok(Err(e)) if e.kind() == io::ErrorKind::NotConnected) {
            // It never opened. The check reads the whole engine, so capture goes on
            // meanwhile, and glow says nothing until it knows why.
            runtime.spawn(async {
                let obstacle = tokio::task::spawn_blocking(crate::windows::tiles)
                    .await
                    .ok()
                    .and_then(Result::err);
                if let Some(service) = SERVICE.get() {
                    *service.obstacle.lock().unwrap_or_else(|p| p.into_inner()) = obstacle;
                }
                settled(false);
            });
            return;
        }
        let _entered = runtime.enter();
        settled(matches!(result, Ok(Ok(()))));
    }
}
/// Glow is over. Called on the runtime, where a notification is sent.
pub(crate) fn settled(ok: bool) {
    if let Some(service) = SERVICE.get() {
        service.settle(ok);
    }
}

/// Glow didn't start, with what is known about why. Called on the runtime.
pub(crate) fn refused(lock_unseen: Option<String>) {
    if let Some(service) = SERVICE.get() {
        service.refuse(lock_unseen);
    }
}

#[test]
fn a_refused_start_says_the_screen_lock_is_why_until_the_next_try() {
    let tmp = tempfile::tempdir().unwrap();
    let config = crate::config::Config {
        base_dir: tmp.path().join("data"),
        config_dir: tmp.path().join("config"),
        ..Default::default()
    };
    let (tx, rx) = mpsc::channel();
    let service = Service {
        root: tmp.path().join("glow"),
        client: Arc::new(UploadClient::new(
            &config,
            None::<crate::private_link::PrivateLinkCapability>,
            Arc::new(crate::run::SystemClock::new()),
        )),
        tx,
        wake: Arc::default(),
        busy: true.into(),
        failed: false.into(),
        save_failed: false.into(),
        full: false.into(),
        from_tray: false.into(),
        obstacle: None.into(),
        lock_unseen: None.into(),
    };
    let plain = text!("linux.glow.state.openfailed");
    let lock = text!("linux.glow.state.nolock.notice");

    // Nothing is known about why.
    service.refuse(None);
    assert_eq!(service.failure(), plain);
    assert_eq!(service.explanation(), (None, false));
    assert!(service.failed.load(Ordering::Acquire));
    assert!(!service.busy.load(Ordering::Acquire));

    service.refuse(Some("desktop: lxqt".into()));
    assert_eq!(service.failure(), lock);
    let status = service.status(None, true, true, false);
    assert_eq!(status["lock"], true);
    let said = status["obstacle"].as_str().unwrap();
    assert!(said.contains("support.solstone.app"), "{said}");
    assert!(
        said.ends_with("\n\ndetails for support:\ndesktop: lxqt"),
        "{said}"
    );

    // Storage trouble is still what the owner hears about.
    service.save_failed.store(true, Ordering::Release);
    assert_eq!(
        service.failure(),
        text!("linux.glow.state.savefailed.generic")
    );
    service.full.store(true, Ordering::Release);
    assert_eq!(
        service.failure(),
        text!("linux.glow.state.savefailed.storagefull")
    );
    service.save_failed.store(false, Ordering::Release);

    // The next press starts over.
    assert_eq!(service.press(false).as_deref(), Some("ok"));
    assert!(matches!(rx.try_recv(), Ok(TrayCommand::Glow)));
    assert_eq!(service.failure(), plain);
    let status = service.status(None, true, true, false);
    assert!(status["obstacle"].is_null(), "{status}");
    assert_eq!(status["lock"], false);
}

#[test]
fn glow_acknowledgement_confirms_rename_after_sync_fault() {
    use crate::private_file::{DurableWriteFault, DurableWriteStage};
    struct FailSync;
    impl DurableWriteFault for FailSync {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            if stage == DurableWriteStage::DirSync {
                return Err(io::Error::other("injected"));
            }
            Ok(())
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    let mut settings = Settings::read(tmp.path(), "pair").unwrap();
    settings.guided = true;
    settings.microphone = Some("chosen".into());
    settings.persist(tmp.path(), &FailSync).unwrap();
    let saved = Settings::read(tmp.path(), "pair").unwrap();
    assert!(saved.guided);
    assert_eq!(saved.microphone, settings.microphone);
}

#[test]
fn sealed_waiting_gates_on_active_and_excludes_pairing_matched_conflicts() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("ready-aaa")).unwrap();
    fs::create_dir_all(root.join("ready-bbb")).unwrap();
    fs::create_dir_all(root.join("open-ccc")).unwrap();
    fs::write(
        root.join("conflicts"),
        serde_json::to_vec(&("pair-1".to_owned(), vec!["aaa".to_owned()])).unwrap(),
    )
    .unwrap();
    // Inactive peer -> always 0.
    assert_eq!(sealed_waiting_in(root, "pair-1", false), 0);
    // Active peer for pair-1 excludes conflicted `ready-aaa` and unsealed `open-ccc`, counting only `ready-bbb`.
    assert_eq!(sealed_waiting_in(root, "pair-1", true), 1);
    // Different pairing does not inherit pair-1's conflicts.
    assert_eq!(sealed_waiting_in(root, "pair-2", true), 2);
}

#[test]
fn glow_cache_and_conflicts_stamp_caches_are_fail_closed_and_share_pair_mismatch_hits() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let tmp = tempfile::tempdir().unwrap();
    let state = tmp.path();
    let root = state.join("glow");
    fs::create_dir_all(root.join("ready-aaa")).unwrap();
    fs::create_dir_all(root.join("ready-bbb")).unwrap();
    let cache_path = root.join("cache");
    let conflicts_path = root.join("conflicts");

    // Absent files short-circuit with zero opens.
    assert!(link::cache_for_pair(&cache_path, "pair-1").is_none());
    assert_eq!(link::test_cache_open_count(&cache_path), 0);
    assert_eq!(sealed_waiting_in(&root, "pair-1", true), 2);
    assert_eq!(link::test_conflicts_open_count(&conflicts_path), 0);

    // First read opens once; repeat read and pair-mismatch query hit cache with zero disk reads.
    save(
        &cache_path,
        &json!({"pair": "pair-1", "active": true, "success": 1, "bundle": null}),
    )
    .unwrap();
    save(&conflicts_path, &("pair-1", vec!["aaa"])).unwrap();

    assert!(link::cache_for_pair(&cache_path, "pair-1").is_some_and(|cached| cached.is_active()));
    assert_eq!(link::test_cache_open_count(&cache_path), 1);
    assert!(link::cache_for_pair(&cache_path, "pair-1").is_some_and(|cached| cached.is_active()));
    assert_eq!(link::test_cache_open_count(&cache_path), 1);
    // Pair mismatch hits cache with zero extra opens without leaking pair-1 state.
    assert!(link::cache_for_pair(&cache_path, "pair-2").is_none());
    assert_eq!(link::test_cache_open_count(&cache_path), 1);

    assert_eq!(sealed_waiting_in(&root, "pair-1", true), 1);
    assert_eq!(link::test_conflicts_open_count(&conflicts_path), 1);
    assert_eq!(sealed_waiting_in(&root, "pair-1", true), 1);
    assert_eq!(link::test_conflicts_open_count(&conflicts_path), 1);
    assert_eq!(sealed_waiting_in(&root, "pair-2", true), 2);
    assert_eq!(link::test_conflicts_open_count(&conflicts_path), 1);

    // Atomic rewrite invalidates immediately.
    save(
        &cache_path,
        &json!({"pair": "pair-1", "active": false, "success": 2, "bundle": null}),
    )
    .unwrap();
    assert!(link::cache_for_pair(&cache_path, "pair-1").is_some_and(|cached| !cached.is_active()));
    assert_eq!(link::test_cache_open_count(&cache_path), 2);

    save(&conflicts_path, &("pair-1", vec!["aaa", "bbb"])).unwrap();
    assert_eq!(sealed_waiting_in(&root, "pair-1", true), 0);
    assert_eq!(link::test_conflicts_open_count(&conflicts_path), 2);

    // chmod 000 fails closed without serving stale entries.
    fs::set_permissions(&cache_path, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(link::cache_for_pair(&cache_path, "pair-1").is_none());
    fs::set_permissions(&cache_path, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(link::cache_for_pair(&cache_path, "pair-1").is_some());

    fs::set_permissions(&conflicts_path, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(link::conflicts_for_pair(&root, "pair-1").is_none());
    fs::set_permissions(&conflicts_path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(sealed_waiting_in(&root, "pair-1", true), 0);

    // glow::forget removes files and evicts cached entries with zero extra opens.
    let cache_opens_before_forget = link::test_cache_open_count(&cache_path);
    let conflict_opens_before_forget = link::test_conflicts_open_count(&conflicts_path);
    forget(state);
    assert!(link::cache_for_pair(&cache_path, "pair-1").is_none());
    assert_eq!(
        link::test_cache_open_count(&cache_path),
        cache_opens_before_forget
    );
    assert_eq!(sealed_waiting_in(&root, "pair-1", true), 2);
    assert_eq!(
        link::test_conflicts_open_count(&conflicts_path),
        conflict_opens_before_forget
    );

    // Symlink swap fails closed without following the link or opening the target.
    let target = state.join("real-cache");
    fs::write(
        &target,
        serde_json::to_vec(
            &json!({"pair": "pair-1", "active": true, "success": 1, "bundle": null}),
        )
        .unwrap(),
    )
    .unwrap();
    symlink(&target, &cache_path).unwrap();
    assert!(link::cache_for_pair(&cache_path, "pair-1").is_none());
    assert_eq!(
        link::test_cache_open_count(&cache_path),
        cache_opens_before_forget
    );
    fs::remove_file(&cache_path).unwrap();

    // Corrupt and oversize files fail closed and are never cached.
    fs::write(&cache_path, b"{corrupt").unwrap();
    assert!(link::cache_for_pair(&cache_path, "pair-1").is_none());
    fs::write(&conflicts_path, vec![b'x'; 512 * 1024 + 1]).unwrap();
    assert!(link::conflicts_for_pair(&root, "pair-1").is_none());

    // Settings stamp cache hits on repeat and pair-mismatch reads, and fails closed on corrupt/symlink.
    let settings_path = root.join("settings");
    assert!(Settings::read(&root, "pair-1").is_ok());
    assert_eq!(
        crate::private_file::test_cached_open_count(&SETTINGS_FILES, &settings_path),
        0
    );
    let mut settings = Settings::read(&root, "pair-1").unwrap();
    settings.garden = true;
    settings
        .persist(&root, &crate::private_file::NoWriteFault)
        .unwrap();
    assert!(Settings::read(&root, "pair-1").unwrap().garden);
    assert_eq!(
        crate::private_file::test_cached_open_count(&SETTINGS_FILES, &settings_path),
        1
    );
    assert!(Settings::read(&root, "pair-1").unwrap().garden);
    assert!(!Settings::read(&root, "pair-2").unwrap().garden);
    assert_eq!(
        crate::private_file::test_cached_open_count(&SETTINGS_FILES, &settings_path),
        1
    );
    fs::write(&settings_path, b"{bad").unwrap();
    assert!(Settings::read(&root, "pair-1").is_err());
    fs::remove_file(&settings_path).unwrap();
    symlink(&target, &settings_path).unwrap();
    assert!(Settings::read(&root, "pair-1").is_err());
}

#[test]
fn glow_availability_helper_performs_a_single_cache_lookup() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    save(
        &root.join("cache"),
        &json!({"pair": "pair-1", "active": true, "success": 1, "bundle": null}),
    )
    .unwrap();

    let mut lookups = 0usize;
    let avail = evaluate_availability_with(root, "pair-1", |path, pair| {
        lookups += 1;
        link::cache_for_pair(path, pair)
    });
    assert_eq!(lookups, 1);
    let avail = avail.expect("active cache returns availability");
    assert!(avail.settings.is_some());
    assert!(!avail.ready);

    // Inactive cache also performs exactly one lookup and short-circuits before settings.
    save(
        &root.join("cache"),
        &json!({"pair": "pair-1", "active": false, "success": 1, "bundle": null}),
    )
    .unwrap();
    let mut inactive_lookups = 0usize;
    assert!(
        evaluate_availability_with(root, "pair-1", |path, pair| {
            inactive_lookups += 1;
            link::cache_for_pair(path, pair)
        })
        .is_none()
    );
    assert_eq!(inactive_lookups, 1);
}

#[test]
fn glow_has_refused_requires_conflict_for_pair_and_ready_dir_on_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let state = tmp.path();
    let root = state.join("glow");
    fs::create_dir_all(root.join("ready-aaa")).unwrap();
    assert!(!has_refused_in(&root, "pair-1"));

    save(&root.join("conflicts"), &("pair-1", vec!["aaa"])).unwrap();
    assert!(has_refused_in(&root, "pair-1"));
    assert!(!has_refused_in(&root, "pair-2"));

    // Removing the conflicted ready-<id> directory clears refused immediately.
    fs::remove_dir_all(root.join("ready-aaa")).unwrap();
    assert!(!has_refused_in(&root, "pair-1"));

    // A stale conflict list with no matching ready-<id> dir stays false.
    fs::create_dir_all(root.join("ready-bbb")).unwrap();
    assert!(!has_refused_in(&root, "pair-1"));

    // Adding the conflicted dir back makes it true again; forget clears it.
    fs::create_dir_all(root.join("ready-aaa")).unwrap();
    assert!(has_refused_in(&root, "pair-1"));
    forget(state);
    assert!(!has_refused_in(&root, "pair-1"));
}
