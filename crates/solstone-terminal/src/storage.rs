// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rustix::fd::AsFd;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MetadataLifecycle {
    Creating,
    Open,
    Finalizing,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SessionMetadata {
    pub session: String,
    pub filename: String,
    pub last_frame_id: u64,
    pub durable_offset: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SegmentMetadata {
    pub schema_version: u32,
    pub lifecycle: MetadataLifecycle,
    pub incomplete_dir: String,
    pub finalized_dir: String,
    pub start_wall_unix_nanos: i128,
    pub local_offset_seconds: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz: Option<String>,
    /// Segment length bounded to `[1 s, segment interval]`; names `finalized_dir`.
    pub elapsed_nanos: u64,
    pub last_durable_frame_id: u64,
    pub durable_frame_count: u64,
    pub has_durable_frames: bool,
    #[serde(default)]
    pub activity_durable_offset: u64,
    pub sessions: BTreeMap<String, SessionMetadata>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CaptureTime {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz: Option<String>,
    pub utc_offset_seconds: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CaptureTimeLoad {
    Absent,
    Present(CaptureTime),
    Unreadable,
}

pub fn capture_time_path(stream_dir: &Path, finalized_name: &str) -> PathBuf {
    stream_dir.join(format!("{finalized_name}.zone.json"))
}

pub fn write_capture_time(
    stream_dir: &Path,
    finalized_name: &str,
    capture_time: &CaptureTime,
) -> Result<(), StorageError> {
    let bytes = serde_json::to_vec(capture_time).map_err(StorageError::Serialize)?;
    let path = capture_time_path(stream_dir, finalized_name);
    atomic_write_bytes(&path, stream_dir, &bytes)
}

pub fn load_capture_time(path: &Path) -> CaptureTimeLoad {
    let mut file = match open_regular_readonly(path) {
        Ok(file) => file,
        Err(StorageError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return CaptureTimeLoad::Absent;
        }
        Err(_) => return CaptureTimeLoad::Unreadable,
    };
    let mut bytes = Vec::new();
    if file.read_to_end(&mut bytes).is_err() {
        return CaptureTimeLoad::Unreadable;
    }
    match serde_json::from_slice::<CaptureTime>(&bytes) {
        Ok(capture_time) => CaptureTimeLoad::Present(capture_time),
        Err(_) => CaptureTimeLoad::Unreadable,
    }
}

impl SegmentMetadata {
    pub const SCHEMA_VERSION: u32 = 1;

    pub fn to_bytes(&self) -> Result<Vec<u8>, StorageError> {
        let mut bytes = serde_json::to_vec(self).map_err(StorageError::Serialize)?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

pub struct AppendFrame<'a> {
    pub filename: &'a str,
    pub previous_offset: u64,
    pub bytes: &'a [u8],
    pub proposed_metadata: SegmentMetadata,
}

#[derive(Debug)]
pub struct DurableAppend {
    metadata: SegmentMetadata,
}

impl DurableAppend {
    pub fn accepted(metadata: SegmentMetadata) -> Self {
        Self { metadata }
    }

    pub fn into_metadata(self) -> SegmentMetadata {
        self.metadata
    }
}

pub trait DurableStorage: Send {
    fn append_frame(&mut self, frame: AppendFrame<'_>) -> Result<DurableAppend, StorageError>;
    fn write_metadata(&mut self, metadata: &SegmentMetadata) -> Result<(), StorageError>;
    fn sync_and_close(&mut self) -> Result<(), StorageError>;
    fn open_handle_count(&self) -> usize;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StorageStage {
    Append,
    Flush,
    JsonFsync,
    Metadata,
    Rollback,
}

#[derive(Clone, Debug, Default)]
pub struct FaultPlan {
    stages: VecDeque<StorageStage>,
}

impl FaultPlan {
    pub fn at(stages: impl IntoIterator<Item = StorageStage>) -> Self {
        Self {
            stages: stages.into_iter().collect(),
        }
    }

    fn fail(&mut self, stage: StorageStage) -> std::io::Result<()> {
        if self.stages.front() == Some(&stage) {
            self.stages.pop_front();
            return Err(std::io::Error::other(format!("injected {stage:?} failure")));
        }
        Ok(())
    }
}

struct OpenJsonl {
    file: File,
    dir_synced: bool,
}

pub struct FileStorage {
    segment_dir: PathBuf,
    metadata_path: PathBuf,
    stream_dir: PathBuf,
    handles: BTreeMap<String, OpenJsonl>,
    last_metadata_bytes: Option<Vec<u8>>,
    faults: FaultPlan,
    #[cfg(test)]
    dir_sync_calls: usize,
    #[cfg(test)]
    metadata_read_calls: usize,
}

impl FileStorage {
    pub fn with_faults(
        segment_dir: PathBuf,
        metadata_path: PathBuf,
        stream_dir: PathBuf,
        faults: FaultPlan,
    ) -> Self {
        Self {
            segment_dir,
            metadata_path,
            stream_dir,
            handles: BTreeMap::new(),
            last_metadata_bytes: None,
            faults,
            #[cfg(test)]
            dir_sync_calls: 0,
            #[cfg(test)]
            metadata_read_calls: 0,
        }
    }

    fn handle(&mut self, filename: &str) -> Result<&mut OpenJsonl, StorageError> {
        if !self.handles.contains_key(filename) {
            let path = self.segment_dir.join(filename);
            let descriptor = rustix::fs::open(
                &path,
                rustix::fs::OFlags::CREATE
                    | rustix::fs::OFlags::RDWR
                    | rustix::fs::OFlags::CLOEXEC
                    | rustix::fs::OFlags::NOFOLLOW,
                rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
            )
            .map_err(|source| StorageError::Io {
                stage: "open JSONL",
                path: path.clone(),
                source: source.into(),
            })?;
            let file = File::from(descriptor);
            file.set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|source| StorageError::Io {
                    stage: "set JSONL permissions",
                    path: path.clone(),
                    source,
                })?;
            let metadata = file.metadata().map_err(|source| StorageError::Io {
                stage: "inspect JSONL",
                path: path.clone(),
                source,
            })?;
            if !metadata.is_file() {
                return Err(StorageError::InvalidTarget(path));
            }
            self.handles.insert(
                filename.to_owned(),
                OpenJsonl {
                    file,
                    dir_synced: false,
                },
            );
        }
        Ok(self
            .handles
            .get_mut(filename)
            .expect("newly inserted JSONL handle"))
    }

    fn rollback(&mut self, filename: &str, offset: u64) -> Result<(), StorageError> {
        self.faults
            .fail(StorageStage::Rollback)
            .map_err(|source| StorageError::Io {
                stage: "rollback injection",
                path: self.segment_dir.join(filename),
                source,
            })?;
        let path = self.segment_dir.join(filename);
        let Some(entry) = self.handles.get_mut(filename) else {
            return Ok(());
        };
        let file = &mut entry.file;
        file.set_len(offset).map_err(|source| StorageError::Io {
            stage: "truncate rollback",
            path: path.clone(),
            source,
        })?;
        file.seek(SeekFrom::Start(offset))
            .map_err(|source| StorageError::Io {
                stage: "seek rollback",
                path: path.clone(),
                source,
            })?;
        file.flush().map_err(|source| StorageError::Io {
            stage: "flush rollback",
            path: path.clone(),
            source,
        })?;
        file.sync_all().map_err(|source| StorageError::Io {
            stage: "fsync rollback",
            path,
            source,
        })
    }

    fn append_inner(&mut self, frame: &AppendFrame<'_>) -> Result<(), StorageError> {
        let path = self.segment_dir.join(frame.filename);
        let append_fault = self.faults.fail(StorageStage::Append).err();
        let flush_fault = self.faults.fail(StorageStage::Flush).err();
        let fsync_fault = self.faults.fail(StorageStage::JsonFsync).err();
        let entry = self.handle(frame.filename)?;
        let needs_dir_sync = !entry.dir_synced;
        let file = &mut entry.file;
        let length = file.metadata().map_err(|source| StorageError::Io {
            stage: "inspect append offset",
            path: path.clone(),
            source,
        })?;
        if length.len() != frame.previous_offset {
            return Err(StorageError::OffsetMismatch {
                path,
                expected: frame.previous_offset,
                actual: length.len(),
            });
        }
        file.seek(SeekFrom::Start(frame.previous_offset))
            .map_err(|source| StorageError::Io {
                stage: "seek append",
                path: path.clone(),
                source,
            })?;
        if let Some(source) = append_fault {
            let partial = frame.bytes.len().div_ceil(2);
            file.write_all(&frame.bytes[..partial])
                .map_err(|write_source| StorageError::Io {
                    stage: "partial append",
                    path: path.clone(),
                    source: write_source,
                })?;
            return Err(StorageError::Io {
                stage: "append injection",
                path,
                source,
            });
        }
        file.write_all(frame.bytes)
            .map_err(|source| StorageError::Io {
                stage: "append",
                path: path.clone(),
                source,
            })?;
        if let Some(source) = flush_fault {
            return Err(StorageError::Io {
                stage: "flush injection",
                path: path.clone(),
                source,
            });
        }
        file.flush().map_err(|source| StorageError::Io {
            stage: "flush",
            path: path.clone(),
            source,
        })?;
        if let Some(source) = fsync_fault {
            return Err(StorageError::Io {
                stage: "JSONL fsync injection",
                path: path.clone(),
                source,
            });
        }
        file.sync_all().map_err(|source| StorageError::Io {
            stage: "fsync JSONL",
            path: path.clone(),
            source,
        })?;
        if needs_dir_sync {
            sync_directory(&self.segment_dir)?;
            #[cfg(test)]
            {
                self.dir_sync_calls += 1;
            }
            self.handles
                .get_mut(frame.filename)
                .expect("open JSONL handle")
                .dir_synced = true;
        }
        Ok(())
    }
}

pub fn open_regular_readonly(path: &Path) -> Result<File, StorageError> {
    open_regular_readonly_from(rustix::fs::CWD, path, path)
}

pub fn open_regular_readonly_at(
    directory: &File,
    name: &str,
    path: &Path,
) -> Result<File, StorageError> {
    open_regular_readonly_from(directory, Path::new(name), path)
}

fn open_regular_readonly_from(
    directory: impl AsFd,
    target: &Path,
    path: &Path,
) -> Result<File, StorageError> {
    let descriptor = rustix::fs::openat(
        directory,
        target,
        rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NOFOLLOW,
        rustix::fs::Mode::empty(),
    )
    .map_err(|source| StorageError::Io {
        stage: "open regular file",
        path: path.to_owned(),
        source: source.into(),
    })?;
    validate_regular_file(File::from(descriptor), path)
}

fn validate_regular_file(file: File, path: &Path) -> Result<File, StorageError> {
    let metadata = file.metadata().map_err(|source| StorageError::Io {
        stage: "inspect regular file",
        path: path.to_owned(),
        source,
    })?;
    if !metadata.is_file() {
        return Err(StorageError::InvalidTarget(path.to_owned()));
    }
    Ok(file)
}

pub fn open_directory_readonly(path: &Path) -> Result<File, StorageError> {
    let descriptor = rustix::fs::open(
        path,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::DIRECTORY,
        rustix::fs::Mode::empty(),
    )
    .map_err(|source| StorageError::Io {
        stage: "open directory",
        path: path.to_owned(),
        source: source.into(),
    })?;
    let file = File::from(descriptor);
    let metadata = file.metadata().map_err(|source| StorageError::Io {
        stage: "inspect directory",
        path: path.to_owned(),
        source,
    })?;
    if !metadata.is_dir() {
        return Err(StorageError::InvalidTarget(path.to_owned()));
    }
    Ok(file)
}

impl DurableStorage for FileStorage {
    fn append_frame(&mut self, frame: AppendFrame<'_>) -> Result<DurableAppend, StorageError> {
        let proposed_bytes = frame.proposed_metadata.to_bytes()?;
        let previous_metadata = match &self.last_metadata_bytes {
            Some(bytes) => bytes.clone(),
            None => {
                #[cfg(test)]
                {
                    self.metadata_read_calls += 1;
                }
                fs::read(&self.metadata_path).map_err(|source| StorageError::Io {
                    stage: "read previous metadata",
                    path: self.metadata_path.clone(),
                    source,
                })?
            }
        };

        if let Err(append_error) = self.append_inner(&frame) {
            return match self.rollback(frame.filename, frame.previous_offset) {
                Ok(()) => Err(StorageError::Recoverable(Box::new(append_error))),
                Err(rollback_error) => {
                    self.last_metadata_bytes = None;
                    Err(StorageError::Poisoned {
                        operation: Box::new(append_error),
                        rollback: Box::new(rollback_error),
                    })
                }
            };
        }

        let metadata_result = self
            .faults
            .fail(StorageStage::Metadata)
            .map_err(|source| StorageError::Io {
                stage: "metadata injection",
                path: self.metadata_path.clone(),
                source,
            })
            .and_then(|()| {
                atomic_write_bytes(&self.metadata_path, &self.stream_dir, &proposed_bytes)
            });
        if let Err(metadata_error) = metadata_result {
            let json_rollback = self.rollback(frame.filename, frame.previous_offset);
            let metadata_rollback =
                atomic_write_bytes(&self.metadata_path, &self.stream_dir, &previous_metadata);
            return match (json_rollback, metadata_rollback) {
                (Ok(()), Ok(())) => {
                    self.last_metadata_bytes = Some(previous_metadata);
                    Err(StorageError::Recoverable(Box::new(metadata_error)))
                }
                (json, metadata) => {
                    self.last_metadata_bytes = None;
                    Err(StorageError::Poisoned {
                        operation: Box::new(metadata_error),
                        rollback: Box::new(StorageError::RollbackGroup {
                            json: json.err().map(Box::new),
                            metadata: metadata.err().map(Box::new),
                        }),
                    })
                }
            };
        }

        self.last_metadata_bytes = Some(proposed_bytes);
        Ok(DurableAppend::accepted(frame.proposed_metadata))
    }

    fn write_metadata(&mut self, metadata: &SegmentMetadata) -> Result<(), StorageError> {
        let bytes = metadata.to_bytes()?;
        match atomic_write_bytes(&self.metadata_path, &self.stream_dir, &bytes) {
            Ok(()) => {
                self.last_metadata_bytes = Some(bytes);
                Ok(())
            }
            Err(error) => {
                self.last_metadata_bytes = None;
                Err(error)
            }
        }
    }

    fn sync_and_close(&mut self) -> Result<(), StorageError> {
        let handles = std::mem::take(&mut self.handles);
        for (filename, mut entry) in handles {
            let path = self.segment_dir.join(filename);
            entry.file.flush().map_err(|source| StorageError::Io {
                stage: "final flush",
                path: path.clone(),
                source,
            })?;
            entry.file.sync_all().map_err(|source| StorageError::Io {
                stage: "final fsync",
                path,
                source,
            })?;
        }
        Ok(())
    }

    fn open_handle_count(&self) -> usize {
        self.handles.len()
    }
}

#[derive(Debug)]
pub enum StorageError {
    Serialize(serde_json::Error),
    InvalidTarget(PathBuf),
    OffsetMismatch {
        path: PathBuf,
        expected: u64,
        actual: u64,
    },
    Io {
        stage: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    Recoverable(Box<StorageError>),
    Poisoned {
        operation: Box<StorageError>,
        rollback: Box<StorageError>,
    },
    RollbackGroup {
        json: Option<Box<StorageError>>,
        metadata: Option<Box<StorageError>>,
    },
}

impl StorageError {
    pub fn is_poisoned(&self) -> bool {
        matches!(self, Self::Poisoned { .. })
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Serialize(error) => write!(formatter, "metadata serialization failed: {error}"),
            Self::InvalidTarget(path) => {
                write!(formatter, "invalid file target: {}", path.display())
            }
            Self::OffsetMismatch {
                path,
                expected,
                actual,
            } => write!(
                formatter,
                "{} has length {actual}, expected durable offset {expected}",
                path.display()
            ),
            Self::Io {
                stage,
                path,
                source,
            } => write!(formatter, "{stage} failed for {}: {source}", path.display()),
            Self::Recoverable(error) => write!(formatter, "append rolled back: {error}"),
            Self::Poisoned {
                operation,
                rollback,
            } => write!(
                formatter,
                "append failed and rollback failed: operation={operation}; rollback={rollback}"
            ),
            Self::RollbackGroup { json, metadata } => {
                write!(
                    formatter,
                    "rollback group failed (JSONL={}, metadata={})",
                    json.as_deref()
                        .map(ToString::to_string)
                        .unwrap_or_else(|| "ok".to_owned()),
                    metadata
                        .as_deref()
                        .map(ToString::to_string)
                        .unwrap_or_else(|| "ok".to_owned())
                )
            }
        }
    }
}

impl std::error::Error for StorageError {}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn atomic_write_metadata(
    path: &Path,
    parent: &Path,
    metadata: &SegmentMetadata,
) -> Result<(), StorageError> {
    atomic_write_bytes(path, parent, &metadata.to_bytes()?)
}

pub fn atomic_write_bytes(path: &Path, parent: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err(StorageError::InvalidTarget(path.to_owned()));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(StorageError::Io {
                stage: "inspect atomic write target",
                path: path.to_owned(),
                source,
            });
        }
    }
    let name = path
        .file_name()
        .ok_or_else(|| StorageError::InvalidTarget(path.to_owned()))?
        .to_string_lossy();
    let temporary = parent.join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let fault = {
            let mut state = ATOMIC_WRITE_FAULT.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(target) = &state.target {
                if target == path {
                    let fault = state.fault;
                    state.remaining = state.remaining.saturating_sub(1);
                    if state.remaining == 0 {
                        state.fault = None;
                        state.target = None;
                    }
                    fault
                } else {
                    None
                }
            } else if let Some(prefix) = &state.prefix {
                if path.starts_with(prefix) {
                    let fault = state.fault;
                    state.remaining = state.remaining.saturating_sub(1);
                    if state.remaining == 0 {
                        state.fault = None;
                        state.prefix = None;
                    }
                    fault
                } else {
                    None
                }
            } else if state.fault.is_some() {
                let fault = state.fault;
                state.remaining = state.remaining.saturating_sub(1);
                if state.remaining == 0 {
                    state.fault = None;
                }
                fault
            } else {
                None
            }
        };
        let descriptor = rustix::fs::open(
            &temporary,
            rustix::fs::OFlags::CREATE
                | rustix::fs::OFlags::EXCL
                | rustix::fs::OFlags::WRONLY
                | rustix::fs::OFlags::CLOEXEC
                | rustix::fs::OFlags::NOFOLLOW,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        )
        .map_err(|source| StorageError::Io {
            stage: "create metadata temporary",
            path: temporary.clone(),
            source: source.into(),
        })?;
        let mut file = File::from(descriptor);
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|source| StorageError::Io {
                stage: "set metadata permissions",
                path: temporary.clone(),
                source,
            })?;
        file.write_all(bytes).map_err(|source| StorageError::Io {
            stage: "write metadata",
            path: temporary.clone(),
            source,
        })?;
        file.flush().map_err(|source| StorageError::Io {
            stage: "flush metadata",
            path: temporary.clone(),
            source,
        })?;
        file.sync_all().map_err(|source| StorageError::Io {
            stage: "fsync metadata",
            path: temporary.clone(),
            source,
        })?;
        if matches!(fault, Some(AtomicWriteFault::FailBeforeRename)) {
            return Err(StorageError::Io {
                stage: "injected atomic write fault before rename",
                path: path.to_owned(),
                source: std::io::Error::other("injected atomic write fault before rename"),
            });
        }
        fs::rename(&temporary, path).map_err(|source| StorageError::Io {
            stage: "rename metadata",
            path: path.to_owned(),
            source,
        })?;
        if matches!(fault, Some(AtomicWriteFault::FailAfterRename)) {
            return Err(StorageError::Io {
                stage: "injected atomic write fault after rename",
                path: path.to_owned(),
                source: std::io::Error::other("injected atomic write fault after rename"),
            });
        }
        sync_directory(parent)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AtomicWriteFault {
    FailBeforeRename,
    FailAfterRename,
}

struct AtomicWriteFaultState {
    fault: Option<AtomicWriteFault>,
    target: Option<PathBuf>,
    prefix: Option<PathBuf>,
    remaining: u32,
}

static ATOMIC_WRITE_FAULT: std::sync::Mutex<AtomicWriteFaultState> =
    std::sync::Mutex::new(AtomicWriteFaultState {
        fault: None,
        target: None,
        prefix: None,
        remaining: 0,
    });

pub fn set_atomic_write_fault(fault: Option<AtomicWriteFault>) {
    let mut state = ATOMIC_WRITE_FAULT.lock().unwrap_or_else(|e| e.into_inner());
    state.fault = fault;
    state.target = None;
    state.prefix = None;
    state.remaining = if fault.is_some() { 1 } else { 0 };
}

/// Limit an injected atomic-write fault to one file. Integration tests run in
/// parallel, so an unrelated state publication must not consume a credential
/// persistence fault before its owner reaches the write.
pub fn set_atomic_write_fault_for_path(path: &Path, fault: Option<AtomicWriteFault>) {
    let mut state = ATOMIC_WRITE_FAULT.lock().unwrap_or_else(|e| e.into_inner());
    state.fault = fault;
    state.target = fault.map(|_| path.to_path_buf());
    state.prefix = None;
    state.remaining = if fault.is_some() { 1 } else { 0 };
}

pub fn set_atomic_write_fault_for_prefix(prefix: &Path, fault: AtomicWriteFault, times: u32) {
    let mut state = ATOMIC_WRITE_FAULT.lock().unwrap_or_else(|e| e.into_inner());
    state.fault = Some(fault);
    state.target = None;
    state.prefix = Some(prefix.to_path_buf());
    state.remaining = times;
}

pub fn sync_directory(path: &Path) -> Result<(), StorageError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|source| StorageError::Io {
            stage: "fsync directory",
            path: path.to_owned(),
            source,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempStorageDir(PathBuf);

    impl TempStorageDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "solstone-terminal-storage-{label}-{}-{id}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp storage dir");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempStorageDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct FaultResetGuard;

    impl Drop for FaultResetGuard {
        fn drop(&mut self) {
            set_atomic_write_fault(None);
        }
    }

    fn sample_metadata(frame_id: u64, offset: u64) -> SegmentMetadata {
        let mut sessions = BTreeMap::new();
        if frame_id > 0 {
            sessions.insert(
                "main".to_owned(),
                SessionMetadata {
                    session: "main".to_owned(),
                    filename: "tmux_main_screen.jsonl".to_owned(),
                    last_frame_id: frame_id,
                    durable_offset: offset,
                },
            );
        }
        SegmentMetadata {
            schema_version: SegmentMetadata::SCHEMA_VERSION,
            lifecycle: MetadataLifecycle::Open,
            incomplete_dir: "120000.incomplete".to_owned(),
            finalized_dir: "120000_005".to_owned(),
            start_wall_unix_nanos: 1_700_000_000_000_000_000,
            local_offset_seconds: 0,
            tz: Some("UTC".to_owned()),
            elapsed_nanos: 5_000_000_000,
            last_durable_frame_id: frame_id,
            durable_frame_count: frame_id,
            has_durable_frames: frame_id > 0,
            activity_durable_offset: 0,
            sessions,
        }
    }

    fn open_storage(label: &str, faults: FaultPlan) -> (TempStorageDir, FileStorage) {
        let dir = TempStorageDir::new(label);
        let stream_dir = dir.path().join("stream");
        let segment_dir = stream_dir.join("120000.incomplete");
        fs::create_dir_all(&segment_dir).expect("create segment dir");
        let metadata_path = stream_dir.join("120000.incomplete.meta");
        let initial = sample_metadata(0, 0);
        atomic_write_metadata(&metadata_path, &stream_dir, &initial).expect("seed metadata");
        let storage = FileStorage::with_faults(segment_dir, metadata_path, stream_dir, faults);
        (dir, storage)
    }

    #[test]
    fn dir_sync_retries_after_first_append_fault_and_tracks_each_filename_independently() {
        for stage in [
            StorageStage::Append,
            StorageStage::Flush,
            StorageStage::JsonFsync,
        ] {
            let (_dir, mut storage) =
                open_storage(&format!("fault-{stage:?}"), FaultPlan::at([stage]));
            let line1 = b"{\"frame\":1}\n";
            let err = storage
                .append_frame(AppendFrame {
                    filename: "tmux_main_screen.jsonl",
                    previous_offset: 0,
                    bytes: line1,
                    proposed_metadata: sample_metadata(1, line1.len() as u64),
                })
                .expect_err("first append must fail at injected stage");
            assert!(!err.is_poisoned());
            assert_eq!(
                storage.dir_sync_calls, 0,
                "failed first append at {stage:?} must not mark dir_synced"
            );

            // Retry of 1st append succeeds and performs the directory fsync once.
            storage
                .append_frame(AppendFrame {
                    filename: "tmux_main_screen.jsonl",
                    previous_offset: 0,
                    bytes: line1,
                    proposed_metadata: sample_metadata(1, line1.len() as u64),
                })
                .expect("retry succeeds");
            assert_eq!(storage.dir_sync_calls, 1);
            assert_eq!(storage.metadata_read_calls, 2);

            // 2nd append to the same filename skips both sync_directory and fs::read(.meta).
            let line2 = b"{\"frame\":2}\n";
            storage
                .append_frame(AppendFrame {
                    filename: "tmux_main_screen.jsonl",
                    previous_offset: line1.len() as u64,
                    bytes: line2,
                    proposed_metadata: sample_metadata(2, (line1.len() + line2.len()) as u64),
                })
                .expect("second append succeeds");
            assert_eq!(storage.dir_sync_calls, 1);
            assert_eq!(storage.metadata_read_calls, 2);

            // 1st append to a 2nd distinct filename in the same segment MUST sync_directory.
            let act1 = b"{\"kind\":\"terminal\"}\n";
            let mut m3 = sample_metadata(2, (line1.len() + line2.len()) as u64);
            m3.activity_durable_offset = act1.len() as u64;
            storage
                .append_frame(AppendFrame {
                    filename: "120000_desktop_activity.jsonl",
                    previous_offset: 0,
                    bytes: act1,
                    proposed_metadata: m3.clone(),
                })
                .expect("first activity append succeeds");
            assert_eq!(
                storage.dir_sync_calls, 2,
                "new filename in same segment must sync its directory entry"
            );
            assert_eq!(storage.metadata_read_calls, 2);

            // 2nd append to the 2nd filename skips sync_directory again.
            let act2 = b"{\"kind\":\"terminal\"}\n";
            m3.activity_durable_offset = (act1.len() + act2.len()) as u64;
            storage
                .append_frame(AppendFrame {
                    filename: "120000_desktop_activity.jsonl",
                    previous_offset: act1.len() as u64,
                    bytes: act2,
                    proposed_metadata: m3,
                })
                .expect("second activity append succeeds");
            assert_eq!(storage.dir_sync_calls, 2);
            assert_eq!(storage.metadata_read_calls, 2);
        }
    }

    #[test]
    fn write_metadata_fault_clears_cache_so_next_append_rereads_disk() {
        let (_dir, mut storage) = open_storage("meta-fault", FaultPlan::default());
        let line1 = b"{\"frame\":1}\n";
        storage
            .append_frame(AppendFrame {
                filename: "tmux_main_screen.jsonl",
                previous_offset: 0,
                bytes: line1,
                proposed_metadata: sample_metadata(1, line1.len() as u64),
            })
            .expect("first append");
        assert_eq!(storage.metadata_read_calls, 1);

        let meta_path = storage.metadata_path.clone();
        let _guard = FaultResetGuard;
        set_atomic_write_fault_for_path(&meta_path, Some(AtomicWriteFault::FailAfterRename));
        let mut finalizing = sample_metadata(1, line1.len() as u64);
        finalizing.lifecycle = MetadataLifecycle::Finalizing;
        storage
            .write_metadata(&finalizing)
            .expect_err("injected FailAfterRename must surface error");
        assert!(
            storage.last_metadata_bytes.is_none(),
            "failed write_metadata must invalidate cached bytes"
        );

        let line2 = b"{\"frame\":2}\n";
        storage
            .append_frame(AppendFrame {
                filename: "tmux_main_screen.jsonl",
                previous_offset: line1.len() as u64,
                bytes: line2,
                proposed_metadata: sample_metadata(2, (line1.len() + line2.len()) as u64),
            })
            .expect("append after write_metadata fault");
        assert_eq!(
            storage.metadata_read_calls, 2,
            "next append_frame after failed write_metadata must re-read metadata from disk"
        );
    }
}
