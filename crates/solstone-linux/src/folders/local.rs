// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Bind an inventory or content read to an object below the chosen directory,
//! inspect Linux mount identity without opening file data, and bound blocking
//! mount operations so a stalled filesystem cannot strand the folder worker.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustix::fs::{AtFlags, CWD, Mode, OFlags, ResolveFlags, StatxFlags, openat2, statx};
use rustix::io::Errno;
use sha2::{Digest, Sha256};
use solstone_folder_sync::files::ListingError;

use crate::screenshots::proof::Recents;

use super::engine::{WalkOutcome, walk_folder_system};
use super::metadata::system_time_ms;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) fn object(root: &Path, relative: &Path) -> io::Result<File> {
    let flags = OFlags::CLOEXEC | OFlags::PATH;
    // The picker stores a canonical path. Refuse if the root or any ancestor
    // has since been replaced by a symbolic link.
    let dir = openat2(
        CWD,
        root,
        flags | OFlags::DIRECTORY,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?;
    let resolve = ResolveFlags::BENEATH | ResolveFlags::NO_MAGICLINKS;
    let fd = match openat2(&dir, relative, flags, Mode::empty(), resolve) {
        Ok(fd) => fd,
        Err(Errno::XDEV) => {
            // Absolute symlinks pointing inside the folder are supported too.
            let canonical = root.join(relative).canonicalize()?;
            let within = canonical
                .strip_prefix(root)
                .map_err(|_| io::Error::from(Errno::XDEV))?;
            openat2(&dir, within, flags, Mode::empty(), resolve)?
        }
        Err(err) => return Err(err.into()),
    };
    Ok(File::from(fd))
}

// Linux UAPI filesystem magic values. Local disk filesystems and kernel
// NFS/SMB expose file data directly. Unknown and userspace filesystems
// (such as FUSE mounts for rclone, gvfs, sshfs, or onedriver) can fetch
// cloud data on open, so contents are read only on the owner's choice.
pub(crate) fn supports_content(magic: u32) -> bool {
    matches!(
        magic,
        0xef53 | 0x9123683e | 0x58465342 | 0xf2f52010 | 0x3434 | // ext, btrfs, XFS, F2FS, NILFS
        0x2fc12fc1 | 0x52654973 | 0x3153464a | 0x5346544e | // ZFS, ReiserFS, JFS, NTFS
        0x4d44 | 0x2011bab0 | 0x9660 | 0x15013346 | // FAT, exFAT, ISO, UDF
        0x01021994 | 0x858458f6 | 0x794c7630 | 0x73717368 | 0xe0f5e1e2 | // tmpfs, ramfs, overlay, squashfs, EROFS
        0x6969 | 0x517b | 0xff534d42 | 0xfe534d42 // kernel NFS, SMB, CIFS, SMB2
    )
}

pub(crate) fn fs_type(file: &File) -> Option<u32> {
    rustix::fs::fstatfs(file).ok().map(|fs| fs.f_type as u32)
}

pub(crate) fn content_available(file: &File) -> bool {
    fs_type(file).is_some_and(supports_content)
}

fn dir_mount_id(file: &File) -> Option<u64> {
    let stx = statx(file, "", AtFlags::EMPTY_PATH, StatxFlags::MNT_ID).ok()?;
    (stx.stx_mask & StatxFlags::MNT_ID.bits() != 0).then_some(stx.stx_mnt_id)
}

/// Whether `dir_fd` sits on a different mount than its parent directory.
/// Uses `O_PATH` + `fstat`/`statx` only, so it never reads file data.
pub(crate) fn is_mountpoint(dir: &Path, dir_fd: &File) -> bool {
    let Some(parent) = dir.parent() else {
        return false;
    };
    if parent == dir {
        return false;
    }
    let Ok(parent_fd) = openat2(
        CWD,
        parent,
        OFlags::CLOEXEC | OFlags::PATH | OFlags::DIRECTORY,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    ) else {
        return false;
    };
    let parent_file = File::from(parent_fd);
    let Ok(dir_meta) = dir_fd.metadata() else {
        return false;
    };
    let Ok(parent_meta) = parent_file.metadata() else {
        return false;
    };
    if dir_meta.dev() != parent_meta.dev() {
        return true;
    }
    matches!(
        (dir_mount_id(dir_fd), dir_mount_id(&parent_file)),
        (Some(a), Some(b)) if a != b
    )
}

/// Whether `child_fd` sits on a different mount than its already-opened parent.
pub(crate) fn is_submount(
    parent_fd: &File,
    parent_dev: u64,
    child_fd: &File,
    child_dev: u64,
) -> bool {
    if child_dev != parent_dev {
        return true;
    }
    matches!(
        (dir_mount_id(parent_fd), dir_mount_id(child_fd)),
        (Some(a), Some(b)) if a != b
    )
}

pub(super) fn fd_path(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

struct HashingWriter<'a, W> {
    dest: &'a mut W,
    hasher: Sha256,
}

impl<W: Write> Write for HashingWriter<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.dest.write(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.dest.flush()
    }
}

