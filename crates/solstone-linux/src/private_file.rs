// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::{
    fmt,
    fs::{self, File, Metadata},
    io::{self, Read, Write},
    os::{fd::AsFd, unix::fs::MetadataExt},
    path::{Component, Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DurableWriteStage {
    Create,
    Write,
    Fsync,
    Rename,
    DirSync,
}

pub(crate) trait DurableWriteFault: Send + Sync {
    fn before(&self, stage: DurableWriteStage) -> io::Result<()>;
}

pub(crate) struct NoWriteFault;

impl DurableWriteFault for NoWriteFault {
    fn before(&self, _stage: DurableWriteStage) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) enum PrivateFileError {
    InvalidTarget(&'static str),
    Io {
        target: &'static str,
        operation: &'static str,
        kind: io::ErrorKind,
    },
}

impl PrivateFileError {
    fn io(target: &'static str, operation: &'static str, error: io::Error) -> Self {
        Self::Io {
            target,
            operation,
            kind: error.kind(),
        }
    }
}

impl fmt::Debug for PrivateFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl fmt::Display for PrivateFileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTarget(target) => write!(formatter, "InvalidTarget({target})"),
            Self::Io {
                target,
                operation,
                kind,
            } => write!(formatter, "Io({target}, {operation}, {kind:?})"),
        }
    }
}

impl std::error::Error for PrivateFileError {}

pub(crate) fn ensure_private_directory(path: &Path) -> Result<(), PrivateFileError> {
    if path.as_os_str().is_empty() || path.parent().is_none() {
        return Err(PrivateFileError::InvalidTarget("directory"));
    }
    let mut current = open_walk_start(path.is_absolute())?;
    let mut saw_component = false;
    for component in path.components() {
        let name = match component {
            Component::RootDir | Component::CurDir => continue,
            Component::ParentDir => Path::new("..").as_os_str(),
            Component::Normal(name) => name,
            Component::Prefix(_) => return Err(PrivateFileError::InvalidTarget("directory")),
        };
        saw_component = true;
        let (next, created) = open_or_create_directory(&current, name)?;
        if created {
            set_and_verify_directory(&next)?;
        }
        current = next;
    }
    if !saw_component {
        return Err(PrivateFileError::InvalidTarget("directory"));
    }
    set_and_verify_directory(&current)
}

fn open_walk_start(absolute: bool) -> Result<File, PrivateFileError> {
    open_directory_at(
        rustix::fs::CWD,
        if absolute {
            Path::new("/")
        } else {
            Path::new(".")
        },
    )
}

fn open_or_create_directory(
    parent: &File,
    name: &std::ffi::OsStr,
) -> Result<(File, bool), PrivateFileError> {
    match open_directory_at(parent, Path::new(name)) {
        Ok(directory) => Ok((directory, false)),
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }) => {
            match rustix::fs::mkdirat(
                parent,
                name,
                rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR | rustix::fs::Mode::XUSR,
            ) {
                Ok(()) => {}
                Err(rustix::io::Errno::EXIST) => {
                    return open_directory_at(parent, Path::new(name))
                        .map(|directory| (directory, false));
                }
                Err(error) => {
                    return Err(PrivateFileError::io("directory", "create", error.into()));
                }
            }
            open_directory_at(parent, Path::new(name)).map(|directory| (directory, true))
        }
        Err(error) => Err(error),
    }
}

fn set_and_verify_directory(descriptor: &File) -> Result<(), PrivateFileError> {
    let expected = rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR | rustix::fs::Mode::XUSR;
    rustix::fs::fchmod(descriptor, expected)
        .map_err(|error| PrivateFileError::io("target", "chmod", error.into()))?;
    let stat = rustix::fs::fstat(descriptor)
        .map_err(|error| PrivateFileError::io("target", "inspect", error.into()))?;
    if rustix::fs::FileType::from_raw_mode(stat.st_mode) != rustix::fs::FileType::Directory
        || rustix::fs::Mode::from_raw_mode(stat.st_mode) != expected
    {
        return Err(PrivateFileError::InvalidTarget("target"));
    }
    Ok(())
}

