// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Sync's part of moving an old terminal install in: settling how the terminal
//! history continues, then delivering what the old spool still holds.
//!
//! Listing, reading and disposal each require the old spool lock. Network
//! calls run without it, against an immutable copy of one segment.

mod spool;
use spool::{Payload, Pending, Spool};

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use solstone_terminal::legacy::{self, LegacySegment};
use spl_transport::credential::Credential;

use super::{SyncWorker, unique_listing_file, verify_receipt};
use crate::private_file::FileStamp;
use crate::private_link::{MigrationReply, compute_pairing_id};
use crate::recovery::CaptureZone;
use crate::terminal::takeover_continuity::{self as continuity, MigrationAnswer};
use crate::terminal::takeover_state::{self, Continuity, Stored};

const MIGRATION_TIMEOUT: Duration = Duration::from_secs(30);
const MIGRATION_BACKOFF_FIRST: f64 = 5.0;
const MIGRATION_BACKOFF_MAX: f64 = 300.0;
const REFUSED_SEGMENT_RETRY: f64 = 3600.0;
const DRAIN_PASS_BUDGET: Duration = Duration::from_secs(60);

pub(crate) fn prune_legacy_refused(
    legacy_refused: &std::sync::Mutex<std::collections::HashSet<PathBuf>>,
    data_roots: &[PathBuf],
) {
    let mut refused = legacy_refused.lock().unwrap_or_else(|p| p.into_inner());
    refused.retain(|path| {
        data_roots.iter().any(|root| path.starts_with(root)) && fs::symlink_metadata(path).is_ok()
    });
}

impl SyncWorker {
    /// Settles continuity; called at the start of a pass, so anything it settles
    /// releases this pass's uploads.
    pub(super) async fn takeover_settle(&mut self) {
        let state_dir = self.config.state_dir();
        let Stored::Present(state) = takeover_state::load(&state_dir) else {
            return;
        };
        let config_root = self.config.config_dir.clone();
        if let continuity::LocalSettle::Migrate {
            replaces,
            caller_id,
            ours,
        } = continuity::settle_locally(&state_dir, &config_root, &state).await
        {
            self.send_migration(&replaces, &caller_id, &ours).await;
        }
        if let Stored::Present(state) = takeover_state::load(&state_dir) {
            continuity::tidy_settled(&state);
        }
    }

    /// Delivers what the old spool holds, after the pass's own uploads and within
    /// a budget, so a large backlog doesn't hold new captures back.
    pub(super) async fn takeover_drain(&mut self) {
        let state_dir = self.config.state_dir();
        let Stored::Present(state) = takeover_state::load(&state_dir) else {
            self.legacy_refused
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clear();
            return;
        };
        if state.continuity.is_some() {
            self.drain_legacy(&state_dir).await;
        }
    }

    fn save_settled_from_journal(&self, settled: Continuity) {
        let result = takeover_state::update(&self.config.state_dir(), |state| {
            state.continuity = Some(settled);
            state.last_answer = None;
            state.finish_if_complete();
        });
        if let Err(error) = result {
            tracing::warn!(%error, "could not record how terminal history continues");
        }
    }

    async fn send_migration(&mut self, replaces: &str, caller_id: &str, ours: &Credential) {
        if self.clock.monotonic_seconds() < self.migration_next_at {
            return;
        }
        let Some(capability) = self.association.capability.clone() else {
            return;
        };
        // Only ever from the device the stored request names.
        if compute_pairing_id(&ours.client_cert_pem) != capability.writer().pairing_id() {
            return;
        }
        let state_dir = self.config.state_dir();
        let record = match takeover_state::update(&state_dir, |state| {
            continuity::stored_or_new_migration(state, replaces, caller_id)
        }) {
            Ok(Some(Ok(record))) => record,
            Ok(_) | Err(_) => return,
        };
        let reply = capability
            .clients_self_migration_put(record.body, MIGRATION_TIMEOUT)
            .await;
        let answer = match reply {
            MigrationReply::Answered { status, reason } => {
                continuity::classify_answer(status, reason.as_deref())
            }
            MigrationReply::Unreachable => {
                MigrationAnswer::Retry(continuity::JOURNAL_UNREACHABLE.to_owned())
            }
        };
        match answer {
            MigrationAnswer::Settled(settled) => {
                self.migration_backoff = MIGRATION_BACKOFF_FIRST;
                self.save_settled_from_journal(settled);
            }
            MigrationAnswer::Retry(text) => {
                let delay = self.migration_backoff;
                self.migration_backoff = (delay * 2.0).min(MIGRATION_BACKOFF_MAX);
                self.migration_next_at = self.clock.monotonic_seconds() + delay;
                let _ = takeover_state::update(&state_dir, |state| {
                    if state.last_answer.as_ref() != Some(&text) {
                        tracing::warn!(%text, "the move from solstone for tmux is waiting");
                    }
                    state.last_answer = Some(text);
                });
            }
        }
    }

