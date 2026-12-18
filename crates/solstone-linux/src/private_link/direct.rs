// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

pub(crate) mod command;
mod local;
pub(crate) mod window;
pub use super::custody::State;
use super::custody::{Action, Direct, Hosted, Identity, Slot, Snapshot, Unavailable};
pub use local::enroll_local;
use spl_core::{
    http::HttpResponse,
    mark::{Mark, MarkComparison, mark_from_jid},
    pairlink::v2::{Route, parse},
};
use spl_transport::{
    DialOptions,
    keyed::{self, DeviceInfo, Failure, Generation, Request, RouteBudget},
};
use std::{future::ready, net::Ipv4Addr, path::Path, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    time::{Instant, timeout_at},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Storage,
    Occupied,
    BadInvitation,
    DifferentJournal,
    Unavailable,
    Uncertain,
    Revoked,
}

impl From<Unavailable> for Error {
    fn from(_: Unavailable) -> Self {
        Self::Storage
    }
}

async fn connect(ip: Ipv4Addr, port: u16, deadline: Instant) -> Option<TcpStream> {
    if Instant::now() >= deadline {
        return None;
    }
    timeout_at(deadline, TcpStream::connect((ip, port)))
        .await
        .ok()?
        .ok()
}

// Reopen the slot after any interruption. Publication can survive even
// when the COMMIT or its acknowledgement did not.
pub async fn enroll(
    root: &Path,
    invitation: &str,
    label: &str,
    deadline: Instant,
) -> Result<(), Error> {
    let link = parse(invitation).ok_or(Error::BadInvitation)?;
    let mut slot = Slot::acquire(root)?;
    let staged = enroll_in(&mut slot, link, label, deadline).await?;
    if staged.acknowledged {
        Ok(())
    } else {
        Err(Error::Uncertain)
    }
}

struct Staged {
    snapshot: Snapshot,
    acknowledged: bool,
}

fn device_info(label: &str) -> DeviceInfo<'_> {
    DeviceInfo {
        device_label: label,
        platform: Some("linux"),
        client_label: None,
    }
}

struct Stager<'a> {
    slot: &'a mut Slot,
    empty: Option<Snapshot>,
    persisted: Option<Option<Snapshot>>,
    local: bool,
}

impl<'a> Stager<'a> {
    fn new(slot: &'a mut Slot, empty: Snapshot, local: bool) -> Self {
        Self {
            slot,
            empty: Some(empty),
            persisted: None,
            local,
        }
    }

    fn stage(
        &mut self,
        record: keyed::Unconfirmed,
        route: &Route,
        key: &spl_transport::credential::GeneratedCsr,
        relay_bundle: Option<&[u8]>,
    ) -> bool {
        let pair = match (route, relay_bundle) {
            (Route::Direct { .. }, None) => {
                Direct::from_unconfirmed(record, route, key.key_pkcs8_der.clone(), self.local, 0)
            }
            (Route::Relay(origin), Some(wire)) if !self.local => {
                let mut private_key = key.key_pkcs8_der.clone();
                let direct = Direct {
                    identity: Identity {
                        jid: record.jid,
                        handle: record.id,
                        cid: spl_core::ca::sha256(&record.leaf),
                    },
                    ca: record.ca,
                    leaf: record.leaf,
                    private_key: std::mem::take(&mut *private_key),
                    device: record.parents.dev,
                    addresses: Vec::new(),
                    port: 0,
                    hosted: Some(Hosted {
                        origin: origin.clone(),
                        bundle: wire.to_vec(),
                    }),
                    local: false,
                };
                direct.valid().then_some(direct)
            }
            _ => None,
        };
        let Some(pair) = pair else {
            return false;
        };
        let Some(before) = self.empty.take() else {
            return false;
        };
        let staged = self.slot.stage(before, pair).ok();
        let ok = staged.is_some();
        self.persisted = Some(staged);
        ok
    }

    fn finish(self, acknowledged: bool) -> Result<Staged, Error> {
        let snapshot = self
            .persisted
            .ok_or(Error::Unavailable)?
            .ok_or(Error::Storage)?;
        after_commit(self.slot, snapshot, acknowledged)
    }
}

async fn enroll_in(
    slot: &mut Slot,
    link: spl_core::pairlink::v2::Invitation,
    label: &str,
    deadline: Instant,
) -> Result<Staged, Error> {
    let empty = slot.load()?;
    if empty.identity().is_some() {
        return Err(Error::Occupied);
    }
    let route = link.route();
    let mut stager = Stager::new(slot, empty, false);
    let result = keyed::enroll_invitation(
        &link,
        device_info(label),
        deadline,
        &DialOptions::default(),
        |record, key, bundle| stager.stage(record, route, key, bundle),
    )
    .await;
    stager.finish(result.is_ok())
}