pub(crate) fn open_regular_readonly(path: &Path) -> Result<File, PrivateFileError> {
    open_regular_readonly_at(rustix::fs::CWD, path)
}

pub(crate) fn open_regular_readonly_at<Fd: AsFd>(
    directory: Fd,
    path: &Path,
) -> Result<File, PrivateFileError> {
    let descriptor = rustix::fs::openat(
        directory,
        path,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::NONBLOCK,
        rustix::fs::Mode::empty(),
    )
    .map_err(|error| {
        if error == rustix::io::Errno::LOOP {
            PrivateFileError::InvalidTarget("file")
        } else {
            PrivateFileError::io("file", "open", error.into())
        }
    })?;
    let file = File::from(descriptor);
    if !file
        .metadata()
        .map_err(|error| PrivateFileError::io("file", "inspect", error))?
        .is_file()
    {
        return Err(PrivateFileError::InvalidTarget("file"));
    }
    Ok(file)
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), PrivateFileError> {
    atomic_write_bytes_with_fault(path, bytes, &NoWriteFault)
}

pub(crate) fn atomic_write_bytes_with_fault(
    path: &Path,
    bytes: &[u8],
    fault: &dyn DurableWriteFault,
) -> Result<(), PrivateFileError> {
    atomic_write_bytes_guarded(path, bytes, fault, &|| true)
}

pub(crate) fn atomic_write_bytes_guarded(
    path: &Path,
    bytes: &[u8],
    fault: &dyn DurableWriteFault,
    is_current: &dyn Fn() -> bool,
) -> Result<(), PrivateFileError> {
    let parent = path
        .parent()
        .ok_or(PrivateFileError::InvalidTarget("file"))?;
    let name = path
        .file_name()
        .ok_or(PrivateFileError::InvalidTarget("file"))?;
    let parent_descriptor = open_directory(parent)?;
    match open_regular_readonly_at(&parent_descriptor, Path::new(name)) {
        Ok(file) => drop(file),
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }) => {}
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::PermissionDenied,
            ..
        }) => {
            let stat = rustix::fs::statat(
                &parent_descriptor,
                Path::new(name),
                rustix::fs::AtFlags::SYMLINK_NOFOLLOW,
            )
            .map_err(|error| PrivateFileError::io("file", "inspect", error.into()))?;
            if rustix::fs::FileType::from_raw_mode(stat.st_mode)
                != rustix::fs::FileType::RegularFile
            {
                return Err(PrivateFileError::InvalidTarget("file"));
            }
        }
        Err(error) => return Err(error),
    }
    let temporary = format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed),
        name = name.to_string_lossy()
    );
    write_temporary(
        &parent_descriptor,
        name,
        &temporary,
        bytes,
        fault,
        is_current,
    )
}

fn open_directory(path: &Path) -> Result<File, PrivateFileError> {
    open_directory_at(rustix::fs::CWD, path)
}

pub(crate) fn open_directory_at<Fd: AsFd>(
    parent: Fd,
    path: &Path,
) -> Result<File, PrivateFileError> {
    rustix::fs::openat(
        parent,
        path,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::DIRECTORY,
        rustix::fs::Mode::empty(),
    )
    .map(File::from)
    .map_err(|error| {
        if error == rustix::io::Errno::LOOP || error == rustix::io::Errno::NOTDIR {
            PrivateFileError::InvalidTarget("directory")
        } else {
            PrivateFileError::io("directory", "open", error.into())
        }
    })
}