    async fn drain_legacy(&mut self, state_dir: &Path) {
        let Stored::Present(state) = takeover_state::load(state_dir) else {
            return;
        };
        prune_legacy_refused(&self.legacy_refused, &state.data_roots);
        let deadline = Instant::now() + DRAIN_PASS_BUDGET;
        for root in &state.data_roots {
            let usable = state
                .roots
                .get(root)
                .is_some_and(|record| record.recovered && record.problem.is_none());
            if !usable {
                continue;
            }
            let Ok(guard) = legacy::open(root) else {
                continue;
            };
            let Some(spool) = Spool::new(root, &guard) else {
                continue;
            };
            let Ok(listing) = guard.segments() else {
                continue;
            };
            let waiting = listing.segments.len();
            let held = listing.held.len();
            let problem_paths: Vec<PathBuf> =
                listing.problems.iter().map(|p| p.path.clone()).collect();
            let unchanged = state.roots.get(root).is_some_and(|record| {
                record.waiting == waiting
                    && record.held == held
                    && record.problem_paths == problem_paths
            });
            if !unchanged {
                let _ = takeover_state::update(state_dir, |stored| {
                    let record = stored.roots.entry(root.clone()).or_default();
                    record.waiting = waiting;
                    record.held = held;
                    record.problem_paths = problem_paths.clone();
                });
            }
            let pending: Vec<_> = listing
                .segments
                .into_iter()
                .filter_map(|segment| Pending::new(&guard, segment))
                .collect();
            let ledger = root.join("sync-ledger");
            let ledger_stamp = ledger
                .symlink_metadata()
                .ok()
                .filter(|m| m.is_dir())
                .map(|m| FileStamp::from_metadata(&m));
            drop(guard);
            let Some(removed) = self.deliver_legacy_listing(&spool, pending, deadline).await else {
                return;
            };
            if removed == waiting
                && held == 0
                && problem_paths.is_empty()
                && let Some(stamp) = ledger_stamp
                && let Some(guard) = spool.reopen()
                && guard.is_drained()
            {
                self.client.with_association_current(&self.association, || {
                    if ledger
                        .symlink_metadata()
                        .is_ok_and(|m| FileStamp::from_metadata(&m) == stamp)
                    {
                        let _ = fs::remove_dir_all(&ledger);
                    }
                });
            }
        }
    }

    /// Delivers one root's finished segments, newest day first as sync does.
    /// Return how many were removed. None stops the pass.
    async fn deliver_legacy_listing(
        &mut self,
        spool: &Spool<'_>,
        segments: Vec<Pending>,
        deadline: Instant,
    ) -> Option<usize> {
        let mut removed = 0;
        let mut by_day: HashMap<String, Vec<Pending>> = HashMap::new();
        for pending in segments {
            by_day
                .entry(pending.segment.day.clone())
                .or_default()
                .push(pending);
        }
        let mut days: Vec<String> = by_day.keys().cloned().collect();
        days.sort_by(|a, b| b.cmp(a));
        for day in days {
            let now = self.clock.wall_seconds();
            let due: Vec<Pending> = by_day
                .remove(&day)
                .unwrap_or_default()
                .into_iter()
                .filter(|pending| {
                    self.legacy_retry
                        .get(&pending.segment.dir)
                        .is_none_or(|at| now >= *at)
                })
                .collect();
            if due.is_empty() {
                continue;
            }
            if !self.is_active() || self.circuit_open {
                return None;
            }
            let custody = self
                .client
                .fetch_source_day_custody(&day, Some(crate::terminal::SOURCE))
                .await;
            if !self.association_is_current() {
                return None;
            }
            // Without the journal's list a segment can't be proven absent.
            if custody.error_type.is_some() {
                return None;
            }
            for pending in due {
                if !self.is_running()
                    || !self.association_is_current()
                    || Instant::now() >= deadline
                {
                    return None;
                }
                let segment = &pending.segment;
                if pending.oversized() {
                    self.delay_legacy_segment(segment, true);
                    continue;
                }
                let Some(payload) = pending.prepare(spool) else {
                    continue;
                };
                if !self.association_is_current() {
                    return None;
                }
                if journal_holds_all_of(&custody.items, segment, &payload) {
                    self.client.note_delivery_here(&self.association);
                } else if !self.upload_legacy_segment(segment, &payload).await? {
                    continue;
                }
                let Some(guard) = spool.reopen() else {
                    continue;
                };
                if self
                    .client
                    .with_association_current(&self.association, || {
                        pending.remove(&guard, &payload)
                    })?
                    .is_some()
                {
                    removed += 1;
                    self.legacy_retry.remove(&segment.dir);
                    self.legacy_refused
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .remove(&segment.dir);
                }
            }
        }
        Some(removed)
    }

    /// Some(true) confirms this snapshot. None stops the pass.
    async fn upload_legacy_segment(
        &mut self,
        segment: &LegacySegment,
        payload: &Payload,
    ) -> Option<bool> {
        let zone = segment.zone.as_ref().map(|time| CaptureZone {
            tz: time.tz.clone(),
            utc_offset_seconds: time.utc_offset_seconds,
        });
        self.terminal
            .set_activity(crate::terminal::SyncActivity::Working);
        let result = self
            .keep_hearing(self.client.upload_legacy_terminal(
                &segment.day,
                &segment.segment,
                &payload.files,
                zone.as_ref(),
            ))
            .await;
        self.terminal
            .set_activity(crate::terminal::SyncActivity::Idle);
        if result.stale_capability || !self.association_is_current() {
            return None;
        }
        let received = result.success
            && result.file_descriptors.as_ref().is_some_and(|descriptors| {
                let paths: Vec<_> = payload.files.iter().map(|(path, _)| path.clone()).collect();
                verify_receipt(&paths, &payload.proof, descriptors)
            });
        // The journal answered, but not with a receipt: this one waits, the rest go.
        let answered_without_receipt = result.success && !received;
        let removed_there = result.status_code == Some(500)
            && result.reason_code.as_deref() == Some("segment_removed");
        if received || removed_there {
            self.record_contact(false);
            self.reset_failures();
            return Some(true);
        }
        let bounded = matches!(result.status_code, Some(400..=499))
            || (result.status_code.is_some_and(|status| status >= 500)
                && result.reason_code.is_some());
        if answered_without_receipt || (bounded && !self.client.is_revoked()) {
            let refused = answered_without_receipt
                || matches!(
                    result.status_code,
                    Some(code) if (400..=499).contains(&code) && !matches!(code, 401 | 403 | 408 | 425 | 429)
                );
            self.delay_legacy_segment(segment, refused);
            return Some(false);
        }
        // Anything else is the link or the journal: try again next pass.
        None
    }

