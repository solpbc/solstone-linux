// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use rcgen::{CertificateParams, KeyPair};
use std::{
    io,
    os::unix::fs::{PermissionsExt, symlink},
    sync::atomic::Ordering,
};

pub(in crate::private_link) fn direct(n: u8) -> Direct {
    let ca_key = KeyPair::generate().unwrap();
    let ca = CertificateParams::default().self_signed(&ca_key).unwrap();
    let key = KeyPair::generate().unwrap();
    let leaf = CertificateParams::default()
        .signed_by(&key, &ca, &ca_key)
        .unwrap()
        .der()
        .to_vec();
    Direct {
        identity: Identity {
            jid: spl_core::relay_window::jid_from_spki(&ca_key.public_key_der()).unwrap(),
            handle: [n; 16],
            cid: spl_core::ca::sha256(&leaf),
        },
        ca: ca.der().to_vec(),
        leaf,
        private_key: key.serialize_der(),
        device: [n; 32],
        addresses: vec![Ipv4Addr::LOCALHOST],
        port: 64321,
        hosted: None,
        local: false,
    }
}

#[test]
fn approval_and_first_success_survive_only_for_this_generation() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path();
    let mut slot = Slot::acquire(path).unwrap();
    assert!(Slot::acquire(path).is_err());
    let first = direct(10);
    let identity = first.identity.clone();
    let new = slot.stage(slot.load().unwrap(), first).unwrap();
    assert!(slot.proof(&identity).is_err());
    assert!(slot.apply(new, &identity, Action::TrafficOk).is_err());
    assert!(slot.stage(slot.load().unwrap(), direct(12)).is_err());
    assert!(super::super::load_credential(path).is_err());
    drop(slot);

    let mut slot = Slot::acquire(path).unwrap();
    let wrong = Identity {
        handle: [3; 16],
        ..identity.clone()
    };
    assert!(
        slot.apply(slot.load().unwrap(), &wrong, Action::Approve)
            .is_err()
    );
    slot.apply(slot.load().unwrap(), &identity, Action::Approve)
        .unwrap();
    let stale = slot.load().unwrap();
    drop(slot);

    let mut slot = Slot::acquire(path).unwrap();
    let proof = slot.proof(&identity).unwrap();
    assert!(!proof.confirmed && proof.device == [10; 32]);
    assert_eq!(proof.addresses, [Ipv4Addr::LOCALHOST]);
    assert_eq!(proof.port, 64321);
    assert!(proof.hosted.is_none());
    let approved = slot.load().unwrap();
    let vacant = slot.apply(approved, &identity, Action::Abandon).unwrap();
    let next = direct(12);
    let id = next.identity.clone();
    slot.stage(vacant, next).unwrap();
    assert!(slot.apply(stale, &identity, Action::Revoked).is_err());
    assert!(slot.proof(&id).is_err());
    let approved = slot
        .apply(slot.load().unwrap(), &id, Action::Approve)
        .unwrap();
    let confirmed = slot.apply(approved, &id, Action::TrafficOk).unwrap();
    assert!(slot.proof(&id).unwrap().confirmed);
    assert!(slot.apply(confirmed, &id, Action::Abandon).is_err());
    slot.apply(slot.load().unwrap(), &id, Action::Revoked)
        .unwrap();
    assert!(slot.load().unwrap().identity().is_none());
    assert!(slot.proof(&id).is_err());
}

struct Fault(DurableWriteStage);
impl DurableWriteFault for Fault {
    fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
        if stage == self.0 {
            Err(io::Error::other("test interruption"))
        } else {
            Ok(())
        }
    }
}

#[test]
fn incomplete_writes_require_reconciliation_before_action() {
    use DurableWriteStage::{Create, DirSync, Fsync, Rename, Write};
    for fault in [Create, Write, Fsync, Rename, DirSync] {
        for step in 0..4 {
            let temp = tempfile::tempdir().unwrap();
            let mut slot = Slot::acquire(temp.path()).unwrap();
            let first = direct(18);
            let id = first.identity.clone();
            let before = slot.load().unwrap();
            let transition = {
                let fault = Box::new(Fault(fault));
                if step == 0 {
                    slot.fault = fault;
                    slot.stage(before, first)
                } else {
                    let pending = slot.stage(before, first).unwrap();
                    let (snap, action) = match step {
                        1 => (pending, Action::Approve),
                        2 => (
                            slot.apply(pending, &id, Action::Approve).unwrap(),
                            Action::TrafficOk,
                        ),
                        _ => (pending, Action::Mismatch),
                    };
                    slot.fault = fault;
                    slot.apply(snap, &id, action)
                }
            };
            assert!(transition.is_err());
            if fault == DirSync {
                assert!(slot.load().is_err());
                assert!(slot.proof(&id).is_err());
            }
            drop(slot);
            let mut reopened = Slot::acquire(temp.path()).unwrap();
            let snap = reopened.load().unwrap();
            let published = fault == DirSync;
            let present = match step {
                0 => published,
                3 => !published,
                _ => true,
            };
            assert_eq!(snap.identity().is_some(), present);
            let key = reopened.proof(&id);
            assert_eq!(key.is_ok(), step == 2 || (step == 1 && published));
            if let Ok(proof) = key {
                assert_eq!(proof.confirmed, step == 2 && published);
            }
        }
    }
}