fn write_temporary(
    parent: &File,
    name: &std::ffi::OsStr,
    temporary: &str,
    bytes: &[u8],
    fault: &dyn DurableWriteFault,
    is_current: &dyn Fn() -> bool,
) -> Result<(), PrivateFileError> {
    fault
        .before(DurableWriteStage::Create)
        .map_err(|error| PrivateFileError::io("file", "create", error))?;
    let descriptor = rustix::fs::openat(
        parent,
        temporary,
        rustix::fs::OFlags::CREATE
            | rustix::fs::OFlags::EXCL
            | rustix::fs::OFlags::WRONLY
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NOFOLLOW,
        rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
    )
    .map_err(|error| PrivateFileError::io("file", "create", error.into()))?;
    let mut file = File::from(descriptor);
    let mut temporary_exists = true;
    let result = (|| {
        rustix::fs::fchmod(&file, rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR)
            .map_err(|error| PrivateFileError::io("file", "chmod", error.into()))?;
        fault
            .before(DurableWriteStage::Write)
            .map_err(|error| PrivateFileError::io("file", "write", error))?;
        file.write_all(bytes)
            .and_then(|()| file.flush())
            .map_err(|error| PrivateFileError::io("file", "write", error))?;
        fault
            .before(DurableWriteStage::Fsync)
            .map_err(|error| PrivateFileError::io("file", "fsync", error))?;
        file.sync_all()
            .map_err(|error| PrivateFileError::io("file", "fsync", error))?;
        fault
            .before(DurableWriteStage::Rename)
            .map_err(|error| PrivateFileError::io("file", "rename", error))?;
        if !is_current() {
            return Err(PrivateFileError::InvalidTarget("file"));
        }
        rustix::fs::renameat(parent, temporary, parent, name)
            .map_err(|error| PrivateFileError::io("file", "rename", error.into()))?;
        temporary_exists = false;
        fault
            .before(DurableWriteStage::DirSync)
            .map_err(|error| PrivateFileError::io("directory", "fsync", error))?;
        parent
            .sync_all()
            .map_err(|error| PrivateFileError::io("directory", "fsync", error))
    })();
    if result.is_err() && temporary_exists {
        let _ = rustix::fs::unlinkat(parent, temporary, rustix::fs::AtFlags::empty());
        // Before rename the target is untouched; after rename it contains the new
        // complete value. Rewriting either value after an error cannot be made safe.
    }
    result
}

const STAMP_CACHE_CAPACITY: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FileStamp {
    dev: u64,
    ino: u64,
    len: u64,
    mtime: i64,
    mtime_nsec: i64,
    ctime: i64,
    ctime_nsec: i64,
    mode: u32,
    uid: u32,
    gid: u32,
}

impl FileStamp {
    pub(crate) fn from_metadata(meta: &Metadata) -> Self {
        Self {
            dev: meta.dev(),
            ino: meta.ino(),
            len: meta.len(),
            mtime: meta.mtime(),
            mtime_nsec: meta.mtime_nsec(),
            ctime: meta.ctime(),
            ctime_nsec: meta.ctime_nsec(),
            mode: meta.mode(),
            uid: meta.uid(),
            gid: meta.gid(),
        }
    }
}

pub(crate) enum CachedRead<V> {
    Absent,
    Present(V),
    Unusable,
}

pub(crate) struct StampCache<V> {
    entries: Vec<(PathBuf, FileStamp, V)>,
    next_in_flight: u64,
    in_flight: Vec<(u64, PathBuf, bool)>,
    #[cfg(test)]
    test_opens: std::collections::BTreeMap<PathBuf, usize>,
}

impl<V> StampCache<V> {
    pub(crate) const fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_in_flight: 0,
            in_flight: Vec::new(),
            #[cfg(test)]
            test_opens: std::collections::BTreeMap::new(),
        }
    }

    fn invalidate(&mut self, path: &Path) {
        self.entries.retain(|(entry_path, _, _)| entry_path != path);
        for (_, active_path, invalidated) in &mut self.in_flight {
            if active_path == path {
                *invalidated = true;
            }
        }
    }

    fn begin_read(&mut self, path: &Path) -> u64 {
        let token = self.next_in_flight;
        self.next_in_flight = self.next_in_flight.wrapping_add(1);
        self.in_flight.push((token, path.to_path_buf(), false));
        token
    }

    fn finish_read(&mut self, token: u64) -> bool {
        if let Some(index) = self.in_flight.iter().position(|(id, _, _)| *id == token) {
            let (_, _, invalidated) = self.in_flight.remove(index);
            !invalidated
        } else {
            false
        }
    }

    fn insert(&mut self, path: PathBuf, stamp: FileStamp, value: V) {
        self.entries
            .retain(|(entry_path, _, _)| entry_path != &path);
        if self.entries.len() >= STAMP_CACHE_CAPACITY {
            self.entries.remove(0);
        }
        self.entries.push((path, stamp, value));
    }

    #[cfg(test)]
    fn record_open(&mut self, path: &Path) {
        *self.test_opens.entry(path.to_path_buf()).or_insert(0) += 1;
    }

    #[cfg(test)]
    pub(crate) fn test_open_count(&self, path: &Path) -> usize {
        self.test_opens.get(path).copied().unwrap_or(0)
    }
}

