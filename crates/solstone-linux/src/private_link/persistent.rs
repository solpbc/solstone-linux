// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One confirmed pairing owns both bridges and all reconnects.
use super::{
    Credential, DialedCarrier, LinkFact, LinkFacts, PrivateStateError, PrivateStateLock,
    RELAY_LEG_ALLOWANCE, TransportError,
    custody::{Action, Direct, Identity, Slot, Snapshot},
    direct::command::has_keyed_fields,
};
use spl_transport::{
    SelectedPath,
    keyed::{Carriers, Failure, Generation, RouteBudget},
};
use std::{
    future::ready,
    path::Path,
    sync::{Arc, Mutex, atomic::AtomicBool},
};
use tokio::time::Instant;

pub(crate) enum Startup {
    Legacy,
    Vacant,
    Held,
    Confirmed(Arc<Owner>),
}

struct Current {
    slot: Slot,
    snapshot: Snapshot,
}

pub(crate) struct Owner {
    current: Mutex<Option<Current>>,
    identity: Identity,
    carriers: Carriers,
}

pub(crate) fn uses_slot(root: &Path) -> Result<bool, PrivateStateError> {
    let Some(bytes) = Slot::probe(root).map_err(|_| PrivateStateError::MalformedCredential)? else {
        return Ok(false);
    };
    if has_keyed_fields(&bytes) {
        return Ok(true);
    }
    // Truncation must never reopen the legacy writer.
    serde_json::from_slice::<Credential>(&bytes)
        .map_err(|_| PrivateStateError::MalformedCredential)?;
    Ok(false)
}

pub(crate) fn inspect(lock: &PrivateStateLock) -> Result<Startup, PrivateStateError> {
    if !uses_slot(lock.root())? {
        return Ok(Startup::Legacy);
    }
    let slot = Slot::with_lock(lock.try_clone()?);
    let snapshot = slot
        .load()
        .map_err(|_| PrivateStateError::MalformedCredential)?;
    let Some(identity) = snapshot.identity().cloned() else {
        return Ok(Startup::Vacant);
    };
    if snapshot.confirmed().is_none() {
        return Ok(Startup::Held);
    }
    Ok(Startup::Confirmed(Arc::new(Owner {
        carriers: Carriers::new(identity.handle),
        identity,
        current: Mutex::new(Some(Current { slot, snapshot })),
    })))
}

/// The supervisor has fenced the old owner and still holds the state lock.
/// Use the same vacant transition as a verified revocation, without making
/// a remote request or reporting a journal decision.
pub(crate) fn disconnect(lock: &PrivateStateLock, expected: &str) -> Result<(), PrivateStateError> {
    let invalid = || PrivateStateError::MalformedCredential;
    let mut slot = Slot::with_lock(lock.try_clone()?);
    let snapshot = slot.load().map_err(|_| invalid())?;
    let direct = snapshot.confirmed().ok_or_else(invalid)?;
    if super::compute_pairing_id(&public_identity(direct).client_cert_pem) != expected {
        return Err(invalid());
    }
    let identity = direct.identity.clone();
    slot.apply(snapshot, &identity, Action::Revoked)
        .map_err(|_| invalid())?;
    Ok(())
}

// Only the public inputs to the existing journal and pairing identifiers.
// This view cannot dial, authorize a request or supply a legacy refresh.
pub(super) fn public_identity(record: &Direct) -> Credential {
    Credential {
        client_key_pem: String::new(),
        client_cert_pem: spl_core::ca::encode_pem("CERTIFICATE", &record.leaf),
        ca_chain_pem: vec![spl_core::ca::encode_pem("CERTIFICATE", &record.ca)],
        ca_fp_prefix: spl_core::ca::sha256(&record.ca)[..16].to_vec(),
        instance_id: record.identity.jid.clone(),
        home_label: String::new(),
        endpoints: vec![],
        local_endpoints: None,
        home_attestation: None,
        relay_origin: None,
        device_token: None,
        device_token_expires_at: None,
    }
}

impl Owner {
    pub(super) fn from_confirmed(
        slot: Slot,
        snapshot: Snapshot,
        expected: &Identity,
    ) -> Result<Arc<Self>, super::direct::Error> {
        if snapshot.identity() != Some(expected)
            || snapshot.confirmed().is_none()
            || !slot.current(&snapshot)
        {
            return Err(super::direct::Error::Storage);
        }
        Ok(Arc::new(Self {
            carriers: Carriers::new(expected.handle),
            identity: expected.clone(),
            current: Mutex::new(Some(Current { slot, snapshot })),
        }))
    }