#[test]
fn foreign_or_damaged_files_are_never_empty_slots() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join(CREDENTIALS_FILENAME);
    let mut slot = Slot::acquire(temp.path()).unwrap();
    let empty = slot.load().unwrap();
    fs::write(&path, b"legacy").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(slot.stage(empty, direct(2)).is_err());
    assert!(slot.load().is_err());
    assert_eq!(fs::read(&path).unwrap(), b"legacy");
    fs::remove_file(&path).unwrap();
    slot.stage(slot.load().unwrap(), direct(5)).unwrap();
    let meta = fs::metadata(&path).unwrap();
    assert_eq!(meta.mode() & 0o7777, 0o600);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    assert!(slot.load().is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let alias = temp.path().join("alias");
    fs::hard_link(&path, &alias).unwrap();
    assert!(slot.load().is_err());
    fs::remove_file(&alias).unwrap();
    let valid = fs::read(&path).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&valid).unwrap();
    value["spl2"]["Paired"]["state"] = "Confirmed".into();
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(slot.load().is_err());
    fs::write(&path, valid).unwrap();
    assert!(slot.load().is_ok());
    fs::rename(&path, &alias).unwrap();
    symlink(&alias, &path).unwrap();
    assert!(slot.load().is_err());
}

#[test]
fn a_vacancy_is_bound_to_one_attempt_and_one_writer() {
    let temp = tempfile::tempdir().unwrap();
    let slot = Slot::acquire(temp.path()).unwrap();
    let old = slot.load().unwrap();
    drop(slot);
    let mut slot = Slot::acquire(temp.path()).unwrap();
    assert!(slot.stage(old, direct(1)).is_err());
    for n in 2..4 {
        let pair = direct(n);
        let id = pair.identity.clone();
        let snap = slot.stage(slot.load().unwrap(), pair).unwrap();
        let stale = slot.load().unwrap();
        slot.apply(snap, &id, Action::Mismatch).unwrap();
        assert!(slot.apply(stale, &id, Action::Approve).is_err());
    }
    let old = slot.load().unwrap();
    let pair = direct(4);
    let id = pair.identity.clone();
    let snap = slot.stage(slot.load().unwrap(), pair).unwrap();
    slot.apply(snap, &id, Action::Mismatch).unwrap();
    assert!(slot.stage(old, direct(5)).is_err());
}

#[test]
fn approval_refuses_a_valid_replacement_at_rename() {
    struct Replace(std::path::PathBuf, Vec<u8>);
    impl DurableWriteFault for Replace {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            if stage == DurableWriteStage::Rename {
                fs::write(&self.0, &self.1)?;
            }
            Ok(())
        }
    }
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join(CREDENTIALS_FILENAME);
    let mut slot = Slot::acquire(temp.path()).unwrap();
    let first = direct(6);
    let original = first.identity.clone();
    let pending = slot.stage(slot.load().unwrap(), first).unwrap();
    let other = tempfile::tempdir().unwrap();
    let mut sibling = Slot::acquire(other.path()).unwrap();
    let second = direct(7);
    let replacement = second.identity.clone();
    sibling.stage(sibling.load().unwrap(), second).unwrap();
    let bytes = fs::read(other.path().join(CREDENTIALS_FILENAME)).unwrap();
    slot.fault = Box::new(Replace(path.clone(), bytes.clone()));
    assert!(slot.apply(pending, &original, Action::Approve).is_err());
    assert!(fs::read(path).unwrap() == bytes);
    assert!(slot.load().unwrap().identity() == Some(&replacement));
    assert!(slot.proof(&replacement).is_err());
}

