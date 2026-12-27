// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Runs a consented move inside the daemon, on its own thread: stopping the old
//! service can take its whole stop timeout, and nothing here may stall the thread
//! that feeds the systemd watchdog.

use solstone_i18n::message;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use serde_json::Value;

use super::legacy_find::LegacyRootSources;
use super::settings::TMUX_PATH_KEY;
use super::takeover::{self, StepError, TakeoverHost};
use super::takeover_continuity;
use super::takeover_state::{self, Phase, Stored, TakeoverState};
use crate::config::{ConfigPaths, set_guided_field};
use crate::session_env::Runner;
use crate::window_control::LiveSettings;

pub const RETRY_INTERVAL: Duration = Duration::from_secs(60);

pub type SourceFinder = Arc<dyn Fn(&dyn Runner) -> LegacyRootSources + Send + Sync>;

pub struct RunnerParts {
    pub state_dir: PathBuf,
    pub paths: ConfigPaths,
    pub live: Arc<dyn LiveSettings>,
    pub runner: Arc<dyn Runner + Send + Sync>,
    pub sources: SourceFinder,
    pub wake_sync: Arc<dyn Fn() + Send + Sync>,
    pub stop_timeout: Duration,
    pub retry_interval: Duration,
}

enum Signal {
    Wake,
    Stop,
}

pub struct TakeoverRunner {
    signals: Sender<Signal>,
}

