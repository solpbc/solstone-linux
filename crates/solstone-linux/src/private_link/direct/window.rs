// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! A graphical answer applies only to the exact question still held by
//! the daemon. The window never receives the credential or the handle.
use super::*;
use crate::private_link::{PrivateStateLock, persistent};
use std::{sync::Arc, time::Duration};

pub(crate) enum Source<'a> {
    Local(&'a str),
    Link(spl_core::pairlink::v2::Invitation),
}

pub(crate) enum ResultState {
    Waiting(Box<Session>),
    Connected(Arc<persistent::Owner>),
    Vacant,
}

fn slot(lock: &PrivateStateLock) -> Result<Slot, Error> {
    Ok(Slot::with_lock(
        lock.try_clone().map_err(|_| Error::Storage)?,
    ))
}

pub(crate) fn pending(lock: &PrivateStateLock) -> Result<Session, Error> {
    let session = Session::from_slot(slot(lock)?)?.ok_or(Error::Storage)?;
    if session.state() == State::Confirmed {
        return Err(Error::Occupied);
    }
    Ok(session)
}

pub(crate) async fn stage(
    lock: &PrivateStateLock,
    source: Source<'_>,
    label: &str,
) -> Result<Session, Error> {
    let mut slot = slot(lock)?;
    let deadline = Instant::now() + Duration::from_secs(30);
    let session = match source {
        Source::Local(jid) => {
            let path = crate::local_journal::default_socket_path().ok_or(Error::Unavailable)?;
            local::begin(slot, &path, jid, label, deadline).await?
        }
        Source::Link(link) => {
            let issued = enroll_in(&mut slot, link, label, deadline).await?;
            Session::from_snapshot(slot, issued.snapshot)?.ok_or(Error::Storage)?
        }
    };
    if session.state() != State::Unconfirmed || !session.slot.current(&session.snapshot) {
        return Err(Error::Storage);
    }
    Ok(session)
}

impl Session {
    pub(crate) fn local_question(&self) -> bool {
        self.snapshot.local()
    }

    pub(crate) fn question_id(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut digest = Sha256::new();
        digest.update(self.jid().as_bytes());
        digest.update(self.identity.handle);
        digest.update(self.cid());
        format!("{:x}", digest.finalize())
    }

    pub(crate) async fn answer_window(
        mut self,
        lock: &PrivateStateLock,
        action: &str,
    ) -> Result<ResultState, Error> {
        match (self.state, action) {
            (State::Unconfirmed, "yes") => {
                self.snapshot = self
                    .slot
                    .apply(self.snapshot, &self.identity, Action::Approve)?;
                self.state = State::Approved;
            }
            (State::Approved, "retry") => {}
            (State::Unconfirmed, "no") => {
                self.slot
                    .apply(self.snapshot, &self.identity, Action::Mismatch)?;
                return Ok(ResultState::Vacant);
            }
            (State::Approved, "abandon") => {
                self.abandon()?;
                return Ok(ResultState::Vacant);
            }
            _ => return Ok(ResultState::Waiting(Box::new(self))),
        }

        let identity = self.identity.clone();
        let mut confirmed = false;
        let result = self
            .request_tracking(
                Request {
                    method: "GET",
                    path: "/app/link/local-endpoints",
                    headers: &[],
                    body: &[],
                },
                Instant::now() + Duration::from_secs(15),
                &mut confirmed,
            )
            .await;
        if confirmed {
            let persistent::Startup::Confirmed(owner) =
                persistent::inspect(lock).map_err(|_| Error::Storage)?
            else {
                return Err(Error::Storage);
            };
            if !owner.matches(&identity) {
                return Err(Error::Storage);
            }
            return Ok(ResultState::Connected(owner));
        }
        if let Err(error @ (Error::Revoked | Error::Storage)) = result {
            return Err(error);
        }
        let approved = pending(lock)?;
        if approved.identity != identity || approved.state() != State::Approved {
            return Err(Error::Storage);
        }
        Ok(ResultState::Waiting(Box::new(approved)))
    }
}
