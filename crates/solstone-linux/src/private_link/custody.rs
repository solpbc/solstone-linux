// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Inactive SPL/2 storage. One writer owns this slot through the
//! entire attempt. The opaque snapshot binds decisions to what was shown.
use super::{CREDENTIALS_FILENAME, PRIVATE_STATE_LOCK_FILENAME, PrivateStateLock, SlotSyncState};
use crate::private_file::{
    DurableWriteFault, DurableWriteStage, NoWriteFault, atomic_write_bytes_guarded,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Read,
    net::Ipv4Addr,
    os::unix::fs::MetadataExt,
    path::Path,
    sync::{Arc, Mutex},
};
use zeroize::{Zeroize, Zeroizing};

pub(super) const LIMIT: u64 = 1024 * 1024;
type Digest = [u8; 32];
#[derive(Debug)]
pub(super) struct Unavailable;
type Result<T> = std::result::Result<T, Unavailable>;

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Identity {
    pub jid: String,
    pub handle: [u8; 16],
    pub cid: Digest,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hosted {
    pub origin: String,
    pub bundle: Vec<u8>,
}

impl Drop for Hosted {
    fn drop(&mut self) {
        self.bundle.zeroize();
    }
}

/// Supplied only by the verified enrollment callback with the local key.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Direct {
    pub identity: Identity,
    pub ca: Vec<u8>,
    pub leaf: Vec<u8>,
    pub private_key: Vec<u8>,
    pub device: Digest,
    pub addresses: Vec<Ipv4Addr>,
    pub port: u16,
    // Preserve the checksum of existing 07 records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosted: Option<Hosted>,
    // Only a verified owner-socket enrollment may set this. A pasted
    // link to loopback still needs the ordinary comparison prompt.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub local: bool,
}

impl Drop for Direct {
    fn drop(&mut self) {
        self.private_key.zeroize();
        self.device.zeroize();
    }
}