    fn delay_legacy_segment(&mut self, segment: &LegacySegment, refused: bool) {
        let at = self.clock.wall_seconds() + REFUSED_SEGMENT_RETRY;
        self.legacy_retry.insert(segment.dir.clone(), at);
        if refused {
            self.legacy_refused
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(segment.dir.clone());
        }
    }
}

/// Only when one listed row accounts for every file here, byte for byte, may the
/// segment go without being sent. Anything less is sent, and the journal sorts out
/// what it already has.
fn journal_holds_all_of(
    items: &[crate::upload::ListingEntry],
    segment: &LegacySegment,
    payload: &Payload,
) -> bool {
    let mut rows = items.iter().filter(|entry| {
        entry.segment.as_deref() == Some(&segment.segment)
            || entry.key.as_deref() == Some(&segment.segment)
    });
    let (Some(row), None) = (rows.next(), rows.next()) else {
        return false;
    };
    payload.proof.iter().all(|(name, len, sha)| {
        unique_listing_file(row, name).is_some_and(|remote| {
            matches!(remote.status.as_deref(), Some("present" | "processed"))
                && remote.size == Some(*len)
                && remote
                    .sha256
                    .as_ref()
                    .is_some_and(|hash| hash.eq_ignore_ascii_case(sha))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::test_worker_for_takeover as test_worker;
    use super::super::*;
    use super::*;
    use crate::journal_mark::{is_pairing_confirmed, pairing_commit_pending, write_pairing_answer};
    use crate::private_link::{load_credential, persist_credential};
    use crate::terminal::takeover_continuity::LEGACY_CREDENTIALS_FILENAME;
    use crate::terminal::takeover_state::TakeoverState;
    use crate::terminal::takeover_state::{Phase, RootRecord};
    use serde_json::{Value, json};

    const DAY: &str = "20260101";
    const SEGMENT: &str = "101500_300";
    const MIGRATION: &str = "/app/network/api/clients/self/migration";
    const INGEST: &str = "/app/devices/ingest";

    struct Fixture {
        temp: tempfile::TempDir,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                temp: tempfile::tempdir().unwrap(),
            }
        }

        fn legacy_config(&self) -> PathBuf {
            self.temp.path().join("legacy-config")
        }

        fn legacy_data(&self) -> PathBuf {
            self.temp.path().join("legacy-data")
        }

        fn segment_dir(&self) -> PathBuf {
            self.legacy_data()
                .join("captures")
                .join(DAY)
                .join("host.tmux")
                .join(SEGMENT)
        }

        fn write_legacy_segment(&self) -> Value {
            let dir = self.segment_dir();
            fs::create_dir_all(&dir).unwrap();
            let body = b"terminal capture";
            fs::write(dir.join("tmux_main_screen.jsonl"), body).unwrap();
            fs::write(
                dir.with_file_name(format!("{SEGMENT}.zone.json")),
                r#"{"tz":"Asia/Kolkata","utc_offset_seconds":19800}"#,
            )
            .unwrap();
            json!({
                "status": "ok",
                "segment": SEGMENT,
                "file_descriptors": [{
                    "submitted": "tmux_main_screen.jsonl",
                    "written": "tmux_main_screen.jsonl",
                    "size": body.len(),
                    "sha256": sha256_file(&dir.join("tmux_main_screen.jsonl")).unwrap(),
                    "disposition": "written",
                }],
            })
        }

        /// An old pairing to the same journal as `app`, under another device.
        fn write_legacy_credential(&self, app: &Credential) -> Credential {
            let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
            let cert = rcgen::CertificateParams::new(Vec::<String>::new())
                .unwrap()
                .self_signed(&key)
                .unwrap();
            let credential = Credential {
                client_cert_pem: cert.pem(),
                client_key_pem: key.serialize_pem(),
                ..app.clone()
            };
            fs::create_dir_all(self.legacy_config()).unwrap();
            fs::write(
                self.legacy_config().join(LEGACY_CREDENTIALS_FILENAME),
                serde_json::to_vec(&credential).unwrap(),
            )
            .unwrap();
            credential
        }

        fn write_state(&self, worker: &SyncWorker) {
            let mut state = TakeoverState {
                phase: Phase::Recovered,
                config_roots: vec![self.legacy_config()],
                data_roots: vec![self.legacy_data()],
                settings_applied: true,
                terminal_settled: true,
                ..TakeoverState::default()
            };
            state.roots.insert(
                self.legacy_data(),
                RootRecord {
                    recovered: true,
                    ..RootRecord::default()
                },
            );
            takeover_state::save(&worker.config.state_dir(), &state).unwrap();
        }
    }

    fn pair_app(worker: &SyncWorker, credential: &Credential) {
        fs::create_dir_all(&worker.config.config_dir).unwrap();
        persist_credential(&worker.config.config_dir, credential).unwrap();
        write_pairing_answer(
            &worker.config.config_dir,
            &compute_pairing_id(&credential.client_cert_pem),
        )
        .unwrap();
    }

    fn stored(worker: &SyncWorker) -> TakeoverState {
        *match takeover_state::load(&worker.config.state_dir()) {
            Stored::Present(state) => state,
            other => panic!("{other:?}"),
        }
    }

    async fn run_takeover(worker: &mut SyncWorker) {
        worker.takeover_settle().await;
        worker.takeover_drain().await;
    }

    fn exact_requests(server: &crate::test_support::LinkedMockServer, uri: &str) -> usize {
        server
            .requests()
            .iter()
            .filter(|request| request.uri == uri)
            .count()
    }

    fn custody_empty() -> Value {
        json!({"protocol_version": 3, "total": 0, "items": []})
    }

    #[tokio::test]
    async fn the_handover_goes_first_and_then_the_waiting_segment_arrives() {
        let fixture = Fixture::new();
        let receipt = fixture.write_legacy_segment();
        let (server, mut worker) = test_worker(
            &fixture.temp,
            vec![
                (200, json!({"status": "ok"})),
                custody_response(custody_empty()),
                (200, receipt),
            ],
        )
        .await;
        pair_app(&worker, &server.credential());
        fixture.write_legacy_credential(&server.credential());
        fixture.write_state(&worker);

        run_takeover(&mut worker).await;

        let uris: Vec<String> = server.requests().into_iter().map(|r| r.uri).collect();
        let migrate = uris.iter().position(|uri| uri == MIGRATION).unwrap();
        let ingest = uris.iter().position(|uri| uri == INGEST).unwrap();
        assert!(migrate < ingest, "{uris:?}");
        let upload = server
            .requests()
            .into_iter()
            .find(|request| request.uri == INGEST)
            .unwrap();
        let body = String::from_utf8_lossy(&upload.body).into_owned();
        assert!(body.contains("\"source\":\"tmux\""), "{body}");
        assert!(
            body.contains("19800"),
            "the old zone arrives as meta: {body}"
        );
        assert!(!fixture.segment_dir().exists());
        let state = stored(&worker);
        assert_eq!(state.continuity, Some(Continuity::Continued));
        assert_eq!(state.phase, Phase::Done);
        assert!(
            !fixture
                .legacy_config()
                .join(LEGACY_CREDENTIALS_FILENAME)
                .exists(),
            "the journal no longer accepts it"
        );
    }

    #[tokio::test]
    async fn an_unavailable_journal_is_retried_with_the_same_bytes_and_nothing_uploads() {
        let fixture = Fixture::new();
        fixture.write_legacy_segment();
        let unavailable = json!({"reason_code": "migration_state_unavailable"});
        let (server, mut worker) = test_worker(
            &fixture.temp,
            vec![(503, unavailable.clone()), (503, unavailable)],
        )
        .await;
        pair_app(&worker, &server.credential());
        fixture.write_legacy_credential(&server.credential());
        fixture.write_state(&worker);

        run_takeover(&mut worker).await;
        worker.migration_next_at = f64::NEG_INFINITY;
        run_takeover(&mut worker).await;

        let puts: Vec<_> = server
            .requests()
            .into_iter()
            .filter(|request| request.uri == MIGRATION)
            .collect();
        assert_eq!(puts.len(), 2);
        assert_eq!(puts[0].body, puts[1].body);
        assert_eq!(exact_requests(&server, INGEST), 0);
        assert!(fixture.segment_dir().exists());
        let state = stored(&worker);
        assert_eq!(state.continuity, None);
        assert_eq!(
            state.last_answer.as_deref(),
            Some("migration_state_unavailable")
        );
        assert!(
            takeover_state::load(&worker.config.state_dir()).uploads_gated(),
            "the app's own terminal segments wait too"
        );
    }

    #[test]
    fn an_answer_is_logged_when_it_changes_and_not_on_every_retry() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (_, lines) = crate::test_support::capture_logs(|| {
            runtime.block_on(async {
                let fixture = Fixture::new();
                let unavailable = json!({"reason_code": "migration_state_unavailable"});
                let (server, mut worker) = test_worker(
                    &fixture.temp,
                    vec![
                        (503, unavailable.clone()),
                        (503, unavailable),
                        (500, json!({})),
                    ],
                )
                .await;
                pair_app(&worker, &server.credential());
                fixture.write_legacy_credential(&server.credential());
                fixture.write_state(&worker);
                for _ in 0..3 {
                    worker.migration_next_at = f64::NEG_INFINITY;
                    run_takeover(&mut worker).await;
                }
                assert_eq!(stored(&worker).last_answer.as_deref(), Some("status 500"));
            });
        });
        for answer in ["migration_state_unavailable", "status 500"] {
            assert_eq!(
                lines.iter().filter(|line| line.contains(answer)).count(),
                1,
                "{answer}: {lines:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_permanent_refusal_is_recorded_and_held_captures_still_go() {
        for (reason, attention) in [
            ("migration_forbidden", false),
            ("migration_operation_conflict", true),
        ] {
            let fixture = Fixture::new();
            let receipt = fixture.write_legacy_segment();
            let (server, mut worker) = test_worker(
                &fixture.temp,
                vec![
                    (409, json!({"reason_code": reason})),
                    custody_response(custody_empty()),
                    (200, receipt),
                ],
            )
            .await;
            pair_app(&worker, &server.credential());
            fixture.write_legacy_credential(&server.credential());
            fixture.write_state(&worker);

            run_takeover(&mut worker).await;
            worker.migration_next_at = f64::NEG_INFINITY;
            run_takeover(&mut worker).await;

            assert_eq!(exact_requests(&server, MIGRATION), 1, "{reason}");
            assert_eq!(exact_requests(&server, INGEST), 1, "{reason}");
            assert_eq!(
                stored(&worker).continuity,
                Some(Continuity::NewStream {
                    reason: reason.to_owned(),
                    needs_attention: attention,
                })
            );
            assert!(
                fixture
                    .legacy_config()
                    .join(LEGACY_CREDENTIALS_FILENAME)
                    .exists(),
                "only a handed-over pairing is removed"
            );
        }
    }

    #[tokio::test]
    async fn an_unknown_answer_is_retried_and_never_settled() {
        let fixture = Fixture::new();
        fixture.write_legacy_segment();
        let (server, mut worker) = test_worker(&fixture.temp, vec![(500, json!({}))]).await;
        pair_app(&worker, &server.credential());
        fixture.write_legacy_credential(&server.credential());
        fixture.write_state(&worker);
        run_takeover(&mut worker).await;
        let state = stored(&worker);
        assert_eq!(state.continuity, None);
        assert!(state.last_answer.is_some());
        assert_eq!(exact_requests(&server, INGEST), 0);
    }

    #[tokio::test]
    async fn an_unpaired_app_takes_on_the_old_pairing_with_no_call() {
        let fixture = Fixture::new();
        let receipt = fixture.write_legacy_segment();
        let (server, mut worker) = test_worker(
            &fixture.temp,
            vec![custody_response(custody_empty()), (200, receipt)],
        )
        .await;
        let old = fixture.write_legacy_credential(&server.credential());
        fixture.write_state(&worker);

        run_takeover(&mut worker).await;

        assert_eq!(exact_requests(&server, MIGRATION), 0);
        assert_eq!(stored(&worker).continuity, Some(Continuity::Adopted));
        let config_root = &worker.config.config_dir;
        assert_eq!(load_credential(config_root).unwrap(), Some(old.clone()));
        assert!(
            is_pairing_confirmed(config_root, &compute_pairing_id(&old.client_cert_pem)),
            "an absent old answer stands for confirmed"
        );
        assert!(!pairing_commit_pending(config_root));
        assert!(
            !fixture
                .legacy_config()
                .join(LEGACY_CREDENTIALS_FILENAME)
                .exists()
        );
    }

    #[tokio::test]
    async fn an_unconfirmed_old_answer_stays_held_after_adoption() {
        let fixture = Fixture::new();
        let (server, mut worker) = test_worker(&fixture.temp, Vec::new()).await;
        let old = fixture.write_legacy_credential(&server.credential());
        fs::write(
            fixture.legacy_config().join("pairing-answer.json"),
            r#"{"confirmed":""}"#,
        )
        .unwrap();
        fixture.write_state(&worker);
        run_takeover(&mut worker).await;
        assert!(!is_pairing_confirmed(
            &worker.config.config_dir,
            &compute_pairing_id(&old.client_cert_pem)
        ));
    }

    #[tokio::test]
    async fn a_failed_upload_goes_on_the_next_pass_and_the_old_spool_is_untouched() {
        let fixture = Fixture::new();
        let receipt = fixture.write_legacy_segment();
        let (server, mut worker) = test_worker(
            &fixture.temp,
            vec![
                custody_response(custody_empty()),
                (503, json!({})),
                custody_response(custody_empty()),
                (200, receipt),
            ],
        )
        .await;
        fixture.write_state(&worker);
        fs::create_dir_all(fixture.legacy_config()).unwrap();

        run_takeover(&mut worker).await;
        let names: Vec<String> = fs::read_dir(fixture.segment_dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["tmux_main_screen.jsonl"]);

        run_takeover(&mut worker).await;
        assert!(!fixture.segment_dir().exists());
        assert_eq!(exact_requests(&server, INGEST), 2);
    }

    #[tokio::test]
    async fn an_unreadable_record_gates_uploads_and_drains_nothing() {
        let fixture = Fixture::new();
        fixture.write_legacy_segment();
        let (server, mut worker) = test_worker(&fixture.temp, Vec::new()).await;
        fs::write(
            takeover_state::state_path(&worker.config.state_dir()),
            b"{\"phase\"",
        )
        .unwrap();
        run_takeover(&mut worker).await;
        assert!(server.requests().is_empty());
        assert!(fixture.segment_dir().exists());
        assert!(takeover_state::load(&worker.config.state_dir()).uploads_gated());
    }

    #[tokio::test]
    async fn a_different_journal_settles_as_a_new_stream_with_no_call() {
        let fixture = Fixture::new();
        let (server, mut worker) = test_worker(&fixture.temp, Vec::new()).await;
        pair_app(&worker, &server.credential());
        let mut old = fixture.write_legacy_credential(&server.credential());
        old.ca_chain_pem = Vec::new();
        old.instance_id = "another-journal".to_owned();
        old.ca_fp_prefix = vec![1, 2, 3];
        fs::write(
            fixture.legacy_config().join(LEGACY_CREDENTIALS_FILENAME),
            serde_json::to_vec(&old).unwrap(),
        )
        .unwrap();
        fixture.write_state(&worker);
        run_takeover(&mut worker).await;
        assert_eq!(exact_requests(&server, MIGRATION), 0);
        assert!(matches!(
            stored(&worker).continuity,
            Some(Continuity::NewStream { .. })
        ));
        assert!(
            fixture
                .legacy_config()
                .join(LEGACY_CREDENTIALS_FILENAME)
                .exists()
        );
    }

    #[tokio::test]
    async fn the_apps_own_terminal_segment_waits_behind_the_handover_and_a_screen_upload_does_not()
    {
        let fixture = Fixture::new();
        let captures = fixture.temp.path().join("captures").join(DAY);
        let terminal = captures
            .join(crate::terminal::STREAM_DIR)
            .join("110000_300");
        fs::create_dir_all(&terminal).unwrap();
        fs::write(terminal.join("tmux_main_screen.jsonl"), b"terminal").unwrap();
        fs::write(
            terminal.with_file_name("110000_300.zone.json"),
            r#"{"utc_offset_seconds":0}"#,
        )
        .unwrap();
        let screen = captures.join("desktop").join("120000_300");
        fs::create_dir_all(&screen).unwrap();
        fs::write(screen.join("screen.webm"), b"screen").unwrap();
        let receipt = json!({
            "status": "ok",
            "segment": "120000_300",
            "file_descriptors": [{
                "submitted": "screen.webm",
                "written": "screen.webm",
                "size": 6,
                "sha256": sha256_file(&screen.join("screen.webm")).unwrap(),
                "disposition": "written",
            }],
        });
        let (server, mut worker) = test_worker(
            &fixture.temp,
            vec![
                (503, json!({"reason_code": "migration_state_unavailable"})),
                (200, receipt),
            ],
        )
        .await;
        pair_app(&worker, &server.credential());
        fixture.write_legacy_credential(&server.credential());
        fixture.write_state(&worker);

        worker.sync_pass().await;

        let uploads: Vec<_> = server
            .requests()
            .into_iter()
            .filter(|request| request.uri == INGEST)
            .collect();
        assert_eq!(uploads.len(), 1);
        assert!(String::from_utf8_lossy(&uploads[0].body).contains("screen.webm"));
        assert!(!screen.exists(), "the screen segment went");
        assert!(terminal.exists(), "the terminal segment waits");
    }

    #[tokio::test]
    async fn a_row_missing_one_of_the_files_does_not_remove_the_segment() {
        let fixture = Fixture::new();
        let receipt = fixture.write_legacy_segment();
        let dir = fixture.segment_dir();
        let sha = sha256_file(&dir.join("tmux_main_screen.jsonl")).unwrap();
        for (status, name) in [
            ("missing", "tmux_main_screen.jsonl"),
            ("present", "other.jsonl"),
        ] {
            let fixture_row = json!({
                "protocol_version": 3,
                "total": 1,
                "items": [{
                    "key": SEGMENT,
                    "segment": SEGMENT,
                    "stream": "host.tmux",
                    "files": [{"name": name, "size": 16, "sha256": sha, "status": status}],
                }],
            });
            let (server, mut worker) = test_worker(
                &fixture.temp,
                vec![custody_response(fixture_row), (200, receipt.clone())],
            )
            .await;
            fixture.write_state(&worker);
            fs::create_dir_all(fixture.legacy_config()).unwrap();
            run_takeover(&mut worker).await;
            assert_eq!(exact_requests(&server, INGEST), 1, "{status} {name}");
            fixture.write_legacy_segment();
        }
    }

    #[tokio::test]
    async fn a_row_that_proves_every_file_removes_the_segment_unsent() {
        let fixture = Fixture::new();
        fixture.write_legacy_segment();
        let sha = sha256_file(&fixture.segment_dir().join("tmux_main_screen.jsonl")).unwrap();
        let (server, mut worker) = test_worker(
            &fixture.temp,
            vec![custody_response(json!({
                "protocol_version": 3,
                "total": 1,
                "items": [{
                    "key": SEGMENT,
                    "segment": SEGMENT,
                    "stream": "host.tmux",
                    "files": [{
                        "name": "tmux_main_screen.jsonl",
                        "size": 16,
                        "sha256": sha,
                        "status": "present",
                    }],
                }],
            }))],
        )
        .await;
        fixture.write_state(&worker);
        fs::create_dir_all(fixture.legacy_config()).unwrap();
        run_takeover(&mut worker).await;
        assert_eq!(exact_requests(&server, INGEST), 0);
        assert!(!fixture.segment_dir().exists());
    }

    #[tokio::test]
    async fn nothing_settles_until_the_old_service_is_proven_gone() {
        let fixture = Fixture::new();
        fixture.write_legacy_segment();
        let (server, mut worker) = test_worker(&fixture.temp, Vec::new()).await;
        pair_app(&worker, &server.credential());
        fixture.write_legacy_credential(&server.credential());
        fixture.write_state(&worker);
        let state_dir = worker.config.state_dir();
        takeover_state::update(&state_dir, |state| state.phase = Phase::Stopped).unwrap();
        run_takeover(&mut worker).await;
        assert_eq!(exact_requests(&server, MIGRATION), 0);
        assert_eq!(stored(&worker).continuity, None);
        assert!(
            fixture
                .legacy_config()
                .join(LEGACY_CREDENTIALS_FILENAME)
                .exists()
        );
    }

    #[tokio::test]
    async fn a_migration_is_driven_to_its_end_after_the_old_credential_goes() {
        let fixture = Fixture::new();
        fixture.write_legacy_segment();
        let (server, mut worker) = test_worker(
            &fixture.temp,
            vec![
                (503, json!({"reason_code": "migration_state_unavailable"})),
                (200, json!({"status": "ok"})),
            ],
        )
        .await;
        pair_app(&worker, &server.credential());
        fixture.write_legacy_credential(&server.credential());
        fixture.write_state(&worker);
        worker.takeover_settle().await;
        fs::remove_file(fixture.legacy_config().join(LEGACY_CREDENTIALS_FILENAME)).unwrap();
        worker.migration_next_at = f64::NEG_INFINITY;
        worker.takeover_settle().await;
        let puts: Vec<_> = server
            .requests()
            .into_iter()
            .filter(|request| request.uri == MIGRATION)
            .collect();
        assert_eq!(puts.len(), 2);
        assert_eq!(puts[0].body, puts[1].body);
        assert_eq!(stored(&worker).continuity, Some(Continuity::Continued));
    }

    #[tokio::test]
    async fn a_resumed_adoption_settles_as_adopted_with_no_call() {
        let fixture = Fixture::new();
        let (server, mut worker) = test_worker(&fixture.temp, Vec::new()).await;
        let old = fixture.write_legacy_credential(&server.credential());
        pair_app(&worker, &old);
        fixture.write_state(&worker);
        worker.takeover_settle().await;
        assert_eq!(exact_requests(&server, MIGRATION), 0);
        assert_eq!(stored(&worker).continuity, Some(Continuity::Adopted));
    }

    #[tokio::test]
    async fn a_segment_the_journal_will_not_take_waits_and_the_rest_go() {
        let fixture = Fixture::new();
        let receipt = fixture.write_legacy_segment();
        let later = fixture.segment_dir().with_file_name("111500_300");
        fs::create_dir_all(&later).unwrap();
        fs::write(later.join("tmux_main_screen.jsonl"), b"terminal capture").unwrap();
        let mut later_receipt = receipt.clone();
        later_receipt["segment"] = json!("111500_300");
        let (server, mut worker) = test_worker(
            &fixture.temp,
            vec![
                custody_response(custody_empty()),
                (500, json!({"reason_code": "something_else"})),
                (200, later_receipt),
            ],
        )
        .await;
        fixture.write_state(&worker);
        fs::create_dir_all(fixture.legacy_config()).unwrap();
        run_takeover(&mut worker).await;
        assert_eq!(exact_requests(&server, INGEST), 2);
        assert!(fixture.segment_dir().exists(), "the refused one waits");
        assert!(!later.exists(), "the next one still went");
    }

    #[cfg(feature = "full-tests")]
    fn proven(receipt: &Value) -> Value {
        let file = &receipt["file_descriptors"][0];
        json!({"protocol_version":3, "total":1, "items":[{"key":SEGMENT,
            "files":[{"name":file["submitted"],"size":file["size"],"sha256":file["sha256"],"status":"present"}]}]})
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn changes_while_waiting_survive_every_confirmation_and_ledger_cleanup() {
        use std::os::unix::fs::symlink;
        for route in ["custody", "receipt", "removed"] {
            for change in [
                "hidden",
                "directory",
                "added",
                "bytes",
                "link",
                "parent",
                "day",
                "zone",
                "empty",
                "reused",
                "locked",
                "unlocked",
                "relocked",
                "pairing",
            ] {
                let fixture = Fixture::new();
                let receipt = fixture.write_legacy_segment();
                let dir = fixture.segment_dir();
                let file = dir.join("tmux_main_screen.jsonl");
                let zone = dir.with_file_name(format!("{SEGMENT}.zone.json"));
                let root = fixture.legacy_data();
                let ledger = root.join("sync-ledger");
                fs::create_dir(&ledger).unwrap();
                let (server, mut worker) = test_worker(&fixture.temp, vec![]).await;
                fixture.write_state(&worker);
                fs::create_dir_all(fixture.legacy_config()).unwrap();
                let gate = Arc::new(Notify::new());
                if route != "custody" {
                    server.enqueue_response(200, custody_empty().to_string());
                }
                let saved = proven(&receipt);
                let (status, response) = match route {
                    "custody" => (200, proven(&receipt)),
                    "receipt" => (200, receipt),
                    _ => (500, json!({"reason_code":"segment_removed"})),
                };
                server.enqueue_gated_response(status, response.to_string(), gate.clone());
                let client = worker.client.clone();
                let mut task = Box::pin(run_takeover(&mut worker));
                tokio::select! {
                    () = &mut task => panic!("did not wait for {route}"),
                    () = async {
                        while server.requests().len() < if route == "custody" {1} else {2} {
                            tokio::task::yield_now().await;
                        }
                    } => {}
                }
                let outside = fixture.temp.path().join("original");
                let mut lock = None;
                match change {
                    "hidden" => fs::write(dir.join(".notes"), b"new").unwrap(),
                    "directory" => fs::create_dir(dir.join("more")).unwrap(),
                    "added" => fs::write(dir.join("tmux_extra_screen.jsonl"), b"new").unwrap(),
                    "bytes" => fs::write(&file, b"terminal changed").unwrap(),
                    "link" => {
                        fs::rename(&file, &outside).unwrap();
                        symlink(&outside, &file).unwrap();
                    }
                    "day" => {
                        let day = root.join("captures").join(DAY);
                        fs::rename(&day, &outside).unwrap();
                        fs::create_dir(&day).unwrap();
                        fs::rename(outside.join("host.tmux"), day.join("host.tmux")).unwrap();
                    }
                    "parent" => {
                        fs::rename(dir.parent().unwrap(), &outside).unwrap();
                        symlink(&outside, dir.parent().unwrap()).unwrap();
                    }
                    "zone" => {
                        fs::remove_file(&zone).unwrap();
                        symlink(&file, &zone).unwrap();
                    }
                    "empty" => {
                        fs::remove_file(&file).unwrap();
                        fs::write(&zone, b"new").unwrap();
                    }
                    "reused" => {
                        fs::rename(&dir, &outside).unwrap();
                        fixture.write_legacy_segment();
                    }
                    "locked" => lock = Some(legacy::open(&root).unwrap()),
                    "unlocked" => {
                        fs::remove_file(root.join(solstone_terminal::instance_lock::LOCK_FILENAME))
                            .unwrap()
                    }
                    "relocked" => {
                        let path = root.join(solstone_terminal::instance_lock::LOCK_FILENAME);
                        fs::remove_file(&path).unwrap();
                        fs::write(path, b"replacement").unwrap();
                    }
                    "pairing" => {
                        client.prepare_new_owner();
                        client.install_capability(server.capability());
                    }
                    _ => unreachable!(),
                }
                gate.notify_one();
                task.await;
                assert!(
                    dir.is_dir() && zone.symlink_metadata().is_ok() && ledger.is_dir(),
                    "{route} {change}"
                );
                if route == "custody" {
                    assert_eq!(exact_requests(&server, INGEST), 0, "{change}");
                }
                if change != "empty" {
                    assert!(file.is_file(), "{route} {change}");
                }
                if change == "unlocked" {
                    assert!(
                        !root
                            .join(solstone_terminal::instance_lock::LOCK_FILENAME)
                            .exists()
                    );
                }
                if change == "relocked" {
                    assert_eq!(
                        fs::read(root.join(solstone_terminal::instance_lock::LOCK_FILENAME))
                            .unwrap(),
                        b"replacement"
                    );
                }
                if change == "locked" {
                    drop(lock);
                    let (next, mut resumed) = test_worker(&fixture.temp, vec![(200, saved)]).await;
                    run_takeover(&mut resumed).await;
                    assert_eq!(exact_requests(&next, INGEST), 0);
                    assert!(!dir.exists() && !ledger.exists());
                }
            }
        }
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn retry_uses_original_encoded_session_and_bytes() {
        let fixture = Fixture::new();
        let mut receipt = fixture.write_legacy_segment();
        let name = "tmux_Main~4d61696e_screen.jsonl";
        let dir = fixture.segment_dir();
        let file = dir.join(name);
        fs::rename(dir.join("tmux_main_screen.jsonl"), &file).unwrap();
        receipt["file_descriptors"][0]["submitted"] = json!(name);
        receipt["file_descriptors"][0]["written"] = json!(name);
        let (server, mut worker) = test_worker(&fixture.temp, vec![(200, custody_empty())]).await;
        let mut config = worker.config.clone();
        config.sync_max_retries = 2;
        worker.client = Arc::new(UploadClient::new(
            &config,
            server.capability(),
            worker.clock.clone(),
        ));
        worker.association = worker.client.capture_association();
        fixture.write_state(&worker);
        fs::create_dir_all(fixture.legacy_config()).unwrap();
        let gate = Arc::new(Notify::new());
        server.enqueue_gated_response(503, b"{}".to_vec(), gate.clone());
        server.enqueue_response(200, receipt.to_string());
        let mut task = Box::pin(run_takeover(&mut worker));
        tokio::select! {
            () = &mut task => panic!("missing first upload"),
            () = async { while exact_requests(&server, INGEST) == 0 { tokio::task::yield_now().await; } } => {}
        }
        fs::write(&file, b"terminal changed").unwrap();
        gate.notify_one();
        task.await;
        assert_eq!(exact_requests(&server, INGEST), 2);
        for request in server.requests().into_iter().filter(|r| r.uri == INGEST) {
            let body = String::from_utf8_lossy(&request.body);
            assert!(
                body.contains(name)
                    && body.contains("terminal capture")
                    && !body.contains("terminal changed")
            );
        }
        assert_eq!(fs::read(file).unwrap(), b"terminal changed");
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn only_a_confirmed_segment_leaves_on_a_repeated_clock_key() {
        for (status, reason, removed) in [
            (500, "segment_removed", true),
            (409, "segment_removed", false),
            (500, "other", false),
            (200, "incomplete_receipt", false),
            (400, "multipart_filename_too_long", false),
        ] {
            let fixture = Fixture::new();
            let receipt = fixture.write_legacy_segment();
            let dir = fixture.segment_dir();
            if status == 400 {
                fs::rename(
                    dir.join("tmux_main_screen.jsonl"),
                    dir.join(format!("tmux_{}_screen.jsonl", "a".repeat(200))),
                )
                .unwrap();
            }
            let mut custody = proven(&receipt);
            let mut second = custody["items"][0].clone();
            second["key"] = json!("later");
            second["segment"] = json!(SEGMENT);
            second["stream"] = json!("host.tmux");
            custody["items"].as_array_mut().unwrap().push(second);
            custody["total"] = json!(2);
            let reply = json!({"status":"ok","reason_code":reason, "file_descriptors":[]});
            let (server, mut worker) =
                test_worker(&fixture.temp, vec![(200, custody), (status, reply)]).await;
            fixture.write_state(&worker);
            fs::create_dir_all(fixture.legacy_config()).unwrap();
            run_takeover(&mut worker).await;
            assert_eq!(exact_requests(&server, INGEST), 1);
            assert_eq!(!dir.exists(), removed, "{status} {reason}");
            assert_eq!(
                !dir.with_file_name(format!("{SEGMENT}.zone.json")).exists(),
                removed
            );
        }
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn custody_clears_a_refusal_but_keeps_the_ledger_for_held_or_unreadable_neighbors() {
        use std::os::unix::fs::symlink;
        for problem in [false, true] {
            let fixture = Fixture::new();
            let receipt = fixture.write_legacy_segment();
            let dir = fixture.segment_dir();
            let ledger = fixture.legacy_data().join("sync-ledger");
            fs::create_dir(&ledger).unwrap();
            let sibling = dir.with_file_name("101600_300");
            if problem {
                symlink(&dir, &sibling).unwrap();
            } else {
                fs::create_dir(&sibling).unwrap();
                fs::write(sibling.join(".hold"), b"keep").unwrap();
            }
            let (server, mut worker) =
                test_worker(&fixture.temp, vec![(200, proven(&receipt))]).await;
            fixture.write_state(&worker);
            fs::create_dir_all(fixture.legacy_config()).unwrap();
            worker.legacy_refused.lock().unwrap().insert(dir.clone());
            worker.legacy_retry.insert(dir.clone(), 0.);
            run_takeover(&mut worker).await;
            assert_eq!(exact_requests(&server, INGEST), 0);
            assert!(!dir.exists() && ledger.is_dir() && sibling.symlink_metadata().is_ok());
            assert!(!worker.legacy_retry.contains_key(&dir));
            assert!(!worker.legacy_refused.lock().unwrap().contains(&dir));
        }
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn an_oversized_session_backs_off_and_its_neighbor_goes() {
        let fixture = Fixture::new();
        let receipt = fixture.write_legacy_segment();
        let dir = fixture.segment_dir();
        let large = dir.with_file_name("101400_300");
        fs::create_dir(&large).unwrap();
        fs::File::create(large.join("tmux_large_screen.jsonl"))
            .unwrap()
            .set_len(crate::upload::MAX_MULTIPART_PART_BYTES + 1)
            .unwrap();
        let (server, mut worker) =
            test_worker(&fixture.temp, vec![(200, custody_empty()), (200, receipt)]).await;
        fixture.write_state(&worker);
        fs::create_dir_all(fixture.legacy_config()).unwrap();
        run_takeover(&mut worker).await;
        assert_eq!(exact_requests(&server, INGEST), 1);
        assert!(!dir.exists() && large.exists());
        assert!(worker.legacy_refused.lock().unwrap().contains(&large));
        assert!(worker.legacy_retry[&large] > worker.clock.wall_seconds());
    }

    fn custody_response(fixture: Value) -> (u16, Value) {
        (200, fixture)
    }
}
