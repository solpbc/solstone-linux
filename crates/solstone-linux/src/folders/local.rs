// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Bind an inventory or content read to an object below the chosen directory,
//! inspect Linux mount identity without opening file data, and bound blocking
//! mount operations so a stalled filesystem cannot strand the folder worker.

use std::collections::{HashMap, HashSet};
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
use solstone_folder_sync::photo_contract::SidecarPairingState;
use solstone_folder_sync::photo_metadata::{
    MAX_SIDECAR_BYTES, inspect_still_header, jpeg_has_metadata_segments, merge_sidecar_xmp,
};
use solstone_folder_sync::photo_sync::{
    PhotoEdge, PhotoEdgeMetadataResult, PhotoFileStat, PhotoIoCounters, PhotoPrepareFailure,
    PreparedPhotoBytes,
};

use crate::screenshots::proof::Recents;

use super::engine::{
    PngStamp, WalkOutcome, walk_folder_system, walk_folder_system_with_cache,
    walk_folder_system_with_options,
};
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
    counters: Option<&PhotoIoCounters>,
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
    let resident = content_available(&handle);
    if (!allow_remote && !resident) || !before.is_file() || before.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "folder file exceeds the read limit or is not regular",
        ));
    }
    let mut file = File::open(fd_path(&handle))?.take(limit.saturating_add(1));
    if let Some(c) = counters {
        c.record_full_read();
        c.record_original_hash();
        if !resident {
            c.record_remote_hydration();
        }
    }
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
    copy_file_inner(root, relative, limit, false, None, None, dest).map(|_| ())
}

#[allow(dead_code)]
pub(crate) fn copy_file_counted(
    root: &Path,
    relative: &Path,
    limit: u64,
    counters: Option<&PhotoIoCounters>,
    dest: &mut impl Write,
) -> io::Result<()> {
    copy_file_inner(root, relative, limit, false, None, counters, dest).map(|_| ())
}

pub(super) fn read_file(root: &Path, relative: &str, limit: u64) -> io::Result<Vec<u8>> {
    read_file_counted(root, relative, limit, None)
}

pub(super) fn read_file_counted(
    root: &Path,
    relative: &str,
    limit: u64,
    counters: Option<&PhotoIoCounters>,
) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    copy_file_inner(
        root,
        Path::new(relative),
        limit,
        false,
        None,
        counters,
        &mut bytes,
    )?;
    Ok(bytes)
}

pub(super) fn hash_file_counted(
    root: &Path,
    relative: &str,
    limit: u64,
    counters: Option<&PhotoIoCounters>,
) -> io::Result<String> {
    let mut sink = io::sink();
    let (_, hash, _) = copy_file_inner(
        root,
        Path::new(relative),
        limit,
        false,
        None,
        counters,
        &mut sink,
    )?;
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
    stage_remote_file_counted(root, rel_path, limit, dest, cancel, None)
}

pub(crate) fn stage_remote_file_counted(
    root: &Path,
    rel_path: &str,
    limit: u64,
    dest: &Path,
    cancel: &AtomicBool,
    counters: Option<&PhotoIoCounters>,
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
        counters,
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

/// Maximum source still size allowed when preparing a `preview_512` copy.
const MAX_PREVIEW_SOURCE_BYTES: u64 = 256 * 1024 * 1024;

/// Callback invoking the preview encoder (`source_path`, `dest_path`, `max_edge`, `max_bytes`).
pub type PreviewEncoder = Arc<dyn Fn(&Path, &Path, u32, u64) -> Result<(), String> + Send + Sync>;

fn run_window_preview_encoder(
    src: &Path,
    dst: &Path,
    max_edge: u32,
    max_bytes: u64,
) -> Result<(), String> {
    let Some(window) = crate::service::current_executable()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("solstone-linux-window")))
    else {
        return Err("solstone-linux-window binary not found".to_owned());
    };
    let mut command = std::process::Command::new(window);
    command
        .arg(super::PREPARE_PHOTO_PREVIEW_ARG)
        .arg(src)
        .arg(dst)
        .arg(max_edge.to_string())
        .arg(max_bytes.to_string());
    match crate::bounded_process::run(&mut command, Some(Duration::from_secs(120)), 16 * 1024) {
        Ok(out) if out.status.success() && dst.is_file() => Ok(()),
        Ok(out) => Err(format!("preview helper exited with {}", out.status)),
        Err(err) => Err(format!("preview helper failed: {err}")),
    }
}

