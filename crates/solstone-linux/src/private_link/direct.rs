// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

pub use super::custody::State;
use super::custody::{Action, Direct, Hosted, Identity, Slot, Snapshot, Unavailable};
use spl_core::{
    ca,
    http::HttpResponse,
    mark::{Mark, MarkComparison, mark_from_jid},
    pairlink::v2::{RelayBundle, Route, parse},
};
use spl_transport::{
    credential::generate_p256_csr,
    keyed::{self, Enrollment, Failure, Generation, Request},
};
use std::{future::ready, net::Ipv4Addr, path::Path};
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
    let empty = slot.load()?;
    if empty.identity().is_some() {
        return Err(Error::Occupied);
    }
    let route = link.route();
    let Route::Direct { addresses, port } = route else {
        let leg = keyed::pair_relay_home(&link, deadline)
            .await
            .map_err(|_| Error::Unavailable)?;
        return issue(&mut slot, empty, route, leg, label, deadline).await;
    };
    for &ip in addresses {
        let Some(stream) = connect(ip, *port, deadline).await else {
            continue;
        };
        let Ok(leg) = keyed::pair_home(stream, &link, deadline).await else {
            continue;
        };
        return issue(&mut slot, empty, route, leg, label, deadline).await;
    }
    Err(Error::Unavailable)
}

fn pairing(record: keyed::Unconfirmed, route: &Route, private_key: Vec<u8>) -> Option<Direct> {
    let (addresses, port, hosted) = match (route, record.relay) {
        (Route::Direct { addresses, port }, None) => (addresses.clone(), *port, None),
        (Route::Relay(origin), Some(access)) => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs();
            let spki = ca::extract_spki_der(&record.ca).ok()?;
            let raw = spl_core::relay_window::jid_bytes_from_spki(&spki).ok()?;
            let bundle = RelayBundle::new(
                origin,
                raw,
                access.bearer(origin, now)?,
                access.expires(),
                now,
            )?;
            let saved = Hosted {
                origin: origin.clone(),
                bundle: bundle.wire(origin, raw, now)?.to_vec(),
            };
            (vec![], 0, Some(saved))
        }
        _ => return None,
    };
    Some(Direct {
        identity: Identity {
            jid: record.jid,
            handle: record.id,
            cid: ca::sha256(&record.leaf),
        },
        ca: record.ca,
        leaf: record.leaf,
        private_key,
        device: record.parents.dev,
        migration: record.parents.mig,
        addresses,
        port,
        hosted,
    })
}

async fn issue<S: AsyncRead + AsyncWrite + Unpin>(
    slot: &mut Slot,
    empty: Snapshot,
    route: &Route,
    leg: keyed::PairingLeg<S>,
    label: &str,
    deadline: Instant,
) -> Result<(), Error> {
    let key = generate_p256_csr(label).map_err(|_| Error::Unavailable)?;
    let csr = pem::parse(key.csr_pem).map_err(|_| Error::Unavailable)?;
    let private_key = pem::parse(key.key_pem.as_bytes())
        .map_err(|_| Error::Unavailable)?
        .into_contents();
    let device = Enrollment {
        csr: csr.contents(),
        spki: &key.public_key_spki_der,
        device_label: label,
        platform: Some("linux"),
        client_label: None,
    };
    let mut persisted = None;
    let result = leg
        .enroll(
            device,
            |record| {
                let saved = pairing(record, route, private_key)
                    .is_some_and(|pair| slot.stage(empty, pair).is_ok());
                persisted = Some(saved);
                ready(saved)
            },
            deadline,
        )
        .await;
    match (persisted, result) {
        (Some(false), _) => Err(Error::Storage),
        (Some(true), Ok(())) => Ok(()),
        (Some(true), _) => Err(Error::Uncertain),
        _ => Err(Error::Unavailable),
    }
}

pub struct Session {
    slot: Slot,
    snapshot: Snapshot,
    identity: Identity,
    state: State,
}

impl Session {
    pub fn open(root: &Path) -> Result<Option<Self>, Error> {
        let slot = Slot::acquire(root)?;
        let snapshot = slot.load()?;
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

    pub fn answer(mut self, input: &str) -> Result<MarkComparison, Error> {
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
            MarkComparison::Incomplete => return Ok(comparison),
        };
        self.slot.apply(self.snapshot, &self.identity, action)?;
        Ok(comparison)
    }

    pub fn abandon(mut self) -> Result<(), Error> {
        self.slot
            .apply(self.snapshot, &self.identity, Action::Abandon)?;
        Ok(())
    }

    pub async fn request(
        mut self,
        request: Request<'_>,
        deadline: Instant,
    ) -> Result<HttpResponse, Error> {
        let proof = self.slot.proof(&self.identity)?;
        if !self.slot.current(&self.snapshot) {
            return Err(Error::Storage);
        }
        let mut snapshot = Some(self.snapshot);
        // Storage guarantees exactly one route. Only 07 can have a next address.
        enum Leg<'a> {
            Direct(Ipv4Addr),
            Relay(&'a Hosted),
        }
        let routes = proof
            .addresses
            .into_iter()
            .map(Leg::Direct)
            .chain(proof.hosted.as_ref().map(Leg::Relay));
        for route in routes {
            let mut admitted = None;
            let generation = Generation {
                id: self.identity.handle,
                device: &proof.device,
            };
            let req = Request {
                method: request.method,
                path: request.path,
                headers: request.headers,
                body: request.body,
            };
            let confirm = |id| {
                let ok = id == self.identity.handle
                    && snapshot.take().is_some_and(|before| {
                        if proof.confirmed {
                            self.slot.current(&before)
                        } else {
                            self.slot
                                .apply(before, &self.identity, Action::TrafficOk)
                                .is_ok()
                        }
                    });
                admitted = Some(ok);
                ready(ok)
            };
            let result = match route {
                Leg::Direct(ip) => {
                    let Some(stream) = connect(ip, proof.port, deadline).await else {
                        continue;
                    };
                    keyed::request_after_admission(stream, generation, req, deadline, confirm).await
                }
                Leg::Relay(saved) => {
                    let relay = keyed::RelayDevice {
                        origin: &saved.origin,
                        jid: &self.identity.jid,
                        bundle: &saved.bundle,
                    };
                    relay
                        .request_after_admission(generation, req, deadline, confirm)
                        .await
                }
            };
            match (admitted, result) {
                (Some(false), _) => return Err(Error::Storage),
                (Some(true), Ok(response)) => return Ok(response),
                (_, Err(Failure::Uncertain)) => return Err(Error::Uncertain),
                (None, Err(Failure::Revoked(id))) if id == self.identity.handle => {
                    self.slot.apply(
                        snapshot.take().ok_or(Error::Storage)?,
                        &self.identity,
                        Action::Revoked,
                    )?;
                    return Err(Error::Revoked);
                }
                (None, Err(Failure::Unavailable)) => continue,
                _ => return Err(Error::Unavailable),
            }
        }
        Err(Error::Unavailable)
    }
}
