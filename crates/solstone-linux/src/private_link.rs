// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#[cfg(feature = "spl2")]
mod custody;
#[cfg(feature = "spl2")]
pub mod direct;
#[cfg(feature = "spl2")]
pub(crate) mod persistent;
pub(crate) mod takeout_photos;

use std::{
    fmt,
    fs::{self, File},
    future::Future,
    io::{self, Read},
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering},
    },
    time::Duration,
};

#[cfg(test)]
use reqwest::Method;
use reqwest::{RequestBuilder, StatusCode, Url, multipart};
use spl_core::bridge::{BridgeNames, RequestHead};
use spl_core::pairlink::{self, ParsedPairLink};
use spl_transport::credential::{Credential, EndpointAddr};
use spl_transport::{
    TransportError,
    client::{DialedCarrier, TokenPersistHook, TransportClient},
    journal_bridge::{
        AuthenticatedBridgeConfig, AuthenticatedBridgeHandle, AuthenticatedConnections,
        BootstrapMode, BridgeExtensions, BridgePolicy, BridgeStartError, BrowserAuthorizer,
        CapabilityGate, CarrierOpener, JournalBridgeConfig, JournalBridgeHandle,
        JournalBridgeStatusReader,
    },
};

use crate::config::{ConfigPaths, sanitize_link_authority, save_linked_stream};
use crate::private_file::{
    DurableWriteFault, NoWriteFault, PrivateFileError, atomic_write_bytes,
    atomic_write_bytes_guarded, ensure_private_directory, open_regular_readonly,
};

pub(crate) const CREDENTIALS_FILENAME: &str = "credentials.json";
const PRIVATE_STATE_LOCK_FILENAME: &str = ".solstone-linux.private-state.lock";
// Held in the capture root for the life of a run. The private-state lock above
// lives in the config root, and two processes with different config roots can
// share one capture root (the same HOME); without this, the second one's
// startup recovery takes the first one's live segment.
const CAPTURE_ROOT_LOCK_FILENAME: &str = ".solstone-linux.capture-root.lock";
pub(crate) const PRIVATE_STATE_READY_LOCK_FILENAME: &str =
    ".solstone-linux.private-state.ready.lock";
const MAX_PAIR_LINK_BYTES: u64 = 4096;
#[cfg(test)]
pub(crate) const DIRECT_PAIR_LINK_FOR_TEST: &str =
    "0G0QY00004EYJ001081G81860W40J2GB1G6GW3X0M6HA7955MTKTHADANEPAVBNF";
// Match the journal's outer HTTP limit. Producers keep their own bounds; the
// bridge streams through a credit-bounded stage.
pub(crate) const MAX_REQUEST_BODY_BYTES: u64 = 4 * 1024 * 1024 * 1024 + 1024 * 1024;
const LOOPBACK_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const LAN_CARRIER_TIMEOUT: Duration = Duration::from_secs(5);
const INGEST_TIMEOUT: Duration = Duration::from_secs(300);
// A 4 GiB save at 50 KiB/s can take almost a day over a slow relay.
const IMPORT_SAVE_TIMEOUT: Duration = Duration::from_secs(24 * 60 * 60);
// A single resumable chunk (up to 4 MiB) covers slow links while bounding hung puts.
const IMPORT_CHUNK_TIMEOUT: Duration = Duration::from_secs(300);
// Finalizing a 4 GiB upload checks the journal's saved hash and moves it into place.
const IMPORT_COMMIT_TIMEOUT: Duration = Duration::from_secs(600);
// Best-effort abort on owner cancel must return quickly even if the journal is unreachable.
const IMPORT_ABORT_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_IMPORT_RESPONSE_BYTES: usize = 64 * 1024;
const MAX_IMPORT_SOURCES_RESPONSE_BYTES: usize = 256 * 1024;
const MAX_FOLDER_PHOTOS_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const LISTING_TIMEOUT: Duration = Duration::from_secs(60);
// A journal probe is often the request that dials a fresh carrier, and the
// request timeout covers that dial. When a LAN endpoint does not answer, the
// LAN leg alone spends its full cap before the relay leg starts, so the probe
// budget is that cap plus room for the relay leg.
const RELAY_LEG_ALLOWANCE: Duration = Duration::from_secs(10);
pub(crate) const SYSTEM_STATUS_TIMEOUT: Duration =
    LAN_CARRIER_TIMEOUT.saturating_add(RELAY_LEG_ALLOWANCE);
// Retiring a client registration is a best-effort direct request that does not
// go through the bridge; it keeps its own short bound.
pub(crate) const RETIRE_REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const SYSTEM_STATUS_PATH: &str = "/api/system/status";
const TILES_PINS_PATH: &str = "/app/tiles/api/pins";
const MAX_TILES_PINS_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_TILES_PACKAGE_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_TILES_ERROR_BODY_BYTES: usize = 8 * 1024;
/// The journal's own bound on a `data` request body.
pub(crate) const MAX_TILE_DATA_REQUEST_BYTES: usize = 65_536;
const MAX_TILE_DATA_RESPONSE_BYTES: usize = 80 * 1024;
const SOCIAL_STATUS_PATH: &str = "/app/experiences/api/social/status";
const SOURCES_CATALOG_PATH: &str = "/app/sources/api/catalog";
const MAX_SOCIAL_STATUS_RESPONSE_BYTES: usize = 64 * 1024;
const MAX_SOURCES_CATALOG_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
pub(crate) const OBSERVER_HEADER_NAME: &str = "x-solstone-observer";
pub(crate) const PROTOCOL_VERSION_HEADER_NAME: &str = "x-solstone-protocol-version";
const ROUTE_CLASS_MARKER_HEADER_NAME: &str = "x-solstone-linux-route-class";
const INGEST_V3_ROUTE_CLASS: &str = "ingest-v3";
const INGEST_PATH: &str = "/app/devices/ingest";
const JOURNAL_MEDIA_PATH_PREFIX: &str = "/app/transcripts/api/serve_file/";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PrivateTargetKind {
    ConfigDirectory,
    Credential,
    Observer,
    Lock,
    PairingAnswer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PrivateIoOperation {
    EnsureDirectory,
    Canonicalize,
    Open,
    Inspect,
    Chmod,
    Lock,
    Read,
    Persist,
    Remove,
}

pub(crate) enum PrivateStateError {
    MalformedCredential,
    MalformedPairingAnswer,
    PairingCommitUncertain,
    CredentialChanged,
    InvalidTarget {
        kind: PrivateTargetKind,
    },
    Io {
        operation: PrivateIoOperation,
        source: io::Error,
    },
    LockContended,
    CaptureRootInUse,
    PairInputInvalid,
    InsecureRelay,
    PairWindowClosed,
    PairingFailed,
    BridgeUnavailable,
    BootstrapFailed,
    TokenPersistenceFailed,
    ShutdownFailed,
    HealthInitializationFailed,
}

impl fmt::Display for PrivateStateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedCredential => formatter.write_str("MalformedCredential"),
            Self::MalformedPairingAnswer => formatter.write_str("MalformedPairingAnswer"),
            Self::PairingCommitUncertain => formatter.write_str("PairingCommitUncertain"),
            Self::CredentialChanged => formatter.write_str("CredentialChanged"),
            Self::InvalidTarget { kind } => write!(formatter, "InvalidTarget({kind:?})"),
            Self::Io { operation, source } => {
                write!(formatter, "Io({operation:?}, {:?})", source.kind())
            }
            Self::LockContended => formatter.write_str("LockContended"),
            Self::CaptureRootInUse => formatter.write_str("CaptureRootInUse"),
            Self::PairInputInvalid => formatter.write_str("PairInputInvalid"),
            Self::InsecureRelay => formatter.write_str("InsecureRelay"),
            Self::PairWindowClosed => formatter.write_str("PairWindowClosed"),
            Self::PairingFailed => formatter.write_str("PairingFailed"),
            Self::BridgeUnavailable => formatter.write_str("BridgeUnavailable"),
            Self::BootstrapFailed => formatter.write_str("BootstrapFailed"),
            Self::TokenPersistenceFailed => formatter.write_str("TokenPersistenceFailed"),
            Self::ShutdownFailed => formatter.write_str("ShutdownFailed"),
            Self::HealthInitializationFailed => formatter.write_str("HealthInitializationFailed"),
        }
    }
}

impl fmt::Debug for PrivateStateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl std::error::Error for PrivateStateError {}

fn map_private_file(
    error: PrivateFileError,
    kind: PrivateTargetKind,
    operation: PrivateIoOperation,
) -> PrivateStateError {
    match error {
        PrivateFileError::InvalidTarget(_) => PrivateStateError::InvalidTarget { kind },
        PrivateFileError::Io { kind, .. } => PrivateStateError::Io {
            operation,
            source: io::Error::from(kind),
        },
    }
}

pub(crate) fn confine_path(origin: &Url, path: &str) -> Result<Url, PrivateStateError> {
    if !path.starts_with('/')
        || path.starts_with("//")
        || path
            .bytes()
            .any(|byte| matches!(byte, b'?' | b'#' | b'\\' | b'\r' | b'\n' | 0))
    {
        return Err(PrivateStateError::InvalidTarget {
            kind: PrivateTargetKind::Observer,
        });
    }
    for segment in path.split('/') {
        // Reject encoded percent so double encoding has one bounded failure rule.
        if segment.to_ascii_lowercase().contains("%25") {
            return Err(PrivateStateError::InvalidTarget {
                kind: PrivateTargetKind::Observer,
            });
        }
        let decoded = percent_decode(segment)?;
        if decoded == b"."
            || decoded == b".."
            || decoded
                .iter()
                .any(|byte| matches!(byte, b'/' | b'\\' | b'\r' | b'\n' | 0))
        {
            return Err(PrivateStateError::InvalidTarget {
                kind: PrivateTargetKind::Observer,
            });
        }
    }
    let url = origin
        .join(path)
        .map_err(|_| PrivateStateError::InvalidTarget {
            kind: PrivateTargetKind::Observer,
        })?;
    if url.scheme() != origin.scheme()
        || url.host_str() != origin.host_str()
        || url.port_or_known_default() != origin.port_or_known_default()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(PrivateStateError::InvalidTarget {
            kind: PrivateTargetKind::Observer,
        });
    }
    Ok(url)
}

fn percent_decode(value: &str) -> Result<Vec<u8>, PrivateStateError> {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'%' {
            output.push(bytes[index]);
            index += 1;
            continue;
        }
        if index + 2 >= bytes.len() {
            return Err(PrivateStateError::InvalidTarget {
                kind: PrivateTargetKind::Observer,
            });
        }
        let high = hex(bytes[index + 1])?;
        let low = hex(bytes[index + 2])?;
        output.push(high << 4 | low);
        index += 3;
    }
    Ok(output)
}

fn hex(byte: u8) -> Result<u8, PrivateStateError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(PrivateStateError::InvalidTarget {
            kind: PrivateTargetKind::Observer,
        }),
    }
}

/// The `$HOME`-anchored capture-root lock. Whoever holds it is the running app:
/// the daemon for its whole life, or a command that found no daemon and acts in
/// its place. It is always taken before the private-state lock.
pub(crate) struct CaptureRootLock {
    file: File,
}

impl CaptureRootLock {
    pub(crate) fn open_switch_lock(capture_root: &Path) -> Result<File, PrivateStateError> {
        Self::open(capture_root, ".solstone-linux.switches.lock")
    }

    fn open(capture_root: &Path, filename: &str) -> Result<File, PrivateStateError> {
        fs::create_dir_all(capture_root).map_err(|source| PrivateStateError::Io {
            operation: PrivateIoOperation::EnsureDirectory,
            source,
        })?;
        let descriptor = rustix::fs::openat(
            rustix::fs::CWD,
            capture_root.join(filename),
            rustix::fs::OFlags::RDWR
                | rustix::fs::OFlags::CLOEXEC
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::CREATE,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        )
        .map_err(|source| PrivateStateError::Io {
            operation: PrivateIoOperation::Open,
            source: source.into(),
        })?;
        Ok(File::from(descriptor))
    }

    /// `None` when another process holds it.
    pub(crate) fn try_acquire(capture_root: &Path) -> Result<Option<Self>, PrivateStateError> {
        let file = Self::open(capture_root, CAPTURE_ROOT_LOCK_FILENAME)?;
        match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(Some(Self { file })),
            Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
            Err(source) => Err(PrivateStateError::Io {
                operation: PrivateIoOperation::Lock,
                source: source.into(),
            }),
        }
    }

    /// Waits up to `limit` for the lock, calling `waiting` before each wait.
    /// `CaptureRootInUse` when it is still held after that.
    pub(crate) fn acquire_waiting(
        capture_root: &Path,
        poll: std::time::Duration,
        limit: std::time::Duration,
        waiting: &mut dyn FnMut(),
    ) -> Result<Self, PrivateStateError> {
        let deadline = std::time::Instant::now() + limit;
        loop {
            if let Some(lock) = Self::try_acquire(capture_root)? {
                return Ok(lock);
            }
            if std::time::Instant::now() >= deadline {
                return Err(PrivateStateError::CaptureRootInUse);
            }
            waiting();
            std::thread::sleep(poll);
        }
    }

    /// Whether some process holds the capture root now: the daemon is running,
    /// or a command is acting in its place.
    pub(crate) fn is_held(capture_root: &Path) -> bool {
        let path = capture_root.join(CAPTURE_ROOT_LOCK_FILENAME);
        let Ok(file) = File::open(&path) else {
            return false;
        };
        match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockShared) {
            Ok(()) => {
                let _ = rustix::fs::flock(&file, rustix::fs::FlockOperation::Unlock);
                false
            }
            Err(_) => true,
        }
    }
}

#[cfg(feature = "spl2")]
pub(super) struct SlotSyncState {
    pub needs_sync: bool,
    pub active_writes: usize,
    pub generation: u64,
}

#[cfg(feature = "spl2")]
impl SlotSyncState {
    fn initial() -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self {
            needs_sync: true,
            active_writes: 0,
            generation: 0,
        }))
    }
}

pub(crate) struct PrivateStateLock {
    _file: File,
    readiness_file: Option<File>,
    capture_root_file: Option<File>,
    canonical_root: PathBuf,
    handle_count: Arc<AtomicUsize>,
    #[cfg(feature = "spl2")]
    slot_sync: Arc<Mutex<SlotSyncState>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrivateStateLockLiveness {
    LiveOwner,
    LiveOwnerNotReady,
    NoLiveOwner,
}

#[derive(Debug)]
pub(crate) enum PrivateStateProbeError {
    InvalidTarget,
    Inspect,
}

impl PrivateStateLock {
    pub(crate) fn try_probe(
        config_root: &Path,
    ) -> Result<PrivateStateLockLiveness, PrivateStateProbeError> {
        let root = match rustix::fs::openat(
            rustix::fs::CWD,
            config_root,
            rustix::fs::OFlags::RDONLY
                | rustix::fs::OFlags::CLOEXEC
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::DIRECTORY,
            rustix::fs::Mode::empty(),
        ) {
            Ok(root) => root,
            Err(rustix::io::Errno::NOENT) => {
                return Ok(PrivateStateLockLiveness::NoLiveOwner);
            }
            Err(_) => return Err(PrivateStateProbeError::Inspect),
        };
        let root_stat = rustix::fs::fstat(&root).map_err(|_| PrivateStateProbeError::Inspect)?;
        let expected_root_mode =
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR | rustix::fs::Mode::XUSR;
        if rustix::fs::FileType::from_raw_mode(root_stat.st_mode) != rustix::fs::FileType::Directory
            || rustix::fs::Mode::from_raw_mode(root_stat.st_mode) != expected_root_mode
            || root_stat.st_uid != rustix::process::geteuid().as_raw()
        {
            return Err(PrivateStateProbeError::InvalidTarget);
        }
        if !probe_private_lock(&root, PRIVATE_STATE_LOCK_FILENAME)? {
            return Ok(PrivateStateLockLiveness::NoLiveOwner);
        }
        let readiness_live =
            probe_private_lock(&root, PRIVATE_STATE_READY_LOCK_FILENAME).unwrap_or(false);
        if readiness_live {
            Ok(PrivateStateLockLiveness::LiveOwner)
        } else {
            Ok(PrivateStateLockLiveness::LiveOwnerNotReady)
        }
    }

    pub(crate) fn acquire(config_root: &Path) -> Result<Self, PrivateStateError> {
        ensure_private_directory(config_root).map_err(|error| {
            map_private_file(
                error,
                PrivateTargetKind::ConfigDirectory,
                PrivateIoOperation::EnsureDirectory,
            )
        })?;
        let canonical_root =
            fs::canonicalize(config_root).map_err(|source| PrivateStateError::Io {
                operation: PrivateIoOperation::Canonicalize,
                source,
            })?;
        let root_descriptor = rustix::fs::openat(
            rustix::fs::CWD,
            &canonical_root,
            rustix::fs::OFlags::RDONLY
                | rustix::fs::OFlags::CLOEXEC
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::DIRECTORY,
            rustix::fs::Mode::empty(),
        )
        .map_err(|source| PrivateStateError::Io {
            operation: PrivateIoOperation::Open,
            source: source.into(),
        })?;
        let descriptor = rustix::fs::openat(
            &root_descriptor,
            PRIVATE_STATE_LOCK_FILENAME,
            rustix::fs::OFlags::RDWR
                | rustix::fs::OFlags::CLOEXEC
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::CREATE,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        )
        .map_err(|source| PrivateStateError::Io {
            operation: PrivateIoOperation::Open,
            source: source.into(),
        })?;
        let file = File::from(descriptor);
        if !file
            .metadata()
            .map_err(|source| PrivateStateError::Io {
                operation: PrivateIoOperation::Inspect,
                source,
            })?
            .is_file()
        {
            return Err(PrivateStateError::InvalidTarget {
                kind: PrivateTargetKind::Lock,
            });
        }
        rustix::fs::fchmod(&file, rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR).map_err(
            |source| PrivateStateError::Io {
                operation: PrivateIoOperation::Chmod,
                source: source.into(),
            },
        )?;
        verify_private_lock(&file)?;
        match lock_private_state(&file) {
            Ok(()) => {}
            Err(rustix::io::Errno::WOULDBLOCK) => return Err(PrivateStateError::LockContended),
            Err(source) => {
                return Err(PrivateStateError::Io {
                    operation: PrivateIoOperation::Lock,
                    source: source.into(),
                });
            }
        }
        Ok(Self {
            _file: file,
            readiness_file: None,
            capture_root_file: None,
            canonical_root,
            handle_count: Arc::new(AtomicUsize::new(1)),
            #[cfg(feature = "spl2")]
            slot_sync: SlotSyncState::initial(),
        })
    }

    pub(crate) fn mark_ready(&mut self) -> Result<(), PrivateStateError> {
        let root_descriptor = rustix::fs::openat(
            rustix::fs::CWD,
            &self.canonical_root,
            rustix::fs::OFlags::RDONLY
                | rustix::fs::OFlags::CLOEXEC
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::DIRECTORY,
            rustix::fs::Mode::empty(),
        )
        .map_err(|_| PrivateStateError::HealthInitializationFailed)?;
        let descriptor = rustix::fs::openat(
            &root_descriptor,
            PRIVATE_STATE_READY_LOCK_FILENAME,
            rustix::fs::OFlags::RDWR
                | rustix::fs::OFlags::CLOEXEC
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::CREATE,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        )
        .map_err(|_| PrivateStateError::HealthInitializationFailed)?;
        let file = File::from(descriptor);
        rustix::fs::fchmod(&file, rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR)
            .map_err(|_| PrivateStateError::HealthInitializationFailed)?;
        verify_private_lock(&file).map_err(|_| PrivateStateError::HealthInitializationFailed)?;
        lock_private_state(&file).map_err(|_| PrivateStateError::HealthInitializationFailed)?;
        self.readiness_file = Some(file);
        Ok(())
    }

    /// Keep a capture-root lock taken before this lock for as long as this lock.
    pub(crate) fn adopt_capture_root(&mut self, lock: CaptureRootLock) {
        self.capture_root_file = Some(lock.file);
    }

    pub(crate) fn root(&self) -> &Path {
        &self.canonical_root
    }

    pub(crate) fn try_clone(&self) -> Result<Self, PrivateStateError> {
        let file = self
            ._file
            .try_clone()
            .map_err(|source| PrivateStateError::Io {
                operation: PrivateIoOperation::Lock,
                source,
            })?;
        let readiness_file = self
            .readiness_file
            .as_ref()
            .map(File::try_clone)
            .transpose()
            .map_err(|source| PrivateStateError::Io {
                operation: PrivateIoOperation::Lock,
                source,
            })?;
        let capture_root_file = self
            .capture_root_file
            .as_ref()
            .map(File::try_clone)
            .transpose()
            .map_err(|source| PrivateStateError::Io {
                operation: PrivateIoOperation::Lock,
                source,
            })?;
        self.handle_count.fetch_add(1, Ordering::AcqRel);
        Ok(Self {
            _file: file,
            readiness_file,
            capture_root_file,
            canonical_root: self.canonical_root.clone(),
            handle_count: Arc::clone(&self.handle_count),
            #[cfg(feature = "spl2")]
            slot_sync: Arc::clone(&self.slot_sync),
        })
    }
}

impl Drop for PrivateStateLock {
    fn drop(&mut self) {
        if self.handle_count.fetch_sub(1, Ordering::AcqRel) != 1 {
            return;
        }
        if let Some(readiness_file) = &self.readiness_file
            && let Err(error) =
                rustix::fs::flock(readiness_file, rustix::fs::FlockOperation::Unlock)
        {
            tracing::error!(%error, "Failed to release private state readiness lock");
        }
        if let Some(capture_root_file) = &self.capture_root_file
            && let Err(error) =
                rustix::fs::flock(capture_root_file, rustix::fs::FlockOperation::Unlock)
        {
            tracing::error!(%error, "Failed to release capture root lock");
        }
        if let Err(error) = rustix::fs::flock(&self._file, rustix::fs::FlockOperation::Unlock) {
            tracing::error!(%error, "Failed to release private state lock");
        }
    }
}

fn probe_private_lock(
    root: &rustix::fd::OwnedFd,
    name: &str,
) -> Result<bool, PrivateStateProbeError> {
    let descriptor = match rustix::fs::openat(
        root,
        name,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::NONBLOCK,
        rustix::fs::Mode::empty(),
    ) {
        Ok(descriptor) => descriptor,
        Err(rustix::io::Errno::NOENT) => return Ok(false),
        Err(_) => return Err(PrivateStateProbeError::Inspect),
    };
    let file = File::from(descriptor);
    verify_private_lock(&file).map_err(|error| match error {
        PrivateStateError::InvalidTarget { .. } => PrivateStateProbeError::InvalidTarget,
        _ => PrivateStateProbeError::Inspect,
    })?;

    // Ask the kernel about this file directly. The device number in /proc/locks
    // can differ from fstat's (for example, on Btrfs subvolumes).
    match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockShared) {
        Ok(()) => {
            rustix::fs::flock(&file, rustix::fs::FlockOperation::Unlock)
                .map_err(|_| PrivateStateProbeError::Inspect)?;
            Ok(false)
        }
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(true),
        Err(_) => Err(PrivateStateProbeError::Inspect),
    }
}

fn lock_private_state(file: &File) -> rustix::io::Result<()> {
    let operation = rustix::fs::FlockOperation::NonBlockingLockExclusive;
    let result = rustix::fs::flock(file, operation);
    if result == Err(rustix::io::Errno::WOULDBLOCK) {
        // A diagnostic may have just sampled a free lock. Give its shared
        // lock time to clear before refusing startup or readiness.
        std::thread::sleep(Duration::from_millis(20));
        return rustix::fs::flock(file, operation);
    }
    result
}

fn verify_private_lock(file: &File) -> Result<(), PrivateStateError> {
    let stat = rustix::fs::fstat(file).map_err(|source| PrivateStateError::Io {
        operation: PrivateIoOperation::Inspect,
        source: source.into(),
    })?;
    let expected_mode = rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR;
    if rustix::fs::FileType::from_raw_mode(stat.st_mode) != rustix::fs::FileType::RegularFile
        || rustix::fs::Mode::from_raw_mode(stat.st_mode) != expected_mode
        || stat.st_uid != rustix::process::geteuid().as_raw()
    {
        return Err(PrivateStateError::InvalidTarget {
            kind: PrivateTargetKind::Lock,
        });
    }
    Ok(())
}

pub(crate) fn read_pair_link<R: Read>(input: R) -> Result<String, PrivateStateError> {
    let mut bytes = Vec::new();
    input
        .take(MAX_PAIR_LINK_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|source| PrivateStateError::Io {
            operation: PrivateIoOperation::Read,
            source,
        })?;
    if bytes.len() as u64 > MAX_PAIR_LINK_BYTES {
        return Err(PrivateStateError::PairInputInvalid);
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| PrivateStateError::PairInputInvalid)?;
    let link = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text);
    if link.is_empty() || link.chars().any(char::is_whitespace) {
        return Err(PrivateStateError::PairInputInvalid);
    }
    Ok(link.to_owned())
}

pub(crate) trait Pairer: Send + Sync {
    fn pair<'a>(
        &'a self,
        link: &'a str,
        device_label: &'a str,
        additional_fields: &'a serde_json::Map<String, serde_json::Value>,
    ) -> Pin<Box<dyn Future<Output = Result<Credential, PrivateStateError>> + Send + 'a>>;
}

pub(crate) struct SplPairer;

const MAX_PAIRING_CLIENT_LABEL_BYTES: usize = 253;

fn pairing_ceremony_identity(device_label: &str) -> serde_json::Map<String, serde_json::Value> {
    let mut fields = serde_json::Map::new();
    if (1..=MAX_PAIRING_CLIENT_LABEL_BYTES).contains(&device_label.len()) {
        fields.insert(
            "client_label".to_owned(),
            serde_json::Value::String(device_label.to_owned()),
        );
    }
    fields.insert(
        "platform".to_owned(),
        serde_json::Value::String("linux".to_owned()),
    );
    fields
}

pub(crate) fn map_pair_transport_error(error: &spl_transport::TransportError) -> PrivateStateError {
    match error {
        spl_transport::TransportError::PairWindowClosed
        | spl_transport::TransportError::Relay(spl_transport::RelayError::PairWindowClosed)
        | spl_transport::TransportError::Rejected { status: 410, .. } => {
            PrivateStateError::PairWindowClosed
        }
        _ => PrivateStateError::PairingFailed,
    }
}

impl Pairer for SplPairer {
    fn pair<'a>(
        &'a self,
        link: &'a str,
        device_label: &'a str,
        additional_fields: &'a serde_json::Map<String, serde_json::Value>,
    ) -> Pin<Box<dyn Future<Output = Result<Credential, PrivateStateError>> + Send + 'a>> {
        Box::pin(async move {
            spl_transport::pairing::pair_from_link(link, device_label, additional_fields)
                .await
                .map_err(|error| map_pair_transport_error(&error))
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetupOutcome {
    #[cfg(feature = "spl2")]
    Keyed(direct::command::Outcome),
    Confirmed,
    MarkUsage,
    NoTerminal,
    TerminalNo,
    TerminalCancel,
    MarkMismatch,
    SetupUnverifiable,
    WalkedAwayHeld,
    /// The new link was refused and the confirmed pairing it would have replaced stands.
    ReplacementRefused,
    ReplacementWordsWrong,
    /// As `ReplacementRefused`, when the new link's mark couldn't be worked out.
    ReplacementUnverifiable,
    /// The owner stopped at the question and the confirmed pairing stands.
    ReplacementStopped,
}

#[cfg(test)]
pub(crate) async fn setup<R: Read>(
    config_root: &Path,
    state_dir: &Path,
    device_label: &str,
    input: R,
) -> Result<SetupOutcome, PrivateStateError> {
    setup_with_stream(
        config_root,
        state_dir,
        device_label,
        None,
        None,
        None,
        input,
    )
    .await
}

#[cfg(test)]
pub(crate) async fn setup_with_pairer<R: Read>(
    pairer: &dyn Pairer,
    config_root: &Path,
    state_dir: &Path,
    device_label: &str,
    input: R,
) -> Result<SetupOutcome, PrivateStateError> {
    setup_with_pairer_and_stream(pairer, config_root, state_dir, device_label, None, input).await
}

#[cfg(test)]
pub(crate) async fn setup_with_pairer_and_mark<R: Read>(
    pairer: &dyn Pairer,
    config_root: &Path,
    state_dir: &Path,
    device_label: &str,
    mark: Option<&str>,
    input: R,
) -> Result<SetupOutcome, PrivateStateError> {
    setup_with_pairer_and_stream_with_fault(
        pairer,
        config_root,
        state_dir,
        device_label,
        None,
        mark,
        None,
        input,
        None,
        None,
    )
    .await
}

#[cfg(test)]
pub(crate) async fn setup_with_pairer_and_stream<R: Read>(
    pairer: &dyn Pairer,
    config_root: &Path,
    state_dir: &Path,
    device_label: &str,
    stream: Option<&str>,
    input: R,
) -> Result<SetupOutcome, PrivateStateError> {
    setup_with_pairer_and_stream_with_fault(
        pairer,
        config_root,
        state_dir,
        device_label,
        stream,
        None,
        None,
        input,
        None,
        None,
    )
    .await
}

pub(crate) async fn setup_with_stream<R: Read>(
    config_root: &Path,
    state_dir: &Path,
    device_label: &str,
    stream: Option<&str>,
    mark_override: Option<&str>,
    terminal_fd: Option<std::os::fd::BorrowedFd<'_>>,
    input: R,
) -> Result<SetupOutcome, PrivateStateError> {
    let lock = PrivateStateLock::acquire(config_root)?;
    #[cfg(feature = "spl2")]
    let link = match read_pair_link(input) {
        Err(PrivateStateError::PairInputInvalid) => {
            return Ok(SetupOutcome::Keyed(direct::command::Outcome::Invalid));
        }
        other => other?,
    };
    #[cfg(feature = "spl2")]
    let input = {
        let invitation = match crate::window_control::adapt_graphical_link(&link) {
            Ok(adapted) => crate::window_control::parse_graphical_v2_invitation(&adapted),
            Err(_) => pairlink::v2::parse(&link),
        };
        use direct::command::Outcome;
        if let Some(invitation) = invitation {
            match read_disk_credential(lock.root())? {
                DiskCredential::Legacy(_) => return Ok(SetupOutcome::Keyed(Outcome::Incompatible)),
                DiskCredential::KeyedInvalid => return Err(PrivateStateError::MalformedCredential),
                DiskCredential::KeyedHeld(_) => return Ok(SetupOutcome::Keyed(Outcome::Held)),
                _ => {}
            }
            return direct::command::setup(
                lock,
                invitation,
                state_dir,
                device_label,
                stream,
                mark_override,
            )
            .await
            .map(SetupOutcome::Keyed);
        }
        // A legacy invitation needs its own positive parse. Never dial
        // legacy after a failed keyed ceremony or replace a held or active slot.
        match parse_legacy_link(&link) {
            Ok(_) => {}
            Err(PrivateStateError::InsecureRelay) => return Err(PrivateStateError::InsecureRelay),
            Err(_) => return Ok(SetupOutcome::Keyed(direct::command::Outcome::Invalid)),
        }
        match read_disk_credential(lock.root())? {
            DiskCredential::KeyedConfirmed(_) => {
                return Ok(SetupOutcome::Keyed(Outcome::Incompatible));
            }
            DiskCredential::KeyedHeld(_) => return Ok(SetupOutcome::Keyed(Outcome::Held)),
            DiskCredential::KeyedInvalid => return Err(PrivateStateError::MalformedCredential),
            DiskCredential::KeyedVacant | DiskCredential::Legacy(_) | DiskCredential::Absent => {}
        }
        link.as_bytes()
    };
    setup_legacy(
        &SplPairer,
        lock,
        state_dir,
        device_label,
        stream,
        mark_override,
        terminal_fd,
        input,
        None,
        None,
    )
    .await
}

// The shared desktop parser accepts arbitrary UTF-8 in a 06 relay
// selector. Check the invitation itself before touching an existing pairing.
pub(crate) fn parse_legacy_link(link: &str) -> Result<ParsedPairLink, PrivateStateError> {
    let parsed = pairlink::parse(link).map_err(|_| PrivateStateError::PairInputInvalid)?;
    if let ParsedPairLink::Relay(relay) = &parsed {
        // Keep the original spelling for the transport's credential comparison.
        pairlink::canonicalize_strict_https_origin(&relay.relay_origin).map_err(|_| {
            if relay
                .relay_origin
                .get(..8)
                .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
            {
                PrivateStateError::PairInputInvalid
            } else {
                PrivateStateError::InsecureRelay
            }
        })?;
    }
    Ok(parsed)
}

pub(crate) async fn pair_and_admit(
    pairer: &dyn Pairer,
    link: &str,
    device_label: &str,
) -> Result<Credential, PrivateStateError> {
    let relay_pair_link = match parse_legacy_link(link)? {
        ParsedPairLink::Relay(relay_link) => Some(relay_link),
        ParsedPairLink::Direct(_) => None,
    };
    let pairing_identity = pairing_ceremony_identity(device_label);
    let mut credential = pairer.pair(link, device_label, &pairing_identity).await?;
    if let Some(relay_link) = relay_pair_link {
        if credential.relay_origin.as_deref() != Some(relay_link.relay_origin.as_str()) {
            return Err(PrivateStateError::PairingFailed);
        }
        credential.endpoints.clear();
        credential.local_endpoints = None;
        TransportClient::new_relay_only(credential.clone(), None)
            .map_err(|_| PrivateStateError::PairingFailed)?;
    }
    Ok(credential)
}

async fn existing_pairing_confirmed(config_root: &Path) -> Result<bool, PrivateStateError> {
    let _answer_lock = crate::journal_mark::AnswerLock::acquire(config_root).await?;
    Ok(load_credential(config_root)?.is_some_and(|existing| {
        let existing_id = compute_pairing_id(&existing.client_cert_pem);
        crate::journal_mark::is_pairing_confirmed(config_root, &existing_id)
    }))
}

fn persist_new_pairing_credential(
    config_root: &Path,
    state_dir: &Path,
    credential: &Credential,
    vacant: bool,
) -> Result<(), PrivateStateError> {
    if vacant {
        #[cfg(feature = "spl2")]
        if crate::journal_mark::pairing_commit_pending(config_root) {
            if !crate::journal_mark::interrupted_vacancy(config_root) {
                return Err(PrivateStateError::PairingCommitUncertain);
            }
            crate::journal_mark::begin_pairing_commit(
                config_root,
                &compute_pairing_id(&credential.client_cert_pem),
                &NoWriteFault,
            )?;
        }
        // No legacy answer can be inherited across a keyed vacancy, even
        // if the process stops between publishing the credential and answering.
        crate::journal_mark::write_pairing_answer(config_root, "")?;
    }
    persist_pairing_guarded(config_root, credential, &NoWriteFault, vacant)?;
    crate::sync_health::forget_paired_journal(state_dir);
    crate::journal_origin::forget_or_warn(config_root, "cli-setup");
    Ok(())
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn setup_with_pairer_and_stream_with_fault<R: Read>(
    pairer: &dyn Pairer,
    config_root: &Path,
    state_dir: &Path,
    device_label: &str,
    stream: Option<&str>,
    mark_override: Option<&str>,
    terminal_fd: Option<std::os::fd::BorrowedFd<'_>>,
    input: R,
    confirmed_write_fault: Option<&dyn DurableWriteFault>,
    grandfather_write_fault: Option<&dyn DurableWriteFault>,
) -> Result<SetupOutcome, PrivateStateError> {
    setup_legacy(
        pairer,
        PrivateStateLock::acquire(config_root)?,
        state_dir,
        device_label,
        stream,
        mark_override,
        terminal_fd,
        input,
        confirmed_write_fault,
        grandfather_write_fault,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn setup_legacy<R: Read>(
    pairer: &dyn Pairer,
    state_lock: PrivateStateLock,
    state_dir: &Path,
    device_label: &str,
    stream: Option<&str>,
    mark_override: Option<&str>,
    terminal_fd: Option<std::os::fd::BorrowedFd<'_>>,
    input: R,
    confirmed_write_fault: Option<&dyn DurableWriteFault>,
    grandfather_write_fault: Option<&dyn DurableWriteFault>,
) -> Result<SetupOutcome, PrivateStateError> {
    let parsed_mark = if let Some(mark_str) = mark_override {
        match crate::journal_mark::parse_mark_words(mark_str) {
            Some(words) => Some(words),
            None => return Ok(SetupOutcome::MarkUsage),
        }
    } else {
        None
    };

    if parsed_mark.is_none() && terminal_fd.is_none() {
        return Ok(SetupOutcome::NoTerminal);
    }

    let link = read_pair_link(input)?;
    parse_legacy_link(&link)?;
    #[cfg(feature = "spl2")]
    let vacant = matches!(
        read_disk_credential(state_lock.root())?,
        DiskCredential::KeyedVacant
    );
    #[cfg(not(feature = "spl2"))]
    let vacant = false;
    #[cfg(feature = "spl2")]
    if vacant
        && crate::journal_mark::pairing_commit_pending(state_lock.root())
        && !crate::journal_mark::interrupted_vacancy(state_lock.root())
    {
        return Err(PrivateStateError::PairingCommitUncertain);
    }
    if !vacant {
        let _answer_lock = crate::journal_mark::AnswerLock::acquire(state_lock.root()).await?;
        let fault = grandfather_write_fault.unwrap_or(&NoWriteFault);
        crate::journal_mark::grandfather_answer_file_with_fault(state_lock.root(), None, fault)?;
    }

    let credential = pair_and_admit(pairer, &link, device_label).await?;
    let new_pairing_id = compute_pairing_id(&credential.client_cert_pem);

    if let Some(ref mark_words) = parsed_mark {
        match crate::journal_mark::compare_mark_to_credential(&credential, mark_words) {
            Ok(true) => {
                let _answer_lock =
                    crate::journal_mark::AnswerLock::acquire(state_lock.root()).await?;
                sanitize_link_authority(&private_config_paths(state_lock.root()))
                    .map_err(config_persist_error)?;
                if let Some(stream) = stream {
                    save_linked_stream(&private_config_paths(state_lock.root()), stream)
                        .map_err(config_persist_error)?;
                }
                persist_new_pairing_credential(state_lock.root(), state_dir, &credential, vacant)?;

                let write_res = match confirmed_write_fault {
                    Some(fault) => crate::journal_mark::write_pairing_answer_with_fault(
                        state_lock.root(),
                        &new_pairing_id,
                        fault,
                    ),
                    None => crate::journal_mark::write_pairing_answer(
                        state_lock.root(),
                        &new_pairing_id,
                    ),
                };
                if write_res.is_err() {
                    return Ok(SetupOutcome::WalkedAwayHeld);
                }
                return Ok(SetupOutcome::Confirmed);
            }
            Ok(false) => {
                let replacing = !vacant && existing_pairing_confirmed(state_lock.root()).await?;
                crate::journal_mark::retire_client_registration(&credential).await;
                return Ok(if replacing {
                    SetupOutcome::ReplacementWordsWrong
                } else {
                    SetupOutcome::MarkMismatch
                });
            }
            Err(()) => {
                let replacing = !vacant && existing_pairing_confirmed(state_lock.root()).await?;
                crate::journal_mark::retire_client_registration(&credential).await;
                return Ok(if replacing {
                    SetupOutcome::ReplacementUnverifiable
                } else {
                    SetupOutcome::SetupUnverifiable
                });
            }
        }
    }

    let question_outcome = if let Some(fd) = terminal_fd {
        crate::journal_mark::ask_terminal_question(fd, &credential).await
    } else {
        crate::journal_mark::QuestionOutcome::WalkedAway
    };

    let is_already_confirmed = !vacant && existing_pairing_confirmed(state_lock.root()).await?;
    let _answer_lock = crate::journal_mark::AnswerLock::acquire(state_lock.root()).await?;

    match question_outcome {
        crate::journal_mark::QuestionOutcome::Confirmed => {
            sanitize_link_authority(&private_config_paths(state_lock.root()))
                .map_err(config_persist_error)?;
            if let Some(stream) = stream {
                save_linked_stream(&private_config_paths(state_lock.root()), stream)
                    .map_err(config_persist_error)?;
            }
            persist_new_pairing_credential(state_lock.root(), state_dir, &credential, vacant)?;

            let write_res = match confirmed_write_fault {
                Some(fault) => crate::journal_mark::write_pairing_answer_with_fault(
                    state_lock.root(),
                    &new_pairing_id,
                    fault,
                ),
                None => {
                    crate::journal_mark::write_pairing_answer(state_lock.root(), &new_pairing_id)
                }
            };
            if write_res.is_err() {
                return Ok(SetupOutcome::WalkedAwayHeld);
            }
            Ok(SetupOutcome::Confirmed)
        }
        crate::journal_mark::QuestionOutcome::No => {
            drop(_answer_lock);
            crate::journal_mark::retire_client_registration(&credential).await;
            Ok(if is_already_confirmed {
                SetupOutcome::ReplacementRefused
            } else {
                SetupOutcome::TerminalNo
            })
        }
        crate::journal_mark::QuestionOutcome::Cancel => {
            drop(_answer_lock);
            crate::journal_mark::retire_client_registration(&credential).await;
            Ok(if is_already_confirmed {
                SetupOutcome::ReplacementStopped
            } else {
                SetupOutcome::TerminalCancel
            })
        }
        crate::journal_mark::QuestionOutcome::WalkedAway => {
            if is_already_confirmed {
                drop(_answer_lock);
                crate::journal_mark::retire_client_registration(&credential).await;
                Ok(SetupOutcome::ReplacementStopped)
            } else {
                sanitize_link_authority(&private_config_paths(state_lock.root()))
                    .map_err(config_persist_error)?;
                if let Some(stream) = stream {
                    save_linked_stream(&private_config_paths(state_lock.root()), stream)
                        .map_err(config_persist_error)?;
                }
                persist_new_pairing_credential(state_lock.root(), state_dir, &credential, vacant)?;
                Ok(SetupOutcome::WalkedAwayHeld)
            }
        }
    }
}

#[cfg(test)]
pub(crate) async fn setup_with_pairer_for_test<R: Read>(
    pairer: &dyn Pairer,
    config_root: &Path,
    state_dir: &Path,
    device_label: &str,
    stream: Option<&str>,
    mark_override: Option<&str>,
    input: R,
) -> Result<SetupOutcome, PrivateStateError> {
    setup_with_pairer_and_stream_with_fault(
        pairer,
        config_root,
        state_dir,
        device_label,
        stream,
        mark_override,
        None,
        input,
        None,
        None,
    )
    .await
}

fn private_config_paths(config_root: &Path) -> ConfigPaths {
    ConfigPaths {
        base_dir: None,
        config_dir: Some(config_root.to_path_buf()),
    }
}

fn config_persist_error(source: io::Error) -> PrivateStateError {
    PrivateStateError::Io {
        operation: PrivateIoOperation::Persist,
        source,
    }
}

pub(crate) fn read_private_file(
    path: &Path,
    kind: PrivateTargetKind,
) -> Result<Option<Vec<u8>>, PrivateStateError> {
    let mut file = match open_regular_readonly(path) {
        Ok(file) => file,
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }) => return Ok(None),
        Err(error) => {
            return Err(map_private_file(error, kind, PrivateIoOperation::Open));
        }
    };
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|source| PrivateStateError::Io {
            operation: PrivateIoOperation::Read,
            source,
        })?;
    Ok(Some(bytes))
}

/// Whether pairing material exists, without reading or parsing it.
///
/// Status rendering needs to know that a link exists; it has no business holding the
/// credential to find that out. A present-but-unreadable file still counts as present —
/// the health surfaces already distinguish broken private state from absent state, and
/// reporting "not paired" for a file we merely failed to read would be its own lie.
pub(crate) fn credential_present(config_root: &Path) -> bool {
    config_root.join(CREDENTIALS_FILENAME).exists()
}

/// Public classification of the on-disk credential file for read-only callers.
/// Keyed variants carry only public identity fields (empty `client_key_pem`).
pub(crate) enum DiskCredential {
    Absent,
    #[cfg(feature = "spl2")]
    KeyedVacant,
    #[cfg(feature = "spl2")]
    KeyedInvalid,
    #[cfg(feature = "spl2")]
    KeyedHeld(Box<Credential>),
    #[cfg(feature = "spl2")]
    KeyedConfirmed(Box<Credential>),
    Legacy(Box<Credential>),
}

/// Read `credentials.json` once and classify it without exposing keyed secrets.
pub(crate) fn read_disk_credential(
    config_root: &Path,
) -> Result<DiskCredential, PrivateStateError> {
    #[cfg(not(feature = "spl2"))]
    {
        Ok(match load_credential(config_root)? {
            None => DiskCredential::Absent,
            Some(credential) => DiskCredential::Legacy(Box::new(credential)),
        })
    }
    #[cfg(feature = "spl2")]
    {
        let path = config_root.join(CREDENTIALS_FILENAME);
        let file = match open_regular_readonly(&path) {
            Ok(file) => file,
            Err(PrivateFileError::Io {
                kind: io::ErrorKind::NotFound,
                ..
            }) => return Ok(DiskCredential::Absent),
            Err(error) => {
                return Err(map_private_file(
                    error,
                    PrivateTargetKind::Credential,
                    PrivateIoOperation::Open,
                ));
            }
        };
        let meta = file.metadata().map_err(|source| PrivateStateError::Io {
            operation: PrivateIoOperation::Inspect,
            source,
        })?;
        if !meta.is_file() {
            return Err(PrivateStateError::InvalidTarget {
                kind: PrivateTargetKind::Credential,
            });
        }
        if meta.len() > custody::LIMIT {
            return Err(PrivateStateError::MalformedCredential);
        }
        let mut bytes =
            zeroize::Zeroizing::new(Vec::with_capacity(usize::try_from(meta.len()).unwrap_or(0)));
        (&file)
            .take(custody::LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|source| PrivateStateError::Io {
                operation: PrivateIoOperation::Read,
                source,
            })?;
        if bytes.len() as u64 > custody::LIMIT {
            return Err(PrivateStateError::MalformedCredential);
        }
        if direct::command::has_keyed_fields(&bytes) {
            return Ok(
                match custody::Slot::decode_public(config_root, &file, &bytes) {
                    Ok(custody::KeyedDisk::Vacant) => DiskCredential::KeyedVacant,
                    Ok(custody::KeyedDisk::Held(direct)) => {
                        DiskCredential::KeyedHeld(Box::new(persistent::public_identity(&direct)))
                    }
                    Ok(custody::KeyedDisk::Confirmed(direct)) => DiskCredential::KeyedConfirmed(
                        Box::new(persistent::public_identity(&direct)),
                    ),
                    Err(_) => DiskCredential::KeyedInvalid,
                },
            );
        }
        serde_json::from_slice::<Credential>(&bytes)
            .map(|credential| DiskCredential::Legacy(Box::new(credential)))
            .map_err(|_| PrivateStateError::MalformedCredential)
    }
}

/// Whether pairing material is active, held, or unreadable (excluding absent or vacant keyed slots).
pub(crate) fn pairing_present(config_root: &Path) -> bool {
    #[cfg(not(feature = "spl2"))]
    {
        credential_present(config_root)
    }
    #[cfg(feature = "spl2")]
    {
        !matches!(
            read_disk_credential(config_root),
            Ok(DiskCredential::Absent | DiskCredential::KeyedVacant)
        )
    }
}

/// The journal's answer to a migration decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MigrationReply {
    Answered { status: u16, reason: Option<String> },
    Unreachable,
}

pub(crate) fn load_credential(config_root: &Path) -> Result<Option<Credential>, PrivateStateError> {
    let Some(bytes) = read_private_file(
        &config_root.join(CREDENTIALS_FILENAME),
        PrivateTargetKind::Credential,
    )?
    else {
        return Ok(None);
    };
    #[cfg(feature = "spl2")]
    if direct::command::has_keyed_fields(&bytes) {
        return Err(PrivateStateError::MalformedCredential);
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| PrivateStateError::MalformedCredential)
}

pub(crate) fn persist_credential(
    config_root: &Path,
    credential: &Credential,
) -> Result<(), PrivateStateError> {
    let bytes =
        serde_json::to_vec(credential).map_err(|_| PrivateStateError::MalformedCredential)?;
    atomic_write_bytes(&config_root.join(CREDENTIALS_FILENAME), &bytes).map_err(|error| {
        map_private_file(
            error,
            PrivateTargetKind::Credential,
            PrivateIoOperation::Persist,
        )
    })
}

// A verified vacancy stays on disk until the legacy credential is ready.
// Check again immediately before rename, so a held or damaged slot never
// becomes writable just because it was empty when the invitation arrived.
pub(crate) fn persist_pairing_guarded(
    config_root: &Path,
    credential: &Credential,
    fault: &dyn DurableWriteFault,
    vacant: bool,
) -> Result<(), PrivateStateError> {
    let bytes =
        serde_json::to_vec(credential).map_err(|_| PrivateStateError::MalformedCredential)?;
    atomic_write_bytes_guarded(
        &config_root.join(CREDENTIALS_FILENAME),
        &bytes,
        fault,
        &|| {
            #[cfg(feature = "spl2")]
            match read_disk_credential(config_root) {
                Ok(DiskCredential::KeyedVacant) => vacant,
                Ok(DiskCredential::Absent | DiskCredential::Legacy(_)) => !vacant,
                _ => false,
            }
            #[cfg(not(feature = "spl2"))]
            {
                !vacant
            }
        },
    )
    .map_err(|error| {
        map_private_file(
            error,
            PrivateTargetKind::Credential,
            PrivateIoOperation::Persist,
        )
    })
}

#[allow(dead_code)]
pub(crate) fn persist_credential_with_fault(
    config_root: &Path,
    credential: &Credential,
    fault: &dyn DurableWriteFault,
) -> Result<(), PrivateStateError> {
    persist_pairing_guarded(config_root, credential, fault, false)
}

pub(crate) fn journal_identity_key(credential: &Credential) -> String {
    let mut key = credential.instance_id.clone();
    key.push(':');
    for byte in &credential.ca_fp_prefix {
        use std::fmt::Write;
        let _ = write!(&mut key, "{byte:02x}");
    }
    key
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LinkFact {
    PairingRequired,
    PrivateStateInvalid,
    ConfigSanitationFailed,
    ListenerReady,
    CarrierProven,
    ObserverRegistered,
    TransportUnavailable,
    TerminalRevocation,
    TokenPersistenceFailure,
}

pub(crate) type LinkFactSink = Arc<dyn Fn(&LinkFacts) + Send + Sync>;

#[derive(Default)]
struct LinkFactsInner {
    state: Mutex<LinkFactState>,
    sink: Mutex<Option<LinkFactSink>>,
    // Never reset to 0, unlike dial_generation: it identifies the owner
    // association itself, so a stale in-flight fetch from a prior owner can't
    // alias a same-numbered dial_generation from a later one (ABA).
    association_epoch: AtomicU64,
    terminal_revocation: AtomicBool,
    revocation_notify: tokio::sync::Notify,
}

#[derive(Clone, Default)]
pub(crate) struct LinkFacts {
    inner: Arc<LinkFactsInner>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LinkFactState {
    pub(crate) pairing_required: bool,
    pub(crate) journal_mark_held: bool,
    pub(crate) private_state_invalid: bool,
    pub(crate) config_sanitation_failed: bool,
    pub(crate) listener_ready: bool,
    pub(crate) carrier_proven: bool,
    pub(crate) observer_registered: bool,
    pub(crate) transport_unavailable: bool,
    pub(crate) terminal_revocation: bool,
    pub(crate) token_persistence_failure: bool,
    pub(crate) journal_version_observed: bool,
    pub(crate) dial_generation: u64,
    pub(crate) optional_dial: bool,
    pub(crate) unknown_journals: Vec<spl_transport::UnknownJournal>,
    pub(crate) paired_jid: Option<String>,
    pub(crate) unknown_spoken_marks: Vec<Option<String>>,
    pub(crate) paired_spoken_mark: Option<String>,
    /// What each entry of `unknown_journals` draws, for this process's window. Not
    /// persisted: a sighting and its mark last as long as this process does.
    pub(crate) unknown_marks: Vec<Option<spl_core::mark::MarkRenderSpec>>,
}

fn spoken_mark(spec: &spl_core::mark::MarkRenderSpec) -> String {
    format!(
        "{}, {} · {}·{}",
        spec.icon1.color.name, spec.icon2.color.name, spec.words[0], spec.words[1]
    )
}

pub(crate) fn format_spoken_mark(jid: &str) -> Option<String> {
    Some(spoken_mark(&crate::mark_cache::render_spec(jid)?))
}

impl LinkFacts {
    pub(crate) fn begin_owner_generation(&self) {
        {
            let mut state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
            self.inner.association_epoch.fetch_add(1, Ordering::AcqRel);
            self.inner
                .terminal_revocation
                .store(false, Ordering::Release);
            *state = LinkFactState::default();
        }
        self.persist();
    }

    pub(crate) fn owner_lost(&self) {
        {
            let mut state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
            self.inner.association_epoch.fetch_add(1, Ordering::AcqRel);
            self.inner
                .terminal_revocation
                .store(false, Ordering::Release);
            *state = LinkFactState {
                transport_unavailable: true,
                ..LinkFactState::default()
            };
        }
        self.persist();
    }

    fn begin_journal_dial(&self, optional: bool) {
        {
            let mut state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
            state.journal_version_observed = false;
            // The optional lane dials its own carrier. Starting it says nothing about the
            // main carrier, which is the one the connection status reads.
            if !optional {
                state.carrier_proven = false;
            }
        }
        self.persist();
    }

    pub(crate) fn publish(&self, fact: LinkFact) {
        self.publish_with_generation(fact, self.snapshot().dial_generation);
    }

    pub(crate) fn publish_with_generation(&self, fact: LinkFact, generation: u64) {
        self.publish_with_source(fact, generation, false, None);
    }

    fn publish_with_source(
        &self,
        fact: LinkFact,
        generation: u64,
        optional: bool,
        owner: Option<(u64, &AtomicBool)>,
    ) -> bool {
        let mut newly_revoked = false;
        {
            let mut state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
            if owner.is_some_and(|(epoch, closed)| {
                self.association_epoch() != epoch || closed.load(Ordering::Acquire)
            }) {
                return false;
            }
            // A freshly proven dial hasn't had its own journal version confirmed
            // yet: an observed flag left over from an earlier generation within
            // the same owner epoch (e.g. a transport-level reconnect) must not
            // be reported as current until metadata publication confirms it
            // again for this generation.
            if fact == LinkFact::CarrierProven && generation != state.dial_generation {
                state.journal_version_observed = false;
            }
            state.dial_generation = generation;
            if matches!(fact, LinkFact::CarrierProven | LinkFact::ObserverRegistered) {
                state.optional_dial = optional;
            }
            match fact {
                LinkFact::PairingRequired => state.pairing_required = true,
                LinkFact::PrivateStateInvalid => state.private_state_invalid = true,
                LinkFact::ConfigSanitationFailed => state.config_sanitation_failed = true,
                LinkFact::ListenerReady => state.listener_ready = true,
                LinkFact::CarrierProven => state.carrier_proven = true,
                LinkFact::ObserverRegistered => {
                    state.observer_registered = true;
                    state.transport_unavailable = false;
                }
                LinkFact::TransportUnavailable => {
                    state.transport_unavailable = true;
                    state.journal_version_observed = false;
                }
                LinkFact::TerminalRevocation => {
                    newly_revoked = !state.terminal_revocation;
                    state.terminal_revocation = true;
                    state.journal_version_observed = false;
                    self.inner
                        .terminal_revocation
                        .store(true, Ordering::Release);
                }
                LinkFact::TokenPersistenceFailure => state.token_persistence_failure = true,
            }
        }
        if newly_revoked {
            self.inner.revocation_notify.notify_waiters();
        }
        self.persist();
        true
    }

    pub(crate) fn association_epoch(&self) -> u64 {
        self.inner.association_epoch.load(Ordering::Acquire)
    }

    /// Serializes local receipt disposal with owner loss. The callback must only
    /// touch local segment/custody files, never health, transport or this state.
    pub(crate) fn with_association_current<R>(
        &self,
        epoch: u64,
        action: impl FnOnce() -> R,
    ) -> Option<R> {
        let _state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        if self.association_epoch() != epoch {
            return None;
        }
        Some(action())
    }

    pub(crate) fn with_source_access<R>(
        &self,
        epoch: u64,
        action: impl FnOnce() -> R,
    ) -> Option<R> {
        let state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        if self.association_epoch() != epoch
            || state.terminal_revocation
            || state.journal_mark_held
            || state.pairing_required
        {
            return None;
        }
        Some(action())
    }
    pub(crate) fn publish_if_association_current(&self, fact: LinkFact, epoch: u64) -> bool {
        static OPEN: AtomicBool = AtomicBool::new(false);
        let generation = self.snapshot().dial_generation;
        self.publish_with_source(fact, generation, false, Some((epoch, &OPEN)))
    }

    pub(crate) fn metadata_owner_is_current(&self, epoch: u64) -> bool {
        let state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        self.association_epoch() == epoch
            && state.carrier_proven
            && !state.transport_unavailable
            && !state.terminal_revocation
    }

    pub(crate) fn note_metadata_saved(&self, epoch: u64, dial_generation: u64) {
        let mut state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        if self.association_epoch() != epoch
            || state.dial_generation != dial_generation
            || !state.carrier_proven
            || state.transport_unavailable
            || state.terminal_revocation
        {
            return;
        }
        state.journal_version_observed = true;
        drop(state);
        self.persist();
    }

    pub(crate) fn set_paired_jid(&self, jid: Option<String>) {
        let mut state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.paired_jid == jid {
            return;
        }
        state.paired_spoken_mark = jid.as_deref().and_then(format_spoken_mark);
        state.paired_jid = jid;
        drop(state);
        self.persist();
    }

    pub(crate) fn set_journal_mark_held(&self, held: bool) {
        let mut state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.journal_mark_held == held {
            return;
        }
        state.journal_mark_held = held;
        drop(state);
        self.persist();
    }

    pub(crate) fn is_terminally_revoked(&self) -> bool {
        self.inner.terminal_revocation.load(Ordering::Acquire)
    }

    pub(crate) fn revocation_notified(&self) -> tokio::sync::futures::Notified<'_> {
        self.inner.revocation_notify.notified()
    }

    pub(crate) fn clear_terminal_revocation(&self) {
        let mut state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        if !state.terminal_revocation {
            return;
        }
        state.terminal_revocation = false;
        self.inner
            .terminal_revocation
            .store(false, Ordering::Release);
        drop(state);
        self.persist();
    }

    pub(crate) fn note_unknown_journals(&self, unknown: Vec<spl_transport::UnknownJournal>) {
        let mut state = self.inner.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.unknown_journals == unknown {
            return;
        }
        let marks: Vec<_> = unknown
            .iter()
            .map(|item| crate::mark_cache::render_spec(item.jid.as_deref()?))
            .collect();
        state.unknown_spoken_marks = marks
            .iter()
            .map(|mark| mark.as_ref().map(spoken_mark))
            .collect();
        state.unknown_marks = marks;
        state.unknown_journals = unknown;
        drop(state);
        self.persist();
    }

    pub(crate) fn snapshot(&self) -> LinkFactState {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub(crate) fn install_sink(&self, sink: LinkFactSink) {
        *self.inner.sink.lock().unwrap_or_else(|p| p.into_inner()) = Some(sink);
        self.persist();
    }

    pub(crate) fn republish_current(&self) {
        self.persist();
    }

    fn persist(&self) {
        let sink = self
            .inner
            .sink
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        if let Some(sink) = sink {
            sink(self);
        }
    }
}

pub(crate) struct PrivateLinkOpener {
    #[cfg(feature = "spl2")]
    keyed: Option<Arc<persistent::Owner>>,
    lan_transport: Mutex<Option<Arc<TransportClient>>>,
    relay_transport: Mutex<Option<Arc<TransportClient>>>,
    admission: tokio::sync::Mutex<()>,
    transport_unavailable: Arc<AtomicBool>,
    facts: LinkFacts,
    generation: AtomicU64,
    relay_incarnation: AtomicU64,
    last_transport: AtomicU8,
    shutdown_fenced: AtomicBool,
}

impl PrivateLinkOpener {
    fn new(
        lan_transport: Option<TransportClient>,
        relay_transport: Option<TransportClient>,
        transport_unavailable: Arc<AtomicBool>,
        facts: LinkFacts,
    ) -> Self {
        Self {
            #[cfg(feature = "spl2")]
            keyed: None,
            lan_transport: Mutex::new(lan_transport.map(Arc::new)),
            relay_transport: Mutex::new(relay_transport.map(Arc::new)),
            admission: tokio::sync::Mutex::new(()),
            transport_unavailable,
            facts,
            generation: AtomicU64::new(0),
            relay_incarnation: AtomicU64::new(1),
            last_transport: AtomicU8::new(0),
            shutdown_fenced: AtomicBool::new(false),
        }
    }

    pub(crate) fn last_transport(&self) -> Option<&'static str> {
        match self.last_transport.load(Ordering::Acquire) {
            1 => Some("local"),
            2 => Some("relay"),
            _ => None,
        }
    }

    pub(crate) fn relay_incarnation(&self) -> u64 {
        self.relay_incarnation.load(Ordering::Acquire)
    }

    pub(crate) fn replace_lan_transport(&self, client: TransportClient) {
        let mut guard = self.lan_transport.lock().unwrap_or_else(|p| p.into_inner());
        *guard = Some(Arc::new(client));
    }

    #[cfg(test)]
    pub(crate) fn cloned_lan_transport(&self) -> Option<Arc<TransportClient>> {
        self.lan_transport
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub(crate) fn replace_relay_transport(&self, client: TransportClient) {
        let mut guard = self
            .relay_transport
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        *guard = Some(Arc::new(client));
        self.relay_incarnation.fetch_add(1, Ordering::AcqRel);
        self.transport_unavailable.store(false, Ordering::Release);
    }

    pub(crate) fn clear_relay_transport(&self) {
        let mut guard = self
            .relay_transport
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        *guard = None;
        self.relay_incarnation.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn fence_shutdown(&self) {
        self.shutdown_fenced.store(true, Ordering::Release);
        #[cfg(feature = "spl2")]
        if let Some(keyed) = &self.keyed {
            keyed.retire();
        }
        self.relay_incarnation.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn unknown_journals(&self) -> Vec<spl_transport::UnknownJournal> {
        let lan = self
            .lan_transport
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let mut combined = lan
            .as_ref()
            .map(|c| c.unknown_journals())
            .unwrap_or_default();
        if let Some(relay) = self
            .relay_transport
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            let relay_journals = relay.unknown_journals();
            for item in relay_journals {
                if !combined
                    .iter()
                    .any(|c| c.address == item.address && c.jid == item.jid)
                {
                    combined.push(item);
                }
            }
        }
        combined
    }

    fn has_lan_transport(&self) -> bool {
        self.lan_transport
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some()
    }

    async fn admit_dial<T>(
        &self,
        dial: impl Future<Output = Result<T, TransportError>>,
    ) -> Result<T, TransportError> {
        if self.shutdown_fenced.load(Ordering::Acquire)
            || (!self.has_lan_transport() && self.transport_unavailable.load(Ordering::Acquire))
        {
            return Err(TransportError::Pairing(
                "linked transport unavailable".into(),
            ));
        }
        // The relay transport is the only client that holds a device token. Pinned
        // client.rs:265 and :296 refresh only inside its dial_carrier relay path, so
        // this guard keeps a refreshed carrier behind synchronous token persistence.
        // There is no timer, background, or live-stream refresh path.
        let _admission = self.admission.lock().await;
        if self.shutdown_fenced.load(Ordering::Acquire)
            || (!self.has_lan_transport() && self.transport_unavailable.load(Ordering::Acquire))
        {
            return Err(TransportError::Pairing(
                "linked transport unavailable".into(),
            ));
        }
        let result = dial.await?;
        if self.shutdown_fenced.load(Ordering::Acquire)
            || (!self.has_lan_transport() && self.transport_unavailable.load(Ordering::Acquire))
        {
            drop(result);
            return Err(TransportError::Pairing(
                "linked transport unavailable".into(),
            ));
        }
        Ok(result)
    }
}

impl CarrierOpener for PrivateLinkOpener {
    fn proxy_headers(
        &self,
        upstream_headers: &[(String, String)],
    ) -> Result<Vec<(String, String)>, TransportError> {
        proxy_headers_for_v3(upstream_headers)
    }

    fn dial_carrier(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<DialedCarrier, TransportError>> + Send + '_>> {
        self.dial_carrier_with_source(false)
    }
}

struct OptionalPrivateLinkOpener(Arc<PrivateLinkOpener>);
impl CarrierOpener for OptionalPrivateLinkOpener {
    fn proxy_headers(
        &self,
        headers: &[(String, String)],
    ) -> Result<Vec<(String, String)>, TransportError> {
        self.0.proxy_headers(headers)
    }
    fn dial_carrier(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<DialedCarrier, TransportError>> + Send + '_>> {
        self.0.dial_carrier_with_source(true)
    }
}

impl PrivateLinkOpener {
    fn dial_carrier_with_source(
        &self,
        optional: bool,
    ) -> Pin<Box<dyn Future<Output = Result<DialedCarrier, TransportError>> + Send + '_>> {
        Box::pin(async move {
            let association = self.facts.association_epoch();
            self.facts.begin_journal_dial(optional);
            let dial_result = self
                .admit_dial(async {
                    #[cfg(feature = "spl2")]
                    if let Some(keyed) = &self.keyed {
                        let (io, relay) = keyed
                            .dial(&self.facts, association, &self.shutdown_fenced)
                            .await?;
                        return Ok((io, relay.then(|| self.relay_incarnation())));
                    }
                    let mut lan_error = None;
                    let has_relay = self
                        .relay_transport
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .is_some();
                    let lan_client = self
                        .lan_transport
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .clone();
                    if let Some(lan) = lan_client {
                        // Reserve time for the alternate relay leg only when it exists. A
                        // LAN-only credential keeps the pinned client's behavior unchanged.
                        let result = if has_relay {
                            match tokio::time::timeout(LAN_CARRIER_TIMEOUT, lan.dial_carrier())
                                .await
                            {
                                Ok(result) => result,
                                Err(_) => Err(TransportError::Io(io::Error::new(
                                    io::ErrorKind::TimedOut,
                                    "LAN carrier dial timed out",
                                ))),
                            }
                        } else {
                            lan.dial_carrier().await
                        };
                        match result {
                            Ok(carrier) => return Ok((carrier, None)),
                            Err(error) => lan_error = Some(error),
                        }
                    }
                    let (relay_client, dial_incarnation) = {
                        let guard = self
                            .relay_transport
                            .lock()
                            .unwrap_or_else(|p| p.into_inner());
                        (
                            guard.clone(),
                            self.relay_incarnation.load(Ordering::Acquire),
                        )
                    };
                    if let Some(relay) = relay_client {
                        if self.transport_unavailable.load(Ordering::Acquire) {
                            return Err(TransportError::Pairing(
                                "linked transport unavailable".into(),
                            ));
                        }
                        match relay.dial_carrier().await {
                            Ok(carrier) => {
                                if self.transport_unavailable.load(Ordering::Acquire)
                                    || self.relay_incarnation.load(Ordering::Acquire)
                                        != dial_incarnation
                                {
                                    return Err(TransportError::Pairing(
                                        "relay transport incarnation changed".into(),
                                    ));
                                }
                                return Ok((carrier, Some(dial_incarnation)));
                            }
                            Err(error) if lan_error.is_none() => return Err(error),
                            Err(_) => {}
                        }
                    }
                    Err(lan_error.unwrap_or(TransportError::NoEndpoint))
                })
                .await;
            self.facts.note_unknown_journals(self.unknown_journals());
            let (carrier, relay_dial_incarnation) = dial_result?;

            if let Some(dial_incarnation) = relay_dial_incarnation
                && (self.transport_unavailable.load(Ordering::Acquire)
                    || self.relay_incarnation.load(Ordering::Acquire) != dial_incarnation)
            {
                return Err(TransportError::Pairing(
                    "relay transport incarnation changed".into(),
                ));
            }

            let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
            self.last_transport.store(
                if relay_dial_incarnation.is_some() {
                    2
                } else {
                    1
                },
                Ordering::Release,
            );
            // Owner retirement and proof publication share the facts lock.
            for fact in [LinkFact::CarrierProven, LinkFact::ObserverRegistered] {
                if !self.facts.publish_with_source(
                    fact,
                    generation,
                    optional,
                    Some((association, &self.shutdown_fenced)),
                ) {
                    return Err(TransportError::Pairing(
                        "linked transport unavailable".into(),
                    ));
                }
            }
            Ok(carrier)
        })
    }
}

fn proxy_headers_for_v3(
    upstream_headers: &[(String, String)],
) -> Result<Vec<(String, String)>, TransportError> {
    let markers = upstream_headers
        .iter()
        .filter(|(name, _)| name == ROUTE_CLASS_MARKER_HEADER_NAME)
        .collect::<Vec<_>>();
    // The internal marker identifies app-originated ingest calls.  A browser
    // request that reached the loopback bridge through Open Journal has no
    // such marker, and is authorized instead by the bridge capability cookie.
    // Preserve the explicit-marker check: a malformed or duplicate marker must
    // still fail closed rather than being mistaken for browser traffic.
    let marker_valid = markers.is_empty()
        || matches!(markers.as_slice(), [(_, value)] if value == INGEST_V3_ROUTE_CLASS);
    if !marker_valid {
        return Err(TransportError::Pairing("invalid route class marker".into()));
    }
    let mut headers = upstream_headers
        .iter()
        .filter(|(name, _)| name != ROUTE_CLASS_MARKER_HEADER_NAME)
        .cloned()
        .collect::<Vec<_>>();
    headers.push((PROTOCOL_VERSION_HEADER_NAME.to_owned(), "3".to_owned()));
    Ok(headers)
}

pub(crate) fn is_export_download_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/app/export/api/ready/") else {
        return false;
    };
    let Some(export_id) = rest.strip_suffix("/download") else {
        return false;
    };
    !export_id.is_empty()
        && export_id.len() <= 128
        && export_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

// Both the embedded window and its external browser fallback use this bridge.
// Use the app's chosen language for browser requests. Background API traffic
// and clients that supplied their own journal language keep their headers.
fn journal_language_headers(head: &RequestHead, language: &str) -> Vec<(String, String)> {
    let has = |name: &str| {
        head.headers
            .iter()
            .any(|(key, _)| key.eq_ignore_ascii_case(name))
    };
    if language != "en-US" && has("Accept-Language") && !has("X-Solstone-Locale") {
        vec![("X-Solstone-Locale".into(), language.into())]
    } else {
        Vec::new()
    }
}

fn locale_tag(language: &str) -> Option<&str> {
    Some(language.trim()).filter(|tag| {
        !tag.is_empty()
            && tag.len() <= 64
            && tag
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

/// The window shows a refused import's reason in the journal's own words, so ask for
/// them in the app's language.
fn with_language(request: RequestBuilder, language: &str) -> RequestBuilder {
    match locale_tag(language) {
        Some(tag) if tag != "en-US" => request.header("X-Solstone-Locale", tag),
        _ => request,
    }
}

fn streams_journal_response(request: &RequestHead) -> bool {
    (request.method == "POST"
        && matches!(
            request.path(),
            "/app/import/api/save" | "/app/import/api/start"
        ))
        || (matches!(request.method.as_str(), "GET" | "HEAD")
            && is_export_download_path(request.path()))
        || request.method == "GET"
            && (matches!(
                request.path(),
                "/sse/events" | "/app/import/api/journal-archive/export"
            ) || request.path().starts_with(JOURNAL_MEDIA_PATH_PREFIX))
}

pub(crate) struct PrivateLinkSession {
    client: reqwest::Client,
    origin: Url,
    pub(crate) opener: Arc<PrivateLinkOpener>,
    handle: JournalBridgeHandle,
    optional_handle: AuthenticatedBridgeHandle,
    token_persistence: Arc<TokenPersistence>,
    browser_authorizer: Option<BrowserAuthorizer>,
    config_root: PathBuf,
    credential: Credential,
    viewer_storage: Option<crate::journal_viewer::ViewerStorage>,
    _state_lock: Arc<PrivateStateLock>,
}

struct OpenJournalContext {
    config_root: PathBuf,
    credential: Credential,
    storage: Option<crate::journal_viewer::ViewerStorage>,
    facts: LinkFacts,
    require_confirmed_on_disk: bool,
    /// The pairing's own link, for the last tiles reading.
    capability: PrivateLinkCapability,
    /// Captured runtime handle so plain-thread callers (such as tray open) can spawn the watcher.
    runtime: tokio::runtime::Handle,
    #[cfg(test)]
    poll_interval_ms: AtomicU64,
}

#[derive(Clone)]
pub(crate) enum OpenJournalGate {
    Open(BrowserAuthorizer),
    #[cfg(test)]
    Fixture(String),
    Closed,
}

pub(crate) struct OpenJournalTarget {
    viewer: Mutex<Option<crate::journal_viewer::JournalViewer>>,
    context: Option<OpenJournalContext>,
    /// `0` when no watcher is active, else the active watcher's nonzero generation.
    /// Lock-free so `ResetOnDrop` never acquires the I/O-holding `viewer` mutex on Tokio workers.
    watcher_gen: AtomicU64,
    watcher_next_gen: AtomicU64,
    watcher_wake_seq: AtomicU64,
    watcher_wake: tokio::sync::Notify,
    #[cfg(test)]
    watcher_spawns: AtomicUsize,
    pub(crate) gate: Mutex<OpenJournalGate>,
}

#[cfg(test)]
impl OpenJournalTarget {
    pub(crate) fn close(&self) {
        if let Ok(mut gate) = self.gate.lock() {
            *gate = OpenJournalGate::Closed;
        }
        self.watcher_gen.store(0, Ordering::Release);
        self.watcher_wake.notify_waiters();
    }

    #[cfg(feature = "full-tests")]
    pub(crate) fn watcher_active_for_test(&self) -> bool {
        self.watcher_gen.load(Ordering::Acquire) != 0
    }

    #[cfg(feature = "full-tests")]
    pub(crate) fn watcher_spawns_for_test(&self) -> usize {
        self.watcher_spawns.load(Ordering::Acquire)
    }
}

#[cfg(test)]
pub(crate) fn open_journal_fixture(
    target: &str,
) -> (Arc<OpenJournalTarget>, OpenJournalCapability) {
    let target = Arc::new(OpenJournalTarget {
        viewer: Mutex::default(),
        context: None,
        watcher_gen: AtomicU64::new(0),
        watcher_next_gen: AtomicU64::new(1),
        watcher_wake_seq: AtomicU64::new(0),
        watcher_wake: tokio::sync::Notify::new(),
        #[cfg(test)]
        watcher_spawns: AtomicUsize::new(0),
        gate: Mutex::new(OpenJournalGate::Fixture(target.to_owned())),
    });
    let capability = OpenJournalCapability {
        target: Arc::downgrade(&target),
    };
    (target, capability)
}

#[derive(Clone)]
pub(crate) struct OpenJournalCapability {
    target: std::sync::Weak<OpenJournalTarget>,
}

impl std::fmt::Debug for OpenJournalCapability {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("OpenJournalCapability(<redacted>)")
    }
}

impl OpenJournalCapability {
    #[cfg(test)]
    pub(crate) fn closed_for_test() -> Self {
        Self {
            target: std::sync::Weak::new(),
        }
    }

    pub(crate) fn same_target(&self, other: &Self) -> bool {
        self.target.ptr_eq(&other.target)
    }

    pub(crate) fn pairing_token(&self) -> Option<String> {
        let target = self.target.upgrade()?;
        Some(target.context.as_ref()?.capability.pairing_token())
    }

    fn available(&self) -> bool {
        self.target.upgrade().is_some_and(|target| {
            if target
                .context
                .as_ref()
                .is_some_and(|ctx| ctx.facts.is_terminally_revoked())
            {
                return false;
            }
            match target.gate.try_lock() {
                Ok(gate) => !matches!(*gate, OpenJournalGate::Closed),
                // An in-flight open can hold the gate while the renderer loads.
                // Checking the tray model must never block the capture tick.
                Err(std::sync::TryLockError::WouldBlock) => true,
                Err(std::sync::TryLockError::Poisoned(_)) => false,
            }
        })
    }

    fn context_is_live(target: &OpenJournalTarget) -> bool {
        let Some(ctx) = &target.context else {
            return true;
        };
        if ctx.facts.is_terminally_revoked() {
            return false;
        }
        #[cfg(feature = "spl2")]
        if let Some(keyed) = &ctx.capability.inner.opener.keyed {
            return keyed.is_current();
        }
        !ctx.require_confirmed_on_disk
            || crate::journal_mark::pairing_confirmed_live_on_disk(
                &ctx.config_root,
                &ctx.credential,
            )
    }

    fn launch_config(target: &OpenJournalTarget) -> crate::journal_viewer::ViewerLaunchConfig {
        match &target.context {
            Some(ctx) => crate::journal_viewer::ViewerLaunchConfig {
                port: ctx.capability.inner.origin.port(),
                title: crate::journal_mark::resolve_journal_window_title(
                    &ctx.config_root,
                    &ctx.credential,
                ),
                storage: ctx.storage.clone(),
                tiles: ctx.capability.tiles_offered(),
            },
            None => crate::journal_viewer::ViewerLaunchConfig {
                port: None,
                title: solstone_i18n::text!("linux.window.yourjournal").to_owned(),
                storage: None,
                tiles: false,
            },
        }
    }

    // Page events have a separate socket so a wake or hide can never be
    // mistaken for a reply to a synchronous navigation command.
    fn watch_page(target: &OpenJournalTarget, ctx: &OpenJournalContext) {
        let (events, refresh) = {
            let mut slot = target.viewer.lock().unwrap_or_else(|p| p.into_inner());
            let Some(viewer) = slot.as_mut() else { return };
            let Some(events) = viewer.events.take() else {
                return;
            };
            (events, viewer.refresh.clone().expect("reserved viewer"))
        };
        let cap = ctx.capability.clone();
        let sleep = crate::sleep_inhibit::subscribe();
        ctx.runtime.spawn(async move {
            // The window is gone and this computer has no journal any more. Home says so.
            if Self::page_events(events, refresh, cap, sleep).await {
                crate::cli::spawn_journal_window_from_tray();
            }
        });
    }

    /// Whether the window was taken from its owner while it showed, because the
    /// journal refused this computer.
    async fn page_events(
        events: std::os::unix::net::UnixStream,
        refresh: Arc<tokio::sync::Notify>,
        cap: PrivateLinkCapability,
        mut sleep: tokio::sync::watch::Receiver<bool>,
    ) -> bool {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let Ok(mut events) = tokio::net::UnixStream::from_std(events) else {
            return false;
        };
        if *sleep.borrow() {
            sleep.mark_changed();
        }
        let mut hidden = false;
        let mut retry = false;
        let mut interrupted = false;
        'watch: loop {
            let event = tokio::select! {
                biased;
                changed = sleep.changed() => {
                    if changed.is_err() { return false; }
                    let asleep = *sleep.borrow_and_update();
                    if events.write_all(if asleep { b"S" } else { b"D" }).await.is_err() {
                        break;
                    }
                    continue;
                }
                event = events.read_u8() => event,
                () = std::future::ready(()), if interrupted => Ok(b'W'),
                () = refresh.notified() => Ok(b'P'),
                () = tokio::time::sleep(Duration::from_secs(3)), if retry => Ok(b'W'),
            };
            interrupted = false;
            let wake = match event {
                Ok(b'H') => {
                    hidden = true;
                    retry = false;
                    continue;
                }
                Ok(b'V') => {
                    hidden = false;
                    continue;
                }
                Ok(b'P' | b'W') if hidden => continue,
                Ok(b'P') => false,
                Ok(b'W') => true,
                _ => break,
            };
            // The ordinary watcher still shares recent status. Only a blocked
            // action or its retry calls the primary bridge without the cache.
            let probe = async {
                if wake {
                    cap.system_status_info().await.map(|_| ())
                } else if cap.fresh_tiles_status(crate::tiles::STATUS_REUSE).is_some() {
                    Ok(())
                } else {
                    cap.optional_status_json(SYSTEM_STATUS_TIMEOUT)
                        .await
                        .map(|_| ())
                }
            };
            tokio::pin!(probe);
            let result = loop {
                tokio::select! {
                    changed = sleep.changed() => {
                        if changed.is_err() { return false; }
                        sleep.mark_changed();
                        retry = false;
                        continue 'watch;
                    }
                    result = &mut probe => break result,
                    event = events.read_u8() => match event {
                        Ok(b'H') => {
                            hidden = true;
                            retry = false;
                            continue 'watch;
                        }
                        Ok(b'W') if !wake => {
                            // Drop the optional poll and start a primary read now.
                            interrupted = true;
                            continue 'watch;
                        }
                        Ok(b'W' | b'V') => continue,
                        _ => break 'watch,
                    }
                }
            };
            let hint = match result {
                _ if cap.facts().is_terminally_revoked() => b'R',
                Err(outcome) if Self::refused(&outcome) => b'R',
                Ok(_) => b'A',
                Err(_) => b'U',
            };
            retry = (wake || retry) && hint == b'U';
            let sent = events.write_all(&[hint]).await;
            if hint == b'R' {
                return !hidden;
            }
            if sent.is_err() {
                break;
            }
        }
        // The window is gone without an answer from here. The pairing ended, or the
        // page met the refusal first, or it has nothing to do with the journal.
        !hidden
            && (cap.facts().is_terminally_revoked()
                || cap
                    .system_status_info()
                    .await
                    .is_err_and(|outcome| Self::refused(&outcome)))
    }

    fn refused(outcome: &LinkOutcome) -> bool {
        matches!(
            outcome,
            LinkOutcome::Forbidden
                | LinkOutcome::LocalRejected {
                    status: StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN,
                }
        )
    }

    fn ensure_tiles_watcher(target: &Arc<OpenJournalTarget>, force_refresh: bool) {
        let Some(ctx) = &target.context else {
            return;
        };
        Self::watch_page(target, ctx);
        let next_gen = target
            .watcher_next_gen
            .fetch_add(1, Ordering::AcqRel)
            .max(1);
        if target
            .watcher_gen
            .compare_exchange(0, next_gen, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            if force_refresh {
                target.watcher_wake_seq.fetch_add(1, Ordering::AcqRel);
                target.watcher_wake.notify_waiters();
            }
            return;
        }
        #[cfg(test)]
        target.watcher_spawns.fetch_add(1, Ordering::AcqRel);
        let mut seen_wake_seq = target.watcher_wake_seq.load(Ordering::Acquire);
        struct ResetOnDrop(std::sync::Weak<OpenJournalTarget>, u64);
        impl Drop for ResetOnDrop {
            fn drop(&mut self) {
                if let Some(target) = self.0.upgrade() {
                    let _ = target.watcher_gen.compare_exchange(
                        self.1,
                        0,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    );
                }
            }
        }
        let watcher_gen = next_gen;
        let weak = Arc::downgrade(target);
        let cap = ctx.capability.clone();
        #[cfg(test)]
        let poll_interval =
            Duration::from_millis(ctx.poll_interval_ms.load(Ordering::Acquire).max(1));
        #[cfg(not(test))]
        let poll_interval = crate::tiles::POLL_INTERVAL;
        let status_reuse = crate::tiles::STATUS_REUSE.min(poll_interval / 2);
        let mut rx = cap.subscribe_tiles_offered();
        ctx.runtime.spawn(async move {
            let _guard = ResetOnDrop(weak.clone(), watcher_gen);

            async fn push_tiles(
                target: Arc<OpenJournalTarget>,
                watcher_gen: u64,
                offered: bool,
            ) -> bool {
                tokio::task::spawn_blocking(move || {
                    if target.watcher_gen.load(Ordering::Acquire) != watcher_gen {
                        return false;
                    }
                    let mut slot = target
                        .viewer
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if target.watcher_gen.load(Ordering::Acquire) != watcher_gen {
                        return false;
                    }
                    let Some(viewer) = slot.as_mut() else {
                        let _ = target.watcher_gen.compare_exchange(
                            watcher_gen,
                            0,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        );
                        return false;
                    };
                    if !viewer.is_alive() {
                        *slot = None;
                        let _ = target.watcher_gen.compare_exchange(
                            watcher_gen,
                            0,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        );
                        return false;
                    }
                    if viewer.config_tiles() != offered && viewer.set_tiles(offered).is_err() {
                        *slot = None;
                        let _ = target.watcher_gen.compare_exchange(
                            watcher_gen,
                            0,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        );
                        return false;
                    }
                    true
                })
                .await
                .unwrap_or(false)
            }

            async fn needs_tiles_read(target: Arc<OpenJournalTarget>, watcher_gen: u64) -> Option<bool> {
                tokio::task::spawn_blocking(move || {
                    if target.watcher_gen.load(Ordering::Acquire) != watcher_gen {
                        return None;
                    }
                    let mut slot = target
                        .viewer
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if target.watcher_gen.load(Ordering::Acquire) != watcher_gen {
                        return None;
                    }
                    match slot.as_mut() {
                        Some(viewer) => {
                            if viewer.is_alive() {
                                // A continuity window handles this same poll alongside
                                // page wakes and can cancel it as soon as the page hides.
                                if let Some(refresh) = &viewer.refresh {
                                    refresh.notify_one();
                                    Some(false)
                                } else {
                                    Some(true)
                                }
                            } else {
                                *slot = None;
                                let _ = target.watcher_gen.compare_exchange(
                                    watcher_gen,
                                    0,
                                    Ordering::AcqRel,
                                    Ordering::Acquire,
                                );
                                None
                            }
                        }
                        None => {
                            let _ = target.watcher_gen.compare_exchange(
                                watcher_gen,
                                0,
                                Ordering::AcqRel,
                                Ordering::Acquire,
                            );
                            None
                        }
                    }
                })
                .await
                .ok().flatten()
            }

            let Some(initial) = weak.upgrade() else { return };
            if needs_tiles_read(initial, watcher_gen).await == Some(true) {
                let _ = cap.tiles_status(crate::tiles::STATUS_REUSE).await;
            }
            let _ = rx.borrow_and_update();
            let Some(initial_target) = weak.upgrade() else {
                return;
            };
            if initial_target.watcher_gen.load(Ordering::Acquire) != watcher_gen {
                return;
            }
            if !Self::context_is_live(&initial_target) {
                let _ = tokio::task::spawn_blocking(move || Self::drop_viewer(&initial_target)).await;
                return;
            }
            if !push_tiles(initial_target, watcher_gen, cap.tiles_offered()).await {
                return;
            }

            let mut ticker = tokio::time::interval(poll_interval);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            ticker.tick().await;
            loop {
                let woken_for_refresh = {
                    let Some(wait_target) = weak.upgrade() else {
                        break;
                    };
                    // Register on `watcher_wake` BEFORE checking generation/liveness/wake_seq so
                    // neither teardown (`drop_viewer`/`close`) nor a `force_refresh` can lose a wakeup.
                    let notified = wait_target.watcher_wake.notified();
                    tokio::pin!(notified);
                    notified.as_mut().enable();
                    if wait_target.watcher_gen.load(Ordering::Acquire) != watcher_gen {
                        break;
                    }
                    let wake_seq = wait_target.watcher_wake_seq.load(Ordering::Acquire);
                    if wake_seq != seen_wake_seq {
                        seen_wake_seq = wake_seq;
                        true
                    } else {
                        tokio::select! {
                            changed = rx.changed() => {
                                if changed.is_err() {
                                    break;
                                }
                                false
                            }
                            _ = &mut notified => {
                                seen_wake_seq = wait_target.watcher_wake_seq.load(Ordering::Acquire);
                                true
                            }
                            _ = ticker.tick() => {
                                true
                            }
                        }
                    }
                };
                let Some(target) = weak.upgrade() else {
                    break;
                };
                if target.watcher_gen.load(Ordering::Acquire) != watcher_gen {
                    break;
                }
                if !Self::context_is_live(&target) {
                    let _ = tokio::task::spawn_blocking(move || Self::drop_viewer(&target)).await;
                    break;
                }
                if woken_for_refresh {
                    match needs_tiles_read(Arc::clone(&target), watcher_gen).await {
                        Some(true) => {}
                        Some(false) => continue,
                        None => break,
                    }
                    let _ = cap.tiles_status(status_reuse).await;
                }
                if !push_tiles(target, watcher_gen, cap.tiles_offered()).await {
                    break;
                }
            }
        });
    }

    fn drop_viewer(target: &OpenJournalTarget) {
        target
            .viewer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        target.watcher_gen.store(0, Ordering::Release);
        target.watcher_wake.notify_waiters();
    }

    pub(crate) fn open(&self) -> Result<(), ()> {
        self.open_at_path("/", None)
    }

    /// `token` lets the browser come to the front, when the journal opens there.
    pub(crate) fn open_at_path(&self, path: &str, token: Option<&str>) -> Result<(), ()> {
        self.open_guarded(
            path,
            None,
            || true,
            open_viewer,
            |url| launch_journal_browser_in_scope(url, token),
        )
    }

    pub(crate) fn open_at_path_if(&self, path: &str, current: impl Fn() -> bool) -> Result<(), ()> {
        self.open_guarded(path, None, current, open_viewer, |url| {
            launch_journal_browser_in_scope(url, None)
        })
    }

    pub(crate) fn open_tile_record(
        &self,
        path: &str,
        current: impl Fn() -> bool,
    ) -> Result<(), ()> {
        if !crate::tile_view::valid_tile_record_path(path) {
            return Err(());
        }
        self.open_guarded(path, None, current, open_viewer, |url| {
            launch_journal_browser_in_scope(url, None)
        })
    }

    #[cfg(all(test, feature = "full-tests"))]
    pub(crate) fn open_at_path_with<V, B>(
        &self,
        path: &str,
        try_viewer: V,
        try_browser: B,
    ) -> Result<(), ()>
    where
        V: FnOnce(
            &mut Option<crate::journal_viewer::JournalViewer>,
            &str,
            &crate::journal_viewer::ViewerLaunchConfig,
        ) -> io::Result<()>,
        B: FnOnce(&str) -> Result<(), ()>,
    {
        self.open_guarded(
            path,
            None,
            || true,
            |slot, url, config, _| try_viewer(slot, url, config),
            try_browser,
        )
    }

    /// Open the journal at a view by its number in the menu. Only its own window
    /// knows the numbers. Without that window the browser shows the journal. False
    /// when the journal has no numbers, so nothing had to open.
    pub(crate) fn open_view(&self, view: &crate::journal_viewer::NumberedView) -> Result<bool, ()> {
        let target = self.target.upgrade().ok_or(())?;
        // Not read yet is not the same as a journal without them. The window
        // finds out from the page and then drops the number.
        if let Some(ctx) = target.context.as_ref()
            && ctx.capability.numbered_views() == Some(false)
        {
            // It may have been updated since. Then the next press works.
            let capability = ctx.capability.clone();
            tokio::spawn(async move { capability.request_tiles_status().await });
            return Ok(false);
        }
        self.open_guarded(
            "/",
            Some(view),
            || true,
            |slot, url, config, guard| {
                crate::journal_viewer::JournalViewer::open(slot, url, config, Some(view), guard)
            },
            |url| launch_journal_browser_in_scope(url, view.token()),
        )
        .map(|()| true)
    }

    fn open_guarded<V, B>(
        &self,
        path: &str,
        view: Option<&crate::journal_viewer::NumberedView>,
        current: impl Fn() -> bool,
        try_viewer: V,
        try_browser: B,
    ) -> Result<(), ()>
    where
        V: FnOnce(
            &mut Option<crate::journal_viewer::JournalViewer>,
            &str,
            &crate::journal_viewer::ViewerLaunchConfig,
            &crate::journal_viewer::LaunchGuard<'_>,
        ) -> io::Result<()>,
        B: FnOnce(&str) -> Result<(), ()>,
    {
        let target = self.target.upgrade().ok_or(())?;
        if !Self::context_is_live(&target) {
            Self::drop_viewer(&target);
            return Err(());
        }
        let live = || Self::context_is_live(&target) && current();
        let guard = crate::journal_viewer::LaunchGuard::new(&live);
        let mut viewer_refused_present = false;
        if path == "/" {
            // Acquire `gate` before `viewer`, matching `open_inner`'s lock order.
            let gate = target.gate.lock().map_err(|_| ())?;
            if matches!(*gate, OpenJournalGate::Closed) || !Self::context_is_live(&target) {
                drop(gate);
                Self::drop_viewer(&target);
                return Err(());
            }
            let outcome = {
                let mut viewer = target.viewer.lock().map_err(|_| ())?;
                let config = Self::launch_config(&target);
                crate::journal_viewer::JournalViewer::present_if_open(&mut viewer, &config, view)
            };
            drop(gate);
            match outcome {
                crate::journal_viewer::PresentOutcome::Presented => {
                    Self::ensure_tiles_watcher(&target, false);
                    return Ok(());
                }
                crate::journal_viewer::PresentOutcome::Refused => {
                    viewer_refused_present = true;
                }
                crate::journal_viewer::PresentOutcome::NotOpen => {}
            }
        }
        if current()
            && !viewer_refused_present
            && self
                .open_inner(path, |url| {
                    if !Self::context_is_live(&target) {
                        Self::drop_viewer(&target);
                        return Err(());
                    }
                    let mut viewer = target.viewer.lock().map_err(|_| ())?;
                    if !current() {
                        return Err(());
                    }
                    let config = Self::launch_config(&target);
                    try_viewer(&mut viewer, url, &config, &guard).map_err(|_| ())
                })
                .is_ok()
        {
            Self::ensure_tiles_watcher(&target, true);
            return Ok(());
        }
        // Do not fall back to the system browser when the pairing was revoked or
        // removed on disk between periodic reconciliation ticks.
        if !Self::context_is_live(&target) {
            Self::drop_viewer(&target);
            return Err(());
        }
        // A failed viewer can block for several seconds. Tile authority
        // may have ended while the pairing itself remains live.
        if !current() {
            return Err(());
        }
        // A failed viewer may already have redeemed its bootstrap. Ask the
        // live pairing for a new single-use URL to the same destination.
        self.open_inner(path, |url| {
            if !Self::context_is_live(&target) {
                return Err(());
            }
            if !current() {
                return Err(());
            }
            try_browser(url)
        })
    }

    pub(crate) fn open_inner(
        &self,
        path: &str,
        opener: impl FnOnce(&str) -> Result<(), ()>,
    ) -> Result<(), ()> {
        let target = self.target.upgrade().ok_or(())?;
        if target
            .context
            .as_ref()
            .is_some_and(|ctx| ctx.facts.is_terminally_revoked())
        {
            return Err(());
        }
        let gate = target.gate.lock().map_err(|_| ())?;
        match &*gate {
            OpenJournalGate::Open(authorizer) => {
                let url = authorizer.issue_url_for_path(path).map_err(|_| ())?;
                opener(&url)
            }
            #[cfg(test)]
            OpenJournalGate::Fixture(target) => {
                if path == "/" {
                    opener(target)
                } else {
                    opener(&format!("{target}{path}"))
                }
            }
            OpenJournalGate::Closed => Err(()),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn open_with(&self, opener: impl FnOnce(&str) -> Result<(), ()>) -> Result<(), ()> {
        self.open_inner("/", opener)
    }

    fn close(&self) {
        let Some(target) = self.target.upgrade() else {
            return;
        };
        match target.gate.lock() {
            Ok(mut gate) => *gate = OpenJournalGate::Closed,
            Err(poisoned) => *poisoned.into_inner() = OpenJournalGate::Closed,
        };
        Self::drop_viewer(&target);
    }
}

fn open_viewer(
    slot: &mut Option<crate::journal_viewer::JournalViewer>,
    url: &str,
    config: &crate::journal_viewer::ViewerLaunchConfig,
    guard: &crate::journal_viewer::LaunchGuard<'_>,
) -> io::Result<()> {
    crate::journal_viewer::JournalViewer::open(slot, url, config, None, guard)
}

fn launch_journal_browser_in_scope(target: &str, token: Option<&str>) -> Result<(), ()> {
    let executable = crate::service::current_executable().map_err(|_| ())?;
    let output = crate::bounded_process::run(
        journal_browser_command(&executable, target, token)
            .envs(crate::desktop_session::display_environment_for_children()),
        Some(std::time::Duration::from_secs(5)),
        4096,
    )
    .map_err(|_| ())?;
    if output.status.success() && !output.timed_out {
        Ok(())
    } else {
        Err(())
    }
}

/// The browser is started by this background app, which never has the focus. It comes
/// to the front only with the token of the window where the owner pressed.
fn journal_browser_command(
    executable: &Path,
    target: &str,
    token: Option<&str>,
) -> std::process::Command {
    let mut command = std::process::Command::new("systemd-run");
    // Scope metadata carries only a fixed description and PIDs. The approved URL
    // stays in child argv, never in a transient service's ExecStart properties.
    command
        .args([
            "--user",
            "--scope",
            "--collect",
            "--quiet",
            "--description=solstone journal browser",
            "--",
        ])
        .arg(executable)
        .arg("open-journal-in-scope")
        .arg(target)
        .envs(crate::browser_launch::focus_environment(
            token.unwrap_or_default(),
        ));
    command
}

#[derive(Clone, Default)]
pub(crate) struct OpenJournalAccess {
    tray_pending: Arc<std::sync::atomic::AtomicBool>,
    current: Arc<Mutex<Option<OpenJournalCapability>>>,
}

impl OpenJournalAccess {
    pub(crate) fn available(&self) -> bool {
        self.current
            .lock()
            .ok()
            .and_then(|current| current.clone())
            .is_some_and(|capability| capability.available())
    }

    pub(crate) fn open(&self) -> Result<(), ()> {
        let capability = self.current.lock().map_err(|_| ())?.clone().ok_or(())?;
        capability.open()
    }

    #[allow(dead_code)]
    pub(crate) fn open_with(&self, opener: impl FnOnce(&str) -> Result<(), ()>) -> Result<(), ()> {
        let capability = self.current.lock().map_err(|_| ())?.clone().ok_or(())?;
        capability.open_with(opener)
    }

    pub(crate) fn snapshot(&self) -> Result<OpenJournalCapability, ()> {
        self.current.lock().map_err(|_| ())?.clone().ok_or(())
    }

    pub(crate) fn open_from_tray(&self, failure: impl FnOnce() + Send + 'static) -> Result<(), ()> {
        let capability = self.snapshot()?;
        let pending = self.tray_pending.clone();
        if pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return Ok(());
        }
        let worker = pending.clone();
        std::thread::Builder::new()
            .name("journal-open".into())
            .spawn(move || {
                let result = capability.open();
                worker.store(false, std::sync::atomic::Ordering::Release);
                if result.is_err() {
                    failure();
                }
            })
            .map(|_| ())
            .map_err(|_| pending.store(false, std::sync::atomic::Ordering::Release))
    }

    pub(crate) fn install(&self, capability: OpenJournalCapability) {
        if let Ok(mut current) = self.current.lock() {
            *current = Some(capability);
        }
    }

    pub(crate) fn close_current(&self) {
        let capability = self.current.lock().ok().and_then(|current| current.clone());
        if let Some(capability) = capability {
            capability.close();
            self.clear(&capability);
        }
    }

    fn clear(&self, capability: &OpenJournalCapability) {
        let Ok(mut current) = self.current.lock() else {
            return;
        };
        if current
            .as_ref()
            .is_some_and(|value| value.target.ptr_eq(&capability.target))
        {
            *current = None;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SocialStatusProbe {
    Supported,
    NeedsUpdate,
    NotReady,
    Unreachable,
}

pub(crate) fn classify_social_status_response(
    status: StatusCode,
    refused_gateway: bool,
    body: Option<&[u8]>,
) -> SocialStatusProbe {
    if status == StatusCode::FORBIDDEN || refused_gateway {
        return SocialStatusProbe::Unreachable;
    }
    match status {
        StatusCode::OK => match body {
            Some(bytes)
                if matches!(
                    serde_json::from_slice::<serde_json::Value>(bytes),
                    Ok(serde_json::Value::Object(_))
                ) =>
            {
                SocialStatusProbe::Supported
            }
            _ => SocialStatusProbe::Unreachable,
        },
        StatusCode::NOT_FOUND | StatusCode::NOT_IMPLEMENTED => SocialStatusProbe::NeedsUpdate,
        StatusCode::FOUND => SocialStatusProbe::NotReady,
        _ => SocialStatusProbe::Unreachable,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SystemStatusInfo {
    pub(crate) version: Option<String>,
    pub(crate) capabilities: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LinkOutcome {
    Success { status: StatusCode, body: Vec<u8> },
    Forbidden,
    TransportUnavailable,
    LocalRejected { status: StatusCode },
}

impl LinkOutcome {
    pub(crate) fn status_code(&self) -> Option<u16> {
        match self {
            LinkOutcome::Success { status, .. } | LinkOutcome::LocalRejected { status } => {
                Some(status.as_u16())
            }
            LinkOutcome::Forbidden => Some(StatusCode::FORBIDDEN.as_u16()),
            LinkOutcome::TransportUnavailable => None,
        }
    }

    pub(crate) fn is_transport_unavailable(&self) -> bool {
        matches!(self, LinkOutcome::TransportUnavailable)
    }
}

/// A tiles API answer that keeps the journal's error envelope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TilesApiOutcome {
    Ok {
        body: Vec<u8>,
    },
    /// A 4xx/5xx answer, with the envelope's `reason_code` when it had one.
    Rejected {
        status: u16,
        reason_code: Option<String>,
    },
    /// 403: the journal refused the tiles routes for this device.
    Forbidden,
    /// No answer, or a relay whose bridge has stopped.
    Transport,
    /// The answer was larger than the call allows.
    TooLarge,
    /// The request was refused here, before it was sent.
    Invalid,
}

impl TilesApiOutcome {
    pub(crate) fn reason(&self) -> Option<&str> {
        match self {
            Self::Rejected { reason_code, .. } => reason_code.as_deref(),
            _ => None,
        }
    }
}

/// `ts_` + 32 lowercase hex, the journal's session id.
pub(crate) fn valid_tile_session_id(id: &str) -> bool {
    id.len() == 35
        && id.starts_with("ts_")
        && id.as_bytes()[3..]
            .iter()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The `reason_code` of a `{error, reason_code, detail}` envelope: a short
/// lowercase token, or nothing.
fn tiles_reason_code(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let code = value.get("reason_code")?.as_str()?;
    (!code.is_empty()
        && code.len() <= 64
        && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
    .then(|| code.to_owned())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExportOpenError {
    InvalidPath,
    Forbidden,
    TransportUnavailable,
}

pub(crate) struct ExportDownloadStream {
    response: reqwest::Response,
    pub(crate) status: StatusCode,
    pub(crate) content_length: Option<u64>,
    pub(crate) content_range: Option<String>,
    pub(crate) etag: Option<String>,
    pub(crate) transport: &'static str,
}

impl ExportDownloadStream {
    pub(crate) async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, ()> {
        match self.response.chunk().await {
            Ok(Some(chunk)) => Ok(Some(chunk.to_vec())),
            Ok(None) => Ok(None),
            Err(_) => Err(()),
        }
    }

    pub(crate) async fn read_bounded(&mut self, max_bytes: usize) -> Vec<u8> {
        let mut out = Vec::new();
        while out.len() < max_bytes {
            match self.response.chunk().await {
                Ok(Some(chunk)) => {
                    let take = chunk.len().min(max_bytes - out.len());
                    out.extend_from_slice(&chunk[..take]);
                    if take < chunk.len() {
                        break;
                    }
                }
                _ => break,
            }
        }
        out
    }
}

const OPTIONAL_DUPLEX_BUFFER_BYTES: usize = 64 * 1024;
const OPTIONAL_MAX_RESPONSE_HEAD_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ParsedOptionalResponseHead {
    status: StatusCode,
    content_length: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OptionalBodyPlan {
    Skip,
    Strict { limit: usize },
    CapStop { limit: usize },
    BestEffort { limit: usize },
}

#[derive(Debug, PartialEq, Eq)]
struct OptionalHttpResponse {
    status: StatusCode,
    body: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OptionalHttpError {
    TooLarge,
    Transport,
}

fn is_http_tchar(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

fn is_reserved_optional_request_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("host")
        || name.eq_ignore_ascii_case("connection")
        || name.eq_ignore_ascii_case("content-length")
        || name.eq_ignore_ascii_case("transfer-encoding")
        || name.eq_ignore_ascii_case("expect")
}

fn build_optional_http_request(
    method: &str,
    confined_path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Result<Vec<u8>, ()> {
    if method.is_empty() || !method.bytes().all(is_http_tchar) {
        return Err(());
    }
    if !confined_path.starts_with('/') || !confined_path.bytes().all(|b| (0x21..=0x7e).contains(&b))
    {
        return Err(());
    }
    for &(name, value) in headers {
        if name.is_empty()
            || !name.bytes().all(is_http_tchar)
            || is_reserved_optional_request_header(name)
            || value.bytes().any(|b| matches!(b, b'\r' | b'\n' | 0))
        {
            return Err(());
        }
    }
    let mut raw = Vec::with_capacity(256);
    use std::io::Write as _;
    let _ = write!(
        raw,
        "{method} {confined_path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n"
    );
    if !body.is_empty() || matches!(method, "POST" | "PUT") {
        let _ = write!(raw, "Content-Length: {}\r\n", body.len());
    }
    for &(name, value) in headers {
        let _ = write!(raw, "{name}: {value}\r\n");
    }
    raw.extend_from_slice(b"\r\n");
    Ok(raw)
}

fn find_http_head_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|window| window == b"\r\n\r\n")
}

fn parse_optional_response_head(head_bytes: &[u8]) -> Result<ParsedOptionalResponseHead, ()> {
    let head = std::str::from_utf8(head_bytes).map_err(|_| ())?;
    let mut lines = head.split("\r\n");
    let status_line = lines.next().ok_or(())?;
    if status_line.bytes().any(|b| matches!(b, b'\r' | b'\n')) {
        return Err(());
    }
    let rest = status_line
        .strip_prefix("HTTP/1.1 ")
        .or_else(|| status_line.strip_prefix("HTTP/1.0 "))
        .ok_or(())?;
    let code_bytes = rest.as_bytes().get(..3).ok_or(())?;
    if !code_bytes.iter().all(u8::is_ascii_digit) {
        return Err(());
    }
    if let Some(&after) = rest.as_bytes().get(3)
        && after != b' '
    {
        return Err(());
    }
    let code_str = std::str::from_utf8(code_bytes).map_err(|_| ())?;
    let code: u16 = code_str.parse().map_err(|_| ())?;
    if (100..200).contains(&code) {
        return Err(());
    }
    let status = StatusCode::from_u16(code).map_err(|_| ())?;

    let mut content_length: Option<u64> = None;
    for line in lines {
        if line.bytes().any(|b| matches!(b, b'\r' | b'\n')) {
            return Err(());
        }
        let (name, raw_value) = line.split_once(':').ok_or(())?;
        if name.is_empty() || !name.bytes().all(is_http_tchar) {
            return Err(());
        }
        if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(());
        }
        if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some() {
                return Err(());
            }
            let trimmed = raw_value.trim_matches(|c| matches!(c, ' ' | '\t'));
            if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
                return Err(());
            }
            let parsed = trimmed.parse::<u64>().map_err(|_| ())?;
            content_length = Some(parsed);
        }
    }
    Ok(ParsedOptionalResponseHead {
        status,
        content_length,
    })
}

fn export_header(
    headers: &reqwest::header::HeaderMap,
    name: reqwest::header::HeaderName,
) -> Result<Option<String>, ExportOpenError> {
    let mut values = headers.get_all(name).iter();
    let Some(value) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() {
        return Err(ExportOpenError::TransportUnavailable);
    }
    value
        .to_str()
        .map(|v| Some(v.to_owned()))
        .map_err(|_| ExportOpenError::TransportUnavailable)
}

fn status_has_empty_body(status: StatusCode) -> bool {
    status == StatusCode::NO_CONTENT || status == StatusCode::NOT_MODIFIED
}

async fn read_optional_http_response<R, F>(
    reader: &mut R,
    plan_for_head: F,
) -> Result<OptionalHttpResponse, OptionalHttpError>
where
    R: tokio::io::AsyncRead + Unpin,
    F: FnOnce(&ParsedOptionalResponseHead) -> OptionalBodyPlan,
{
    use tokio::io::AsyncReadExt as _;
    let mut head_buf = Vec::with_capacity(1024);
    let mut scratch = [0u8; 4096];
    let split = loop {
        if let Some(pos) = find_http_head_end(&head_buf) {
            if pos + 4 > OPTIONAL_MAX_RESPONSE_HEAD_BYTES {
                return Err(OptionalHttpError::Transport);
            }
            break pos;
        }
        if head_buf.len() >= OPTIONAL_MAX_RESPONSE_HEAD_BYTES {
            return Err(OptionalHttpError::Transport);
        }
        let count = reader
            .read(&mut scratch)
            .await
            .map_err(|_| OptionalHttpError::Transport)?;
        if count == 0 {
            return Err(OptionalHttpError::Transport);
        }
        head_buf.extend_from_slice(&scratch[..count]);
    };

    let head = parse_optional_response_head(&head_buf[..split])
        .map_err(|()| OptionalHttpError::Transport)?;
    let leftover = &head_buf[split + 4..];
    let plan = plan_for_head(&head);

    match plan {
        OptionalBodyPlan::Skip => Ok(OptionalHttpResponse {
            status: head.status,
            body: None,
        }),
        OptionalBodyPlan::Strict { limit } => {
            if status_has_empty_body(head.status) {
                return Ok(OptionalHttpResponse {
                    status: head.status,
                    body: Some(Vec::new()),
                });
            }
            if let Some(declared) = head.content_length
                && declared > limit as u64
            {
                return Err(OptionalHttpError::TooLarge);
            }
            if let Some(declared) = head.content_length
                && (leftover.len() as u64) > declared
            {
                return Err(OptionalHttpError::Transport);
            }
            if leftover.len() > limit {
                return Err(OptionalHttpError::TooLarge);
            }
            let mut body = Vec::with_capacity(leftover.len());
            body.extend_from_slice(leftover);
            let mut chunk = [0u8; 8192];
            loop {
                let count = reader
                    .read(&mut chunk)
                    .await
                    .map_err(|_| OptionalHttpError::Transport)?;
                if count == 0 {
                    if let Some(declared) = head.content_length
                        && (body.len() as u64) != declared
                    {
                        return Err(OptionalHttpError::Transport);
                    }
                    return Ok(OptionalHttpResponse {
                        status: head.status,
                        body: Some(body),
                    });
                }
                if let Some(declared) = head.content_length
                    && (body.len() as u64).saturating_add(count as u64) > declared
                {
                    return Err(OptionalHttpError::Transport);
                }
                if count > limit.saturating_sub(body.len()) {
                    return Err(OptionalHttpError::TooLarge);
                }
                body.extend_from_slice(&chunk[..count]);
            }
        }
        OptionalBodyPlan::CapStop { limit } => {
            if status_has_empty_body(head.status) {
                return Ok(OptionalHttpResponse {
                    status: head.status,
                    body: Some(Vec::new()),
                });
            }
            let mut body = Vec::with_capacity(leftover.len().min(limit));
            let initial_take = leftover.len().min(limit);
            body.extend_from_slice(&leftover[..initial_take]);
            if body.len() == limit {
                return Ok(OptionalHttpResponse {
                    status: head.status,
                    body: Some(body),
                });
            }
            let mut chunk = [0u8; 4096];
            loop {
                let count = reader
                    .read(&mut chunk)
                    .await
                    .map_err(|_| OptionalHttpError::Transport)?;
                if count == 0 {
                    if let Some(declared) = head.content_length
                        && (body.len() as u64) < declared
                    {
                        return Err(OptionalHttpError::Transport);
                    }
                    return Ok(OptionalHttpResponse {
                        status: head.status,
                        body: Some(body),
                    });
                }
                let take = count.min(limit - body.len());
                body.extend_from_slice(&chunk[..take]);
                if body.len() == limit {
                    return Ok(OptionalHttpResponse {
                        status: head.status,
                        body: Some(body),
                    });
                }
            }
        }
        OptionalBodyPlan::BestEffort { limit } => {
            if status_has_empty_body(head.status) {
                return Ok(OptionalHttpResponse {
                    status: head.status,
                    body: Some(Vec::new()),
                });
            }
            if head
                .content_length
                .is_some_and(|declared| declared > limit as u64)
                || leftover.len() > limit
                || head
                    .content_length
                    .is_some_and(|declared| (leftover.len() as u64) > declared)
            {
                return Ok(OptionalHttpResponse {
                    status: head.status,
                    body: None,
                });
            }
            let mut body = Vec::with_capacity(leftover.len());
            body.extend_from_slice(leftover);
            let mut chunk = [0u8; 8192];
            loop {
                let Ok(count) = reader.read(&mut chunk).await else {
                    return Ok(OptionalHttpResponse {
                        status: head.status,
                        body: None,
                    });
                };
                if count == 0 {
                    let complete = head
                        .content_length
                        .is_none_or(|declared| (body.len() as u64) == declared);
                    return Ok(OptionalHttpResponse {
                        status: head.status,
                        body: complete.then_some(body),
                    });
                }
                if count > limit.saturating_sub(body.len())
                    || head.content_length.is_some_and(|declared| {
                        (body.len() as u64).saturating_add(count as u64) > declared
                    })
                {
                    return Ok(OptionalHttpResponse {
                        status: head.status,
                        body: None,
                    });
                }
                body.extend_from_slice(&chunk[..count]);
            }
        }
    }
}

async fn exchange_optional_http<S, F>(
    stream: S,
    request_head: Vec<u8>,
    request_body: Vec<u8>,
    plan_for_head: F,
) -> Result<OptionalHttpResponse, OptionalHttpError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    F: FnOnce(&ParsedOptionalResponseHead) -> OptionalBodyPlan,
{
    let (mut reader, mut writer) = tokio::io::split(stream);
    let write_fut = async move {
        use tokio::io::AsyncWriteExt as _;
        if writer.write_all(&request_head).await.is_err() {
            return;
        }
        if !request_body.is_empty() && writer.write_all(&request_body).await.is_err() {
            return;
        }
        let _ = writer.shutdown().await;
    };
    let read_fut = read_optional_http_response(&mut reader, plan_for_head);
    tokio::pin!(write_fut);
    tokio::pin!(read_fut);
    let mut write_done = false;
    loop {
        tokio::select! {
            result = &mut read_fut => return result,
            () = &mut write_fut, if !write_done => {
                write_done = true;
            }
        }
    }
}

/// A notice read. The query, when there is one, is appended after `confine_path`
/// and is never part of the string that function sees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NoticeRead {
    Probe,
    Collection,
    Ready,
    Detail(String),
    Changes {
        generation: String,
        since: u64,
        wait: u8,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NoticeHttp {
    Answered { status: u16, body: Vec<u8> },
    Transport,
    LocalRejected,
}

pub(crate) fn notice_changes_timeout(wait_secs: u64) -> Duration {
    Duration::from_secs(wait_secs) + SYSTEM_STATUS_TIMEOUT
}

/// Generic safety guard on an optional HTTP query string appended after
/// `confine_path`: forbids empty queries, whitespace, control bytes, `?`, and `#`.
fn admit_optional_query(query: &str) -> Result<(), ()> {
    if query.is_empty()
        || !query
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'?' | b'#'))
    {
        return Err(());
    }
    Ok(())
}

fn build_notice_request(
    read: NoticeRead,
    credential: &str,
) -> Result<(String, Option<String>, Duration), ()> {
    match read {
        NoticeRead::Probe => Ok((
            "/api/notifications".to_owned(),
            Some("limit=1".to_owned()),
            SYSTEM_STATUS_TIMEOUT,
        )),
        NoticeRead::Collection => {
            Ok(("/api/notifications".to_owned(), None, SYSTEM_STATUS_TIMEOUT))
        }
        NoticeRead::Ready => Ok((
            "/app/notifications/ready.json".to_owned(),
            None,
            SYSTEM_STATUS_TIMEOUT,
        )),
        NoticeRead::Detail(id) => {
            if !solstone_notice_presentation::protocol::valid_notice_id(&id) {
                return Err(());
            }
            Ok((
                format!("/api/notifications/{id}"),
                None,
                SYSTEM_STATUS_TIMEOUT,
            ))
        }
        NoticeRead::Changes {
            generation,
            since,
            wait,
        } => {
            let query = format!("generation={generation}&since={since}&wait={wait}");
            admit_notice_query(&query, credential)?;
            Ok((
                "/api/notifications/changes".to_owned(),
                Some(query),
                notice_changes_timeout(u64::from(wait)),
            ))
        }
    }
}

/// `limit=1`, or `generation`, `since` and `wait` in that order and nothing else.
/// A value that contains `&`, `#`, or the pairing credential, including any
/// percent-encoded form, is refused before a request is written.
fn admit_notice_query(query: &str, credential: &str) -> Result<(), ()> {
    if query == "limit=1" {
        return Ok(());
    }
    let mut parts = query.split('&');
    let generation = parts
        .next()
        .ok_or(())?
        .strip_prefix("generation=")
        .ok_or(())?;
    let since = parts.next().ok_or(())?.strip_prefix("since=").ok_or(())?;
    let wait = parts.next().ok_or(())?.strip_prefix("wait=").ok_or(())?;
    if parts.next().is_some() {
        return Err(());
    }
    admit_generation(generation, credential)?;
    admit_since(since, credential)?;
    admit_wait(wait)
}

fn admit_generation(value: &str, credential: &str) -> Result<(), ()> {
    if value.is_empty()
        || value.len() > 128
        || !secret_absent(value, credential)
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~'))
    {
        return Err(());
    }
    Ok(())
}

fn admit_since(value: &str, credential: &str) -> Result<(), ()> {
    if value.is_empty()
        || value.len() > 20
        || !value.bytes().all(|byte| byte.is_ascii_digit())
        || !secret_absent(value, credential)
    {
        return Err(());
    }
    value.parse::<u64>().map(|_| ()).map_err(|_| ())
}

fn admit_wait(value: &str) -> Result<(), ()> {
    if value.is_empty()
        || value.len() > 2
        || (value.len() == 2 && value.starts_with('0'))
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(());
    }
    let wait: u8 = value.parse().map_err(|_| ())?;
    if wait > 25 { Err(()) } else { Ok(()) }
}

fn secret_absent(value: &str, credential: &str) -> bool {
    if credential.is_empty() {
        return true;
    }
    let encoded = percent_encode_query(credential);
    !value.contains(credential) && !value.to_ascii_lowercase().contains(&encoded)
}

fn percent_encode_query(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02x}"));
        }
    }
    out
}

struct PrivateLinkCapabilityInner {
    client: reqwest::Client,
    origin: Url,
    opener: Arc<PrivateLinkOpener>,
    writer: Arc<OrderedCredentialWriter>,
    optional_connections: AuthenticatedConnections,
    state_lock: std::sync::Weak<PrivateStateLock>,
    bridge_status: [JournalBridgeStatusReader; 2],
    transfer_activity:
        std::sync::RwLock<Option<Arc<crate::transfer_activity::TransferActivityTracker>>>,
}

#[derive(Clone)]
pub(crate) struct PrivateLinkCapability {
    inner: Arc<PrivateLinkCapabilityInner>,
}

struct OptionalHttpCall<'a> {
    method: &'a str,
    path: &'a str,
    query: Option<&'a str>,
    headers: &'a [(&'a str, &'a str)],
    body: Vec<u8>,
    timeout: Duration,
}

impl PrivateLinkCapability {
    pub(crate) fn keyed(&self) -> bool {
        #[cfg(feature = "spl2")]
        {
            self.inner.opener.keyed.is_some()
        }
        #[cfg(not(feature = "spl2"))]
        {
            false
        }
    }

    pub(crate) fn refused_by_http(&self, epoch: u64) -> bool {
        // Only a verified transport verdict can retire a keyed device.
        if self.keyed() {
            return false;
        }
        self.facts()
            .publish_if_association_current(LinkFact::TerminalRevocation, epoch)
    }

    pub(crate) fn same_instance(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    pub(crate) fn facts(&self) -> LinkFacts {
        self.inner.opener.facts.clone()
    }

    pub(crate) fn pairing_token(&self) -> String {
        self.inner.writer.pairing_id().to_owned()
    }

    pub(crate) fn attach_transfer_activity(
        &self,
        tracker: Arc<crate::transfer_activity::TransferActivityTracker>,
    ) {
        *self
            .inner
            .transfer_activity
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(tracker);
    }

    fn transfer_activity(&self) -> Option<Arc<crate::transfer_activity::TransferActivityTracker>> {
        self.inner
            .transfer_activity
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// A bridge stops dialing once the journal refuses this device with access
    /// denied, or once other refusals reach the bridge's bound. Its local answer
    /// is then always 502, which is a refusal of this device, not an outage.
    fn bridge_stopped(&self) -> bool {
        self.inner
            .bridge_status
            .iter()
            .any(|reader| reader.status().terminal_reason.is_some())
    }

    fn refused_gateway(&self, status: StatusCode) -> bool {
        status == StatusCode::BAD_GATEWAY && self.bridge_stopped()
    }
}

/// A stopped bridge answers 502 for a refusal of this device. Classification
/// already treats 403 as denied and a locked body as locked, so the refusal
/// is presented as 403 and the body is left intact. Any other 502 stays 502.
pub(crate) fn notice_status_for_classify(status: u16, refused_gateway: bool) -> u16 {
    if refused_gateway { 403 } else { status }
}

impl PrivateLinkCapability {
    async fn execute_optional_http<F>(
        &self,
        call: OptionalHttpCall<'_>,
        plan_for_head: F,
    ) -> Result<Result<OptionalHttpResponse, OptionalHttpError>, PrivateStateError>
    where
        F: FnOnce(&ParsedOptionalResponseHead) -> OptionalBodyPlan,
    {
        let OptionalHttpCall {
            method,
            path,
            query,
            headers,
            body,
            timeout,
        } = call;
        if let Some(query) = query.filter(|query| !query.is_empty())
            && admit_optional_query(query).is_err()
        {
            return Err(PrivateStateError::InvalidTarget {
                kind: PrivateTargetKind::Observer,
            });
        }
        let confined = confine_path(&self.inner.origin, path)?;
        let target = match query {
            Some(query) if !query.is_empty() => format!("{}?{query}", confined.path()),
            _ => confined.path().to_owned(),
        };
        let Ok(request_head) = build_optional_http_request(method, &target, headers, &body) else {
            return Err(PrivateStateError::InvalidTarget {
                kind: PrivateTargetKind::Observer,
            });
        };
        let connections = self.inner.optional_connections.clone();
        let outcome = tokio::time::timeout(timeout, async move {
            let (client_io, server_io) = tokio::io::duplex(OPTIONAL_DUPLEX_BUFFER_BYTES);
            connections
                .serve(server_io)
                .await
                .map_err(|_| OptionalHttpError::Transport)?;
            exchange_optional_http(client_io, request_head, body, plan_for_head).await
        })
        .await;
        Ok(match outcome {
            Ok(result) => result,
            Err(_) => Err(OptionalHttpError::Transport),
        })
    }

    /// One notice GET. List and changes keep an error body so `reason_code` can
    /// be read. A refused query or id writes nothing.
    pub(crate) async fn notice_get(&self, read: NoticeRead) -> NoticeHttp {
        let credential = self.inner.writer.pairing_id().to_owned();
        let Ok((path, query, timeout)) = build_notice_request(read, &credential) else {
            return NoticeHttp::LocalRejected;
        };
        self.finish_notice(&path, query.as_deref(), timeout).await
    }

    async fn finish_notice(
        &self,
        path: &str,
        query: Option<&str>,
        timeout: Duration,
    ) -> NoticeHttp {
        let exchanged = self
            .execute_optional_http(
                OptionalHttpCall {
                    method: "GET",
                    path,
                    query,
                    headers: &[],
                    body: Vec::new(),
                    timeout,
                },
                |head| {
                    if head.status.is_success() {
                        OptionalBodyPlan::Strict { limit: 1024 * 1024 }
                    } else {
                        OptionalBodyPlan::CapStop {
                            limit: MAX_TILES_ERROR_BODY_BYTES,
                        }
                    }
                },
            )
            .await;
        match exchanged {
            Err(_) => NoticeHttp::LocalRejected,
            Ok(Err(OptionalHttpError::Transport)) => NoticeHttp::Transport,
            Ok(Err(OptionalHttpError::TooLarge)) => NoticeHttp::LocalRejected,
            Ok(Ok(response)) => NoticeHttp::Answered {
                status: notice_status_for_classify(
                    response.status.as_u16(),
                    self.refused_gateway(response.status),
                ),
                body: response.body.unwrap_or_default(),
            },
        }
    }

    async fn send_optional(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
        timeout: Duration,
    ) -> LinkOutcome {
        self.send_optional_bounded(method, path, headers, body, timeout, 64 * 1024)
            .await
    }

    async fn send_optional_bounded(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
        timeout: Duration,
        limit: usize,
    ) -> LinkOutcome {
        let exchanged = match self
            .execute_optional_http(
                OptionalHttpCall {
                    method,
                    path,
                    query: None,
                    headers,
                    body,
                    timeout,
                },
                |head| {
                    if head.status == StatusCode::FORBIDDEN
                        || self.refused_gateway(head.status)
                        || head.status.is_client_error()
                    {
                        OptionalBodyPlan::Skip
                    } else {
                        OptionalBodyPlan::Strict { limit }
                    }
                },
            )
            .await
        {
            Ok(exchanged) => exchanged,
            Err(_) => {
                return LinkOutcome::LocalRejected {
                    status: StatusCode::BAD_REQUEST,
                };
            }
        };
        match exchanged {
            Ok(response) => {
                if response.status == StatusCode::FORBIDDEN || self.refused_gateway(response.status)
                {
                    return LinkOutcome::Forbidden;
                }
                if response.status.is_client_error() {
                    return LinkOutcome::LocalRejected {
                        status: response.status,
                    };
                }
                LinkOutcome::Success {
                    status: response.status,
                    body: response.body.unwrap_or_default(),
                }
            }
            Err(OptionalHttpError::TooLarge) => LinkOutcome::LocalRejected {
                status: StatusCode::PAYLOAD_TOO_LARGE,
            },
            Err(OptionalHttpError::Transport) => LinkOutcome::TransportUnavailable,
        }
    }

    fn observe_source_status(&self, json: &serde_json::Value) {
        use crate::shared_sources::Advertisement;
        let supported = capabilities_from_status(json)
            .iter()
            .any(|c| c == "shared_sources");
        let state = if supported {
            Advertisement::Available(json["sources_rev"].as_str().map(str::to_owned))
        } else {
            Advertisement::Unsupported
        };
        let mut ad = self
            .inner
            .writer
            .sources
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        ad.0 = ad.0.wrapping_add(1);
        ad.1 = state;
    }

    fn tiles_offered_from(state: &TilesObservationState) -> bool {
        let seen_on = state.sticky == TilesSticky::SeenOn;
        match state.cached.as_ref().map(|(_, reading)| reading) {
            Some(reading) => match reading.availability {
                crate::tiles::Availability::On { .. } => true,
                crate::tiles::Availability::Unreadable => reading.tiles_advertised || seen_on,
                crate::tiles::Availability::Off => false,
                crate::tiles::Availability::Unknown | crate::tiles::Availability::Unavailable => {
                    seen_on
                }
            },
            None => seen_on,
        }
    }

    /// Whether the journal's menu can be opened by number. None until a status
    /// has said what the journal can do.
    fn numbered_views(&self) -> Option<bool> {
        self.inner
            .writer
            .tiles
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .numbered_views
    }

    fn observe_tiles_status(&self, json: &serde_json::Value) {
        let reading = crate::tiles::decode_status(json);
        let mut guard = self
            .inner
            .writer
            .tiles
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if json["capabilities"].is_array() {
            guard.numbered_views = Some(
                capabilities_from_status(json)
                    .iter()
                    .any(|capability| capability == "dashboard_window"),
            );
        }
        match reading.availability {
            crate::tiles::Availability::On { .. } => {
                guard.sticky = TilesSticky::SeenOn;
            }
            crate::tiles::Availability::Unreadable if reading.tiles_advertised => {
                guard.sticky = TilesSticky::SeenOn;
            }
            crate::tiles::Availability::Off => {
                guard.sticky = TilesSticky::ExplicitOff;
            }
            crate::tiles::Availability::Unreadable
            | crate::tiles::Availability::Unknown
            | crate::tiles::Availability::Unavailable => {}
        }
        guard.cached = Some((std::time::Instant::now(), reading));
        let offered = Self::tiles_offered_from(&guard);
        self.inner
            .writer
            .tiles_offered_tx
            .send_if_modified(|current| {
                if *current == offered {
                    false
                } else {
                    *current = offered;
                    true
                }
            });
    }

    pub(crate) fn seen_tiles_on(&self) -> bool {
        self.inner
            .writer
            .tiles
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .sticky
            == TilesSticky::SeenOn
    }

    pub(crate) fn explicit_tiles_off(&self) -> bool {
        self.inner
            .writer
            .tiles
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .sticky
            == TilesSticky::ExplicitOff
    }

    pub(crate) fn tiles_offered(&self) -> bool {
        let guard = self
            .inner
            .writer
            .tiles
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        Self::tiles_offered_from(&guard)
    }

    pub(crate) fn subscribe_tiles_offered(&self) -> tokio::sync::watch::Receiver<bool> {
        self.inner.writer.tiles_offered_tx.subscribe()
    }

    fn fresh_tiles_status(&self, max_age: Duration) -> Option<crate::tiles::StatusReading> {
        self.inner
            .writer
            .tiles
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .cached
            .as_ref()
            .filter(|(at, _)| at.elapsed() <= max_age)
            .map(|(_, reading)| reading.clone())
    }

    /// Make the next tiles read ask the journal's status again.
    pub(crate) fn forget_tiles_status(&self) {
        self.inner
            .writer
            .tiles
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .cached = None;
    }

    /// What status says about tiles. A reading from any status request in the
    /// last `max_age` is reused, so the tiles poll shares the app's status
    /// request rather than adding a second one. `None` means unreachable.
    pub(crate) async fn tiles_status(
        &self,
        max_age: Duration,
    ) -> Option<crate::tiles::StatusReading> {
        if let Some(reading) = self.fresh_tiles_status(max_age) {
            return Some(reading);
        }
        self.request_tiles_status().await
    }

    /// New session admission must use this response, never an observation
    /// from before the open or from another caller's concurrent poll.
    pub(crate) async fn request_tiles_status(&self) -> Option<crate::tiles::StatusReading> {
        let json = self
            .optional_status_json(SYSTEM_STATUS_TIMEOUT)
            .await
            .ok()?;
        // A malformed 200 is reachable but carries no authorization.
        Some(crate::tiles::decode_status(&json.unwrap_or_default()))
    }

    pub(crate) async fn tiles_pins_get(&self, if_none_match: Option<&str>) -> LinkOutcome {
        let etag = if_none_match
            .filter(|rev| rev.bytes().all(|b| b.is_ascii_alphanumeric()))
            .map(|rev| format!("\"{rev}\""));
        let mut headers: Vec<(&str, &str)> = vec![("Cache-Control", "no-cache")];
        if let Some(etag) = etag.as_deref() {
            headers.push(("If-None-Match", etag));
        }
        self.send_optional_bounded(
            "GET",
            TILES_PINS_PATH,
            &headers,
            Vec::new(),
            SYSTEM_STATUS_TIMEOUT,
            MAX_TILES_PINS_RESPONSE_BYTES,
        )
        .await
    }

    pub(crate) async fn tiles_blob_get(&self, cid: &str, limit: usize) -> LinkOutcome {
        if !crate::tiles::valid_cid(cid) {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        }
        let path = format!("/app/tiles/api/blobs/{cid}");
        self.send_optional_bounded("GET", &path, &[], Vec::new(), SYSTEM_STATUS_TIMEOUT, limit)
            .await
    }

    pub(crate) async fn tiles_pin_put(&self, tile_id: &str, pinned: bool) -> LinkOutcome {
        if !crate::tiles::valid_tile_id(tile_id) {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        }
        let Ok(body) = serde_json::to_vec(&serde_json::json!({ "pinned": pinned })) else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        let path = format!("/app/tiles/api/tiles/{tile_id}/pin");
        self.send_optional_bounded(
            "PUT",
            &path,
            &[("Content-Type", "application/json")],
            body,
            SYSTEM_STATUS_TIMEOUT,
            64 * 1024,
        )
        .await
    }

    /// `GET /app/tiles/api/tiles/{id}/package`, keeping the journal's error envelope.
    pub(crate) async fn tiles_package_get(&self, tile_id: &str) -> TilesApiOutcome {
        if !crate::tiles::valid_tile_id(tile_id) {
            return TilesApiOutcome::Invalid;
        }
        let path = format!("/app/tiles/api/tiles/{tile_id}/package");
        self.send_tiles_api(
            "GET",
            &path,
            &[("Cache-Control", "no-cache")],
            Vec::new(),
            SYSTEM_STATUS_TIMEOUT,
            MAX_TILES_PACKAGE_RESPONSE_BYTES,
        )
        .await
    }

    /// `POST /app/tiles/api/sessions/open`.
    pub(crate) async fn tiles_session_open(&self, tile_id: &str) -> TilesApiOutcome {
        if !crate::tiles::valid_tile_id(tile_id) {
            return TilesApiOutcome::Invalid;
        }
        let Ok(body) = serde_json::to_vec(&serde_json::json!({ "tile_id": tile_id })) else {
            return TilesApiOutcome::Invalid;
        };
        self.send_tiles_api(
            "POST",
            "/app/tiles/api/sessions/open",
            &[("Content-Type", "application/json")],
            body,
            SYSTEM_STATUS_TIMEOUT,
            64 * 1024,
        )
        .await
    }

    /// `POST /app/tiles/api/sessions/{sid}/data` with the tile's JSON bytes, unchanged.
    pub(crate) async fn tiles_session_data(
        &self,
        session_id: &str,
        body: Vec<u8>,
    ) -> TilesApiOutcome {
        if !valid_tile_session_id(session_id) || body.len() > MAX_TILE_DATA_REQUEST_BYTES {
            return TilesApiOutcome::Invalid;
        }
        let path = format!("/app/tiles/api/sessions/{session_id}/data");
        self.send_tiles_api(
            "POST",
            &path,
            &[
                ("Content-Type", "application/json"),
                ("Cache-Control", "no-store"),
            ],
            body,
            SYSTEM_STATUS_TIMEOUT,
            MAX_TILE_DATA_RESPONSE_BYTES,
        )
        .await
    }

    /// `POST /app/tiles/api/sessions/{sid}/close`. Best effort.
    pub(crate) async fn tiles_session_close(&self, session_id: &str) -> TilesApiOutcome {
        if !valid_tile_session_id(session_id) {
            return TilesApiOutcome::Invalid;
        }
        let path = format!("/app/tiles/api/sessions/{session_id}/close");
        self.send_tiles_api(
            "POST",
            &path,
            &[],
            Vec::new(),
            SYSTEM_STATUS_TIMEOUT,
            8 * 1024,
        )
        .await
    }

    /// One tile asset by content address, with its own time budget: an asset
    /// can be megabytes over the relay, which a status read's budget doesn't cover.
    pub(crate) async fn tiles_asset_get(
        &self,
        cid: &str,
        limit: usize,
        timeout: Duration,
    ) -> LinkOutcome {
        if !crate::tiles::valid_cid(cid) {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        }
        let path = format!("/app/tiles/api/blobs/{cid}");
        self.send_optional_bounded("GET", &path, &[], Vec::new(), timeout, limit)
            .await
    }

    /// Like `send_optional_bounded`, but an error answer keeps the journal's
    /// `reason_code`, so the caller reads it instead of guessing from the status.
    /// 403 and a refused gateway keep today's meaning.
    #[cfg(feature = "glow")]
    pub(crate) async fn glow_request(
        &self,
        path: &str,
        body: Vec<u8>,
        session: Option<&str>,
    ) -> Option<(u16, Vec<u8>)> {
        let method = if body.is_empty() { "GET" } else { "POST" };
        let is_upload = matches!(
            path,
            "/app/devices/ingest/glow/part" | "/app/devices/ingest/glow/finish"
        );
        let payload_bytes = body.len() as u64;
        let tracker = if is_upload {
            self.transfer_activity()
        } else {
            None
        };
        let mut guard = tracker.as_ref().map(|t| t.begin());
        let mut headers = vec![
            ("Cache-Control", "no-store"),
            ("Content-Type", "application/json"),
        ];
        if let Some(id) = session {
            headers.push(("X-Solstone-Glow-Session", id));
        }
        let response = self
            .execute_optional_http(
                OptionalHttpCall {
                    method,
                    path,
                    query: None,
                    headers: &headers,
                    body,
                    timeout: Duration::from_secs(45),
                },
                |_| OptionalBodyPlan::Strict { limit: 512 * 1024 },
            )
            .await
            .ok()?
            .ok()?;
        let status = response.status.as_u16();
        if is_upload
            && (200..=299).contains(&status)
            && let Some(ref mut g) = guard
        {
            g.record_confirmed_bytes(payload_bytes);
        }
        Some((status, response.body.unwrap_or_default()))
    }

    async fn send_tiles_api(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
        timeout: Duration,
        limit: usize,
    ) -> TilesApiOutcome {
        let exchanged = match self
            .execute_optional_http(
                OptionalHttpCall {
                    method,
                    path,
                    query: None,
                    headers,
                    body,
                    timeout,
                },
                |head| {
                    if head.status == StatusCode::FORBIDDEN || self.refused_gateway(head.status) {
                        OptionalBodyPlan::Skip
                    } else if head.status.is_success() {
                        OptionalBodyPlan::Strict { limit }
                    } else {
                        OptionalBodyPlan::CapStop {
                            limit: MAX_TILES_ERROR_BODY_BYTES,
                        }
                    }
                },
            )
            .await
        {
            Ok(exchanged) => exchanged,
            Err(_) => return TilesApiOutcome::Invalid,
        };
        match exchanged {
            Ok(response) => {
                if response.status == StatusCode::FORBIDDEN {
                    return TilesApiOutcome::Forbidden;
                }
                if self.refused_gateway(response.status) {
                    return TilesApiOutcome::Transport;
                }
                let body = response.body.unwrap_or_default();
                if response.status.is_success() {
                    return TilesApiOutcome::Ok { body };
                }
                TilesApiOutcome::Rejected {
                    status: response.status.as_u16(),
                    reason_code: tiles_reason_code(&body),
                }
            }
            Err(OptionalHttpError::TooLarge) => TilesApiOutcome::TooLarge,
            Err(OptionalHttpError::Transport) => TilesApiOutcome::Transport,
        }
    }

    pub(crate) fn sources_advertisement(&self) -> (u64, crate::shared_sources::Advertisement) {
        self.inner
            .writer
            .sources
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub(crate) async fn shared_source_request(
        &self,
        entries: Option<&[crate::shared_sources::Entry]>,
    ) -> LinkOutcome {
        let (method, path, headers, body): (&str, &str, &[(&str, &str)], Vec<u8>) = match entries {
            Some(entries) => {
                let Ok(body) = serde_json::to_vec(entries) else {
                    return LinkOutcome::LocalRejected {
                        status: StatusCode::BAD_REQUEST,
                    };
                };
                (
                    "PUT",
                    "/app/network/api/clients/self/sources",
                    &[("Content-Type", "application/json")],
                    body,
                )
            }
            None => ("GET", "/app/network/api/sources", &[], Vec::new()),
        };
        self.send_optional_bounded(
            method,
            path,
            headers,
            body,
            SYSTEM_STATUS_TIMEOUT,
            4 * 1024 * 1024,
        )
        .await
    }

    pub(crate) async fn sources_catalog_get(
        &self,
        locale: Option<&str>,
        timeout: Duration,
    ) -> LinkOutcome {
        let mut headers: Vec<(&str, &str)> = Vec::new();
        if let Some(tag) = locale.and_then(locale_tag) {
            headers.push(("X-Solstone-Locale", tag));
        }
        self.send_optional_bounded(
            "GET",
            SOURCES_CATALOG_PATH,
            &headers,
            Vec::new(),
            timeout,
            MAX_SOURCES_CATALOG_RESPONSE_BYTES,
        )
        .await
    }

    pub(crate) async fn clients_self_get(&self, timeout: Duration) -> LinkOutcome {
        self.send_optional(
            "GET",
            "/app/network/api/clients/self",
            &[],
            Vec::new(),
            timeout,
        )
        .await
    }

    pub(crate) async fn about_get(&self, timeout: Duration) -> LinkOutcome {
        self.send_optional("GET", "/api/system/about", &[], Vec::new(), timeout)
            .await
    }

    // Authenticated current-device PUT is forwarded; optional failure if the journal/bridge rejects it.
    pub(crate) async fn clients_self_put(&self, body: Vec<u8>, timeout: Duration) -> LinkOutcome {
        self.send_optional(
            "PUT",
            "/app/network/api/clients/self",
            &[("Content-Type", "application/json")],
            body,
            timeout,
        )
        .await
    }

    /// Sends a migration decision. The journal's refusal reason matters here, so
    /// unlike the other optional calls this keeps it.
    pub(crate) async fn clients_self_migration_put(
        &self,
        body: String,
        timeout: Duration,
    ) -> MigrationReply {
        let Ok(Ok(response)) = self
            .execute_optional_http(
                OptionalHttpCall {
                    method: "PUT",
                    path: "/app/network/api/clients/self/migration",
                    query: None,
                    headers: &[("Content-Type", "application/json")],
                    body: body.into_bytes(),
                    timeout,
                },
                |_| OptionalBodyPlan::BestEffort { limit: 65536 },
            )
            .await
        else {
            return MigrationReply::Unreachable;
        };
        let status = response.status.as_u16();
        let reason = response
            .body
            .as_deref()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok())
            .and_then(|value| value.get("reason_code")?.as_str().map(str::to_owned));
        MigrationReply::Answered { status, reason }
    }

    pub(crate) async fn relay_access_get(&self, timeout: Duration) -> LinkOutcome {
        self.send_optional(
            "GET",
            "/app/network/api/relay/access",
            &[],
            Vec::new(),
            timeout,
        )
        .await
    }

    pub(crate) async fn local_endpoints_get(&self, timeout: Duration) -> LinkOutcome {
        self.send_optional(
            "GET",
            "/app/network/local-endpoints",
            &[],
            Vec::new(),
            timeout,
        )
        .await
    }

    pub(crate) async fn blocking_optional<T: Send + 'static>(
        &self,
        operation: impl FnOnce(Arc<OrderedCredentialWriter>, Arc<PrivateLinkOpener>) -> Result<T, ()>
        + Send
        + 'static,
    ) -> Result<T, ()> {
        let state_lock = self.inner.state_lock.upgrade().ok_or(())?;
        let writer = Arc::clone(&self.inner.writer);
        let opener = Arc::clone(&self.inner.opener);
        tokio::task::spawn_blocking(move || {
            let _state_lock = state_lock;
            operation(writer, opener)
        })
        .await
        .map_err(|_| ())?
    }

    pub(crate) async fn retry_optional_reconciliation(
        &self,
        attempt: Arc<OptionalAttemptLease>,
    ) -> Result<bool, ()> {
        self.blocking_optional(move |writer, opener| {
            writer.retry_durable_reconciliation_with_attempt(&opener, Some(&attempt))
        })
        .await
    }

    pub(crate) fn writer(&self) -> Arc<OrderedCredentialWriter> {
        self.inner.writer.clone()
    }

    pub(crate) fn opener_relay_incarnation(&self) -> u64 {
        self.inner.opener.relay_incarnation()
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn replace_relay_transport(&self, client: TransportClient) {
        self.inner.opener.replace_relay_transport(client);
    }

    #[cfg(test)]
    pub(crate) fn opener(&self) -> Arc<PrivateLinkOpener> {
        self.inner.opener.clone()
    }

    async fn send(&self, builder: RequestBuilder, timeout: Duration) -> LinkOutcome {
        match builder.timeout(timeout).send().await {
            Ok(response) => {
                let status = response.status();
                if status == StatusCode::FORBIDDEN || self.refused_gateway(status) {
                    return LinkOutcome::Forbidden;
                }
                if status.is_client_error() {
                    return LinkOutcome::LocalRejected { status };
                }
                match response.bytes().await {
                    Ok(body) => LinkOutcome::Success {
                        status,
                        body: body.to_vec(),
                    },
                    Err(_) => LinkOutcome::TransportUnavailable,
                }
            }
            Err(_) => LinkOutcome::TransportUnavailable,
        }
    }

    async fn send_ingest(&self, builder: RequestBuilder, timeout: Duration) -> LinkOutcome {
        match builder.timeout(timeout).send().await {
            Ok(response) => {
                let status = response.status();
                if status == StatusCode::FORBIDDEN || self.refused_gateway(status) {
                    return LinkOutcome::Forbidden;
                }
                if status == StatusCode::BAD_REQUEST {
                    // A note file the journal refuses is a fault the app must keep
                    // aside, so its reason has to survive this answer.
                    return match response.bytes().await {
                        Ok(body) if is_invalid_note_refusal(&body) => LinkOutcome::Success {
                            status,
                            body: body.to_vec(),
                        },
                        _ => LinkOutcome::LocalRejected { status },
                    };
                }
                match response.bytes().await {
                    Ok(body) => {
                        if status == StatusCode::OK {
                            LinkOutcome::Success {
                                status,
                                body: body.to_vec(),
                            }
                        } else {
                            let len = body.len().min(16384);
                            LinkOutcome::Success {
                                status,
                                body: body[..len].to_vec(),
                            }
                        }
                    }
                    Err(_) => LinkOutcome::TransportUnavailable,
                }
            }
            Err(_) => LinkOutcome::TransportUnavailable,
        }
    }

    // Import refusals carry an owner-readable reason. Bound the response while
    // reading it, including when it arrives without a length.
    async fn send_import(&self, builder: RequestBuilder, timeout: Duration) -> LinkOutcome {
        self.send_import_bounded(
            with_language(builder, solstone_i18n::locale()),
            timeout,
            MAX_IMPORT_RESPONSE_BYTES,
        )
        .await
    }

    async fn send_import_bounded(
        &self,
        builder: RequestBuilder,
        timeout: Duration,
        max_bytes: usize,
    ) -> LinkOutcome {
        self.try_send_import_bounded(builder, timeout, max_bytes, false)
            .await
            .unwrap_or(LinkOutcome::TransportUnavailable)
    }

    async fn try_send_import_bounded(
        &self,
        builder: RequestBuilder,
        timeout: Duration,
        max_bytes: usize,
        chunk_put: bool,
    ) -> Result<LinkOutcome, reqwest::Error> {
        let mut response = builder.timeout(timeout).send().await?;
        let status = response.status();
        if status == StatusCode::FORBIDDEN || self.refused_gateway(status) {
            return Ok(LinkOutcome::Forbidden);
        }
        let mut body = Vec::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) if chunk.len() <= max_bytes - body.len() => {
                    body.extend_from_slice(&chunk);
                }
                Ok(None) => return Ok(LinkOutcome::Success { status, body }),
                Ok(Some(_)) => return Ok(LinkOutcome::TransportUnavailable),
                Err(_) if chunk_put && !status.is_success() => {
                    // Received error headers already answer the PUT; a stalled error body
                    // cannot establish that the upload timed out without progress.
                    return Ok(match status.as_u16() {
                        401 | 507 => LinkOutcome::Success {
                            status,
                            body: Vec::new(),
                        },
                        _ => LinkOutcome::TransportUnavailable,
                    });
                }
                Err(error) => return Err(error),
            }
        }
    }

    pub(crate) async fn import_sources(&self) -> LinkOutcome {
        let Ok(url) = confine_path(&self.inner.origin, "/app/import/api/sources") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send_import_bounded(
            self.inner
                .client
                .get(url)
                .header(reqwest::header::CACHE_CONTROL, "no-cache"),
            LISTING_TIMEOUT,
            MAX_IMPORT_SOURCES_RESPONSE_BYTES,
        )
        .await
    }

    pub(crate) async fn import_upload_create(&self, payload: &serde_json::Value) -> LinkOutcome {
        let Ok(url) = confine_path(&self.inner.origin, "/app/import/api/uploads") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send_import(self.inner.client.post(url).json(payload), INGEST_TIMEOUT)
            .await
    }

    pub(crate) async fn import_upload_chunk(
        &self,
        upload_id: &str,
        offset: u64,
        bytes: Vec<u8>,
        chunk_sha256: &str,
    ) -> Result<LinkOutcome, reqwest::Error> {
        if !crate::import::valid_upload_id(upload_id)
            || !crate::import::valid_sha256_hex(chunk_sha256)
        {
            return Ok(LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            });
        }
        let path = format!("/app/import/api/uploads/{upload_id}");
        let Ok(mut url) = confine_path(&self.inner.origin, &path) else {
            return Ok(LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            });
        };
        url.query_pairs_mut()
            .append_pair("offset", &offset.to_string());
        let len = bytes.len();
        let tracker = self.transfer_activity();
        let mut guard = tracker.as_ref().map(|t| t.begin());
        let outcome = self
            .try_send_import_bounded(
                with_language(self.inner.client.put(url), solstone_i18n::locale())
                    .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
                    .header(reqwest::header::CONTENT_LENGTH, len.to_string())
                    .header("X-Chunk-Sha256", chunk_sha256)
                    .body(bytes),
                IMPORT_CHUNK_TIMEOUT,
                MAX_IMPORT_RESPONSE_BYTES,
                true,
            )
            .await;
        if let Ok(LinkOutcome::Success { status, .. }) = &outcome
            && status.is_success()
            && let Some(ref mut g) = guard
        {
            g.record_confirmed_bytes(len as u64);
        }
        outcome
    }

    pub(crate) async fn import_upload_status(&self, upload_id: &str) -> LinkOutcome {
        if !crate::import::valid_upload_id(upload_id) {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        }
        let path = format!("/app/import/api/uploads/{upload_id}");
        let Ok(url) = confine_path(&self.inner.origin, &path) else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send_import(
            self.inner
                .client
                .get(url)
                .header(reqwest::header::CACHE_CONTROL, "no-cache"),
            LISTING_TIMEOUT,
        )
        .await
    }

    pub(crate) async fn import_upload_commit(&self, upload_id: &str, sha256: &str) -> LinkOutcome {
        if !crate::import::valid_upload_id(upload_id) || !crate::import::valid_sha256_hex(sha256) {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        }
        let path = format!("/app/import/api/uploads/{upload_id}/commit");
        let Ok(url) = confine_path(&self.inner.origin, &path) else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send_import(
            self.inner
                .client
                .post(url)
                .json(&serde_json::json!({"sha256": sha256})),
            IMPORT_COMMIT_TIMEOUT,
        )
        .await
    }

    pub(crate) async fn import_upload_abort(&self, upload_id: &str) -> LinkOutcome {
        if !crate::import::valid_upload_id(upload_id) {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        }
        let path = format!("/app/import/api/uploads/{upload_id}");
        let Ok(url) = confine_path(&self.inner.origin, &path) else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send_import(self.inner.client.delete(url), IMPORT_ABORT_TIMEOUT)
            .await
    }

    pub(crate) async fn export_download_open(
        &self,
        download_path: &str,
        range_header: Option<&str>,
        if_range_header: Option<&str>,
    ) -> Result<ExportDownloadStream, ExportOpenError> {
        if !is_export_download_path(download_path) {
            return Err(ExportOpenError::InvalidPath);
        }
        let Ok(url) = confine_path(&self.inner.origin, download_path) else {
            return Err(ExportOpenError::InvalidPath);
        };
        let mut req = self
            .inner
            .client
            .get(url)
            .header(reqwest::header::CACHE_CONTROL, "no-cache");
        if let Some(range) = range_header {
            req = req.header(reqwest::header::RANGE, range);
        }
        if let Some(if_range) = if_range_header {
            req = req.header(reqwest::header::IF_RANGE, if_range);
        }
        let response = match tokio::time::timeout(Duration::from_secs(60), req.send()).await {
            Ok(Ok(resp)) => resp,
            _ => return Err(ExportOpenError::TransportUnavailable),
        };
        let status = response.status();
        if status == StatusCode::FORBIDDEN || self.refused_gateway(status) {
            return Err(ExportOpenError::Forbidden);
        }
        let headers = response.headers();
        let content_length = export_header(headers, reqwest::header::CONTENT_LENGTH)?
            .map(|raw| {
                raw.parse::<u64>()
                    .map_err(|_| ExportOpenError::TransportUnavailable)
            })
            .transpose()?;
        let content_range = export_header(headers, reqwest::header::CONTENT_RANGE)?;
        let etag = export_header(headers, reqwest::header::ETAG)?;
        let transport = self.inner.opener.last_transport().unwrap_or("local");
        Ok(ExportDownloadStream {
            response,
            status,
            content_length,
            content_range,
            etag,
            transport,
        })
    }

    pub(crate) async fn import_save(
        &self,
        form: multipart::Form,
        payload_bytes: u64,
    ) -> LinkOutcome {
        let Ok(url) = confine_path(&self.inner.origin, "/app/import/api/save") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        let tracker = self.transfer_activity();
        let mut guard = tracker.as_ref().map(|t| t.begin());
        let outcome = self
            .send_import(
                self.inner.client.post(url).multipart(form),
                IMPORT_SAVE_TIMEOUT,
            )
            .await;
        if let LinkOutcome::Success { status, .. } = &outcome
            && status.is_success()
            && let Some(ref mut g) = guard
        {
            g.record_confirmed_bytes(payload_bytes);
        }
        outcome
    }

    pub(crate) async fn import_start(&self, path: &str, timestamp: &str) -> LinkOutcome {
        let Ok(url) = confine_path(&self.inner.origin, "/app/import/api/start") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send_import(
            self.inner
                .client
                .post(url)
                .json(&serde_json::json!({"path": path, "timestamp": timestamp})),
            INGEST_TIMEOUT,
        )
        .await
    }

    pub(crate) async fn import_status(&self, import_id: &str) -> LinkOutcome {
        if !crate::import::valid_import_id(import_id) {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        }
        let path = format!("/app/import/api/{import_id}");
        let Ok(url) = confine_path(&self.inner.origin, &path) else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send_import(self.inner.client.get(url), INGEST_TIMEOUT)
            .await
    }

    fn ingest_v3_url(&self, suffix: &str) -> Result<Url, LinkOutcome> {
        confine_path(&self.inner.origin, &format!("{INGEST_PATH}{suffix}")).map_err(|_| {
            LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            }
        })
    }

    fn validate_day(day: &str) -> bool {
        day.len() == 8 && day.bytes().all(|byte| byte.is_ascii_digit())
    }

    pub(crate) async fn ingest(&self, form: multipart::Form, payload_bytes: u64) -> LinkOutcome {
        let Ok(url) = self.ingest_v3_url("") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        let tracker = self.transfer_activity();
        let mut guard = tracker.as_ref().map(|t| t.begin());
        let outcome = self
            .send_ingest(
                self.inner
                    .client
                    .post(url)
                    .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS)
                    .multipart(form),
                INGEST_TIMEOUT,
            )
            .await;
        if let LinkOutcome::Success { status, .. } = &outcome
            && status.is_success()
            && let Some(ref mut g) = guard
        {
            g.record_confirmed_bytes(payload_bytes);
        }
        outcome
    }

    /// Upload a folder or selected photo through `POST /app/devices/ingest` while
    /// preserving structured JSON bodies on `400`, `409`, and `503` responses.
    pub(crate) async fn ingest_structured(
        &self,
        form: multipart::Form,
        payload_bytes: u64,
    ) -> LinkOutcome {
        let Ok(url) = self.ingest_v3_url("") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        let tracker = self.transfer_activity();
        let mut guard = tracker.as_ref().map(|t| t.begin());
        let outcome = self
            .send_import_bounded(
                self.inner
                    .client
                    .post(url)
                    .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS)
                    .multipart(form),
                INGEST_TIMEOUT,
                MAX_FOLDER_PHOTOS_RESPONSE_BYTES,
            )
            .await;
        if let LinkOutcome::Success { status, .. } = &outcome
            && status.is_success()
            && let Some(ref mut g) = guard
        {
            g.record_confirmed_bytes(payload_bytes);
        }
        outcome
    }

    pub(crate) async fn segments_day(&self, day: &str, source: Option<&str>) -> LinkOutcome {
        if !Self::validate_day(day) {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        }
        let Ok(mut url) = self.ingest_v3_url(&format!("/segments/{day}")) else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        if let Some(source) = source {
            url.query_pairs_mut().append_pair("source", source);
        }
        self.send(
            self.inner
                .client
                .get(url)
                .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS),
            LISTING_TIMEOUT,
        )
        .await
    }

    /// What the journal says it accepts. An older journal lists none.
    pub(crate) async fn system_capabilities(&self) -> Result<Vec<String>, LinkOutcome> {
        let json = self
            .primary_status_json()
            .await?
            .ok_or(LinkOutcome::Success {
                status: StatusCode::OK,
                body: Vec::new(),
            })?;
        Ok(capabilities_from_status(&json))
    }

    /// The vaults this journal has from other devices.
    pub(crate) async fn obsidian_vaults(&self) -> LinkOutcome {
        let Ok(url) = self.ingest_v3_url("/obsidian/vaults") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send(
            self.inner
                .client
                .get(url)
                .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS),
            LISTING_TIMEOUT,
        )
        .await
    }

    /// The owner's active facets from the paired journal (Protocol v3 folder contract).
    pub(crate) async fn journal_facets(&self) -> LinkOutcome {
        let Ok(url) = self.ingest_v3_url("/folder/facets") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send(
            self.inner
                .client
                .get(url)
                .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS)
                .header(reqwest::header::CACHE_CONTROL, "no-cache"),
            LISTING_TIMEOUT,
        )
        .await
    }

    /// The supported file-type list published by the paired journal for folder sources.
    pub(crate) async fn folder_supported_types(&self) -> LinkOutcome {
        let Ok(url) = self.ingest_v3_url("/folder/supported") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send(
            self.inner
                .client
                .get(url)
                .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS),
            LISTING_TIMEOUT,
        )
        .await
    }

    /// Backfill work estimate for a folder preview range.
    pub(crate) async fn folder_backfill_estimate(&self, body: &serde_json::Value) -> LinkOutcome {
        let Ok(url) = self.ingest_v3_url("/folder/estimate") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send(
            self.inner
                .client
                .post(url)
                .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS)
                .json(body),
            LISTING_TIMEOUT,
        )
        .await
    }

    async fn folder_photos_post(
        &self,
        suffix: &str,
        body: &serde_json::Value,
        timeout: Duration,
    ) -> LinkOutcome {
        let Ok(url) = self.ingest_v3_url(suffix) else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        self.send_import_bounded(
            self.inner
                .client
                .post(url)
                .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS)
                .header(
                    solstone_folder_sync::photo_contract::FOLDER_PHOTOS_HEADER_NAME,
                    solstone_folder_sync::photo_contract::FOLDER_PHOTOS_HEADER_VALUE,
                )
                .json(body),
            timeout,
            MAX_FOLDER_PHOTOS_RESPONSE_BYTES,
        )
        .await
    }

    pub(crate) async fn folder_photos_scan_start(&self, body: &serde_json::Value) -> LinkOutcome {
        self.folder_photos_post("/folder/photos/scan/start", body, LISTING_TIMEOUT)
            .await
    }

    pub(crate) async fn folder_photos_scan_batch(&self, body: &serde_json::Value) -> LinkOutcome {
        self.folder_photos_post("/folder/photos/scan/batch", body, INGEST_TIMEOUT)
            .await
    }

    pub(crate) async fn folder_photos_scan_finish(&self, body: &serde_json::Value) -> LinkOutcome {
        self.folder_photos_post("/folder/photos/scan/finish", body, INGEST_TIMEOUT)
            .await
    }

    pub(crate) async fn folder_photos_scan_changes(&self, body: &serde_json::Value) -> LinkOutcome {
        self.folder_photos_post("/folder/photos/scan/changes", body, INGEST_TIMEOUT)
            .await
    }

    pub(crate) async fn folder_photos_status(&self, body: &serde_json::Value) -> LinkOutcome {
        self.folder_photos_post("/folder/photos/status", body, LISTING_TIMEOUT)
            .await
    }

    pub(crate) async fn folder_photos_configure(&self, body: &serde_json::Value) -> LinkOutcome {
        self.folder_photos_post("/folder/photos/configure", body, LISTING_TIMEOUT)
            .await
    }

    pub(crate) async fn folder_photos_wanted(&self, folder_id: &str, limit: usize) -> LinkOutcome {
        if !solstone_folder_sync::photo_contract::is_valid_folder_id(folder_id) {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        }
        let Ok(mut url) = self.ingest_v3_url("/folder/photos/wanted") else {
            return LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            };
        };
        let clamped_limit = limit.clamp(1, 100);
        url.query_pairs_mut()
            .append_pair("folder_id", folder_id)
            .append_pair("limit", &clamped_limit.to_string());
        self.send_import_bounded(
            self.inner
                .client
                .get(url)
                .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS)
                .header(
                    solstone_folder_sync::photo_contract::FOLDER_PHOTOS_HEADER_NAME,
                    solstone_folder_sync::photo_contract::FOLDER_PHOTOS_HEADER_VALUE,
                )
                .header(reqwest::header::CACHE_CONTROL, "no-cache"),
            LISTING_TIMEOUT,
            MAX_FOLDER_PHOTOS_RESPONSE_BYTES,
        )
        .await
    }

    pub(crate) async fn folder_photos_non_copy(&self, body: &serde_json::Value) -> LinkOutcome {
        self.folder_photos_post("/folder/photos/non-copy", body, LISTING_TIMEOUT)
            .await
    }

    pub(crate) async fn system_status_info(&self) -> Result<SystemStatusInfo, LinkOutcome> {
        let Some(json) = self.primary_status_json().await? else {
            return Ok(SystemStatusInfo::default());
        };
        Ok(SystemStatusInfo {
            version: version_from_status(&json),
            capabilities: capabilities_from_status(&json),
        })
    }

    async fn primary_status_json(&self) -> Result<Option<serde_json::Value>, LinkOutcome> {
        let Ok(url) = confine_path(&self.inner.origin, SYSTEM_STATUS_PATH) else {
            return Err(LinkOutcome::LocalRejected {
                status: StatusCode::BAD_REQUEST,
            });
        };
        let outcome = self
            .send(
                self.inner
                    .client
                    .get(url)
                    .header(reqwest::header::CACHE_CONTROL, "no-cache"),
                SYSTEM_STATUS_TIMEOUT,
            )
            .await;
        self.decode_system_status(outcome)
    }

    pub(crate) async fn system_status(&self) -> Result<Option<String>, LinkOutcome> {
        self.system_status_info().await.map(|info| info.version)
    }

    pub(crate) async fn social_status_probe(&self) -> SocialStatusProbe {
        let Ok(url) = confine_path(&self.inner.origin, SOCIAL_STATUS_PATH) else {
            return SocialStatusProbe::Unreachable;
        };
        let sent = self
            .inner
            .client
            .get(url)
            .header(reqwest::header::CACHE_CONTROL, "no-cache")
            .timeout(SYSTEM_STATUS_TIMEOUT)
            .send()
            .await;
        let Ok(mut response) = sent else {
            return SocialStatusProbe::Unreachable;
        };
        let status = response.status();
        let refused_gateway = self.refused_gateway(status);
        if status != StatusCode::OK || refused_gateway {
            return classify_social_status_response(status, refused_gateway, None);
        }
        if response
            .content_length()
            .is_some_and(|len| len > MAX_SOCIAL_STATUS_RESPONSE_BYTES as u64)
        {
            return SocialStatusProbe::Unreachable;
        }
        let mut body = Vec::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if chunk.len() > MAX_SOCIAL_STATUS_RESPONSE_BYTES - body.len() {
                        return SocialStatusProbe::Unreachable;
                    }
                    body.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(_) => return SocialStatusProbe::Unreachable,
            }
        }
        classify_social_status_response(status, false, Some(&body))
    }

    pub(crate) async fn system_status_optional(
        &self,
        timeout: Duration,
    ) -> Result<Option<String>, LinkOutcome> {
        Ok(self
            .optional_status_json(timeout)
            .await?
            .as_ref()
            .and_then(version_from_status))
    }

    async fn optional_status_json(
        &self,
        timeout: Duration,
    ) -> Result<Option<serde_json::Value>, LinkOutcome> {
        let outcome = self
            .send_optional(
                "GET",
                SYSTEM_STATUS_PATH,
                &[("Cache-Control", "no-cache")],
                Vec::new(),
                timeout,
            )
            .await;
        self.decode_system_status(outcome)
    }

    fn decode_system_status(
        &self,
        outcome: LinkOutcome,
    ) -> Result<Option<serde_json::Value>, LinkOutcome> {
        match outcome {
            LinkOutcome::Success { status, body } if status == StatusCode::OK => {
                let Ok(json) = serde_json::from_slice::<serde_json::Value>(&body) else {
                    return Ok(None);
                };
                self.observe_source_status(&json);
                self.observe_tiles_status(&json);
                Ok(Some(json))
            }
            other => Err(other),
        }
    }
}

/// Whether an ingest refusal names a note file as invalid.
fn is_invalid_note_refusal(body: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("reason_code")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .as_deref()
        == Some(crate::obsidian::INVALID_REASON)
}

fn version_from_status(status: &serde_json::Value) -> Option<String> {
    sanitize_journal_version(status.get("version")?.get("current")?.as_str()?)
}

pub(crate) fn capabilities_from_status(status: &serde_json::Value) -> Vec<String> {
    status
        .get("capabilities")
        .and_then(serde_json::Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn sanitize_journal_version(raw: &str) -> Option<String> {
    if raw.is_empty() || raw.len() > 64 {
        return None;
    }
    let is_valid_char = |b: u8| {
        b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'+' || b == b'_' || b == b'~'
    };
    if raw.bytes().all(is_valid_char) {
        Some(raw.to_owned())
    } else {
        None
    }
}

pub(crate) struct PrivateLinkOwner {
    capability: PrivateLinkCapability,
    open_journal_target: Arc<OpenJournalTarget>,
    open_journal_access: Option<OpenJournalAccess>,
    session: Option<PrivateLinkSession>,
    facts: LinkFacts,
}

impl PrivateLinkOwner {
    fn record_departure(&self) {
        // A verified removal remains visible until a new enrollment starts.
        #[cfg(feature = "spl2")]
        if self.capability.inner.opener.keyed.is_some() && self.facts.is_terminally_revoked() {
            return;
        }
        self.facts.owner_lost();
    }

    pub(crate) fn capability(&self) -> PrivateLinkCapability {
        self.capability.clone()
    }

    pub(crate) fn fence_writer(&self) {
        self.capability.inner.writer.fence_shutdown();
    }

    pub(crate) fn open_journal_capability(&self) -> OpenJournalCapability {
        OpenJournalCapability {
            target: Arc::downgrade(&self.open_journal_target),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn install_open_journal_access(&mut self, access: OpenJournalAccess) {
        let capability = self.open_journal_capability();
        access.install(capability);
        self.open_journal_access = Some(access);
    }

    fn close_open_journal(&self) {
        let capability = self.open_journal_capability();
        capability.close();
        if let Some(access) = &self.open_journal_access {
            access.clear(&capability);
        }
    }

    async fn close_open_journal_async(&self) {
        let capability = self.open_journal_capability();
        let access = self.open_journal_access.clone();
        let _ = tokio::task::spawn_blocking(move || {
            capability.close();
            if let Some(access) = access {
                access.clear(&capability);
            }
        })
        .await;
    }

    pub(crate) async fn shutdown(mut self) -> Result<(), PrivateStateError> {
        self.close_open_journal_async().await;
        self.record_departure();
        self.session.take().unwrap().shutdown().await
    }

    #[cfg(test)]
    pub(crate) async fn shutdown_with_join_probe(
        mut self,
        joined: Arc<tokio::sync::Notify>,
        release: Arc<tokio::sync::Notify>,
    ) -> Result<(), PrivateStateError> {
        self.close_open_journal_async().await;
        self.record_departure();
        self.session
            .take()
            .unwrap()
            .shutdown_with_join_probe(joined, release)
            .await
    }

    #[cfg(test)]
    fn loopback_addr(&self) -> std::net::SocketAddr {
        format!(
            "{}:{}",
            self.capability.inner.origin.host_str().unwrap(),
            self.capability.inner.origin.port().unwrap()
        )
        .parse()
        .unwrap()
    }
}

impl Drop for PrivateLinkOwner {
    fn drop(&mut self) {
        self.capability.inner.writer.fence_shutdown();
        self.capability.inner.opener.fence_shutdown();
        self.close_open_journal();
        self.record_departure();
    }
}

#[cfg(test)]
pub(crate) async fn start_private_link_owner(
    config_root: &Path,
    credential: Credential,
    expected_name: &str,
) -> Result<PrivateLinkOwner, PrivateStateError> {
    let require_confirmed_on_disk =
        crate::journal_mark::pairing_confirmed_live_on_disk(config_root, &credential);
    let session = start_private_link_session(config_root, credential, expected_name).await?;
    finish_owner_start(session, require_confirmed_on_disk).await
}

async fn finish_owner_start(
    mut session: PrivateLinkSession,
    require_confirmed_on_disk: bool,
) -> Result<PrivateLinkOwner, PrivateStateError> {
    let capability = session.capability();
    let facts = capability.facts();
    let browser_authorizer = session
        .browser_authorizer
        .take()
        .ok_or(PrivateStateError::BootstrapFailed)?;
    let context = OpenJournalContext {
        config_root: session.config_root.clone(),
        credential: session.credential.clone(),
        storage: session.viewer_storage.clone(),
        facts: facts.clone(),
        require_confirmed_on_disk,
        capability: capability.clone(),
        runtime: tokio::runtime::Handle::current(),
        #[cfg(test)]
        poll_interval_ms: AtomicU64::new(crate::tiles::POLL_INTERVAL.as_millis() as u64),
    };
    Ok(PrivateLinkOwner {
        capability,
        open_journal_target: Arc::new(OpenJournalTarget {
            viewer: Mutex::default(),
            context: Some(context),
            watcher_gen: AtomicU64::new(0),
            watcher_next_gen: AtomicU64::new(1),
            watcher_wake_seq: AtomicU64::new(0),
            watcher_wake: tokio::sync::Notify::new(),
            #[cfg(test)]
            watcher_spawns: AtomicUsize::new(0),
            gate: Mutex::new(OpenJournalGate::Open(browser_authorizer)),
        }),
        open_journal_access: None,
        session: Some(session),
        facts,
    })
}

pub(crate) async fn start_private_link_owner_with_lock(
    state_lock: PrivateStateLock,
    credential: Credential,
    expected_name: &str,
    facts: LinkFacts,
) -> Result<PrivateLinkOwner, PrivateStateError> {
    let config_root = state_lock.root().to_path_buf();
    let session = start_private_link_session_inner(
        &config_root,
        credential,
        expected_name,
        SessionStartOptions {
            #[cfg(feature = "spl2")]
            keyed: None,
            state_lock: Some(state_lock),
            persistence_fault: Arc::new(NoWriteFault),
            #[cfg(test)]
            test_capture: SessionTestCapture::default(),
            shared_facts: Some(facts),
        },
    )
    .await?;
    finish_owner_start(session, true).await
}

#[cfg(test)]
pub(crate) async fn start_private_link_for_test(
    credential: Credential,
    expected_name: &str,
) -> (tempfile::TempDir, PrivateLinkOwner) {
    let temp = tempfile::tempdir().unwrap();
    let session = start_private_link_session(temp.path(), credential, expected_name)
        .await
        .unwrap();
    (temp, finish_owner_start(session, false).await.unwrap())
}

pub(crate) fn compute_pairing_id(client_cert_pem: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(client_cert_pem.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub(crate) fn current_identity_and_pairing_from_config(
    config_root: &Path,
) -> (Option<String>, Option<String>) {
    match read_disk_credential(config_root) {
        Ok(DiskCredential::Legacy(cred)) => (
            Some(journal_identity_key(&cred)),
            Some(compute_pairing_id(&cred.client_cert_pem)),
        ),
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedConfirmed(cred)) => (
            Some(journal_identity_key(&cred)),
            Some(compute_pairing_id(&cred.client_cert_pem)),
        ),
        _ => (None, None),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DurableClearPending {
    pub(crate) pairing_id: String,
    pub(crate) access_mutation_generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DurableReadyPending {
    pub(crate) pairing_id: String,
    pub(crate) access_mutation_generation: u64,
    pub(crate) credential: Credential,
}

pub(crate) struct OptionalAttempt {
    pub(crate) lease: Arc<OptionalAttemptLease>,
}

pub(crate) struct OptionalAttemptLease {
    revision: Arc<AtomicU64>,
    expected: u64,
    deadline: tokio::time::Instant,
}

impl OptionalAttempt {
    fn new(revision: Arc<AtomicU64>, deadline: tokio::time::Instant) -> Self {
        let expected = revision.fetch_add(1, Ordering::AcqRel) + 1;
        Self {
            lease: Arc::new(OptionalAttemptLease {
                revision,
                expected,
                deadline,
            }),
        }
    }
}
impl Drop for OptionalAttempt {
    fn drop(&mut self) {
        let _ = self.lease.revision.compare_exchange(
            self.lease.expected,
            self.lease.expected.wrapping_add(1),
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }
}
impl OptionalAttemptLease {
    pub(crate) fn is_current(&self) -> bool {
        tokio::time::Instant::now() < self.deadline
            && self.revision.load(Ordering::Acquire) == self.expected
    }

    pub(crate) fn time_left(&self) -> Option<Duration> {
        let now = tokio::time::Instant::now();
        self.deadline
            .checked_duration_since(now)
            .filter(|d| !d.is_zero())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TilesSticky {
    #[default]
    Unseen,
    SeenOn,
    ExplicitOff,
}

#[derive(Default)]
struct TilesObservationState {
    cached: Option<(std::time::Instant, crate::tiles::StatusReading)>,
    sticky: TilesSticky,
    numbered_views: Option<bool>,
}

pub(crate) struct OrderedCredentialWriter {
    sources: Mutex<(u64, crate::shared_sources::Advertisement)>,
    tiles: Mutex<TilesObservationState>,
    tiles_offered_tx: tokio::sync::watch::Sender<bool>,
    config_root: PathBuf,
    pairing_id: String,
    identity_key: String,
    instance_id: String,
    metadata_attempt: Arc<AtomicU64>,
    access_attempt: Arc<AtomicU64>,
    live_hook_epoch: AtomicU64,
    access_mutation_generation: AtomicU64,
    credential: Mutex<Credential>,
    failed: Mutex<bool>,
    fault: Arc<dyn DurableWriteFault>,
    transport_unavailable: Arc<AtomicBool>,
    facts: LinkFacts,
    durable_clear_pending: Mutex<Option<DurableClearPending>>,
    durable_ready_pending: Mutex<Option<DurableReadyPending>>,
    credentials_fenced: AtomicBool,
    shutdown_fenced: AtomicBool,
}

impl OrderedCredentialWriter {
    pub(crate) fn new(
        config_root: PathBuf,
        credential: Credential,
        fault: Arc<dyn DurableWriteFault>,
        transport_unavailable: Arc<AtomicBool>,
        facts: LinkFacts,
    ) -> Self {
        let pairing_id = compute_pairing_id(&credential.client_cert_pem);
        Self {
            sources: Mutex::default(),
            tiles: Mutex::default(),
            tiles_offered_tx: tokio::sync::watch::channel(false).0,
            config_root,
            pairing_id,
            identity_key: journal_identity_key(&credential),
            instance_id: credential.instance_id.clone(),
            metadata_attempt: Arc::new(AtomicU64::new(0)),
            access_attempt: Arc::new(AtomicU64::new(0)),
            live_hook_epoch: AtomicU64::new(1),
            access_mutation_generation: AtomicU64::new(1),
            credential: Mutex::new(credential),
            failed: Mutex::new(false),
            fault,
            transport_unavailable,
            facts,
            durable_clear_pending: Mutex::new(None),
            durable_ready_pending: Mutex::new(None),
            credentials_fenced: AtomicBool::new(false),
            shutdown_fenced: AtomicBool::new(false),
        }
    }

    pub(crate) fn pairing_id(&self) -> &str {
        &self.pairing_id
    }

    pub(crate) fn identity_key(&self) -> &str {
        &self.identity_key
    }

    #[cfg(test)]
    pub(crate) fn is_transport_unavailable(&self) -> bool {
        self.transport_unavailable.load(Ordering::Acquire)
    }

    pub(crate) fn instance_id(&self) -> &str {
        &self.instance_id
    }

    pub(crate) fn metadata_attempt(&self, deadline: tokio::time::Instant) -> OptionalAttempt {
        OptionalAttempt::new(Arc::clone(&self.metadata_attempt), deadline)
    }

    pub(crate) fn access_attempt(&self, deadline: tokio::time::Instant) -> OptionalAttempt {
        OptionalAttempt::new(Arc::clone(&self.access_attempt), deadline)
    }

    pub(crate) fn invalidate_optional_attempts(&self) {
        self.metadata_attempt.fetch_add(1, Ordering::AcqRel);
        self.access_attempt.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn access_mutation_generation(&self) -> u64 {
        self.access_mutation_generation.load(Ordering::Acquire)
    }

    pub(crate) fn current_credential(&self) -> Credential {
        self.credential
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    #[cfg(all(test, feature = "full-tests"))]
    pub(crate) fn hold_credential_for_test(&self) -> std::sync::MutexGuard<'_, Credential> {
        self.credential.lock().unwrap()
    }

    pub(crate) fn failed(&self) -> bool {
        *self.failed.lock().unwrap_or_else(|p| p.into_inner())
    }

    #[cfg(any(feature = "spl2", test))]
    pub(crate) fn fence_credentials(&self) {
        self.credentials_fenced.store(true, Ordering::Release);
        self.access_attempt.fetch_add(1, Ordering::AcqRel);
        self.live_hook_epoch.fetch_add(1, Ordering::AcqRel);
    }

    fn is_credentials_fenced(&self) -> bool {
        self.shutdown_fenced.load(Ordering::Acquire)
            || self.credentials_fenced.load(Ordering::Acquire)
    }

    pub(crate) fn fence_shutdown(&self) {
        self.shutdown_fenced.store(true, Ordering::Release);
        self.invalidate_optional_attempts();
        self.live_hook_epoch.fetch_add(1, Ordering::AcqRel);
    }

    /// Use on a blocking thread after fencing; replacement waits with a bounded
    /// async deadline, while ordinary shutdown stays nonblocking.
    pub(crate) fn wait_for_writes(&self) {
        drop(self.credential.lock().unwrap_or_else(|p| p.into_inner()));
    }

    pub(crate) fn create_token_hook(self: &Arc<Self>) -> TokenPersistHook {
        let epoch = self.live_hook_epoch.load(Ordering::Acquire);
        self.create_token_hook_with_epoch(epoch)
    }

    pub(crate) fn create_token_hook_with_epoch(self: &Arc<Self>, epoch: u64) -> TokenPersistHook {
        let writer = Arc::clone(self);
        let captured_pairing_id = self.pairing_id.clone();
        Arc::new(move |token, expires_at| {
            writer.commit_mandatory_refresh(&captured_pairing_id, epoch, token, expires_at);
        })
    }

    pub(crate) fn commit_mandatory_refresh(
        &self,
        hook_pairing_id: &str,
        hook_epoch: u64,
        token: &str,
        expires_at: i64,
    ) {
        if self.is_credentials_fenced() {
            return;
        }
        let mut current = self.credential.lock().unwrap_or_else(|p| p.into_inner());
        if self.is_credentials_fenced() {
            return;
        }
        if self.pairing_id != hook_pairing_id {
            // Stale hook from previous pairing -> no-op
            return;
        }
        if self.live_hook_epoch.load(Ordering::Acquire) != hook_epoch {
            // Stale hook after newer access/disable mutation -> no-op
            return;
        }
        let mut updated = current.clone();
        updated.device_token = Some(token.to_owned());
        updated.device_token_expires_at = Some(expires_at);
        let cred_path = self.config_root.join(CREDENTIALS_FILENAME);
        let bytes = serde_json::to_vec(&updated).ok();
        let durable = bytes.is_some_and(|bytes| {
            atomic_write_bytes_guarded(&cred_path, &bytes, self.fault.as_ref(), &|| {
                !self.is_credentials_fenced()
                    && self.pairing_id == hook_pairing_id
                    && self.live_hook_epoch.load(Ordering::Acquire) == hook_epoch
            })
            .is_ok()
        });
        if self.is_credentials_fenced()
            || self.live_hook_epoch.load(Ordering::Acquire) != hook_epoch
        {
            return;
        }
        if durable {
            *current = updated;
            self.access_mutation_generation
                .fetch_add(1, Ordering::AcqRel);
            let mut clear_pending = self
                .durable_clear_pending
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            *clear_pending = None;
            let mut ready_pending = self
                .durable_ready_pending
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            *ready_pending = None;
        } else {
            *self.failed.lock().unwrap_or_else(|p| p.into_inner()) = true;
            self.transport_unavailable.store(true, Ordering::Release);
            self.facts.publish(LinkFact::TokenPersistenceFailure);
            if current.endpoints.is_empty() {
                self.facts.publish(LinkFact::TransportUnavailable);
            }
        }
    }

    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn commit_optional_relay(
        self: &Arc<Self>,
        opener: &PrivateLinkOpener,
        caller_pairing_id: &str,
        caller_access_gen: u64,
        caller_opener_incarnation: u64,
        relay_origin: &str,
        device_token: &str,
        expires_at: i64,
    ) -> Result<(), ()> {
        self.commit_optional_relay_with_attempt(
            opener,
            caller_pairing_id,
            caller_access_gen,
            caller_opener_incarnation,
            relay_origin,
            device_token,
            expires_at,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn commit_optional_relay_with_attempt(
        self: &Arc<Self>,
        opener: &PrivateLinkOpener,
        caller_pairing_id: &str,
        caller_access_gen: u64,
        caller_opener_incarnation: u64,
        relay_origin: &str,
        device_token: &str,
        expires_at: i64,
        attempt: Option<&OptionalAttemptLease>,
    ) -> Result<(), ()> {
        if self.is_credentials_fenced() {
            return Err(());
        }
        let mut current = self.credential.lock().unwrap_or_else(|p| p.into_inner());
        if self.is_credentials_fenced() {
            return Err(());
        }
        if attempt.is_some_and(|attempt| {
            !attempt.is_current() || expires_at <= jiff::Timestamp::now().as_second()
        }) {
            return Err(());
        }
        if self.pairing_id != caller_pairing_id {
            return Err(());
        }
        if self.access_mutation_generation.load(Ordering::Acquire) != caller_access_gen {
            return Err(());
        }
        if opener.relay_incarnation.load(Ordering::Acquire) != caller_opener_incarnation {
            return Err(());
        }
        let mut updated = current.clone();
        updated.relay_origin = Some(relay_origin.to_owned());
        updated.device_token = Some(device_token.to_owned());
        updated.device_token_expires_at = Some(expires_at);

        let mut test_cred = updated.clone();
        test_cred.endpoints.clear();
        test_cred.local_endpoints = None;
        let new_hook =
            self.create_token_hook_with_epoch(self.live_hook_epoch.load(Ordering::Acquire) + 1);
        let new_client = match TransportClient::new_relay_only(test_cred, Some(new_hook)) {
            Ok(c) => c,
            Err(_) => return Err(()),
        };

        let bytes = serde_json::to_vec(&updated).map_err(|_| ())?;
        let cred_path = self.config_root.join(CREDENTIALS_FILENAME);
        let durable = atomic_write_bytes_guarded(&cred_path, &bytes, self.fault.as_ref(), &|| {
            !self.is_credentials_fenced()
                && attempt.is_none_or(|a| {
                    a.is_current() && expires_at > jiff::Timestamp::now().as_second()
                })
        })
        .is_ok();
        if durable
            && (self.is_credentials_fenced()
                || attempt.is_some_and(|a| {
                    !a.is_current() || expires_at <= jiff::Timestamp::now().as_second()
                }))
        {
            *self
                .durable_ready_pending
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = Some(DurableReadyPending {
                pairing_id: caller_pairing_id.to_owned(),
                access_mutation_generation: caller_access_gen,
                credential: updated,
            });
            return Err(());
        }
        if durable {
            *current = updated;
            self.access_mutation_generation
                .fetch_add(1, Ordering::AcqRel);
            self.live_hook_epoch.fetch_add(1, Ordering::AcqRel);
            opener.replace_relay_transport(new_client);
            *self
                .durable_clear_pending
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = None;
            *self
                .durable_ready_pending
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = None;
            Ok(())
        } else {
            // Check if disk has parseable bytes (DirSync-uncertain)
            let read_parseable = std::fs::read(&cred_path)
                .ok()
                .and_then(|raw| serde_json::from_slice::<Credential>(&raw).ok())
                .is_some_and(|disk| disk == updated);
            tracing::warn!(error = %PrivateStateError::TokenPersistenceFailed, optional = true);
            if read_parseable {
                // Post-rename failure: retain prior live tuple + LAN, new tuple inactive,
                // store durable_ready_pending for this exact revision.
                *self
                    .durable_ready_pending
                    .lock()
                    .unwrap_or_else(|p| p.into_inner()) = Some(DurableReadyPending {
                    pairing_id: caller_pairing_id.to_owned(),
                    access_mutation_generation: caller_access_gen,
                    credential: updated,
                });
            }
            Err(())
        }
    }

    #[cfg(test)]
    pub(crate) fn commit_optional_clear(
        &self,
        opener: &PrivateLinkOpener,
        caller_pairing_id: &str,
        caller_access_gen: u64,
        caller_opener_incarnation: u64,
    ) -> Result<(), ()> {
        self.commit_optional_clear_with_attempt(
            opener,
            caller_pairing_id,
            caller_access_gen,
            caller_opener_incarnation,
            None,
        )
    }

    pub(crate) fn commit_optional_clear_with_attempt(
        &self,
        opener: &PrivateLinkOpener,
        caller_pairing_id: &str,
        caller_access_gen: u64,
        caller_opener_incarnation: u64,
        attempt: Option<&OptionalAttemptLease>,
    ) -> Result<(), ()> {
        if self.is_credentials_fenced() {
            return Err(());
        }
        let mut current = self.credential.lock().unwrap_or_else(|p| p.into_inner());
        if self.is_credentials_fenced() {
            return Err(());
        }
        if attempt.is_some_and(|attempt| !attempt.is_current()) {
            return Err(());
        }
        if self.pairing_id != caller_pairing_id {
            return Err(());
        }
        if self.access_mutation_generation.load(Ordering::Acquire) != caller_access_gen {
            return Err(());
        }
        if opener.relay_incarnation.load(Ordering::Acquire) != caller_opener_incarnation {
            return Err(());
        }
        // Asymmetric: clear live relay immediately, bump epochs
        opener.clear_relay_transport();
        self.live_hook_epoch.fetch_add(1, Ordering::AcqRel);
        let new_gen = self
            .access_mutation_generation
            .fetch_add(1, Ordering::AcqRel)
            + 1;

        current.relay_origin = None;
        current.device_token = None;
        current.device_token_expires_at = None;
        *self
            .durable_ready_pending
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = None;

        let bytes = serde_json::to_vec(&*current).map_err(|_| ())?;
        let cred_path = self.config_root.join(CREDENTIALS_FILENAME);
        let durable = atomic_write_bytes_guarded(&cred_path, &bytes, self.fault.as_ref(), &|| {
            !self.is_credentials_fenced() && attempt.is_none_or(|a| a.is_current())
        })
        .is_ok();
        if durable {
            *self
                .durable_clear_pending
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = None;
            Ok(())
        } else {
            *self
                .durable_clear_pending
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = Some(DurableClearPending {
                pairing_id: caller_pairing_id.to_owned(),
                access_mutation_generation: new_gen,
            });
            tracing::warn!(error = %PrivateStateError::TokenPersistenceFailed, optional = true);
            Err(())
        }
    }

    pub(crate) fn commit_dial_endpoints_with_attempt(
        &self,
        attempt: &OptionalAttemptLease,
        caller_pairing_id: &str,
        listed: Vec<EndpointAddr>,
        path: crate::private_link_access::EndpointPath,
    ) -> crate::private_link_access::EndpointCommit {
        use crate::private_link_access::{EndpointCommit, merge_dial_endpoints};

        if self.is_credentials_fenced() {
            return EndpointCommit::Stale;
        }
        let mut current = self.credential.lock().unwrap_or_else(|p| p.into_inner());
        if self.is_credentials_fenced()
            || !attempt.is_current()
            || self.pairing_id != caller_pairing_id
        {
            return EndpointCommit::Stale;
        }
        if listed.is_empty() {
            return EndpointCommit::Unchanged;
        }
        let merged = merge_dial_endpoints(&current.endpoints, &listed, path);
        if merged == current.endpoints {
            return EndpointCommit::Unchanged;
        }

        let mut ready_guard = self
            .durable_ready_pending
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let clear_guard = self
            .durable_clear_pending
            .lock()
            .unwrap_or_else(|p| p.into_inner());

        let revision = self.access_mutation_generation();
        let now_ts = jiff::Timestamp::now().as_second();

        let clear_live = clear_guard.as_ref().is_some_and(|c| {
            c.pairing_id == self.pairing_id && c.access_mutation_generation == revision
        });

        let ready_live = ready_guard.as_ref().is_some_and(|r| {
            r.pairing_id == self.pairing_id
                && r.access_mutation_generation == revision
                && r.credential
                    .device_token_expires_at
                    .is_some_and(|exp| exp > now_ts)
        });

        let (cred_to_write, is_ready_branch) = if clear_live {
            let mut to_write = current.clone();
            to_write.endpoints = merged.clone();
            (to_write, false)
        } else if ready_live {
            let pending = ready_guard.as_ref().unwrap();
            let mut to_write = pending.credential.clone();
            to_write.endpoints = merged.clone();
            (to_write, true)
        } else {
            let mut to_write = current.clone();
            to_write.endpoints = merged.clone();
            (to_write, false)
        };

        drop(clear_guard);

        let bytes = match serde_json::to_vec(&cred_to_write) {
            Ok(b) => b,
            Err(_) => return EndpointCommit::Failed,
        };
        let cred_path = self.config_root.join(CREDENTIALS_FILENAME);
        let durable = atomic_write_bytes_guarded(&cred_path, &bytes, self.fault.as_ref(), &|| {
            !self.is_credentials_fenced() && attempt.is_current()
        })
        .is_ok();

        if durable {
            if is_ready_branch {
                // Disk gets the snapshot's relay tuple so a later retry cannot put the previous
                // endpoints back, and the generation is not bumped because that would make retry
                // ignore the snapshot.
                if let Some(r) = ready_guard.as_mut() {
                    r.credential.endpoints = merged.clone();
                }
            }
            current.endpoints = merged;
            EndpointCommit::Committed
        } else {
            EndpointCommit::Failed
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn publish_metadata(
        &self,
        attempt: &OptionalAttemptLease,
        association_epoch: u64,
        state_dir: &Path,
        version: &str,
        name: Option<&str>,
        preserve_name: bool,
    ) -> Result<(), ()> {
        let _owner = self.credential.lock().unwrap_or_else(|p| p.into_inner());
        if self.shutdown_fenced.load(Ordering::Acquire)
            || !attempt.is_current()
            || !self.facts.metadata_owner_is_current(association_epoch)
        {
            return Err(());
        }
        let saved_name = if preserve_name {
            crate::sync_health::load_paired_journal_version(state_dir)
                .filter(|saved| saved.identity_key == self.identity_key)
                .and_then(|saved| saved.name)
        } else {
            name.map(str::to_owned)
        };
        let dial_generation = self.facts.snapshot().dial_generation;
        crate::sync_health::save_paired_journal_version_guarded(
            state_dir,
            &self.identity_key,
            version,
            saved_name.as_deref(),
            self.fault.as_ref(),
            &|| {
                !self.shutdown_fenced.load(Ordering::Acquire)
                    && attempt.is_current()
                    && self.facts.metadata_owner_is_current(association_epoch)
            },
        )
        .map_err(|_| ())?;
        drop(_owner);
        self.facts
            .note_metadata_saved(association_epoch, dial_generation);
        Ok(())
    }

    pub(crate) fn publish_about(
        &self,
        attempt: &OptionalAttemptLease,
        association_epoch: u64,
        state_dir: &Path,
        about: &crate::about::About,
    ) -> Result<(), ()> {
        let _owner = self.credential.lock().unwrap_or_else(|p| p.into_inner());
        let current = || {
            !self.shutdown_fenced.load(Ordering::Acquire)
                && attempt.is_current()
                && self.facts.metadata_owner_is_current(association_epoch)
        };
        if !current() {
            return Err(());
        }
        crate::sync_health::save_paired_journal_about_guarded(
            state_dir,
            &self.identity_key,
            about,
            self.fault.as_ref(),
            &current,
        )
        .map_err(|_| ())
    }

    #[cfg(test)]
    pub(crate) fn retry_durable_reconciliation_if_pending(
        self: &Arc<Self>,
        opener: &PrivateLinkOpener,
    ) -> Result<bool, ()> {
        self.retry_durable_reconciliation_with_attempt(opener, None)
    }

    fn retry_durable_reconciliation_with_attempt(
        self: &Arc<Self>,
        opener: &PrivateLinkOpener,
        attempt: Option<&OptionalAttemptLease>,
    ) -> Result<bool, ()> {
        let mut current = self.credential.lock().unwrap_or_else(|p| p.into_inner());
        if self.is_credentials_fenced() || attempt.is_some_and(|a| !a.is_current()) {
            return Ok(false);
        }
        let revision = self.access_mutation_generation();
        let clear = self
            .durable_clear_pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        if let Some(pending) = clear
            && pending.pairing_id == self.pairing_id
            && pending.access_mutation_generation == revision
        {
            let bytes = serde_json::to_vec(&*current).map_err(|_| ())?;
            atomic_write_bytes_guarded(
                &self.config_root.join(CREDENTIALS_FILENAME),
                &bytes,
                self.fault.as_ref(),
                &|| !self.is_credentials_fenced() && attempt.is_none_or(|a| a.is_current()),
            )
            .map_err(|_| {
                tracing::warn!(error = %PrivateStateError::TokenPersistenceFailed, optional = true);
            })?;
            *self
                .durable_clear_pending
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = None;
            return Ok(true);
        }
        let ready = self
            .durable_ready_pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        if let Some(pending) = ready
            && pending.pairing_id == self.pairing_id
            && pending.access_mutation_generation == revision
        {
            if attempt.is_some()
                && pending
                    .credential
                    .device_token_expires_at
                    .is_none_or(|exp| exp <= jiff::Timestamp::now().as_second())
            {
                return Err(());
            }
            let mut relay_credential = pending.credential.clone();
            relay_credential.endpoints.clear();
            relay_credential.local_endpoints = None;
            let hook =
                self.create_token_hook_with_epoch(self.live_hook_epoch.load(Ordering::Acquire) + 1);
            let client =
                TransportClient::new_relay_only(relay_credential, Some(hook)).map_err(|_| ())?;
            let bytes = serde_json::to_vec(&pending.credential).map_err(|_| ())?;
            atomic_write_bytes_guarded(
                &self.config_root.join(CREDENTIALS_FILENAME),
                &bytes,
                self.fault.as_ref(),
                &|| {
                    !self.is_credentials_fenced()
                        && attempt.is_none_or(|a| {
                            a.is_current()
                                && pending
                                    .credential
                                    .device_token_expires_at
                                    .is_some_and(|exp| exp > jiff::Timestamp::now().as_second())
                        })
                },
            )
            .map_err(|_| {
                tracing::warn!(error = %PrivateStateError::TokenPersistenceFailed, optional = true);
            })?;
            if self.is_credentials_fenced()
                || attempt.is_some_and(|a| {
                    !a.is_current()
                        || pending
                            .credential
                            .device_token_expires_at
                            .is_none_or(|exp| exp <= jiff::Timestamp::now().as_second())
                })
            {
                return Err(());
            }
            *current = pending.credential;
            self.access_mutation_generation
                .fetch_add(1, Ordering::AcqRel);
            self.live_hook_epoch.fetch_add(1, Ordering::AcqRel);
            opener.replace_relay_transport(client);
            *self
                .durable_ready_pending
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = None;
            return Ok(true);
        }
        Ok(false)
    }
}

pub(crate) struct TokenPersistence {
    pub(crate) writer: Arc<OrderedCredentialWriter>,
}

impl TokenPersistence {
    fn new(
        config_root: PathBuf,
        credential: Credential,
        fault: Arc<dyn DurableWriteFault>,
        transport_unavailable: Arc<AtomicBool>,
        facts: LinkFacts,
    ) -> (Arc<Self>, TokenPersistHook) {
        let writer = Arc::new(OrderedCredentialWriter::new(
            config_root,
            credential,
            fault,
            transport_unavailable,
            facts,
        ));
        let hook = writer.create_token_hook();
        let state = Arc::new(Self { writer });
        (state, hook)
    }

    fn failed(&self) -> bool {
        self.writer.failed()
    }

    #[cfg(test)]
    fn persist(&self, token: &str, expires_at: i64) {
        let pairing_id = self.writer.pairing_id().to_string();
        let access_gen = self.writer.access_mutation_generation();
        self.writer
            .commit_mandatory_refresh(&pairing_id, access_gen, token, expires_at);
    }
}

impl PrivateLinkSession {
    pub(crate) fn capability(&self) -> PrivateLinkCapability {
        PrivateLinkCapability {
            inner: Arc::new(PrivateLinkCapabilityInner {
                client: self.client.clone(),
                origin: self.origin.clone(),
                opener: self.opener.clone(),
                writer: self.token_persistence.writer.clone(),
                optional_connections: self.optional_handle.authenticated_connections(),
                state_lock: Arc::downgrade(&self._state_lock),
                bridge_status: [
                    self.handle.status_reader(),
                    self.optional_handle.status_reader(),
                ],
                transfer_activity: std::sync::RwLock::new(None),
            }),
        }
    }

    #[cfg(test)]
    pub(crate) fn request(
        &self,
        method: Method,
        relative_path: &str,
    ) -> Result<RequestBuilder, PrivateStateError> {
        let url = confine_path(&self.origin, relative_path)?;
        Ok(self.client.request(method, url).timeout(INGEST_TIMEOUT))
    }

    pub(crate) async fn shutdown(self) -> Result<(), PrivateStateError> {
        self.shutdown_inner(None).await
    }

    async fn shutdown_inner(
        self,
        #[cfg(test)] join_probe: Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>)>,
        #[cfg(not(test))] _join_probe: Option<()>,
    ) -> Result<(), PrivateStateError> {
        self.token_persistence.writer.fence_shutdown();
        self.opener.fence_shutdown();
        let (status, optional_status) = tokio::join!(
            self.handle.shutdown_and_wait(),
            self.optional_handle.shutdown_and_wait()
        );
        #[cfg(test)]
        if let Some((joined, release)) = join_probe {
            joined.notify_one();
            release.notified().await;
        }
        if status.listener_active
            || status.active_requests != 0
            || optional_status.listener_active
            || optional_status.active_requests != 0
        {
            return Err(PrivateStateError::ShutdownFailed);
        }
        if self.token_persistence.failed() {
            return Err(PrivateStateError::TokenPersistenceFailed);
        }
        Ok(())
    }

    #[cfg(test)]
    async fn shutdown_with_join_probe(
        self,
        joined: Arc<tokio::sync::Notify>,
        release: Arc<tokio::sync::Notify>,
    ) -> Result<(), PrivateStateError> {
        self.shutdown_inner(Some((joined, release))).await
    }
}

#[cfg(test)]
pub(crate) async fn start_private_link_session(
    config_root: &Path,
    credential: Credential,
    expected_name: &str,
) -> Result<PrivateLinkSession, PrivateStateError> {
    start_private_link_session_inner(
        config_root,
        credential,
        expected_name,
        SessionStartOptions::default(),
    )
    .await
}

#[cfg(test)]
pub(crate) async fn start_private_link_session_with_facts(
    config_root: &Path,
    credential: Credential,
    expected_name: &str,
    facts: LinkFacts,
) -> Result<PrivateLinkSession, PrivateStateError> {
    start_private_link_session_inner(
        config_root,
        credential,
        expected_name,
        SessionStartOptions {
            shared_facts: Some(facts),
            ..Default::default()
        },
    )
    .await
}

#[cfg(test)]
#[derive(Default)]
struct SessionTestCapture {
    capability: Option<Arc<Mutex<Option<String>>>>,
}

struct SessionStartOptions {
    #[cfg(feature = "spl2")]
    keyed: Option<Arc<persistent::Owner>>,
    state_lock: Option<PrivateStateLock>,
    persistence_fault: Arc<dyn DurableWriteFault>,
    #[cfg(test)]
    test_capture: SessionTestCapture,
    shared_facts: Option<LinkFacts>,
}

impl Default for SessionStartOptions {
    fn default() -> Self {
        Self {
            #[cfg(feature = "spl2")]
            keyed: None,
            state_lock: None,
            persistence_fault: Arc::new(NoWriteFault),
            #[cfg(test)]
            test_capture: SessionTestCapture::default(),
            shared_facts: None,
        }
    }
}

pub(crate) fn lan_dial_credential(credential: &Credential) -> Option<Credential> {
    if credential.endpoints.is_empty() {
        None
    } else {
        let mut lan_credential = credential.clone();
        lan_credential.relay_origin = None;
        lan_credential.device_token = None;
        lan_credential.device_token_expires_at = None;
        Some(lan_credential)
    }
}

/// Start the bridge that serves the journal to a browser on this computer. A tab left
/// open from before the app restarted has an old key and is refused. The header tells
/// the journal's page that the app refused it. Without it the page takes the owner as
/// signed out, and drops what they haven't saved.
async fn start_browser_bridge(
    config: JournalBridgeConfig,
) -> Result<JournalBridgeHandle, BridgeStartError> {
    let extensions = BridgeExtensions {
        refusal_header_name: Some("X-SPL-Loopback-Refused".into()),
        ..BridgeExtensions::default()
    };
    spl_transport::journal_bridge::start_with_extensions(config, extensions).await
}

async fn start_private_link_session_inner(
    config_root: &Path,
    credential: Credential,
    expected_name: &str,
    options: SessionStartOptions,
) -> Result<PrivateLinkSession, PrivateStateError> {
    let state_lock = match options.state_lock {
        Some(state_lock) => state_lock,
        None => PrivateStateLock::acquire(config_root)?,
    };
    let config_root = state_lock.root().to_path_buf();
    let facts = options.shared_facts.unwrap_or_default();
    facts.set_paired_jid(crate::journal_mark::pinned_ca_jid(&credential));
    let paths = private_config_paths(&config_root);
    let sanitized = match sanitize_link_authority(&paths) {
        Ok(config) => config,
        Err(error) => {
            facts.publish(LinkFact::ConfigSanitationFailed);
            facts.publish(LinkFact::TransportUnavailable);
            return Err(config_persist_error(error));
        }
    };
    if sanitized.stream.is_empty() {
        save_linked_stream(&paths, expected_name).map_err(config_persist_error)?;
    }
    let transport_unavailable = Arc::new(AtomicBool::new(false));
    let endpoint_hosts: Vec<String> = credential
        .endpoints
        .iter()
        .map(|endpoint| endpoint.host.clone())
        .collect();
    let (token_persistence, hook) = TokenPersistence::new(
        config_root.clone(),
        credential.clone(),
        options.persistence_fault,
        transport_unavailable.clone(),
        facts.clone(),
    );
    let legacy = || -> Result<_, PrivateStateError> {
        let lan_transport = match lan_dial_credential(&credential) {
            Some(lan_cred) => Some(
                TransportClient::new(lan_cred, None)
                    .map_err(|_| PrivateStateError::BridgeUnavailable)?,
            ),
            None => None,
        };
        let relay_transport = if lan_transport.is_none() {
            Some(
                TransportClient::new_relay_only(credential.clone(), Some(hook))
                    .map_err(|_| PrivateStateError::BridgeUnavailable)?,
            )
        } else if credential
            .relay_origin
            .as_deref()
            .is_some_and(|origin| !origin.is_empty())
            && credential
                .device_token
                .as_deref()
                .is_some_and(|token| !token.is_empty())
        {
            let mut relay_credential = credential.clone();
            relay_credential.endpoints.clear();
            relay_credential.local_endpoints = None;
            TransportClient::new_relay_only(relay_credential, Some(hook)).ok()
        } else {
            None
        };
        Ok((lan_transport, relay_transport))
    };
    #[cfg(not(feature = "spl2"))]
    let (lan_transport, relay_transport) = legacy()?;
    #[cfg(feature = "spl2")]
    let (lan_transport, relay_transport) = if options.keyed.is_some() {
        token_persistence.writer.fence_credentials();
        (None, None)
    } else {
        legacy()?
    };
    let opener = PrivateLinkOpener::new(
        lan_transport,
        relay_transport,
        transport_unavailable,
        facts.clone(),
    );
    #[cfg(feature = "spl2")]
    let opener = PrivateLinkOpener {
        keyed: options.keyed,
        ..opener
    };
    let opener = Arc::new(opener);
    let bridge_names = BridgeNames {
        capability_cookie_name: "solstone_linux_cap".to_owned(),
        upstream_cookie_prefix: "solstone_linux_".to_owned(),
        observer_header_name: OBSERVER_HEADER_NAME.to_owned(),
        protocol_version_header_name: PROTOCOL_VERSION_HEADER_NAME.to_owned(),
    };
    let policy = BridgePolicy {
        port: 0,
        capability_gate: CapabilityGate::Enabled,
        bootstrap_mode: BootstrapMode::OneTimeToken,
        stream_response: Arc::new(streams_journal_response),
        local_response: Arc::new(|_, _| None),
        attribution_headers: Arc::new(|head| {
            journal_language_headers(head, solstone_i18n::locale())
        }),
        max_request_body_bytes: MAX_REQUEST_BODY_BYTES as usize,
    };
    let pairing_id = compute_pairing_id(&credential.client_cert_pem);
    let identity_key = journal_identity_key(&credential);
    let (preferred_port, viewer_storage) = match crate::journal_origin::prepare_for_pairing(
        &config_root,
        &pairing_id,
        &identity_key,
    ) {
        Ok(prepared) => (
            prepared.preferred_port,
            Some(crate::journal_viewer::ViewerStorage {
                data_dir: prepared.data_dir,
                cache_dir: prepared.cache_dir,
            }),
        ),
        Err(error) => {
            tracing::warn!(
                %error,
                "Journal viewer persistent origin unavailable; using ephemeral session"
            );
            (None, None)
        }
    };
    // Bind the primary bridge first on this pairing's remembered loopback port so
    // the ephemeral optional bridge can never steal it. Fall back to port 0 on any
    // bind failure and persist the newly bound port below.
    let mut primary_policy = policy.clone();
    primary_policy.port = preferred_port.unwrap_or(0);
    let handle = match start_browser_bridge(JournalBridgeConfig {
        opener: opener.clone(),
        bridge_names: bridge_names.clone(),
        endpoint_hosts: endpoint_hosts.clone(),
        policy: primary_policy,
    })
    .await
    {
        Ok(handle) => handle,
        Err(BridgeStartError::Bind(_)) if preferred_port.is_some() => {
            start_browser_bridge(JournalBridgeConfig {
                opener: opener.clone(),
                bridge_names: bridge_names.clone(),
                endpoint_hosts: endpoint_hosts.clone(),
                policy: policy.clone(),
            })
            .await
            .map_err(|_| PrivateStateError::BridgeUnavailable)?
        }
        Err(_) => return Err(PrivateStateError::BridgeUnavailable),
    };
    // This in-process authenticated bridge gives optional requests their own
    // carrier and dial source (`OptionalPrivateLinkOpener`) without binding a
    // second loopback TCP socket. Both bridges share the same authority,
    // ordered writer and admission gate, and shut down together.
    let optional_handle =
        spl_transport::journal_bridge::start_authenticated(AuthenticatedBridgeConfig {
            opener: Arc::new(OptionalPrivateLinkOpener(Arc::clone(&opener))),
            bridge_names,
            stream_response: policy.stream_response,
            local_response: policy.local_response,
            attribution_headers: policy.attribution_headers,
            max_request_body_bytes: policy.max_request_body_bytes,
        });
    let built = (|| -> Result<_, PrivateStateError> {
        let browser_authorizer = handle
            .browser_authorizer()
            .ok_or(PrivateStateError::BootstrapFailed)?;
        #[cfg(test)]
        if let Some(capture) = options.test_capture.capability {
            let cookie = handle
                .capability_cookie()
                .ok_or(PrivateStateError::BootstrapFailed)?;
            let capability = cookie
                .split_once('=')
                .and_then(|(_, value)| value.split(';').next())
                .ok_or(PrivateStateError::BootstrapFailed)?
                .to_owned();
            *capture.lock().unwrap_or_else(|p| p.into_inner()) = Some(capability);
        }
        let origin = Url::parse(&format!("http://127.0.0.1:{}", handle.port()))
            .map_err(|_| PrivateStateError::BridgeUnavailable)?;
        let cookies = Arc::new(reqwest::cookie::Jar::default());
        cookies.add_cookie_str(
            &handle
                .capability_cookie()
                .ok_or(PrivateStateError::BootstrapFailed)?,
            &origin,
        );
        let client = reqwest::Client::builder()
            .cookie_provider(cookies)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(LOOPBACK_CONNECT_TIMEOUT)
            .build()
            .map_err(|_| PrivateStateError::BridgeUnavailable)?;
        Ok((browser_authorizer, origin, client))
    })();
    let (browser_authorizer, origin, client) = match built {
        Ok(parts) => parts,
        Err(error) => {
            let _ = tokio::join!(
                handle.shutdown_and_wait(),
                optional_handle.shutdown_and_wait()
            );
            return Err(error);
        }
    };
    if viewer_storage.is_some()
        && let Err(error) = crate::journal_origin::record_port(
            &config_root,
            &pairing_id,
            &identity_key,
            handle.port(),
        )
    {
        tracing::warn!(%error, "Failed to record journal viewer loopback port");
    }
    facts.publish(LinkFact::ListenerReady);
    Ok(PrivateLinkSession {
        client,
        origin,
        opener,
        handle,
        optional_handle,
        token_persistence,
        browser_authorizer: Some(browser_authorizer),
        config_root,
        credential,
        viewer_storage,
        _state_lock: Arc::new(state_lock),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    #[test]
    fn the_browser_is_started_with_the_focus_token_of_the_window_that_asked() {
        let given = |token| {
            let url = "http://127.0.0.1:4100/_bridge/bootstrap?t=1";
            let command =
                super::journal_browser_command(super::Path::new("/app/solstone"), url, token);
            // The token stays out of the arguments, which other programs can read.
            assert!(command.get_args().all(|arg| arg != "token-1"));
            command
                .get_envs()
                .map(|(name, value)| (name.to_owned(), value.unwrap().to_owned()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            given(Some("token-1")),
            [
                ("DESKTOP_STARTUP_ID".into(), "token-1".into()),
                ("XDG_ACTIVATION_TOKEN".into(), "token-1".into()),
            ]
        );
        assert!(given(None).is_empty());
    }

    #[test]
    fn export_headers_reject_ambiguous_or_non_text_values() {
        use reqwest::header::{CONTENT_RANGE, ETAG, HeaderMap, HeaderValue};
        for name in [ETAG, CONTENT_RANGE] {
            let mut headers = HeaderMap::new();
            assert_eq!(super::export_header(&headers, name.clone()).unwrap(), None);
            headers.insert(name.clone(), HeaderValue::from_static("\"a\""));
            assert!(
                super::export_header(&headers, name.clone())
                    .unwrap()
                    .is_some()
            );
            headers.append(name.clone(), HeaderValue::from_static("\"b\""));
            assert!(super::export_header(&headers, name.clone()).is_err());
            headers.insert(name.clone(), HeaderValue::from_bytes(&[0xff]).unwrap());
            assert!(super::export_header(&headers, name).is_err());
        }
    }

    use super::*;
    use crate::private_file::DurableWriteStage;
    use crate::private_link_test_peer::PrivateLinkPeer;
    use crate::sync_health::{ProcessEpoch, SyncFacts, load_facts_with_liveness, save_facts};
    use serde::Serialize;
    use spl_transport::credential::EndpointAddr;
    use std::{
        io::Cursor,
        net::TcpListener,
        os::unix::fs::{MetadataExt, PermissionsExt, symlink},
        process::Command,
        sync::{
            Arc, Mutex,
            atomic::{AtomicUsize, Ordering},
        },
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };

    async fn raw_local_request(port: u16, request: String) -> Vec<u8> {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).await.unwrap();
        response
    }

    pub(crate) fn base64url_no_pad(input: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut output = String::new();
        let mut index = 0;
        while index + 3 <= input.len() {
            let chunk = ((input[index] as u32) << 16)
                | ((input[index + 1] as u32) << 8)
                | input[index + 2] as u32;
            output.push(TABLE[((chunk >> 18) & 0x3f) as usize] as char);
            output.push(TABLE[((chunk >> 12) & 0x3f) as usize] as char);
            output.push(TABLE[((chunk >> 6) & 0x3f) as usize] as char);
            output.push(TABLE[(chunk & 0x3f) as usize] as char);
            index += 3;
        }
        match input.len() - index {
            1 => {
                let chunk = (input[index] as u32) << 16;
                output.push(TABLE[((chunk >> 18) & 0x3f) as usize] as char);
                output.push(TABLE[((chunk >> 12) & 0x3f) as usize] as char);
            }
            2 => {
                let chunk = ((input[index] as u32) << 16) | ((input[index + 1] as u32) << 8);
                output.push(TABLE[((chunk >> 18) & 0x3f) as usize] as char);
                output.push(TABLE[((chunk >> 12) & 0x3f) as usize] as char);
                output.push(TABLE[((chunk >> 6) & 0x3f) as usize] as char);
            }
            _ => {}
        }
        output
    }

    pub(crate) fn test_jwt_for_instance(instance_id: &str, exp: i64) -> String {
        let iat = exp - 3600;
        let claims = format!(
            r#"{{"iss":"https://relay.example.com","sub":"instance:{instance_id}","aud":"spl-relay","scope":"session.dial","ver":2,"instance_id":"{instance_id}","iat":{iat},"exp":{exp},"jti":"test-jti"}}"#
        );
        format!(
            "{}.{}.sig",
            base64url_no_pad(b"{\"alg\":\"none\"}"),
            base64url_no_pad(claims.as_bytes())
        )
    }

    pub(crate) fn test_jwt(exp: i64) -> String {
        test_jwt_for_instance("inst-42", exp)
    }

    const RELAY_PAIR_LINK: &str = "0R0J6HB7H6NWVVR1VTPVXVYAZTXBW0938NKRKAYDXW00";

    pub(crate) fn relay_pair_link_for(origin: &str) -> String {
        assert!(u8::try_from(origin.len()).is_ok());
        let mut blob = vec![0x06];
        blob.extend_from_slice(&[0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]);
        blob.push(0x01);
        blob.extend_from_slice(&[0xde; 16]);
        blob.push(origin.len() as u8);
        blob.extend_from_slice(origin.as_bytes());
        spl_core::crockford::encode(&blob)
    }

    // Exercise the existing plaintext loopback transport fixture only after
    // setup has persisted a valid HTTPS relay, as for an older saved pairing.
    fn use_loopback_fixture(root: &Path, origin: String) {
        let mut stored = load_credential(root).unwrap().unwrap();
        assert!(
            stored
                .relay_origin
                .as_deref()
                .unwrap()
                .starts_with("https://")
        );
        stored.relay_origin = Some(origin);
        persist_credential(root, &stored).unwrap();
    }

    async fn read_http_head(stream: &mut tokio::net::TcpStream) -> Vec<u8> {
        let mut request = Vec::new();
        let mut buffer = [0_u8; 1024];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            let count = stream.read(&mut buffer).await.unwrap();
            if count == 0 {
                break;
            }
            request.extend_from_slice(&buffer[..count]);
        }
        request
    }

    fn credential() -> Credential {
        static CACHED: std::sync::OnceLock<Credential> = std::sync::OnceLock::new();
        CACHED
            .get_or_init(|| {
                use rcgen::{
                    BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair,
                    KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
                };
                let ca_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
                let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
                ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
                ca_params.key_usages = vec![
                    KeyUsagePurpose::DigitalSignature,
                    KeyUsagePurpose::KeyCertSign,
                ];
                let ca = ca_params.self_signed(&ca_key).unwrap();
                let client_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
                let mut client_params =
                    CertificateParams::new(vec!["observer.test".into()]).unwrap();
                client_params
                    .extended_key_usages
                    .push(ExtendedKeyUsagePurpose::ClientAuth);
                let client = client_params.signed_by(&client_key, &ca, &ca_key).unwrap();
                let ca_der = ca.der();
                Credential {
                    client_key_pem: client_key.serialize_pem(),
                    client_cert_pem: client.pem(),
                    ca_chain_pem: vec![ca.pem()],
                    ca_fp_prefix: spl_core::ca::sha256(ca_der.as_ref())[..16].to_vec(),
                    instance_id: spl_core::relay_window::jid_from_spki(
                        &spl_core::ca::extract_spki_der(ca_der.as_ref()).unwrap(),
                    )
                    .unwrap(),
                    home_label: "home".into(),
                    endpoints: vec![EndpointAddr {
                        host: "127.0.0.1".into(),
                        port: 7657,
                    }],
                    home_attestation: Some("attestation".into()),
                    local_endpoints: Some(serde_json::json!([{"ip":"127.0.0.1","port":7657}])),
                    relay_origin: Some("https://relay.invalid".into()),
                    device_token: Some(test_jwt_for_instance(
                        "01234567-89ab-cdef-0123-456789abcdef",
                        123,
                    )),
                    device_token_expires_at: Some(123),
                }
            })
            .clone()
    }

    fn mark_for_cred(cred: &Credential) -> String {
        let mark = spl_core::mark::mark_from_jid(&cred.instance_id).unwrap();
        let spec = mark.to_render_spec();
        format!("{} {}", spec.words[0], spec.words[1])
    }

    struct FakePairer {
        calls: Arc<AtomicUsize>,
        result: Option<Credential>,
    }

    struct SanitizedConfigPairer {
        calls: Arc<AtomicUsize>,
        result: Credential,
    }

    impl Pairer for SanitizedConfigPairer {
        fn pair<'a>(
            &'a self,
            _link: &'a str,
            _device_label: &'a str,
            _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
        ) -> Pin<Box<dyn Future<Output = Result<Credential, PrivateStateError>> + Send + 'a>>
        {
            Box::pin(async move {
                self.calls.fetch_add(1, Ordering::SeqCst);
                Ok(self.result.clone())
            })
        }
    }

    struct FailStage(DurableWriteStage);

    impl DurableWriteFault for FailStage {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            if stage == self.0 {
                Err(io::Error::other("injected"))
            } else {
                Ok(())
            }
        }
    }

    async fn start_keyless_peer_session(
        peer: &PrivateLinkPeer,
    ) -> (tempfile::TempDir, PrivateLinkSession) {
        let temp = tempfile::tempdir().unwrap();
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        (temp, session)
    }

    struct RecordingFault {
        stages: Arc<Mutex<Vec<DurableWriteStage>>>,
        fail: Option<DurableWriteStage>,
    }

    impl DurableWriteFault for RecordingFault {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            self.stages.lock().unwrap().push(stage);
            if self.fail == Some(stage) {
                Err(io::Error::other("injected"))
            } else {
                Ok(())
            }
        }
    }

    struct BlockingDirSyncFault {
        stage: DurableWriteStage,
        stages: Arc<Mutex<Vec<DurableWriteStage>>>,
        entered: std::sync::mpsc::Sender<()>,
        release: Mutex<std::sync::mpsc::Receiver<()>>,
    }

    impl DurableWriteFault for BlockingDirSyncFault {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            self.stages.lock().unwrap().push(stage);
            if stage == self.stage {
                self.entered
                    .send(())
                    .map_err(|_| io::Error::other("test observer dropped"))?;
                self.release
                    .lock()
                    .unwrap()
                    .recv()
                    .map_err(|_| io::Error::other("test release dropped"))?;
            }
            Ok(())
        }
    }

    async fn blocking_admission_observation() -> (Vec<DurableWriteStage>, Vec<&'static str>) {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let transport_unavailable = Arc::new(AtomicBool::new(false));
        let facts = LinkFacts::default();
        let opener = Arc::new(PrivateLinkOpener::new(
            Some(TransportClient::new(peer.credential(), None).unwrap()),
            None,
            transport_unavailable.clone(),
            facts.clone(),
        ));
        let stages = Arc::new(Mutex::new(Vec::new()));
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let (_persistence, hook) = TokenPersistence::new(
            temp.path().to_path_buf(),
            peer.credential(),
            Arc::new(BlockingDirSyncFault {
                stage: DurableWriteStage::DirSync,
                stages: stages.clone(),
                entered: entered_tx,
                release: Mutex::new(release_rx),
            }),
            transport_unavailable,
            facts,
        );
        let (completed_tx, completed_rx) = std::sync::mpsc::channel();

        let relay_opener = opener.clone();
        let relay_completed = completed_tx.clone();
        let relay = tokio::spawn(async move {
            let result = relay_opener
                .admit_dial(async move {
                    hook("refreshed-token", 456);
                    Ok("relay")
                })
                .await;
            relay_completed.send(result.unwrap()).unwrap();
        });
        tokio::task::spawn_blocking(move || entered_rx.recv().unwrap())
            .await
            .unwrap();

        let direct_opener = opener.clone();
        let direct_completed = completed_tx.clone();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let direct = tokio::spawn(async move {
            started_tx.send(()).unwrap();
            let result = direct_opener.admit_dial(async { Ok("direct") }).await;
            direct_completed.send(result.unwrap()).unwrap();
        });
        tokio::task::spawn_blocking(move || started_rx.recv().unwrap())
            .await
            .unwrap();
        assert!(matches!(
            completed_rx.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        ));

        release_tx.send(()).unwrap();
        relay.await.unwrap();
        direct.await.unwrap();
        let completion_order = vec![completed_rx.recv().unwrap(), completed_rx.recv().unwrap()];
        peer.shutdown().await;
        let recorded = stages.lock().unwrap().clone();
        (recorded, completion_order)
    }

    #[tokio::test]
    async fn real_transport_dial_waits_for_admission_guard() {
        let peer = PrivateLinkPeer::start().await;
        let opener = Arc::new(PrivateLinkOpener::new(
            Some(TransportClient::new(peer.credential(), None).unwrap()),
            None,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let guard = opener.admission.lock().await;
        let dial = tokio::spawn({
            let opener = opener.clone();
            async move { opener.dial_carrier().await }
        });
        tokio::task::yield_now().await;
        assert!(!dial.is_finished());
        drop(guard);
        assert!(dial.await.unwrap().is_ok());
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn no_relay_origin_credential_keeps_lan_path() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, b"{}".to_vec());
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        assert!(owner.capability().system_status().await.is_ok());
        assert_eq!(peer.accepted_carriers(), 1);
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn relay_origin_without_device_token_uses_lan_only() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, b"{}".to_vec());
        let relay = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let mut credential = peer.credential();
        credential.relay_origin = Some(format!("http://{}", relay.local_addr().unwrap()));
        credential.device_token = None;
        let owner = start_private_link_owner(temp.path(), credential, "stream")
            .await
            .unwrap();
        assert!(owner.capability().system_status().await.is_ok());
        assert_eq!(peer.accepted_carriers(), 1);
        assert!(
            tokio::time::timeout(Duration::ZERO, relay.accept())
                .await
                .is_err()
        );
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn stalled_lan_tls_attempts_relay_before_preserving_lan_timeout() {
        let peer = PrivateLinkPeer::start().await;
        let lan = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let lan_port = lan.local_addr().unwrap().port();
        let lan_accepted = Arc::new(AtomicUsize::new(0));
        let lan_count = lan_accepted.clone();
        let stalled = tokio::spawn(async move {
            let (_stream, _) = lan.accept().await.unwrap();
            lan_count.fetch_add(1, Ordering::SeqCst);
            std::future::pending::<()>().await;
        });
        let relay = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let relay_origin = format!("http://{}", relay.local_addr().unwrap());
        let relay_accepted = Arc::new(AtomicUsize::new(0));
        let relay_count = relay_accepted.clone();
        let relay_task = tokio::spawn(async move {
            let (mut stream, _) = relay.accept().await.unwrap();
            relay_count.fetch_add(1, Ordering::SeqCst);
            let _ = read_http_head(&mut stream).await;
            stream
                .write_all(
                    b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
        });
        let mut lan_credential = peer.credential();
        lan_credential.endpoints = vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port: lan_port,
        }];
        lan_credential.relay_origin = None;
        lan_credential.device_token = None;
        let mut relay_credential = peer.credential();
        relay_credential.endpoints.clear();
        relay_credential.relay_origin = Some(relay_origin);
        relay_credential.device_token = Some(test_jwt(i64::MAX / 2));
        let opener = Arc::new(PrivateLinkOpener::new(
            Some(TransportClient::new(lan_credential, None).unwrap()),
            Some(TransportClient::new_relay_only(relay_credential, None).unwrap()),
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let dial = tokio::spawn({
            let opener = opener.clone();
            async move { opener.dial_carrier().await }
        });
        while lan_accepted.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
        tokio::time::advance(LAN_CARRIER_TIMEOUT).await;
        relay_task.await.unwrap();
        let error = match dial.await.unwrap() {
            Ok(_) => panic!("both carrier legs unexpectedly succeeded"),
            Err(error) => error,
        };
        match error {
            TransportError::Io(error) => {
                assert_eq!(error.kind(), io::ErrorKind::TimedOut);
                assert_eq!(error.to_string(), "LAN carrier dial timed out");
            }
            other => panic!("expected LAN timeout, got {other}"),
        }
        assert_eq!(relay_accepted.load(Ordering::SeqCst), 1);
        stalled.abort();
        peer.shutdown().await;
    }

    // A probe with no live carrier pays for the dial. When the LAN endpoint never
    // answers, the probe's own budget must still reach the relay leg rather than
    // giving up while the LAN leg is spending its cap.
    #[tokio::test]
    async fn journal_probe_reaches_relay_when_lan_never_answers() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let lan = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let lan_port = lan.local_addr().unwrap().port();
        let stalled = tokio::spawn(async move {
            let mut held = Vec::new();
            loop {
                let (stream, _) = lan.accept().await.unwrap();
                held.push(stream);
            }
        });
        let relay = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let relay_origin = format!("http://{}", relay.local_addr().unwrap());
        let (reached_tx, reached_rx) = tokio::sync::oneshot::channel();
        let relay_task = tokio::spawn(async move {
            let mut reached_tx = Some(reached_tx);
            loop {
                let (mut stream, _) = relay.accept().await.unwrap();
                if let Some(tx) = reached_tx.take() {
                    let _ = tx.send(std::time::Instant::now());
                }
                let _ = read_http_head(&mut stream).await;
                let _ = stream
                    .write_all(
                        b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await;
            }
        });
        let mut credential = peer.credential();
        credential.endpoints = vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port: lan_port,
        }];
        credential.relay_origin = Some(relay_origin);
        credential.device_token = Some(test_jwt(i64::MAX / 2));
        let session = start_private_link_session(temp.path(), credential, "stream")
            .await
            .unwrap();
        assert!(session.opener.has_lan_transport());
        assert!(session.opener.relay_transport.lock().unwrap().is_some());

        let started = std::time::Instant::now();
        let outcome = session.capability().system_status().await;
        let returned = std::time::Instant::now();

        assert!(
            outcome.is_err(),
            "the relay refuses every dial in this test"
        );
        let reached = reached_rx
            .await
            .expect("the probe never reached the relay leg");
        assert!(
            reached < returned,
            "relay reached {:?} after the probe gave up at {:?}",
            reached - started,
            returned - started
        );
        assert!(reached - started >= LAN_CARRIER_TIMEOUT);
        assert!(
            returned - started < SYSTEM_STATUS_TIMEOUT,
            "the probe ran out its budget at {:?} instead of hearing the relay's answer",
            returned - started
        );

        relay_task.abort();
        stalled.abort();
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    impl Pairer for FakePairer {
        fn pair<'a>(
            &'a self,
            _link: &'a str,
            _device_label: &'a str,
            _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
        ) -> Pin<Box<dyn Future<Output = Result<Credential, PrivateStateError>> + Send + 'a>>
        {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async move { self.result.clone().ok_or(PrivateStateError::PairingFailed) })
        }
    }

    struct IdentityAssertingPairer {
        calls: Arc<AtomicUsize>,
    }

    impl Pairer for IdentityAssertingPairer {
        fn pair<'a>(
            &'a self,
            _link: &'a str,
            device_label: &'a str,
            additional_fields: &'a serde_json::Map<String, serde_json::Value>,
        ) -> Pin<Box<dyn Future<Output = Result<Credential, PrivateStateError>> + Send + 'a>>
        {
            self.calls.fetch_add(1, Ordering::SeqCst);
            assert_eq!(device_label, "suze");
            assert_eq!(
                additional_fields.get("client_label"),
                Some(&serde_json::Value::String("suze".to_owned()))
            );
            assert_eq!(
                additional_fields.get("platform"),
                Some(&serde_json::Value::String("linux".to_owned()))
            );
            Box::pin(async move { Ok(credential()) })
        }
    }

    #[test]
    fn pairing_identity_omits_only_an_invalid_client_label() {
        let empty = pairing_ceremony_identity("");
        assert!(!empty.contains_key("client_label"));
        assert_eq!(empty["platform"], "linux");

        let oversize = pairing_ceremony_identity(&"a".repeat(254));
        assert!(!oversize.contains_key("client_label"));
        assert_eq!(oversize["platform"], "linux");
    }

    #[cfg(all(feature = "full-tests", feature = "spl2"))]
    #[tokio::test]
    async fn keyed_disconnect_allows_legacy_setup_only_from_verified_vacancy() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let path = root.join(CREDENTIALS_FILENAME);
        let state = root.join("state");
        let link = DIRECT_PAIR_LINK_FOR_TEST.as_bytes();
        {
            let lock = PrivateStateLock::acquire(root).unwrap();
            persistent::fixture(&lock, true);
            let persistent::Startup::Confirmed(owner) = persistent::inspect(&lock).unwrap() else {
                panic!("expected confirmed owner")
            };
            let id = compute_pairing_id(&owner.view().unwrap().client_cert_pem);
            persistent::disconnect(&lock, &id).unwrap();
        }
        let empty = fs::read(&path).unwrap();
        crate::journal_mark::begin_pairing_commit(
            root,
            &compute_pairing_id("interrupted"),
            &NoWriteFault,
        )
        .unwrap();
        assert!(crate::journal_mark::interrupted_vacancy(root));
        assert_eq!(
            setup_with_stream(root, &state, "test", None, None, None, link)
                .await
                .unwrap(),
            SetupOutcome::NoTerminal
        );
        assert_eq!(fs::read(&path).unwrap(), empty);
        assert!(crate::journal_mark::interrupted_vacancy(root));
        let cred = credential();
        let mark = mark_for_cred(&cred);
        let pairer = FakePairer {
            calls: Arc::new(AtomicUsize::new(0)),
            result: Some(cred.clone()),
        };
        assert_eq!(
            setup_with_pairer_and_mark(&pairer, root, &state, "test", Some(&mark), link)
                .await
                .unwrap(),
            SetupOutcome::Confirmed
        );
        assert_eq!(load_credential(root).unwrap(), Some(cred.clone()));
        assert!(crate::journal_mark::is_pairing_confirmed(
            root,
            &compute_pairing_id(&cred.client_cert_pem)
        ));
        assert!(!crate::journal_mark::pairing_commit_pending(root));
        assert!(persist_pairing_guarded(root, &cred, &NoWriteFault, true).is_err());
    }

    #[cfg(all(feature = "full-tests", feature = "spl2"))]
    #[tokio::test]
    async fn keyed_legacy_setup_cannot_overwrite_held_confirmed_or_corrupt_slots() {
        for confirmed in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path();
            let path = root.join(CREDENTIALS_FILENAME);
            persistent::fixture(&PrivateStateLock::acquire(root).unwrap(), confirmed);
            crate::journal_mark::begin_pairing_commit(
                root,
                &compute_pairing_id("pending"),
                &NoWriteFault,
            )
            .unwrap();
            for damaged in [false, true] {
                if damaged {
                    fs::write(&path, br#"{"spl2":"Vacant","checksum":[0]}"#).unwrap();
                }
                let before = fs::read(&path).unwrap();
                assert!(
                    crate::journal_mark::prepare_keyed_setup(
                        &PrivateStateLock::acquire(root).unwrap()
                    )
                    .await
                    .is_err()
                );
                assert!(crate::journal_mark::pairing_commit_pending(root));
                let result = setup_with_stream(
                    root,
                    root,
                    "test",
                    None,
                    None,
                    None,
                    DIRECT_PAIR_LINK_FOR_TEST.as_bytes(),
                )
                .await;
                if damaged {
                    assert!(matches!(
                        result,
                        Err(PrivateStateError::MalformedCredential)
                    ));
                } else {
                    use direct::command::Outcome;
                    assert_eq!(
                        result.unwrap(),
                        SetupOutcome::Keyed(if confirmed {
                            Outcome::Incompatible
                        } else {
                            Outcome::Held
                        })
                    );
                }
                for vacant in [false, true] {
                    assert!(
                        persist_pairing_guarded(root, &credential(), &NoWriteFault, vacant)
                            .is_err()
                    );
                }
                assert_eq!(fs::read(&path).unwrap(), before);
            }
        }
    }

    #[tokio::test]
    async fn setup_passes_hostname_and_linux_platform_as_pairing_identity() {
        let temporary = tempfile::tempdir().unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let mark = mark_for_cred(&credential());
        setup_with_pairer_and_mark(
            &IdentityAssertingPairer {
                calls: calls.clone(),
            },
            temporary.path(),
            &temporary.path().join("state"),
            "suze",
            Some(&mark),
            std::io::Cursor::new(DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
        )
        .await
        .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn malformed_https_06_cannot_dial_or_write_a_pairing_answer() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let original = credential();
        persist_credential(root, &original).unwrap();
        let path = root.join(CREDENTIALS_FILENAME);
        let before = fs::read(&path).unwrap();
        let mark = mark_for_cred(&original);
        let pairer = FakePairer {
            calls: Arc::new(AtomicUsize::new(0)),
            result: None,
        };
        for origin in [
            "https://",
            "https://user@relay.invalid",
            "https://relay.invalid/",
            "https://relay.invalid/path",
            "https://relay.invalid?query",
            "https://relay.invalid#fragment",
            "https://relay.invalid:0",
            "https://relay.invalid:65536",
            "HTTPS://relay.invalid:bad",
        ] {
            let fragment = relay_pair_link_for(origin);
            let result = setup_with_pairer_and_mark(
                &pairer,
                root,
                &root.join("state"),
                "device",
                Some(&mark),
                fragment.as_bytes(),
            )
            .await;
            assert!(matches!(result, Err(PrivateStateError::PairInputInvalid)));
            assert!(
                !root
                    .join(crate::journal_mark::PAIRING_ANSWER_FILENAME)
                    .exists()
            );
        }
        assert_eq!(pairer.calls.load(Ordering::SeqCst), 0);
        assert_eq!(fs::read(path).unwrap(), before);
    }

    #[tokio::test]
    async fn non_https_06_setup_refuses_before_legacy_dial_or_grandfathering() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let original = credential();
        persist_credential(root, &original).unwrap();
        let mark = mark_for_cred(&original);
        let calls = Arc::new(AtomicUsize::new(0));
        let pairer = FakePairer {
            calls: calls.clone(),
            result: None,
        };
        for origin in [
            "http://127.0.0.1:9090",
            "HtTp://relay.invalid",
            "ws://relay.invalid",
            "relay.invalid",
        ] {
            let fragment = relay_pair_link_for(origin);
            let result = setup_with_pairer_and_mark(
                &pairer,
                root,
                &root.join("state"),
                "device",
                Some(&mark),
                fragment.as_bytes(),
            )
            .await;
            assert!(matches!(result, Err(PrivateStateError::InsecureRelay)));
            assert!(matches!(
                pair_and_admit(&pairer, &fragment, "device").await,
                Err(PrivateStateError::InsecureRelay)
            ));
        }
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(load_credential(root).unwrap(), Some(original));
        assert!(
            !root
                .join(crate::journal_mark::PAIRING_ANSWER_FILENAME)
                .exists()
        );
        for link in [
            RELAY_PAIR_LINK,
            &relay_pair_link_for("https://relay.invalid"),
        ] {
            assert!(matches!(
                parse_legacy_link(link),
                Ok(ParsedPairLink::Relay(_))
            ));
        }
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn non_https_06_cli_returns_actionable_error_without_opening_the_relay() {
        let relay = TcpListener::bind("127.0.0.1:0").unwrap();
        relay.set_nonblocking(true).unwrap();
        let fragment = relay_pair_link_for(&format!("http://{}", relay.local_addr().unwrap()));
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mark = mark_for_cred(&credential());
        for link in [format!("https://go.solstone.app/p#{fragment}"), fragment] {
            let result = setup_with_stream(
                root,
                &root.join("state"),
                "device",
                None,
                Some(&mark),
                None,
                link.as_bytes(),
            )
            .await;
            let mut errors = Vec::new();
            let mut output = Vec::new();
            assert_eq!(
                crate::cli::render_setup_result(result, &mut output, &mut errors),
                1
            );
            assert!(output.is_empty());
            assert_eq!(
                String::from_utf8(errors).unwrap().trim(),
                solstone_i18n::text!("linux.pair.insecurerelay")
            );
            assert_eq!(
                relay.accept().unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            assert!(!root.join(CREDENTIALS_FILENAME).exists());
            assert!(
                !root
                    .join(crate::journal_mark::PAIRING_ANSWER_FILENAME)
                    .exists()
            );
        }
    }

    #[test]
    fn shared_pairlink_parser_classifies_direct_and_relay_setup_forms() {
        assert!(matches!(
            pairlink::parse(DIRECT_PAIR_LINK_FOR_TEST),
            Ok(ParsedPairLink::Direct(_))
        ));
        assert!(matches!(
            pairlink::parse(RELAY_PAIR_LINK),
            Ok(ParsedPairLink::Relay(_))
        ));
    }

    #[test]
    fn shared_pairlink_parser_admits_public_ipv4_direct_candidates() {
        let mut blob = vec![0x04, 0x01, 192, 0, 2, 42];
        blob.extend_from_slice(&7657_u16.to_be_bytes());
        blob.extend_from_slice(&[0x11; 16]);
        blob.extend_from_slice(&[0x22; 16]);

        let direct = match pairlink::parse_blob(&blob).unwrap() {
            ParsedPairLink::Direct(direct) => direct,
            ParsedPairLink::Relay(_) => panic!("public IPv4 direct candidate parsed as relay"),
        };
        assert_eq!(direct.candidates.len(), 1);
        assert_eq!(direct.candidates[0].host, "192.0.2.42");
        assert_eq!(direct.candidates[0].port, 7657);
    }

    #[tokio::test]
    async fn pair_link_form_controls_persisted_carrier_candidates() {
        let direct_temp = tempfile::tempdir().unwrap();
        let relay_temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let mut source = peer.credential();
        source.local_endpoints = Some(serde_json::json!([{"ip":"127.0.0.1","port":7657}]));
        source.relay_origin = Some("https://link.solstone.app".to_owned());
        source.device_token = Some(test_jwt(i64::MAX / 2));
        assert!(!source.endpoints.is_empty());
        assert!(source.local_endpoints.is_some());

        let mark = mark_for_cred(&source);
        setup_with_pairer_and_mark(
            &FakePairer {
                calls: Arc::new(AtomicUsize::new(0)),
                result: Some(source.clone()),
            },
            direct_temp.path(),
            &direct_temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
        )
        .await
        .unwrap();
        let direct = load_credential(direct_temp.path()).unwrap().unwrap();
        assert_eq!(direct, source);
        peer.enqueue_response(200, b"{}".to_vec());
        let direct_owner = start_private_link_owner(direct_temp.path(), direct, "stream")
            .await
            .unwrap();
        assert!(direct_owner.capability().system_status().await.is_ok());
        assert_eq!(
            peer.accepted_carriers(),
            1,
            "a direct-form pairing reloads with its LAN transport intact"
        );
        direct_owner.shutdown().await.unwrap();

        setup_with_pairer_and_mark(
            &FakePairer {
                calls: Arc::new(AtomicUsize::new(0)),
                result: Some(source.clone()),
            },
            relay_temp.path(),
            &relay_temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(RELAY_PAIR_LINK.as_bytes()),
        )
        .await
        .unwrap();
        let relay = load_credential(relay_temp.path()).unwrap().unwrap();
        let mut expected_relay = source;
        expected_relay.endpoints.clear();
        expected_relay.local_endpoints = None;
        assert_eq!(relay, expected_relay);
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn relay_pairing_refuses_to_persist_when_relay_transport_cannot_be_constructed() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let direct = peer.credential();
        persist_credential(temp.path(), &direct).unwrap();
        let credential_path = temp.path().join(CREDENTIALS_FILENAME);
        let before = fs::read(&credential_path).unwrap();
        let before_mode = fs::metadata(&credential_path).unwrap().permissions().mode() & 0o777;
        let mut valid_relay = peer.credential();
        valid_relay.local_endpoints = Some(serde_json::json!([{"ip":"127.0.0.1","port":7657}]));
        valid_relay.relay_origin = Some("https://link.solstone.app".to_owned());
        valid_relay.device_token = Some(test_jwt(i64::MAX / 2));

        for invalid in [
            {
                let mut value = valid_relay.clone();
                value.relay_origin = None;
                value
            },
            {
                let mut value = valid_relay.clone();
                value.relay_origin = Some(String::new());
                value
            },
            {
                let mut value = valid_relay.clone();
                value.relay_origin = Some("https://other-relay.invalid".to_owned());
                value
            },
            {
                let mut value = valid_relay.clone();
                value.device_token = None;
                value
            },
            {
                let mut value = valid_relay.clone();
                value.device_token = Some(String::new());
                value
            },
            {
                let mut value = valid_relay.clone();
                value.client_key_pem = "not a private key".to_owned();
                value
            },
        ] {
            let mark = mark_for_cred(&valid_relay);
            let error = setup_with_pairer_and_mark(
                &FakePairer {
                    calls: Arc::new(AtomicUsize::new(0)),
                    result: Some(invalid),
                },
                temp.path(),
                &temp.path().join("state"),
                "device",
                Some(&mark),
                Cursor::new(RELAY_PAIR_LINK.as_bytes()),
            )
            .await
            .unwrap_err();
            assert!(matches!(error, PrivateStateError::PairingFailed));
            assert_eq!(fs::read(&credential_path).unwrap(), before);
            assert_eq!(
                fs::metadata(&credential_path).unwrap().permissions().mode() & 0o777,
                before_mode
            );
            assert!(fs::read_dir(temp.path()).unwrap().all(|entry| {
                !entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".tmp")
            }));
        }
        assert_eq!(load_credential(temp.path()).unwrap(), Some(direct));
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn relay_pairing_rejects_a_ceremony_result_bound_to_another_relay() {
        let temp = tempfile::tempdir().unwrap();
        let direct = credential();
        persist_credential(temp.path(), &direct).unwrap();
        let before = fs::read(temp.path().join(CREDENTIALS_FILENAME)).unwrap();
        let mut mismatched = credential();
        mismatched.relay_origin = Some("https://other-relay.invalid".to_owned());
        mismatched.device_token = Some(test_jwt(i64::MAX / 2));
        let mark = mark_for_cred(&mismatched);
        let error = setup_with_pairer_and_mark(
            &FakePairer {
                calls: Arc::new(AtomicUsize::new(0)),
                result: Some(mismatched),
            },
            temp.path(),
            &temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(RELAY_PAIR_LINK.as_bytes()),
        )
        .await
        .unwrap_err();
        assert!(matches!(error, PrivateStateError::PairingFailed));
        assert_eq!(
            fs::read(temp.path().join(CREDENTIALS_FILENAME)).unwrap(),
            before
        );
        assert_eq!(load_credential(temp.path()).unwrap(), Some(direct));
    }

    #[tokio::test]
    async fn failed_relay_pairing_preserves_an_existing_direct_credential() {
        let temp = tempfile::tempdir().unwrap();
        let direct = credential();
        persist_credential(temp.path(), &direct).unwrap();
        let before = fs::read(temp.path().join(CREDENTIALS_FILENAME)).unwrap();
        let mark = mark_for_cred(&direct);
        let error = setup_with_pairer_and_mark(
            &FakePairer {
                calls: Arc::new(AtomicUsize::new(0)),
                result: None,
            },
            temp.path(),
            &temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(RELAY_PAIR_LINK.as_bytes()),
        )
        .await
        .unwrap_err();
        assert!(matches!(error, PrivateStateError::PairingFailed));
        assert_eq!(
            fs::read(temp.path().join(CREDENTIALS_FILENAME)).unwrap(),
            before
        );
        assert_eq!(load_credential(temp.path()).unwrap(), Some(direct));
    }

    #[tokio::test]
    async fn relay_pairing_reloads_without_dialing_its_retired_lan_candidates() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let lan_decoy = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let mut paired = peer.credential();
        paired.endpoints = vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port: lan_decoy.local_addr().unwrap().port(),
        }];
        paired.local_endpoints = Some(serde_json::json!([{
            "ip": "127.0.0.1",
            "port": lan_decoy.local_addr().unwrap().port(),
        }]));
        let relay = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let relay_origin = format!("http://{}", relay.local_addr().unwrap());
        let invitation_origin = relay_origin.replacen("http://", "https://", 1);
        let relay_pair_link = relay_pair_link_for(&invitation_origin);
        paired.relay_origin = Some(invitation_origin);
        paired.device_token = Some(test_jwt(i64::MAX / 2));
        paired.device_token_expires_at = Some(i64::MAX / 2);
        let mark = mark_for_cred(&paired);
        setup_with_pairer_and_mark(
            &FakePairer {
                calls: Arc::new(AtomicUsize::new(0)),
                result: Some(paired),
            },
            temp.path(),
            &temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(relay_pair_link.as_bytes()),
        )
        .await
        .unwrap();
        use_loopback_fixture(temp.path(), relay_origin);
        let reloaded = load_credential(temp.path()).unwrap().unwrap();
        assert!(reloaded.endpoints.is_empty());
        assert!(reloaded.local_endpoints.is_none());

        let relay_reply = tokio::spawn(async move {
            let (mut stream, _) = relay.accept().await.unwrap();
            let request = read_http_head(&mut stream).await;
            assert!(request.starts_with(b"GET /session/dial?instance="));
            stream
                .write_all(
                    b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
        });
        let owner = start_private_link_owner(temp.path(), reloaded, "stream")
            .await
            .unwrap();
        assert!(matches!(
            owner.capability().system_status().await,
            Err(LinkOutcome::Success { .. })
        ));
        relay_reply.await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(100), lan_decoy.accept())
                .await
                .is_err(),
            "a reloaded relay pairing must not dial retained LAN candidates"
        );
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn setup_rejects_an_unparseable_pair_link_before_the_pairing_ceremony() {
        let temp = tempfile::tempdir().unwrap();
        let direct = credential();
        persist_credential(temp.path(), &direct).unwrap();
        let before = fs::read(temp.path().join(CREDENTIALS_FILENAME)).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let mark = mark_for_cred(&direct);
        let error = setup_with_pairer_and_mark(
            &FakePairer {
                calls: calls.clone(),
                result: Some(credential()),
            },
            temp.path(),
            &temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(b"not-a-pair-link"),
        )
        .await
        .unwrap_err();
        assert!(matches!(error, PrivateStateError::PairInputInvalid));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        let credential_path = temp.path().join(CREDENTIALS_FILENAME);
        assert_eq!(fs::read(&credential_path).unwrap(), before);
        assert_eq!(load_credential(temp.path()).unwrap(), Some(direct));
        assert_eq!(
            fs::metadata(credential_path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[tokio::test]
    async fn relay_credential_persistence_failures_never_leave_torn_state() {
        let peer = PrivateLinkPeer::start().await;
        let prior = peer.credential();
        let mut hybrid = peer.credential();
        hybrid.local_endpoints = Some(serde_json::json!([{"ip":"127.0.0.1","port":7657}]));
        hybrid.relay_origin = Some("https://link.solstone.app".to_owned());
        hybrid.device_token = Some(test_jwt(i64::MAX / 2));
        let mut projected = hybrid.clone();
        projected.endpoints.clear();
        projected.local_endpoints = None;
        let projected_bytes = serde_json::to_vec(&projected).unwrap();
        let mark = mark_for_cred(&hybrid);

        for stage in [
            DurableWriteStage::Create,
            DurableWriteStage::Write,
            DurableWriteStage::Fsync,
            DurableWriteStage::Rename,
            DurableWriteStage::DirSync,
        ] {
            let temp = tempfile::tempdir().unwrap();
            persist_credential(temp.path(), &prior).unwrap();
            let credential_path = temp.path().join(CREDENTIALS_FILENAME);
            let prior_bytes = fs::read(&credential_path).unwrap();

            let error = persist_credential_with_fault(temp.path(), &projected, &FailStage(stage))
                .unwrap_err();
            assert!(matches!(
                error,
                PrivateStateError::Io {
                    operation: PrivateIoOperation::Persist,
                    ..
                }
            ));

            let current = fs::read(&credential_path).unwrap();
            if stage == DurableWriteStage::DirSync {
                assert!(current == prior_bytes || current == projected_bytes);
            } else {
                assert_eq!(current, prior_bytes);
            }

            let outcome = setup_with_pairer_and_stream_with_fault(
                &FakePairer {
                    calls: Arc::new(AtomicUsize::new(0)),
                    result: Some(hybrid.clone()),
                },
                temp.path(),
                &temp.path().join("state"),
                "device",
                None,
                Some(&mark),
                None,
                Cursor::new(RELAY_PAIR_LINK.as_bytes()),
                Some(&FailStage(stage)),
                None,
            )
            .await
            .unwrap();
            assert_eq!(outcome, SetupOutcome::WalkedAwayHeld);

            let final_cred = fs::read(&credential_path).unwrap();
            assert_eq!(final_cred, projected_bytes);
            let loaded: Credential = serde_json::from_slice(&final_cred).unwrap();
            assert_eq!(loaded, projected);
            assert_eq!(
                fs::metadata(&credential_path).unwrap().permissions().mode() & 0o777,
                0o600
            );
            assert!(fs::read_dir(temp.path()).unwrap().all(|entry| {
                !entry
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".tmp")
            }));
        }
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn injected_pairer_persists_only_success() {
        let temp = tempfile::tempdir().unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let pairer = FakePairer {
            calls: calls.clone(),
            result: None,
        };
        let mark = mark_for_cred(&credential());
        let failed = setup_with_pairer_and_mark(
            &pairer,
            temp.path(),
            &temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
        )
        .await;
        assert!(failed.is_err());
        drop(failed);
        assert!(!temp.path().join(CREDENTIALS_FILENAME).exists());
        let pairer = FakePairer {
            calls: calls.clone(),
            result: Some(credential()),
        };
        setup_with_pairer_and_mark(
            &pairer,
            temp.path(),
            &temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
        )
        .await
        .unwrap();
        assert_eq!(load_credential(temp.path()).unwrap(), Some(credential()));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn spl_pairer_surfaces_typed_failure() {
        let error = SplPairer
            .pair("not-a-pair-link", "device", &serde_json::Map::new())
            .await
            .unwrap_err();
        assert!(matches!(error, PrivateStateError::PairingFailed));
    }

    #[test]
    fn credential_round_trip_preserves_private_permissions() {
        let temp = tempfile::tempdir().unwrap();
        ensure_private_directory(temp.path()).unwrap();
        persist_credential(temp.path(), &credential()).unwrap();
        assert_eq!(load_credential(temp.path()).unwrap(), Some(credential()));
        let metadata = fs::symlink_metadata(temp.path().join(CREDENTIALS_FILENAME)).unwrap();
        assert!(metadata.is_file());
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        assert_eq!(
            fs::metadata(temp.path()).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[test]
    fn malformed_credential_errors_are_distinct() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join(CREDENTIALS_FILENAME), b"{").unwrap();
        assert!(matches!(
            load_credential(temp.path()),
            Err(PrivateStateError::MalformedCredential)
        ));
    }

    #[test]
    fn private_state_files_reject_symlinks_without_touching_referent() {
        let temp = tempfile::tempdir().unwrap();
        let referent = temp.path().join("referent");
        fs::write(&referent, b"external").unwrap();
        fs::set_permissions(&referent, fs::Permissions::from_mode(0o644)).unwrap();
        let link = temp.path().join(CREDENTIALS_FILENAME);
        symlink(&referent, &link).unwrap();
        assert!(matches!(
            load_credential(temp.path()),
            Err(PrivateStateError::InvalidTarget { .. })
        ));
        assert_eq!(fs::read(&referent).unwrap(), b"external");
        assert_eq!(
            fs::metadata(referent).unwrap().permissions().mode() & 0o777,
            0o644
        );
    }

    #[test]
    fn lock_release_preserves_inode_and_nonsymlink_aliases_contend() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("root");
        let first = PrivateStateLock::acquire(&root).unwrap();
        let lock_path = root.join(PRIVATE_STATE_LOCK_FILENAME);
        let before = fs::metadata(&lock_path).unwrap();
        let alias = root.join(".");
        let contender = PrivateStateLock::acquire(&alias);
        assert!(matches!(contender, Err(PrivateStateError::LockContended)));
        drop(contender);
        drop(first);
        assert!(lock_path.exists());
        let second = PrivateStateLock::acquire(&alias).unwrap();
        let after = fs::metadata(lock_path).unwrap();
        assert_eq!((before.dev(), before.ino()), (after.dev(), after.ino()));
        drop(second);
    }

    #[test]
    fn read_only_probe_reports_live_and_unlocked_without_mutation() {
        let temp = tempfile::tempdir().unwrap();
        let mut held = PrivateStateLock::acquire(temp.path()).unwrap();
        let lock_path = temp.path().join(PRIVATE_STATE_LOCK_FILENAME);
        let before = fs::metadata(&lock_path).unwrap();
        assert_eq!(
            PrivateStateLock::try_probe(temp.path()).unwrap(),
            PrivateStateLockLiveness::LiveOwnerNotReady
        );
        held.mark_ready().unwrap();
        assert_eq!(
            PrivateStateLock::try_probe(temp.path()).unwrap(),
            PrivateStateLockLiveness::LiveOwner
        );
        let after = fs::metadata(&lock_path).unwrap();
        assert_eq!(before.ino(), after.ino());
        assert_eq!(before.permissions().mode(), after.permissions().mode());
        assert_eq!(before.modified().unwrap(), after.modified().unwrap());
        drop(held);
        assert_eq!(
            PrivateStateLock::try_probe(temp.path()).unwrap(),
            PrivateStateLockLiveness::NoLiveOwner
        );
        // Another diagnostic's shared lock is not a daemon owner.
        let reader = File::open(lock_path).unwrap();
        rustix::fs::flock(&reader, rustix::fs::FlockOperation::NonBlockingLockShared).unwrap();
        assert_eq!(
            PrivateStateLock::try_probe(temp.path()).unwrap(),
            PrivateStateLockLiveness::NoLiveOwner
        );
        drop(reader);
        let _reacquired = PrivateStateLock::acquire(temp.path()).unwrap();
        assert!(temp.path().join(PRIVATE_STATE_READY_LOCK_FILENAME).exists());
        assert_eq!(
            PrivateStateLock::try_probe(temp.path()).unwrap(),
            PrivateStateLockLiveness::LiveOwnerNotReady
        );
    }

    #[test]
    fn dropping_clone_keeps_ready_owner_locked_until_original_drops() {
        let temp = tempfile::tempdir().unwrap();
        let mut original = PrivateStateLock::acquire(temp.path()).unwrap();
        original.mark_ready().unwrap();
        let cloned = original.try_clone().unwrap();

        drop(cloned);
        assert_eq!(
            PrivateStateLock::try_probe(temp.path()).unwrap(),
            PrivateStateLockLiveness::LiveOwner
        );
        assert!(matches!(
            PrivateStateLock::acquire(temp.path()),
            Err(PrivateStateError::LockContended)
        ));

        drop(original);
        assert_eq!(
            PrivateStateLock::try_probe(temp.path()).unwrap(),
            PrivateStateLockLiveness::NoLiveOwner
        );
        assert!(PrivateStateLock::acquire(temp.path()).is_ok());
    }

    #[test]
    fn read_only_probe_is_conservative_for_missing_and_invalid_targets() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("missing");
        assert_eq!(
            PrivateStateLock::try_probe(&missing).unwrap(),
            PrivateStateLockLiveness::NoLiveOwner
        );

        fs::create_dir(&missing).unwrap();
        assert!(matches!(
            PrivateStateLock::try_probe(&missing),
            Err(PrivateStateProbeError::InvalidTarget)
        ));
        fs::set_permissions(&missing, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            PrivateStateLock::try_probe(&missing).unwrap(),
            PrivateStateLockLiveness::NoLiveOwner
        );
        let lock_path = missing.join(PRIVATE_STATE_LOCK_FILENAME);
        fs::write(&lock_path, b"unchanged").unwrap();
        fs::set_permissions(&lock_path, fs::Permissions::from_mode(0o640)).unwrap();
        let before = fs::read(&lock_path).unwrap();
        assert!(matches!(
            PrivateStateLock::try_probe(&missing),
            Err(PrivateStateProbeError::InvalidTarget)
        ));
        assert_eq!(fs::read(&lock_path).unwrap(), before);
    }

    #[test]
    fn liveness_sampling_races_correct_on_the_next_sample() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        let connected = LinkFactState {
            carrier_proven: true,
            observer_registered: true,
            ..Default::default()
        };
        save_facts(
            &state,
            &SyncFacts {
                pending_confirmed: Some(0),
                link: Some(connected.clone()),
                link_epoch: Some(ProcessEpoch::for_test(3)),
                ..Default::default()
            },
        )
        .unwrap();

        let mut held = PrivateStateLock::acquire(temp.path()).unwrap();
        held.mark_ready().unwrap();
        let sampled_live = PrivateStateLock::try_probe(temp.path()).unwrap();
        drop(held);
        assert_eq!(
            load_facts_with_liveness(&state, sampled_live).link,
            Some(connected.clone())
        );
        assert!(
            load_facts_with_liveness(&state, PrivateStateLock::try_probe(temp.path()).unwrap())
                .link
                .is_none()
        );

        let sampled_absent = PrivateStateLock::try_probe(temp.path()).unwrap();
        let mut held = PrivateStateLock::acquire(temp.path()).unwrap();
        held.mark_ready().unwrap();
        assert!(
            load_facts_with_liveness(&state, sampled_absent)
                .link
                .is_none()
        );
        assert_eq!(
            load_facts_with_liveness(&state, PrivateStateLock::try_probe(temp.path()).unwrap())
                .link,
            Some(connected)
        );
        drop(held);
    }

    #[test]
    fn lock_rejects_symlinked_config_root_without_touching_referent() {
        let temp = tempfile::tempdir().unwrap();
        let referent = temp.path().join("referent");
        fs::create_dir(&referent).unwrap();
        fs::set_permissions(&referent, fs::Permissions::from_mode(0o755)).unwrap();
        let alias = temp.path().join("alias");
        symlink(&referent, &alias).unwrap();
        assert!(matches!(
            PrivateStateLock::acquire(&alias),
            Err(PrivateStateError::InvalidTarget { .. })
        ));
        assert_eq!(
            fs::metadata(&referent).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert!(!referent.join(PRIVATE_STATE_LOCK_FILENAME).exists());
    }

    #[test]
    fn lock_verification_rejects_unexpected_mode() {
        let temp = tempfile::tempdir().unwrap();
        let lock_path = temp.path().join(PRIVATE_STATE_LOCK_FILENAME);
        fs::write(&lock_path, b"").unwrap();
        fs::set_permissions(&lock_path, fs::Permissions::from_mode(0o640)).unwrap();
        let file = File::open(lock_path).unwrap();
        assert!(matches!(
            verify_private_lock(&file),
            Err(PrivateStateError::InvalidTarget {
                kind: PrivateTargetKind::Lock
            })
        ));
    }

    struct CountingReader(Arc<AtomicUsize>);
    impl Read for CountingReader {
        fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(0)
        }
    }

    #[tokio::test]
    async fn lock_loser_fails_before_consuming_pair_input_or_state() {
        let temp = tempfile::tempdir().unwrap();
        let held = PrivateStateLock::acquire(temp.path()).unwrap();
        let reads = Arc::new(AtomicUsize::new(0));
        assert!(matches!(
            setup_with_pairer(
                &FakePairer {
                    calls: Arc::new(AtomicUsize::new(0)),
                    result: Some(credential()),
                },
                temp.path(),
                &temp.path().join("state"),
                "device",
                CountingReader(reads.clone()),
            )
            .await,
            Err(PrivateStateError::LockContended)
        ));
        assert_eq!(reads.load(Ordering::SeqCst), 0);
        assert!(!temp.path().join(CREDENTIALS_FILENAME).exists());
        drop(held);
    }

    #[tokio::test]
    async fn second_runtime_session_is_lock_contended() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let first = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        assert!(matches!(
            start_private_link_session(temp.path(), peer.credential(), "stream").await,
            Err(PrivateStateError::LockContended)
        ));
        first.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[test]
    fn confined_requests_reject_every_unsafe_target_locally() {
        let origin = Url::parse("http://127.0.0.1:1234").unwrap();
        for target in [
            "http://other/x",
            "//other/x",
            "/a/../b",
            "/a/%2e%2e/b",
            "/a/%2E./b",
            "/a/%2f/b",
            "/a/%2F/b",
            "/a/%5c/b",
            "/a/%5C/b",
            "/a\\b",
            "/a/%252e%252e/b",
            "/a?q",
            "/a#f",
        ] {
            assert!(confine_path(&origin, target).is_err(), "{target}");
        }
    }

    #[test]
    fn explicit_route_class_marker_malformed_and_duplicate_forms_are_rejected_locally() {
        for headers in [
            vec![(ROUTE_CLASS_MARKER_HEADER_NAME.to_owned(), String::new())],
            vec![(ROUTE_CLASS_MARKER_HEADER_NAME.to_owned(), " 1".to_owned())],
            vec![(ROUTE_CLASS_MARKER_HEADER_NAME.to_owned(), "1 ".to_owned())],
            vec![(ROUTE_CLASS_MARKER_HEADER_NAME.to_owned(), "2".to_owned())],
            vec![
                (ROUTE_CLASS_MARKER_HEADER_NAME.to_owned(), "2".to_owned()),
                (ROUTE_CLASS_MARKER_HEADER_NAME.to_owned(), "2".to_owned()),
            ],
        ] {
            assert!(proxy_headers_for_v3(&headers).is_err());
        }
    }

    #[test]
    fn browser_headers_without_internal_route_marker_are_forwarded() {
        let headers =
            proxy_headers_for_v3(&[("accept".to_owned(), "text/html".to_owned())]).unwrap();
        assert_eq!(
            headers,
            vec![
                ("accept".to_owned(), "text/html".to_owned()),
                (PROTOCOL_VERSION_HEADER_NAME.to_owned(), "3".to_owned()),
            ]
        );
    }

    #[test]
    fn journal_media_downloads_stream_without_widening_other_bridge_routes() {
        let request = |method: &str, target: &str| RequestHead {
            method: method.to_owned(),
            target: target.to_owned(),
            headers: Vec::new(),
        };

        assert!(streams_journal_response(&request("GET", "/sse/events")));
        assert!(streams_journal_response(&request(
            "GET",
            "/app/transcripts/api/serve_file/20260829/run/screen.mp4?download=1",
        )));
        assert!(!streams_journal_response(&request(
            "HEAD",
            "/app/transcripts/api/serve_file/20260829/run/screen.mp4",
        )));
        assert!(streams_journal_response(&request(
            "GET",
            "/app/import/api/journal-archive/export"
        )));
        assert!(streams_journal_response(&request(
            "GET",
            "/app/export/api/ready/exp_20261126_abc-1/download"
        )));
        assert!(streams_journal_response(&request(
            "HEAD",
            "/app/export/api/ready/exp_20261126_abc-1/download"
        )));
        assert!(!streams_journal_response(&request(
            "POST",
            "/app/export/api/ready/exp_20261126_abc-1/download"
        )));
        assert!(!streams_journal_response(&request(
            "GET",
            "/app/export/api/ready/../download"
        )));
        assert!(!streams_journal_response(&request(
            "GET",
            "/app/export/api/ready/exp_1/other"
        )));
        assert!(!streams_journal_response(&request(
            "POST",
            "/app/import/api/journal-archive/export"
        )));
        assert!(!streams_journal_response(&request("GET", "/app/timeline")));
        assert!(!streams_journal_response(&request(
            "GET",
            "/app/devices/ingest"
        )));
    }

    #[test]
    fn route_class_marker_is_stripped_before_forwarding() {
        let headers = proxy_headers_for_v3(&[(
            ROUTE_CLASS_MARKER_HEADER_NAME.to_owned(),
            INGEST_V3_ROUTE_CLASS.to_owned(),
        )])
        .unwrap();
        assert_eq!(
            headers,
            vec![(PROTOCOL_VERSION_HEADER_NAME.to_owned(), "3".to_owned())]
        );
    }

    #[tokio::test]
    async fn capability_authorized_browser_route_without_marker_reaches_the_peer() {
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, b"{}".to_vec());
        let (_temp, session, capability) = session_with_capability(&peer).await;
        let port = session.handle.port();
        let response = raw_local_request(
            port,
            format!(
                "GET /app/timeline HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: solstone_linux_cap={capability}\r\nAccept: text/html\r\n\r\n"
            ),
        )
        .await;
        assert!(response.starts_with(b"HTTP/1.1 200"));
        let requests = peer.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].path, "/app/timeline");
        assert_eq!(
            requests[0]
                .headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(PROTOCOL_VERSION_HEADER_NAME))
                .map(|(_, value)| value.as_str()),
            Some("3")
        );
        assert!(
            !requests[0]
                .headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(ROUTE_CLASS_MARKER_HEADER_NAME))
        );
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn v3_capability_operations_are_mtls_only() {
        let peer = PrivateLinkPeer::start().await;
        for body in [
            br#"{"status":"ok","segment":"120000_1"}"#.as_slice(),
            br#"{"protocol_version":3,"total":0,"items":[]}"#.as_slice(),
            br#"{"version":{"current":"1.0.0"}}"#.as_slice(),
        ] {
            peer.enqueue_response(200, body);
        }
        let temp = tempfile::tempdir().unwrap();
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let capability = session.capability();
        assert!(matches!(
            capability
                .ingest(multipart::Form::new().text("envelope", "{}"), 2)
                .await,
            LinkOutcome::Success { .. }
        ));
        assert!(matches!(
            capability.segments_day("20260101", None).await,
            LinkOutcome::Success { .. }
        ));
        assert!(matches!(capability.system_status().await, Ok(Some(_))));
        peer.wait_for_requests(3).await;
        for (request, (method, path)) in peer.requests().into_iter().zip([
            ("POST", "/app/devices/ingest"),
            ("GET", "/app/devices/ingest/segments/20260101"),
            ("GET", "/api/system/status"),
        ]) {
            assert_eq!(
                (request.method.as_str(), request.path.as_str()),
                (method, path)
            );
            if path != "/api/system/status" {
                assert_eq!(
                    request
                        .headers
                        .iter()
                        .find(|(name, _)| name.eq_ignore_ascii_case(PROTOCOL_VERSION_HEADER_NAME))
                        .map(|(_, value)| value.as_str()),
                    Some("3")
                );
            }
            assert!(!request.headers.iter().any(|(name, _)| {
                name.eq_ignore_ascii_case("authorization")
                    || name.eq_ignore_ascii_case(OBSERVER_HEADER_NAME)
            }));
        }
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn capability_rejects_admin_path_query_and_route_substitution() {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let capability = session.capability();
        for day in ["", "2026010", "202601011", "202601?1", "../20260101"] {
            assert!(matches!(
                capability.segments_day(day, None).await,
                LinkOutcome::LocalRejected {
                    status: StatusCode::BAD_REQUEST
                }
            ));
        }
        assert!(peer.requests().is_empty());
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[test]
    fn browser_requests_carry_the_app_language_through_the_journal_bridge() {
        let mut head = RequestHead {
            method: "GET".into(),
            target: "/".into(),
            headers: vec![],
        };
        assert!(journal_language_headers(&head, "es-419").is_empty());
        head.headers
            .push(("accept-language".into(), "es-MX".into()));
        assert!(journal_language_headers(&head, "en-US").is_empty());
        assert_eq!(
            journal_language_headers(&head, "de"),
            vec![("X-Solstone-Locale".into(), "de".into())]
        );
        head.headers.push(("x-solstone-locale".into(), "it".into()));
        assert!(journal_language_headers(&head, "de").is_empty());
    }

    #[tokio::test]
    async fn capability_is_the_admission_check_and_reserved_caller_headers_are_stripped() {
        let peer = PrivateLinkPeer::start().await;
        let (_temp, session) = start_keyless_peer_session(&peer).await;
        peer.set_route("/stripped", 200, b"{}".to_vec());
        // A request holding the capability is this app's own code: reserved
        // headers it sets are stripped on the way through, never refused.
        for (name, value) in [
            (OBSERVER_HEADER_NAME, "forged"),
            (PROTOCOL_VERSION_HEADER_NAME, "2"),
            ("authorization", "Bearer forged"),
        ] {
            let response = session
                .request(Method::GET, "/stripped")
                .unwrap()
                .header(name, value)
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{name}");
        }
        let forwarded = peer.requests();
        assert_eq!(forwarded.len(), 3);
        for request in &forwarded {
            assert!(
                !request
                    .headers
                    .iter()
                    .any(|(_, value)| value == "forged" || value == "Bearer forged")
            );
        }
        let bare = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        for request in [
            bare.get(session.origin.join("/missing").unwrap()),
            bare.get(session.origin.join("/wrong-cookie").unwrap())
                .header("cookie", "solstone_linux_cap=wrong"),
            bare.get(session.origin.join("/wrong-host").unwrap())
                .header("host", "example.invalid"),
        ] {
            assert_eq!(
                request.send().await.unwrap().status(),
                StatusCode::FORBIDDEN
            );
        }
        assert_eq!(
            peer.requests().len(),
            3,
            "a refused request never reaches the journal"
        );
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    async fn session_with_capability(
        peer: &PrivateLinkPeer,
    ) -> (tempfile::TempDir, PrivateLinkSession, String) {
        let temp = tempfile::tempdir().unwrap();
        let captured = Arc::new(Mutex::new(None));
        let session = start_private_link_session_inner(
            temp.path(),
            peer.credential(),
            "stream",
            SessionStartOptions {
                test_capture: SessionTestCapture {
                    capability: Some(captured.clone()),
                },
                ..SessionStartOptions::default()
            },
        )
        .await
        .unwrap();
        let capability = captured.lock().unwrap().clone().unwrap();
        (temp, session, capability)
    }

    #[tokio::test]
    async fn chunked_unknown_length_is_local_400_before_carrier() {
        let peer = PrivateLinkPeer::start().await;
        let (_temp, session, capability) = session_with_capability(&peer).await;
        let port = session.handle.port();
        let response = raw_local_request(
            port,
            format!(
                "POST /ingest HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: solstone_linux_cap={capability}\r\nTransfer-Encoding: chunked\r\n\r\n4\r\ndata\r\n0\r\n\r\n"
            ),
        )
        .await;
        assert!(response.starts_with(b"HTTP/1.1 400"));
        assert_eq!(peer.accepted_carriers(), 0);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[test]
    fn ingest_uses_300_second_policy() {
        assert_eq!(INGEST_TIMEOUT, Duration::from_secs(300));
        assert_eq!(MAX_REQUEST_BODY_BYTES, 4 * 1024 * 1024 * 1024 + 1024 * 1024);
        assert_eq!(IMPORT_SAVE_TIMEOUT, Duration::from_secs(24 * 60 * 60));
    }

    #[test]
    fn an_import_request_names_a_language_other_than_english() {
        for (language, sent) in [
            ("id", Some("id")),
            ("en-US", None),
            ("", None),
            ("id\r\nX-Injected: 1", None),
        ] {
            let request = with_language(
                reqwest::Client::new().post("http://journal.invalid/app/import/api/start"),
                language,
            )
            .build()
            .unwrap();
            let header = request.headers().get("X-Solstone-Locale");
            assert_eq!(header.map(|value| value.to_str().unwrap()), sent);
        }
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn import_save_streams_above_segment_cap_and_preserves_refusal() {
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(400, br#"{"error":"your journal can't take this kind of file","reason_code":"unsupported_type"}"#.to_vec());
        let (_temp, session) = start_keyless_peer_session(&peer).await;
        let length = crate::upload::MAX_SEGMENT_REQUEST_BODY_BYTES + 1;
        let stream = futures_util::stream::unfold(length, |remaining| async move {
            if remaining == 0 {
                return None;
            }
            let count = remaining.min(64 * 1024);
            Some((
                Ok::<_, std::io::Error>(vec![b'x'; count as usize]),
                remaining - count,
            ))
        });
        let part = multipart::Part::stream_with_length(reqwest::Body::wrap_stream(stream), length)
            .file_name("large.txt")
            .mime_str("text/plain")
            .unwrap();
        let result = session
            .capability()
            .import_save(
                multipart::Form::new()
                    .text("client_item_id", "large-test-item")
                    .text("imported_via", "desktop")
                    .part("file", part),
                length,
            )
            .await;
        assert!(
            matches!(result, LinkOutcome::Success { status: StatusCode::BAD_REQUEST, ref body }
            if serde_json::from_slice::<serde_json::Value>(body).unwrap()["reason_code"] == "unsupported_type")
        );
        peer.wait_for_requests(1).await;
        let requests = peer.requests();
        assert_eq!(requests[0].path, "/app/import/api/save");
        let language = solstone_i18n::locale();
        assert_eq!(
            requests[0]
                .headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("x-solstone-locale"))
                .map(|(_, value)| value.as_str()),
            (language != "en-US").then_some(language)
        );
        assert!(requests[0].body.len() as u64 > length);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn import_completed_refusals_keep_the_status_and_body() {
        let peer = PrivateLinkPeer::start().await;
        let (_temp, session) = start_keyless_peer_session(&peer).await;
        let body = br#"{"error":"your journal couldn't accept this.","reason_code":"refused"}"#;
        for code in [400, 409, 413, 500] {
            peer.enqueue_response(code, body.to_vec());
            let outcome = session
                .capability()
                .import_start("imports/item", "20261111_120000")
                .await;
            assert!(
                matches!(outcome, LinkOutcome::Success { status, body: actual }
                if status.as_u16() == code && actual == body)
            );
        }
        peer.enqueue_response(403, body.to_vec());
        assert!(matches!(
            session
                .capability()
                .import_start("imports/item", "20261111_120000")
                .await,
            LinkOutcome::Forbidden
        ));
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn import_start_confines_route_and_bounds_response() {
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, vec![b'x'; MAX_IMPORT_RESPONSE_BYTES + 1]);
        let (_temp, session) = start_keyless_peer_session(&peer).await;
        assert!(matches!(
            session
                .capability()
                .import_start("../../ignored-as-url", "20261111_120000")
                .await,
            LinkOutcome::TransportUnavailable
        ));
        peer.wait_for_requests(1).await;
        let requests = peer.requests();
        assert_eq!(requests[0].path, "/app/import/api/start");
        let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
        assert_eq!(body["path"], "../../ignored-as-url");
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn large_upload_staging_is_credit_bounded() {
        let peer = PrivateLinkPeer::start().await;
        peer.hold_request_credit();
        peer.enqueue_response(200, b"{}".to_vec());
        let (_temp, session) = start_keyless_peer_session(&peer).await;
        let body = vec![b'x'; spl_core::mux::INITIAL_WINDOW * 2 + 1];
        let form = reqwest::multipart::Form::new()
            .part("files", reqwest::multipart::Part::bytes(body.clone()));
        let upload = tokio::spawn({
            let capability = session.capability();
            let payload_len = body.len() as u64;
            async move { capability.ingest(form, payload_len).await }
        });
        peer.wait_for_request_staged_at_least(spl_core::mux::INITIAL_WINDOW)
            .await;
        assert_eq!(peer.max_request_staged(), spl_core::mux::INITIAL_WINDOW);
        assert!(!upload.is_finished());
        peer.release_request_credit();
        assert!(matches!(upload.await.unwrap(), LinkOutcome::Success { .. }));
        peer.wait_for_requests(1).await;
        let request = &peer.requests()[0];
        assert!(
            request
                .body
                .windows(body.len())
                .any(|window| window == body)
        );
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn chunked_rejection_releases_staging_and_allows_small_request() {
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, br#"{"items":[],"total":0}"#.to_vec());
        let (_temp, session, capability_cookie) = session_with_capability(&peer).await;
        let port = session.handle.port();
        let response = raw_local_request(
            port,
            format!(
                "POST /ingest HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: solstone_linux_cap={capability_cookie}\r\nTransfer-Encoding: chunked\r\n\r\n4\r\ndata\r\n0\r\n\r\n"
            ),
        )
        .await;
        assert!(response.starts_with(b"HTTP/1.1 400"));
        assert!(matches!(
            session.capability().segments_day("20260101", None).await,
            LinkOutcome::Success { .. }
        ));
        assert_eq!(peer.requests().len(), 1);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn declared_over_limit_is_local_413_before_carrier() {
        let peer = PrivateLinkPeer::start().await;
        let (_temp, session, capability) = session_with_capability(&peer).await;
        let port = session.handle.port();
        let response = raw_local_request(
            port,
            format!(
                "POST /ingest HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: solstone_linux_cap={capability}\r\nContent-Length: {}\r\n\r\n",
                MAX_REQUEST_BODY_BYTES + 1
            ),
        )
        .await;
        assert!(response.starts_with(b"HTTP/1.1 413"));
        assert_eq!(peer.accepted_carriers(), 0);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn absent_content_length_with_trailing_bytes_dials_but_forwards_empty_body() {
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, b"{}".to_vec());
        let (_temp, session, capability) = session_with_capability(&peer).await;
        let port = session.handle.port();
        let response = raw_local_request(
            port,
            format!(
                "POST /ingest HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: solstone_linux_cap={capability}\r\n{ROUTE_CLASS_MARKER_HEADER_NAME}: {INGEST_V3_ROUTE_CLASS}\r\n\r\ntrailing"
            ),
        )
        .await;
        assert!(response.starts_with(b"HTTP/1.1 200"));
        let requests = peer.requests();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].body.is_empty());
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn loopback_client_does_not_follow_upstream_redirects() {
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(302, Vec::new());
        peer.enqueue_response(302, Vec::new());
        peer.enqueue_response(302, Vec::new());
        let (_temp, session) = start_keyless_peer_session(&peer).await;
        let capability = session.capability();

        let response = session
            .request(Method::GET, "/redirect")
            .unwrap()
            .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FOUND);

        let put_res = capability
            .clients_self_put(b"{}".to_vec(), Duration::from_secs(5))
            .await;
        assert!(matches!(
            put_res,
            LinkOutcome::Success {
                status: StatusCode::FOUND,
                ..
            }
        ));

        let get_res = capability.relay_access_get(Duration::from_secs(5)).await;
        assert!(matches!(
            get_res,
            LinkOutcome::Success {
                status: StatusCode::FOUND,
                ..
            }
        ));

        assert_eq!(peer.requests().len(), 3);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn paired_peer_resumes_large_response_after_window_credit() {
        let peer = PrivateLinkPeer::start().await;
        let body = vec![b'x'; spl_core::mux::INITIAL_WINDOW + 131_072];
        peer.enqueue_response(200, body.clone());
        let (_temp, session) = start_keyless_peer_session(&peer).await;
        let received = session
            .request(Method::GET, "/large")
            .unwrap()
            .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS)
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        assert_eq!(received.as_ref(), body);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[test]
    fn loopback_client_ignores_proxy_environment() {
        let trap = TcpListener::bind("127.0.0.1:0").unwrap();
        trap.set_nonblocking(true).unwrap();
        let proxy = format!("http://{}", trap.local_addr().unwrap());
        let child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "private_link::tests::loopback_client_ignores_proxy_environment_child",
                "--ignored",
                "--nocapture",
            ])
            .env("SOLSTONE_PROXY_TEST_CHILD", "1")
            .env("HTTP_PROXY", &proxy)
            .env("HTTPS_PROXY", &proxy)
            .env("ALL_PROXY", &proxy)
            .env("http_proxy", &proxy)
            .env("https_proxy", &proxy)
            .env("all_proxy", &proxy)
            .status()
            .unwrap();
        assert!(child.success());
        assert!(matches!(trap.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
    }

    #[tokio::test]
    #[ignore = "executed in a child with isolated proxy environment"]
    async fn loopback_client_ignores_proxy_environment_child() {
        assert_eq!(
            std::env::var("SOLSTONE_PROXY_TEST_CHILD").as_deref(),
            Ok("1")
        );
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, b"{}".to_vec());
        peer.enqueue_response(200, b"{}".to_vec());
        peer.enqueue_response(200, b"{}".to_vec());
        let (_temp, session) = start_keyless_peer_session(&peer).await;
        let capability = session.capability();

        assert_eq!(
            session
                .request(Method::GET, "/proxy-proof")
                .unwrap()
                .header(ROUTE_CLASS_MARKER_HEADER_NAME, INGEST_V3_ROUTE_CLASS)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        let put_res = capability
            .clients_self_put(b"{}".to_vec(), Duration::from_secs(5))
            .await;
        assert!(matches!(
            put_res,
            LinkOutcome::Success {
                status: StatusCode::OK,
                ..
            }
        ));

        let get_res = capability.relay_access_get(Duration::from_secs(5)).await;
        assert!(matches!(
            get_res,
            LinkOutcome::Success {
                status: StatusCode::OK,
                ..
            }
        ));

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn sanitation_precedes_pairer_bridge_carrier_and_peer() {
        let temp = tempfile::tempdir().unwrap();
        let traps = LegacyNetworkTraps::bind();
        let peer = PrivateLinkPeer::start().await;
        fs::write(
            temp.path().join("config.json"),
            format!(
                r#"{{"server_url":"{}","key":"secret","stream":"stream"}}"#,
                traps.configured_origin()
            ),
        )
        .unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let pairer = SanitizedConfigPairer {
            calls: calls.clone(),
            result: peer.credential(),
        };
        let mark = mark_for_cred(&peer.credential());
        setup_with_pairer_and_mark(
            &pairer,
            temp.path(),
            &temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
        )
        .await
        .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let config_path = temp.path().join("config.json");
        let sanitized_setup: serde_json::Value =
            serde_json::from_slice(&fs::read(&config_path).unwrap()).unwrap();
        assert!(sanitized_setup.get("server_url").is_none());
        assert!(sanitized_setup.get("key").is_none());

        let mut reacquired: serde_json::Value =
            serde_json::from_slice(&fs::read(&config_path).unwrap()).unwrap();
        reacquired["server_url"] = serde_json::json!(traps.configured_origin());
        reacquired["key"] = serde_json::json!("reintroduced");
        fs::write(&config_path, serde_json::to_vec(&reacquired).unwrap()).unwrap();

        peer.enqueue_response(200, br#"{"items":[],"total":0}"#.to_vec());
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let sanitized: serde_json::Value =
            serde_json::from_slice(&fs::read(&config_path).unwrap()).unwrap();
        assert!(sanitized.get("server_url").is_none());
        assert!(sanitized.get("key").is_none());
        assert!(matches!(
            session.capability().segments_day("20260101", None).await,
            LinkOutcome::Success { .. }
        ));
        assert_eq!(peer.accepted_carriers(), 1);
        assert_eq!(peer.requests().len(), 1);
        traps.assert_zero_connections();
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    struct LegacyNetworkTraps {
        configured: TcpListener,
        default: Option<TcpListener>,
    }

    impl LegacyNetworkTraps {
        fn bind() -> Self {
            let configured = TcpListener::bind("127.0.0.1:0").unwrap();
            configured.set_nonblocking(true).unwrap();
            let default = TcpListener::bind("127.0.0.1:5015").ok();
            if let Some(default) = &default {
                default.set_nonblocking(true).unwrap();
            } else {
                eprintln!(
                    "criterion 12 note: opportunistic default-listener trap did not execute because the address is already in use"
                );
            }
            Self {
                configured,
                default,
            }
        }

        fn configured_origin(&self) -> String {
            format!("http://{}", self.configured.local_addr().unwrap())
        }

        fn assert_zero_connections(&self) {
            let listeners = std::iter::once(&self.configured).chain(self.default.iter());
            for listener in listeners {
                assert!(matches!(
                    listener.accept(),
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock
                ));
            }
        }
    }

    #[tokio::test]
    async fn migration_never_contacts_legacy_origin_or_default_listener() {
        let traps = LegacyNetworkTraps::bind();
        let temp = tempfile::tempdir().unwrap();
        fs::write(
            temp.path().join("config.json"),
            format!(
                r#"{{"server_url":"{}","key":"secret","stream":"stream"}}"#,
                traps.configured_origin()
            ),
        )
        .unwrap();
        let peer = PrivateLinkPeer::start().await;
        let session = start_private_link_session(temp.path(), peer.credential(), "ignored")
            .await
            .unwrap();
        traps.assert_zero_connections();
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn already_sanitized_and_reacquired_authority_are_sanitized_before_transport() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let first = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        first.shutdown().await.unwrap();
        let path = temp.path().join("config.json");
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        value["server_url"] = serde_json::json!("http://127.0.0.1:9");
        value["key"] = serde_json::json!("reintroduced");
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let second = start_private_link_session(temp.path(), peer.credential(), "ignored")
            .await
            .unwrap();
        let rewritten: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(rewritten.get("server_url").is_none());
        assert!(rewritten.get("key").is_none());
        assert_eq!(rewritten["stream"], "stream");
        second.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[test]
    fn token_hook_returns_only_after_directory_sync_and_reload_sees_refresh() {
        let temp = tempfile::tempdir().unwrap();
        persist_credential(temp.path(), &credential()).unwrap();
        let stages = Arc::new(Mutex::new(Vec::new()));
        let (_state, hook) = TokenPersistence::new(
            temp.path().to_path_buf(),
            credential(),
            Arc::new(RecordingFault {
                stages: stages.clone(),
                fail: None,
            }),
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        );
        hook("refreshed-token", 456);
        assert_eq!(
            *stages.lock().unwrap(),
            [
                DurableWriteStage::Create,
                DurableWriteStage::Write,
                DurableWriteStage::Fsync,
                DurableWriteStage::Rename,
                DurableWriteStage::DirSync,
            ]
        );
        let loaded = load_credential(temp.path()).unwrap().unwrap();
        assert_eq!(loaded.device_token.as_deref(), Some("refreshed-token"));
        assert_eq!(loaded.device_token_expires_at, Some(456));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn concurrent_direct_and_relay_dials_wait_for_blocking_token_hook() {
        let (_stages, completion_order) = blocking_admission_observation().await;
        assert_eq!(completion_order, ["relay", "direct"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn no_carrier_escapes_before_token_directory_sync() {
        let (stages, completion_order) = blocking_admission_observation().await;
        assert_eq!(
            stages,
            [
                DurableWriteStage::Create,
                DurableWriteStage::Write,
                DurableWriteStage::Fsync,
                DurableWriteStage::Rename,
                DurableWriteStage::DirSync,
            ]
        );
        assert_eq!(completion_order, ["relay", "direct"]);
    }

    async fn assert_token_failure(stage: DurableWriteStage) {
        let temp = tempfile::tempdir().unwrap();
        let prior = credential();
        persist_credential(temp.path(), &prior).unwrap();
        let prior_bytes = fs::read(temp.path().join(CREDENTIALS_FILENAME)).unwrap();
        let peer = PrivateLinkPeer::start().await;
        let session = start_private_link_session_inner(
            temp.path(),
            peer.credential(),
            "stream",
            SessionStartOptions {
                persistence_fault: Arc::new(RecordingFault {
                    stages: Arc::new(Mutex::new(Vec::new())),
                    fail: Some(stage),
                }),
                ..SessionStartOptions::default()
            },
        )
        .await
        .unwrap();
        session.token_persistence.persist("failed-refresh", 999);
        let facts = session.opener.facts.snapshot();
        assert!(facts.token_persistence_failure);
        assert!(!facts.transport_unavailable);
        session.opener.facts.publish(LinkFact::TransportUnavailable);
        assert!(session.opener.dial_carrier().await.is_ok());
        assert!(!session.opener.facts.snapshot().transport_unavailable);
        assert_eq!(peer.accepted_carriers(), 1);
        assert_eq!(
            fs::read(temp.path().join(CREDENTIALS_FILENAME)).unwrap(),
            prior_bytes
        );
        assert!(matches!(
            session.shutdown().await,
            Err(PrivateStateError::TokenPersistenceFailed)
        ));
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn token_write_failure_drops_carrier_and_latches() {
        assert_token_failure(DurableWriteStage::Write).await;
    }

    #[tokio::test]
    async fn token_fsync_failure_drops_carrier_and_latches() {
        assert_token_failure(DurableWriteStage::Fsync).await;
    }

    #[tokio::test]
    async fn owner_shutdown_joins_bridge_and_closes_listener() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let address = owner.loopback_addr();
        assert!(tokio::net::TcpStream::connect(address).await.is_ok());
        owner.shutdown().await.unwrap();
        assert!(tokio::net::TcpStream::connect(address).await.is_err());
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn abrupt_owner_loss_clears_live_proofs_and_publishes_transport_loss() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let facts = owner.capability().facts();
        assert!(facts.snapshot().listener_ready);
        drop(owner);
        assert_eq!(
            facts.snapshot(),
            LinkFactState {
                transport_unavailable: true,
                ..Default::default()
            }
        );
        peer.shutdown().await;
    }

    #[test]
    fn owner_generation_reset_clears_every_published_fact() {
        let facts = LinkFacts::default();
        for fact in [
            LinkFact::PairingRequired,
            LinkFact::PrivateStateInvalid,
            LinkFact::ConfigSanitationFailed,
            LinkFact::ListenerReady,
            LinkFact::CarrierProven,
            LinkFact::ObserverRegistered,
            LinkFact::TransportUnavailable,
            LinkFact::TerminalRevocation,
            LinkFact::TokenPersistenceFailure,
        ] {
            facts.publish(fact);
        }
        facts.begin_owner_generation();
        assert_eq!(facts.snapshot(), LinkFactState::default());
    }

    #[test]
    fn open_journal_epoch_matrix_never_retargets_stale_capabilities() {
        let access = OpenJournalAccess::default();
        assert!(!access.available());
        assert!(access.open().is_err());

        let (first_target, first) = open_journal_fixture("first-private-target");
        access.install(first.clone());
        assert!(access.available());
        let calls = Arc::new(Mutex::new(Vec::new()));
        first
            .open_with({
                let calls = Arc::clone(&calls);
                move |target| {
                    calls.lock().unwrap().push(target.to_owned());
                    Ok(())
                }
            })
            .unwrap();

        first.close();
        assert!(!access.available());
        assert!(first.open_with(|_| panic!("closed target opened")).is_err());
        access.clear(&first);
        drop(first_target);
        assert!(
            first
                .open_with(|_| panic!("dropped target opened"))
                .is_err()
        );

        let (replacement_target, replacement) = open_journal_fixture("replacement-private-target");
        access.install(replacement.clone());
        access.clear(&first);
        assert!(access.available());
        assert!(
            first
                .open_with(|_| panic!("stale clone retargeted"))
                .is_err()
        );
        replacement
            .open_with({
                let calls = Arc::clone(&calls);
                move |target| {
                    calls.lock().unwrap().push(target.to_owned());
                    Ok(())
                }
            })
            .unwrap();
        assert_eq!(
            *calls.lock().unwrap(),
            ["first-private-target", "replacement-private-target"]
        );
        drop(replacement_target);
        assert!(!access.available());
    }

    #[test]
    fn tile_record_refusal_rechecks_the_view_before_browser_fallback() {
        let (_target, capability) = open_journal_fixture("private-target");
        for (live, retire) in [(false, false), (true, true), (true, false)] {
            let current = std::cell::Cell::new(live);
            let mut viewed = false;
            let mut browsed = false;
            let result = capability.open_guarded(
                "/app/transcripts/20261206",
                None,
                || current.get(),
                |_, _, _, _| {
                    viewed = true;
                    current.set(!retire);
                    Err(io::Error::other("viewer refused"))
                },
                |_| {
                    browsed = true;
                    Ok(())
                },
            );
            assert_eq!(viewed, live);
            assert_eq!(browsed, live && !retire);
            assert_eq!(result.is_ok(), browsed);
        }
    }

    #[test]
    fn open_journal_open_and_shutdown_linearize_on_one_gate() {
        let (_target, capability) = open_journal_fixture("private-target");
        let calls = Arc::new(AtomicUsize::new(0));
        let entered = Arc::new(std::sync::Barrier::new(2));
        let release = Arc::new(std::sync::Barrier::new(2));
        let opener = {
            let capability = capability.clone();
            let calls = Arc::clone(&calls);
            let entered = Arc::clone(&entered);
            let release = Arc::clone(&release);
            std::thread::spawn(move || {
                capability.open_with(|_| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    entered.wait();
                    release.wait();
                    Ok(())
                })
            })
        };
        entered.wait();
        let closer = {
            let capability = capability.clone();
            std::thread::spawn(move || capability.close())
        };
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        release.wait();
        assert!(opener.join().unwrap().is_ok());
        closer.join().unwrap();
        assert!(capability.open_with(|_| panic!("post-close open")).is_err());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn opener_panic_poison_closes_capability_fail_closed() {
        let (_target, capability) = open_journal_fixture("private-target");
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe({
            let capability = capability.clone();
            move || {
                let _ = capability.open_with(|_| -> Result<(), ()> {
                    panic!("injected opener panic");
                });
            }
        }));
        assert!(panic.is_err());
        assert!(!capability.available());
        let calls = AtomicUsize::new(0);
        assert!(
            capability
                .open_with(|_| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .is_err()
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        capability.close();
        assert!(!capability.available());
    }

    #[test]
    fn open_journal_debug_is_always_redacted() {
        let (_target, capability) =
            open_journal_fixture("http://127.0.0.1:49152/_bridge/bootstrap?token=one-time-secret");
        assert_eq!(
            format!("{capability:?}"),
            "OpenJournalCapability(<redacted>)"
        );
    }

    #[test]
    fn open_journal_secrets_never_enter_owner_or_serialized_surfaces_at_any_epoch() {
        let secrets = [
            "http://127.0.0.1:49152/_bridge/bootstrap?token=browser-token-sentinel",
            "browser-token-sentinel",
            "49152",
            "capability-cookie-sentinel",
            "credential-sentinel",
            "observer-key-sentinel",
            "relay-token-sentinel",
        ];
        let access = OpenJournalAccess::default();
        let before = format!("available={}", access.available());
        let (_target, capability) = open_journal_fixture(secrets[0]);
        access.install(capability.clone());
        let live = format!("{capability:?};available={}", access.available());
        capability.close();
        let after = format!("{capability:?};available={}", access.available());

        let temp = tempfile::tempdir().unwrap();
        let config = crate::config::Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            ..Default::default()
        };
        let config_json = serde_json::to_string(&config).unwrap();
        let facts = SyncFacts {
            link_epoch: Some(ProcessEpoch::for_test(4)),
            ..Default::default()
        };
        save_facts(temp.path(), &facts).unwrap();
        let state_json = fs::read_to_string(temp.path().join("sync_health.json")).unwrap();
        let health = crate::sync_health::derive_health(&facts, 0.0, 600.0);
        let clipboard = crate::clipboard::agent_instructions(
            &config.config_path().display().to_string(),
            &config.captures_dir().display().to_string(),
        );
        let introspection = include_str!("../testdata/introspection/observer1.xml").to_owned();
        let unavailable = crate::desktop_component::DesktopComponent::new(config)
            .perform_desktop_command(crate::tray::TrayCommand::OpenJournal)
            .unwrap_err();
        let outputs = [
            before,
            live,
            after,
            config_json,
            state_json,
            health.cli,
            health.doctor_detail,
            health.dbus,
            clipboard,
            introspection,
            unavailable,
        ];
        for output in outputs {
            for secret in secrets {
                assert!(
                    !output.contains(secret),
                    "owner or serialized surface disclosed a private Open Journal value"
                );
            }
        }
    }

    #[tokio::test]
    async fn every_open_issues_a_fresh_link_and_shutdown_never_retargets_it() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let capability = owner.open_journal_capability();
        let mut links = Vec::new();
        for _ in 0..2 {
            capability
                .open_with(|url| {
                    links.push(url.to_owned());
                    Ok(())
                })
                .unwrap();
        }
        assert_ne!(links[0], links[1]);
        assert!(
            links
                .iter()
                .all(|url| url.contains("/_bridge/bootstrap?token=") && !url.contains("cap="))
        );
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .unwrap();
        for link in &links {
            assert_eq!(
                client.get(link).send().await.unwrap().status(),
                StatusCode::FOUND
            );
            assert_eq!(
                client.get(link).send().await.unwrap().status(),
                StatusCode::FORBIDDEN
            );
        }
        let origin = owner.session.as_ref().unwrap().origin.clone();
        let cookie = owner
            .session
            .as_ref()
            .unwrap()
            .handle
            .capability_cookie()
            .unwrap();
        let cap = cookie.split_once('=').unwrap().1.split(';').next().unwrap();
        assert_eq!(
            client
                .get(
                    origin
                        .join(&format!("/_bridge/bootstrap?cap={cap}"))
                        .unwrap()
                )
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        owner.shutdown().await.unwrap();
        assert!(
            capability
                .open_with(|_| panic!("stale issuer opened"))
                .is_err()
        );
        let replacement = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        assert!(
            capability
                .open_with(|_| panic!("stale issuer retargeted"))
                .is_err()
        );
        let mut replacement_link = String::new();
        replacement
            .open_journal_capability()
            .open_with(|url| {
                replacement_link = url.to_owned();
                Ok(())
            })
            .unwrap();
        assert!(!links.contains(&replacement_link));
        replacement.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn owner_shutdown_closes_active_bridge_stream() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, br#"{"items":[],"total":0}"#.to_vec());
        let response_gate = Arc::new(AtomicBool::new(false));
        peer.gate_queued_response_nonblocking(0, response_gate);
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let request = tokio::spawn({
            let capability = owner.capability();
            async move { capability.segments_day("20260101", None).await }
        });
        peer.wait_for_requests(1).await;
        assert!(!request.is_finished());
        tokio::time::timeout(Duration::from_secs(1), owner.shutdown())
            .await
            .expect("shutdown must close active bridge streams")
            .unwrap();
        assert!(matches!(
            request.await.unwrap(),
            LinkOutcome::TransportUnavailable
        ));
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn refreshed_relay_token_is_durable_before_owner_shutdown_returns() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let relay_origin = format!("http://{}", listener.local_addr().unwrap());
        let paired_inst = peer.credential().instance_id;
        let exp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            + 3600;
        let expires_at_str =
            crate::local_time::utc_seconds(jiff::Timestamp::from_second(exp).unwrap());
        let refreshed = test_jwt_for_instance(&paired_inst, exp);
        let relay_refreshed = refreshed.clone();
        let relay_expires_at = expires_at_str.clone();
        let relay = tokio::spawn(async move {
            let (mut refresh, _) = listener.accept().await.unwrap();
            let request = read_http_head(&mut refresh).await;
            assert!(
                request.starts_with(b"POST /token/refresh HTTP/1.1"),
                "{}",
                String::from_utf8_lossy(&request)
            );
            let body = serde_json::json!({
                "protocol_version": 2,
                "device_token": relay_refreshed,
                "expires_at": relay_expires_at,
            })
            .to_string();
            refresh
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
            let (mut dial, _) = listener.accept().await.unwrap();
            let _ = read_http_head(&mut dial).await;
            dial.write_all(
                b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        });
        let invitation_origin = relay_origin.replacen("http://", "https://", 1);
        let relay_pair_link = relay_pair_link_for(&invitation_origin);
        let mut paired = peer.credential();
        paired.local_endpoints = Some(serde_json::json!([{"ip":"127.0.0.1","port":7657}]));
        paired.relay_origin = Some(invitation_origin);
        paired.device_token = Some(test_jwt_for_instance(&paired_inst, 1));
        paired.device_token_expires_at = Some(1);
        let mark = mark_for_cred(&paired);
        setup_with_pairer_and_mark(
            &FakePairer {
                calls: Arc::new(AtomicUsize::new(0)),
                result: Some(paired),
            },
            temp.path(),
            &temp.path().join("state"),
            "device",
            Some(&mark),
            Cursor::new(relay_pair_link.as_bytes()),
        )
        .await
        .unwrap();
        use_loopback_fixture(temp.path(), relay_origin);
        let credential = load_credential(temp.path()).unwrap().unwrap();
        assert!(credential.endpoints.is_empty());
        assert!(credential.local_endpoints.is_none());
        let owner = start_private_link_owner(temp.path(), credential, "stream")
            .await
            .unwrap();
        assert!(matches!(
            owner.capability().system_status().await,
            Err(LinkOutcome::Success { .. })
        ));
        relay.await.unwrap();
        let persisted = load_credential(temp.path()).unwrap().unwrap();
        assert_eq!(persisted.device_token.as_deref(), Some(refreshed.as_str()));
        assert!(persisted.endpoints.is_empty());
        assert!(persisted.local_endpoints.is_none());
        owner.shutdown().await.unwrap();
        let persisted_after_shutdown = load_credential(temp.path()).unwrap().unwrap();
        assert_eq!(
            persisted_after_shutdown.device_token.as_deref(),
            Some(refreshed.as_str())
        );
        assert!(persisted_after_shutdown.endpoints.is_empty());
        assert!(persisted_after_shutdown.local_endpoints.is_none());
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn executed_session_surfaces_do_not_disclose_secrets() {
        let peer = PrivateLinkPeer::start().await;
        let mut paired = peer.credential();
        let client_key = paired.client_key_pem.clone();
        let key_interior = client_key
            .lines()
            .find(|line| !line.starts_with('-'))
            .unwrap()
            .to_owned();
        let device_token = "device-token-sentinel";
        paired.device_token = Some(device_token.into());
        let temp = tempfile::tempdir().unwrap();
        let capability = Arc::new(Mutex::new(None));
        let session = start_private_link_session_inner(
            temp.path(),
            paired,
            "stream",
            SessionStartOptions {
                test_capture: SessionTestCapture {
                    capability: Some(capability.clone()),
                },
                ..SessionStartOptions::default()
            },
        )
        .await
        .unwrap();
        let capability = capability.lock().unwrap().clone().unwrap();
        let request_debug = format!(
            "{:?}",
            session
                .request(Method::GET, "/safe")
                .unwrap()
                .build()
                .unwrap()
        );
        let error = session.request(Method::GET, "/%252e%252e").unwrap_err();
        let outputs = [
            request_debug,
            format!("{error}"),
            format!("{error:?}"),
            format!("{:?}", session.shutdown().await),
        ];
        for output in outputs {
            for secret in [
                capability.as_str(),
                device_token,
                client_key.as_str(),
                key_interior.as_str(),
            ] {
                assert!(!output.contains(secret));
            }
        }
        peer.shutdown().await;
    }

    #[test]
    fn private_link_types_enforce_authority_and_ownership_boundaries() {
        use core::marker::PhantomData;

        struct DebugProbe<T>(PhantomData<T>);
        trait DebugFallback {
            fn probe(&self) -> bool {
                false
            }
        }
        impl<T> DebugFallback for DebugProbe<T> {}
        impl<T: fmt::Debug> DebugProbe<T> {
            fn probe(&self) -> bool {
                true
            }
        }

        struct CloneProbe<T>(PhantomData<T>);
        trait CloneFallback {
            fn probe(&self) -> bool {
                false
            }
        }
        impl<T> CloneFallback for CloneProbe<T> {}
        impl<T: Clone> CloneProbe<T> {
            fn probe(&self) -> bool {
                true
            }
        }

        struct SerializeProbe<T>(PhantomData<T>);
        trait SerializeFallback {
            fn probe(&self) -> bool {
                false
            }
        }
        impl<T> SerializeFallback for SerializeProbe<T> {}
        impl<T: Serialize> SerializeProbe<T> {
            fn probe(&self) -> bool {
                true
            }
        }

        assert!(DebugProbe::<String>(PhantomData).probe());
        assert!(CloneProbe::<String>(PhantomData).probe());
        assert!(SerializeProbe::<String>(PhantomData).probe());
        assert!(!DebugProbe::<PrivateLinkSession>(PhantomData).probe());
        assert!(!CloneProbe::<PrivateLinkSession>(PhantomData).probe());
        assert!(!SerializeProbe::<PrivateLinkSession>(PhantomData).probe());
        assert!(!DebugProbe::<PrivateLinkCapability>(PhantomData).probe());
        assert!(CloneProbe::<PrivateLinkCapability>(PhantomData).probe());
        assert!(!SerializeProbe::<PrivateLinkCapability>(PhantomData).probe());
        assert!(!DebugProbe::<PrivateLinkOwner>(PhantomData).probe());
        assert!(!CloneProbe::<PrivateLinkOwner>(PhantomData).probe());
        assert!(!SerializeProbe::<PrivateLinkOwner>(PhantomData).probe());
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn status_readers_observe_only_valid_replies() {
        use crate::shared_sources::Advertisement::{Available, Unsupported};
        use crate::tiles::Availability;

        async fn check<T: std::fmt::Debug + PartialEq>(
            read: impl AsyncFn(&PrivateLinkCapability) -> Result<T, LinkOutcome>,
            populated: T,
            omitted: T,
            malformed: Result<T, LinkOutcome>,
        ) {
            let peer = PrivateLinkPeer::start().await;
            let (_temp, session) = start_keyless_peer_session(&peer).await;
            let cap = session.capability();
            let serial = cap.sources_advertisement().0;
            peer.set_route(
                SYSTEM_STATUS_PATH,
                200,
                br#"{
                "version":{"current":"2.1"},
                "capabilities":["shared_sources","tiles","dashboard_window"],
                "sources_rev":"a","tiles_pins_rev":"b"
            }"#
                .to_vec(),
            );
            assert_eq!(read(&cap).await, Ok(populated));
            let sources = (serial + 1, Available(Some("a".into())));
            assert_eq!(cap.sources_advertisement(), sources);
            let cached = cap.fresh_tiles_status(Duration::MAX).unwrap();
            assert_eq!(cached.availability, Availability::On { rev: "b".into() });
            assert!(cap.tiles_offered());
            assert_eq!(cap.numbered_views(), Some(true));

            peer.set_route(SYSTEM_STATUS_PATH, 200, b"{".to_vec());
            assert_eq!(read(&cap).await, malformed);
            assert_eq!(
                cap.request_tiles_status().await.unwrap().availability,
                Availability::Unreadable
            );
            for (code, error) in [
                (403, LinkOutcome::Forbidden),
                (
                    404,
                    LinkOutcome::LocalRejected {
                        status: StatusCode::NOT_FOUND,
                    },
                ),
            ] {
                peer.set_route(SYSTEM_STATUS_PATH, code, b"{}".to_vec());
                assert_eq!(read(&cap).await, Err(error));
                assert_eq!(cap.request_tiles_status().await, None);
            }
            assert_eq!(cap.sources_advertisement(), sources);
            assert_eq!(cap.fresh_tiles_status(Duration::MAX), Some(cached));

            peer.set_route(SYSTEM_STATUS_PATH, 200, b"{}".to_vec());
            assert_eq!(read(&cap).await, Ok(omitted));
            assert_eq!(cap.sources_advertisement(), (serial + 2, Unsupported));
            assert_eq!(cap.numbered_views(), Some(true));
            assert!(cap.explicit_tiles_off());
            assert!(!cap.tiles_offered());
            peer.set_route(
                SYSTEM_STATUS_PATH,
                200,
                br#"{"capabilities":["shared_sources"]}"#.to_vec(),
            );
            cap.request_tiles_status().await.unwrap();
            assert_eq!(cap.sources_advertisement(), (serial + 3, Available(None)));
            assert_eq!(cap.numbered_views(), Some(false));
            session.shutdown().await.unwrap();
            peer.shutdown().await;
        }

        let capabilities = vec![
            "shared_sources".into(),
            "tiles".into(),
            "dashboard_window".into(),
        ];
        let version = Some("2.1".to_owned());
        check(
            PrivateLinkCapability::system_capabilities,
            capabilities.clone(),
            vec![],
            Err(LinkOutcome::Success {
                status: StatusCode::OK,
                body: vec![],
            }),
        )
        .await;
        check(
            PrivateLinkCapability::system_status_info,
            SystemStatusInfo {
                version: version.clone(),
                capabilities,
            },
            SystemStatusInfo::default(),
            Ok(SystemStatusInfo::default()),
        )
        .await;
        check(
            async |cap| cap.system_status_optional(SYSTEM_STATUS_TIMEOUT).await,
            version,
            None,
            Ok(None),
        )
        .await;
    }

    #[cfg(feature = "full-tests")]
    #[test]
    fn metadata_rename_rechecks_association_and_marks_only_the_sampled_dial() {
        use crate::sync_health::{load_paired_journal_version, save_paired_journal_version};

        struct Redial {
            facts: LinkFacts,
            replace: bool,
        }
        impl DurableWriteFault for Redial {
            fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
                if stage == DurableWriteStage::Rename {
                    if self.replace {
                        self.facts.begin_owner_generation();
                    }
                    self.facts.publish_with_generation(
                        LinkFact::CarrierProven,
                        if self.replace { 1 } else { 2 },
                    );
                }
                Ok(())
            }
        }

        for replace in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let facts = LinkFacts::default();
            facts.publish_with_generation(LinkFact::CarrierProven, 1);
            let writer = OrderedCredentialWriter::new(
                dir.path().to_owned(),
                credential(),
                Arc::new(Redial {
                    facts: facts.clone(),
                    replace,
                }),
                Arc::new(AtomicBool::new(false)),
                facts.clone(),
            );
            save_paired_journal_version(dir.path(), "other", "2.0", None).unwrap();
            let attempt =
                writer.metadata_attempt(tokio::time::Instant::now() + Duration::from_secs(5));
            let saved = writer.publish_metadata(
                &attempt.lease,
                facts.association_epoch(),
                dir.path(),
                "1.0",
                None,
                false,
            );
            assert!(!facts.snapshot().journal_version_observed);
            let record = load_paired_journal_version(dir.path()).unwrap();
            if replace {
                assert!(saved.is_err());
                assert_eq!(record.identity_key, "other");
                assert_eq!(record.version, "2.0");
            } else {
                saved.unwrap();
                assert_eq!(record.identity_key, writer.identity_key());
                assert_eq!(record.version, "1.0");
            }
        }
    }

    #[tokio::test]
    async fn system_status_success_and_failures() {
        use serde_json::json;

        let server = crate::test_support::LinkedMockServer::new(vec![
            (200, json!({"version": {"current": "1.4.0"}})),
            (200, json!({"version": {"current": "2.0.0-beta+build.3"}})),
            (200, json!({"version": {"current": ""}})),
            (200, json!({"version": {}})),
            (200, json!({"invalid": "json-shape"})),
            (500, json!({"error": "internal"})),
        ])
        .await;
        let cap = server.capability();

        assert_eq!(cap.system_status().await, Ok(Some("1.4.0".to_string())));
        assert_eq!(
            cap.system_status().await,
            Ok(Some("2.0.0-beta+build.3".to_string()))
        );
        assert_eq!(cap.system_status().await, Ok(None));
        assert_eq!(cap.system_status().await, Ok(None));
        assert_eq!(cap.system_status().await, Ok(None));
        assert!(matches!(
            cap.system_status().await,
            Err(LinkOutcome::Success { status, .. }) if status == StatusCode::INTERNAL_SERVER_ERROR
        ));
    }

    #[test]
    fn sanitize_journal_version_rules() {
        assert_eq!(sanitize_journal_version("1.4.0"), Some("1.4.0".to_string()));
        assert_eq!(
            sanitize_journal_version("2.0.0-beta+build.3"),
            Some("2.0.0-beta+build.3".to_string())
        );
        assert_eq!(
            sanitize_journal_version("v1.2.3_rc1~patch"),
            Some("v1.2.3_rc1~patch".to_string())
        );
        assert_eq!(sanitize_journal_version(""), None);
        assert_eq!(sanitize_journal_version(&"a".repeat(65)), None);
        assert_eq!(sanitize_journal_version("1.4.0\n"), None);
        assert_eq!(sanitize_journal_version("1.4.0\r"), None);
        assert_eq!(sanitize_journal_version("1.4.0\x1b[31m"), None);
        assert_eq!(sanitize_journal_version("1.4.0\0"), None);
        assert_eq!(sanitize_journal_version("1.4.0 2.0"), None);
    }

    #[test]
    fn postrename_clear_keeps_retry_until_directory_sync_succeeds() {
        struct FailOnce(std::sync::atomic::AtomicBool);
        impl DurableWriteFault for FailOnce {
            fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
                if stage == DurableWriteStage::DirSync && self.0.swap(false, Ordering::SeqCst) {
                    return Err(io::Error::other("injected directory sync failure"));
                }
                Ok(())
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let credential = Credential {
            relay_origin: Some("https://relay.example.com".to_owned()),
            device_token: Some("old-token".to_owned()),
            ..credential()
        };
        persist_credential(temp.path(), &credential).unwrap();
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_owned(),
            credential,
            Arc::new(FailOnce(AtomicBool::new(true))),
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let opener = PrivateLinkOpener::new(
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        );
        assert!(
            writer
                .commit_optional_clear(
                    &opener,
                    writer.pairing_id(),
                    writer.access_mutation_generation(),
                    opener.relay_incarnation()
                )
                .is_err()
        );
        assert!(
            load_credential(temp.path())
                .unwrap()
                .unwrap()
                .device_token
                .is_none()
        );
        assert!(
            writer.durable_clear_pending.lock().unwrap().is_some(),
            "visible cleared bytes do not prove directory durability"
        );
        assert_eq!(
            writer.retry_durable_reconciliation_if_pending(&opener),
            Ok(true)
        );
        assert!(writer.durable_clear_pending.lock().unwrap().is_none());
        assert_eq!(
            writer.retry_durable_reconciliation_if_pending(&opener),
            Ok(false)
        );
    }

    #[test]
    fn durable_clear_retry_then_ready() {
        let temp = tempfile::tempdir().unwrap();
        let cred = Credential {
            relay_origin: Some("https://relay.example.com".to_string()),
            device_token: Some("token1".to_string()),
            device_token_expires_at: Some(1000),
            ..credential()
        };
        serde_json::to_writer(
            std::fs::File::create(temp.path().join(CREDENTIALS_FILENAME)).unwrap(),
            &cred,
        )
        .unwrap();

        let fault = Arc::new(RecordingFault {
            stages: Arc::new(Mutex::new(Vec::new())),
            fail: Some(DurableWriteStage::Rename),
        });
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred,
            fault,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let pairing_id = writer.pairing_id().to_string();
        let access_gen = writer.access_mutation_generation();
        let opener_inc = opener.relay_incarnation();

        assert!(
            writer
                .commit_optional_clear(&opener, &pairing_id, access_gen, opener_inc)
                .is_err()
        );
        assert!(writer.durable_clear_pending.lock().unwrap().is_some());
        assert!(opener.relay_transport.lock().unwrap().is_none());

        let writer_no_fault = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            writer.current_credential(),
            Arc::new(NoWriteFault),
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        *writer_no_fault.durable_clear_pending.lock().unwrap() =
            writer.durable_clear_pending.lock().unwrap().clone();
        writer_no_fault.access_mutation_generation.store(
            writer.access_mutation_generation.load(Ordering::SeqCst),
            Ordering::SeqCst,
        );

        assert_eq!(
            writer_no_fault.retry_durable_reconciliation_if_pending(&opener),
            Ok(true)
        );
        assert!(
            writer_no_fault
                .durable_clear_pending
                .lock()
                .unwrap()
                .is_none()
        );
        assert_eq!(writer_no_fault.current_credential().relay_origin, None);
        assert!(opener.relay_transport.lock().unwrap().is_none());

        let next_gen = writer_no_fault.access_mutation_generation();
        let next_inc = opener.relay_incarnation();
        let tok2 = test_jwt_for_instance(&writer_no_fault.current_credential().instance_id, 2000);
        assert!(
            writer_no_fault
                .commit_optional_relay(
                    &opener,
                    &pairing_id,
                    next_gen,
                    next_inc,
                    "https://relay2.example.com",
                    &tok2,
                    2000,
                )
                .is_ok()
        );
        assert_eq!(
            writer_no_fault.current_credential().relay_origin.as_deref(),
            Some("https://relay2.example.com")
        );
        assert!(opener.relay_transport.lock().unwrap().is_some());
    }

    #[test]
    fn ready_then_stale_durable_clear_retry_noops() {
        let temp = tempfile::tempdir().unwrap();
        let cred = Credential {
            relay_origin: Some("https://relay.example.com".to_string()),
            device_token: Some("token1".to_string()),
            device_token_expires_at: Some(1000),
            ..credential()
        };
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred,
            Arc::new(NoWriteFault),
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let pairing_id = writer.pairing_id().to_string();

        *writer.durable_clear_pending.lock().unwrap() = Some(DurableClearPending {
            pairing_id: pairing_id.clone(),
            access_mutation_generation: 0,
        });

        let access_gen = writer.access_mutation_generation();
        let opener_inc = opener.relay_incarnation();
        let tok_ready = test_jwt_for_instance(&writer.current_credential().instance_id, 3000);
        assert!(
            writer
                .commit_optional_relay(
                    &opener,
                    &pairing_id,
                    access_gen,
                    opener_inc,
                    "https://relay-ready.example.com",
                    &tok_ready,
                    3000,
                )
                .is_ok()
        );
        assert!(opener.relay_transport.lock().unwrap().is_some());

        assert_eq!(
            writer.retry_durable_reconciliation_if_pending(&opener),
            Ok(false)
        );
        assert_eq!(
            writer.current_credential().relay_origin.as_deref(),
            Some("https://relay-ready.example.com")
        );
        assert!(opener.relay_transport.lock().unwrap().is_some());
    }

    #[test]
    fn late_io_after_timeout_cannot_apply_after_newer_commit() {
        let temp = tempfile::tempdir().unwrap();
        let cred = credential();
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred,
            Arc::new(NoWriteFault),
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let pairing_id = writer.pairing_id().to_string();
        let gen1 = writer.access_mutation_generation();
        let inc1 = opener.relay_incarnation();
        let tok_b = test_jwt_for_instance(&writer.current_credential().instance_id, 2000);
        let tok_a = test_jwt_for_instance(&writer.current_credential().instance_id, 1000);

        assert!(
            writer
                .commit_optional_relay(
                    &opener,
                    &pairing_id,
                    gen1,
                    inc1,
                    "https://b.example.com",
                    &tok_b,
                    2000
                )
                .is_ok()
        );

        assert!(
            writer
                .commit_optional_relay(
                    &opener,
                    &pairing_id,
                    gen1,
                    inc1,
                    "https://a.example.com",
                    &tok_a,
                    1000
                )
                .is_err()
        );
        assert_eq!(
            writer.current_credential().relay_origin.as_deref(),
            Some("https://b.example.com")
        );

        assert!(
            writer
                .commit_optional_clear(&opener, &pairing_id, gen1, inc1)
                .is_err()
        );
        assert_eq!(
            writer.current_credential().relay_origin.as_deref(),
            Some("https://b.example.com")
        );
    }

    #[test]
    fn optional_rename_failure_preserves_previous() {
        let temp = tempfile::tempdir().unwrap();
        let cred = Credential {
            relay_origin: Some("https://orig.example.com".to_string()),
            device_token: Some("orig_token".to_string()),
            ..credential()
        };
        serde_json::to_writer(
            std::fs::File::create(temp.path().join(CREDENTIALS_FILENAME)).unwrap(),
            &cred,
        )
        .unwrap();

        let fault = Arc::new(RecordingFault {
            stages: Arc::new(Mutex::new(Vec::new())),
            fail: Some(DurableWriteStage::Rename),
        });
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred.clone(),
            fault,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let pairing_id = writer.pairing_id().to_string();
        let access_gen = writer.access_mutation_generation();
        let opener_inc = opener.relay_incarnation();
        let new_tok = test_jwt_for_instance(&writer.current_credential().instance_id, 5000);

        assert!(
            writer
                .commit_optional_relay(
                    &opener,
                    &pairing_id,
                    access_gen,
                    opener_inc,
                    "https://new.example.com",
                    &new_tok,
                    5000
                )
                .is_err()
        );
        assert_eq!(
            writer.current_credential().relay_origin.as_deref(),
            Some("https://orig.example.com")
        );
        assert!(opener.relay_transport.lock().unwrap().is_none());
        assert!(!writer.failed());
    }

    #[test]
    fn optional_dirsync_failure_old_or_new_parseable_no_live_replace() {
        let temp = tempfile::tempdir().unwrap();
        let cred = Credential {
            relay_origin: Some("https://orig.example.com".to_string()),
            device_token: Some("orig_token".to_string()),
            ..credential()
        };
        serde_json::to_writer(
            std::fs::File::create(temp.path().join(CREDENTIALS_FILENAME)).unwrap(),
            &cred,
        )
        .unwrap();

        let fault = Arc::new(RecordingFault {
            stages: Arc::new(Mutex::new(Vec::new())),
            fail: Some(DurableWriteStage::DirSync),
        });
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred.clone(),
            fault,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let pairing_id = writer.pairing_id().to_string();
        let access_gen = writer.access_mutation_generation();
        let opener_inc = opener.relay_incarnation();
        let new_tok = test_jwt_for_instance(&writer.current_credential().instance_id, 5000);

        assert!(
            writer
                .commit_optional_relay(
                    &opener,
                    &pairing_id,
                    access_gen,
                    opener_inc,
                    "https://new.example.com",
                    &new_tok,
                    5000
                )
                .is_err()
        );
        assert_eq!(
            writer.current_credential().relay_origin.as_deref(),
            Some("https://orig.example.com")
        );
        assert!(opener.relay_transport.lock().unwrap().is_none());
        assert!(writer.durable_ready_pending.lock().unwrap().is_some());
        assert!(!writer.failed());
    }

    #[test]
    fn stale_token_hook_after_disable_does_not_resurrect_or_latch_token_persistence_failure() {
        let temp = tempfile::tempdir().unwrap();
        let cred = Credential {
            relay_origin: Some("https://orig.example.com".to_string()),
            device_token: Some("orig_token".to_string()),
            ..credential()
        };
        serde_json::to_writer(
            std::fs::File::create(temp.path().join(CREDENTIALS_FILENAME)).unwrap(),
            &cred,
        )
        .unwrap();

        let facts = LinkFacts::default();
        let transport_unavail = Arc::new(AtomicBool::new(false));
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred,
            Arc::new(NoWriteFault),
            transport_unavail,
            facts.clone(),
        ));
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));

        let stale_hook = writer.create_token_hook();

        let pairing_id = writer.pairing_id().to_string();
        let access_gen = writer.access_mutation_generation();
        let opener_inc = opener.relay_incarnation();
        assert!(
            writer
                .commit_optional_clear(&opener, &pairing_id, access_gen, opener_inc)
                .is_ok()
        );
        assert_eq!(writer.current_credential().relay_origin, None);
        assert!(opener.relay_transport.lock().unwrap().is_none());

        stale_hook("resurrect_token", 99999);

        assert_eq!(writer.current_credential().relay_origin, None);
        assert_eq!(writer.current_credential().device_token, None);
        assert!(!writer.failed());
        let fact_state = facts.snapshot();
        assert!(!fact_state.token_persistence_failure);
    }

    #[test]
    fn same_home_repair_pairing_id_rejects_stale_access_commit() {
        let temp = tempfile::tempdir().unwrap();
        let cred = credential();
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred,
            Arc::new(NoWriteFault),
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            None,
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let access_gen = writer.access_mutation_generation();
        let opener_inc = opener.relay_incarnation();

        assert!(
            writer
                .commit_optional_relay(
                    &opener,
                    "different_pairing_id",
                    access_gen,
                    opener_inc,
                    "https://relay.example.com",
                    "tok",
                    1000
                )
                .is_err()
        );
        assert!(
            writer
                .commit_optional_clear(&opener, "different_pairing_id", access_gen, opener_inc)
                .is_err()
        );
    }

    #[tokio::test]
    async fn relay_ready_next_dial_uses_new_origin_without_repair() {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();

        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let capability = session.capability();
        let initial_inc = capability.opener_relay_incarnation();

        let instance_id = capability.writer().current_credential().instance_id;
        let peer_ep = &peer.credential().endpoints[0];
        let ready_exp = jiff::Timestamp::now().as_second() + 3600;
        let ready_expires_at =
            crate::local_time::utc_seconds(jiff::Timestamp::from_second(ready_exp).unwrap());
        let relay_origin = format!("https://{}:{}", peer_ep.host, peer_ep.port);
        let ready_resp = serde_json::json!({
            "protocol_version": 2,
            "status": "ready",
            "relay_origin": relay_origin,
            "instance_id": instance_id,
            "device_token": test_jwt_for_instance(&instance_id, ready_exp),
            "expires_at": ready_expires_at,
        });
        peer.enqueue_response(200, serde_json::to_vec(&ready_resp).unwrap());

        assert!(
            crate::private_link_access::execute_relay_access_sync(
                &capability,
                Duration::from_secs(5)
            )
            .await
            .is_ok()
        );

        assert_eq!(
            capability
                .writer()
                .current_credential()
                .relay_origin
                .as_deref(),
            Some(format!("https://{}:{}", peer_ep.host, peer_ep.port).as_str())
        );
        assert!(
            capability
                .opener()
                .relay_transport
                .lock()
                .unwrap()
                .is_some()
        );
        assert!(capability.opener_relay_incarnation() > initial_inc);

        peer.enqueue_response(200, b"{}".to_vec());
        let outcome = capability.clients_self_get(Duration::from_secs(5)).await;
        assert!(matches!(
            outcome,
            LinkOutcome::Success {
                status: StatusCode::OK,
                ..
            }
        ));

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn relay_lan_only_to_ready_to_not_configured_without_restart() {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();

        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let capability = session.capability();
        let instance_id = capability.writer().current_credential().instance_id;
        let peer_ep = &peer.credential().endpoints[0];

        let ready_exp = jiff::Timestamp::now().as_second() + 3600;
        let ready_expires_at =
            crate::local_time::utc_seconds(jiff::Timestamp::from_second(ready_exp).unwrap());
        let ready_resp = serde_json::json!({
            "protocol_version": 2,
            "status": "ready",
            "relay_origin": format!("https://{}:{}", peer_ep.host, peer_ep.port),
            "instance_id": instance_id,
            "device_token": test_jwt_for_instance(&instance_id, ready_exp),
            "expires_at": ready_expires_at,
        });
        peer.enqueue_response(200, serde_json::to_vec(&ready_resp).unwrap());
        assert!(
            crate::private_link_access::execute_relay_access_sync(
                &capability,
                Duration::from_secs(5)
            )
            .await
            .is_ok()
        );
        assert!(
            capability
                .opener()
                .relay_transport
                .lock()
                .unwrap()
                .is_some()
        );

        let not_configured = serde_json::json!({
            "protocol_version": 2,
            "status": "not_configured"
        });
        peer.enqueue_response(200, serde_json::to_vec(&not_configured).unwrap());
        assert!(
            crate::private_link_access::execute_relay_access_sync(
                &capability,
                Duration::from_secs(5)
            )
            .await
            .is_ok()
        );

        assert!(
            capability
                .opener()
                .relay_transport
                .lock()
                .unwrap()
                .is_none()
        );
        peer.enqueue_response(200, b"{}".to_vec());
        let outcome = capability.clients_self_get(Duration::from_secs(5)).await;
        assert!(matches!(
            outcome,
            LinkOutcome::Success {
                status: StatusCode::OK,
                ..
            }
        ));

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn import_put_body_deadline_preserves_known_refusals() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let capability = session.capability();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        for (status, hold_open) in [
            (200, true),
            (200, false),
            (401, true),
            (507, true),
            (503, true),
        ] {
            let reply = async {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 1024];
                assert!(socket.read(&mut request).await.unwrap() > 0);
                socket.write_all(format!("HTTP/1.1 {status} Response\r\nContent-Length: 2\r\nConnection: close\r\n\r\nx").as_bytes()).await.unwrap();
                // Keep the socket alive in join!'s result while the client awaits the last byte.
                hold_open.then_some(socket)
            };
            let put = capability.inner.client.put(&url);
            let (outcome, _held_socket) = tokio::join!(
                capability.try_send_import_bounded(put, Duration::from_secs(1), 16, true),
                reply
            );
            match status {
                200 => assert_eq!(outcome.unwrap_err().is_timeout(), hold_open),
                401 | 507 => assert_eq!(outcome.unwrap().status_code(), Some(status)),
                _ => assert_eq!(outcome.unwrap(), LinkOutcome::TransportUnavailable),
            }
        }
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn stale_gated_relay_access_response_cannot_mutate_opener_after_newer_commit() {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let capability = session.capability();
        let instance_id = capability.writer().current_credential().instance_id;

        let ready_old_exp = jiff::Timestamp::now().as_second() + 3600;
        let ready_old_expires_at =
            crate::local_time::utc_seconds(jiff::Timestamp::from_second(ready_old_exp).unwrap());
        let ready_old = serde_json::json!({
            "protocol_version": 2,
            "status": "ready",
            "relay_origin": "https://old-relay.example.com",
            "instance_id": instance_id,
            "device_token": test_jwt_for_instance(&instance_id, ready_old_exp),
            "expires_at": ready_old_expires_at,
        });
        let gate = Arc::new(tokio::sync::Notify::new());
        peer.enqueue_gated_response(200, serde_json::to_vec(&ready_old).unwrap(), gate.clone());

        let cap_clone = capability.clone();
        let sync_task = tokio::spawn(async move {
            crate::private_link_access::execute_relay_access_sync(
                &cap_clone,
                Duration::from_secs(5),
            )
            .await
        });

        peer.wait_for_requests(1).await;

        let writer = capability.writer();
        let pairing_id = writer.pairing_id().to_string();
        let access_gen = writer.access_mutation_generation();
        let opener_inc = capability.opener_relay_incarnation();
        let newer_exp = jiff::Timestamp::now().as_second() + 7200;
        let new_tok = test_jwt_for_instance(&instance_id, newer_exp);
        assert!(
            writer
                .commit_optional_relay(
                    &capability.opener(),
                    &pairing_id,
                    access_gen,
                    opener_inc,
                    "https://newer-relay.example.com",
                    &new_tok,
                    newer_exp,
                )
                .is_ok()
        );

        gate.notify_waiters();

        let _ = sync_task.await;

        assert_eq!(
            writer.current_credential().relay_origin.as_deref(),
            Some("https://newer-relay.example.com")
        );
        assert!(
            capability
                .opener()
                .relay_transport
                .lock()
                .unwrap()
                .is_some()
        );

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn request_opens_carrier_does_not_loop_after_settle() {
        let peer = PrivateLinkPeer::start().await;
        let (_temp, session) = start_keyless_peer_session(&peer).await;
        let capability = session.capability();

        peer.enqueue_response(200, b"{}".to_vec());
        let outcome = capability.clients_self_get(Duration::from_secs(5)).await;
        assert!(matches!(
            outcome,
            LinkOutcome::Success {
                status: StatusCode::OK,
                ..
            }
        ));

        let facts = capability.facts().snapshot();
        assert!(facts.carrier_proven);
        let dial_gen_initial = facts.dial_generation;

        peer.enqueue_response(200, b"{}".to_vec());
        let outcome2 = capability.clients_self_get(Duration::from_secs(5)).await;
        assert!(matches!(
            outcome2,
            LinkOutcome::Success {
                status: StatusCode::OK,
                ..
            }
        ));

        let facts2 = capability.facts().snapshot();
        assert_eq!(facts2.dial_generation, dial_gen_initial);

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }
    #[tokio::test]
    async fn optional_fsync_timeout_keeps_runtime_and_root_ownership_alive() {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let session = start_private_link_session_inner(
            temp.path(),
            peer.credential(),
            "stream",
            SessionStartOptions {
                persistence_fault: Arc::new(BlockingDirSyncFault {
                    stage: DurableWriteStage::DirSync,
                    stages: Arc::new(Mutex::new(Vec::new())),
                    entered: entered_tx,
                    release: Mutex::new(release_rx),
                }),
                ..SessionStartOptions::default()
            },
        )
        .await
        .unwrap();
        let cap = session.capability();
        peer.enqueue_response(
            200,
            br#"{"protocol_version":2,"status":"not_configured"}"#.to_vec(),
        );
        let job_cap = cap.clone();
        let job = tokio::spawn(async move {
            crate::private_link_access::execute_relay_access_sync(&job_cap, Duration::from_secs(2))
                .await
        });
        tokio::time::timeout(Duration::from_secs(5), async {
            while entered_rx.try_recv().is_err() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        // This timer and the HTTP job deadline must progress on the single Tokio thread.
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(job.await.unwrap().is_err());
        session.shutdown().await.unwrap();
        assert!(PrivateStateLock::acquire(temp.path()).is_err());
        release_tx.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Ok(lock) = PrivateStateLock::acquire(temp.path()) {
                    drop(lock);
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert!(
            load_credential(temp.path())
                .unwrap()
                .unwrap()
                .relay_origin
                .is_none()
        );
        peer.shutdown().await;
    }
    #[tokio::test]
    async fn expired_optional_staging_never_renames_credentials_or_metadata() {
        for (metadata, abrupt) in [(false, false), (true, false), (false, true), (true, true)] {
            let peer = PrivateLinkPeer::start().await;
            let temp = tempfile::tempdir().unwrap();
            persist_credential(temp.path(), &peer.credential()).unwrap();
            let prior = fs::read(temp.path().join(CREDENTIALS_FILENAME)).unwrap();
            let (entered_tx, entered_rx) = std::sync::mpsc::channel();
            let (release_tx, release_rx) = std::sync::mpsc::channel();
            let session = start_private_link_session_inner(
                temp.path(),
                peer.credential(),
                "stream",
                SessionStartOptions {
                    persistence_fault: Arc::new(BlockingDirSyncFault {
                        stage: DurableWriteStage::Rename,
                        stages: Arc::new(Mutex::new(Vec::new())),
                        entered: entered_tx,
                        release: Mutex::new(release_rx),
                    }),
                    ..SessionStartOptions::default()
                },
            )
            .await
            .unwrap();
            let cap = session.capability();
            let body = if metadata {
                br#"{"protocol_version":1,"revision":1,"reported":null,"owner_label":null,"updated_at":null,"display_label":"test","journal":{"name":"late","version":"1.0"}}"#.to_vec()
            } else {
                br#"{"protocol_version":2,"status":"not_configured"}"#.to_vec()
            };
            peer.enqueue_response(200, body);
            let path = temp.path().to_path_buf();
            let job = tokio::spawn(async move {
                if metadata {
                    crate::private_link_metadata::execute_metadata_sync(
                        &cap,
                        &path,
                        crate::private_link_metadata::DeviceSnapshot::default,
                        Duration::from_secs(2),
                    )
                    .await
                } else {
                    crate::private_link_access::execute_relay_access_sync(
                        &cap,
                        Duration::from_secs(2),
                    )
                    .await
                }
            });
            tokio::time::timeout(Duration::from_secs(5), async {
                while entered_rx.try_recv().is_err() {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            assert!(job.await.unwrap().is_err());
            if abrupt {
                drop(finish_owner_start(session, false).await.unwrap());
            } else {
                session.shutdown().await.unwrap();
            }
            assert!(PrivateStateLock::acquire(temp.path()).is_err());
            release_tx.send(()).unwrap();
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let Ok(lock) = PrivateStateLock::acquire(temp.path()) {
                        drop(lock);
                        break;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            assert_eq!(
                fs::read(temp.path().join(CREDENTIALS_FILENAME)).unwrap(),
                prior
            );
            assert!(crate::sync_health::load_paired_journal_version(temp.path()).is_none());
            // Metadata now makes one independent optional About GET. The expired
            // staging guard must still prevent every follow-up PUT/write.
            let requests = peer.requests();
            assert!(
                requests
                    .iter()
                    .filter(|request| request.path == "/api/system/about")
                    .count()
                    <= 1
            );
            assert_eq!(
                requests
                    .iter()
                    .filter(|request| request.path != "/api/system/about")
                    .count(),
                1
            );
            peer.shutdown().await;
        }
    }
    #[tokio::test]
    async fn owner_retired_during_actual_carrier_publication_cannot_restore_proof() {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let retired = Arc::new(AtomicBool::new(false));
        let retire = Arc::clone(&retired);
        session.opener.facts.install_sink(Arc::new(move |facts| {
            if facts.snapshot().carrier_proven && !retire.swap(true, Ordering::AcqRel) {
                facts.owner_lost();
            }
        }));
        assert!(session.opener.dial_carrier().await.is_err());
        assert!(retired.load(Ordering::Acquire));
        assert_eq!(peer.accepted_carriers(), 1);
        assert!(!session.opener.facts.snapshot().carrier_proven);
        assert!(!session.opener.facts.snapshot().observer_registered);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn opener_records_unknown_journal_sighting_against_impostor_peer() {
        let impostor_peer = PrivateLinkPeer::start().await;
        let paired_peer = PrivateLinkPeer::start().await;
        let mut credential = paired_peer.credential();
        credential.endpoints = impostor_peer.credential().endpoints;

        let decode_hex = |s: &str| -> Vec<u8> {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect()
        };
        let spki_hex_paired = "3059301306072a8648ce3d020106082a8648ce3d030107034200047cf27b188d034f7e8a52380304b51ac3c08969e277f21b35a60b48fc4766997807775510db8ed040293d9ac69f7430dbba7dade63ce982299e04b79d227873d1";
        let paired_jid =
            spl_core::relay_window::jid_from_spki(&decode_hex(spki_hex_paired)).unwrap();
        credential.instance_id = paired_jid.clone();

        let temp = tempfile::tempdir().unwrap();
        let expected_paired = crate::journal_mark::pinned_ca_jid(&credential);
        let session = start_private_link_session(temp.path(), credential, "stream")
            .await
            .unwrap();

        assert!(session.opener.dial_carrier().await.is_err());

        let sightings = session.opener.unknown_journals();
        assert_eq!(sightings.len(), 1);
        let sighting = &sightings[0];
        assert!(sighting.address.is_some());
        assert!(sighting.jid.is_some());

        let facts_snapshot = session.opener.facts.snapshot();
        assert_eq!(facts_snapshot.unknown_journals, sightings);
        let expected_mark = expected_paired.as_deref().and_then(format_spoken_mark);
        assert_eq!(facts_snapshot.paired_jid, expected_paired);
        assert_eq!(facts_snapshot.unknown_spoken_marks.len(), 1);
        assert!(facts_snapshot.unknown_spoken_marks[0].is_some());
        assert_eq!(facts_snapshot.paired_spoken_mark, expected_mark);

        session.shutdown().await.unwrap();
        impostor_peer.shutdown().await;
        paired_peer.shutdown().await;
    }

    #[tokio::test]
    async fn test_commit_dial_endpoints_reconciles_durable_ready_pending() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let mut cred = peer.credential();
        let sentinel = serde_json::json!([{"ip": "10.0.0.1", "port": 7657}]);
        cred.local_endpoints = Some(sentinel.clone());
        cred.relay_origin = Some("https://orig.example.com".into());
        cred.device_token = Some("old_token".into());
        cred.device_token_expires_at = Some(2000);
        persist_credential(temp.path(), &cred).unwrap();

        let transport_unavailable = Arc::new(AtomicBool::new(false));
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred.clone(),
            Arc::new(NoWriteFault),
            transport_unavailable.clone(),
            LinkFacts::default(),
        ));
        let g = writer.access_mutation_generation();
        let future_exp = jiff::Timestamp::now().as_second() + 3600;

        let mut pending_cred = cred.clone();
        pending_cred.relay_origin = Some("https://pending.example.com".into());
        pending_cred.device_token = Some("pending_token".into());
        pending_cred.device_token_expires_at = Some(future_exp);
        *writer.durable_ready_pending.lock().unwrap() = Some(DurableReadyPending {
            pairing_id: writer.pairing_id().to_string(),
            access_mutation_generation: g,
            credential: pending_cred,
        });

        let attempt = writer.access_attempt(tokio::time::Instant::now() + Duration::from_secs(60));
        let listed = vec![EndpointAddr {
            host: "192.0.2.10".into(),
            port: 7657,
        }];
        let outcome = writer.commit_dial_endpoints_with_attempt(
            &attempt.lease,
            writer.pairing_id(),
            listed,
            crate::private_link_access::EndpointPath::Unknown,
        );
        assert_eq!(
            outcome,
            crate::private_link_access::EndpointCommit::Committed
        );
        let new_endpoints = writer.current_credential().endpoints;

        // After address commit and before retry:
        // - Disk has pending relay tuple + new endpoints and not *current's old relay tuple
        let on_disk = load_credential(temp.path()).unwrap().unwrap();
        assert_eq!(
            on_disk.relay_origin.as_deref(),
            Some("https://pending.example.com")
        );
        assert_eq!(on_disk.device_token.as_deref(), Some("pending_token"));
        assert_eq!(on_disk.device_token_expires_at, Some(future_exp));
        assert_eq!(on_disk.endpoints, new_endpoints);
        assert_eq!(on_disk.local_endpoints, Some(sentinel.clone()));

        // - *current has its old relay tuple plus new endpoints
        let current = writer.current_credential();
        assert_eq!(
            current.relay_origin.as_deref(),
            Some("https://orig.example.com")
        );
        assert_eq!(current.device_token.as_deref(), Some("old_token"));
        assert_eq!(current.endpoints, new_endpoints);
        assert_eq!(current.local_endpoints, Some(sentinel.clone()));

        // - generation is still G
        assert_eq!(writer.access_mutation_generation(), g);

        // - pending.credential.endpoints is the new set
        assert_eq!(
            writer
                .durable_ready_pending
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .credential
                .endpoints,
            new_endpoints
        );

        // - local_endpoints on both unchanged
        assert_eq!(
            writer
                .durable_ready_pending
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .credential
                .local_endpoints,
            Some(sentinel.clone())
        );

        // Then retry_durable_reconciliation_if_pending:
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            None,
            transport_unavailable,
            LinkFacts::default(),
        ));
        assert!(
            writer
                .retry_durable_reconciliation_if_pending(&opener)
                .unwrap()
        );

        // Disk and current_credential() agree on the pending relay tuple and the new endpoints:
        let disk_after = load_credential(temp.path()).unwrap().unwrap();
        let curr_after = writer.current_credential();
        assert_eq!(
            disk_after.relay_origin.as_deref(),
            Some("https://pending.example.com")
        );
        assert_eq!(disk_after.device_token.as_deref(), Some("pending_token"));
        assert_eq!(disk_after.endpoints, new_endpoints);
        assert_eq!(
            curr_after.relay_origin.as_deref(),
            Some("https://pending.example.com")
        );
        assert_eq!(curr_after.device_token.as_deref(), Some("pending_token"));
        assert_eq!(curr_after.endpoints, new_endpoints);
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn test_commit_dial_endpoints_ignores_stale_ready_pending() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let mut cred = peer.credential();
        cred.relay_origin = Some("https://orig.example.com".into());
        cred.device_token = Some("old_token".into());
        cred.device_token_expires_at = Some(2000);
        persist_credential(temp.path(), &cred).unwrap();

        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred.clone(),
            Arc::new(NoWriteFault),
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let g = writer.access_mutation_generation();
        let stale_endpoints = vec![EndpointAddr {
            host: "10.0.0.99".into(),
            port: 7657,
        }];
        let mut stale_cred = cred.clone();
        stale_cred.endpoints = stale_endpoints.clone();
        stale_cred.relay_origin = Some("https://stale.example.com".into());
        *writer.durable_ready_pending.lock().unwrap() = Some(DurableReadyPending {
            pairing_id: writer.pairing_id().to_string(),
            access_mutation_generation: g.wrapping_add(1),
            credential: stale_cred,
        });

        let attempt = writer.access_attempt(tokio::time::Instant::now() + Duration::from_secs(60));
        let listed = vec![EndpointAddr {
            host: "192.0.2.10".into(),
            port: 7657,
        }];
        let outcome = writer.commit_dial_endpoints_with_attempt(
            &attempt.lease,
            writer.pairing_id(),
            listed,
            crate::private_link_access::EndpointPath::Unknown,
        );
        assert_eq!(
            outcome,
            crate::private_link_access::EndpointCommit::Committed
        );
        let new_endpoints = writer.current_credential().endpoints;

        // Snapshot endpoints unchanged
        assert_eq!(
            writer
                .durable_ready_pending
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .credential
                .endpoints,
            stale_endpoints
        );

        // Disk and *current get *current's relay tuple plus new endpoints
        let on_disk = load_credential(temp.path()).unwrap().unwrap();
        let curr = writer.current_credential();
        assert_eq!(
            on_disk.relay_origin.as_deref(),
            Some("https://orig.example.com")
        );
        assert_eq!(
            curr.relay_origin.as_deref(),
            Some("https://orig.example.com")
        );
        assert_eq!(on_disk.endpoints, new_endpoints);
        assert_eq!(curr.endpoints, new_endpoints);
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn test_refresh_dial_endpoints_empty_stored_set_sends_get() {
        let peer = PrivateLinkPeer::start().await;
        peer.set_route("/app/network/local-endpoints", 404, Vec::new());
        peer.set_route(
            "/app/network/api/relay/access",
            200,
            serde_json::to_vec(&serde_json::json!({
                "protocol_version": 2,
                "status": "not_configured"
            }))
            .unwrap(),
        );

        let temp = tempfile::tempdir().unwrap();
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let capability = session.capability();

        let lan_before = capability.opener().cloned_lan_transport().unwrap();

        // Clear endpoints on writer mutex only:
        capability
            .writer()
            .credential
            .lock()
            .unwrap()
            .endpoints
            .clear();

        // Predicate sends the GET, route returns 404:
        let _ = crate::private_link_access::execute_relay_access_sync(
            &capability,
            Duration::from_secs(5),
        )
        .await;

        let get_count = peer
            .requests()
            .iter()
            .filter(|r| r.path == "/app/network/local-endpoints")
            .count();
        assert_eq!(get_count, 1);

        let lan_after = capability.opener().cloned_lan_transport().unwrap();
        assert!(Arc::ptr_eq(&lan_before, &lan_after));

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn test_refresh_dial_endpoints_live_pickup_bind_another_listener() {
        let peer = PrivateLinkPeer::start().await;
        let extra = peer.bind_another_listener().await;
        let extra_port = extra.port();

        peer.set_route(
            "/app/network/api/relay/access",
            200,
            serde_json::to_vec(&serde_json::json!({
                "protocol_version": 2,
                "status": "not_configured"
            }))
            .unwrap(),
        );
        let ep_v2 = serde_json::to_vec(&serde_json::json!({
            "v": 2,
            "endpoints": [{
                "ip": "127.0.0.1",
                "port": extra_port,
                "scope": "lan"
            }]
        }))
        .unwrap();
        peer.set_route("/app/network/local-endpoints", 200, ep_v2);

        let temp = tempfile::tempdir().unwrap();
        let mut cred = peer.credential();
        cred.endpoints.push(EndpointAddr {
            host: "192.0.2.9".into(),
            port: 7657,
        });

        let captured = Arc::new(Mutex::new(None));
        let session = start_private_link_session_inner(
            temp.path(),
            cred,
            "stream",
            SessionStartOptions {
                test_capture: SessionTestCapture {
                    capability: Some(captured.clone()),
                },
                ..SessionStartOptions::default()
            },
        )
        .await
        .unwrap();
        let capability = session.capability();
        let cap_cookie = captured.lock().unwrap().clone().unwrap();

        let res = crate::private_link_access::execute_relay_access_sync(
            &capability,
            Duration::from_secs(5),
        )
        .await;
        assert!(res.is_ok());

        let extra_accepts_before = extra.accepts();
        let peer_accepted_before = peer.accepted_carriers();

        // Main-bridge request timeline pattern (no main-bridge request before this):
        let port = session.handle.port();
        let _response = raw_local_request(
            port,
            format!(
                "GET /app/timeline HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nCookie: solstone_linux_cap={cap_cookie}\r\nAccept: text/html\r\n\r\n"
            ),
        )
        .await;

        if extra.accepts() == extra_accepts_before {
            let _ = capability.opener().dial_carrier().await;
        }

        assert!(extra.accepts() > extra_accepts_before);
        assert_eq!(peer.accepted_carriers(), peer_accepted_before);

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn test_refresh_dial_endpoints_relay_paired_opener_installs_lan() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let mut relay_cred = peer.credential();
        relay_cred.endpoints.clear();
        relay_cred.relay_origin = Some("https://relay.example.com".into());
        relay_cred.device_token = Some("relay_token".into());
        relay_cred.device_token_expires_at = Some(2000);
        persist_credential(temp.path(), &relay_cred).unwrap();

        let transport_unavailable = Arc::new(AtomicBool::new(false));
        let facts = LinkFacts::default();
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            relay_cred.clone(),
            Arc::new(NoWriteFault),
            transport_unavailable.clone(),
            facts.clone(),
        ));

        let relay_client = TransportClient::new_relay_only(relay_cred.clone(), None).unwrap();
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            Some(relay_client),
            transport_unavailable.clone(),
            facts.clone(),
        ));

        assert!(!opener.has_lan_transport());
        let relay_before = opener.relay_transport.lock().unwrap().clone().unwrap();
        let inc_before = opener.relay_incarnation();
        let epoch_before = writer.live_hook_epoch.load(Ordering::Acquire);

        let attempt = writer.access_attempt(tokio::time::Instant::now() + Duration::from_secs(60));
        let raw_v2 =
            br#"{"v": 2, "endpoints": [{"ip": "192.0.2.70", "port": 7657, "scope": "lan"}]}"#;
        let parsed = crate::private_link_access::parse_listed_endpoints(raw_v2);
        let crate::private_link_access::ListedEndpoints::Listed(listed) = parsed else {
            panic!("expected listed endpoints");
        };

        let outcome = writer.commit_dial_endpoints_with_attempt(
            &attempt.lease,
            writer.pairing_id(),
            listed,
            crate::private_link_access::EndpointPath::Unknown,
        );
        assert_eq!(
            outcome,
            crate::private_link_access::EndpointCommit::Committed
        );
        let new_endpoints = writer.current_credential().endpoints;

        // Same install the lane uses:
        let current = writer.current_credential();
        let lan_cred = lan_dial_credential(&current).unwrap();
        assert!(lan_cred.relay_origin.is_none());
        assert!(lan_cred.device_token.is_none());
        assert!(lan_cred.device_token_expires_at.is_none());
        assert_eq!(lan_cred.endpoints, new_endpoints);

        let lan_client = TransportClient::new(lan_cred, None).unwrap();
        opener.replace_lan_transport(lan_client);

        assert!(opener.has_lan_transport());
        let relay_after = opener.relay_transport.lock().unwrap().clone().unwrap();
        assert!(Arc::ptr_eq(&relay_before, &relay_after));
        assert_eq!(opener.relay_incarnation(), inc_before);
        assert_eq!(writer.live_hook_epoch.load(Ordering::Acquire), epoch_before);

        peer.shutdown().await;
    }

    #[tokio::test]
    async fn test_start_session_from_refreshed_lan_allows_relay_token_refresh() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let relay_origin = format!("http://{}", listener.local_addr().unwrap());
        let paired_inst = peer.credential().instance_id;
        let exp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
            + 3600;
        let expires_at_str =
            crate::local_time::utc_seconds(jiff::Timestamp::from_second(exp).unwrap());
        let refreshed = test_jwt_for_instance(&paired_inst, exp);
        let relay_refreshed = refreshed.clone();
        let relay_expires_at = expires_at_str.clone();
        let relay = tokio::spawn(async move {
            let (mut refresh, _) = listener.accept().await.unwrap();
            let request = read_http_head(&mut refresh).await;
            assert!(
                request.starts_with(b"POST /token/refresh HTTP/1.1"),
                "{}",
                String::from_utf8_lossy(&request)
            );
            let body = serde_json::json!({
                "protocol_version": 2,
                "device_token": relay_refreshed,
                "expires_at": relay_expires_at,
            })
            .to_string();
            refresh
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
            let (mut dial, _) = listener.accept().await.unwrap();
            let _ = read_http_head(&mut dial).await;
            dial.write_all(
                b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await
            .unwrap();
        });

        let mut cred = peer.credential();
        cred.endpoints.clear();
        cred.relay_origin = Some(relay_origin);
        cred.device_token = Some(test_jwt_for_instance(&paired_inst, 1));
        cred.device_token_expires_at = Some(1);
        persist_credential(temp.path(), &cred).unwrap();

        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred.clone(),
            Arc::new(NoWriteFault),
            Arc::new(AtomicBool::new(false)),
            LinkFacts::default(),
        ));
        let attempt = writer.access_attempt(tokio::time::Instant::now() + Duration::from_secs(60));
        let listed = vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port: 1,
        }];
        let outcome = writer.commit_dial_endpoints_with_attempt(
            &attempt.lease,
            writer.pairing_id(),
            listed,
            crate::private_link_access::EndpointPath::Unknown,
        );
        assert_eq!(
            outcome,
            crate::private_link_access::EndpointCommit::Committed
        );

        let persisted = load_credential(temp.path()).unwrap().unwrap();
        assert_eq!(
            persisted.endpoints,
            vec![EndpointAddr {
                host: "127.0.0.1".into(),
                port: 1,
            }]
        );
        let session = start_private_link_session(temp.path(), persisted, "stream")
            .await
            .unwrap();
        assert!(session.opener.has_lan_transport());
        assert!(session.opener.relay_transport.lock().unwrap().is_some());

        // Dial the carrier directly: the refused LAN leg alone spends 3.75 s in the
        // pinned client's retry ladder, so this keeps the test about the token
        // refresh rather than about any request's time budget.
        assert!(session.opener.dial_carrier().await.is_err());
        relay.await.unwrap();

        let updated = load_credential(temp.path()).unwrap().unwrap();
        assert_eq!(updated.device_token.as_deref(), Some(refreshed.as_str()));
        assert_eq!(
            updated.endpoints,
            vec![EndpointAddr {
                host: "127.0.0.1".into(),
                port: 1,
            }]
        );

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn test_commit_dial_endpoints_fault_injection_leaves_state_clean() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let mut cred = peer.credential();
        cred.endpoints.clear();
        cred.relay_origin = Some("https://relay.example.com".into());
        cred.device_token = Some("token".into());
        cred.device_token_expires_at = Some(2000);
        persist_credential(temp.path(), &cred).unwrap();

        let fault = Arc::new(RecordingFault {
            stages: Arc::new(Mutex::new(Vec::new())),
            fail: Some(crate::private_file::DurableWriteStage::Rename),
        });
        let transport_unavailable = Arc::new(AtomicBool::new(false));
        let facts = LinkFacts::default();
        let writer = Arc::new(OrderedCredentialWriter::new(
            temp.path().to_path_buf(),
            cred.clone(),
            fault,
            transport_unavailable.clone(),
            facts.clone(),
        ));
        let opener = Arc::new(PrivateLinkOpener::new(
            None,
            Some(TransportClient::new_relay_only(cred.clone(), None).unwrap()),
            transport_unavailable,
            facts.clone(),
        ));

        let raw_v2 =
            br#"{"v": 2, "endpoints": [{"ip": "192.0.2.80", "port": 7657, "scope": "lan"}]}"#;
        let parsed = crate::private_link_access::parse_listed_endpoints(raw_v2);
        let crate::private_link_access::ListedEndpoints::Listed(listed) = parsed else {
            panic!("expected listed endpoints");
        };

        let attempt = writer.access_attempt(tokio::time::Instant::now() + Duration::from_secs(60));
        let outcome = writer.commit_dial_endpoints_with_attempt(
            &attempt.lease,
            writer.pairing_id(),
            listed,
            crate::private_link_access::EndpointPath::Unknown,
        );
        assert_eq!(outcome, crate::private_link_access::EndpointCommit::Failed);

        let disk_cred = load_credential(temp.path()).unwrap().unwrap();
        assert!(disk_cred.endpoints.is_empty());
        assert!(writer.current_credential().endpoints.is_empty());
        assert!(!writer.is_transport_unavailable());
        assert!(!facts.snapshot().token_persistence_failure);
        assert!(!writer.failed());
        assert!(!opener.has_lan_transport());

        let dial_timeout =
            tokio::time::timeout(Duration::from_secs(2), opener.dial_carrier()).await;
        if let Ok(Err(TransportError::Pairing(msg))) = dial_timeout {
            assert!(!msg.contains("linked transport unavailable"));
        }

        peer.shutdown().await;
    }

    #[test]
    fn a_sighting_derives_its_mark_once() {
        let jid = "b1b9cf9d-6318-894d-8688-cf3060a24f49";
        let other_jid = "c1b9cf9d-6318-894d-8688-cf3060a24f49";
        let sighting = |address: &str, jid: Option<&str>| spl_transport::UnknownJournal {
            address: Some(address.into()),
            jid: jid.map(Into::into),
        };
        let facts = LinkFacts::default();
        facts.note_unknown_journals(vec![sighting("a:1", Some(jid))]);
        let derived = spl_core::mark::mark_from_jid(jid).unwrap().to_render_spec();
        assert_eq!(facts.snapshot().unknown_marks, vec![Some(derived.clone())]);
        assert!(facts.snapshot().unknown_spoken_marks[0].is_some());

        // Another address coming and going keeps what this one derived.
        facts.note_unknown_journals(vec![sighting("a:1", Some(jid)), sighting("b:1", None)]);
        let snapshot = facts.snapshot();
        assert_eq!(snapshot.unknown_marks, vec![Some(derived.clone()), None]);
        assert_eq!(snapshot.unknown_spoken_marks[1], None);
        assert_eq!(crate::mark_cache::derivations(jid), 1);

        // A new jid at that address is a new mark.
        facts.note_unknown_journals(vec![sighting("a:1", Some(other_jid))]);
        let changed = facts.snapshot().unknown_marks[0].clone().unwrap();
        assert_ne!(changed, derived);
        assert_eq!(crate::mark_cache::derivations(other_jid), 1);

        facts.note_unknown_journals(vec![sighting("a:1", Some(jid))]);
        assert_eq!(facts.snapshot().unknown_marks, vec![Some(derived)]);
        assert_eq!(crate::mark_cache::derivations(jid), 1);
    }

    #[test]
    fn map_pair_transport_error_classifies_closed_window_distinctly() {
        assert!(matches!(
            map_pair_transport_error(&TransportError::PairWindowClosed),
            PrivateStateError::PairWindowClosed
        ));
        assert!(matches!(
            map_pair_transport_error(&TransportError::Relay(
                spl_transport::RelayError::PairWindowClosed
            )),
            PrivateStateError::PairWindowClosed
        ));
        assert!(matches!(
            map_pair_transport_error(&TransportError::Rejected {
                status: 410,
                body: String::new(),
            }),
            PrivateStateError::PairWindowClosed
        ));
        for other in [
            TransportError::Io(io::Error::from(io::ErrorKind::ConnectionRefused)),
            TransportError::Tls("handshake".into()),
            TransportError::Rejected {
                status: 403,
                body: String::new(),
            },
            TransportError::NoEndpoint,
        ] {
            assert!(
                matches!(
                    map_pair_transport_error(&other),
                    PrivateStateError::PairingFailed
                ),
                "unexpected classification for {other:?}"
            );
        }
    }

    #[test]
    fn classify_social_status_response_maps_all_probe_outcomes() {
        assert_eq!(
            classify_social_status_response(StatusCode::OK, false, Some(br#"{"enabled":true}"#)),
            SocialStatusProbe::Supported
        );
        assert_eq!(
            classify_social_status_response(StatusCode::OK, false, Some(b"{}")),
            SocialStatusProbe::Supported
        );
        // Non-JSON or non-object 200 fails closed as Unreachable.
        assert_eq!(
            classify_social_status_response(StatusCode::OK, false, Some(b"<html></html>")),
            SocialStatusProbe::Unreachable
        );
        assert_eq!(
            classify_social_status_response(StatusCode::OK, false, Some(b"[]")),
            SocialStatusProbe::Unreachable
        );
        assert_eq!(
            classify_social_status_response(StatusCode::OK, false, Some(b"")),
            SocialStatusProbe::Unreachable
        );
        assert_eq!(
            classify_social_status_response(StatusCode::OK, false, None),
            SocialStatusProbe::Unreachable
        );
        assert_eq!(
            classify_social_status_response(StatusCode::NOT_FOUND, false, None),
            SocialStatusProbe::NeedsUpdate
        );
        assert_eq!(
            classify_social_status_response(StatusCode::NOT_IMPLEMENTED, false, None),
            SocialStatusProbe::NeedsUpdate
        );
        assert_eq!(
            classify_social_status_response(StatusCode::FOUND, false, None),
            SocialStatusProbe::NotReady
        );
        for status in [
            StatusCode::INTERNAL_SERVER_ERROR,
            StatusCode::BAD_GATEWAY,
            StatusCode::SERVICE_UNAVAILABLE,
            StatusCode::FORBIDDEN,
            StatusCode::UNAUTHORIZED,
            StatusCode::BAD_REQUEST,
        ] {
            assert_eq!(
                classify_social_status_response(status, false, None),
                SocialStatusProbe::Unreachable,
                "unexpected classification for {status}"
            );
        }
        assert_eq!(
            classify_social_status_response(StatusCode::BAD_GATEWAY, true, None),
            SocialStatusProbe::Unreachable
        );
    }

    #[tokio::test]
    async fn social_status_probe_classifies_live_bridge_responses_without_following_redirects() {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let capability = session.capability();

        // 200 JSON -> Supported, sends Cache-Control: no-cache.
        peer.set_route(SOCIAL_STATUS_PATH, 200, br#"{"ready":true}"#.to_vec());
        assert_eq!(
            capability.social_status_probe().await,
            SocialStatusProbe::Supported
        );
        let requests = peer.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].path, SOCIAL_STATUS_PATH);
        assert!(requests[0].headers.iter().any(|(name, value)| {
            name.eq_ignore_ascii_case("cache-control") && value.eq_ignore_ascii_case("no-cache")
        }));

        // 404 -> NeedsUpdate.
        peer.set_route(SOCIAL_STATUS_PATH, 404, b"not found".to_vec());
        assert_eq!(
            capability.social_status_probe().await,
            SocialStatusProbe::NeedsUpdate
        );

        // 501 -> NeedsUpdate.
        peer.set_route(SOCIAL_STATUS_PATH, 501, b"not implemented".to_vec());
        assert_eq!(
            capability.social_status_probe().await,
            SocialStatusProbe::NeedsUpdate
        );

        // 302 -> NotReady; redirects MUST NOT be followed (even if /init returns 200).
        peer.set_route("/init", 200, br#"{"init":true}"#.to_vec());
        peer.set_route_headers(
            SOCIAL_STATUS_PATH,
            302,
            vec![("location".into(), "/init".into())],
            Vec::new(),
        );
        let before_redirect = peer.requests().len();
        assert_eq!(
            capability.social_status_probe().await,
            SocialStatusProbe::NotReady
        );
        let after_redirect = peer.requests();
        assert_eq!(after_redirect.len(), before_redirect + 1);
        assert_eq!(after_redirect.last().unwrap().path, SOCIAL_STATUS_PATH);

        // 500 -> Unreachable.
        peer.set_route(SOCIAL_STATUS_PATH, 500, b"boom".to_vec());
        assert_eq!(
            capability.social_status_probe().await,
            SocialStatusProbe::Unreachable
        );

        // 200 non-JSON -> Unreachable.
        peer.set_route(SOCIAL_STATUS_PATH, 200, b"<html>fallback</html>".to_vec());
        assert_eq!(
            capability.social_status_probe().await,
            SocialStatusProbe::Unreachable
        );

        // Transport error after peer shuts down -> Unreachable.
        peer.shutdown().await;
        assert_eq!(
            capability.social_status_probe().await,
            SocialStatusProbe::Unreachable
        );

        session.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn open_journal_bootstrap_redirect_preserves_fragments_and_queries() {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let open_cap = owner.open_journal_capability();

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();

        for path in [
            "/app/import/#guide/day_one",
            "/app/sources/#add",
            "/app/import/?action=drop",
            "/app/sources/email",
        ] {
            let mut issued = None;
            open_cap
                .open_inner(path, |url| {
                    issued = Some(url.to_owned());
                    Ok(())
                })
                .expect("valid canonical path issues bootstrap url");
            let bootstrap_url = issued.expect("bootstrap url issued");
            assert!(
                bootstrap_url.contains(spl_core::bridge::BOOTSTRAP_ROUTE),
                "bootstrap url must target BOOTSTRAP_ROUTE: {bootstrap_url}"
            );
            assert!(
                !bootstrap_url.contains('#'),
                "bootstrap url itself must not carry a fragment: {bootstrap_url}"
            );
            let response = client.get(&bootstrap_url).send().await.unwrap();
            assert_eq!(response.status(), StatusCode::FOUND);
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .expect("302 response includes Location header");
            assert_eq!(location, path);
        }

        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn setup_wipes_prior_journal_origin_on_confirmed_and_held_commits() {
        struct StaticPairer(Credential);
        impl Pairer for StaticPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> Pin<Box<dyn Future<Output = Result<Credential, PrivateStateError>> + Send + 'a>>
            {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        // Confirmed --mark commit wipes prior origin.
        let temp_ok = tempfile::tempdir().unwrap();
        let config_ok = temp_ok.path().join("config");
        let state_ok = temp_ok.path().join("state");
        fs::create_dir_all(&config_ok).unwrap();
        fs::create_dir_all(&state_ok).unwrap();
        let prior_ok =
            crate::journal_origin::prepare_for_pairing(&config_ok, "prior-pair", "prior:01")
                .unwrap();
        let cred_ok = crate::journal_mark::sample_credential(
            "01234567-89ab-cdef-0123-456789abcdef",
            "setup-ok-cert",
        );
        let spec = crate::mark_cache::render_spec(&cred_ok.instance_id).unwrap();
        let words = format!("{} {}", spec.words[0], spec.words[1]);
        let outcome = setup_with_pairer_for_test(
            &StaticPairer(cred_ok),
            &config_ok,
            &state_ok,
            "desktop",
            None,
            Some(&words),
            Cursor::new(DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
        )
        .await
        .unwrap();
        assert_eq!(outcome, SetupOutcome::Confirmed);
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&config_ok),
            None
        );
        assert!(!prior_ok.data_dir.exists());

        // Walk-away held commit (confirmed_write_fault after persist) wipes prior origin.
        struct AlwaysFailRename;
        impl DurableWriteFault for AlwaysFailRename {
            fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
                if stage == DurableWriteStage::Rename {
                    Err(io::Error::other("injected"))
                } else {
                    Ok(())
                }
            }
        }
        let temp_held = tempfile::tempdir().unwrap();
        let config_held = temp_held.path().join("config");
        let state_held = temp_held.path().join("state");
        fs::create_dir_all(&config_held).unwrap();
        fs::create_dir_all(&state_held).unwrap();
        let prior_held =
            crate::journal_origin::prepare_for_pairing(&config_held, "prior-held", "prior:02")
                .unwrap();
        let cred_held = crate::journal_mark::sample_credential(
            "01234567-89ab-cdef-0123-456789abcdef",
            "setup-held-cert",
        );
        let outcome_held = setup_with_pairer_and_stream_with_fault(
            &StaticPairer(cred_held),
            &config_held,
            &state_held,
            "desktop",
            None,
            Some(&words),
            None,
            Cursor::new(DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            Some(&AlwaysFailRename),
            None,
        )
        .await
        .unwrap();
        assert_eq!(outcome_held, SetupOutcome::WalkedAwayHeld);
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&config_held),
            None
        );
        assert!(!prior_held.data_dir.exists());
    }

    #[cfg(feature = "full-tests")]
    fn test_process_alive(pid: i32) -> bool {
        let Some(pid) = rustix::process::Pid::from_raw(pid) else {
            return false;
        };
        matches!(
            rustix::process::test_kill_process(pid),
            Ok(()) | Err(rustix::io::Errno::PERM)
        )
    }

    #[cfg(feature = "full-tests")]
    fn process_listening_tcp_ports() -> std::collections::BTreeSet<u16> {
        let mut socket_inodes = std::collections::BTreeSet::new();
        for entry in fs::read_dir("/proc/self/fd").unwrap() {
            let Ok(entry) = entry else {
                continue;
            };
            let Ok(target) = fs::read_link(entry.path()) else {
                continue;
            };
            let Some(text) = target.to_str() else {
                continue;
            };
            if let Some(inode) = text
                .strip_prefix("socket:[")
                .and_then(|rest| rest.strip_suffix(']'))
            {
                socket_inodes.insert(inode.to_owned());
            }
        }
        let mut ports = std::collections::BTreeSet::new();
        for proc_file in ["/proc/net/tcp", "/proc/net/tcp6"] {
            let Ok(contents) = fs::read_to_string(proc_file) else {
                continue;
            };
            for line in contents.lines().skip(1) {
                let fields: Vec<&str> = line.split_whitespace().collect();
                if fields.len() < 10 {
                    continue;
                }
                // State "0A" is TCP_LISTEN.
                if fields[3] != "0A" || !socket_inodes.contains(fields[9]) {
                    continue;
                }
                if let Some((_, hex_port)) = fields[1].split_once(':')
                    && let Ok(port) = u16::from_str_radix(hex_port, 16)
                {
                    ports.insert(port);
                }
            }
        }
        ports
    }

    #[cfg(feature = "full-tests")]
    #[test]
    fn primary_bridge_reuses_remembered_port_falls_back_when_occupied_and_binds_one_tcp_listener() {
        let child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "private_link::tests::primary_bridge_reuses_remembered_port_falls_back_when_occupied_and_binds_one_tcp_listener_child",
                "--ignored",
                "--nocapture",
            ])
            .env("SOLSTONE_SINGLE_LISTENER_TEST_CHILD", "1")
            .status()
            .unwrap();
        assert!(child.success());
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    #[ignore = "executed in an isolated child process for /proc/net/tcp socket accounting"]
    async fn primary_bridge_reuses_remembered_port_falls_back_when_occupied_and_binds_one_tcp_listener_child()
     {
        assert_eq!(
            std::env::var("SOLSTONE_SINGLE_LISTENER_TEST_CHILD").as_deref(),
            Ok("1")
        );
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let cred = peer.credential();
        let baseline = process_listening_tcp_ports();

        let session_one = start_private_link_session(temp.path(), cred.clone(), "stream")
            .await
            .unwrap();
        let first_port = session_one.handle.port();
        let first_store = crate::journal_origin::active_store_id_for_test(temp.path()).unwrap();
        assert_ne!(first_port, 0);
        assert!(session_one.optional_handle.status().listener_active);
        assert!(!session_one.optional_handle.status().contacted);
        let added_one: std::collections::BTreeSet<u16> = process_listening_tcp_ports()
            .difference(&baseline)
            .copied()
            .collect();
        assert_eq!(
            added_one,
            std::collections::BTreeSet::from([first_port]),
            "PrivateLinkSession must bind exactly one loopback TCP listener"
        );
        peer.enqueue_response(200, br#"{"version":{"current":"2.0.104"}}"#.to_vec());
        assert_eq!(
            session_one
                .capability()
                .system_status_optional(Duration::from_secs(2))
                .await,
            Ok(Some("2.0.104".to_owned()))
        );
        assert!(!session_one.optional_handle.status().contacted);
        assert_eq!(
            crate::journal_origin::active_port_for_test(temp.path()),
            Some(first_port)
        );
        session_one.shutdown().await.unwrap();
        assert_eq!(process_listening_tcp_ports(), baseline);

        // Restarting for the same pairing reuses the remembered port and store_id with 1 listener.
        let session_two = start_private_link_session(temp.path(), cred.clone(), "stream")
            .await
            .unwrap();
        assert_eq!(session_two.handle.port(), first_port);
        let added_two: std::collections::BTreeSet<u16> = process_listening_tcp_ports()
            .difference(&baseline)
            .copied()
            .collect();
        assert_eq!(added_two, std::collections::BTreeSet::from([first_port]));
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(temp.path()).as_deref(),
            Some(first_store.as_str())
        );
        session_two.shutdown().await.unwrap();
        assert_eq!(process_listening_tcp_ports(), baseline);

        // Occupying the remembered port triggers ephemeral fallback and persists the new port.
        let blocker = TcpListener::bind(("127.0.0.1", first_port)).unwrap();
        let blocked_baseline = process_listening_tcp_ports();
        let session_three = start_private_link_session(temp.path(), cred, "stream")
            .await
            .unwrap();
        let fallback_port = session_three.handle.port();
        assert_ne!(fallback_port, 0);
        assert_ne!(fallback_port, first_port);
        let added_three: std::collections::BTreeSet<u16> = process_listening_tcp_ports()
            .difference(&blocked_baseline)
            .copied()
            .collect();
        assert_eq!(
            added_three,
            std::collections::BTreeSet::from([fallback_port])
        );
        assert_eq!(
            crate::journal_origin::active_port_for_test(temp.path()),
            Some(fallback_port)
        );
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(temp.path()).as_deref(),
            Some(first_store.as_str())
        );
        session_three.shutdown().await.unwrap();
        assert_eq!(process_listening_tcp_ports(), blocked_baseline);
        drop(blocker);
        peer.shutdown().await;
    }

    #[test]
    fn optional_http_request_rejects_framing_headers_and_injection() {
        for bad_header in [
            ("Host", "evil.example"),
            ("host", "127.0.0.1:5015"),
            ("Connection", "keep-alive"),
            ("Content-Length", "0"),
            ("Transfer-Encoding", "chunked"),
            ("Expect", "100-continue"),
            ("", "value"),
            ("Bad Header", "value"),
            ("X-Ok", "line1\r\nX-Injected: 1"),
            ("X-Ok", "line1\nline2"),
            ("X-Ok", "nul\0byte"),
        ] {
            assert!(
                build_optional_http_request("GET", "/api/system/status", &[bad_header], b"")
                    .is_err(),
                "expected rejection for header {bad_header:?}"
            );
        }
        for bad_path in ["api/no-slash", "/bad path", "/bad\r\n", "/bad\x7f"] {
            assert!(
                build_optional_http_request("GET", bad_path, &[], b"").is_err(),
                "expected rejection for path {bad_path:?}"
            );
        }
        let ok = build_optional_http_request(
            "PUT",
            "/app/tiles/api/tiles/t1/pin",
            &[("Content-Type", "application/json")],
            b"{\"pinned\":true}",
        )
        .unwrap();
        let text = String::from_utf8(ok).unwrap();
        assert!(text.starts_with("PUT /app/tiles/api/tiles/t1/pin HTTP/1.1\r\n"));
        assert!(text.contains("Content-Length: 15\r\n"));
        assert!(text.contains("Content-Type: application/json\r\n"));
    }

    #[test]
    fn optional_http_response_head_strict_parsing() {
        for bad in [
            b"HTTP/1.1 100 Continue".as_slice(),
            b"HTTP/1.1 101 Switching Protocols".as_slice(),
            b"HTTP/2 200 OK".as_slice(),
            b"HTTP/1.1 200OK".as_slice(),
            b"HTTP/1.1 20 OK".as_slice(),
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked".as_slice(),
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 5".as_slice(),
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 6".as_slice(),
            b"HTTP/1.1 200 OK\r\nContent-Length: abc".as_slice(),
            b"HTTP/1.1 200 OK\r\nContent-Length: 99999999999999999999999999999".as_slice(),
            b"HTTP/1.1 200 OK\r\nContent-Length: ".as_slice(),
            b"HTTP/1.1 200 OK\r\nNoColonLine".as_slice(),
            b"HTTP/1.1 200 OK\r\n: empty-name".as_slice(),
            b"HTTP/1.1 200 OK\r\nBad Name: val".as_slice(),
            b"HTTP/1.1 200 OK\nX-Bare-LF: 1".as_slice(),
            b"HTTP/1.1 200 OK\r\nX-Bad: \xff\xfe".as_slice(),
        ] {
            assert!(
                parse_optional_response_head(bad).is_err(),
                "expected rejection for {:?}",
                String::from_utf8_lossy(bad)
            );
        }
        let ok = parse_optional_response_head(b"HTTP/1.1 200 OK\r\nContent-Length: \t42 ").unwrap();
        assert_eq!(ok.status, StatusCode::OK);
        assert_eq!(ok.content_length, Some(42));
        let bare_code = parse_optional_response_head(b"HTTP/1.0 304").unwrap();
        assert_eq!(bare_code.status, StatusCode::NOT_MODIFIED);
        assert_eq!(bare_code.content_length, None);
    }

    #[tokio::test]
    async fn optional_http_broken_pipe_survival_and_large_roundtrip() {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

        // 1. > 128 KiB request body over 64 KiB duplex with early 502 + immediate drop survives BrokenPipe.
        let big_body = vec![b'A'; 132 * 1024];
        let head = build_optional_http_request(
            "POST",
            "/app/tiles/api/sessions/s1/data",
            &[("Content-Type", "application/json")],
            &big_body,
        )
        .unwrap();
        let (client, mut server) = tokio::io::duplex(OPTIONAL_DUPLEX_BUFFER_BYTES);
        let server_task = tokio::spawn(async move {
            server
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
            let _ = server.shutdown().await;
            drop(server);
        });
        let resp = tokio::time::timeout(
            Duration::from_secs(2),
            exchange_optional_http(client, head.clone(), big_body.clone(), |_| {
                OptionalBodyPlan::Skip
            }),
        )
        .await
        .expect("must not deadlock")
        .expect("must survive writer BrokenPipe");
        assert_eq!(resp.status, StatusCode::BAD_GATEWAY);
        server_task.await.unwrap();

        // 2. > 128 KiB request body with early 400 JSON envelope keeps status + reason_code.
        let (client, mut server) = tokio::io::duplex(OPTIONAL_DUPLEX_BUFFER_BYTES);
        let err_json = br#"{"reason_code":"bad_input"}"#;
        let server_task = tokio::spawn(async move {
            let reply = format!(
                "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                err_json.len()
            );
            server.write_all(reply.as_bytes()).await.unwrap();
            server.write_all(err_json).await.unwrap();
            let _ = server.shutdown().await;
            drop(server);
        });
        let resp = tokio::time::timeout(
            Duration::from_secs(2),
            exchange_optional_http(client, head.clone(), big_body.clone(), |_| {
                OptionalBodyPlan::CapStop {
                    limit: MAX_TILES_ERROR_BODY_BYTES,
                }
            }),
        )
        .await
        .expect("must not deadlock")
        .expect("must keep early 400 JSON body");
        assert_eq!(resp.status, StatusCode::BAD_REQUEST);
        assert_eq!(
            tiles_reason_code(resp.body.as_deref().unwrap()),
            Some("bad_input".to_owned())
        );
        server_task.await.unwrap();

        // 3. > 128 KiB request body + > 128 KiB 200 OK response body completes intact.
        let big_response = vec![b'Z'; 140 * 1024];
        let expected_response = big_response.clone();
        let (client, mut server) = tokio::io::duplex(OPTIONAL_DUPLEX_BUFFER_BYTES);
        let server_task = tokio::spawn(async move {
            let mut received = Vec::new();
            server.read_to_end(&mut received).await.unwrap();
            let reply_head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                big_response.len()
            );
            server.write_all(reply_head.as_bytes()).await.unwrap();
            server.write_all(&big_response).await.unwrap();
            server.shutdown().await.unwrap();
            received
        });
        let resp = tokio::time::timeout(
            Duration::from_secs(2),
            exchange_optional_http(client, head.clone(), big_body.clone(), |_| {
                OptionalBodyPlan::Strict { limit: 256 * 1024 }
            }),
        )
        .await
        .expect("large round trip must not deadlock")
        .unwrap();
        assert_eq!(resp.status, StatusCode::OK);
        assert_eq!(resp.body.unwrap(), expected_response);
        let received = server_task.await.unwrap();
        assert_eq!(received.len(), head.len() + big_body.len());
    }

    #[tokio::test]
    async fn optional_http_body_plans_head_bounds_and_timeout() {
        use tokio::io::AsyncWriteExt as _;

        async fn run_raw(
            wire: Vec<u8>,
            plan: OptionalBodyPlan,
        ) -> Result<OptionalHttpResponse, OptionalHttpError> {
            let head = build_optional_http_request("GET", "/test", &[], b"").unwrap();
            let (client, mut server) = tokio::io::duplex(OPTIONAL_DUPLEX_BUFFER_BYTES);
            tokio::spawn(async move {
                let _ = server.write_all(&wire).await;
                let _ = server.shutdown().await;
            });
            exchange_optional_http(client, head, Vec::new(), |_| plan).await
        }

        // 15 KiB head + 2 KiB body in one write succeeds (head_end <= 16 KiB).
        let pad_15k = "a".repeat(15 * 1024);
        let body_2k = "b".repeat(2 * 1024);
        let valid_large_head = format!(
            "HTTP/1.1 200 OK\r\nX-Pad: {pad_15k}\r\nContent-Length: {}\r\n\r\n{body_2k}",
            body_2k.len()
        );
        let ok = run_raw(
            valid_large_head.into_bytes(),
            OptionalBodyPlan::Strict { limit: 8192 },
        )
        .await
        .unwrap();
        assert_eq!(ok.body.unwrap().len(), 2 * 1024);

        // Head > 16 KiB fails as Transport.
        let pad_17k = "a".repeat(17 * 1024);
        let over_head = format!("HTTP/1.1 200 OK\r\nX-Pad: {pad_17k}\r\n\r\n");
        assert_eq!(
            run_raw(
                over_head.into_bytes(),
                OptionalBodyPlan::Strict { limit: 8192 }
            )
            .await,
            Err(OptionalHttpError::Transport)
        );

        // 204 and 304 return empty body regardless of Content-Length.
        for wire in [
            b"HTTP/1.1 204 No Content\r\nContent-Length: 99\r\n\r\n".to_vec(),
            b"HTTP/1.1 304 Not Modified\r\nContent-Length: 99\r\n\r\n".to_vec(),
        ] {
            let res = run_raw(wire, OptionalBodyPlan::Strict { limit: 16 })
                .await
                .unwrap();
            assert_eq!(res.body, Some(Vec::new()));
        }

        // Strict: declared > limit -> TooLarge; streamed > limit -> TooLarge; truncated & excess -> Transport.
        assert_eq!(
            run_raw(
                b"HTTP/1.1 200 OK\r\nContent-Length: 32\r\n\r\n".to_vec(),
                OptionalBodyPlan::Strict { limit: 16 }
            )
            .await,
            Err(OptionalHttpError::TooLarge)
        );
        assert_eq!(
            run_raw(
                format!("HTTP/1.1 200 OK\r\n\r\n{}", "x".repeat(32)).into_bytes(),
                OptionalBodyPlan::Strict { limit: 16 }
            )
            .await,
            Err(OptionalHttpError::TooLarge)
        );
        assert_eq!(
            run_raw(
                b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nshort".to_vec(),
                OptionalBodyPlan::Strict { limit: 64 }
            )
            .await,
            Err(OptionalHttpError::Transport)
        );
        assert_eq!(
            run_raw(
                b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nextrabytes".to_vec(),
                OptionalBodyPlan::Strict { limit: 64 }
            )
            .await,
            Err(OptionalHttpError::Transport)
        );

        // Skip: 4xx with huge Content-Length short-circuits cleanly without TooLarge.
        let skipped = run_raw(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 999999999\r\n\r\n".to_vec(),
            OptionalBodyPlan::Skip,
        )
        .await
        .unwrap();
        assert_eq!(skipped.status, StatusCode::NOT_FOUND);
        assert_eq!(skipped.body, None);

        // CapStop: non-2xx > 8 KiB stops cleanly; short non-2xx truncated before Content-Length -> Transport.
        let big_err = format!(
            "HTTP/1.1 400 Bad Request\r\nContent-Length: 16384\r\n\r\n{}",
            "e".repeat(16384)
        );
        let capped = run_raw(
            big_err.into_bytes(),
            OptionalBodyPlan::CapStop {
                limit: MAX_TILES_ERROR_BODY_BYTES,
            },
        )
        .await
        .unwrap();
        assert_eq!(capped.status, StatusCode::BAD_REQUEST);
        assert_eq!(capped.body.unwrap().len(), MAX_TILES_ERROR_BODY_BYTES);
        assert_eq!(
            run_raw(
                b"HTTP/1.1 400 Bad Request\r\nContent-Length: 100\r\n\r\nshort".to_vec(),
                OptionalBodyPlan::CapStop {
                    limit: MAX_TILES_ERROR_BODY_BYTES,
                }
            )
            .await,
            Err(OptionalHttpError::Transport)
        );

        // BestEffort: > 65536 declared, unbounded > 65536, and truncated all yield body=None with status preserved.
        let be_over = run_raw(
            b"HTTP/1.1 409 Conflict\r\nContent-Length: 70000\r\n\r\n".to_vec(),
            OptionalBodyPlan::BestEffort { limit: 65536 },
        )
        .await
        .unwrap();
        assert_eq!(be_over.status, StatusCode::CONFLICT);
        assert_eq!(be_over.body, None);

        let be_unbounded = run_raw(
            format!("HTTP/1.1 409 Conflict\r\n\r\n{}", "m".repeat(70000)).into_bytes(),
            OptionalBodyPlan::BestEffort { limit: 65536 },
        )
        .await
        .unwrap();
        assert_eq!(be_unbounded.status, StatusCode::CONFLICT);
        assert_eq!(be_unbounded.body, None);

        let be_trunc = run_raw(
            b"HTTP/1.1 409 Conflict\r\nContent-Length: 50\r\n\r\nshort".to_vec(),
            OptionalBodyPlan::BestEffort { limit: 65536 },
        )
        .await
        .unwrap();
        assert_eq!(be_trunc.status, StatusCode::CONFLICT);
        assert_eq!(be_trunc.body, None);

        // Timeout cancels an unresponsive server cleanly.
        let head = build_optional_http_request("GET", "/stall", &[], b"").unwrap();
        let (client, _stalled_server) = tokio::io::duplex(OPTIONAL_DUPLEX_BUFFER_BYTES);
        let timed_out = tokio::time::timeout(
            Duration::from_millis(50),
            exchange_optional_http(client, head, Vec::new(), |_| OptionalBodyPlan::Strict {
                limit: 64,
            }),
        )
        .await;
        assert!(timed_out.is_err());
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn restarted_bridge_on_remembered_port_rejects_stale_cookie_and_overwrites_on_bootstrap()
    {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let cred = peer.credential();
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();

        let owner_one = start_private_link_owner(temp.path(), cred.clone(), "stream")
            .await
            .unwrap();
        let port = owner_one.loopback_addr().port();
        let mut first_url = None;
        owner_one
            .open_journal_capability()
            .open_inner("/", |url| {
                first_url = Some(url.to_owned());
                Ok(())
            })
            .unwrap();
        let first_resp = client.get(first_url.unwrap()).send().await.unwrap();
        assert_eq!(first_resp.status(), StatusCode::FOUND);
        let old_set_cookie = first_resp
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let old_cookie_pair = old_set_cookie.split(';').next().unwrap().to_owned();
        owner_one.shutdown().await.unwrap();

        // Restart on exact same remembered port.
        let owner_two = start_private_link_owner(temp.path(), cred, "stream")
            .await
            .unwrap();
        assert_eq!(owner_two.loopback_addr().port(), port);

        // Stale cookie alone is refused with 403 on a non-bootstrap route.
        let stale_resp = client
            .get(format!("http://127.0.0.1:{port}/api/system/status"))
            .header(reqwest::header::COOKIE, &old_cookie_pair)
            .send()
            .await
            .unwrap();
        assert_eq!(stale_resp.status(), StatusCode::FORBIDDEN);
        // The page keeps unsaved work only when it can tell the app refused it.
        assert!(stale_resp.headers().contains_key("x-spl-loopback-refused"));

        // Redeeming a fresh OneTimeToken while carrying the stale cookie succeeds and overwrites it.
        let mut second_url = None;
        owner_two
            .open_journal_capability()
            .open_inner("/app/sources/", |url| {
                second_url = Some(url.to_owned());
                Ok(())
            })
            .unwrap();
        let second_resp = client
            .get(second_url.unwrap())
            .header(reqwest::header::COOKIE, &old_cookie_pair)
            .send()
            .await
            .unwrap();
        assert_eq!(second_resp.status(), StatusCode::FOUND);
        assert_eq!(
            second_resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok()),
            Some("/app/sources/")
        );
        let new_set_cookie = second_resp
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let new_cookie_pair = new_set_cookie.split(';').next().unwrap().to_owned();
        assert_ne!(new_cookie_pair, old_cookie_pair);
        assert!(new_set_cookie.contains("Path=/"));
        assert!(new_set_cookie.contains("HttpOnly"));
        assert!(new_set_cookie.contains("SameSite=Strict"));
        assert!(!new_set_cookie.to_ascii_lowercase().contains("max-age="));
        assert!(!new_set_cookie.to_ascii_lowercase().contains("expires="));

        // The new cookie authorizes a follow-up request on the same port (not 403 from bridge gate).
        let authed = client
            .get(format!("http://127.0.0.1:{port}/"))
            .header(reqwest::header::COOKIE, &new_cookie_pair)
            .send()
            .await
            .unwrap();
        assert_ne!(authed.status(), StatusCode::FORBIDDEN);

        owner_two.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn open_at_path_fallback_preserves_deep_link_refuses_deleted_pairing_and_reaps_before_wipe()
     {
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let cred = peer.credential();
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);
        persist_credential(temp.path(), &cred).unwrap();
        crate::journal_mark::write_pairing_answer(temp.path(), &pairing_id).unwrap();

        let owner = start_private_link_owner(temp.path(), cred.clone(), "stream")
            .await
            .unwrap();
        let cap = owner.open_journal_capability();
        let store_id = crate::journal_origin::active_store_id_for_test(temp.path()).unwrap();
        let store_dir = temp
            .path()
            .join(crate::journal_origin::VIEWER_STORAGE_DIRNAME)
            .join(&store_id);

        // 1. Viewer refuses with '-' (same reply as screen-reader refusal) -> fresh distinct token
        //    whose redemption redirects to the exact deep-link path/query/fragment.
        let refuse_script = temp.path().join("refuse-viewer.sh");
        fs::write(&refuse_script, "#!/bin/sh\nIFS= read -r _\nprintf '-'\n").unwrap();
        fs::set_permissions(&refuse_script, fs::Permissions::from_mode(0o755)).unwrap();

        let deep_link = "/app/sources/?view=all#add";
        let viewer_url = Arc::new(Mutex::new(None::<String>));
        let browser_url = Arc::new(Mutex::new(None::<String>));
        let viewer_url_clone = Arc::clone(&viewer_url);
        let browser_url_clone = Arc::clone(&browser_url);
        let cap_clone = cap.clone();
        let refuse_clone = refuse_script.clone();
        tokio::task::spawn_blocking(move || {
            cap_clone
                .open_at_path_with(
                    deep_link,
                    |slot, url, config| {
                        *viewer_url_clone.lock().unwrap() = Some(url.to_owned());
                        crate::journal_viewer::JournalViewer::open_program(
                            slot,
                            &refuse_clone,
                            url,
                            config,
                        )
                    },
                    |url| {
                        *browser_url_clone.lock().unwrap() = Some(url.to_owned());
                        Ok(())
                    },
                )
                .unwrap();
        })
        .await
        .unwrap();

        let first_url = viewer_url.lock().unwrap().clone().unwrap();
        let second_url = browser_url.lock().unwrap().clone().unwrap();
        assert_ne!(first_url, second_url, "fallback must mint a fresh token");
        assert!(second_url.contains(spl_core::bridge::BOOTSTRAP_ROUTE));
        assert!(!second_url.contains("?cap="));
        assert!(!second_url.contains("&cap="));

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let redirect = client.get(&second_url).send().await.unwrap();
        assert_eq!(redirect.status(), StatusCode::FOUND);
        assert_eq!(
            redirect
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok()),
            Some(deep_link)
        );

        // 2. Blocking fake viewer stays alive with resolved title & pairing storage.
        let pid_file = temp.path().join("viewer.pid");
        let title_file = temp.path().join("viewer.title");
        let hold_script = temp.path().join("hold-viewer.sh");
        fs::write(
            &hold_script,
            format!(
                "#!/bin/sh\n\
                 printf '%s' \"$$\" > '{}'\n\
                 printf '%s' \"${{SOLSTONE_JOURNAL_TITLE-}}\" > '{}'\n\
                 while IFS= read -r _; do printf '+'; done\n",
                pid_file.display(),
                title_file.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&hold_script, fs::Permissions::from_mode(0o755)).unwrap();

        let cap_hold = cap.clone();
        let hold_clone = hold_script.clone();
        tokio::task::spawn_blocking(move || {
            cap_hold
                .open_at_path_with(
                    "/",
                    |slot, url, config| {
                        crate::journal_viewer::JournalViewer::open_program(
                            slot,
                            &hold_clone,
                            url,
                            config,
                        )
                    },
                    |_| Err(()),
                )
                .unwrap();
        })
        .await
        .unwrap();
        let pid: i32 = fs::read_to_string(&pid_file).unwrap().parse().unwrap();
        assert!(test_process_alive(pid));
        let recorded_title = fs::read_to_string(&title_file).unwrap();
        assert_eq!(
            recorded_title,
            crate::journal_mark::resolve_journal_window_title(temp.path(), &cred)
        );
        assert_ne!(recorded_title.to_lowercase(), "solstone");

        // 3. Deleting credentials.json while owner is still alive refuses open and reaps viewer
        //    with zero browser fallback.
        fs::remove_file(temp.path().join(CREDENTIALS_FILENAME)).unwrap();
        let browser_called = Arc::new(AtomicBool::new(false));
        let browser_called_clone = Arc::clone(&browser_called);
        let cap_deleted = cap.clone();
        let res = tokio::task::spawn_blocking(move || {
            cap_deleted.open_at_path_with(
                "/",
                |_, _, _| panic!("viewer must not spawn after credential removal"),
                |_| {
                    browser_called_clone.store(true, Ordering::SeqCst);
                    Ok(())
                },
            )
        })
        .await
        .unwrap();
        assert!(res.is_err());
        assert!(!browser_called.load(Ordering::SeqCst));
        assert!(
            !test_process_alive(pid),
            "viewer must be reaped immediately"
        );

        // 4. Restore credential to test owner shutdown reaping blocking viewer BEFORE origin wipe.
        persist_credential(temp.path(), &cred).unwrap();
        let cap_reopen = cap.clone();
        tokio::task::spawn_blocking(move || {
            cap_reopen
                .open_at_path_with(
                    "/",
                    |slot, url, config| {
                        crate::journal_viewer::JournalViewer::open_program(
                            slot,
                            &hold_script,
                            url,
                            config,
                        )
                    },
                    |_| Err(()),
                )
                .unwrap();
        })
        .await
        .unwrap();
        let pid_two: i32 = fs::read_to_string(&pid_file).unwrap().parse().unwrap();
        assert!(test_process_alive(pid_two));
        assert!(store_dir.exists());

        owner.shutdown().await.unwrap();
        assert!(
            !test_process_alive(pid_two),
            "viewer child must be dead/reaped before origin wipe begins"
        );
        assert_eq!(
            crate::journal_origin::forget(temp.path()).unwrap(),
            crate::journal_origin::ForgetOutcome::Clean
        );
        assert!(!store_dir.exists());
        peer.shutdown().await;
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn open_at_path_presents_open_viewer_on_root_and_preserves_deep_link_gate_and_refusal_paths()
     {
        use std::sync::atomic::AtomicUsize;

        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let cred = peer.credential();
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);
        persist_credential(temp.path(), &cred).unwrap();
        crate::journal_mark::write_pairing_answer(temp.path(), &pairing_id).unwrap();

        let owner = start_private_link_owner(temp.path(), cred.clone(), "stream")
            .await
            .unwrap();
        let cap = owner.open_journal_capability();

        let log_file = temp.path().join("viewer-lines.log");
        let pid_file = temp.path().join("viewer.pid");
        let hold_script = temp.path().join("hold-log-viewer.sh");
        fs::write(
            &hold_script,
            format!(
                "#!/bin/sh\n\
                 set -eu\n\
                 printf '%s' \"$$\" > '{}'\n\
                 while IFS= read -r line; do\n\
                   printf '%s\\n' \"$line\" >> '{}'\n\
                   printf '+'\n\
                 done\n",
                pid_file.display(),
                log_file.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&hold_script, fs::Permissions::from_mode(0o755)).unwrap();

        // Before any status, an older journal and an up-to-date one look the same.
        assert_eq!(owner.capability().numbered_views(), None);
        owner
            .capability()
            .observe_tiles_status(&serde_json::json!({"capabilities": ["dashboard_window"]}));
        assert_eq!(owner.capability().numbered_views(), Some(true));
        owner
            .capability()
            .observe_tiles_status(&serde_json::json!({}));
        assert_eq!(
            owner.capability().numbered_views(),
            Some(true),
            "an unreadable status says nothing"
        );

        // Seed an explicit Off observation so Step 1's watcher does not race Step 4 with an
        // unawaited status fetch against the peer's default Off route.
        owner
            .capability()
            .observe_tiles_status(&serde_json::json!({"capabilities": []}));
        // 1. Initial root open spawns the viewer via try_viewer.
        let cap_1 = cap.clone();
        let script_1 = hold_script.clone();
        tokio::task::spawn_blocking(move || {
            cap_1
                .open_at_path_with(
                    "/",
                    |slot, url, config| {
                        crate::journal_viewer::JournalViewer::open_program(
                            slot, &script_1, url, config,
                        )
                    },
                    |_| Err(()),
                )
                .unwrap();
        })
        .await
        .unwrap();
        let initial_pid: i32 = fs::read_to_string(&pid_file).unwrap().parse().unwrap();
        assert!(test_process_alive(initial_pid));

        // 2. Subsequent plain "/" open presents existing viewer with 0 try_viewer / 0 try_browser calls.
        let viewer_calls = Arc::new(AtomicUsize::new(0));
        let browser_calls = Arc::new(AtomicUsize::new(0));
        let vc = Arc::clone(&viewer_calls);
        let bc = Arc::clone(&browser_calls);
        let cap_2 = cap.clone();
        tokio::task::spawn_blocking(move || {
            cap_2
                .open_at_path_with(
                    "/",
                    |_, _, _| {
                        vc.fetch_add(1, Ordering::SeqCst);
                        Ok(())
                    },
                    |_| {
                        bc.fetch_add(1, Ordering::SeqCst);
                        Ok(())
                    },
                )
                .unwrap();
        })
        .await
        .unwrap();
        assert_eq!(viewer_calls.load(Ordering::SeqCst), 0);
        assert_eq!(browser_calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            fs::read_to_string(&pid_file)
                .unwrap()
                .parse::<i32>()
                .unwrap(),
            initial_pid
        );
        let lines: Vec<String> = fs::read_to_string(&log_file)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains(spl_core::bridge::BOOTSTRAP_ROUTE));
        assert_eq!(lines[1], "present");

        // 3. Negative twin: explicit deep link skips "present" and navigates the same viewer PID in place.
        let deep_link = "/app/sources/?view=all#add";
        let deep_calls = Arc::new(AtomicUsize::new(0));
        let dc = Arc::clone(&deep_calls);
        let cap_3 = cap.clone();
        let script_3 = hold_script.clone();
        tokio::task::spawn_blocking(move || {
            cap_3
                .open_at_path_with(
                    deep_link,
                    |slot, url, config| {
                        dc.fetch_add(1, Ordering::SeqCst);
                        crate::journal_viewer::JournalViewer::open_program(
                            slot, &script_3, url, config,
                        )
                    },
                    |_| Err(()),
                )
                .unwrap();
        })
        .await
        .unwrap();
        assert_eq!(deep_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            fs::read_to_string(&pid_file)
                .unwrap()
                .parse::<i32>()
                .unwrap(),
            initial_pid
        );
        let lines: Vec<String> = fs::read_to_string(&log_file)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[2].contains(spl_core::bridge::BOOTSTRAP_ROUTE));

        // An older journal has no numbered views, so a number leaves the window alone.
        // With them it goes along on the line that shows the window.
        let press = |cap: &OpenJournalCapability| {
            let cap = cap.clone();
            tokio::task::spawn_blocking(move || {
                cap.open_view(&crate::journal_viewer::NumberedView::new(3, "").unwrap())
            })
        };
        peer.set_route(
            SYSTEM_STATUS_PATH,
            200,
            br#"{"capabilities":["dashboard_window"]}"#.to_vec(),
        );
        assert_eq!(press(&cap).await.unwrap(), Ok(false));
        assert_eq!(fs::read_to_string(&log_file).unwrap().lines().count(), 3);
        // The press asked again, so an updated journal is noticed.
        for _ in 0..200 {
            if owner.capability().numbered_views() == Some(true) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert_eq!(press(&cap).await.unwrap(), Ok(true));
        assert_eq!(
            fs::read_to_string(&log_file).unwrap().lines().last(),
            Some("present 3")
        );

        // 4. Changed tiles status syncs in-place via "tiles 1" on the same PID and presents
        // without restarting or calling try_viewer.
        peer.set_route(
            SYSTEM_STATUS_PATH,
            200,
            br#"{"capabilities":["tiles"],"tiles_pins_rev":"rev1"}"#.to_vec(),
        );
        owner.capability().observe_tiles_status(&serde_json::json!({
            "capabilities": ["tiles"],
            "tiles_pins_rev": "rev1"
        }));
        let restart_calls = Arc::new(AtomicUsize::new(0));
        let rc = Arc::clone(&restart_calls);
        let cap_4 = cap.clone();
        let script_4 = hold_script.clone();
        tokio::task::spawn_blocking(move || {
            cap_4
                .open_at_path_with(
                    "/",
                    |slot, url, config| {
                        rc.fetch_add(1, Ordering::SeqCst);
                        crate::journal_viewer::JournalViewer::open_program(
                            slot, &script_4, url, config,
                        )
                    },
                    |_| Err(()),
                )
                .unwrap();
        })
        .await
        .unwrap();
        assert_eq!(restart_calls.load(Ordering::SeqCst), 0);
        let kept_pid: i32 = fs::read_to_string(&pid_file).unwrap().parse().unwrap();
        assert_eq!(kept_pid, initial_pid);
        assert!(test_process_alive(initial_pid));
        let lines_after_tiles: Vec<String> = fs::read_to_string(&log_file)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert!(
            lines_after_tiles.iter().any(|line| line == "tiles 1"),
            "expected live tiles 1 push, got {lines_after_tiles:?}"
        );
        assert_eq!(
            lines_after_tiles.last().map(String::as_str),
            Some("present")
        );

        // 5. Exited viewer on "/" is reaped and restarted via try_viewer with 0 browser fallback.
        rustix::process::kill_process(
            rustix::process::Pid::from_raw(kept_pid).unwrap(),
            rustix::process::Signal::KILL,
        )
        .unwrap();
        for _ in 0..40 {
            if !test_process_alive(kept_pid) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let respawn_calls = Arc::new(AtomicUsize::new(0));
        let browser_after_exit = Arc::new(AtomicUsize::new(0));
        let rsc = Arc::clone(&respawn_calls);
        let bae = Arc::clone(&browser_after_exit);
        let cap_5 = cap.clone();
        let script_5 = hold_script.clone();
        tokio::task::spawn_blocking(move || {
            cap_5
                .open_at_path_with(
                    "/",
                    |slot, url, config| {
                        rsc.fetch_add(1, Ordering::SeqCst);
                        crate::journal_viewer::JournalViewer::open_program(
                            slot, &script_5, url, config,
                        )
                    },
                    |_| {
                        bae.fetch_add(1, Ordering::SeqCst);
                        Ok(())
                    },
                )
                .unwrap();
        })
        .await
        .unwrap();
        assert_eq!(respawn_calls.load(Ordering::SeqCst), 1);
        assert_eq!(browser_after_exit.load(Ordering::SeqCst), 0);

        // 6. '-' refusal on "present" reaps viewer, skips try_viewer (0), and falls straight to try_browser.
        let refuse_present_script = temp.path().join("refuse-present.sh");
        let refuse_pid_file = temp.path().join("refuse.pid");
        fs::write(
            &refuse_present_script,
            format!(
                "#!/bin/sh\n\
                 set -eu\n\
                 printf '%s' \"$$\" > '{}'\n\
                 while IFS= read -r line; do\n\
                   if [ \"$line\" = 'present' ]; then printf '-'; exit 0; fi\n\
                   printf '+'\n\
                 done\n",
                refuse_pid_file.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&refuse_present_script, fs::Permissions::from_mode(0o755)).unwrap();
        // End the hold viewer from step 5 so open_program spawns refuse_present_script.
        let step5_pid: i32 = fs::read_to_string(&pid_file).unwrap().parse().unwrap();
        rustix::process::kill_process(
            rustix::process::Pid::from_raw(step5_pid).unwrap(),
            rustix::process::Signal::KILL,
        )
        .unwrap();
        for _ in 0..40 {
            if !test_process_alive(step5_pid) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let cap_6a = cap.clone();
        let script_6 = refuse_present_script.clone();
        tokio::task::spawn_blocking(move || {
            cap_6a
                .open_at_path_with(
                    "/",
                    |slot, url, config| {
                        crate::journal_viewer::JournalViewer::open_program(
                            slot, &script_6, url, config,
                        )
                    },
                    |_| Err(()),
                )
                .unwrap();
        })
        .await
        .unwrap();
        let refuse_pid: i32 = fs::read_to_string(&refuse_pid_file)
            .unwrap()
            .parse()
            .unwrap();
        assert!(test_process_alive(refuse_pid));

        let refused_viewer_calls = Arc::new(AtomicUsize::new(0));
        let refused_browser_url = Arc::new(Mutex::new(None::<String>));
        let rvc = Arc::clone(&refused_viewer_calls);
        let rbu = Arc::clone(&refused_browser_url);
        let cap_6b = cap.clone();
        tokio::task::spawn_blocking(move || {
            cap_6b
                .open_at_path_with(
                    "/",
                    |_, _, _| {
                        rvc.fetch_add(1, Ordering::SeqCst);
                        Ok(())
                    },
                    |url| {
                        *rbu.lock().unwrap() = Some(url.to_owned());
                        Ok(())
                    },
                )
                .unwrap();
        })
        .await
        .unwrap();
        assert_eq!(
            refused_viewer_calls.load(Ordering::SeqCst),
            0,
            "'-' refusal on present must skip try_viewer and go straight to browser"
        );
        assert!(
            refused_browser_url
                .lock()
                .unwrap()
                .as_deref()
                .is_some_and(|u| u.contains(spl_core::bridge::BOOTSTRAP_ROUTE))
        );
        assert!(!test_process_alive(refuse_pid));

        // 7. Present succeeds even with upstream peer shut down (zero tunnel/bootstrap calls).
        let cap_7a = cap.clone();
        let script_7 = hold_script.clone();
        tokio::task::spawn_blocking(move || {
            cap_7a
                .open_at_path_with(
                    "/",
                    |slot, url, config| {
                        crate::journal_viewer::JournalViewer::open_program(
                            slot, &script_7, url, config,
                        )
                    },
                    |_| Err(()),
                )
                .unwrap();
        })
        .await
        .unwrap();
        let offline_pid: i32 = fs::read_to_string(&pid_file).unwrap().parse().unwrap();
        peer.shutdown().await;
        let cap_7b = cap.clone();
        tokio::task::spawn_blocking(move || {
            cap_7b
                .open_at_path_with(
                    "/",
                    |_, _, _| panic!("must not call try_viewer while already open"),
                    |_| panic!("must not fall back to browser while already open"),
                )
                .unwrap();
        })
        .await
        .unwrap();
        assert!(test_process_alive(offline_pid));

        // 8. OpenJournalGate::Closed while credentials.json remains on disk refuses, sends no "present",
        //    reaps the open viewer, and invokes neither try_viewer nor try_browser.
        let lines_before_close = fs::read_to_string(&log_file).unwrap().lines().count();
        if let Some(target) = cap.target.upgrade() {
            *target.gate.lock().unwrap() = OpenJournalGate::Closed;
        }
        let closed_viewer_calls = Arc::new(AtomicUsize::new(0));
        let closed_browser_calls = Arc::new(AtomicUsize::new(0));
        let cvc = Arc::clone(&closed_viewer_calls);
        let cbc = Arc::clone(&closed_browser_calls);
        let cap_8 = cap.clone();
        let closed_result = tokio::task::spawn_blocking(move || {
            cap_8.open_at_path_with(
                "/",
                |_, _, _| {
                    cvc.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
                |_| {
                    cbc.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
            )
        })
        .await
        .unwrap();
        assert!(closed_result.is_err());
        assert_eq!(closed_viewer_calls.load(Ordering::SeqCst), 0);
        assert_eq!(closed_browser_calls.load(Ordering::SeqCst), 0);
        assert!(!test_process_alive(offline_pid));
        assert_eq!(
            fs::read_to_string(&log_file).unwrap().lines().count(),
            lines_before_close,
            "Closed gate must not write present"
        );

        owner.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn folder_photos_v2_capability_and_scoped_header_capture() {
        use crate::folders::wire::{FolderTransport, LinkTransport};
        use crate::upload::UploadClient;
        use solstone_folder_sync::worker::{Capability, Journal as FolderJournal};

        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let cred = peer.credential();
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);
        persist_credential(temp.path(), &cred).unwrap();
        crate::journal_mark::write_pairing_answer(temp.path(), &pairing_id).unwrap();

        let owner = start_private_link_owner(temp.path(), cred, "stream")
            .await
            .unwrap();
        let cap = owner.capability();
        let cfg = crate::config::Config::default();
        let client = UploadClient::new(
            &cfg,
            cap.clone(),
            Arc::new(crate::test_support::MutableClock::new(0.0, 0.0)),
        );
        let transport = LinkTransport::new(Arc::new(client));

        // 1. New v2-only capability (`folder_photos_v2` without legacy `folder_photos`) -> Supported.
        peer.set_route(
            "/api/system/status",
            200,
            br#"{"capabilities":["folder","folder_photos_v2"]}"#.to_vec(),
        );
        assert_eq!(transport.capability().await, Capability::Supported);
        assert_eq!(
            transport.folder_photos_capability().await,
            Capability::Supported
        );
        // Uncached fresh probe also accepts v2-only.
        assert_eq!(
            transport.folder_photos_capability().await,
            Capability::Supported
        );

        // 2. Legacy-only capability (`folder_photos`) -> Supported.
        peer.set_route(
            "/api/system/status",
            200,
            br#"{"capabilities":["folder","folder_photos"]}"#.to_vec(),
        );
        assert_eq!(transport.capability().await, Capability::Supported);
        assert_eq!(
            transport.folder_photos_capability().await,
            Capability::Supported
        );
        assert_eq!(
            transport.folder_photos_capability().await,
            Capability::Supported
        );

        // 3. Neither marker -> NotListed.
        peer.set_route(
            "/api/system/status",
            200,
            br#"{"capabilities":["folder"]}"#.to_vec(),
        );
        assert_eq!(transport.capability().await, Capability::Supported);
        assert_eq!(
            transport.folder_photos_capability().await,
            Capability::NotListed
        );
        assert_eq!(
            transport.folder_photos_capability().await,
            Capability::NotListed
        );

        // 4. All 8 scoped /app/devices/ingest/folder/photos/* routes send X-Solstone-Folder-Photos: 2,
        //    while ordinary folder routes do NOT.
        let ok_body = br#"{"ok":true}"#.to_vec();
        let scoped_paths = [
            "/app/devices/ingest/folder/photos/scan/start",
            "/app/devices/ingest/folder/photos/scan/batch",
            "/app/devices/ingest/folder/photos/scan/finish",
            "/app/devices/ingest/folder/photos/scan/changes",
            "/app/devices/ingest/folder/photos/status",
            "/app/devices/ingest/folder/photos/configure",
            "/app/devices/ingest/folder/photos/wanted",
            "/app/devices/ingest/folder/photos/non-copy",
        ];
        for p in scoped_paths {
            peer.set_route(p, 200, ok_body.clone());
        }
        peer.set_route(
            "/app/devices/ingest/folder/facets",
            200,
            br#"{"facets":[]}"#.to_vec(),
        );

        let dummy = serde_json::json!({"folder_id": "photos-1"});
        let _ = cap.folder_photos_scan_start(&dummy).await;
        let _ = cap.folder_photos_scan_batch(&dummy).await;
        let _ = cap.folder_photos_scan_finish(&dummy).await;
        let _ = cap.folder_photos_scan_changes(&dummy).await;
        let _ = cap.folder_photos_status(&dummy).await;
        let _ = cap.folder_photos_configure(&dummy).await;
        let _ = cap.folder_photos_wanted("photos-1", 10).await;
        let _ = cap.folder_photos_non_copy(&dummy).await;
        let _ = cap.journal_facets().await;

        let reqs = peer.requests();
        let mut seen_scoped = 0usize;
        for p in scoped_paths {
            let matching: Vec<_> = reqs
                .iter()
                .filter(|r| r.path == p || r.path.starts_with(&format!("{p}?")))
                .collect();
            assert_eq!(matching.len(), 1, "expected 1 request to {p}");
            let header_val = matching[0]
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("x-solstone-folder-photos"))
                .map(|(_, v)| v.as_str());
            assert_eq!(
                header_val,
                Some("2"),
                "scoped route {p} must send X-Solstone-Folder-Photos: 2, got headers {:?}",
                matching[0].headers
            );
            seen_scoped += 1;
        }
        assert_eq!(seen_scoped, 8);

        let facets_req = reqs
            .iter()
            .find(|r| r.path == "/app/devices/ingest/folder/facets")
            .expect("facets request recorded");
        assert!(
            !facets_req
                .headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("x-solstone-folder-photos")),
            "ordinary folder route must NOT carry X-Solstone-Folder-Photos"
        );

        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[test]
    fn build_notice_request_and_optional_query_guards_enforce_boundaries() {
        let cred = "pair+secret/token";
        let (path, query, timeout) = build_notice_request(NoticeRead::Probe, cred).unwrap();
        assert_eq!(path, "/api/notifications");
        assert_eq!(query.as_deref(), Some("limit=1"));
        assert_eq!(timeout, SYSTEM_STATUS_TIMEOUT);

        let (path, query, timeout) = build_notice_request(
            NoticeRead::Changes {
                generation: "g1".into(),
                since: 10,
                wait: 25,
            },
            cred,
        )
        .unwrap();
        assert_eq!(path, "/api/notifications/changes");
        assert_eq!(query.as_deref(), Some("generation=g1&since=10&wait=25"));
        assert_eq!(timeout, notice_changes_timeout(25));
        assert!(timeout > Duration::from_secs(25));

        let id = "0123456789abcdef0123456789abcdef";
        let (path, query, _) = build_notice_request(NoticeRead::Detail(id.into()), cred).unwrap();
        assert_eq!(path, format!("/api/notifications/{id}"));
        assert_eq!(query, None);
        assert!(build_notice_request(NoticeRead::Detail("NOT-HEX".into()), cred).is_err());

        // Rejects pairing credential (raw or percent-encoded) in generation, and malformed queries.
        assert!(
            build_notice_request(
                NoticeRead::Changes {
                    generation: "pair-token".into(),
                    since: 1,
                    wait: 0,
                },
                "pair-token"
            )
            .is_err()
        );
        assert!(
            build_notice_request(
                NoticeRead::Changes {
                    generation: percent_encode_query(cred),
                    since: 1,
                    wait: 0,
                },
                cred
            )
            .is_err()
        );
        for bad_query in [
            "generation=&since=1&wait=0",
            "generation=a&b&since=1&wait=0",
            "generation=g1&since=1#2&wait=0",
            "generation=g1&since=1%23&wait=0",
            "generation=g1&since=1&wait=26",
            "generation=g1&since=1&wait=00",
            "generation=g1&since=1&wait=0&extra=1",
            "limit=1&extra=1",
        ] {
            assert!(admit_notice_query(bad_query, cred).is_err(), "{bad_query}");
        }

        // Generic optional-query guard rejects empty, whitespace, control bytes, `?`, and `#`.
        assert!(admit_optional_query("limit=1").is_ok());
        assert!(admit_optional_query("generation=g1&since=10&wait=25").is_ok());
        for bad in ["", "a=1 b=2", "a=1\r\n", "a=1?b=2", "a=1#frag"] {
            assert!(admit_optional_query(bad).is_err(), "{bad}");
        }

        // `confine_path` refuses any path carrying `?` or `#`.
        let origin = Url::parse("https://journal.invalid/").unwrap();
        assert!(
            confine_path(
                &origin,
                "/api/notifications/changes?generation=g1&since=10&wait=25"
            )
            .is_err()
        );
        assert!(confine_path(&origin, "/api/notifications#frag").is_err());
        assert_eq!(notice_status_for_classify(502, true), 403);
        assert_eq!(notice_status_for_classify(502, false), 502);
    }

    #[tokio::test]
    async fn exchange_optional_http_sends_confined_query_and_reads_error_body() {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

        let origin = Url::parse("https://journal.invalid/").unwrap();
        let (path, query, _) = build_notice_request(NoticeRead::Probe, "cred").unwrap();
        let confined = confine_path(&origin, &path).unwrap();
        let target = format!("{}?{}", confined.path(), query.unwrap());
        let request_head = build_optional_http_request("GET", &target, &[], &[]).unwrap();
        let locked = r#"{"reason_code":"locked"}"#;
        let response = format!(
            "HTTP/1.1 403 Forbidden\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{locked}",
            locked.len()
        )
        .into_bytes();

        let (client, mut server) = tokio::io::duplex(OPTIONAL_DUPLEX_BUFFER_BYTES);
        let server_task = tokio::spawn(async move {
            let mut received = Vec::new();
            let _ = server.read_to_end(&mut received).await;
            let _ = server.write_all(&response).await;
            let _ = server.shutdown().await;
            received
        });

        let exchanged = exchange_optional_http(client, request_head, Vec::new(), |head| {
            if head.status.is_success() {
                OptionalBodyPlan::Strict { limit: 1024 * 1024 }
            } else {
                OptionalBodyPlan::CapStop {
                    limit: MAX_TILES_ERROR_BODY_BYTES,
                }
            }
        })
        .await
        .expect("duplex exchange");

        let received = server_task.await.unwrap();
        let line = String::from_utf8_lossy(&received)
            .split("\r\n")
            .next()
            .unwrap_or("")
            .to_owned();
        assert_eq!(line, "GET /api/notifications?limit=1 HTTP/1.1");
        assert_eq!(exchanged.status, StatusCode::FORBIDDEN);
        assert_eq!(exchanged.body.as_deref(), Some(locked.as_bytes()));
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn page_wake_bypasses_cached_status_and_forwards_sleep() {
        for refusal in [401, 403] {
            check_page_events(refusal).await;
        }
    }

    #[cfg(feature = "full-tests")]
    async fn check_page_events(refusal: u16) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let peer = PrivateLinkPeer::start().await;
        peer.set_route(SYSTEM_STATUS_PATH, 200, b"{}".to_vec());
        let temp = tempfile::tempdir().unwrap();
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let cap = owner.capability();
        cap.system_status_info().await.unwrap();
        assert!(cap.fresh_tiles_status(Duration::MAX).is_some());
        let (local, remote) = std::os::unix::net::UnixStream::pair().unwrap();
        local.set_nonblocking(true).unwrap();
        remote.set_nonblocking(true).unwrap();
        let mut page = tokio::net::UnixStream::from_std(remote).unwrap();
        let refresh = Arc::new(tokio::sync::Notify::new());
        let (sleep, state) = tokio::sync::watch::channel(false);
        let watcher = tokio::spawn(OpenJournalCapability::page_events(
            local,
            refresh.clone(),
            cap.clone(),
            state,
        ));
        tokio::time::timeout(Duration::from_secs(10), async {
            sleep.send(true).unwrap();
            assert_eq!(page.read_u8().await.unwrap(), b'S');
            page.write_all(b"H").await.unwrap();
            sleep.send(false).unwrap();
            assert_eq!(page.read_u8().await.unwrap(), b'D');
            peer.set_route(SYSTEM_STATUS_PATH, 503, vec![]);
            page.write_all(b"VW").await.unwrap();
            assert_eq!(page.read_u8().await.unwrap(), b'U');
            peer.set_route(SYSTEM_STATUS_PATH, 200, b"{}".to_vec());
            page.write_all(b"W").await.unwrap();
            assert_eq!(page.read_u8().await.unwrap(), b'A');
            cap.forget_tiles_status();
            peer.set_route(SYSTEM_STATUS_PATH, 503, vec![]);
            refresh.notify_one();
            assert_eq!(page.read_u8().await.unwrap(), b'U');
            peer.set_route(SYSTEM_STATUS_PATH, 200, b"{}".to_vec());
            refresh.notify_one();
            assert_eq!(page.read_u8().await.unwrap(), b'A');
            // Hold the periodic reply. The primary read must arrive and
            // complete before we let that reply through.
            cap.forget_tiles_status();
            let gate = Arc::new(AtomicBool::new(false));
            let before = peer.requests().len();
            let selected = Arc::new(tokio::sync::Notify::new());
            let held = gate.clone();
            let staged = selected.clone();
            let first = AtomicBool::new(true);
            peer.set_handler(move |request| {
                if request.path != SYSTEM_STATUS_PATH || !first.swap(false, Ordering::AcqRel) {
                    return None;
                }
                let response = crate::private_link_test_peer::PeerResponse::plain(503, vec![])
                    .with_nonblocking_gate(held.clone());
                staged.notify_one();
                Some(response)
            });
            refresh.notify_one();
            selected.notified().await;
            page.write_all(b"W").await.unwrap();
            peer.wait_for_requests(before + 2).await;
            assert_eq!(page.read_u8().await.unwrap(), b'A');
            gate.store(true, Ordering::Release);
            peer.notify_response_gates();
            peer.set_route(SYSTEM_STATUS_PATH, refusal, vec![]);
            page.write_all(b"W").await.unwrap();
            assert_eq!(page.read_u8().await.unwrap(), b'R');
            assert!(watcher.await.unwrap(), "the owner is told");
        })
        .await
        .unwrap();
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn only_a_window_on_screen_is_taken_from_its_owner() {
        use tokio::io::AsyncWriteExt;
        let peer = PrivateLinkPeer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let cap = owner.capability();
        for (status, removed, sent, told) in [
            (200, false, "", false),
            (503, false, "", false),
            (403, false, "", true),
            (403, false, "H", false),
            (200, true, "", true),
            (200, true, "H", false),
            (200, true, "HV", true),
        ] {
            peer.set_route(SYSTEM_STATUS_PATH, status, b"{}".to_vec());
            if removed {
                cap.facts().publish(LinkFact::TerminalRevocation);
            }
            let (local, remote) = std::os::unix::net::UnixStream::pair().unwrap();
            local.set_nonblocking(true).unwrap();
            remote.set_nonblocking(true).unwrap();
            let mut page = tokio::net::UnixStream::from_std(remote).unwrap();
            page.write_all(sent.as_bytes()).await.unwrap();
            drop(page);
            let (_sleep, state) = tokio::sync::watch::channel(false);
            let taken = tokio::time::timeout(
                Duration::from_secs(10),
                OpenJournalCapability::page_events(
                    local,
                    Arc::new(tokio::sync::Notify::new()),
                    cap.clone(),
                    state,
                ),
            )
            .await
            .unwrap();
            assert_eq!(taken, told, "{status}, removed {removed}, sent {sent:?}");
        }
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn plain_thread_cold_launch_and_live_http_status_flips_drive_viewer_tiles() {
        let peer = PrivateLinkPeer::start().await;
        peer.set_route(
            SYSTEM_STATUS_PATH,
            200,
            br#"{"capabilities":["tiles"],"tiles_pins_rev":"rev1"}"#.to_vec(),
        );
        let temp = tempfile::tempdir().unwrap();
        let cred = peer.credential();
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);
        persist_credential(temp.path(), &cred).unwrap();
        crate::journal_mark::write_pairing_answer(temp.path(), &pairing_id).unwrap();

        let owner = start_private_link_owner(temp.path(), cred, "stream")
            .await
            .unwrap();
        owner
            .open_journal_target
            .context
            .as_ref()
            .unwrap()
            .poll_interval_ms
            .store(40, Ordering::Release);
        // Ensure cold-launch state: no cached status yet.
        owner.capability().forget_tiles_status();
        assert!(
            owner
                .capability()
                .fresh_tiles_status(Duration::MAX)
                .is_none()
        );

        let log_file = temp.path().join("cold-viewer.log");
        let pid_file = temp.path().join("cold-viewer.pid");
        let hold_script = temp.path().join("cold-viewer.sh");
        fs::write(
            &hold_script,
            format!(
                "#!/bin/sh\n\
                 set -eu\n\
                 printf '%s' \"$$\" > '{}'\n\
                 while IFS= read -r line; do\n\
                   printf '%s\\n' \"$line\" >> '{}'\n\
                   printf '+'\n\
                 done\n",
                pid_file.display(),
                log_file.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&hold_script, fs::Permissions::from_mode(0o755)).unwrap();

        // Launch from a plain std::thread (matching open_from_tray outside Tokio).
        let cap = owner.open_journal_capability();
        let script_cold = hold_script.clone();
        std::thread::spawn(move || {
            cap.open_at_path_with(
                "/",
                |slot, url, config| {
                    crate::journal_viewer::JournalViewer::open_program(
                        slot,
                        &script_cold,
                        url,
                        config,
                    )
                },
                |_| Err(()),
            )
            .unwrap();
        })
        .join()
        .expect("plain std::thread cold launch must not panic");

        // Watcher starts on captured Tokio handle, fetches real /api/system/status, pushes "tiles 1".
        let mut saw_tiles_1 = false;
        for _ in 0..80 {
            if let Ok(text) = fs::read_to_string(&log_file)
                && text.lines().any(|line| line == "tiles 1")
            {
                saw_tiles_1 = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(
            saw_tiles_1,
            "cold-launch watcher must push tiles 1 after status read"
        );
        assert!(owner.open_journal_target.watcher_active_for_test());
        assert_eq!(owner.open_journal_target.watcher_spawns_for_test(), 1);

        // Repeated present deduplicates watcher cleanly.
        let cap_again = owner.open_journal_capability();
        let script_again = hold_script.clone();
        tokio::task::spawn_blocking(move || {
            cap_again
                .open_at_path_with(
                    "/",
                    |slot, url, config| {
                        crate::journal_viewer::JournalViewer::open_program(
                            slot,
                            &script_again,
                            url,
                            config,
                        )
                    },
                    |_| Err(()),
                )
                .unwrap();
        })
        .await
        .unwrap();
        assert_eq!(owner.open_journal_target.watcher_spawns_for_test(), 1);

        // Flip HTTP status OFF -> periodic poll pushes "tiles 0".
        peer.set_route(SYSTEM_STATUS_PATH, 200, br#"{"capabilities":[]}"#.to_vec());
        let mut saw_tiles_0 = false;
        for _ in 0..80 {
            if let Ok(text) = fs::read_to_string(&log_file)
                && text.lines().any(|line| line == "tiles 0")
            {
                saw_tiles_0 = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(saw_tiles_0, "status poll flip to Off must push tiles 0");

        // Flip HTTP status back ON -> periodic poll pushes a second "tiles 1".
        peer.set_route(
            SYSTEM_STATUS_PATH,
            200,
            br#"{"capabilities":["tiles"],"tiles_pins_rev":"rev2"}"#.to_vec(),
        );
        let mut saw_second_on = false;
        for _ in 0..80 {
            if let Ok(text) = fs::read_to_string(&log_file)
                && text.lines().filter(|line| *line == "tiles 1").count() >= 2
            {
                saw_second_on = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(
            saw_second_on,
            "status poll flip back to On must push tiles 1"
        );

        // Killing the viewer makes the watcher exit and clear watcher_active.
        let viewer_pid: i32 = fs::read_to_string(&pid_file).unwrap().parse().unwrap();
        rustix::process::kill_process(
            rustix::process::Pid::from_raw(viewer_pid).unwrap(),
            rustix::process::Signal::KILL,
        )
        .unwrap();
        let mut cleared = false;
        for _ in 0..80 {
            if !owner.open_journal_target.watcher_active_for_test() {
                cleared = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(cleared, "watcher must exit cleanly after viewer exits");
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn fence_credentials_blocks_credential_writes_while_allowing_metadata_until_shutdown() {
        let temp = tempfile::tempdir().unwrap();
        let state_dir = temp.path().join("state");
        fs::create_dir_all(&state_dir).unwrap();
        let peer = PrivateLinkPeer::start().await;
        let cred_path = temp.path().join(CREDENTIALS_FILENAME);
        let sentinel = br#"{"spl2":"sentinel"}"#;
        fs::write(&cred_path, sentinel).unwrap();

        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let cap = session.capability();
        let writer = cap.writer();
        let opener = cap.opener();
        let facts = cap.facts();
        let epoch = facts.association_epoch();
        facts.publish_with_source(
            LinkFact::CarrierProven,
            1,
            false,
            Some((epoch, &opener.shutdown_fenced)),
        );

        // Seed matching pending reconciliations so retry_durable_reconciliation_if_pending
        // would overwrite `sentinel` if credential fencing were absent.
        let future = jiff::Timestamp::now().as_second() + 3600;
        let access_gen = writer.access_mutation_generation();
        let pid = writer.pairing_id().to_owned();
        let mut ready_cred = peer.credential();
        ready_cred.relay_origin = Some("https://link.solstone.app".into());
        ready_cred.device_token = Some("tok".into());
        ready_cred.device_token_expires_at = Some(future);
        *writer.durable_clear_pending.lock().unwrap() = Some(DurableClearPending {
            pairing_id: pid.clone(),
            access_mutation_generation: access_gen,
        });
        *writer.durable_ready_pending.lock().unwrap() = Some(DurableReadyPending {
            pairing_id: pid.clone(),
            access_mutation_generation: access_gen,
            credential: ready_cred,
        });

        writer.fence_credentials();

        let inc = opener.relay_incarnation.load(Ordering::Acquire);
        let hook_epoch = writer.live_hook_epoch.load(Ordering::Acquire);
        writer.commit_mandatory_refresh(&pid, hook_epoch, "tok", future);
        use tokio::time::Instant;
        let access_attempt = writer.access_attempt(Instant::now() + Duration::from_secs(5));
        let access_lease = access_attempt.lease.clone();
        assert!(
            writer
                .commit_optional_relay_with_attempt(
                    &opener,
                    &pid,
                    access_gen,
                    inc,
                    "https://link.solstone.app",
                    "tok",
                    future,
                    Some(&access_lease),
                )
                .is_err()
        );
        assert!(
            writer
                .commit_optional_clear_with_attempt(
                    &opener,
                    &pid,
                    access_gen,
                    inc,
                    Some(&access_lease),
                )
                .is_err()
        );
        assert_eq!(
            writer.commit_dial_endpoints_with_attempt(
                &access_lease,
                &pid,
                vec![EndpointAddr {
                    host: "192.0.2.10".into(),
                    port: 7657,
                }],
                crate::private_link_access::EndpointPath::Unknown,
            ),
            crate::private_link_access::EndpointCommit::Stale
        );
        assert_eq!(
            writer.retry_durable_reconciliation_if_pending(&opener),
            Ok(false)
        );
        assert!(writer.durable_clear_pending.lock().unwrap().is_some());
        assert!(writer.durable_ready_pending.lock().unwrap().is_some());
        assert_eq!(fs::read(&cred_path).unwrap(), sentinel);

        // Metadata and about sidecars succeed while only credentials are fenced.
        let meta_attempt = writer.metadata_attempt(Instant::now() + Duration::from_secs(5));
        let meta_lease = meta_attempt.lease.clone();
        let about = crate::about::About {
            protocol_version: 1,
            version: "2.0.99".into(),
            build: None,
            os: "linux".into(),
            os_version: "1".into(),
            arch: "x86_64".into(),
            about: crate::about::render_line("journal", "2.0.99", None, "linux", "1", "x86_64"),
        };
        assert_eq!(
            writer.publish_metadata(
                &meta_lease,
                epoch,
                &state_dir,
                "2.0.99",
                Some("home"),
                false
            ),
            Ok(())
        );
        assert_eq!(
            writer.publish_about(&meta_lease, epoch, &state_dir, &about),
            Ok(())
        );
        assert_eq!(
            crate::sync_health::load_paired_journal_version(&state_dir)
                .unwrap()
                .version,
            "2.0.99"
        );
        assert!(fs::read(&cred_path).unwrap() == sentinel);

        // After shutdown fencing, metadata and about writes fail too.
        writer.fence_shutdown();
        let meta_attempt2 = writer.metadata_attempt(Instant::now() + Duration::from_secs(5));
        let meta_lease2 = meta_attempt2.lease.clone();
        assert_eq!(
            writer.publish_metadata(&meta_lease2, epoch, &state_dir, "2.0.100", None, true),
            Err(())
        );
        assert_eq!(
            writer.publish_about(&meta_lease2, epoch, &state_dir, &about),
            Err(())
        );

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }
}