impl Direct {
    fn valid(&self) -> bool {
        (!self.local || (self.hosted.is_none() && self.addresses == [Ipv4Addr::LOCALHOST]))
            && !self.private_key.is_empty()
            && !self.leaf.is_empty()
            && spl_core::ca::sha256(&self.leaf) == self.identity.cid
            && spl_core::ca::extract_spki_der(&self.ca)
                .ok()
                .and_then(|key| spl_core::relay_window::jid_from_spki(&key).ok())
                .is_some_and(|jid| jid == self.identity.jid)
            && match &self.hosted {
                None => {
                    self.port != 0
                        && (1..=4).contains(&self.addresses.len())
                        && self
                            .addresses
                            .iter()
                            .all(|ip| (1..224).contains(&ip.octets()[0]))
                }
                Some(route) => {
                    // Validate the stored binding independently of freshness.
                    // Expiry blocks the dial, not local inspection or abandonment.
                    use spl_core::pairlink::v2::{Access, Route};
                    self.addresses.is_empty()
                        && self.port == 0
                        && Access::decode(
                            &route.bundle,
                            &Route::Relay(route.origin.clone()),
                            &self.identity.jid,
                            0,
                        )
                        .is_some()
                }
            }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Unconfirmed,
    Approved,
    Confirmed,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Record {
    Vacant,
    Paired { direct: Box<Direct>, state: State },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRecord {
    spl2: Record,
    // Detect damaged bytes. This is not authentication against the owner.
    checksum: Digest,
}

impl Record {
    fn digest(&self) -> Result<Digest> {
        let bytes = Zeroizing::new(serde_json::to_vec(self).map_err(|_| Unavailable)?);
        Ok(spl_core::ca::sha256(&bytes))
    }
}

pub(super) struct Snapshot {
    attempt: Arc<()>,
    record: Record,
    revision: Option<Digest>,
}
impl Snapshot {
    #[cfg(feature = "spl2")]
    pub fn matches_bytes(&self, bytes: &[u8]) -> bool {
        self.revision == Some(spl_core::ca::sha256(bytes))
    }

    #[cfg(feature = "spl2")]
    pub fn state(&self) -> Option<State> {
        match &self.record {
            Record::Paired { state, .. } => Some(*state),
            Record::Vacant => None,
        }
    }

    #[cfg(feature = "spl2")]
    pub fn confirmed(&self) -> Option<&Direct> {
        match &self.record {
            Record::Paired {
                direct,
                state: State::Confirmed,
            } => Some(direct),
            _ => None,
        }
    }

    #[cfg(feature = "spl2")]
    pub fn local(&self) -> bool {
        matches!(&self.record, Record::Paired {direct, ..} if direct.local)
    }

    pub fn identity(&self) -> Option<&Identity> {
        match &self.record {
            Record::Paired { direct, .. } => Some(&direct.identity),
            Record::Vacant => None,
        }
    }
}

pub(super) enum Action {
    Approve,
    Mismatch,
    Abandon,
    TrafficOk,
    Revoked,
}

pub(super) struct Proof {
    pub device: Digest,
    pub confirmed: bool,
    pub addresses: Vec<Ipv4Addr>,
    pub port: u16,
    pub hosted: Option<Hosted>,
}

impl Drop for Proof {
    fn drop(&mut self) {
        self.device.zeroize();
    }
}

pub(super) enum KeyedDisk {
    Vacant,
    Held(Box<Direct>),
    Confirmed(Box<Direct>),
}

pub(super) struct Slot {
    attempt: Arc<()>,
    lock: PrivateStateLock,
    fault: Box<dyn DurableWriteFault>,
}

impl Slot {
    pub fn acquire(root: &Path) -> Result<Self> {
        Ok(Self::with_lock(
            PrivateStateLock::acquire(root).map_err(|_| Unavailable)?,
        ))
    }

    pub fn with_lock(lock: PrivateStateLock) -> Self {
        Self {
            attempt: Arc::new(()),
            lock,
            fault: Box::new(NoWriteFault),
        }
    }
    #[cfg(all(test, feature = "full-tests"))]
    pub(super) fn set_fault(&mut self, fault: impl DurableWriteFault + 'static) {
        self.fault = Box::new(fault);
    }

    fn root(&self) -> Result<File> {
        let root = &self.lock.canonical_root;
        let folder = File::open(root).map_err(|_| Unavailable)?;
        let dir = folder.metadata().map_err(|_| Unavailable)?;
        let held = self.lock._file.metadata().map_err(|_| Unavailable)?;
        let current = fs::symlink_metadata(root.join(PRIVATE_STATE_LOCK_FILENAME))
            .map_err(|_| Unavailable)?;
        if !dir.is_dir()
            || dir.mode() & 0o7777 != 0o700
            || dir.uid() != rustix::process::geteuid().as_raw()
            || held.nlink() != 1
            || (held.dev(), held.ino()) != (current.dev(), current.ino())
        {
            return Err(Unavailable);
        }
        Ok(folder)
    }
    pub fn probe(root: &Path) -> Result<Option<Zeroizing<Vec<u8>>>> {
        use rustix::fs::{Mode, OFlags, open};
        let flags = OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
        match open(root, flags, Mode::empty()) {
            Ok(fd) => Self::read_at(&File::from(fd), false),
            Err(rustix::io::Errno::NOENT) => Ok(None),
            Err(_) => Err(Unavailable),
        }
    }

    fn read_at(dir: &File, sync: bool) -> Result<Option<Zeroizing<Vec<u8>>>> {
        use rustix::fs::{Mode, OFlags, openat};
        let found = match openat(
            dir,
            CREDENTIALS_FILENAME,
            OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(fd) => {
                let file = File::from(fd);
                let meta = file.metadata().map_err(|_| Unavailable)?;
                if !meta.is_file()
                    || meta.uid() != rustix::process::geteuid().as_raw()
                    || meta.mode() & 0o7777 != 0o600
                    || meta.nlink() != 1
                    || meta.len() > LIMIT
                {
                    return Err(Unavailable);
                }
                let mut bytes = Zeroizing::new(Vec::new());
                (&file)
                    .take(LIMIT + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| Unavailable)?;
                if bytes.len() as u64 != meta.len() {
                    return Err(Unavailable);
                }
                if sync {
                    file.sync_all().map_err(|_| Unavailable)?;
                }
                Some(bytes)
            }
            Err(rustix::io::Errno::NOENT) => None,
            Err(_) => return Err(Unavailable),
        };
        Ok(found)
    }

    fn bytes(&self, sync: bool) -> Result<Option<Zeroizing<Vec<u8>>>> {
        let dir = self.root()?;
        let found = Self::read_at(&dir, sync)?;
        if sync {
            self.fault
                .before(DurableWriteStage::DirSync)
                .and_then(|()| dir.sync_all())
                .map_err(|_| Unavailable)?;
        }
        Ok(found)
    }

    fn decode(bytes: &[u8]) -> Result<Record> {
        let FileRecord { spl2, checksum } =
            serde_json::from_slice(bytes).map_err(|_| Unavailable)?;
        if spl2.digest()? != checksum
            || matches!(&spl2,Record::Paired{direct,..} if !direct.valid())
        {
            return Err(Unavailable);
        }
        Ok(spl2)
    }

    /// Validate and decode a keyed slot from an already-opened descriptor without re-reading.
    pub(super) fn decode_public(root: &Path, file: &File, bytes: &[u8]) -> Result<KeyedDisk> {
        use rustix::fs::{AtFlags, Mode, OFlags, open, statat};
        let meta = file.metadata().map_err(|_| Unavailable)?;
        if !meta.is_file()
            || meta.uid() != rustix::process::geteuid().as_raw()
            || meta.mode() & 0o7777 != 0o600
            || meta.nlink() != 1
            || meta.len() > LIMIT
            || bytes.len() as u64 != meta.len()
        {
            return Err(Unavailable);
        }
        let dir = open(
            root,
            OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| Unavailable)?;
        let stat = statat(&dir, CREDENTIALS_FILENAME, AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|_| Unavailable)?;
        if (stat.st_dev, stat.st_ino) != (meta.dev(), meta.ino()) {
            return Err(Unavailable);
        }
        match Self::decode(bytes)? {
            Record::Vacant => Ok(KeyedDisk::Vacant),
            Record::Paired {
                direct,
                state: State::Confirmed,
            } => Ok(KeyedDisk::Confirmed(direct)),
            Record::Paired { direct, .. } => Ok(KeyedDisk::Held(direct)),
        }
    }

    pub fn load(&self) -> Result<Snapshot> {
        let (sync, can_clear, generation) = {
            let state = self
                .lock
                .slot_sync
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            (
                state.needs_sync,
                state.needs_sync && state.active_writes == 0,
                state.generation,
            )
        };
        let found = self.bytes(sync)?;
        let snapshot = match found {
            None => Snapshot {
                attempt: self.attempt.clone(),
                record: Record::Vacant,
                revision: None,
            },
            Some(bytes) => Snapshot {
                attempt: self.attempt.clone(),
                record: Self::decode(&bytes)?,
                revision: Some(spl_core::ca::sha256(&bytes)),
            },
        };
        // Clear only when this call started quiescent, synced, and no sibling write overlapped.
        if can_clear {
            let mut state = self
                .lock
                .slot_sync
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            if state.active_writes == 0 && state.generation == generation {
                state.needs_sync = false;
            }
        }
        Ok(snapshot)
    }

    fn replace(&mut self, revision: Option<Digest>, record: Record) -> Result<Snapshot> {
        struct WriteSyncGuard<'a> {
            sync: &'a Mutex<SlotSyncState>,
            generation: u64,
            succeeded: bool,
        }
        impl Drop for WriteSyncGuard<'_> {
            fn drop(&mut self) {
                let mut state = self.sync.lock().unwrap_or_else(|p| p.into_inner());
                state.active_writes -= 1;
                if !self.succeeded {
                    state.generation = state.generation.wrapping_add(1);
                    state.needs_sync = true;
                } else if state.active_writes == 0 && state.generation == self.generation {
                    state.needs_sync = false;
                }
            }
        }

        let file_record = FileRecord {
            checksum: record.digest()?,
            spl2: record,
        };
        let bytes = Zeroizing::new(serde_json::to_vec(&file_record).map_err(|_| Unavailable)?);
        let digest = spl_core::ca::sha256(&bytes);
        // Consume even on uncertain writes. An earlier vacant snapshot
        // cannot authorize another attempt after this one is retired.
        self.attempt = Arc::new(());
        let current = || {
            self.bytes(false)
                .is_ok_and(|b| b.as_deref().map(|data| spl_core::ca::sha256(data)) == revision)
        };
        if bytes.len() as u64 > LIMIT || !current() {
            return Err(Unavailable);
        }
        let generation = {
            let mut state = self
                .lock
                .slot_sync
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            state.active_writes += 1;
            state.generation = state.generation.wrapping_add(1);
            state.needs_sync = true;
            state.generation
        };
        let mut guard = WriteSyncGuard {
            sync: &self.lock.slot_sync,
            generation,
            succeeded: false,
        };
        atomic_write_bytes_guarded(
            &self.lock.canonical_root.join(CREDENTIALS_FILENAME),
            &bytes,
            self.fault.as_ref(),
            &current,
        )
        .map_err(|_| Unavailable)?;
        guard.succeeded = true;
        drop(guard);
        Ok(Snapshot {
            attempt: self.attempt.clone(),
            record: file_record.spl2,
            revision: Some(digest),
        })
    }

    pub fn stage(&mut self, empty: Snapshot, direct: Direct) -> Result<Snapshot> {
        if !Arc::ptr_eq(&empty.attempt, &self.attempt)
            || !matches!(empty.record, Record::Vacant)
            || !direct.valid()
        {
            return Err(Unavailable);
        }
        self.replace(
            empty.revision,
            Record::Paired {
                direct: Box::new(direct),
                state: State::Unconfirmed,
            },
        )
    }

    pub fn apply(
        &mut self,
        before: Snapshot,
        identity: &Identity,
        action: Action,
    ) -> Result<Snapshot> {
        if !Arc::ptr_eq(&before.attempt, &self.attempt) || before.identity() != Some(identity) {
            return Err(Unavailable);
        }
        let Record::Paired { direct, state } = before.record else {
            return Err(Unavailable);
        };
        let next = match (state, action) {
            (State::Unconfirmed, Action::Approve) => Record::Paired {
                direct,
                state: State::Approved,
            },
            (State::Approved, Action::TrafficOk) => Record::Paired {
                direct,
                state: State::Confirmed,
            },
            (State::Unconfirmed, Action::Mismatch)
            | (State::Approved | State::Confirmed, Action::Revoked)
            | (State::Unconfirmed | State::Approved, Action::Abandon) => Record::Vacant,
            _ => return Err(Unavailable),
        };
        self.replace(before.revision, next)
    }

    pub fn current(&self, before: &Snapshot) -> bool {
        if !Arc::ptr_eq(&before.attempt, &self.attempt) {
            return false;
        }
        if self
            .lock
            .slot_sync
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .needs_sync
        {
            return self.load().is_ok_and(|s| s.revision == before.revision);
        }
        self.bytes(false)
            .is_ok_and(|b| b.as_deref().map(|d| spl_core::ca::sha256(d)) == before.revision)
    }

    fn proof_from(record: &Record, identity: &Identity) -> Result<Proof> {
        match record {
            Record::Paired { direct, state }
                if &direct.identity == identity && !matches!(state, State::Unconfirmed) =>
            {
                Ok(Proof {
                    device: direct.device,
                    confirmed: *state == State::Confirmed,
                    addresses: direct.addresses.clone(),
                    port: direct.port,
                    hosted: direct.hosted.clone(),
                })
            }
            _ => Err(Unavailable),
        }
    }

    pub fn proof_current(&self, before: &Snapshot, identity: &Identity) -> Result<Proof> {
        if !self.current(before) {
            return Err(Unavailable);
        }
        Self::proof_from(&before.record, identity)
    }

    #[cfg(all(test, feature = "full-tests"))]
    pub fn proof(&mut self, identity: &Identity) -> Result<Proof> {
        let snap = self.load()?;
        Self::proof_from(&snap.record, identity)
    }
}
#[cfg(all(test, feature = "full-tests"))]
pub(super) mod tests;