fn copy_file_inner(
    root: &Path,
    relative: &Path,
    limit: u64,
    allow_remote: bool,
    cancel: Option<&AtomicBool>,
    dest: &mut impl Write,
) -> io::Result<(u64, String, i128)> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "folder read cancelled",
        ));
    }
    let handle = object(root, relative)?;
    let before = handle.metadata()?;
    if (!allow_remote && !content_available(&handle)) || !before.is_file() || before.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "folder file exceeds the read limit or is not regular",
        ));
    }
    let mut file = File::open(fd_path(&handle))?.take(limit.saturating_add(1));
    let mut writer = HashingWriter {
        dest,
        hasher: Sha256::new(),
    };
    let mut buf = [0u8; 64 * 1024];
    let mut count = 0u64;
    loop {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "folder read cancelled",
            ));
        }
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        count = count.saturating_add(n as u64);
    }
    let after = handle.metadata()?;
    let modified = before.modified()?;
    if count != before.len() || count != after.len() || modified != after.modified()? {
        return Err(io::Error::other("folder file changed during the read"));
    }
    let mtime_ns = i128::from(system_time_ms(modified)) * 1_000_000;
    let hash = format!("{:x}", writer.hasher.finalize());
    Ok((count, hash, mtime_ns))
}

pub(crate) fn copy_file(
    root: &Path,
    relative: &Path,
    limit: u64,
    dest: &mut impl Write,
) -> io::Result<()> {
    copy_file_inner(root, relative, limit, false, None, dest).map(|_| ())
}

pub(super) fn read_file(root: &Path, relative: &str, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    copy_file(root, Path::new(relative), limit, &mut bytes)?;
    Ok(bytes)
}

pub(super) fn hash_file(root: &Path, relative: &str, limit: u64) -> io::Result<String> {
    let mut sink = io::sink();
    let (_, hash, _) = copy_file_inner(root, Path::new(relative), limit, false, None, &mut sink)?;
    Ok(hash)
}

/// Verified metadata and hash produced by reading a non-local file once into
/// the folder's private local staging directory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StagedRead {
    pub size_bytes: u64,
    pub mtime_ns: i128,
    pub content_hash: String,
    pub is_gnome_screenshot: bool,
}

/// Read a non-local file once into `dest` (atomically via a private sibling
/// temp file), hashing it in a single pass and checking the PNG screenshot
/// mark on the local staged copy rather than reading the mount a second time.
pub(crate) fn stage_remote_file(
    root: &Path,
    rel_path: &str,
    limit: u64,
    dest: &Path,
    cancel: &AtomicBool,
) -> io::Result<StagedRead> {
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "folder read cancelled",
        ));
    }
    let parent = dest
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing staging parent"))?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true).mode(0o700);
    builder.create(parent)?;
    if let Some(stage_root) = parent.parent() {
        let _ = fs::set_permissions(stage_root, fs::Permissions::from_mode(0o700));
    }
    let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".stage-{}-{seq}.tmp", std::process::id()));
    let mut tmp = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp_path)?;

    let res = copy_file_inner(
        root,
        Path::new(rel_path),
        limit,
        true,
        Some(cancel),
        &mut tmp,
    );
    drop(tmp);
    let (size_bytes, content_hash, mtime_ns) = match res {
        Ok(ok) => ok,
        Err(err) => {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }
    };
    if cancel.load(Ordering::Relaxed) {
        let _ = fs::remove_file(&tmp_path);
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "folder read cancelled before publish",
        ));
    }
    if let Err(err) = fs::rename(&tmp_path, dest) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    let is_gnome_screenshot = Path::new(rel_path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        && crate::screenshots::proof::file_has_gnome_mark(dest).unwrap_or(false);
    Ok(StagedRead {
        size_bytes,
        mtime_ns,
        content_hash,
        is_gnome_screenshot,
    })
}

