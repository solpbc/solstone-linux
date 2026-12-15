// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Inactive SPL/2 storage. One writer owns this slot through the
//! entire attempt. The opaque snapshot binds decisions to what was shown.
use super::{CREDENTIALS_FILENAME, PRIVATE_STATE_LOCK_FILENAME, PrivateStateLock};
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
    sync::Arc,
};

const LIMIT: u64 = 1024 * 1024;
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

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hosted {
    pub origin: String,
    pub bundle: Vec<u8>,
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
    pub migration: Digest,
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

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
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
        Ok(spl_core::ca::sha256(
            &serde_json::to_vec(self).map_err(|_| Unavailable)?,
        ))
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
    #[cfg(all(test, feature = "spl2", feature = "full-tests"))]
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
    #[cfg(feature = "spl2")]
    pub fn probe(root: &Path) -> Result<Option<Vec<u8>>> {
        use rustix::fs::{Mode, OFlags, open};
        let flags = OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
        match open(root, flags, Mode::empty()) {
            Ok(fd) => Self::read_at(&File::from(fd), false),
            Err(rustix::io::Errno::NOENT) => Ok(None),
            Err(_) => Err(Unavailable),
        }
    }

    fn read_at(dir: &File, sync: bool) -> Result<Option<Vec<u8>>> {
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
                let mut bytes = Vec::new();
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

    fn bytes(&self, sync: bool) -> Result<Option<Vec<u8>>> {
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

    #[cfg(feature = "spl2")]
    pub(super) fn confirmed_on_disk(root: &Path) -> Option<Box<Direct>> {
        match Self::decode(&Self::probe(root).ok()??).ok()? {
            Record::Paired {
                direct,
                state: State::Confirmed,
            } => Some(direct),
            _ => None,
        }
    }

    pub fn load(&self) -> Result<Snapshot> {
        let Some(bytes) = self.bytes(true)? else {
            return Ok(Snapshot {
                attempt: self.attempt.clone(),
                record: Record::Vacant,
                revision: None,
            });
        };
        let spl2 = Self::decode(&bytes)?;
        Ok(Snapshot {
            attempt: self.attempt.clone(),
            record: spl2,
            revision: Some(spl_core::ca::sha256(&bytes)),
        })
    }

    fn replace(&mut self, revision: Option<Digest>, record: Record) -> Result<Snapshot> {
        let bytes = serde_json::to_vec(&FileRecord {
            checksum: record.digest()?,
            spl2: record,
        })
        .map_err(|_| Unavailable)?;
        // Consume even on uncertain writes. An earlier vacant snapshot
        // cannot authorize another attempt after this one is retired.
        self.attempt = Arc::new(());
        let current = || {
            self.bytes(false)
                .is_ok_and(|b| b.map(|data| spl_core::ca::sha256(&data)) == revision)
        };
        if bytes.len() as u64 > LIMIT || !current() {
            return Err(Unavailable);
        }
        atomic_write_bytes_guarded(
            &self.lock.canonical_root.join(CREDENTIALS_FILENAME),
            &bytes,
            self.fault.as_ref(),
            &current,
        )
        .map_err(|_| Unavailable)?;
        let saved = self.load()?;
        if saved.revision != Some(spl_core::ca::sha256(&bytes)) {
            return Err(Unavailable);
        }
        Ok(saved)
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

    #[cfg(feature = "spl2")]
    pub fn current(&self, before: &Snapshot) -> bool {
        Arc::ptr_eq(&before.attempt, &self.attempt)
            && self.load().is_ok_and(|s| s.revision == before.revision)
    }

    pub fn proof(&mut self, identity: &Identity) -> Result<Proof> {
        let snap = self.load()?;
        if snap.identity() != Some(identity) {
            return Err(Unavailable);
        }
        match snap.record {
            Record::Paired { direct, state } if !matches!(state, State::Unconfirmed) => Ok(Proof {
                device: direct.device,
                confirmed: state == State::Confirmed,
                addresses: direct.addresses,
                port: direct.port,
                hosted: direct.hosted,
            }),
            _ => Err(Unavailable),
        }
    }
}
#[cfg(all(test, feature = "full-tests"))]
pub(super) mod tests;