#[cfg(feature = "spl2")]
pub(in crate::private_link) mod traffic;

#[cfg(feature = "spl2")]
pub(in crate::private_link) fn change_handle_after_staging(slot: &mut Slot) -> Snapshot {
    let staged = slot.stage(slot.load().unwrap(), direct(11)).unwrap();
    let target = slot.lock.root().join(CREDENTIALS_FILENAME);
    let mut stored: FileRecord = serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    let Record::Paired { direct, .. } = &mut stored.spl2 else {
        panic!()
    };
    direct.identity.handle = [15; 16];
    stored.checksum = stored.spl2.digest().unwrap();
    fs::write(target, serde_json::to_vec(&stored).unwrap()).unwrap();
    staged
}

struct CountingFault {
    dir_syncs: Arc<std::sync::atomic::AtomicUsize>,
    fail_dir_sync: Arc<std::sync::atomic::AtomicBool>,
}

impl DurableWriteFault for CountingFault {
    fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
        if stage == DurableWriteStage::DirSync {
            self.dir_syncs.fetch_add(1, Ordering::AcqRel);
            if self.fail_dir_sync.load(Ordering::Acquire) {
                return Err(io::Error::other("injected dirsync failure"));
            }
        }
        Ok(())
    }
}

#[test]
fn reads_skip_dirsync_after_initial_load_and_siblings_share_sync_barrier() {
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    let temp = tempfile::tempdir().unwrap();
    let lock = PrivateStateLock::acquire(temp.path()).unwrap();
    let syncs_a = Arc::new(AtomicUsize::new(0));
    let fail_a = Arc::new(AtomicBool::new(false));
    let syncs_b = Arc::new(AtomicUsize::new(0));
    let fail_b = Arc::new(AtomicBool::new(false));

    let mut slot_a = Slot::with_lock(lock.try_clone().unwrap());
    slot_a.set_fault(CountingFault {
        dir_syncs: Arc::clone(&syncs_a),
        fail_dir_sync: Arc::clone(&fail_a),
    });
    let mut slot_b = Slot::with_lock(lock);
    slot_b.set_fault(CountingFault {
        dir_syncs: Arc::clone(&syncs_b),
        fail_dir_sync: Arc::clone(&fail_b),
    });

    // Initial load syncs once.
    let empty = slot_a.load().unwrap();
    assert_eq!(syncs_a.swap(0, Ordering::AcqRel), 1);

    // Steady-state reads and current() checks skip DirSync.
    assert!(slot_a.current(&empty));
    let _ = slot_a.load().unwrap();
    assert_eq!(syncs_a.swap(0, Ordering::AcqRel), 0);

    // stage() and apply() each invoke DirSync once (no redundant post-write load sync).
    let pair = direct(21);
    let id = pair.identity.clone();
    let staged = slot_a.stage(empty, pair).unwrap();
    assert_eq!(syncs_a.swap(0, Ordering::AcqRel), 1);
    let approved = slot_a.apply(staged, &id, Action::Approve).unwrap();
    assert_eq!(syncs_a.swap(0, Ordering::AcqRel), 1);

    // proof_current() and current() on the approved slot invoke zero DirSyncs.
    assert!(slot_a.current(&approved));
    assert!(!slot_a.proof_current(&approved, &id).unwrap().confirmed);
    assert_eq!(syncs_a.swap(0, Ordering::AcqRel), 0);

    // A DirSync fault on sibling slot_b forces slot_a.load() to re-sync and fail while active.
    let snap_b = slot_b.load().unwrap();
    fail_a.store(true, Ordering::Release);
    fail_b.store(true, Ordering::Release);
    assert!(slot_b.apply(snap_b, &id, Action::TrafficOk).is_err());
    assert!(!slot_a.current(&approved));
    assert!(slot_a.load().is_err());
    assert!(syncs_a.swap(0, Ordering::AcqRel) >= 1);

    // Once the fault clears, slot_a recovers and clears the barrier.
    fail_a.store(false, Ordering::Release);
    assert_eq!(slot_a.load().unwrap().state(), Some(State::Confirmed));
    assert_eq!(syncs_a.swap(0, Ordering::AcqRel), 1);
    let _ = slot_a.load().unwrap();
    assert_eq!(syncs_a.swap(0, Ordering::AcqRel), 0);
}

