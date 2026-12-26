// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use crate::private_link::direct::{
    Error, Session, State,
    window::{self, ResultState, Source},
};
use crate::sync_health::HealthState;
use std::hash::{BuildHasher, RandomState};

pub(super) fn legacy_vacancy(lock: &PrivateStateLock) -> bool {
    use crate::private_link::persistent;
    if pairing_commit_pending(lock.root()) {
        crate::journal_mark::interrupted_vacancy(lock.root())
    } else {
        matches!(persistent::inspect(lock), Ok(persistent::Startup::Vacant))
    }
}

impl Phase {
    pub(super) fn verified_removal(&mut self, blocked: bool) {
        self.current_owner_pairing_id = None;
        self.pairing_ended = true;
        self.durable = if blocked { "unavailable" } else { "unpaired" }.into();
        self.owner_status = if blocked { "failed" } else { "absent" }.into();
        self.fault = None;
    }
}

impl WindowControlSupervisor {
    pub(super) fn hold_keyed(&mut self, session: Session) {
        self.keyed_slot = true;
        self.upload.link_facts().set_journal_mark_held(true);
        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
        self.attempt_counter += 1;
        // Reopening the same held record presents a new question. An
        // answer queued for an earlier presentation cannot confirm it.
        let round = RandomState::new().hash_one(self.attempt_counter);
        let kind = if session.local_question() {
            "local"
        } else {
            "link"
        };
        phase.attempt = Some(AttemptDocument {
            id: format!("spl2-{kind}-{round:016x}"),
            pairing_id: session.question_id(),
            state: if session.state() == State::Approved {
                "approved"
            } else {
                "pending"
            }
            .into(),
            mark: format_spoken_mark(session.jid()),
        });
        phase.pending_instance_id = Some(session.jid().to_owned());
        phase.durable = "held".into();
        phase.pairing_ended = false;
        phase.fault = None;
        self.keyed_pending = Some(session);
    }

    async fn disconnect_here(&mut self, expected: &str) {
        if !self.keyed_slot || self.activation_blocked || expected.is_empty() {
            return;
        }
        {
            let phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            if phase.durable != "confirmed"
                || phase
                    .current_owner_pairing_id
                    .as_deref()
                    .or(phase.failed_owner_pairing_id.as_deref())
                    != Some(expected)
            {
                return;
            }
        }
        if let Some(owner) = &self.owner {
            owner.fence_writer();
        }
        self.upload.prepare_new_owner();
        if let Some(keyed) = self.keyed.take() {
            keyed.retire();
        }
        if let Some(owner) = self.owner.take() {
            self.activation_blocked = owner.shutdown().await.is_err();
        }
        self.current_owner_identity_key = None;
        let saved =
            crate::private_link::persistent::disconnect(&self.cloned_lock, expected).is_ok();
        if saved {
            close_journal_and_forget(
                self.open_journal.clone(),
                self.cloned_lock.root().to_owned(),
                "local-disconnect",
            )
            .await;
            crate::sync_health::forget_paired_journal(&resolve_state_dir(&self.config_paths));
            self.sync_reset.reset_association_blockers();
        } else {
            close_journal_in_blocking(self.open_journal.clone()).await;
            self.activation_blocked = true;
        }
        self.upload.publish_link_fact(if self.activation_blocked {
            LinkFact::PrivateStateInvalid
        } else {
            LinkFact::PairingRequired
        });
        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
        phase.verified_removal(self.activation_blocked);
        phase.failed_owner_pairing_id = None;
        phase.open_journal = None;
        if !saved {
            phase.fault = Some("disconnect-failed".into());
        }
    }

    pub(super) fn legacy_writable(&self) -> bool {
        use crate::private_link::persistent;
        if self.keyed_slot {
            self.keyed.is_none()
                && self.keyed_pending.is_none()
                && !self.activation_blocked
                && legacy_vacancy(&self.cloned_lock)
        } else {
            matches!(persistent::uses_slot(self.cloned_lock.root()), Ok(false))
        }
    }

    /// An older pairing a new link may take the place of: one the journal has ended, or
    /// one that was never finished. What is saved stays until the owner has confirmed the
    /// new mark.
    fn replaceable(&self) -> bool {
        if self.keyed_slot || !self.legacy_writable() {
            return false;
        }
        let phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
        let durable = phase.durable.clone();
        drop(phase);
        match durable.as_str() {
            "confirmed" => self.health_and_facts().0.state == HealthState::RePairRequired,
            "held" => true,
            _ => false,
        }
    }