async fn issue<S: AsyncRead + AsyncWrite + Unpin>(
    slot: &mut Slot,
    empty: Snapshot,
    route: &Route,
    leg: keyed::PairingLeg<S>,
    label: &str,
    deadline: Instant,
    local: bool,
) -> Result<Staged, Error> {
    let mut stager = Stager::new(slot, empty, local);
    let result = keyed::enroll_leg(
        leg,
        route,
        device_info(label),
        deadline,
        |record, key, bundle| stager.stage(record, route, key, bundle),
    )
    .await;
    stager.finish(result.is_ok())
}

fn after_commit(slot: &Slot, snapshot: Snapshot, acknowledged: bool) -> Result<Staged, Error> {
    if !slot.current(&snapshot) {
        return Err(Error::Storage);
    }
    Ok(Staged {
        snapshot,
        acknowledged,
    })
}

pub struct Session {
    slot: Slot,
    snapshot: Snapshot,
    identity: Identity,
    state: State,
}

impl Session {
    pub fn open(root: &Path) -> Result<Option<Self>, Error> {
        Self::from_slot(Slot::acquire(root)?)
    }

    fn from_slot(slot: Slot) -> Result<Option<Self>, Error> {
        let snapshot = slot.load()?;
        Self::from_snapshot(slot, snapshot)
    }

    fn from_snapshot(slot: Slot, snapshot: Snapshot) -> Result<Option<Self>, Error> {
        let Some(identity) = snapshot.identity().cloned() else {
            return Ok(None);
        };
        let state = snapshot.state().ok_or(Error::Storage)?;
        Ok(Some(Self {
            slot,
            snapshot,
            identity,
            state,
        }))
    }

    pub fn state(&self) -> State {
        self.state
    }
    pub fn jid(&self) -> &str {
        &self.identity.jid
    }
    pub fn cid(&self) -> [u8; 32] {
        self.identity.cid
    }

    pub fn mark(&self) -> Result<Mark, Error> {
        mark_from_jid(self.jid()).map_err(|_| Error::Unavailable)
    }

    pub fn answer(self, input: &str) -> Result<MarkComparison, Error> {
        self.decide(input).map(|(result, _)| result)
    }

    fn decide(mut self, input: &str) -> Result<(MarkComparison, Self), Error> {
        if self.state != State::Unconfirmed {
            return Err(Error::Occupied);
        }
        let comparison = self
            .mark()?
            .compare_entry(input)
            .map_err(|_| Error::Unavailable)?;
        let action = match comparison {
            MarkComparison::Match => Action::Approve,
            MarkComparison::Mismatch => Action::Mismatch,
            MarkComparison::Incomplete => return Ok((comparison, self)),
        };
        self.snapshot = self.slot.apply(self.snapshot, &self.identity, action)?;
        if comparison == MarkComparison::Match {
            self.state = State::Approved;
        }
        Ok((comparison, self))
    }

    pub fn abandon(mut self) -> Result<(), Error> {
        self.slot
            .apply(self.snapshot, &self.identity, Action::Abandon)?;
        Ok(())
    }

    pub async fn request(
        self,
        request: Request<'_>,
        deadline: Instant,
    ) -> Result<HttpResponse, Error> {
        match self.request_tracking_with_state(request, deadline).await {
            TrackResult::Confirmed {
                result: Ok(response),
                ..
            } => Ok(response),
            TrackResult::Confirmed {
                result: Err(Failure::Uncertain),
                ..
            }
            | TrackResult::Retry {
                uncertain: true, ..
            } => Err(Error::Uncertain),
            TrackResult::Confirmed { result: Err(_), .. }
            | TrackResult::Retry {
                uncertain: false, ..
            } => Err(Error::Unavailable),
            TrackResult::Revoked => Err(Error::Revoked),
            TrackResult::Storage => Err(Error::Storage),
        }
    }

    pub(super) async fn confirm_probe(self) -> ConfirmOutcome {
        self.confirm_probe_until(Instant::now() + Duration::from_secs(15))
            .await
    }