/// Result of a metadata-only pre-delivery existence check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileCheck {
    File { resident: bool },
    Missing,
    Unavailable,
}

/// Filesystem operations performed outside the engine lock so a stalled mount
/// can time out cleanly without stranding worker state.
pub trait FolderFs: Send + Sync + 'static {
    fn probe_path(&self, raw_path: &Path) -> Option<PathBuf>;
    fn walk(
        &self,
        root: &Path,
        recents: &Recents,
        cancel: &AtomicBool,
    ) -> Result<WalkOutcome, ListingError>;
    fn stage_remote_file(
        &self,
        root: &Path,
        rel_path: &str,
        limit: u64,
        dest: &Path,
        cancel: &AtomicBool,
    ) -> io::Result<StagedRead>;
    fn check_file(&self, root: &Path, rel_path: &str) -> FileCheck;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemFolderFs;

impl FolderFs for SystemFolderFs {
    fn probe_path(&self, raw_path: &Path) -> Option<PathBuf> {
        if !raw_path.is_dir() || fs::read_dir(raw_path).is_err() {
            return None;
        }
        Some(super::classify::normalize_path(raw_path))
    }

    fn walk(
        &self,
        root: &Path,
        recents: &Recents,
        cancel: &AtomicBool,
    ) -> Result<WalkOutcome, ListingError> {
        walk_folder_system(root, recents, cancel)
    }

    fn stage_remote_file(
        &self,
        root: &Path,
        rel_path: &str,
        limit: u64,
        dest: &Path,
        cancel: &AtomicBool,
    ) -> io::Result<StagedRead> {
        stage_remote_file(root, rel_path, limit, dest, cancel)
    }

    fn check_file(&self, root: &Path, rel_path: &str) -> FileCheck {
        match object(root, Path::new(rel_path))
            .and_then(|fd| Ok((fd.metadata()?, content_available(&fd))))
        {
            Ok((meta, resident)) if meta.is_file() => FileCheck::File { resident },
            Ok(_) => FileCheck::Missing,
            Err(err) if err.kind() == io::ErrorKind::NotFound => FileCheck::Missing,
            Err(_) => FileCheck::Unavailable,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IoBoundError {
    /// A previous call on this folder root is still blocked in the OS, or the
    /// global in-flight cap was reached.
    Busy,
    /// The call did not finish within its timeout; the single worker thread
    /// remains tracked until the OS unblocks it.
    Timeout,
    /// The dedicated I/O thread failed to start or panicked.
    Failed,
}

/// Bounds blocking folder filesystem calls on dedicated OS threads (outside
/// Tokio's blocking pool) with at most one in-flight call per folder root.
#[derive(Clone, Debug)]
pub struct FolderIoGate {
    in_flight: Arc<Mutex<HashSet<PathBuf>>>,
    max_in_flight: usize,
}

impl Default for FolderIoGate {
    fn default() -> Self {
        Self::new(8)
    }
}

struct InFlightGuard {
    in_flight: Arc<Mutex<HashSet<PathBuf>>>,
    key: PathBuf,
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.in_flight
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.key);
    }
}

impl FolderIoGate {
    #[must_use]
    pub fn new(max_in_flight: usize) -> Self {
        Self {
            in_flight: Arc::new(Mutex::new(HashSet::new())),
            max_in_flight: max_in_flight.max(1),
        }
    }