    pub(crate) fn view(&self) -> Result<Credential, PrivateStateError> {
        let current = self
            .current
            .lock()
            .map_err(|_| PrivateStateError::MalformedCredential)?;
        current
            .as_ref()
            .and_then(|c| c.snapshot.confirmed())
            .map(public_identity)
            .ok_or(PrivateStateError::MalformedCredential)
    }

    pub(crate) fn retire(&self) {
        self.carriers.retire();
        self.current
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
    }

    pub(crate) fn is_current(&self) -> bool {
        let valid = self
            .current
            .lock()
            .is_ok_and(|guard| guard.as_ref().is_some_and(|c| c.slot.current(&c.snapshot)));
        if !valid {
            self.retire();
        }
        valid
    }

    fn revoke(&self, facts: &LinkFacts, association: u64, closed: &AtomicBool) {
        // The shared transport closed all legs before returning the verdict.
        // A concurrent disk recheck must see the verdict when it sees the empty slot.
        let mut guard = self.current.lock().unwrap_or_else(|p| p.into_inner());
        let Some(mut current) = guard.take() else {
            return;
        };
        let fact = if current
            .slot
            .apply(current.snapshot, &self.identity, Action::Revoked)
            .is_ok()
        {
            LinkFact::TerminalRevocation
        } else {
            LinkFact::PrivateStateInvalid
        };
        facts.publish_with_source(
            fact,
            facts.snapshot().dial_generation,
            false,
            Some((association, closed)),
        );
    }

    pub(super) async fn dial(
        &self,
        facts: &LinkFacts,
        association: u64,
        closed: &AtomicBool,
    ) -> Result<(DialedCarrier, bool), TransportError> {
        let unavailable = || TransportError::NoEndpoint;
        let proof = {
            let guard = self.current.lock().map_err(|_| unavailable())?;
            let current = guard.as_ref().ok_or_else(unavailable)?;
            current
                .slot
                .proof_current(&current.snapshot, &self.identity)
        };
        let Ok(proof) = proof else {
            self.retire();
            return Err(unavailable());
        };
        if !proof.confirmed || facts.association_epoch() != association {
            self.retire();
            return Err(unavailable());
        }
        let limit = Instant::now() + RELAY_LEG_ALLOWANCE;
        let generation = Generation {
            id: self.identity.handle,
            device: &proof.device,
        };
        let mut first = true;
        let result = self
            .carriers
            .dial_route(
                proof.dial_route(&self.identity.jid),
                generation,
                RouteBudget::uncapped(limit),
                || {
                    let skip_slot = std::mem::replace(&mut first, false);
                    let ok = (skip_slot || self.is_current())
                        && facts.association_epoch() == association;
                    if !ok {
                        self.retire();
                    }
                    ok
                },
                |id| {
                    ready(
                        id == self.identity.handle
                            && facts.association_epoch() == association
                            && self.is_current(),
                    )
                },
            )
            .await;
        match result {
            Ok((io, path)) => Ok((io, path == SelectedPath::Relay)),
            Err(Failure::Revoked(id)) if id == self.identity.handle => {
                self.revoke(facts, association, closed);
                Err(unavailable())
            }
            Err(_) => Err(unavailable()),
        }
    }
}

pub(crate) async fn start(
    keyed: Arc<Owner>,
    lock: PrivateStateLock,
    stream: &str,
    facts: LinkFacts,
) -> Result<super::PrivateLinkOwner, PrivateStateError> {
    if !keyed.is_current() {
        return Err(PrivateStateError::MalformedCredential);
    }
    let root = lock.root().to_owned();
    let session = super::start_private_link_session_inner(
        &root,
        keyed.view()?,
        stream,
        super::SessionStartOptions {
            keyed: Some(keyed.clone()),
            state_lock: Some(lock),
            shared_facts: Some(facts),
            ..Default::default()
        },
    )
    .await?;
    if !keyed.is_current() {
        session.shutdown().await?;
        return Err(PrivateStateError::MalformedCredential);
    }
    super::finish_owner_start(session, true).await
}

#[cfg(all(test, feature = "full-tests"))]
pub(crate) fn revoke_fixture(opener: &super::PrivateLinkOpener) {
    let owner = opener.keyed.as_ref().unwrap();
    owner.carriers.retire();
    owner.revoke(
        &opener.facts,
        opener.facts.association_epoch(),
        &opener.shutdown_fenced,
    );
}