    pub(super) async fn confirm_probe_until(self, deadline: Instant) -> ConfirmOutcome {
        // Admission, not the subsequent HTTP response, earns confirmation.
        let request = Request {
            method: "GET",
            path: "/app/link/local-endpoints",
            headers: &[],
            body: &[],
        };
        match self.request_tracking_with_state(request, deadline).await {
            TrackResult::Confirmed { slot, snapshot, .. } => {
                ConfirmOutcome::Connected(slot, snapshot)
            }
            TrackResult::Retry { session, .. } => {
                if session.slot.current(&session.snapshot) {
                    ConfirmOutcome::Retry(session)
                } else {
                    ConfirmOutcome::Storage
                }
            }
            TrackResult::Revoked => ConfirmOutcome::Revoked,
            TrackResult::Storage => ConfirmOutcome::Storage,
        }
    }

    async fn request_tracking_with_state(
        mut self,
        request: Request<'_>,
        deadline: Instant,
    ) -> TrackResult {
        let Ok(proof) = self.slot.proof_current(&self.snapshot, &self.identity) else {
            return TrackResult::Storage;
        };
        let mut snapshot = Some(self.snapshot);
        let mut admitted = None;
        let mut confirmed_snapshot = None;
        let generation = Generation {
            id: self.identity.handle,
            device: &proof.device,
        };
        let confirm = |id| {
            let mut ok = false;
            if id == self.identity.handle
                && let Some(before) = snapshot.take()
            {
                if proof.confirmed {
                    if self.slot.current(&before) {
                        confirmed_snapshot = Some(before);
                        ok = true;
                    }
                } else if let Ok(after) = self.slot.apply(before, &self.identity, Action::TrafficOk)
                {
                    confirmed_snapshot = Some(after);
                    ok = true;
                }
            }
            admitted = Some(ok);
            ready(ok)
        };
        let result = keyed::request_route(
            proof.dial_route(&self.identity.jid),
            generation,
            request,
            RouteBudget::capped(deadline, keyed::DEFAULT_CANDIDATE_CAP),
            &DialOptions::default(),
            || true,
            confirm,
        )
        .await;
        if let Some(after) = confirmed_snapshot {
            return TrackResult::Confirmed {
                slot: self.slot,
                snapshot: after,
                result,
            };
        }
        if admitted == Some(false) {
            return TrackResult::Storage;
        }
        let uncertain = match result {
            Err(Failure::Revoked(id)) if id == self.identity.handle => {
                let Some(before) = snapshot.take() else {
                    return TrackResult::Storage;
                };
                if self
                    .slot
                    .apply(before, &self.identity, Action::Revoked)
                    .is_err()
                {
                    return TrackResult::Storage;
                }
                return TrackResult::Revoked;
            }
            Err(Failure::Uncertain) => true,
            _ => false,
        };
        let Some(snap) = snapshot.take() else {
            return TrackResult::Storage;
        };
        TrackResult::Retry {
            session: Box::new(Self {
                slot: self.slot,
                snapshot: snap,
                identity: self.identity,
                state: self.state,
            }),
            uncertain,
        }
    }
}

pub(super) enum ConfirmOutcome {
    Connected(Slot, Snapshot),
    Retry(Box<Session>),
    Revoked,
    Storage,
}

enum TrackResult {
    Confirmed {
        slot: Slot,
        snapshot: Snapshot,
        result: Result<HttpResponse, Failure>,
    },
    Retry {
        session: Box<Session>,
        uncertain: bool,
    },
    Revoked,
    Storage,
}

#[cfg(all(test, feature = "full-tests"))]
#[test]
fn commit_cannot_redirect_an_answer_to_another_handle() {
    use super::custody::tests::change_handle_after_staging;
    for acknowledged in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let mut slot = Slot::acquire(root.path()).unwrap();
        let staged = change_handle_after_staging(&mut slot);
        assert!(matches!(
            after_commit(&slot, staged, acknowledged),
            Err(Error::Storage)
        ));
        assert!(slot.load().unwrap().state() == Some(State::Unconfirmed));
    }
}