    pub async fn run<T: Send + 'static>(
        &self,
        key: PathBuf,
        timeout: Duration,
        op: impl FnOnce(Arc<AtomicBool>) -> T + Send + 'static,
    ) -> Result<T, IoBoundError> {
        {
            let mut set = self.in_flight.lock().unwrap_or_else(|p| p.into_inner());
            if set.contains(&key) || set.len() >= self.max_in_flight {
                return Err(IoBoundError::Busy);
            }
            set.insert(key.clone());
        }
        let guard = InFlightGuard {
            in_flight: Arc::clone(&self.in_flight),
            key,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let (tx, rx) = tokio::sync::oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("solstone-folder-io".into())
            .spawn(move || {
                let value = op(cancel_worker);
                // A caller receiving the result may immediately start I/O on the same root.
                drop(guard);
                let _ = tx.send(value);
            });
        if spawned.is_err() {
            return Err(IoBoundError::Failed);
        }
        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(_)) => Err(IoBoundError::Failed),
            Err(_) => {
                cancel.store(true, Ordering::Relaxed);
                Err(IoBoundError::Timeout)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_and_fuse_mounts_use_only_attributes() {
        assert!(!supports_content(0x65735546));
        assert!(!supports_content(0x1234));
        assert!(supports_content(0x6969));
        assert!(supports_content(0xff534d42));
    }

    #[test]
    fn reads_in_folder_aliases_and_obeys_the_byte_limit() {
        let root = tempfile::tempdir().unwrap();
        let note = root.path().join("note");
        std::fs::write(&note, "hello").unwrap();
        std::os::unix::fs::symlink(&note, root.path().join("alias")).unwrap();
        assert_eq!(read_file(root.path(), "alias", 5).unwrap(), b"hello");
        assert!(read_file(root.path(), "alias", 4).is_err());
        assert!(read_file(root.path(), ".", 5).is_err());
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn completed_io_releases_the_folder_before_waking_its_caller() {
        use std::sync::mpsc;
        use std::task::{Context, Wake, Waker};

        struct CheckSlot {
            gate: FolderIoGate,
            free: mpsc::Sender<bool>,
        }

        impl Wake for CheckSlot {
            fn wake(self: Arc<Self>) {
                let _ = self
                    .free
                    .send(self.gate.in_flight.lock().unwrap().is_empty());
            }
        }

        let gate = FolderIoGate::new(1);
        let (release, blocked) = mpsc::channel::<()>();
        let (free, observed) = mpsc::channel();
        let waker = Waker::from(Arc::new(CheckSlot {
            gate: gate.clone(),
            free,
        }));
        let mut operation = std::pin::pin!(gate.run(
            PathBuf::from("/folder"),
            Duration::from_secs(30),
            move |_| blocked.recv().unwrap(),
        ));
        // Register the caller before letting the I/O thread publish its result.
        assert!(
            operation
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        release.send(()).unwrap();
        assert!(observed.recv_timeout(Duration::from_secs(5)).unwrap());
        assert_eq!(operation.await, Ok(()));
    }

    #[tokio::test]
    async fn io_gate_bounds_hung_root_without_blocking_other_roots_or_leaking_threads() {
        let gate = FolderIoGate::new(4);
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let hung_key = PathBuf::from("/mnt/hung");
        let healthy_key = PathBuf::from("/home/local");

        let timed_out = gate
            .run(
                hung_key.clone(),
                Duration::from_millis(20),
                move |_cancel| {
                    let _ = release_rx.recv();
                    42
                },
            )
            .await;
        assert_eq!(timed_out, Err(IoBoundError::Timeout));

        // While the first thread is still blocked, a second call for the same
        // root immediately returns Busy without spawning a new thread.
        let busy = gate
            .run(hung_key.clone(), Duration::from_millis(20), |_| 99)
            .await;
        assert_eq!(busy, Err(IoBoundError::Busy));

        // Another folder root runs normally in parallel.
        let ok = gate
            .run(healthy_key, Duration::from_secs(1), |_| 7)
            .await
            .unwrap();
        assert_eq!(ok, 7);

        // Unblock the hung call and confirm the slot recovers cleanly.
        release_tx.send(()).unwrap();
        let mut recovered = Err(IoBoundError::Busy);
        for _ in 0..50 {
            recovered = gate
                .run(hung_key.clone(), Duration::from_secs(1), |_| 100)
                .await;
            if recovered.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(recovered, Ok(100));
    }
}