impl TakeoverRunner {
    pub fn spawn(parts: RunnerParts) -> std::io::Result<Self> {
        let (signals, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("solstone-takeover".into())
            .spawn(move || {
                loop {
                    advance(&parts);
                    match receiver.recv_timeout(parts.retry_interval) {
                        Ok(Signal::Wake) | Err(RecvTimeoutError::Timeout) => {}
                        Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            })?;
        Ok(Self { signals })
    }

    pub fn wake(&self) -> impl Fn() + Send + Sync + use<> {
        let signals = std::sync::Mutex::new(self.signals.clone());
        move || {
            if let Ok(signals) = signals.lock() {
                let _ = signals.send(Signal::Wake);
            }
        }
    }

    /// Asks it to end, without waiting: a stop of the old service in progress can
    /// outlast this app's own stop timeout, and every step resumes at the next start.
    pub fn stop(self) {
        let _ = self.signals.send(Signal::Stop);
    }
}

fn has_unfinished_roots(state: &TakeoverState) -> bool {
    state
        .data_roots
        .iter()
        .any(|root| !state.roots.get(root).is_some_and(|record| record.recovered))
}

fn is_fully_settled(state: &TakeoverState) -> bool {
    state.phase == Phase::Done
        && state.settings_applied
        && state.terminal_settled
        && state.continuity.is_some()
        && !has_unfinished_roots(state)
}

/// Moves the takeover as far as it can go now. Safe to call at any time.
pub fn advance(parts: &RunnerParts) {
    let Stored::Present(state) = takeover_state::load(&parts.state_dir) else {
        return;
    };
    let mut working = *state;
    if is_fully_settled(&working) {
        if !working.data_roots.is_empty() {
            crate::source_intake::carry_tmux_roots(&parts.state_dir, &working.data_roots);
        }
        takeover_continuity::tidy_settled(&working);
        return;
    }
    if working.phase == Phase::Consented {
        let runner: &dyn Runner = &*parts.runner;
        let host = TakeoverHost {
            runner,
            sources: (parts.sources)(runner),
            read_environ: Box::new(takeover::read_process_environ),
            stop_timeout: parts.stop_timeout,
        };
        if !stop(parts, &host, &mut working) {
            return;
        }
    }
    if !recover(parts, &mut working) {
        return;
    }
    if working.phase < Phase::Recovered {
        return;
    }
    if !working.settings_applied && !apply_settings(parts, &working) {
        return;
    }
    if !working.terminal_settled && !settle_terminal(parts) {
        return;
    }
    if working.continuity.is_none() {
        settle_locally(parts);
    } else {
        takeover_continuity::tidy_settled(&working);
    }
    let _ = takeover_state::update(&parts.state_dir, TakeoverState::finish_if_complete);
    parts.live.recheck_terminal();
    (parts.wake_sync)();
}

/// Sync has nothing to run on until a pairing exists, so settling that needs no
/// journal happens here.
fn settle_locally(parts: &RunnerParts) {
    let Stored::Present(state) = takeover_state::load(&parts.state_dir) else {
        return;
    };
    let config_root = crate::config::resolve_config_paths(&parts.paths).config_dir;
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    runtime.block_on(takeover_continuity::settle_locally(
        &parts.state_dir,
        &config_root,
        &state,
    ));
    if let Stored::Present(state) = takeover_state::load(&parts.state_dir) {
        takeover_continuity::tidy_settled(&state);
    }
}

fn note_failure(parts: &RunnerParts, text: String) {
    tracing::warn!(%text, "the move from solstone for tmux is waiting");
    let _ = takeover_state::update(&parts.state_dir, |state| state.last_answer = Some(text));
}

fn stop(parts: &RunnerParts, host: &TakeoverHost<'_>, working: &mut TakeoverState) -> bool {
    match takeover::stop_for_good(host, working) {
        Ok(()) => {
            let phase = working.phase;
            takeover_state::update(&parts.state_dir, |state| {
                state.phase = phase;
                state.last_answer = None;
            })
            .is_ok()
        }
        Err(StepError::Temporary(text) | StepError::Refused(text)) => {
            note_failure(parts, text);
            false
        }
    }
}

fn recover(parts: &RunnerParts, working: &mut TakeoverState) -> bool {
    if !working.data_roots.is_empty() {
        crate::source_intake::carry_tmux_roots(&parts.state_dir, &working.data_roots);
    }
    if !has_unfinished_roots(working) && working.phase >= Phase::Recovered {
        return true;
    }
    match takeover::recover_roots(working) {
        Ok(()) => {
            let (phase, roots) = (working.phase, working.roots.clone());
            takeover_state::update(&parts.state_dir, |state| {
                state.phase = state.phase.max(phase);
                state.last_answer = None;
                for (root, record) in roots {
                    let stored = state.roots.entry(root).or_default();
                    let waiting = stored.waiting;
                    *stored = record;
                    stored.waiting = waiting;
                }
            })
            .is_ok()
        }
        Err(StepError::Temporary(text) | StepError::Refused(text)) => {
            note_failure(parts, text);
            false
        }
    }
}

/// The owner's old capture choices, with the tmux they used if it is still there.
fn carried_settings(state: &TakeoverState) -> Option<Value> {
    let mut settings = state
        .carried_settings
        .as_ref()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(path) = state
        .tmux_path
        .as_deref()
        .filter(|path| super::tmux_path::is_executable_file(std::path::Path::new(path)))
    {
        settings.insert(TMUX_PATH_KEY.to_owned(), Value::String(path.to_owned()));
    }
    (!settings.is_empty()).then_some(Value::Object(settings))
}

fn apply_settings(parts: &RunnerParts, working: &TakeoverState) -> bool {
    if let Some(settings) = carried_settings(working) {
        if let Err(error) = set_guided_field(&parts.paths, "terminal_settings", settings.clone()) {
            note_failure(
                parts,
                message!("linux.terminal.takeoverrunner.couldnotsaveterminalsettings", "error" => error),
            );
            return false;
        }
        parts.live.terminal_settings(settings);
    }
    takeover_state::update(&parts.state_dir, |state| state.settings_applied = true).is_ok()
}

fn settle_terminal(parts: &RunnerParts) -> bool {
    let mut choices = super::control::TERMINAL_CHOICE
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let choice = choices.entry(parts.state_dir.clone()).or_default();
    let Ok(saved_off) = crate::config::terminal_off_pending(&parts.paths) else {
        return false;
    };
    if choice.pending_off || saved_off {
        if super::control::revoke_start(&parts.state_dir).is_err()
            || set_guided_field(&parts.paths, "terminal", Value::Bool(false)).is_err()
        {
            return false;
        }
        choice.pending_off = false;
    }
    let Stored::Present(working) = takeover_state::load(&parts.state_dir) else {
        return false;
    };
    if working.terminal_settled {
        return true;
    }

    let enable = working.service_was_on || working.owner_turned_on;
    if enable && let Err(error) = set_guided_field(&parts.paths, "terminal", Value::Bool(true)) {
        note_failure(
            parts,
            message!("linux.terminal.takeoverrunner.couldnotturnterminalerror", "error" => error),
        );
        return false;
    }
    if !matches!(
        takeover_state::update(&parts.state_dir, |state| state.terminal_settled = true),
        Ok(Some(()))
    ) {
        return false;
    }
    if enable {
        parts.live.terminal(true);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_env::Output;
    use std::collections::HashMap;
    use std::fs;
    use std::io;
    use std::path::Path;
    use std::sync::Mutex;

    struct NoManager;

    impl Runner for NoManager {
        fn which(&self, _: &str) -> Option<String> {
            None
        }
        fn run(
            &self,
            _: &str,
            _: &[&str],
            _: Duration,
            _: &HashMap<String, String>,
        ) -> io::Result<Output> {
            Err(io::Error::other("no systemctl"))
        }
    }

    #[derive(Default)]
    struct Recording(Mutex<Vec<String>>);

    impl LiveSettings for Recording {
        fn terminal(&self, enabled: bool) {
            self.0.lock().unwrap().push(format!("terminal {enabled}"));
        }
        fn terminal_settings(&self, settings: Value) {
            self.0.lock().unwrap().push(format!("settings {settings}"));
        }
        fn recheck_terminal(&self) {
            self.0.lock().unwrap().push("recheck".to_owned());
        }
        fn desktop_capture(&self, _: bool) {}
        fn pause(&self, _: Option<u64>) -> bool {
            true
        }
        fn resume(&self) -> bool {
            true
        }
    }

    fn parts(root: &Path, live: Arc<Recording>) -> RunnerParts {
        let state_dir = root.join("state");
        fs::create_dir_all(&state_dir).unwrap();
        fs::create_dir_all(root.join("config")).unwrap();
        RunnerParts {
            state_dir,
            paths: ConfigPaths {
                base_dir: Some(root.join("data")),
                config_dir: Some(root.join("config")),
            },
            live,
            runner: Arc::new(NoManager),
            sources: Arc::new(|_| LegacyRootSources::default()),
            wake_sync: Arc::new(|| {}),
            stop_timeout: Duration::from_secs(1),
            retry_interval: Duration::from_secs(60),
        }
    }

    fn saved(parts: &RunnerParts) -> crate::config::Config {
        crate::config::load_config(parts.paths.clone()).config
    }

    fn stored(parts: &RunnerParts) -> TakeoverState {
        *match takeover_state::load(&parts.state_dir) {
            Stored::Present(state) => state,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn with_nothing_recorded_it_does_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), live.clone());
        advance(&parts);
        assert!(live.0.lock().unwrap().is_empty());
    }

    #[test]
    fn the_choices_land_before_terminal_turns_on() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), live.clone());
        let state = TakeoverState {
            service_was_on: true,
            carried_settings: Some(serde_json::json!({"segment_interval": 600})),
            ..TakeoverState::default()
        };
        takeover_state::save(&parts.state_dir, &state).unwrap();
        advance(&parts);
        let config = saved(&parts);
        assert!(config.terminal);
        assert_eq!(
            config.terminal_settings.as_ref().unwrap()["segment_interval"],
            600
        );
        let calls = live.0.lock().unwrap().clone();
        let settings = calls
            .iter()
            .position(|c| c.starts_with("settings"))
            .unwrap();
        let on = calls.iter().position(|c| c == "terminal true").unwrap();
        assert!(settings < on, "{calls:?}");
        assert!(calls.iter().any(|call| call == "recheck"));
        let after = stored(&parts);
        assert!(after.settings_applied && after.terminal_settled);
        assert_eq!(
            after.phase,
            Phase::Done,
            "no old pairing leaves nothing to wait for"
        );
    }

