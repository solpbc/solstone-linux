// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use crate::private_link::direct::{
    Error, Session, State,
    window::{self, ResultState, Source},
};
use std::hash::{BuildHasher, RandomState};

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

    pub(super) async fn handle_verified(
        &mut self,
        action: &str,
        first: &str,
        second: &str,
    ) -> String {
        if matches!(action, "local" | "link") {
            let vacant = self.phase.lock().unwrap_or_else(|p| p.into_inner()).durable == "unpaired";
            if !vacant
                || self.owner.is_some()
                || self.pending_candidate.is_some()
                || self.keyed_pending.is_some()
                || self.activation_blocked
                || pairing_commit_pending(self.cloned_lock.root())
            {
                return self.assemble_current(None);
            }
            let source = if action == "local" {
                Source::Local(first)
            } else {
                let Ok(link) = adapt_graphical_link(first) else {
                    return self.keyed_failure("malformed-link");
                };
                let Some(invitation) = link
                    .split_once('#')
                    .and_then(|(_, fragment)| pairlink::v2::parse(fragment))
                else {
                    if !self.keyed_slot
                        && matches!(
                            crate::private_link::persistent::uses_slot(self.cloned_lock.root()),
                            Ok(false)
                        )
                        && pairlink::parse(&link).is_ok()
                    {
                        return self.handle_begin_pairing(link).await;
                    }
                    return self.keyed_failure("malformed-link");
                };
                Source::Link(invitation)
            };
            match window::stage(&self.cloned_lock, source, &self.device_label).await {
                Ok(session) => {
                    self.keyed_slot = true;
                    self.upload.prepare_new_owner();
                    if crate::config::sanitize_link_authority(&self.config_paths).is_err() {
                        return self.keyed_failure("storage-failed");
                    }
                    self.sync_reset.reset_association_blockers();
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
            let result = session.answer_window(&self.cloned_lock, action).await;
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
                    if self.start_keyed_owner(owner).await.is_err() {
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.durable = "confirmed".into();
                        phase.owner_status = "failed".into();
                        phase.fault = Some("owner-start-failed".into());
                    } else {
                        // A receipt belongs only to this command reply. A status
                        // read, including one after a timeout, cannot recreate it.
                        let current = self.assemble_current(None);
                        if let Ok(mut doc) = serde_json::from_str::<ControlDocument>(&current) {
                            doc.attempt = Some(AttemptDocument {
                                id: first.into(),
                                pairing_id: second.into(),
                                state: "confirmed".into(),
                                mark: None,
                            });
                            return serde_json::to_string(&doc).unwrap_or(current);
                        }
                        return current;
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