#[cfg(all(test, feature = "full-tests"))]
pub(crate) fn pending_fixture(lock: &PrivateStateLock, local: bool, port: u16) {
    let mut slot = Slot::with_lock(lock.try_clone().unwrap());
    let mut record = super::custody::tests::direct(17);
    record.local = local;
    record.port = port;
    slot.stage(slot.load().unwrap(), record).unwrap();
}

#[cfg(all(test, feature = "full-tests"))]
pub(crate) fn fixture(lock: &PrivateStateLock, confirmed: bool) {
    fixture_at(lock, confirmed, 64321);
}
#[cfg(all(test, feature = "full-tests"))]
pub(crate) fn fixture_at(lock: &PrivateStateLock, confirmed: bool, port: u16) {
    let mut slot = Slot::with_lock(lock.try_clone().unwrap());
    let mut record = super::custody::tests::direct(17);
    record.port = port;
    record
        .addresses
        .insert(0, std::net::Ipv4Addr::new(127, 0, 0, 2));
    let identity = record.identity.clone();
    let staged = slot.stage(slot.load().unwrap(), record).unwrap();
    let approved = slot.apply(staged, &identity, Action::Approve).unwrap();
    if confirmed {
        slot.apply(approved, &identity, Action::TrafficOk).unwrap();
    }
}

#[cfg(all(test, feature = "full-tests"))]
#[test]
fn keyed_revocation_cannot_clear_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let lock = PrivateStateLock::acquire(dir.path()).unwrap();
    fixture(&lock, true);
    let Ok(Startup::Confirmed(keyed)) = inspect(&lock) else {
        panic!()
    };
    let facts = LinkFacts::default();
    let closed = AtomicBool::new(false);
    let mut other = Slot::with_lock(lock.try_clone().unwrap());
    let snap = other.load().unwrap();
    let id = snap.identity().unwrap().clone();
    let empty = other.apply(snap, &id, Action::Revoked).unwrap();
    let new = other
        .stage(empty, super::custody::tests::direct(22))
        .unwrap();
    keyed.revoke(&facts, facts.association_epoch(), &closed);
    assert!(other.current(&new));
    assert!(!keyed.is_current());
    assert!(!facts.is_terminally_revoked());
    assert!(facts.snapshot().private_state_invalid);
}

#[cfg(all(test, feature = "full-tests"))]
#[test]
fn keyed_recheck_waits_for_revocation_publication() {
    use crate::private_file::{DurableWriteFault, DurableWriteStage};
    struct Check(std::sync::Weak<Owner>);
    impl DurableWriteFault for Check {
        fn before(&self, stage: DurableWriteStage) -> std::io::Result<()> {
            if stage == DurableWriteStage::Rename {
                assert!(matches!(
                    self.0.upgrade().unwrap().current.try_lock(),
                    Err(std::sync::TryLockError::WouldBlock)
                ));
            }
            Ok(())
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let lock = PrivateStateLock::acquire(dir.path()).unwrap();
    fixture(&lock, true);
    let Startup::Confirmed(keyed) = inspect(&lock).unwrap() else {
        panic!()
    };
    let facts = LinkFacts::default();
    keyed
        .current
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .slot
        .set_fault(Check(Arc::downgrade(&keyed)));
    keyed.revoke(&facts, facts.association_epoch(), &AtomicBool::new(false));
    assert!(!keyed.is_current());
    assert!(facts.is_terminally_revoked());
    assert!(matches!(inspect(&lock), Ok(Startup::Vacant)));
}

#[cfg(all(test, feature = "full-tests"))]
pub(crate) async fn expect_proof(listener: &tokio::net::TcpListener) {
    use spl_core::proof::{Auth, Lookup, Verified};
    use tokio::io::AsyncReadExt;
    tokio::time::timeout(std::time::Duration::from_secs(6), async {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut stream = super::custody::tests::traffic::server()
            .accept(tcp)
            .await
            .unwrap();
        let cb = stream
            .get_ref()
            .1
            .export_keying_material([0; 32], b"EXPORTER-Channel-Binding", Some(&[]))
            .unwrap();
        let mut frame = [0; 51];
        stream.read_exact(&mut frame).await.unwrap();
        assert!(matches!(
            Auth::decode(&frame, cb).unwrap().verify(Lookup::Live {
                id: [17; 16],
                dev: &[17; 32],
                mig: &[18; 32]
            }),
            Ok(Verified::Live(_))
        ));
    })
    .await
    .unwrap();
}