struct InFlightGuard<'a, V> {
    cache: &'a Mutex<StampCache<V>>,
    token: Option<u64>,
}

impl<'a, V> InFlightGuard<'a, V> {
    fn finish_and_insert(mut self, path: PathBuf, stamp: FileStamp, value: V) {
        if let Some(token) = self.token.take() {
            let mut guard = lock_stamp_cache(self.cache);
            if guard.finish_read(token) {
                guard.insert(path, stamp, value);
            }
        }
    }
}

impl<V> Drop for InFlightGuard<'_, V> {
    fn drop(&mut self) {
        if let Some(token) = self.token.take() {
            let _ = lock_stamp_cache(self.cache).finish_read(token);
        }
    }
}

impl<V: Clone> StampCache<V> {
    fn get(&mut self, path: &Path, stamp: FileStamp) -> Option<V> {
        let index = self
            .entries
            .iter()
            .position(|(entry_path, _, _)| entry_path == path)?;
        if self.entries[index].1 == stamp {
            let entry = self.entries.remove(index);
            let value = entry.2.clone();
            self.entries.push(entry);
            Some(value)
        } else {
            self.entries.remove(index);
            None
        }
    }
}

fn lock_stamp_cache<V>(cache: &Mutex<StampCache<V>>) -> MutexGuard<'_, StampCache<V>> {
    cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn invalidate_cached_regular<V>(cache: &Mutex<StampCache<V>>, path: &Path) {
    lock_stamp_cache(cache).invalidate(path);
}

#[cfg(test)]
pub(crate) fn test_cached_open_count<V>(cache: &Mutex<StampCache<V>>, path: &Path) -> usize {
    lock_stamp_cache(cache).test_open_count(path)
}

fn read_regular_with_stamp(
    path: &Path,
    limit: Option<usize>,
) -> Result<(FileStamp, Vec<u8>), PrivateFileError> {
    let mut file = open_regular_readonly(path)?;
    let meta = file
        .metadata()
        .map_err(|error| PrivateFileError::io("file", "inspect", error))?;
    if !meta.is_file() {
        return Err(PrivateFileError::InvalidTarget("file"));
    }
    let stamp = FileStamp::from_metadata(&meta);
    let mut buf = Vec::new();
    match limit {
        Some(limit) => {
            (&mut file)
                .take(limit as u64 + 1)
                .read_to_end(&mut buf)
                .map_err(|error| PrivateFileError::io("file", "read", error))?;
            if buf.len() > limit {
                return Err(PrivateFileError::InvalidTarget("file"));
            }
        }
        None => {
            file.read_to_end(&mut buf)
                .map_err(|error| PrivateFileError::io("file", "read", error))?;
        }
    }
    Ok((stamp, buf))
}