    #[test]
    fn an_owner_who_had_stopped_the_old_service_stays_off() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), live.clone());
        takeover_state::save(&parts.state_dir, &TakeoverState::default()).unwrap();
        advance(&parts);
        assert!(!saved(&parts).terminal);
        assert!(stored(&parts).terminal_settled);
        assert!(!live.0.lock().unwrap().iter().any(|c| c == "terminal true"));
    }

    #[test]
    fn an_owner_who_turned_terminal_on_gets_it_on_even_if_the_old_service_was_stopped() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), live.clone());
        let state = TakeoverState {
            owner_turned_on: true,
            ..TakeoverState::default()
        };
        takeover_state::save(&parts.state_dir, &state).unwrap();
        advance(&parts);
        assert!(saved(&parts).terminal);
        assert!(live.0.lock().unwrap().iter().any(|c| c == "terminal true"));
    }

    #[test]
    fn it_finishes_once_continuity_has_settled_and_does_not_run_steps_twice() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), live.clone());
        let state = TakeoverState {
            service_was_on: true,
            continuity: Some(super::super::takeover_state::Continuity::Adopted),
            ..TakeoverState::default()
        };
        takeover_state::save(&parts.state_dir, &state).unwrap();
        advance(&parts);
        assert_eq!(stored(&parts).phase, Phase::Done);
        let first = live
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|c| *c == "terminal true")
            .count();
        advance(&parts);
        let second = live
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|c| *c == "terminal true")
            .count();
        assert_eq!((first, second), (1, 1));
    }

    #[test]
    fn an_unpaired_app_takes_on_the_old_pairing_with_no_link_to_the_journal() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), Arc::clone(&live));
        let legacy = temp.path().join("old-config");
        fs::create_dir_all(&legacy).unwrap();
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let cert = rcgen::CertificateParams::new(Vec::<String>::new())
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let credential = spl_transport::credential::Credential {
            client_cert_pem: cert.pem(),
            client_key_pem: key.serialize_pem(),
            ..crate::journal_mark::sample_credential("old", "unused")
        };
        fs::write(
            legacy.join(takeover_continuity::LEGACY_CREDENTIALS_FILENAME),
            serde_json::to_vec(&credential).unwrap(),
        )
        .unwrap();
        let state = TakeoverState {
            phase: Phase::Recovered,
            config_roots: vec![legacy.clone()],
            ..TakeoverState::default()
        };
        takeover_state::save(&parts.state_dir, &state).unwrap();
        advance(&parts);
        let config_root = crate::config::resolve_config_paths(&parts.paths).config_dir;
        assert_eq!(
            crate::private_link::load_credential(&config_root).unwrap(),
            Some(credential)
        );
        assert_eq!(
            stored(&parts).continuity,
            Some(takeover_state::Continuity::Adopted)
        );
        assert_eq!(stored(&parts).phase, Phase::Done);
        assert!(
            !legacy
                .join(takeover_continuity::LEGACY_CREDENTIALS_FILENAME)
                .exists()
        );
    }

    #[test]
    fn a_problem_root_is_retried_after_done_and_clears() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), Arc::clone(&live));
        let root = temp.path().join("old");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("captures"), "not a directory").unwrap();
        let state = TakeoverState {
            phase: Phase::Done,
            data_roots: vec![root.clone()],
            settings_applied: true,
            terminal_settled: true,
            ..TakeoverState::default()
        };
        takeover_state::save(&parts.state_dir, &state).unwrap();
        advance(&parts);
        assert!(stored(&parts).roots[&root].problem.is_some());
        fs::remove_file(root.join("captures")).unwrap();
        fs::create_dir_all(root.join("captures")).unwrap();
        advance(&parts);
        let record = stored(&parts).roots[&root].clone();
        assert!(record.recovered && record.problem.is_none());
        assert_eq!(stored(&parts).phase, Phase::Done);

        // Once settled, a third pass is completely quiet and leaves the state file untouched.
        use std::os::unix::fs::MetadataExt;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let sources_calls = Arc::new(AtomicUsize::new(0));
        let wake_calls = Arc::new(AtomicUsize::new(0));
        let mut quiet_parts = parts;
        let sc = Arc::clone(&sources_calls);
        quiet_parts.sources = Arc::new(move |_| {
            sc.fetch_add(1, Ordering::Relaxed);
            LegacyRootSources::default()
        });
        let wc = Arc::clone(&wake_calls);
        quiet_parts.wake_sync = Arc::new(move || {
            wc.fetch_add(1, Ordering::Relaxed);
        });
        live.0.lock().unwrap().clear();
        let state_file = takeover_state::state_path(&quiet_parts.state_dir);
        let pinned = fs::File::open(&state_file).unwrap();
        let ino_before = pinned.metadata().unwrap().ino();
        advance(&quiet_parts);
        assert_eq!(sources_calls.load(Ordering::Relaxed), 0);
        assert_eq!(wake_calls.load(Ordering::Relaxed), 0);
        assert!(live.0.lock().unwrap().is_empty());
        assert_eq!(fs::metadata(&state_file).unwrap().ino(), ino_before);
        drop(pinned);
    }

    #[tokio::test]
    async fn settled_done_state_is_quiet_and_keeps_carry_and_tidy() {
        use std::os::unix::fs::MetadataExt;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let sources_calls = Arc::new(AtomicUsize::new(0));
        let wake_calls = Arc::new(AtomicUsize::new(0));
        let mut parts = parts(temp.path(), live.clone());
        let sc = Arc::clone(&sources_calls);
        parts.sources = Arc::new(move |_| {
            sc.fetch_add(1, Ordering::Relaxed);
            LegacyRootSources::default()
        });
        let wc = Arc::clone(&wake_calls);
        parts.wake_sync = Arc::new(move || {
            wc.fetch_add(1, Ordering::Relaxed);
        });

        let data_root = temp.path().join("legacy-data");
        fs::create_dir_all(&data_root).unwrap();
        fs::write(
            data_root.join(crate::source_intake::FILENAME),
            r#"{"version":1,"terminal":{"seconds":42,"last":"2026-12-01T00:00:00Z"}}"#,
        )
        .unwrap();
        let legacy_cfg = temp.path().join("legacy-cfg");
        fs::create_dir_all(&legacy_cfg).unwrap();
        let legacy_cred = legacy_cfg.join(takeover_continuity::LEGACY_CREDENTIALS_FILENAME);
        fs::write(&legacy_cred, b"{}").unwrap();

        let mut roots = std::collections::BTreeMap::new();
        roots.insert(
            data_root.clone(),
            takeover_state::RootRecord {
                recovered: true,
                problem: None,
                waiting: 0,
                ..takeover_state::RootRecord::default()
            },
        );
        let state = TakeoverState {
            phase: Phase::Done,
            data_roots: vec![data_root.clone()],
            config_roots: vec![legacy_cfg.clone()],
            roots,
            settings_applied: true,
            terminal_settled: true,
            continuity: Some(takeover_state::Continuity::Adopted),
            ..TakeoverState::default()
        };
        let state_file = takeover_state::state_path(&parts.state_dir);
        let compact = serde_json::to_vec(&state).unwrap();
        fs::write(&state_file, &compact).unwrap();
        let pinned = fs::File::open(&state_file).unwrap();
        let ino_before = pinned.metadata().unwrap().ino();

        // Running inside #[tokio::test] proves no nested tokio runtime block_on occurs.
        advance(&parts);

        assert_eq!(sources_calls.load(Ordering::Relaxed), 0);
        assert_eq!(wake_calls.load(Ordering::Relaxed), 0);
        assert!(live.0.lock().unwrap().is_empty());
        assert_eq!(fs::metadata(&state_file).unwrap().ino(), ino_before);
        assert_eq!(fs::read(&state_file).unwrap(), compact);
        assert!(
            !legacy_cred.exists(),
            "tidy_settled must remove leftover credential"
        );
        let intake =
            crate::source_intake::read_rows(&parts.state_dir.join(crate::source_intake::FILENAME));
        match intake {
            crate::source_intake::IntakeFile::Rows(rows) => {
                assert_eq!(rows.terminal.total, 42);
            }
            other => panic!("expected carried terminal total, got {other:?}"),
        }
        drop(pinned);
    }

    #[test]
    fn consented_calls_sources_while_stopped_and_recovered_skip_sources() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        // Consented calls sources once and advances to Done, calling wake_sync and recheck.
        {
            let temp = tempfile::tempdir().unwrap();
            let live = Arc::new(Recording::default());
            let sources_calls = Arc::new(AtomicUsize::new(0));
            let wake_calls = Arc::new(AtomicUsize::new(0));
            let mut parts = parts(temp.path(), live.clone());
            let sc = Arc::clone(&sources_calls);
            parts.sources = Arc::new(move |_| {
                sc.fetch_add(1, Ordering::Relaxed);
                LegacyRootSources::default()
            });
            let wc = Arc::clone(&wake_calls);
            parts.wake_sync = Arc::new(move || {
                wc.fetch_add(1, Ordering::Relaxed);
            });
            takeover_state::save(&parts.state_dir, &TakeoverState::default()).unwrap();
            advance(&parts);
            assert_eq!(sources_calls.load(Ordering::Relaxed), 1);
            assert_eq!(wake_calls.load(Ordering::Relaxed), 1);
            assert_eq!(stored(&parts).phase, Phase::Done);
            assert!(live.0.lock().unwrap().iter().any(|e| e == "recheck"));
        }

        // Stopped and Recovered (both continuity None and Some) skip sources and reach Done.
        for (phase, continuity) in [
            (Phase::Stopped, None),
            (Phase::Recovered, None),
            (Phase::Recovered, Some(takeover_state::Continuity::Adopted)),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let live = Arc::new(Recording::default());
            let sources_calls = Arc::new(AtomicUsize::new(0));
            let wake_calls = Arc::new(AtomicUsize::new(0));
            let mut parts = parts(temp.path(), live.clone());
            let sc = Arc::clone(&sources_calls);
            parts.sources = Arc::new(move |_| {
                sc.fetch_add(1, Ordering::Relaxed);
                LegacyRootSources::default()
            });
            let wc = Arc::clone(&wake_calls);
            parts.wake_sync = Arc::new(move || {
                wc.fetch_add(1, Ordering::Relaxed);
            });
            let state = TakeoverState {
                phase,
                settings_applied: true,
                terminal_settled: true,
                continuity,
                ..TakeoverState::default()
            };
            takeover_state::save(&parts.state_dir, &state).unwrap();
            advance(&parts);
            assert_eq!(sources_calls.load(Ordering::Relaxed), 0, "{phase:?}");
            assert_eq!(wake_calls.load(Ordering::Relaxed), 1, "{phase:?}");
            assert_eq!(stored(&parts).phase, Phase::Done, "{phase:?}");
            assert!(live.0.lock().unwrap().iter().any(|e| e == "recheck"));
        }
    }

    #[tokio::test]
    async fn concurrent_sync_settlement_finishes_without_tokio_runtime() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), live.clone());
        let state = TakeoverState {
            phase: Phase::Recovered,
            settings_applied: true,
            terminal_settled: true,
            continuity: Some(takeover_state::Continuity::Continued),
            ..TakeoverState::default()
        };
        takeover_state::save(&parts.state_dir, &state).unwrap();
        // Inside #[tokio::test]: proves continuity.is_some() does not build a nested runtime.
        advance(&parts);
        assert_eq!(stored(&parts).phase, Phase::Done);
    }

    #[test]
    fn waiting_recovered_state_does_not_rewrite_state_file() {
        use std::os::unix::fs::MetadataExt;

        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), Arc::clone(&live));
        let config_root = crate::config::resolve_config_paths(&parts.paths).config_dir;
        let legacy = temp.path().join("old-cfg");
        fs::create_dir_all(&legacy).unwrap();

        // Create a valid legacy credential and put app in CommitPending so plan() returns Wait.
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let cert = rcgen::CertificateParams::new(Vec::<String>::new())
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let credential = spl_transport::credential::Credential {
            client_cert_pem: cert.pem(),
            client_key_pem: key.serialize_pem(),
            ..crate::journal_mark::sample_credential("old", "unused")
        };
        fs::write(
            legacy.join(takeover_continuity::LEGACY_CREDENTIALS_FILENAME),
            serde_json::to_vec(&credential).unwrap(),
        )
        .unwrap();
        // Mark app pairing as commit-pending so settle_locally returns LocalSettle::Wait.
        fs::write(
            config_root.join(crate::journal_mark::PAIRING_COMMIT_FILENAME),
            b"{}",
        )
        .unwrap();
        assert!(crate::journal_mark::pairing_commit_pending(&config_root));

        let state = TakeoverState {
            phase: Phase::Recovered,
            config_roots: vec![legacy.clone()],
            legacy_device_id: takeover_continuity::device_id(&credential),
            legacy_journal: Some(takeover_continuity::journal_identity(&credential)),
            settings_applied: true,
            terminal_settled: true,
            continuity: None,
            ..TakeoverState::default()
        };
        let state_file = takeover_state::state_path(&parts.state_dir);
        let compact = serde_json::to_vec(&state).unwrap();
        fs::write(&state_file, &compact).unwrap();
        let pinned = fs::File::open(&state_file).unwrap();
        let ino_before = pinned.metadata().unwrap().ino();

        advance(&parts);
        assert_eq!(fs::metadata(&state_file).unwrap().ino(), ino_before);
        assert_eq!(fs::read(&state_file).unwrap(), compact);
        drop(pinned);
    }

    #[test]
    fn off_during_legacy_stop_survives_restart() {
        use crate::control_request::{Applier, Command};
        use crate::terminal::control::DaemonApplier;
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let mut parts = parts(temp.path(), live.clone());
        takeover_state::save(
            &parts.state_dir,
            &TakeoverState {
                service_was_on: true,
                owner_turned_on: true,
                ..TakeoverState::default()
            },
        )
        .unwrap();
        let applier = DaemonApplier {
            paths: parts.paths.clone(),
            live: live.clone(),
            legacy: Arc::new(Default::default),
            state_dir: parts.state_dir.clone(),
            prepare: Arc::new(|| unreachable!()),
            wake_takeover: Arc::new(|| {}),
        };
        // The runner has loaded its state, but has yet to stop the old service.
        parts.sources = Arc::new(move |_| {
            assert_eq!(applier.apply(&Command::TerminalOff).code, 0);
            LegacyRootSources::default()
        });
        advance(&parts);
        assert!(stored(&parts).terminal_settled);
        assert_eq!(live.0.lock().unwrap().first().unwrap(), "terminal false");
        assert!(!saved(&parts).terminal);
        advance(&parts);
        assert!(!live.0.lock().unwrap().iter().any(|c| c == "terminal true"));
    }

    #[test]
    fn off_after_settlement_wins_and_a_broken_record_cannot_authorize_a_start() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), live.clone());
        takeover_state::save(
            &parts.state_dir,
            &TakeoverState {
                service_was_on: true,
                ..Default::default()
            },
        )
        .unwrap();
        advance(&parts);
        assert!(saved(&parts).terminal);
        let off = || {
            super::super::control::write_terminal(
                &parts.paths,
                &parts.state_dir,
                false,
                Some(live.as_ref()),
            )
        };
        off().unwrap();
        advance(&parts);
        assert!(!saved(&parts).terminal);
        fs::write(takeover_state::state_path(&parts.state_dir), b"{").unwrap();
        assert!(off().is_err());
        assert!(!settle_terminal(&parts));
        assert_eq!(live.0.lock().unwrap().last().unwrap(), "terminal false");
    }

    #[test]
    fn readable_old_start_cannot_win_after_a_failed_off_write() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let parts = parts(temp.path(), live.clone());
        takeover_state::save(
            &parts.state_dir,
            &TakeoverState {
                service_was_on: true,
                owner_turned_on: true,
                ..Default::default()
            },
        )
        .unwrap();
        let result = super::super::control::write_terminal_using(
            &parts.paths,
            &parts.state_dir,
            false,
            Some(live.as_ref()),
            |_| Err(io::Error::other("write failed")),
        );
        assert!(result.is_err());
        assert!(stored(&parts).service_was_on);
        assert!(crate::config::terminal_off_pending(&parts.paths).unwrap());
        assert!(!saved(&parts).terminal);
        // A new daemon has no memory of the failed offline command.
        super::super::control::TERMINAL_CHOICE
            .lock()
            .unwrap()
            .remove(&parts.state_dir);
        advance(&parts);
        assert!(!crate::config::terminal_off_pending(&parts.paths).unwrap());
        assert!(stored(&parts).terminal_settled);
        assert!(!stored(&parts).service_was_on && !stored(&parts).owner_turned_on);
        assert!(!live.0.lock().unwrap().iter().any(|c| c == "terminal true"));
        assert!(!saved(&parts).terminal);
    }
}