    pub(super) async fn handle_verified(
        &mut self,
        action: &str,
        first: &str,
        second: &str,
    ) -> String {
        if action == "disconnect" {
            self.disconnect_here(second).await;
        } else if action == "link" && self.replaceable() {
            return self.handle_begin_pairing(first.to_owned()).await;
        } else if matches!(action, "local" | "link") {
            let vacant = self.phase.lock().unwrap_or_else(|p| p.into_inner()).durable == "unpaired";
            if !vacant
                || self.owner.is_some()
                || self.pending_candidate.is_some()
                || self.keyed_pending.is_some()
                || self.activation_blocked
                || (pairing_commit_pending(self.cloned_lock.root())
                    && !(self.keyed_slot && self.legacy_writable()))
            {
                return self.assemble_current(None);
            }
            let source = if action == "local" {
                Source::Local(first)
            } else {
                let Ok(link) = adapt_graphical_link(first) else {
                    return self.keyed_failure("malformed-link");
                };
                let Some(invitation) = parse_graphical_v2_invitation(&link) else {
                    match parse_legacy_link(&link) {
                        Err(PrivateStateError::InsecureRelay) => {
                            return self.keyed_failure("insecure-relay");
                        }
                        Err(_) => return self.keyed_failure("malformed-link"),
                        Ok(_) => {}
                    }
                    if !self.legacy_writable() {
                        return self.keyed_failure("storage-failed");
                    }
                    self.phase
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .pairing_ended = false;
                    return self.handle_begin_pairing(link).await;
                };
                Source::Link(invitation)
            };
            if crate::journal_mark::prepare_keyed_setup(&self.cloned_lock)
                .await
                .is_err()
            {
                return self.keyed_failure("storage-failed");
            }
            match window::stage(&self.cloned_lock, source, &self.device_label).await {
                Ok(session) => {
                    self.keyed_slot = true;
                    self.upload.prepare_new_owner();
                    if crate::config::sanitize_link_authority(&self.config_paths).is_err() {
                        return self.keyed_failure("storage-failed");
                    }
                    self.sync_reset.stage_from_vacant_slot();
                    crate::sync_health::forget_paired_journal(&resolve_state_dir(
                        &self.config_paths,
                    ));
                    forget_origin_in_blocking(
                        self.cloned_lock.root().to_owned(),
                        "pairing-replaced",
                    )
                    .await;
                    self.hold_keyed(session);
                }
                Err(Error::DifferentJournal) => return self.keyed_failure("different-journal"),
                Err(Error::Occupied | Error::Storage) => {
                    return self.keyed_failure("storage-failed");
                }
                Err(_) if action == "local" => return self.keyed_failure("local-connect-failed"),
                Err(_) => return self.keyed_failure("pair-failed"),
            }
        } else {
            let matches = self
                .phase
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .attempt
                .as_ref()
                .is_some_and(|a| {
                    a.id == first
                        && a.pairing_id == second
                        && matches!(
                            (a.state.as_str(), action),
                            ("pending", "yes" | "no") | ("approved", "retry" | "abandon")
                        )
                });
            if !matches {
                return self.assemble_current(None);
            }
            let Some(session) = self.keyed_pending.take() else {
                return self.assemble_current(None);
            };
            let result = session.answer_window(action).await;
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.attempt = None;
                phase.pending_instance_id = None;
            }
            match result {
                Ok(ResultState::Waiting(session)) => self.hold_keyed(*session),
                Ok(ResultState::Connected(owner)) => {
                    self.upload.link_facts().set_journal_mark_held(false);
                    self.paired_anew();
                    if let Err(error) = self.start_keyed_owner(owner).await {
                        if matches!(error, PrivateStateError::MalformedCredential) {
                            return self.keyed_failure("storage-failed");
                        }
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.durable = "confirmed".into();
                        phase.owner_status = "failed".into();
                        phase.fault = Some("owner-start-failed".into());
                    } else {
                        // A receipt belongs only to this command reply. A status
                        // read, including one after a timeout, cannot recreate it.
                        return self.assemble_current_with_attempt(
                            None,
                            Some(AttemptDocument {
                                id: first.into(),
                                pairing_id: second.into(),
                                state: "confirmed".into(),
                                mark: None,
                            }),
                        );
                    }
                }
                Ok(ResultState::Vacant) | Err(Error::Revoked) => {
                    self.upload.link_facts().set_journal_mark_held(false);
                    self.upload.publish_link_fact(LinkFact::PairingRequired);
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.durable = "unpaired".into();
                    phase.fault = match (action, result) {
                        (_, Err(Error::Revoked)) => {
                            phase.pairing_ended = true;
                            None
                        }
                        ("no", _) => Some("mark-mismatch".into()),
                        _ => None,
                    };
                }
                Err(_) => return self.keyed_failure("storage-failed"),
            }
        }
        self.assemble_current(None)
    }

    fn keyed_failure(&mut self, reason: &str) -> String {
        {
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            if reason == "storage-failed" {
                self.keyed_slot = true;
                phase.durable = "unavailable".into();
            }
            phase.fault = Some(reason.into());
            phase.attempt = Some(AttemptDocument {
                id: String::new(),
                pairing_id: String::new(),
                state: "failed".into(),
                mark: None,
            });
        }
        self.assemble_current(None)
    }
}