/// Fail-closed cached reader for private regular files.
///
/// Short-circuits `NotFound` and non-regular files (including symlinks) at
/// `symlink_metadata` with zero `openat()` calls, verifies hits against full Unix
/// metadata, and on misses binds stamp and bytes to the same `O_NOFOLLOW` descriptor.
pub(crate) fn load_cached_regular<V: Clone>(
    cache: &Mutex<StampCache<V>>,
    path: &Path,
    limit: Option<usize>,
    parse: impl FnOnce(&[u8]) -> Option<V>,
) -> CachedRead<V> {
    let probe_stamp = match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_file() => FileStamp::from_metadata(&meta),
        Ok(_) => {
            lock_stamp_cache(cache).invalidate(path);
            return CachedRead::Unusable;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            lock_stamp_cache(cache).invalidate(path);
            return CachedRead::Absent;
        }
        Err(_) => {
            lock_stamp_cache(cache).invalidate(path);
            return CachedRead::Unusable;
        }
    };

    let in_flight = {
        let mut guard = lock_stamp_cache(cache);
        if let Some(hit) = guard.get(path, probe_stamp) {
            return CachedRead::Present(hit);
        }
        let token = guard.begin_read(path);
        InFlightGuard {
            cache,
            token: Some(token),
        }
    };

    #[cfg(test)]
    lock_stamp_cache(cache).record_open(path);

    let (fd_stamp, bytes) = match read_regular_with_stamp(path, limit) {
        Ok(result) => result,
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }) => {
            lock_stamp_cache(cache).invalidate(path);
            return CachedRead::Absent;
        }
        Err(_) => {
            lock_stamp_cache(cache).invalidate(path);
            return CachedRead::Unusable;
        }
    };

    let Some(value) = parse(&bytes) else {
        lock_stamp_cache(cache).invalidate(path);
        return CachedRead::Unusable;
    };

    in_flight.finish_and_insert(path.to_path_buf(), fd_stamp, value.clone());
    CachedRead::Present(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    };

    struct FailAt(DurableWriteStage);
    impl DurableWriteFault for FailAt {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            if stage == self.0 {
                Err(io::Error::other("injected"))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn ensure_private_directory_creates_private_tree() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("a/b");
        ensure_private_directory(&path).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o700);
        assert_eq!(
            fs::metadata(path.parent().unwrap()).unwrap().mode() & 0o777,
            0o700
        );
    }

    #[test]
    fn ensure_private_directory_rejects_wrong_kinds_without_following() {
        for leaf in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let referent = temp.path().join("referent");
            fs::create_dir(&referent).unwrap();
            fs::set_permissions(&referent, fs::Permissions::from_mode(0o755)).unwrap();
            let link = temp.path().join("link");
            symlink(&referent, &link).unwrap();
            let target = if leaf { link } else { link.join("child") };
            assert!(ensure_private_directory(&target).is_err());
            assert_eq!(fs::metadata(&referent).unwrap().mode() & 0o777, 0o755);
        }
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("file");
        fs::write(&file, b"x").unwrap();
        assert!(ensure_private_directory(&file.join("child")).is_err());
    }

    #[test]
    fn open_regular_readonly_accepts_only_regular_files() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("file");
        fs::write(&file, b"x").unwrap();
        assert!(open_regular_readonly(&file).is_ok());
        assert!(open_regular_readonly(temp.path()).is_err());
        let link = temp.path().join("link");
        symlink(&file, &link).unwrap();
        assert!(open_regular_readonly(&link).is_err());
    }

    #[test]
    fn atomic_write_is_exact_private_and_regular() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("state");
        atomic_write_bytes(&path, b"complete").unwrap();
        let metadata = fs::symlink_metadata(&path).unwrap();
        assert!(metadata.is_file());
        assert_eq!(metadata.mode() & 0o777, 0o600);
        assert_eq!(fs::read(path).unwrap(), b"complete");
    }

    #[test]
    fn every_pre_rename_failure_preserves_previous_complete_file() {
        for stage in [
            DurableWriteStage::Create,
            DurableWriteStage::Write,
            DurableWriteStage::Fsync,
            DurableWriteStage::Rename,
        ] {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("state");
            atomic_write_bytes(&path, b"previous").unwrap();
            assert!(atomic_write_bytes_with_fault(&path, b"partial", &FailAt(stage)).is_err());
            assert_eq!(fs::read(&path).unwrap(), b"previous", "{stage:?}");
            assert!(fs::read_dir(temp.path()).unwrap().all(|entry| {
                !entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".tmp")
            }));
        }
    }

    #[test]
    fn directory_sync_failure_leaves_one_complete_json_value() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("state");
        let previous = br#"{"value":"previous"}"#;
        let next = br#"{"value":"next"}"#;
        atomic_write_bytes(&path, previous).unwrap();
        assert!(
            atomic_write_bytes_with_fault(&path, next, &FailAt(DurableWriteStage::DirSync))
                .is_err()
        );
        let current = fs::read(&path).unwrap();
        assert!(current == previous || current == next);
        assert!(serde_json::from_slice::<serde_json::Value>(&current).is_ok());
        assert!(fs::read_dir(temp.path()).unwrap().all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")
        }));
    }

    #[test]
    fn every_injected_error_cleans_up_temporary_files() {
        for stage in [
            DurableWriteStage::Create,
            DurableWriteStage::Write,
            DurableWriteStage::Fsync,
            DurableWriteStage::Rename,
            DurableWriteStage::DirSync,
        ] {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("state");
            assert!(atomic_write_bytes_with_fault(&path, b"complete", &FailAt(stage)).is_err());
            assert!(fs::read_dir(temp.path()).unwrap().all(|entry| {
                !entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".tmp")
            }));
        }
    }

    #[test]
    fn create_collision_does_not_remove_an_unowned_temporary_file() {
        let temp = tempfile::tempdir().unwrap();
        let parent = open_directory(temp.path()).unwrap();
        let temporary = ".state.collision.tmp";
        fs::write(temp.path().join(temporary), b"owned elsewhere").unwrap();
        let error = write_temporary(
            &parent,
            std::ffi::OsStr::new("state"),
            temporary,
            b"replacement",
            &NoWriteFault,
            &|| true,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            PrivateFileError::Io {
                kind: io::ErrorKind::AlreadyExists,
                ..
            }
        ));
        assert_eq!(
            fs::read(temp.path().join(temporary)).unwrap(),
            b"owned elsewhere"
        );
        assert!(!temp.path().join("state").exists());
    }

    #[test]
    fn failed_initial_write_never_leaves_partial_target_or_temporary() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("state");
        assert!(
            atomic_write_bytes_with_fault(&path, b"partial", &FailAt(DurableWriteStage::Write))
                .is_err()
        );
        assert!(!path.exists());
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);
    }

    #[test]
    fn error_format_never_contains_paths() {
        let secret = "/secret/owner/path";
        let error = open_regular_readonly(Path::new(secret)).unwrap_err();
        assert!(!format!("{error}").contains(secret));
        assert!(!format!("{error:?}").contains(secret));
    }

    #[test]
    fn stamp_cache_in_flight_invalidation_prevents_stale_insert_without_blocking_other_paths() {
        let temp = tempfile::tempdir().unwrap();
        let path_a = temp.path().join("a.json");
        let path_b = temp.path().join("b.json");
        fs::write(&path_a, b"1").unwrap();
        fs::write(&path_b, b"2").unwrap();
        let stamp_a = FileStamp::from_metadata(&fs::symlink_metadata(&path_a).unwrap());
        let stamp_b = FileStamp::from_metadata(&fs::symlink_metadata(&path_b).unwrap());

        let cache: Mutex<StampCache<u32>> = Mutex::new(StampCache::new());

        // Invalidating the same path while a read is in flight discards its stale insert.
        let token_a = lock_stamp_cache(&cache).begin_read(&path_a);
        let guard_a = InFlightGuard {
            cache: &cache,
            token: Some(token_a),
        };
        invalidate_cached_regular(&cache, &path_a);
        guard_a.finish_and_insert(path_a.clone(), stamp_a, 10);
        assert_eq!(lock_stamp_cache(&cache).get(&path_a, stamp_a), None);

        // Invalidating a different path does not suppress caching path_a.
        let token_a2 = lock_stamp_cache(&cache).begin_read(&path_a);
        let guard_a2 = InFlightGuard {
            cache: &cache,
            token: Some(token_a2),
        };
        invalidate_cached_regular(&cache, &path_b);
        guard_a2.finish_and_insert(path_a.clone(), stamp_a, 20);
        assert_eq!(lock_stamp_cache(&cache).get(&path_a, stamp_a), Some(20));
        assert_eq!(lock_stamp_cache(&cache).get(&path_b, stamp_b), None);
    }
}