#[cfg(all(test, feature = "full-tests"))]
#[test]
fn stager_distinguishes_pre_write_rejection_from_storage_failure() {
    use super::custody::tests::direct;
    use crate::private_file::{DurableWriteFault, DurableWriteStage};
    use crate::private_link::tests::base64url_no_pad as encode;
    use spl_core::pairlink::v2::Access;

    struct FailRename;
    impl DurableWriteFault for FailRename {
        fn before(&self, stage: DurableWriteStage) -> std::io::Result<()> {
            if stage == DurableWriteStage::Rename {
                return Err(std::io::Error::other("injected rename failure"));
            }
            Ok(())
        }
    }

    let rec = direct(33);
    let key = spl_transport::credential::generate_p256_csr("test").unwrap();
    let origin = "https://127.0.0.1:7657";
    let header = br#"{"typ":"JWT","alg":"EdDSA","kid":"018bcfe5-6800-7000-8000-000000000002"}"#;
    let claims = serde_json::json!({
        "iss": "127.0.0.1",
        "sub": format!("instance:{}", rec.identity.jid),
        "aud": "spl-relay",
        "scope": "session.dial",
        "ver": 2,
        "instance_id": rec.identity.jid,
        "iat": 20,
        "exp": 4_000_000_000u64,
        "jti": "018bcfe5-6800-7000-8000-000000000001"
    });
    let token = format!(
        "{}.{}.{}",
        encode(header),
        encode(claims.to_string().as_bytes()),
        encode(&[0; 64]),
    );
    let mut wire = vec![2];
    for field in [origin, &token] {
        wire.extend(u16::try_from(field.len()).unwrap().to_be_bytes());
        wire.extend(field.as_bytes());
    }
    wire.extend(4_000_000_000u64.to_be_bytes());
    let relay_route = Route::Relay(origin.into());
    let access = Access::decode(&wire, &relay_route, &rec.identity.jid, 0).unwrap();
    let make_unconfirmed = |relay| keyed::Unconfirmed {
        jid: rec.identity.jid.clone(),
        id: rec.identity.handle,
        ca: rec.ca.clone(),
        leaf: rec.leaf.clone(),
        parents: spl_core::generation::Parents {
            dev: rec.device,
            mig: [0xA5; 32],
        },
        relay,
    };
    let direct_route = Route::Direct {
        addresses: vec![Ipv4Addr::LOCALHOST],
        port: 64321,
    };

    // Pre-write rejection: unexpected relay bundle on a direct route -> Unavailable, slot untouched.
    let root = tempfile::tempdir().unwrap();
    let mut slot = Slot::acquire(root.path()).unwrap();
    let empty = slot.load().unwrap();
    let mut stager = Stager::new(&mut slot, empty, false);
    assert!(!stager.stage(make_unconfirmed(Some(access)), &direct_route, &key, None));
    assert!(stager.persisted.is_none());
    assert!(stager.empty.is_some());
    assert_eq!(stager.finish(false).err(), Some(Error::Unavailable));
    assert!(slot.load().unwrap().identity().is_none());

    // Pre-write rejection: missing relay bundle on a relay route -> Unavailable.
    let empty = slot.load().unwrap();
    let mut stager = Stager::new(&mut slot, empty, false);
    assert!(!stager.stage(make_unconfirmed(None), &relay_route, &key, None));
    assert!(stager.persisted.is_none());
    assert_eq!(stager.finish(false).err(), Some(Error::Unavailable));

    // Pre-write rejection: local=true on a non-loopback direct route -> Unavailable.
    let lan_route = Route::Direct {
        addresses: vec![Ipv4Addr::new(192, 0, 2, 10)],
        port: 64321,
    };
    let empty = slot.load().unwrap();
    let mut stager = Stager::new(&mut slot, empty, true);
    assert!(!stager.stage(make_unconfirmed(None), &lan_route, &key, None));
    assert!(stager.persisted.is_none());
    assert_eq!(stager.finish(false).err(), Some(Error::Unavailable));

    // Valid relay staging reuses the pre-encoded wire bytes without re-reading the clock.
    let empty = slot.load().unwrap();
    let mut stager = Stager::new(&mut slot, empty, false);
    assert!(stager.stage(make_unconfirmed(None), &relay_route, &key, Some(&wire)));
    assert!(matches!(stager.persisted, Some(Some(_))));
    assert!(stager.empty.is_none());
    assert!(stager.finish(true).is_ok());

    // Storage failure after passing pre-write checks -> persisted == Some(None) -> Error::Storage.
    let fail_root = tempfile::tempdir().unwrap();
    let mut fail_slot = Slot::acquire(fail_root.path()).unwrap();
    let empty = fail_slot.load().unwrap();
    fail_slot.set_fault(FailRename);
    let mut stager = Stager::new(&mut fail_slot, empty, false);
    assert!(!stager.stage(make_unconfirmed(None), &direct_route, &key, None));
    assert!(matches!(stager.persisted, Some(None)));
    assert_eq!(stager.finish(false).err(), Some(Error::Storage));
}
