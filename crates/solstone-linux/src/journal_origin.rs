// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pairing-scoped persistent WebKitGTK viewer storage and remembered loopback port.

use crate::private_file::{PrivateFileError, atomic_write_bytes, ensure_private_directory};
use rustix::fs::{AtFlags, FileType, FlockOperation, Mode, OFlags, RawDir};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};
use std::{
    ffi::{OsStr, OsString},
    fmt,
    fs::{self, File},
    io::{self, Read},
    mem::MaybeUninit,
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

pub(crate) const ORIGIN_STATE_FILENAME: &str = "journal-web-origin.json";
pub(crate) const VIEWER_STORAGE_DIRNAME: &str = "journal-viewer";
pub(crate) const ORIGIN_LOCK_FILENAME: &str = ".solstone-linux.journal-origin.lock";

const STORE_ID_BYTES: usize = 16;
const STORE_ID_HEX_LEN: usize = STORE_ID_BYTES * 2;
const MAX_STATE_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PreparedOrigin {
    pub(crate) store_id: String,
    pub(crate) data_dir: PathBuf,
    pub(crate) cache_dir: PathBuf,
    pub(crate) preferred_port: Option<u16>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ForgetOutcome {
    Clean,
    Deferred,
}

pub(crate) enum OriginError {
    InvalidInput(&'static str),
    InvalidTarget(&'static str),
    Io {
        target: &'static str,
        operation: &'static str,
        kind: io::ErrorKind,
    },
}

impl OriginError {
    fn io(target: &'static str, operation: &'static str, error: io::Error) -> Self {
        Self::Io {
            target,
            operation,
            kind: error.kind(),
        }
    }

    fn from_private_file(error: PrivateFileError) -> Self {
        match error {
            PrivateFileError::InvalidTarget(target) => Self::InvalidTarget(target),
            PrivateFileError::Io {
                target,
                operation,
                kind,
            } => Self::Io {
                target,
                operation,
                kind,
            },
        }
    }
}

impl fmt::Debug for OriginError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl fmt::Display for OriginError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(field) => write!(formatter, "InvalidInput({field})"),
            Self::InvalidTarget(target) => write!(formatter, "InvalidTarget({target})"),
            Self::Io {
                target,
                operation,
                kind,
            } => write!(formatter, "Io({target}, {operation}, {kind:?})"),
        }
    }
}

impl std::error::Error for OriginError {}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OriginState {
    #[serde(default)]
    active: Option<ActiveOrigin>,
    #[serde(default)]
    pending_removals: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ActiveOrigin {
    pairing_id: String,
    identity_key: String,
    store_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
}

struct OriginLock {
    file: File,
}

impl OriginLock {
    fn acquire(root_fd: &File) -> Result<Self, OriginError> {
        let mode = Mode::RUSR | Mode::WUSR;
        let descriptor = rustix::fs::openat(
            root_fd,
            ORIGIN_LOCK_FILENAME,
            OFlags::RDWR | OFlags::CREATE | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            mode,
        )
        .map_err(|error| {
            if error == Errno::LOOP {
                OriginError::InvalidTarget("lock")
            } else {
                OriginError::io("lock", "open", error.into())
            }
        })?;
        let file = File::from(descriptor);
        let stat = rustix::fs::fstat(&file)
            .map_err(|error| OriginError::io("lock", "inspect", error.into()))?;
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
            return Err(OriginError::InvalidTarget("lock"));
        }
        rustix::fs::fchmod(&file, mode)
            .map_err(|error| OriginError::io("lock", "chmod", error.into()))?;
        let updated = rustix::fs::fstat(&file)
            .map_err(|error| OriginError::io("lock", "inspect", error.into()))?;
        if Mode::from_raw_mode(updated.st_mode) != mode {
            return Err(OriginError::InvalidTarget("lock"));
        }
        rustix::fs::flock(&file, FlockOperation::LockExclusive)
            .map_err(|error| OriginError::io("lock", "lock", error.into()))?;
        Ok(Self { file })
    }
}

impl Drop for OriginLock {
    fn drop(&mut self) {
        let _ = rustix::fs::flock(&self.file, FlockOperation::Unlock);
    }
}

pub(crate) fn is_valid_store_id(value: &str) -> bool {
    value.len() == STORE_ID_HEX_LEN
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn generate_store_id(existing: &[String], viewer_fd: Option<&File>) -> Result<String, OriginError> {
    let mut urandom =
        File::open("/dev/urandom").map_err(|error| OriginError::io("random", "open", error))?;
    for _ in 0..16 {
        let mut bytes = [0_u8; STORE_ID_BYTES];
        urandom
            .read_exact(&mut bytes)
            .map_err(|error| OriginError::io("random", "read", error))?;
        let candidate: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        if existing.iter().any(|item| item == &candidate) {
            continue;
        }
        if let Some(dir) = viewer_fd {
            match rustix::fs::statat(dir, candidate.as_str(), AtFlags::SYMLINK_NOFOLLOW) {
                Ok(_) => continue,
                Err(Errno::NOENT) => {}
                Err(error) => return Err(OriginError::io("viewer_dir", "inspect", error.into())),
            }
        }
        return Ok(candidate);
    }
    Err(OriginError::io(
        "random",
        "allocate",
        io::Error::new(io::ErrorKind::AlreadyExists, "store id collision"),
    ))
}

fn open_root_dir(config_root: &Path) -> Result<File, OriginError> {
    rustix::fs::openat(
        rustix::fs::CWD,
        config_root,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(|error| {
        if error == Errno::LOOP || error == Errno::NOTDIR {
            OriginError::InvalidTarget("config_root")
        } else {
            OriginError::io("config_root", "open", error.into())
        }
    })
}

fn open_viewer_dir_if_present(root_fd: &File) -> Result<Option<File>, OriginError> {
    match rustix::fs::openat(
        root_fd,
        VIEWER_STORAGE_DIRNAME,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => Ok(Some(File::from(fd))),
        Err(Errno::NOENT) => Ok(None),
        Err(Errno::LOOP | Errno::NOTDIR) => Err(OriginError::InvalidTarget("viewer_dir")),
        Err(error) => Err(OriginError::io("viewer_dir", "open", error.into())),
    }
}

fn nothing_present_fast(config_root: &Path) -> bool {
    let absent = |name: &str| {
        matches!(
            fs::symlink_metadata(config_root.join(name)),
            Err(error) if error.kind() == io::ErrorKind::NotFound
        )
    };
    absent(ORIGIN_STATE_FILENAME) && absent(VIEWER_STORAGE_DIRNAME) && absent(ORIGIN_LOCK_FILENAME)
}

pub(crate) fn has_state(config_root: &Path) -> bool {
    !nothing_present_fast(config_root)
}

fn read_state(root_fd: &File) -> Result<(OriginState, bool), OriginError> {
    let descriptor = match rustix::fs::openat(
        root_fd,
        ORIGIN_STATE_FILENAME,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok((OriginState::default(), false)),
        Err(Errno::LOOP) => return Err(OriginError::InvalidTarget("state")),
        Err(error) => return Err(OriginError::io("state", "open", error.into())),
    };
    let file = File::from(descriptor);
    let stat = rustix::fs::fstat(&file)
        .map_err(|error| OriginError::io("state", "inspect", error.into()))?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(OriginError::InvalidTarget("state"));
    }
    if stat.st_size < 0 || stat.st_size as u64 > MAX_STATE_FILE_BYTES {
        return Ok((OriginState::default(), true));
    }
    let mut bytes = Vec::new();
    if file
        .take(MAX_STATE_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > MAX_STATE_FILE_BYTES
    {
        return Ok((OriginState::default(), true));
    }
    let Ok(mut parsed) = serde_json::from_slice::<OriginState>(&bytes) else {
        return Ok((OriginState::default(), true));
    };
    let mut dirty = false;
    let mut cleaned_pending = Vec::with_capacity(parsed.pending_removals.len());
    for entry in parsed.pending_removals {
        if is_valid_store_id(&entry) && !cleaned_pending.contains(&entry) {
            cleaned_pending.push(entry);
        } else {
            dirty = true;
        }
    }
    parsed.pending_removals = cleaned_pending;
    if let Some(ref mut active) = parsed.active {
        if active.pairing_id.is_empty()
            || active.identity_key.is_empty()
            || !is_valid_store_id(&active.store_id)
        {
            parsed.active = None;
            dirty = true;
        } else if active.port == Some(0) {
            active.port = None;
            dirty = true;
        }
    }
    Ok((parsed, dirty))
}

fn write_state(config_root: &Path, state: &OriginState) -> Result<(), OriginError> {
    let bytes = serde_json::to_vec(state).map_err(|error| {
        OriginError::io(
            "state",
            "serialize",
            io::Error::new(io::ErrorKind::InvalidData, error),
        )
    })?;
    atomic_write_bytes(&config_root.join(ORIGIN_STATE_FILENAME), &bytes)
        .map_err(OriginError::from_private_file)
}

fn push_unique_store_id(pending: &mut Vec<String>, store_id: &str) {
    if is_valid_store_id(store_id) && !pending.iter().any(|existing| existing == store_id) {
        pending.push(store_id.to_owned());
    }
}

fn ensure_store_directories(
    config_root: &Path,
    store_id: &str,
) -> Result<(PathBuf, PathBuf), OriginError> {
    let viewer_root = config_root.join(VIEWER_STORAGE_DIRNAME);
    let store_root = viewer_root.join(store_id);
    let data_dir = store_root.join("data");
    let cache_dir = store_root.join("cache");
    for dir in [&viewer_root, &store_root, &data_dir, &cache_dir] {
        ensure_private_directory(dir).map_err(OriginError::from_private_file)?;
    }
    Ok((data_dir, cache_dir))
}

fn is_safe_single_name(name: &OsStr) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes != b"."
        && bytes != b".."
        && !bytes.contains(&b'/')
        && !bytes.contains(&0)
}

fn list_dir_names(dir_fd: &File) -> io::Result<Vec<OsString>> {
    let mut names = Vec::new();
    let mut buf = vec![MaybeUninit::<u8>::uninit(); 4096];
    let mut reader = RawDir::new(dir_fd, &mut buf);
    while let Some(entry) = reader.next() {
        let entry = entry.map_err(io::Error::from)?;
        let raw = entry.file_name().to_bytes();
        if raw == b"." || raw == b".." {
            continue;
        }
        names.push(OsString::from_vec(raw.to_vec()));
    }
    Ok(names)
}

fn remove_entry_no_follow(parent_fd: &File, name: &OsStr) -> io::Result<()> {
    if !is_safe_single_name(name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid directory entry name",
        ));
    }
    let stat = match rustix::fs::statat(parent_fd, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => stat,
        Err(Errno::NOENT) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
        return match rustix::fs::unlinkat(parent_fd, name, AtFlags::empty()) {
            Ok(()) | Err(Errno::NOENT) => Ok(()),
            Err(error) => Err(error.into()),
        };
    }
    let child_fd = match rustix::fs::openat(
        parent_fd,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => File::from(fd),
        Err(Errno::NOENT) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let owner_rwx = Mode::RUSR | Mode::WUSR | Mode::XUSR;
    if !Mode::from_raw_mode(stat.st_mode).contains(owner_rwx) {
        let _ = rustix::fs::fchmod(&child_fd, owner_rwx);
    }
    let children = list_dir_names(&child_fd)?;
    let mut first_error = None;
    for child in children {
        if let Err(error) = remove_entry_no_follow(&child_fd, &child)
            && first_error.is_none()
        {
            first_error = Some(error);
        }
    }
    drop(child_fd);
    if let Some(error) = first_error {
        return Err(error);
    }
    match rustix::fs::unlinkat(parent_fd, name, AtFlags::REMOVEDIR) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn drain_locked(
    root_fd: &File,
    state: &mut OriginState,
    remover: &mut dyn FnMut(&File, &OsStr) -> io::Result<()>,
) -> Result<(bool, bool), OriginError> {
    let active_store = state
        .active
        .as_ref()
        .map(|active| active.store_id.as_str())
        .map(str::to_owned);
    let viewer_fd = open_viewer_dir_if_present(root_fd)?;
    let Some(viewer_fd) = viewer_fd else {
        let changed = !state.pending_removals.is_empty();
        state.pending_removals.clear();
        return Ok((changed, false));
    };

    let mut remaining_pending = Vec::new();
    let mut any_remaining = false;
    let mut tried = Vec::<OsString>::new();

    for store_id in state.pending_removals.drain(..) {
        if active_store.as_deref() == Some(store_id.as_str()) || !is_valid_store_id(&store_id) {
            continue;
        }
        let name = OsString::from(&store_id);
        tried.push(name.clone());
        match remover(&viewer_fd, &name) {
            Ok(()) => {}
            Err(_) => {
                push_unique_store_id(&mut remaining_pending, &store_id);
                any_remaining = true;
            }
        }
    }

    let entries =
        list_dir_names(&viewer_fd).map_err(|error| OriginError::io("viewer_dir", "list", error))?;
    for entry in entries {
        if active_store
            .as_deref()
            .is_some_and(|active| entry.as_bytes() == active.as_bytes())
        {
            continue;
        }
        if tried.iter().any(|seen| seen == &entry) {
            continue;
        }
        match remover(&viewer_fd, &entry) {
            Ok(()) => {}
            Err(_) => {
                if let Some(text) = entry.to_str() {
                    push_unique_store_id(&mut remaining_pending, text);
                }
                any_remaining = true;
            }
        }
    }

    drop(viewer_fd);
    state.pending_removals = remaining_pending;
    Ok((true, any_remaining))
}

fn finalize_empty_state(root_fd: &File, any_remaining: bool) {
    if any_remaining {
        return;
    }
    let _ = rustix::fs::unlinkat(root_fd, ORIGIN_STATE_FILENAME, AtFlags::empty());
    let _ = rustix::fs::unlinkat(root_fd, VIEWER_STORAGE_DIRNAME, AtFlags::REMOVEDIR);
    // Intentionally keep ORIGIN_LOCK_FILENAME so concurrent callers never split lock inodes.
}

pub(crate) fn prepare_for_pairing(
    config_root: &Path,
    pairing_id: &str,
    identity_key: &str,
) -> Result<PreparedOrigin, OriginError> {
    prepare_for_pairing_with_remover(
        config_root,
        pairing_id,
        identity_key,
        &mut remove_entry_no_follow,
    )
}

fn prepare_for_pairing_with_remover(
    config_root: &Path,
    pairing_id: &str,
    identity_key: &str,
    remover: &mut dyn FnMut(&File, &OsStr) -> io::Result<()>,
) -> Result<PreparedOrigin, OriginError> {
    if pairing_id.is_empty() {
        return Err(OriginError::InvalidInput("pairing_id"));
    }
    if identity_key.is_empty() {
        return Err(OriginError::InvalidInput("identity_key"));
    }
    let root_fd = open_root_dir(config_root)?;
    let _lock = OriginLock::acquire(&root_fd)?;
    let (mut state, mut dirty) = read_state(&root_fd)?;
    let reused = state.active.as_ref().is_some_and(|active| {
        active.pairing_id == pairing_id
            && active.identity_key == identity_key
            && is_valid_store_id(&active.store_id)
    });

    if !reused {
        if let Some(previous) = state.active.take() {
            push_unique_store_id(&mut state.pending_removals, &previous.store_id);
        }
        let viewer_fd = open_viewer_dir_if_present(&root_fd)?;
        let store_id = generate_store_id(&state.pending_removals, viewer_fd.as_ref())?;
        drop(viewer_fd);
        state.active = Some(ActiveOrigin {
            pairing_id: pairing_id.to_owned(),
            identity_key: identity_key.to_owned(),
            store_id,
            port: None,
        });
        write_state(config_root, &state)?;
        dirty = false;
    }

    let active = state
        .active
        .as_ref()
        .ok_or(OriginError::InvalidTarget("state"))?;
    let store_id = active.store_id.clone();
    let preferred_port = active.port.filter(|&port| port > 0);
    let (data_dir, cache_dir) = ensure_store_directories(config_root, &store_id)?;

    let before_pending = state.pending_removals.clone();
    let (_, _) = drain_locked(&root_fd, &mut state, remover)?;
    if dirty || state.pending_removals != before_pending {
        write_state(config_root, &state)?;
    }

    Ok(PreparedOrigin {
        store_id,
        data_dir,
        cache_dir,
        preferred_port,
    })
}

pub(crate) fn record_port(
    config_root: &Path,
    pairing_id: &str,
    identity_key: &str,
    port: u16,
) -> Result<(), OriginError> {
    if port == 0 || pairing_id.is_empty() || identity_key.is_empty() {
        return Ok(());
    }
    if nothing_present_fast(config_root) {
        return Ok(());
    }
    let root_fd = open_root_dir(config_root)?;
    let _lock = OriginLock::acquire(&root_fd)?;
    let (mut state, _) = read_state(&root_fd)?;
    let Some(active) = state.active.as_mut() else {
        return Ok(());
    };
    if active.pairing_id != pairing_id || active.identity_key != identity_key {
        return Ok(());
    }
    if active.port == Some(port) {
        return Ok(());
    }
    active.port = Some(port);
    write_state(config_root, &state)
}

pub(crate) fn forget(config_root: &Path) -> Result<ForgetOutcome, OriginError> {
    forget_with_remover(config_root, &mut remove_entry_no_follow)
}

fn forget_with_remover(
    config_root: &Path,
    remover: &mut dyn FnMut(&File, &OsStr) -> io::Result<()>,
) -> Result<ForgetOutcome, OriginError> {
    if nothing_present_fast(config_root) {
        return Ok(ForgetOutcome::Clean);
    }
    let root_fd = open_root_dir(config_root)?;
    let _lock = OriginLock::acquire(&root_fd)?;
    let (mut state, dirty) = read_state(&root_fd)?;
    let had_active = state.active.is_some();
    if let Some(previous) = state.active.take() {
        push_unique_store_id(&mut state.pending_removals, &previous.store_id);
    }
    let state_exists = !matches!(
        rustix::fs::statat(&root_fd, ORIGIN_STATE_FILENAME, AtFlags::SYMLINK_NOFOLLOW),
        Err(Errno::NOENT)
    );
    if had_active || dirty || (!state.pending_removals.is_empty() && !state_exists) {
        // Persist cleared active state and queued removals before unlinking any directory.
        write_state(config_root, &state)?;
    }

    let before_pending = state.pending_removals.clone();
    let (_, any_remaining) = drain_locked(&root_fd, &mut state, remover)?;
    if state.pending_removals.is_empty() && !any_remaining {
        finalize_empty_state(&root_fd, false);
        Ok(ForgetOutcome::Clean)
    } else {
        if state.pending_removals != before_pending || !state_exists {
            write_state(config_root, &state)?;
        }
        Ok(ForgetOutcome::Deferred)
    }
}

pub(crate) fn drain_pending(config_root: &Path) -> Result<ForgetOutcome, OriginError> {
    drain_pending_with_remover(config_root, &mut remove_entry_no_follow)
}

fn drain_pending_with_remover(
    config_root: &Path,
    remover: &mut dyn FnMut(&File, &OsStr) -> io::Result<()>,
) -> Result<ForgetOutcome, OriginError> {
    if nothing_present_fast(config_root) {
        return Ok(ForgetOutcome::Clean);
    }
    let root_fd = open_root_dir(config_root)?;
    let _lock = OriginLock::acquire(&root_fd)?;
    let (mut state, dirty) = read_state(&root_fd)?;
    let before_pending = state.pending_removals.clone();
    let (_, any_remaining) = drain_locked(&root_fd, &mut state, remover)?;
    if state.active.is_none() && state.pending_removals.is_empty() && !any_remaining {
        finalize_empty_state(&root_fd, false);
        return Ok(ForgetOutcome::Clean);
    }
    if dirty || state.pending_removals != before_pending {
        write_state(config_root, &state)?;
    }
    Ok(if state.pending_removals.is_empty() && !any_remaining {
        ForgetOutcome::Clean
    } else {
        ForgetOutcome::Deferred
    })
}

pub(crate) fn forget_or_warn(config_root: &Path, reason: &'static str) {
    if let Err(error) = forget(config_root) {
        tracing::warn!(%error, reason, "Failed to clear journal viewer origin state");
    }
}

pub(crate) fn drain_pending_or_warn(config_root: &Path, reason: &'static str) {
    if let Err(error) = drain_pending(config_root) {
        tracing::warn!(%error, reason, "Failed to drain deferred journal viewer origin removals");
    }
}

#[cfg(test)]
pub(crate) fn active_store_id_for_test(config_root: &Path) -> Option<String> {
    let bytes = fs::read(config_root.join(ORIGIN_STATE_FILENAME)).ok()?;
    let state: OriginState = serde_json::from_slice(&bytes).ok()?;
    state.active.map(|active| active.store_id)
}

#[cfg(test)]
pub(crate) fn active_port_for_test(config_root: &Path) -> Option<u16> {
    let bytes = fs::read(config_root.join(ORIGIN_STATE_FILENAME)).ok()?;
    let state: OriginState = serde_json::from_slice(&bytes).ok()?;
    state.active.and_then(|active| active.port)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    #[test]
    fn prepare_creates_private_opaque_directories_and_reuses_same_pairing() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let pairing = "pairing-alpha-cert-digest";
        let identity = "urn:solstone:instance-alpha:aabbccdd";

        let first = prepare_for_pairing(root, pairing, identity).unwrap();
        assert!(is_valid_store_id(&first.store_id));
        assert!(!first.store_id.contains("alpha"));
        assert!(!first.store_id.contains("pairing"));
        assert!(!first.store_id.contains("instance"));
        assert_eq!(first.preferred_port, None);
        assert_eq!(
            fs::symlink_metadata(root.join(ORIGIN_STATE_FILENAME))
                .unwrap()
                .mode()
                & 0o777,
            0o600
        );
        for dir in [
            root.join(VIEWER_STORAGE_DIRNAME),
            root.join(VIEWER_STORAGE_DIRNAME).join(&first.store_id),
            first.data_dir.clone(),
            first.cache_dir.clone(),
        ] {
            assert_eq!(fs::symlink_metadata(&dir).unwrap().mode() & 0o777, 0o700);
        }

        fs::write(first.data_dir.join("localstorage.db"), b"pin-lock").unwrap();
        fs::write(first.cache_dir.join("entry"), b"cached").unwrap();
        record_port(root, pairing, identity, 43123).unwrap();

        let second = prepare_for_pairing(root, pairing, identity).unwrap();
        assert_eq!(second.store_id, first.store_id);
        assert_eq!(second.preferred_port, Some(43123));
        assert_eq!(
            fs::read(second.data_dir.join("localstorage.db")).unwrap(),
            b"pin-lock"
        );
        assert_eq!(fs::read(second.cache_dir.join("entry")).unwrap(), b"cached");
    }

    #[test]
    fn record_port_ignores_zero_stale_pairing_and_forgotten_state() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let prepared = prepare_for_pairing(root, "pair-1", "jid-1:0102").unwrap();
        record_port(root, "pair-1", "jid-1:0102", 41111).unwrap();
        let before = fs::read(root.join(ORIGIN_STATE_FILENAME)).unwrap();

        record_port(root, "pair-1", "jid-1:0102", 0).unwrap();
        assert_eq!(fs::read(root.join(ORIGIN_STATE_FILENAME)).unwrap(), before);

        record_port(root, "pair-2", "jid-1:0102", 42222).unwrap();
        assert_eq!(fs::read(root.join(ORIGIN_STATE_FILENAME)).unwrap(), before);

        record_port(root, "pair-1", "jid-2:0102", 43333).unwrap();
        assert_eq!(fs::read(root.join(ORIGIN_STATE_FILENAME)).unwrap(), before);
        assert_eq!(active_port_for_test(root), Some(41111));

        assert_eq!(forget(root).unwrap(), ForgetOutcome::Clean);
        assert!(
            !root
                .join(VIEWER_STORAGE_DIRNAME)
                .join(&prepared.store_id)
                .exists()
        );
        assert!(!root.join(ORIGIN_STATE_FILENAME).exists());

        record_port(root, "pair-1", "jid-1:0102", 44444).unwrap();
        assert!(!root.join(ORIGIN_STATE_FILENAME).exists());
        assert_eq!(active_store_id_for_test(root), None);
    }

    #[test]
    fn rotates_and_wipes_on_new_pairing_id_same_instance_and_on_identity_change() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let first = prepare_for_pairing(root, "pair-a", "same-instance:aa11").unwrap();
        record_port(root, "pair-a", "same-instance:aa11", 40100).unwrap();
        fs::write(first.data_dir.join("state"), b"first").unwrap();

        // Re-pair to the exact same instance_id with a new credential/pairing_id.
        let second = prepare_for_pairing(root, "pair-b", "same-instance:aa11").unwrap();
        assert_ne!(second.store_id, first.store_id);
        assert_eq!(second.preferred_port, None);
        assert!(!first.data_dir.exists());
        assert!(
            !root
                .join(VIEWER_STORAGE_DIRNAME)
                .join(&first.store_id)
                .exists()
        );

        record_port(root, "pair-b", "same-instance:aa11", 40200).unwrap();
        fs::write(second.data_dir.join("state"), b"second").unwrap();

        // Same pairing_id with a changed identity_key.
        let third = prepare_for_pairing(root, "pair-b", "other-instance:bb22").unwrap();
        assert_ne!(third.store_id, second.store_id);
        assert_eq!(third.preferred_port, None);
        assert!(!second.data_dir.exists());

        // Sequential creation after forget allocates a fresh store_id even for the same key.
        assert_eq!(forget(root).unwrap(), ForgetOutcome::Clean);
        let fourth = prepare_for_pairing(root, "pair-b", "other-instance:bb22").unwrap();
        assert_ne!(fourth.store_id, third.store_id);
        assert_eq!(fourth.preferred_port, None);
    }

    #[test]
    fn symlink_safety_covers_top_level_nested_0500_and_root_targets() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("config");
        fs::create_dir(&root).unwrap();
        let outside_top = temp.path().join("outside-top");
        let outside_nested = temp.path().join("outside-nested");
        fs::create_dir(&outside_top).unwrap();
        fs::create_dir(&outside_nested).unwrap();
        fs::write(outside_top.join("keep"), b"top-sentinel").unwrap();
        fs::write(outside_nested.join("keep"), b"nested-sentinel").unwrap();

        let prepared = prepare_for_pairing(&root, "pair-1", "jid-1:01").unwrap();
        symlink(
            &outside_top,
            root.join(VIEWER_STORAGE_DIRNAME).join("top-link"),
        )
        .unwrap();
        let nested_dir = prepared.data_dir.join("sub");
        fs::create_dir(&nested_dir).unwrap();
        symlink(&outside_nested, nested_dir.join("nested-link")).unwrap();

        let readonly_dir = prepared.data_dir.join("readonly");
        fs::create_dir(&readonly_dir).unwrap();
        fs::write(readonly_dir.join("item"), b"x").unwrap();
        fs::set_permissions(&readonly_dir, fs::Permissions::from_mode(0o500)).unwrap();

        assert_eq!(forget(&root).unwrap(), ForgetOutcome::Clean);
        assert_eq!(fs::read(outside_top.join("keep")).unwrap(), b"top-sentinel");
        assert_eq!(
            fs::read(outside_nested.join("keep")).unwrap(),
            b"nested-sentinel"
        );
        assert!(!root.join(VIEWER_STORAGE_DIRNAME).exists());
        assert!(root.join(ORIGIN_LOCK_FILENAME).exists());

        // Symlinked config_root is rejected without following.
        let root_link = temp.path().join("root-link");
        symlink(&outside_top, &root_link).unwrap();
        assert!(matches!(
            prepare_for_pairing(&root_link, "pair-1", "jid-1:01"),
            Err(OriginError::InvalidTarget("config_root"))
        ));

        // Symlinked viewer dir is rejected without modifying target.
        let bad_viewer_root = temp.path().join("bad-viewer");
        fs::create_dir(&bad_viewer_root).unwrap();
        symlink(&outside_top, bad_viewer_root.join(VIEWER_STORAGE_DIRNAME)).unwrap();
        assert!(matches!(
            prepare_for_pairing(&bad_viewer_root, "pair-1", "jid-1:01"),
            Err(OriginError::InvalidTarget("viewer_dir"))
        ));
        assert!(matches!(
            forget(&bad_viewer_root),
            Err(OriginError::InvalidTarget("viewer_dir"))
        ));
        assert_eq!(fs::read(outside_top.join("keep")).unwrap(), b"top-sentinel");

        // Symlinked state file is rejected without overwriting target.
        let bad_state_root = temp.path().join("bad-state");
        fs::create_dir(&bad_state_root).unwrap();
        let target_file = temp.path().join("target.json");
        fs::write(&target_file, b"untouched").unwrap();
        symlink(&target_file, bad_state_root.join(ORIGIN_STATE_FILENAME)).unwrap();
        assert!(matches!(
            prepare_for_pairing(&bad_state_root, "pair-1", "jid-1:01"),
            Err(OriginError::InvalidTarget("state"))
        ));
        assert!(matches!(
            forget(&bad_state_root),
            Err(OriginError::InvalidTarget("state"))
        ));
        assert_eq!(fs::read(&target_file).unwrap(), b"untouched");
    }

    #[test]
    fn deferred_removal_persists_active_and_orphan_failures_until_retry() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let first = prepare_for_pairing(root, "pair-1", "jid-1:01").unwrap();
        record_port(root, "pair-1", "jid-1:01", 45555).unwrap();
        let orphan_id = "0123456789abcdef0123456789abcdef";
        fs::create_dir(root.join(VIEWER_STORAGE_DIRNAME).join(orphan_id)).unwrap();

        let outcome = forget_with_remover(root, &mut |_parent, _name| {
            Err(io::Error::from_raw_os_error(Errno::NOTEMPTY.raw_os_error()))
        })
        .unwrap();
        assert_eq!(outcome, ForgetOutcome::Deferred);
        assert_eq!(active_store_id_for_test(root), None);
        assert_eq!(active_port_for_test(root), None);
        let persisted: OriginState =
            serde_json::from_slice(&fs::read(root.join(ORIGIN_STATE_FILENAME)).unwrap()).unwrap();
        assert!(persisted.pending_removals.contains(&first.store_id));
        assert!(persisted.pending_removals.contains(&orphan_id.to_owned()));
        assert!(
            root.join(VIEWER_STORAGE_DIRNAME)
                .join(&first.store_id)
                .exists()
        );
        assert!(root.join(VIEWER_STORAGE_DIRNAME).join(orphan_id).exists());

        // Subsequent drain retries and cleans up, keeping the lock file in place.
        assert_eq!(drain_pending(root).unwrap(), ForgetOutcome::Clean);
        assert!(!root.join(VIEWER_STORAGE_DIRNAME).exists());
        assert!(!root.join(ORIGIN_STATE_FILENAME).exists());
        assert!(root.join(ORIGIN_LOCK_FILENAME).exists());

        // Also verify retry during prepare_for_pairing clears deferred removal.
        let second = prepare_for_pairing(root, "pair-2", "jid-2:02").unwrap();
        assert_eq!(
            forget_with_remover(root, &mut |_parent, _name| {
                Err(io::Error::other("busy"))
            })
            .unwrap(),
            ForgetOutcome::Deferred
        );
        let third = prepare_for_pairing(root, "pair-2", "jid-2:02").unwrap();
        assert_ne!(third.store_id, second.store_id);
        assert_eq!(third.preferred_port, None);
        assert!(
            !root
                .join(VIEWER_STORAGE_DIRNAME)
                .join(&second.store_id)
                .exists()
        );
        let after: OriginState =
            serde_json::from_slice(&fs::read(root.join(ORIGIN_STATE_FILENAME)).unwrap()).unwrap();
        assert!(after.pending_removals.is_empty());
    }

    #[test]
    fn corrupt_state_recovers_and_sweeps_orphans_and_clean_forget_is_noop() {
        let clean = tempfile::tempdir().unwrap();
        assert_eq!(forget(clean.path()).unwrap(), ForgetOutcome::Clean);
        assert_eq!(fs::read_dir(clean.path()).unwrap().count(), 0);

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let orphan = root
            .join(VIEWER_STORAGE_DIRNAME)
            .join("fedcba9876543210fedcba9876543210");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(orphan.join("leftover"), b"old").unwrap();
        fs::write(root.join(ORIGIN_STATE_FILENAME), b"{not-json").unwrap();

        let prepared = prepare_for_pairing(root, "pair-1", "jid-1:01").unwrap();
        assert_eq!(prepared.preferred_port, None);
        assert!(!orphan.exists());
        assert!(prepared.data_dir.is_dir());
    }

    #[test]
    fn error_format_never_contains_owner_paths() {
        let secret = "/secret/owner/journal-config";
        let error = prepare_for_pairing(Path::new(secret), "pair-1", "jid-1:01").unwrap_err();
        assert!(!format!("{error}").contains(secret));
        assert!(!format!("{error:?}").contains(secret));
    }
}
