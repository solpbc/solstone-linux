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
    crate::private_file::atomic_write_bytes(path, data).map_err(|e| match e {
        crate::private_file::PrivateFileError::Io { kind, .. } => io::Error::from(kind),
        _ => io::Error::other(e),
    })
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
    for name in ["cache", "settings", "progress", "conflicts"] {
        let path = state.join("glow").join(name);
        if let Err(e) = fs::remove_file(path)
            && e.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!("Could not clear local scene state");
        }
    }
    let _ = sync(&state.join("glow"));
    if let Some(service) = SERVICE.get()
        && service.root == state.join("glow")
    {
        service.wake.notify_one();
    }
}

mod live;
pub use crate::audio::pulse::glow_devices;
use crate::{tray::TrayCommand, upload::UploadClient};
use serde::Deserialize;
use serde_json::json;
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
}
static SERVICE: OnceLock<Service> = OnceLock::new();

impl Service {
    fn peer(&self) -> Option<link::Peer> {
        link::Peer::current(&self.client, &self.root)
    }
}

impl Settings {
    fn persist(
        &self,
        root: &Path,
        fault: &dyn crate::private_file::DurableWriteFault,
    ) -> io::Result<()> {
        use crate::private_file::{PrivateFileError, atomic_write_bytes_with_fault};
        let path = root.join("settings");
        let bytes = serde_json::to_vec(self)?;
        match atomic_write_bytes_with_fault(&path, &bytes, fault) {
            Ok(()) => Ok(()),
            // The rename has already happened. Confirm durability before admitting input.
            Err(PrivateFileError::Io {
                target: "directory",
                operation: "fsync",
                ..
            }) => sync(root),
            Err(error) => Err(io::Error::other(error)),
        }
    }

    fn read(root: &Path, pair: &str) -> io::Result<Self> {
        match bounded(&root.join("settings"), 8192) {
            Ok(bytes) => {
                let saved: Self = serde_json::from_slice(&bytes)?;
                if saved.pair == pair {
                    return Ok(saved);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        Ok(Self {
            pair: pair.into(),
            garden: false,
            sensitivity: 3.0,
            microphone: None,
            guided: false,
        })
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
    let conflicts: std::collections::HashSet<String> = bounded(&root.join("conflicts"), 512 * 1024)
        .ok()
        .and_then(|data| serde_json::from_slice::<(String, Vec<String>)>(&data).ok())
        .filter(|(p, _)| p == pair)
        .map(|(_, ids)| ids.into_iter().collect())
        .unwrap_or_default();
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
        .filter(|id| !conflicts.contains(id))
        .count() as u64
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

pub(crate) fn action(request: &str) -> Option<String> {
    let s = SERVICE.get()?;
    let peer = s.peer()?;
    if !peer.active() {
        return None;
    }
    // Keep the settings row visible on read failure, but never substitute a device.
    let settings = Settings::read(&s.root, &peer.pair).ok();
    let ready = settings
        .as_ref()
        .is_some_and(|v| peer.scene(v.garden).is_some());
    match request {
        "available" if ready => Some("ok".into()),
        "retry" => {
            s.wake.notify_one();
            Some("ok".into())
        }
        "status" => Some(
            json!({
                "settings":settings,
                "ready":ready,
                "failed":settings.is_none() || s.failed.load(Ordering::Acquire),
                "full":s.full.load(Ordering::Acquire),
                "online":peer.online(),
                "conflict":!peer.conflicts().is_empty(),
                "storage":s.save_failed.load(Ordering::Acquire) || (s.root.join("live").exists() && !s.busy.load(Ordering::Acquire)),
            })
            .to_string(),
        ),
        "open" | "tray" if ready => {
            if s.busy.swap(true, Ordering::AcqRel) {
                return None;
            }
            if s.tx.send(TrayCommand::Glow).is_err() {
                s.busy.store(false, Ordering::Release);
                return None;
            }
            Some("ok".into())
        }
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
        let ok = matches!(result, Ok(Ok(())));
        finished(ok);
    }
}
pub(crate) fn finished(ok: bool) {
    if let Some(service) = SERVICE.get() {
        if ok {
            service.save_failed.store(false, Ordering::Release);
        }
        service.failed.store(!ok, Ordering::Release);
        service.busy.store(false, Ordering::Release);
    }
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