#[test]
fn staged_record_omits_migration_field() {
    let temp = tempfile::tempdir().unwrap();
    let mut slot = Slot::acquire(temp.path()).unwrap();
    let empty = slot.load().unwrap();
    let record = direct(29);
    let unconfirmed = spl_transport::keyed::Unconfirmed {
        jid: record.identity.jid.clone(),
        id: record.identity.handle,
        ca: record.ca.clone(),
        leaf: record.leaf.clone(),
        parents: spl_core::generation::Parents {
            dev: record.device,
            mig: [0xA5; 32],
        },
        relay: None,
    };
    let route = spl_core::pairlink::v2::Route::Direct {
        addresses: vec![Ipv4Addr::LOCALHOST],
        port: 64321,
    };
    let built = crate::private_link::direct::pairing(
        unconfirmed,
        &route,
        Zeroizing::new(record.private_key.clone()),
    )
    .unwrap();
    slot.stage(empty, built).unwrap();
    let raw = fs::read_to_string(temp.path().join(CREDENTIALS_FILENAME)).unwrap();
    assert!(!raw.contains("\"migration\""));
    let mig_json = serde_json::to_string(&[0xA5u8; 32]).unwrap();
    assert!(!raw.contains(&mig_json));
}

#[test]
fn overlapping_sibling_load_during_failed_write_cannot_clear_sync_barrier() {
    use std::sync::{Condvar, atomic::AtomicUsize};

    #[derive(Default)]
    struct Gate {
        step: Mutex<u8>,
        cv: Condvar,
    }
    impl Gate {
        fn advance(&self, next: u8) {
            *self.step.lock().unwrap() = next;
            self.cv.notify_all();
        }
        fn wait_for(&self, target: u8) {
            let mut guard = self.step.lock().unwrap();
            while *guard < target {
                let (next, status) = self
                    .cv
                    .wait_timeout(guard, std::time::Duration::from_secs(5))
                    .unwrap();
                assert!(!status.timed_out(), "timed out waiting for step {target}");
                guard = next;
            }
        }
    }
    struct StraddlingReaderFault {
        gate: Arc<Gate>,
        dir_syncs: Arc<AtomicUsize>,
    }
    impl DurableWriteFault for StraddlingReaderFault {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            if stage == DurableWriteStage::DirSync {
                self.dir_syncs.fetch_add(1, Ordering::AcqRel);
                // Signal the writer to rename and fail DirSync while we pause mid-load,
                // then resume only after writer.stage() has returned Err and dropped its guard.
                self.gate.advance(2);
                self.gate.wait_for(3);
            }
            Ok(())
        }
    }
    struct FailingWriterFault {
        gate: Arc<Gate>,
    }
    impl DurableWriteFault for FailingWriterFault {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            if stage == DurableWriteStage::Rename {
                // Start the sibling reader while active_writes == 1 and wait until it has
                // already read pre-rename bytes and entered its DirSync hook.
                self.gate.advance(1);
                self.gate.wait_for(2);
            }
            if stage == DurableWriteStage::DirSync {
                return Err(io::Error::other("injected dirsync failure"));
            }
            Ok(())
        }
    }

    let temp = tempfile::tempdir().unwrap();
    let lock = PrivateStateLock::acquire(temp.path()).unwrap();
    let gate = Arc::new(Gate::default());
    let reader_syncs = Arc::new(AtomicUsize::new(0));
    let mut reader = Slot::with_lock(lock.try_clone().unwrap());
    let _ = reader.load().unwrap();
    reader.set_fault(StraddlingReaderFault {
        gate: Arc::clone(&gate),
        dir_syncs: Arc::clone(&reader_syncs),
    });

    let mut observer = Slot::with_lock(lock.try_clone().unwrap());
    let obs_syncs = Arc::new(AtomicUsize::new(0));
    observer.set_fault(CountingFault {
        dir_syncs: Arc::clone(&obs_syncs),
        fail_dir_sync: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });

    let mut writer = Slot::with_lock(lock);
    let empty = writer.load().unwrap();
    writer.set_fault(FailingWriterFault {
        gate: Arc::clone(&gate),
    });

    let reader_gate = Arc::clone(&gate);
    let handle = std::thread::spawn(move || {
        reader_gate.wait_for(1);
        reader.load().unwrap()
    });

    assert!(writer.stage(empty, direct(41)).is_err());
    // Release the straddling reader after the writer's WriteSyncGuard has dropped.
    gate.advance(3);
    let _ = handle.join().unwrap();

    assert_eq!(reader_syncs.load(Ordering::Acquire), 1);
    assert!(observer.load().is_ok());
    assert_eq!(obs_syncs.load(Ordering::Acquire), 1);
}