fn check_root_accessible(root: &Path) -> bool {
    openat2(
        CWD,
        root,
        OFlags::CLOEXEC | OFlags::PATH | OFlags::DIRECTORY,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )
    .is_ok()
}

fn open_checked_photo(
    root: &Path,
    rel_path: &str,
    max_bytes: u64,
    allow_remote: bool,
) -> Result<(File, fs::Metadata, bool), PhotoPrepareFailure> {
    if !check_root_accessible(root) {
        return Err(PhotoPrepareFailure::Unmounted);
    }
    let handle = match object(root, Path::new(rel_path)) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Err(PhotoPrepareFailure::Missing);
        }
        Err(err) => return Err(PhotoPrepareFailure::Unavailable(err.to_string())),
    };
    let before = handle
        .metadata()
        .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
    if !before.is_file() {
        return Err(PhotoPrepareFailure::Missing);
    }
    let resident = content_available(&handle);
    if !resident && !allow_remote {
        return Err(PhotoPrepareFailure::CloudWaiting);
    }
    if before.len() > max_bytes {
        return Err(PhotoPrepareFailure::ExceedsMaxBytes);
    }
    Ok((handle, before, resident))
}

fn verify_unchanged(
    handle: &File,
    before: &fs::Metadata,
    bytes_read: u64,
) -> Result<(), PhotoPrepareFailure> {
    let after = handle
        .metadata()
        .map_err(|_| PhotoPrepareFailure::RevisionChanged)?;
    let before_mod = before
        .modified()
        .map_err(|_| PhotoPrepareFailure::RevisionChanged)?;
    let after_mod = after
        .modified()
        .map_err(|_| PhotoPrepareFailure::RevisionChanged)?;
    if bytes_read != before.len()
        || bytes_read != after.len()
        || before.dev() != after.dev()
        || before.ino() != after.ino()
        || before_mod != after_mod
    {
        return Err(PhotoPrepareFailure::RevisionChanged);
    }
    Ok(())
}

/// Linux implementation of [`PhotoEdge`] backed by `openat2` confinement,
/// `fstatfs` residency checks, bounded pure-Rust header/XMP inspection, and
/// `solstone-linux-window --prepare-photo-preview`.
#[derive(Clone)]
pub struct SystemPhotoEdge {
    counters: Arc<PhotoIoCounters>,
    preview_encoder: PreviewEncoder,
}

impl SystemPhotoEdge {
    #[must_use]
    pub fn new(counters: Arc<PhotoIoCounters>) -> Self {
        Self {
            counters,
            preview_encoder: Arc::new(run_window_preview_encoder),
        }
    }

    #[cfg(test)]
    #[must_use]
    pub fn with_encoder(counters: Arc<PhotoIoCounters>, preview_encoder: PreviewEncoder) -> Self {
        Self {
            counters,
            preview_encoder,
        }
    }
}

impl PhotoEdge for SystemPhotoEdge {
    fn inspect_metadata(
        &self,
        root: &Path,
        rel_path: &str,
        sidecar_path: Option<&str>,
        sidecar_state: SidecarPairingState,
        allow_remote: bool,
    ) -> PhotoEdgeMetadataResult {
        let Ok(handle) = object(root, Path::new(rel_path)) else {
            return PhotoEdgeMetadataResult::Unavailable;
        };
        let Ok(meta) = handle.metadata() else {
            return PhotoEdgeMetadataResult::Unavailable;
        };
        if !meta.is_file() {
            return PhotoEdgeMetadataResult::Unavailable;
        }
        let resident = content_available(&handle);
        if !resident && !allow_remote {
            return PhotoEdgeMetadataResult::CloudOnly;
        }
        let Ok(file) = File::open(fd_path(&handle)) else {
            return PhotoEdgeMetadataResult::Unavailable;
        };
        if !resident {
            self.counters.record_remote_hydration();
        }
        let mut extracted = match inspect_still_header(file) {
            Ok(Some(extracted)) => {
                self.counters
                    .record_header_read(extracted.header_bytes_read);
                extracted
            }
            Ok(None) => {
                self.counters.record_header_read(meta.len().min(12));
                return PhotoEdgeMetadataResult::NotSupportedStill;
            }
            Err(_) => return PhotoEdgeMetadataResult::Unavailable,
        };
        if sidecar_state == SidecarPairingState::Unique
            && let Some(sp) = sidecar_path
            && let Ok(shandle) = object(root, Path::new(sp))
            && let Ok(smeta) = shandle.metadata()
            && smeta.is_file()
            && smeta.len() <= MAX_SIDECAR_BYTES
        {
            let sresident = content_available(&shandle);
            if (sresident || allow_remote)
                && let Ok(sfile) = File::open(fd_path(&shandle))
            {
                if !sresident {
                    self.counters.record_remote_hydration();
                }
                let mut buf = Vec::new();
                if sfile.take(MAX_SIDECAR_BYTES).read_to_end(&mut buf).is_ok() {
                    self.counters.record_sidecar_read(buf.len() as u64);
                    merge_sidecar_xmp(&mut extracted, sidecar_state, Some(&buf));
                }
            }
        }
        PhotoEdgeMetadataResult::Extracted(Box::new(extracted))
    }

    fn stat_photo(&self, root: &Path, rel_path: &str) -> PhotoFileStat {
        if !check_root_accessible(root) {
            return PhotoFileStat::Unmounted;
        }
        match object(root, Path::new(rel_path)) {
            Ok(handle) => match handle.metadata() {
                Ok(meta) if meta.is_file() => {
                    let resident = content_available(&handle);
                    let mtime_ms = meta.modified().ok().map(system_time_ms).unwrap_or(0);
                    PhotoFileStat::Present {
                        inode: Some((meta.dev(), meta.ino())),
                        size_bytes: meta.len(),
                        mtime_ms,
                        resident,
                        is_placeholder: !resident,
                    }
                }
                Ok(_) => PhotoFileStat::Missing,
                Err(_) => PhotoFileStat::Unavailable,
            },
            Err(err) if err.kind() == io::ErrorKind::NotFound => PhotoFileStat::Missing,
            Err(_) => PhotoFileStat::Unavailable,
        }
    }

    fn hash_accessible_original(
        &self,
        root: &Path,
        rel_path: &str,
        max_bytes: u64,
        allow_remote: bool,
    ) -> Result<(String, u64), PhotoPrepareFailure> {
        let (handle, before, resident) =
            open_checked_photo(root, rel_path, max_bytes, allow_remote)?;
        let mut file = File::open(fd_path(&handle))
            .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?
            .take(max_bytes.saturating_add(1));
        self.counters.record_full_read();
        self.counters.record_original_hash();
        if !resident {
            self.counters.record_remote_hydration();
        }
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut count = 0u64;
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            count = count.saturating_add(n as u64);
            if count > max_bytes {
                return Err(PhotoPrepareFailure::ExceedsMaxBytes);
            }
        }
        verify_unchanged(&handle, &before, count)?;
        Ok((format!("{:x}", hasher.finalize()), count))
    }

    fn prepare_preview_512(
        &self,
        root: &Path,
        rel_path: &str,
        max_edge: u32,
        max_bytes: u64,
        allow_remote: bool,
    ) -> Result<Vec<u8>, PhotoPrepareFailure> {
        let (handle, before, resident) =
            open_checked_photo(root, rel_path, MAX_PREVIEW_SOURCE_BYTES, allow_remote)?;
        let stage = tempfile::Builder::new()
            .prefix("solstone-photo-preview-")
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
        let ext = Path::new(rel_path)
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_alphanumeric()))
            .map(str::to_ascii_lowercase)
            .unwrap_or_else(|| "img".to_owned());
        let src_path = stage.path().join(format!("src.{ext}"));
        let dst_path = stage.path().join("library_photo.jpg");

        let mut reader = File::open(fd_path(&handle))
            .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?
            .take(MAX_PREVIEW_SOURCE_BYTES.saturating_add(1));
        self.counters.record_full_read();
        self.counters.record_preview_preparation();
        if !resident {
            self.counters.record_remote_hydration();
        }
        let mut writer = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&src_path)
            .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
        let mut buf = [0u8; 64 * 1024];
        let mut count = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
            if n == 0 {
                break;
            }
            writer
                .write_all(&buf[..n])
                .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
            count = count.saturating_add(n as u64);
            if count > MAX_PREVIEW_SOURCE_BYTES {
                return Err(PhotoPrepareFailure::ExceedsMaxBytes);
            }
        }
        drop(writer);
        verify_unchanged(&handle, &before, count)?;

        (self.preview_encoder)(&src_path, &dst_path, max_edge, max_bytes)
            .map_err(PhotoPrepareFailure::DecodeFailed)?;
        let bytes = fs::read(&dst_path)
            .map_err(|err| PhotoPrepareFailure::DecodeFailed(err.to_string()))?;
        if bytes.is_empty() || bytes.len() as u64 > max_bytes {
            return Err(PhotoPrepareFailure::ExceedsMaxBytes);
        }
        if jpeg_has_metadata_segments(&bytes) {
            return Err(PhotoPrepareFailure::DecodeFailed(
                "preview output still contained metadata segments".to_owned(),
            ));
        }
        Ok(bytes)
    }

    fn read_original_for_upload(
        &self,
        root: &Path,
        rel_path: &str,
        max_bytes: u64,
        allow_remote: bool,
    ) -> Result<PreparedPhotoBytes, PhotoPrepareFailure> {
        let (handle, before, resident) =
            open_checked_photo(root, rel_path, max_bytes, allow_remote)?;
        let mut file = File::open(fd_path(&handle))
            .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?
            .take(max_bytes.saturating_add(1));
        self.counters.record_full_read();
        self.counters.record_original_hash();
        self.counters.record_original_preparation();
        if !resident {
            self.counters.record_remote_hydration();
        }
        let mut bytes = Vec::with_capacity(before.len().min(max_bytes) as usize);
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|err| PhotoPrepareFailure::Unavailable(err.to_string()))?;
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n]);
            hasher.update(&buf[..n]);
            if bytes.len() as u64 > max_bytes {
                return Err(PhotoPrepareFailure::ExceedsMaxBytes);
            }
        }
        verify_unchanged(&handle, &before, bytes.len() as u64)?;
        Ok(PreparedPhotoBytes {
            bytes,
            original_sha256: Some(format!("{:x}", hasher.finalize())),
        })
    }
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
    fn walk_with_png_cache(
        &self,
        root: &Path,
        recents: &Recents,
        cancel: &AtomicBool,
        png_cache: &HashMap<PngStamp, bool>,
    ) -> Result<WalkOutcome, ListingError> {
        let _ = png_cache;
        self.walk(root, recents, cancel)
    }
    fn walk_with_options(
        &self,
        root: &Path,
        recents: &Recents,
        cancel: &AtomicBool,
        png_cache: &HashMap<PngStamp, bool>,
        include_software_packages: bool,
    ) -> Result<WalkOutcome, ListingError> {
        let _ = include_software_packages;
        self.walk_with_png_cache(root, recents, cancel, png_cache)
    }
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

    fn walk_with_png_cache(
        &self,
        root: &Path,
        recents: &Recents,
        cancel: &AtomicBool,
        png_cache: &HashMap<PngStamp, bool>,
    ) -> Result<WalkOutcome, ListingError> {
        walk_folder_system_with_cache(root, recents, cancel, png_cache)
    }

    fn walk_with_options(
        &self,
        root: &Path,
        recents: &Recents,
        cancel: &AtomicBool,
        png_cache: &HashMap<PngStamp, bool>,
        include_software_packages: bool,
    ) -> Result<WalkOutcome, ListingError> {
        walk_folder_system_with_options(root, recents, cancel, png_cache, include_software_packages)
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

/// [`SystemFolderFs`] wrapper that feeds remote staging reads of still images
/// into the folder engine's shared [`PhotoIoCounters`].
#[derive(Clone, Debug)]
pub struct CountingFolderFs {
    photo_counters: Arc<PhotoIoCounters>,
}

impl CountingFolderFs {
    #[must_use]
    pub fn new(photo_counters: Arc<PhotoIoCounters>) -> Self {
        Self { photo_counters }
    }
}

impl FolderFs for CountingFolderFs {
    fn probe_path(&self, raw_path: &Path) -> Option<PathBuf> {
        SystemFolderFs.probe_path(raw_path)
    }

    fn walk(
        &self,
        root: &Path,
        recents: &Recents,
        cancel: &AtomicBool,
    ) -> Result<WalkOutcome, ListingError> {
        SystemFolderFs.walk(root, recents, cancel)
    }

    fn walk_with_png_cache(
        &self,
        root: &Path,
        recents: &Recents,
        cancel: &AtomicBool,
        png_cache: &HashMap<PngStamp, bool>,
    ) -> Result<WalkOutcome, ListingError> {
        SystemFolderFs.walk_with_png_cache(root, recents, cancel, png_cache)
    }

    fn walk_with_options(
        &self,
        root: &Path,
        recents: &Recents,
        cancel: &AtomicBool,
        png_cache: &HashMap<PngStamp, bool>,
        include_software_packages: bool,
    ) -> Result<WalkOutcome, ListingError> {
        SystemFolderFs.walk_with_options(
            root,
            recents,
            cancel,
            png_cache,
            include_software_packages,
        )
    }

    fn stage_remote_file(
        &self,
        root: &Path,
        rel_path: &str,
        limit: u64,
        dest: &Path,
        cancel: &AtomicBool,
    ) -> io::Result<StagedRead> {
        let ext = super::metadata::extension_lower(Path::new(rel_path));
        let counters = if super::engine::is_still_photo_ext(ext.as_deref()) {
            Some(self.photo_counters.as_ref())
        } else {
            None
        };
        stage_remote_file_counted(root, rel_path, limit, dest, cancel, counters)
    }

    fn check_file(&self, root: &Path, rel_path: &str) -> FileCheck {
        SystemFolderFs.check_file(root, rel_path)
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

    #[test]
    fn system_photo_edge_bounds_header_reads_and_counts_selected_reads_separately() {
        let root = tempfile::tempdir().unwrap();
        // Minimal valid JPEG with SOF0 (64x48) + SOS + large opaque scan body so
        // bounded header inspection proves it skips full pixel bytes.
        let mut jpeg = vec![
            0xff, 0xd8, // SOI
            0xff, 0xc0, 0x00, 0x11, 8, 0x00, 48, 0x00, 64, 3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1,
            0xff, 0xda, 0x00, 0x0c, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0,
        ];
        jpeg.resize(jpeg.len() + 512 * 1024, 0x42);
        jpeg.extend_from_slice(&[0xff, 0xd9]);
        fs::write(root.path().join("still.jpg"), &jpeg).unwrap();

        let counters = Arc::new(PhotoIoCounters::default());
        let edge = SystemPhotoEdge::with_encoder(
            Arc::clone(&counters),
            Arc::new(|_src, dst, _max_edge, _max_bytes| {
                // Clean stripped JPEG (SOI + SOF0 + EOI, zero APP1/APP2/APP13/COM).
                fs::write(dst, [0xff, 0xd8, 0xff, 0xd9]).map_err(|e| e.to_string())
            }),
        );

        let inspected = edge.inspect_metadata(
            root.path(),
            "still.jpg",
            None,
            SidecarPairingState::None,
            false,
        );
        let PhotoEdgeMetadataResult::Extracted(meta) = inspected else {
            panic!("expected Extracted, got {inspected:?}");
        };
        assert_eq!(meta.width, Some(64));
        assert_eq!(meta.height, Some(48));
        let snap = counters.snapshot();
        assert_eq!(snap.header_reads, 1);
        assert!(
            snap.header_bytes < 4096,
            "header read was {} bytes",
            snap.header_bytes
        );
        assert_eq!(snap.full_reads, 0);
        assert_eq!(snap.original_hashes, 0);
        assert_eq!(snap.remote_hydrations, 0);

        // Selected preview preparation reads full file once and verifies stripped output.
        let preview = edge
            .prepare_preview_512(root.path(), "still.jpg", 512, 2 * 1024 * 1024, false)
            .unwrap();
        assert_eq!(preview, vec![0xff, 0xd8, 0xff, 0xd9]);
        let snap2 = counters.snapshot();
        assert_eq!(snap2.full_reads, 1);
        assert_eq!(snap2.preview_preparations, 1);
        assert_eq!(snap2.original_hashes, 0);

        // Encoder emitting APP1 metadata must be rejected by SystemPhotoEdge defense-in-depth.
        let leaky_edge = SystemPhotoEdge::with_encoder(
            Arc::clone(&counters),
            Arc::new(|_src, dst, _max_edge, _max_bytes| {
                fs::write(
                    dst,
                    [
                        0xff, 0xd8, 0xff, 0xe1, 0x00, 0x06, b'E', b'x', b'i', b'f', 0xff, 0xd9,
                    ],
                )
                .map_err(|e| e.to_string())
            }),
        );
        assert!(matches!(
            leaky_edge.prepare_preview_512(root.path(), "still.jpg", 512, 2 * 1024 * 1024, false),
            Err(PhotoPrepareFailure::DecodeFailed(_))
        ));

        // Original read hashes once and returns exact untouched bytes.
        let orig = edge
            .read_original_for_upload(root.path(), "still.jpg", 64 * 1024 * 1024, false)
            .unwrap();
        assert_eq!(orig.bytes.len(), jpeg.len());
        assert_eq!(orig.original_sha256.as_deref().map(str::len), Some(64));
    }
}
