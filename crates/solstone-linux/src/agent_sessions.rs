// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{
    observer::StateSnapshot,
    private_file::FileStamp,
    upload::{CapturedAssociation, UploadClient, UploadResult},
};
use solstone_agent_sessions::{CAPABILITY, Delivery, FINALS_CAPABILITY, dispatch};
use std::{
    fs,
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::sync::{Notify, watch};

/// How often to ask a journal that has not yet listed final replies.
const FINALS_RETRY: Duration = Duration::from_secs(600);
/// Normal active polling cadence.
const ACTIVE_INTERVAL: Duration = Duration::from_secs(5);
/// Bounded retry backoff when an error or transient failure prevents parking.
const ERROR_BACKOFF_INITIAL: Duration = Duration::from_secs(5);
const ERROR_BACKOFF_MAX: Duration = Duration::from_secs(30);
/// Lightweight `lstat` fallback cadence while parked, covering out-of-process CLI edits
/// when no D-Bus session bus is reachable.
const PARK_FALLBACK_INTERVAL: Duration = Duration::from_secs(15);

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
type StateStamps = [Option<FileStamp>; 2];

/// Coordinates wakeups between `Observer1` control methods and the background
/// `agent_sessions::run` loop.
#[derive(Clone)]
pub(crate) struct WakeSignal {
    notify: Arc<Notify>,
    generation: Arc<AtomicU64>,
    last_known_idle: Arc<AtomicBool>,
}

impl Default for WakeSignal {
    fn default() -> Self {
        Self {
            notify: Arc::new(Notify::new()),
            generation: Arc::new(AtomicU64::new(0)),
            last_known_idle: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl WakeSignal {
    pub(crate) fn wake(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        self.notify.notify_one();
    }

    pub(crate) fn wake_if_idle(&self) {
        if self.last_known_idle.load(Ordering::Acquire) {
            self.wake();
        }
    }

    fn set_last_known_idle(&self, idle: bool) {
        self.last_known_idle.store(idle, Ordering::Release);
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    async fn wait_for_generation(&self, seen: u64) {
        loop {
            let notified = self.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.generation() != seen {
                return;
            }
            notified.await;
            if self.generation() != seen {
                return;
            }
        }
    }
}

/// Marks `WakeSignal::last_known_idle` only while `run_with` is actively parked.
struct IdleParkGuard<'a>(&'a WakeSignal);

impl<'a> IdleParkGuard<'a> {
    fn enter(wake: &'a WakeSignal) -> Self {
        wake.set_last_known_idle(true);
        Self(wake)
    }
}

impl Drop for IdleParkGuard<'_> {
    fn drop(&mut self) {
        self.0.set_last_known_idle(false);
    }
}

fn agent_needs_work(entry: &serde_json::Value) -> bool {
    entry["enabled"] == true
        || entry["busy"] == true
        || entry["error"] == true
        || entry["pending"].as_u64().unwrap_or_default() > 0
}

fn status_needs_work(status: &serde_json::Value) -> bool {
    ["claude_code", "codex"]
        .iter()
        .any(|agent| agent_needs_work(&status[agent]))
}

fn state_json_stamps(dir: &Path) -> StateStamps {
    let root = dir.join("agent-sessions");
    [
        fs::symlink_metadata(root.join("claude_code").join("state.json"))
            .ok()
            .map(|meta| FileStamp::from_metadata(&meta)),
        fs::symlink_metadata(root.join("codex").join("state.json"))
            .ok()
            .map(|meta| FileStamp::from_metadata(&meta)),
    ]
}

trait Dispatcher: Send + Sync + 'static {
    fn call<'a>(
        &'a self,
        dir: &'a Path,
        op: &'a str,
        source: &'a str,
        token: &'a str,
    ) -> BoxFuture<'a, Option<serde_json::Value>>;

    fn scan_with_stamps<'a>(
        &'a self,
        dir: &'a Path,
        pairing: &'a str,
        mode: &'static str,
    ) -> BoxFuture<'a, Option<(serde_json::Value, StateStamps, StateStamps)>> {
        Box::pin(async move {
            let before = state_json_stamps(dir);
            let value = self.call(dir, "scan", mode, pairing).await?;
            let after = state_json_stamps(dir);
            Some((value, before, after))
        })
    }

    fn status_with_stamps<'a>(
        &'a self,
        dir: &'a Path,
    ) -> BoxFuture<'a, Option<(serde_json::Value, StateStamps, StateStamps)>> {
        Box::pin(async move {
            let before = state_json_stamps(dir);
            let value = self.call(dir, "status", "", "").await?;
            let after = state_json_stamps(dir);
            Some((value, before, after))
        })
    }
}

struct RealDispatcher;

impl Dispatcher for RealDispatcher {
    fn call<'a>(
        &'a self,
        dir: &'a Path,
        op: &'a str,
        source: &'a str,
        token: &'a str,
    ) -> BoxFuture<'a, Option<serde_json::Value>> {
        let (dir, op, source, token) = (
            dir.to_owned(),
            op.to_owned(),
            source.to_owned(),
            token.to_owned(),
        );
        Box::pin(async move {
            tokio::task::spawn_blocking(move || dispatch(&dir, &op, &source, &token))
                .await
                .ok()?
                .ok()
        })
    }

    fn scan_with_stamps<'a>(
        &'a self,
        dir: &'a Path,
        pairing: &'a str,
        mode: &'static str,
    ) -> BoxFuture<'a, Option<(serde_json::Value, StateStamps, StateStamps)>> {
        let dir = dir.to_owned();
        let pairing = pairing.to_owned();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let before = state_json_stamps(&dir);
                let value = dispatch(&dir, "scan", mode, &pairing).ok()?;
                let after = state_json_stamps(&dir);
                Some((value, before, after))
            })
            .await
            .ok()?
        })
    }

    fn status_with_stamps<'a>(
        &'a self,
        dir: &'a Path,
    ) -> BoxFuture<'a, Option<(serde_json::Value, StateStamps, StateStamps)>> {
        let dir = dir.to_owned();
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let before = state_json_stamps(&dir);
                let value = dispatch(&dir, "status", "", "").ok()?;
                let after = state_json_stamps(&dir);
                Some((value, before, after))
            })
            .await
            .ok()?
        })
    }
}

trait SessionBackend: Send + Sync + 'static {
    type Association: Send + Sync;

    fn subscribe_capability(&self) -> watch::Receiver<u64>;
    fn has_capability(&self) -> bool;
    fn is_revoked(&self) -> bool;
    fn capture_association(&self) -> Option<Self::Association>;
    fn pairing_id<'a>(&self, assoc: &'a Self::Association) -> &'a str;
    fn association_is_current(&self, assoc: &Self::Association) -> bool;
    fn system_capabilities<'a>(
        &'a self,
        assoc: &'a Self::Association,
    ) -> BoxFuture<'a, Option<Result<Vec<String>, ()>>>;
    fn upload_source_segment<'a>(
        &'a self,
        day: &'a str,
        segment: &'a str,
        path: &'a Path,
        source: &'a str,
    ) -> BoxFuture<'a, UploadResult>;
}

struct ClientAssociation {
    assoc: CapturedAssociation,
    pairing: String,
}

struct UploadClientBackend(Arc<UploadClient>);

impl SessionBackend for UploadClientBackend {
    type Association = ClientAssociation;

    fn subscribe_capability(&self) -> watch::Receiver<u64> {
        self.0.subscribe_capability()
    }

    fn has_capability(&self) -> bool {
        self.0.has_capability()
    }

    fn is_revoked(&self) -> bool {
        self.0.is_revoked()
    }

    fn capture_association(&self) -> Option<Self::Association> {
        let assoc = self.0.capture_association();
        let pairing = assoc.capability.as_ref()?.writer().pairing_id().to_owned();
        Some(ClientAssociation { assoc, pairing })
    }

    fn pairing_id<'a>(&self, assoc: &'a Self::Association) -> &'a str {
        &assoc.pairing
    }

    fn association_is_current(&self, assoc: &Self::Association) -> bool {
        self.0.association_is_current(&assoc.assoc)
    }

    fn system_capabilities<'a>(
        &'a self,
        assoc: &'a Self::Association,
    ) -> BoxFuture<'a, Option<Result<Vec<String>, ()>>> {
        Box::pin(async move {
            let cap = assoc.assoc.capability.clone()?;
            Some(cap.system_capabilities().await.map_err(|_| ()))
        })
    }

    fn upload_source_segment<'a>(
        &'a self,
        day: &'a str,
        segment: &'a str,
        path: &'a Path,
        source: &'a str,
    ) -> BoxFuture<'a, UploadResult> {
        let path = path.to_path_buf();
        Box::pin(async move {
            self.0
                .upload_source_segment(
                    day,
                    segment,
                    std::slice::from_ref(&path),
                    None,
                    Some(source),
                )
                .await
        })
    }
}

pub(crate) async fn control(dir: PathBuf, agent: &str, action: &str, wake: &WakeSignal) -> String {
    control_with(&RealDispatcher, dir, agent, action, wake).await
}

async fn control_with<D: Dispatcher>(
    dispatcher: &D,
    dir: PathBuf,
    agent: &str,
    action: &str,
    wake: &WakeSignal,
) -> String {
    if matches!(action, "status" | "on" | "once" | "off")
        && let Some(value) = dispatcher.call(&dir, action, agent, "").await
    {
        match action {
            "on" | "once" | "off" => wake.wake(),
            "status" if status_needs_work(&value) => wake.wake_if_idle(),
            _ => {}
        }
        return value.to_string();
    }
    String::new()
}

#[derive(Debug, PartialEq, Eq)]
enum CycleOutcome {
    Parked { stamps: StateStamps },
    Active,
    BackedOff,
}

#[allow(clippy::too_many_arguments)]
async fn cycle_with<B: SessionBackend, D: Dispatcher>(
    dir: &Path,
    backend: &B,
    dispatcher: &D,
    paused: &watch::Receiver<StateSnapshot>,
    wake: &WakeSignal,
    gen_before: u64,
    asked_finals: &mut Option<tokio::time::Instant>,
    synced_pairing: &mut Option<String>,
) -> CycleOutcome {
    let Some(assoc) = backend.capture_association() else {
        return CycleOutcome::BackedOff;
    };
    let pairing = backend.pairing_id(&assoc).to_owned();
    let pairing_changed = synced_pairing.as_deref() != Some(pairing.as_str());
    if pairing_changed {
        *asked_finals = None;
    }

    let mut fetched = None;
    if asked_finals.is_none_or(|at| at.elapsed() >= FINALS_RETRY) {
        let Some(before) = dispatcher.call(dir, "status", "", "").await else {
            return CycleOutcome::BackedOff;
        };
        if solstone_agent_sessions::needs_scan_answer(&before, pairing_changed) {
            if !backend.association_is_current(&assoc) {
                return CycleOutcome::BackedOff;
            }
            let Some(listed) = backend.system_capabilities(&assoc).await else {
                return CycleOutcome::BackedOff;
            };
            if listed.is_ok() {
                *asked_finals = Some(tokio::time::Instant::now());
            }
            fetched = Some(listed);
        }
    }

    if paused.borrow().paused || backend.is_revoked() || !backend.association_is_current(&assoc) {
        return CycleOutcome::BackedOff;
    }

    let mode = solstone_agent_sessions::scan_mode(fetched.as_ref().and_then(|r| r.as_deref().ok()));
    let Some((status, stamps_before_scan, stamps_after_scan)) =
        dispatcher.scan_with_stamps(dir, &pairing, mode).await
    else {
        return CycleOutcome::BackedOff;
    };
    if !backend.association_is_current(&assoc) {
        return CycleOutcome::BackedOff;
    }
    *synced_pairing = Some(pairing.clone());
    if status["once"] == true {
        // A request arriving between status and scan also needs a fresh answer.
        *asked_finals = None;
    } else if status["finals"] == true {
        *asked_finals = Some(tokio::time::Instant::now());
    }

    let any_on = ["claude_code", "codex"]
        .iter()
        .any(|a| status[a]["enabled"] == true || status[a]["busy"] == true);
    let any_error = ["claude_code", "codex"]
        .iter()
        .any(|a| status[a]["error"] == true);
    let pending = ["claude_code", "codex"]
        .iter()
        .any(|a| status[a]["pending"].as_u64().unwrap_or_default() > 0);

    if !pending {
        if any_on {
            return CycleOutcome::Active;
        }
        if any_error {
            return CycleOutcome::BackedOff;
        }
        if wake.generation() != gen_before {
            return CycleOutcome::Active;
        }
        // If `state.json` changed during `scan` (either initial pairing write or an
        // out-of-process CLI edit racing right after `scan` released its flock), confirm
        // idle with one read-only `status` bracketed by `lstat` stamps so a concurrent
        // CLI edit can never be absorbed into `Parked.stamps`.
        let park_stamps = if stamps_before_scan == stamps_after_scan {
            stamps_after_scan
        } else {
            let Some((verified, s1, s2)) = dispatcher.status_with_stamps(dir).await else {
                return CycleOutcome::BackedOff;
            };
            if status_needs_work(&verified) || s1 != s2 {
                return CycleOutcome::Active;
            }
            s2
        };
        if wake.generation() != gen_before || state_json_stamps(dir) != park_stamps {
            return CycleOutcome::Active;
        }
        return CycleOutcome::Parked {
            stamps: park_stamps,
        };
    }

    if !backend.association_is_current(&assoc) {
        return CycleOutcome::BackedOff;
    }
    let fetched = match fetched {
        Some(listed) => listed,
        None => match backend.system_capabilities(&assoc).await {
            Some(listed) => listed,
            None => return CycleOutcome::BackedOff,
        },
    };
    if !backend.association_is_current(&assoc) {
        return CycleOutcome::BackedOff;
    }
    if let Ok(listed) = &fetched {
        let takes = listed.iter().any(|c| c == FINALS_CAPABILITY);
        if takes != (status["finals"] == true)
            && dispatcher
                .call(dir, "finals", "", if takes { &pairing } else { "" })
                .await
                .is_none()
        {
            return CycleOutcome::BackedOff;
        }
    }
    let listed = fetched.unwrap_or_default();
    if !listed.iter().any(|c| c == CAPABILITY) {
        for source in ["claude_code", "codex"] {
            if status[source]["pending"].as_u64().unwrap_or_default() > 0
                && dispatcher.call(dir, "trouble", source, "").await.is_none()
            {
                return CycleOutcome::BackedOff;
            }
        }
        return CycleOutcome::BackedOff;
    }

    let mut had_trouble = false;
    loop {
        let Some(next_raw) = dispatcher.call(dir, "next", "", "").await else {
            return CycleOutcome::BackedOff;
        };
        let Ok(next_delivery) = serde_json::from_value::<Option<Delivery>>(next_raw) else {
            return CycleOutcome::BackedOff;
        };
        let Some(d) = next_delivery else {
            // Never park directly on a drain pass: let one clean post-drain scan
            // verify zero pending and no newly arrived work before parking.
            return if had_trouble {
                CycleOutcome::BackedOff
            } else {
                CycleOutcome::Active
            };
        };
        let Some(ready) = dispatcher.call(dir, "ready", &d.source, "").await else {
            return CycleOutcome::BackedOff;
        };
        if ready != true {
            continue;
        }
        if paused.borrow().paused || backend.is_revoked() || !backend.association_is_current(&assoc)
        {
            return CycleOutcome::BackedOff;
        }
        let reply = backend
            .upload_source_segment(&d.day, &d.segment, &d.path, &d.source)
            .await;
        if reply.stale_capability || !backend.association_is_current(&assoc) {
            return CycleOutcome::BackedOff;
        }
        if !reply.success {
            if dispatcher
                .call(dir, "trouble", &d.source, "")
                .await
                .is_none()
            {
                return CycleOutcome::BackedOff;
            }
            had_trouble = true;
            continue;
        }
        if dispatcher
            .call(dir, "ack", &d.source, &d.token)
            .await
            .is_none()
        {
            return CycleOutcome::BackedOff;
        }
    }
}

async fn wait_paused_becomes(paused: &mut watch::Receiver<StateSnapshot>, target: bool) -> bool {
    loop {
        if paused.borrow_and_update().paused == target {
            return true;
        }
        if paused.changed().await.is_err() {
            return false;
        }
    }
}

async fn run_with<B: SessionBackend, D: Dispatcher>(
    dir: PathBuf,
    backend: Arc<B>,
    dispatcher: Arc<D>,
    mut paused: watch::Receiver<StateSnapshot>,
    wake: WakeSignal,
) {
    let mut asked_finals: Option<tokio::time::Instant> = None;
    let mut synced_pairing: Option<String> = None;
    let mut last_seen_gen = wake.generation();
    let mut backoff = ERROR_BACKOFF_INITIAL;
    let mut capability_rx = backend.subscribe_capability();

    loop {
        // Consume capability watch BEFORE capture_association() so mid-cycle
        // prepare_new_owner() -> install_capability() transitions are never missed.
        let _ = capability_rx.borrow_and_update();

        let is_paused = paused.borrow_and_update().paused;
        let has_cap = backend.has_capability();
        let is_revoked = backend.is_revoked();
        if !has_cap || is_revoked {
            synced_pairing = None;
            asked_finals = None;
            if capability_rx.changed().await.is_err() {
                return;
            }
            continue;
        }
        if is_paused {
            tokio::select! {
                ok = wait_paused_becomes(&mut paused, false) => {
                    if !ok {
                        return;
                    }
                }
                res = capability_rx.changed() => {
                    if res.is_err() {
                        return;
                    }
                }
            }
            continue;
        }

        let current_gen = wake.generation();
        if current_gen != last_seen_gen {
            asked_finals = None;
            last_seen_gen = current_gen;
        }

        match cycle_with(
            &dir,
            backend.as_ref(),
            dispatcher.as_ref(),
            &paused,
            &wake,
            last_seen_gen,
            &mut asked_finals,
            &mut synced_pairing,
        )
        .await
        {
            CycleOutcome::Parked { stamps } => {
                // Arm `last_known_idle` BEFORE re-checking stamps/generation so any
                // concurrent CLI status poke either wakes us via `wake_if_idle` or has
                // already updated `state.json` before our stamp re-check below.
                let _park_guard = IdleParkGuard::enter(&wake);
                backoff = ERROR_BACKOFF_INITIAL;
                loop {
                    if wake.generation() != last_seen_gen {
                        asked_finals = None;
                        break;
                    }
                    if paused.borrow_and_update().paused
                        || !backend.has_capability()
                        || backend.is_revoked()
                        || capability_rx.has_changed().unwrap_or(false)
                    {
                        break;
                    }
                    if state_json_stamps(&dir) != stamps {
                        asked_finals = None;
                        break;
                    }
                    tokio::select! {
                        _ = wake.wait_for_generation(last_seen_gen) => {
                            asked_finals = None;
                            break;
                        }
                        ok = wait_paused_becomes(&mut paused, true) => {
                            if !ok {
                                return;
                            }
                            break;
                        }
                        res = capability_rx.changed() => {
                            if res.is_err() {
                                return;
                            }
                            break;
                        }
                        _ = tokio::time::sleep(PARK_FALLBACK_INTERVAL) => {}
                    }
                }
            }
            CycleOutcome::Active => {
                backoff = ERROR_BACKOFF_INITIAL;
                if wake.generation() != last_seen_gen {
                    asked_finals = None;
                    last_seen_gen = wake.generation();
                    continue;
                }
                tokio::select! {
                    _ = tokio::time::sleep(ACTIVE_INTERVAL) => {}
                    _ = wake.wait_for_generation(last_seen_gen) => {}
                    ok = wait_paused_becomes(&mut paused, true) => {
                        if !ok {
                            return;
                        }
                    }
                    res = capability_rx.changed() => {
                        if res.is_err() {
                            return;
                        }
                    }
                }
            }
            CycleOutcome::BackedOff => {
                let delay = backoff;
                backoff = (backoff * 2).min(ERROR_BACKOFF_MAX);
                if wake.generation() != last_seen_gen {
                    asked_finals = None;
                    last_seen_gen = wake.generation();
                    backoff = ERROR_BACKOFF_INITIAL;
                    continue;
                }
                tokio::select! {
                    _ = tokio::time::sleep(delay) => {}
                    _ = wake.wait_for_generation(last_seen_gen) => {
                        backoff = ERROR_BACKOFF_INITIAL;
                    }
                    ok = wait_paused_becomes(&mut paused, true) => {
                        if !ok {
                            return;
                        }
                    }
                    res = capability_rx.changed() => {
                        if res.is_err() {
                            return;
                        }
                    }
                }
            }
        }
    }
}

pub(crate) async fn run(
    dir: PathBuf,
    client: Arc<UploadClient>,
    paused: watch::Receiver<StateSnapshot>,
    wake: WakeSignal,
) {
    run_with(
        dir,
        Arc::new(UploadClientBackend(client)),
        Arc::new(RealDispatcher),
        paused,
        wake,
    )
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observer::{Mode, StateSnapshot};
    use serde_json::json;
    use std::sync::Mutex;

    fn upload_result(success: bool) -> UploadResult {
        UploadResult {
            success,
            error_type: None,
            status_code: None,
            stored_key: None,
            file_descriptors: None,
            metadata_ack: None,
            reason_code: None,
            refused_paths: Vec::new(),
            is_local_failure: false,
            captured_identity_key: None,
            captured_pairing_id: None,
            association_epoch: None,
            stale_capability: false,
        }
    }

    fn snapshot(paused: bool) -> StateSnapshot {
        StateSnapshot {
            mode: Mode::Idle,
            paused,
            segment_open: false,
            captures_today: 0,
            total_size_mb: 0,
            pause_until: None,
            segment_start_mono: None,
            process_start_mono: 0.0,
            session: Default::default(),
            activity_through_pause: false,
            away: false,
            screen_starting: false,
            screen_start_failure: None,
            screen_retry_seq: 0,
            audio_available: false,
        }
    }

    struct FakeBackendState {
        pairing: Option<String>,
        revoked: bool,
        generation: u64,
        capabilities: Result<Vec<String>, ()>,
        capability_calls: usize,
        upload_results: Vec<UploadResult>,
        uploaded_segments: Vec<(String, String)>,
    }

    struct FakeBackend {
        state: Mutex<FakeBackendState>,
        cap_tx: watch::Sender<u64>,
    }

    impl FakeBackend {
        fn new(pairing: Option<&str>, caps: Vec<&str>) -> Arc<Self> {
            let (cap_tx, _) = watch::channel(0u64);
            Arc::new(Self {
                state: Mutex::new(FakeBackendState {
                    pairing: pairing.map(str::to_owned),
                    revoked: false,
                    generation: 1,
                    capabilities: Ok(caps.into_iter().map(str::to_owned).collect()),
                    capability_calls: 0,
                    upload_results: Vec::new(),
                    uploaded_segments: Vec::new(),
                }),
                cap_tx,
            })
        }

        fn set_pairing(&self, pairing: Option<&str>) {
            let mut state = self.state.lock().unwrap();
            state.pairing = pairing.map(str::to_owned);
            state.generation += 1;
            let next_gen = state.generation;
            drop(state);
            let _ = self.cap_tx.send(next_gen);
        }

        fn set_capabilities(&self, caps: Result<Vec<&str>, ()>) {
            let mut state = self.state.lock().unwrap();
            state.capabilities = caps.map(|v| v.into_iter().map(str::to_owned).collect());
        }

        fn capability_calls(&self) -> usize {
            self.state.lock().unwrap().capability_calls
        }

        fn push_upload_result(&self, result: UploadResult) {
            self.state.lock().unwrap().upload_results.push(result);
        }

        fn uploaded_count(&self) -> usize {
            self.state.lock().unwrap().uploaded_segments.len()
        }
    }

    impl SessionBackend for FakeBackend {
        type Association = (String, u64);

        fn subscribe_capability(&self) -> watch::Receiver<u64> {
            self.cap_tx.subscribe()
        }

        fn has_capability(&self) -> bool {
            self.state.lock().unwrap().pairing.is_some()
        }

        fn is_revoked(&self) -> bool {
            self.state.lock().unwrap().revoked
        }

        fn capture_association(&self) -> Option<Self::Association> {
            let state = self.state.lock().unwrap();
            state
                .pairing
                .as_ref()
                .map(|p| (p.clone(), state.generation))
        }

        fn pairing_id<'a>(&self, assoc: &'a Self::Association) -> &'a str {
            &assoc.0
        }

        fn association_is_current(&self, assoc: &Self::Association) -> bool {
            let state = self.state.lock().unwrap();
            state.pairing.as_deref() == Some(assoc.0.as_str()) && state.generation == assoc.1
        }

        fn system_capabilities<'a>(
            &'a self,
            _assoc: &'a Self::Association,
        ) -> BoxFuture<'a, Option<Result<Vec<String>, ()>>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.capability_calls += 1;
                Some(state.capabilities.clone())
            })
        }

        fn upload_source_segment<'a>(
            &'a self,
            day: &'a str,
            segment: &'a str,
            _path: &'a Path,
            _source: &'a str,
        ) -> BoxFuture<'a, UploadResult> {
            let day = day.to_owned();
            let segment = segment.to_owned();
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.uploaded_segments.push((day, segment));
                if !state.upload_results.is_empty() {
                    state.upload_results.remove(0)
                } else {
                    upload_result(true)
                }
            })
        }
    }

    #[derive(Clone, Copy)]
    enum ConcurrentWriteMode {
        /// Out-of-process CLI writes `enabled = true` to `state.json` after `scan`
        /// returns an idle payload and before `after = state_json_stamps(dir)`.
        WriteBeforeVerify,
        /// Out-of-process CLI writes `state.json` after `scan` (keeping `status`
        /// idle for the verify read) AND writes again between `s1` and `s2` during
        /// `status_with_stamps`.
        WriteDuringVerify,
    }

    #[derive(Default)]
    struct ScriptedAgentState {
        enabled: bool,
        busy: bool,
        once: bool,
        error: bool,
        pending: u64,
        finals: bool,
        pairing: Option<String>,
        disk_rev: u64,
        deliveries: Vec<Delivery>,
        scan_count: usize,
        clear_error_after_scans: Option<usize>,
        clear_busy_after_scans: Option<usize>,
        hold_scan: Option<(Arc<Notify>, Arc<Notify>)>,
        concurrent_write: Option<ConcurrentWriteMode>,
        write_during_verify: bool,
        calls: Vec<(String, String, String)>,
    }

    impl ScriptedAgentState {
        fn status_json(&self) -> serde_json::Value {
            json!({
                "terminal_available": false,
                "finals": self.finals,
                "once": self.once || self.busy,
                "claude_code": {
                    "detected": true,
                    "enabled": self.enabled,
                    "busy": self.busy,
                    "error": self.error,
                    "pending": self.pending,
                },
                "codex": {
                    "detected": false,
                    "enabled": false,
                    "busy": false,
                    "error": false,
                    "pending": 0,
                }
            })
        }

        fn write_disk_state(&mut self, dir: &Path) {
            self.disk_rev += 1;
            let agent_dir = dir.join("agent-sessions").join("claude_code");
            fs::create_dir_all(&agent_dir).unwrap();
            let payload = format!(
                "{{\"enabled\":{},\"busy\":{},\"pairing\":{:?},\"rev\":{}}}",
                self.enabled, self.busy, self.pairing, self.disk_rev
            );
            let mut tmp = tempfile::NamedTempFile::new_in(&agent_dir).unwrap();
            std::io::Write::write_all(&mut tmp, payload.as_bytes()).unwrap();
            tmp.persist(agent_dir.join("state.json")).unwrap();
        }
    }

    struct ScriptedDispatcher {
        state: Mutex<ScriptedAgentState>,
    }

    impl ScriptedDispatcher {
        fn new(state: ScriptedAgentState) -> Arc<Self> {
            Arc::new(Self {
                state: Mutex::new(state),
            })
        }

        fn calls(&self) -> Vec<(String, String, String)> {
            self.state.lock().unwrap().calls.clone()
        }

        fn count_op(&self, op: &str) -> usize {
            self.state
                .lock()
                .unwrap()
                .calls
                .iter()
                .filter(|(o, _, _)| o == op)
                .count()
        }

        fn simulate_cli_enable(&self, dir: &Path) {
            let mut st = self.state.lock().unwrap();
            st.enabled = true;
            st.error = false;
            st.write_disk_state(dir);
        }
    }

    impl Dispatcher for ScriptedDispatcher {
        fn call<'a>(
            &'a self,
            dir: &'a Path,
            op: &'a str,
            source: &'a str,
            token: &'a str,
        ) -> BoxFuture<'a, Option<serde_json::Value>> {
            let dir = dir.to_owned();
            let op = op.to_owned();
            let source = source.to_owned();
            let token = token.to_owned();
            Box::pin(async move {
                let (pre_barrier_scan, barrier) = {
                    let mut st = self.state.lock().unwrap();
                    st.calls.push((op.clone(), source.clone(), token.clone()));
                    if op == "scan" {
                        if !source.is_empty() {
                            st.finals = source == FINALS_CAPABILITY;
                        }
                        st.scan_count += 1;
                        if !token.is_empty() && st.pairing.as_deref() != Some(token.as_str()) {
                            st.pairing = Some(token.clone());
                            st.write_disk_state(&dir);
                        }
                        if let Some(target) = st.clear_error_after_scans
                            && st.scan_count >= target
                        {
                            st.error = false;
                            st.busy = false;
                        }
                        if st.clear_busy_after_scans == Some(st.scan_count) {
                            st.busy = false;
                        }
                        if st.busy && !st.deliveries.is_empty() {
                            st.pending = st.deliveries.len() as u64;
                            st.busy = false;
                        }
                        let snap = st.status_json();
                        let barrier = st.hold_scan.take();
                        (Some(snap), barrier)
                    } else {
                        (None, None)
                    }
                };
                if let Some((entered, release)) = barrier {
                    entered.notify_one();
                    release.notified().await;
                }
                if let Some(snap) = pre_barrier_scan {
                    return Some(snap);
                }
                let mut st = self.state.lock().unwrap();
                match op.as_str() {
                    "status" => Some(st.status_json()),
                    "finals" => {
                        st.finals = !token.is_empty();
                        Some(st.status_json())
                    }
                    "on" => {
                        st.enabled = true;
                        st.error = false;
                        st.write_disk_state(&dir);
                        Some(st.status_json())
                    }
                    "once" => {
                        st.busy = true;
                        st.error = false;
                        st.write_disk_state(&dir);
                        Some(st.status_json())
                    }
                    "off" => {
                        st.enabled = false;
                        st.busy = false;
                        st.error = false;
                        st.pending = 0;
                        st.deliveries.clear();
                        st.write_disk_state(&dir);
                        Some(st.status_json())
                    }
                    "next" => {
                        let next = st.deliveries.first().cloned();
                        Some(serde_json::to_value(next).unwrap())
                    }
                    "ready" => Some(json!(true)),
                    "ack" => {
                        if !st.deliveries.is_empty() {
                            st.deliveries.remove(0);
                            st.pending = st.deliveries.len() as u64;
                        }
                        Some(serde_json::Value::Null)
                    }
                    "trouble" => {
                        st.error = true;
                        st.deliveries.clear();
                        Some(serde_json::Value::Null)
                    }
                    _ => None,
                }
            })
        }

        fn scan_with_stamps<'a>(
            &'a self,
            dir: &'a Path,
            pairing: &'a str,
            mode: &'static str,
        ) -> BoxFuture<'a, Option<(serde_json::Value, StateStamps, StateStamps)>> {
            let dir = dir.to_owned();
            let pairing = pairing.to_owned();
            Box::pin(async move {
                let before = state_json_stamps(&dir);
                let value = self.call(&dir, "scan", mode, &pairing).await?;
                let mode = self.state.lock().unwrap().concurrent_write.take();
                if let Some(mode) = mode {
                    let mut st = self.state.lock().unwrap();
                    match mode {
                        ConcurrentWriteMode::WriteBeforeVerify => {
                            st.enabled = true;
                            st.write_disk_state(&dir);
                        }
                        ConcurrentWriteMode::WriteDuringVerify => {
                            st.write_disk_state(&dir);
                            st.write_during_verify = true;
                        }
                    }
                }
                let after = state_json_stamps(&dir);
                Some((value, before, after))
            })
        }

        fn status_with_stamps<'a>(
            &'a self,
            dir: &'a Path,
        ) -> BoxFuture<'a, Option<(serde_json::Value, StateStamps, StateStamps)>> {
            let dir = dir.to_owned();
            Box::pin(async move {
                let before = state_json_stamps(&dir);
                let value = self.call(&dir, "status", "", "").await?;
                {
                    let mut st = self.state.lock().unwrap();
                    if st.write_during_verify {
                        st.write_during_verify = false;
                        st.write_disk_state(&dir);
                    }
                }
                let after = state_json_stamps(&dir);
                Some((value, before, after))
            })
        }
    }

    async fn settle_tasks() {
        for _ in 0..8 {
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn errored_once_retries_even_with_a_previous_finals_marker() {
        let temp = tempfile::tempdir().unwrap();
        let backend = FakeBackend::new(Some("new"), vec![]);
        let dispatcher = ScriptedDispatcher::new(ScriptedAgentState {
            once: true,
            error: true,
            finals: true,
            ..Default::default()
        });
        let (_tx, paused) = watch::channel(snapshot(false));
        let wake = WakeSignal::default();
        let mut asked = None;
        let mut synced = Some("old".to_owned());
        for (caps, expected) in [
            (Err(()), ""),
            (Ok(vec![CAPABILITY]), CAPABILITY),
            (Ok(vec![CAPABILITY, FINALS_CAPABILITY]), FINALS_CAPABILITY),
        ] {
            backend.set_capabilities(caps);
            let outcome = cycle_with(
                temp.path(),
                backend.as_ref(),
                dispatcher.as_ref(),
                &paused,
                &wake,
                wake.generation(),
                &mut asked,
                &mut synced,
            )
            .await;
            assert!(!matches!(outcome, CycleOutcome::Parked { .. }));
            let calls = dispatcher.calls();
            let scan = calls.iter().rev().find(|(op, _, _)| op == "scan").unwrap();
            assert_eq!(scan.1, expected);
            assert_eq!(scan.2, "new");
        }
        assert_eq!(backend.capability_calls(), 3);
    }
    #[tokio::test(start_paused = true)]
    async fn idle_paired_syncs_once_then_parks_and_unpaired_or_paused_do_zero_dispatches() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("state");
        let backend = FakeBackend::new(None, vec![CAPABILITY, FINALS_CAPABILITY]);
        let dispatcher = ScriptedDispatcher::new(ScriptedAgentState::default());
        let (paused_tx, paused_rx) = watch::channel(snapshot(true));
        let wake = WakeSignal::default();

        let task = tokio::spawn(run_with(
            dir.clone(),
            Arc::clone(&backend),
            Arc::clone(&dispatcher),
            paused_rx,
            wake.clone(),
        ));

        // Unpaired + paused -> zero dispatches across multiple virtual intervals.
        tokio::time::advance(Duration::from_secs(30)).await;
        settle_tasks().await;
        assert!(dispatcher.calls().is_empty());

        // Pair while still paused -> still zero dispatches.
        backend.set_pairing(Some("pair-1"));
        tokio::time::advance(Duration::from_secs(30)).await;
        settle_tasks().await;
        assert!(dispatcher.calls().is_empty());

        // Unpause -> executes exactly 1 pairing sync ("scan" with "pair-1"), confirms idle
        // with read-only status verification after writing state.json, then parks.
        paused_tx.send(snapshot(false)).unwrap();
        settle_tasks().await;
        assert_eq!(dispatcher.count_op("scan"), 1);
        assert!(
            dispatcher
                .calls()
                .iter()
                .any(|(op, _, tok)| op == "scan" && tok == "pair-1")
        );
        let calls_after_sync = dispatcher.calls().len();

        // Advance across multiple 5 s and 15 s ticks AND publish unrelated StateSnapshot updates:
        // zero further dispatches occur.
        for _ in 0..4 {
            let mut active_snap = snapshot(false);
            active_snap.mode = Mode::Screencast;
            paused_tx.send(active_snap).unwrap();
            tokio::time::advance(Duration::from_secs(15)).await;
            settle_tasks().await;
        }
        assert_eq!(dispatcher.calls().len(), calls_after_sync);

        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn idle_status_poll_preserves_park_while_cli_edit_wakes_via_status_poke_and_lstat_fallback()
     {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("state");
        let backend = FakeBackend::new(Some("pair-1"), vec![CAPABILITY, FINALS_CAPABILITY]);
        let dispatcher = ScriptedDispatcher::new(ScriptedAgentState::default());
        let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
        let wake = WakeSignal::default();

        let task = tokio::spawn(run_with(
            dir.clone(),
            Arc::clone(&backend),
            Arc::clone(&dispatcher),
            paused_rx,
            wake.clone(),
        ));
        settle_tasks().await;
        assert_eq!(dispatcher.count_op("scan"), 1);
        let calls_parked = dispatcher.calls().len();

        // Calling control(..., "", "status") while both sources are OFF does NOT break parking.
        let status_json = control_with(dispatcher.as_ref(), dir.clone(), "", "status", &wake).await;
        assert!(!status_json.is_empty());
        let calls_after_status_poll = dispatcher.calls().len();
        tokio::time::advance(Duration::from_secs(30)).await;
        settle_tasks().await;
        assert_eq!(dispatcher.calls().len(), calls_after_status_poll);
        assert_eq!(dispatcher.count_op("scan"), 1);
        assert_eq!(calls_after_status_poll, calls_parked + 1);

        // Path A: CLI edits state.json on disk + D-Bus status poke wakes immediately
        // (without advancing 15 s), settles FINALS_CAPABILITY, and scans.
        dispatcher.simulate_cli_enable(&dir);
        let _ = control_with(dispatcher.as_ref(), dir.clone(), "", "status", &wake).await;
        settle_tasks().await;
        assert_eq!(dispatcher.count_op("scan"), 2);
        assert!(dispatcher.state.lock().unwrap().finals);
        task.abort();

        // Path B: fresh parked daemon; CLI edits state.json WITHOUT any D-Bus poke;
        // 15 s lstat fallback detects the changed FileStamp, wakes, settles FINALS, and scans.
        let temp_b = tempfile::tempdir().unwrap();
        let dir_b = temp_b.path().join("state");
        let backend_b = FakeBackend::new(Some("pair-1"), vec![CAPABILITY, FINALS_CAPABILITY]);
        let dispatcher_b = ScriptedDispatcher::new(ScriptedAgentState::default());
        let (_paused_tx_b, paused_rx_b) = watch::channel(snapshot(false));
        let wake_b = WakeSignal::default();
        let task_b = tokio::spawn(run_with(
            dir_b.clone(),
            Arc::clone(&backend_b),
            Arc::clone(&dispatcher_b),
            paused_rx_b,
            wake_b,
        ));
        settle_tasks().await;
        assert_eq!(dispatcher_b.count_op("scan"), 1);

        dispatcher_b.simulate_cli_enable(&dir_b);
        tokio::time::advance(PARK_FALLBACK_INTERVAL).await;
        settle_tasks().await;
        assert_eq!(dispatcher_b.count_op("scan"), 2);
        assert!(dispatcher_b.state.lock().unwrap().finals);

        task_b.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn toctou_cli_write_during_scan_refuses_park_and_runs_active_cycle() {
        // Sub-case A: CLI writes enabled=true after scan returns idle and before
        // stamps_after_scan; status_with_stamps observes enabled=true and refuses park.
        let temp_a = tempfile::tempdir().unwrap();
        let dir_a = temp_a.path().join("state");
        let backend_a = FakeBackend::new(Some("pair-1"), vec![CAPABILITY, FINALS_CAPABILITY]);
        let dispatcher_a = ScriptedDispatcher::new(ScriptedAgentState {
            pairing: Some("pair-1".into()),
            concurrent_write: Some(ConcurrentWriteMode::WriteBeforeVerify),
            ..Default::default()
        });
        dispatcher_a.state.lock().unwrap().write_disk_state(&dir_a);
        let (_paused_tx_a, paused_rx_a) = watch::channel(snapshot(false));
        let wake_a = WakeSignal::default();
        let mut asked_a = None;
        let mut synced_a = Some("pair-1".to_owned());

        let outcome_a = cycle_with(
            &dir_a,
            backend_a.as_ref(),
            dispatcher_a.as_ref(),
            &paused_rx_a,
            &wake_a,
            wake_a.generation(),
            &mut asked_a,
            &mut synced_a,
        )
        .await;
        assert_eq!(outcome_a, CycleOutcome::Active);

        // Sub-case B: CLI writes after scan and writes again between s1 and s2 during
        // status_with_stamps while status still reads idle; s1 != s2 refuses park.
        let temp_b = tempfile::tempdir().unwrap();
        let dir_b = temp_b.path().join("state");
        let backend_b = FakeBackend::new(Some("pair-1"), vec![CAPABILITY, FINALS_CAPABILITY]);
        let dispatcher_b = ScriptedDispatcher::new(ScriptedAgentState {
            pairing: Some("pair-1".into()),
            concurrent_write: Some(ConcurrentWriteMode::WriteDuringVerify),
            ..Default::default()
        });
        dispatcher_b.state.lock().unwrap().write_disk_state(&dir_b);
        let (_paused_tx_b, paused_rx_b) = watch::channel(snapshot(false));
        let wake_b = WakeSignal::default();
        let mut asked_b = None;
        let mut synced_b = Some("pair-1".to_owned());

        let outcome_b = cycle_with(
            &dir_b,
            backend_b.as_ref(),
            dispatcher_b.as_ref(),
            &paused_rx_b,
            &wake_b,
            wake_b.generation(),
            &mut asked_b,
            &mut synced_b,
        )
        .await;
        assert_eq!(outcome_b, CycleOutcome::Active);
    }

    #[tokio::test(start_paused = true)]
    async fn multi_slice_once_with_error_does_not_park_and_retries_until_clear() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().to_path_buf();
        let backend = FakeBackend::new(Some("pair-1"), vec![CAPABILITY, FINALS_CAPABILITY]);
        let dispatcher = ScriptedDispatcher::new(ScriptedAgentState {
            enabled: false,
            busy: false,
            error: true,
            pending: 0,
            clear_error_after_scans: Some(3),
            ..Default::default()
        });
        let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
        let wake = WakeSignal::default();

        let task = tokio::spawn(run_with(
            dir.clone(),
            Arc::clone(&backend),
            Arc::clone(&dispatcher),
            paused_rx,
            wake.clone(),
        ));
        settle_tasks().await;
        assert_eq!(dispatcher.state.lock().unwrap().scan_count, 1);

        // 2 s status polls during BackedOff MUST NOT wake or defeat the 5 s -> 10 s backoff.
        tokio::time::advance(Duration::from_secs(2)).await;
        let _ = control_with(dispatcher.as_ref(), dir.clone(), "", "status", &wake).await;
        settle_tasks().await;
        assert_eq!(dispatcher.state.lock().unwrap().scan_count, 1);

        tokio::time::advance(Duration::from_secs(2)).await;
        let _ = control_with(dispatcher.as_ref(), dir.clone(), "", "status", &wake).await;
        settle_tasks().await;
        assert_eq!(dispatcher.state.lock().unwrap().scan_count, 1);

        // Scan #2 arrives at t = 5 s; next backoff is 10 s.
        tokio::time::advance(Duration::from_secs(1)).await;
        settle_tasks().await;
        assert_eq!(dispatcher.state.lock().unwrap().scan_count, 2);

        for _ in 0..4 {
            tokio::time::advance(Duration::from_secs(2)).await;
            let _ = control_with(dispatcher.as_ref(), dir.clone(), "", "status", &wake).await;
            settle_tasks().await;
            assert_eq!(dispatcher.state.lock().unwrap().scan_count, 2);
        }

        // Scan #3 arrives at t = 15 s (10 s later), clears error -> then parks.
        tokio::time::advance(Duration::from_secs(2)).await;
        settle_tasks().await;
        assert_eq!(dispatcher.state.lock().unwrap().scan_count, 3);

        // Once error == false && !busy && pending == 0, parked with zero further scans.
        tokio::time::advance(Duration::from_secs(60)).await;
        settle_tasks().await;
        assert_eq!(dispatcher.state.lock().unwrap().scan_count, 3);

        task.abort();

        // Verify 2 s status polls while BOTH Active and BackedOff preserve cadence and
        // latched asked_finals (< 600 s) — falsifiable because any_on == true re-queries
        // system_capabilities if asked_finals were cleared.
        let temp_f = tempfile::tempdir().unwrap();
        let dir_f = temp_f.path().to_path_buf();
        let backend_f = FakeBackend::new(Some("pair-1"), vec![CAPABILITY]);
        let dispatcher_f = ScriptedDispatcher::new(ScriptedAgentState {
            enabled: true,
            ..Default::default()
        });
        let (_paused_tx_f, paused_rx_f) = watch::channel(snapshot(false));
        let wake_f = WakeSignal::default();
        let task_f = tokio::spawn(run_with(
            dir_f.clone(),
            Arc::clone(&backend_f),
            Arc::clone(&dispatcher_f),
            paused_rx_f,
            wake_f.clone(),
        ));
        settle_tasks().await;
        assert_eq!(backend_f.capability_calls(), 1);
        assert_eq!(dispatcher_f.state.lock().unwrap().scan_count, 1);

        // While Active (enabled = true, asked_finals < 600 s): 2 s status polls must NOT
        // trigger early scans before ACTIVE_INTERVAL or re-query system_capabilities.
        for _ in 0..2 {
            tokio::time::advance(Duration::from_secs(2)).await;
            let _ = control_with(dispatcher_f.as_ref(), dir_f.clone(), "", "status", &wake_f).await;
            settle_tasks().await;
            assert_eq!(dispatcher_f.state.lock().unwrap().scan_count, 1);
            assert_eq!(backend_f.capability_calls(), 1);
        }

        // Transition into BackedOff (enabled = false, error = true) on the 5 s Active tick.
        {
            let mut st = dispatcher_f.state.lock().unwrap();
            st.enabled = false;
            st.error = true;
        }
        tokio::time::advance(Duration::from_secs(1)).await;
        settle_tasks().await;
        assert_eq!(dispatcher_f.state.lock().unwrap().scan_count, 2);

        // While BackedOff: 2 s status polls must NOT wake early or clear asked_finals.
        for _ in 0..2 {
            tokio::time::advance(Duration::from_secs(2)).await;
            let _ = control_with(dispatcher_f.as_ref(), dir_f.clone(), "", "status", &wake_f).await;
            settle_tasks().await;
            assert_eq!(dispatcher_f.state.lock().unwrap().scan_count, 2);
        }
        // Re-enable before the 5 s BackedOff retry fires: if the polls above had wiped
        // asked_finals, this any_on == true retry would increment capability_calls() to 2.
        {
            let mut st = dispatcher_f.state.lock().unwrap();
            st.enabled = true;
            st.error = false;
        }
        tokio::time::advance(Duration::from_secs(1)).await;
        settle_tasks().await;
        assert_eq!(dispatcher_f.state.lock().unwrap().scan_count, 3);
        assert_eq!(
            backend_f.capability_calls(),
            1,
            "2 s status polls during Active and BackedOff must preserve latched asked_finals"
        );
        task_f.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn control_once_settles_finals_before_scan_drains_before_parking_and_mid_cycle_on_prevents_park()
     {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().to_path_buf();
        // Start against a v1 journal ([CAPABILITY] only) with an active one-time pass that
        // finishes on scan #1, latching asked_finals (< 600 s) with finals == false and
        // entering Parked cleanly.
        let backend = FakeBackend::new(Some("pair-1"), vec![CAPABILITY]);
        let dispatcher = ScriptedDispatcher::new(ScriptedAgentState {
            busy: true,
            clear_busy_after_scans: Some(1),
            ..Default::default()
        });
        let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
        let wake = WakeSignal::default();

        let task = tokio::spawn(run_with(
            dir.clone(),
            Arc::clone(&backend),
            Arc::clone(&dispatcher),
            paused_rx,
            wake.clone(),
        ));
        settle_tasks().await;
        assert_eq!(backend.capability_calls(), 1);
        assert!(!dispatcher.state.lock().unwrap().finals);
        assert_eq!(dispatcher.state.lock().unwrap().scan_count, 1);
        // Confirm parked with asked_finals latched (< 600 s).
        tokio::time::advance(Duration::from_secs(30)).await;
        settle_tasks().await;
        assert_eq!(dispatcher.state.lock().unwrap().scan_count, 1);

        // Upgrade journal to v2 well within FINALS_RETRY (600 s), queue a delivery, and
        // invoke control("once"): must reset asked_finals, re-query system_capabilities,
        // pass finals support to the first scan, and drain pending.
        backend.set_capabilities(Ok(vec![CAPABILITY, FINALS_CAPABILITY]));
        dispatcher.state.lock().unwrap().deliveries.push(Delivery {
            source: "claude_code".into(),
            day: "20261222".into(),
            segment: "seg-1".into(),
            token: "t".repeat(84),
            path: temp.path().join("seg-1.json"),
        });
        let _ = control_with(
            dispatcher.as_ref(),
            dir.clone(),
            "claude_code",
            "once",
            &wake,
        )
        .await;
        settle_tasks().await;
        assert_eq!(
            backend.capability_calls(),
            2,
            "once wake must clear pre-latched asked_finals (< 600 s)"
        );
        assert_eq!(backend.uploaded_count(), 1);
        let calls = dispatcher.calls();
        let once_idx = calls.iter().position(|(op, _, _)| op == "once").unwrap();
        let (_, mode, _) = calls[once_idx..]
            .iter()
            .find(|(op, _, _)| op == "scan")
            .unwrap();
        assert_eq!(mode, FINALS_CAPABILITY);
        // Drain pass does NOT park directly: 5 s later one clean post-drain verification pass runs,
        // then parks with zero further scans.
        let scans_after_drain = dispatcher.state.lock().unwrap().scan_count;
        tokio::time::advance(ACTIVE_INTERVAL).await;
        settle_tasks().await;
        assert_eq!(
            dispatcher.state.lock().unwrap().scan_count,
            scans_after_drain + 1
        );
        tokio::time::advance(Duration::from_secs(60)).await;
        settle_tasks().await;
        assert_eq!(
            dispatcher.state.lock().unwrap().scan_count,
            scans_after_drain + 1
        );

        // Mid-cycle generation race (isolated direct cycle_with falsification): scan
        // snapshots an idle response BEFORE hold_scan blocks; wake_r.wake() bumps
        // generation without mutating state.json on disk, making wake.generation() != gen_before
        // the sole guard preventing CycleOutcome::Parked.
        {
            let temp_r = tempfile::tempdir().unwrap();
            let dir_r = temp_r.path().to_path_buf();
            let backend_r = FakeBackend::new(Some("pair-1"), vec![CAPABILITY, FINALS_CAPABILITY]);
            let entered = Arc::new(Notify::new());
            let release = Arc::new(Notify::new());
            let dispatcher_r = ScriptedDispatcher::new(ScriptedAgentState {
                pairing: Some("pair-1".into()),
                hold_scan: Some((Arc::clone(&entered), Arc::clone(&release))),
                ..Default::default()
            });
            dispatcher_r.state.lock().unwrap().write_disk_state(&dir_r);
            let (_paused_tx_r, paused_rx_r) = watch::channel(snapshot(false));
            let wake_r = WakeSignal::default();
            let gen_before = wake_r.generation();

            let cycle_task = {
                let dir_r = dir_r.clone();
                let backend_r = Arc::clone(&backend_r);
                let dispatcher_r = Arc::clone(&dispatcher_r);
                let wake_r = wake_r.clone();
                tokio::spawn(async move {
                    let mut asked = None;
                    let mut synced = Some("pair-1".to_owned());
                    cycle_with(
                        &dir_r,
                        backend_r.as_ref(),
                        dispatcher_r.as_ref(),
                        &paused_rx_r,
                        &wake_r,
                        gen_before,
                        &mut asked,
                        &mut synced,
                    )
                    .await
                })
            };
            entered.notified().await;
            // Bump generation without modifying disk state while scan holds its idle payload.
            wake_r.wake();
            release.notify_one();
            let outcome = cycle_task.await.unwrap();
            assert_eq!(
                outcome,
                CycleOutcome::Active,
                "mid-cycle generation bump must prevent cycle_with from returning Parked"
            );
        }

        // Same mid-cycle race in the live run_with loop: immediately runs follow-up scan.
        let entered = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        dispatcher.state.lock().unwrap().hold_scan =
            Some((Arc::clone(&entered), Arc::clone(&release)));
        let _ = control_with(
            dispatcher.as_ref(),
            dir.clone(),
            "claude_code",
            "off",
            &wake,
        )
        .await;
        entered.notified().await;
        let _ = control_with(dispatcher.as_ref(), dir.clone(), "claude_code", "on", &wake).await;
        release.notify_one();
        settle_tasks().await;
        let scans_after_race = dispatcher.state.lock().unwrap().scan_count;
        assert!(scans_after_race >= scans_after_drain + 3);

        // Calling "off" while pending > 0 holds and parks cleanly.
        dispatcher.state.lock().unwrap().pending = 2;
        let _ = control_with(dispatcher.as_ref(), dir, "claude_code", "off", &wake).await;
        settle_tasks().await;
        let scans_after_off = dispatcher.state.lock().unwrap().scan_count;
        tokio::time::advance(Duration::from_secs(60)).await;
        settle_tasks().await;
        assert_eq!(dispatcher.state.lock().unwrap().scan_count, scans_after_off);

        task.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn finals_retry_and_upload_failure_backoff_without_parking() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().to_path_buf();
        let backend = FakeBackend::new(Some("pair-1"), vec![CAPABILITY]);
        let dispatcher = ScriptedDispatcher::new(ScriptedAgentState {
            enabled: true,
            ..Default::default()
        });
        let (_paused_tx, paused_rx) = watch::channel(snapshot(false));
        let wake = WakeSignal::default();

        let task = tokio::spawn(run_with(
            dir.clone(),
            Arc::clone(&backend),
            Arc::clone(&dispatcher),
            paused_rx,
            wake.clone(),
        ));
        settle_tasks().await;
        assert_eq!(backend.capability_calls(), 1);

        // Negative twin (< FINALS_RETRY = 600 s): does NOT re-query system_capabilities.
        tokio::time::advance(Duration::from_secs(595)).await;
        settle_tasks().await;
        assert_eq!(backend.capability_calls(), 1);

        // Positive twin (>= FINALS_RETRY = 600 s): re-queries system_capabilities.
        tokio::time::advance(Duration::from_secs(5)).await;
        settle_tasks().await;
        assert_eq!(backend.capability_calls(), 2);

        // Upload failure (!reply.success) calls trouble and backs off without parking.
        backend.set_capabilities(Ok(vec![CAPABILITY, FINALS_CAPABILITY]));
        backend.push_upload_result(upload_result(false));
        {
            let mut st = dispatcher.state.lock().unwrap();
            st.enabled = false;
            st.pending = 1;
            st.deliveries.push(Delivery {
                source: "claude_code".into(),
                day: "20261222".into(),
                segment: "seg-err".into(),
                token: "e".repeat(84),
                path: temp.path().join("seg-err.json"),
            });
        }
        let scans_before = dispatcher.state.lock().unwrap().scan_count;
        tokio::time::advance(ACTIVE_INTERVAL).await;
        settle_tasks().await;
        assert!(dispatcher.calls().iter().any(|(op, _, _)| op == "trouble"));
        // BackedOff retries after 5 s rather than parking.
        tokio::time::advance(ERROR_BACKOFF_INITIAL).await;
        settle_tasks().await;
        assert!(dispatcher.state.lock().unwrap().scan_count >= scans_before + 2);

        task.abort();
    }

    #[cfg(feature = "full-tests")]
    struct RecordingRealDispatcher {
        calls: Mutex<Vec<(String, String, String)>>,
    }

    #[cfg(feature = "full-tests")]
    impl RecordingRealDispatcher {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                calls: Mutex::new(Vec::new()),
            })
        }

        fn calls(&self) -> Vec<(String, String, String)> {
            self.calls.lock().unwrap().clone()
        }

        fn count_op(&self, op: &str) -> usize {
            self.calls
                .lock()
                .unwrap()
                .iter()
                .filter(|(o, _, _)| o == op)
                .count()
        }
    }

    #[cfg(feature = "full-tests")]
    impl Dispatcher for RecordingRealDispatcher {
        fn call<'a>(
            &'a self,
            dir: &'a Path,
            op: &'a str,
            source: &'a str,
            token: &'a str,
        ) -> BoxFuture<'a, Option<serde_json::Value>> {
            let op_owned = op.to_owned();
            let source_owned = source.to_owned();
            let token_owned = token.to_owned();
            Box::pin(async move {
                let res = RealDispatcher.call(dir, op, source, token).await;
                self.calls
                    .lock()
                    .unwrap()
                    .push((op_owned, source_owned, token_owned));
                res
            })
        }

        fn scan_with_stamps<'a>(
            &'a self,
            dir: &'a Path,
            pairing: &'a str,
            mode: &'static str,
        ) -> BoxFuture<'a, Option<(serde_json::Value, StateStamps, StateStamps)>> {
            let pairing_owned = pairing.to_owned();
            Box::pin(async move {
                let res = RealDispatcher.scan_with_stamps(dir, pairing, mode).await;
                self.calls.lock().unwrap().push((
                    "scan".to_owned(),
                    mode.to_owned(),
                    pairing_owned,
                ));
                res
            })
        }

        fn status_with_stamps<'a>(
            &'a self,
            dir: &'a Path,
        ) -> BoxFuture<'a, Option<(serde_json::Value, StateStamps, StateStamps)>> {
            Box::pin(async move {
                let res = RealDispatcher.status_with_stamps(dir).await;
                self.calls.lock().unwrap().push((
                    "status".to_owned(),
                    String::new(),
                    String::new(),
                ));
                res
            })
        }
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn real_dispatch_and_upload_client_contract_park_cli_wake_and_v2_repair() {
        use crate::{
            config::Config, private_link::start_private_link_for_test,
            private_link_test_peer::PrivateLinkPeer, test_support::MutableClock,
        };

        const CHILD_ENV: &str = "SOLSTONE_TEST_AGENT_SESSIONS_CHILD";
        if std::env::var_os(CHILD_ENV).is_none() {
            let tmp = tempfile::tempdir().unwrap();
            let fake_home = tmp.path().join("home");
            let fake_claude = fake_home.join(".claude");
            let fake_codex = fake_home.join(".codex");
            fs::create_dir_all(&fake_claude).unwrap();
            fs::create_dir_all(&fake_codex).unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .arg("--exact")
                .arg("agent_sessions::tests::real_dispatch_and_upload_client_contract_park_cli_wake_and_v2_repair")
                .arg("--nocapture")
                .env(CHILD_ENV, "1")
                .env("HOME", &fake_home)
                .env("CLAUDE_CONFIG_DIR", &fake_claude)
                .env("CODEX_HOME", &fake_codex)
                .env_remove("DBUS_SESSION_BUS_ADDRESS")
                .status()
                .expect("spawn isolated agent_sessions child");
            assert!(
                status.success(),
                "isolated real-dispatch child failed: {status}"
            );
            return;
        }

        let caps_body =
            serde_json::to_vec(&json!({"capabilities": [CAPABILITY, FINALS_CAPABILITY]})).unwrap();
        let peer1 = PrivateLinkPeer::start().await;
        peer1.set_route("/api/system/status", 200, caps_body.clone());
        let peer2 = PrivateLinkPeer::start().await;
        peer2.set_route("/api/system/status", 200, caps_body);
        let (_state1, owner1) = start_private_link_for_test(peer1.credential(), "desktop").await;
        let (_state2, owner2) = start_private_link_for_test(peer2.credential(), "desktop").await;
        let pair1 = owner1.capability().writer().pairing_id().to_owned();
        let pair2 = owner2.capability().writer().pairing_id().to_owned();
        assert_ne!(pair1, pair2);

        // Part A: Real dispatch + real UploadClient — initial idle sync parks, idle
        // control("status") preserves park, re-pair wakes immediately and returns to park,
        // and out-of-process CLI dispatch("on") + control("status") wakes immediately.
        let temp_a = tempfile::tempdir().unwrap();
        let config_a = Config {
            base_dir: temp_a.path().join("data"),
            config_dir: temp_a.path().join("config"),
            ..Config::default()
        };
        let state_a = config_a.state_dir();
        let client_a = Arc::new(UploadClient::new(
            &config_a,
            Some(owner1.capability()),
            Arc::new(MutableClock::new(0.0, 0.0)),
        ));
        let dispatcher_a = RecordingRealDispatcher::new();
        let (_paused_tx_a, paused_rx_a) = watch::channel(snapshot(false));
        let wake_a = WakeSignal::default();
        let task_a = tokio::spawn(run_with(
            state_a.clone(),
            Arc::new(UploadClientBackend(Arc::clone(&client_a))),
            Arc::clone(&dispatcher_a),
            paused_rx_a,
            wake_a.clone(),
        ));
        for _ in 0..100 {
            if wake_a.last_known_idle.load(Ordering::Acquire)
                && dispatcher_a
                    .calls()
                    .iter()
                    .any(|(op, _, tok)| op == "scan" && tok == &pair1)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(wake_a.last_known_idle.load(Ordering::Acquire));
        assert_eq!(dispatcher_a.count_op("scan"), 1);

        // Idle control("status") must not wake parked daemon.
        let status_json = control(state_a.clone(), "", "status", &wake_a).await;
        assert!(!status_json.is_empty());
        let calls_after_idle_status = dispatcher_a.calls().len();
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(dispatcher_a.calls().len(), calls_after_idle_status);
        assert!(wake_a.last_known_idle.load(Ordering::Acquire));

        // Re-pair while parked wakes immediately without waiting 5 s and returns to park.
        let started = std::time::Instant::now();
        client_a.prepare_new_owner();
        client_a.install_capability(owner2.capability());
        for _ in 0..100 {
            if wake_a.last_known_idle.load(Ordering::Acquire)
                && dispatcher_a
                    .calls()
                    .iter()
                    .any(|(op, _, tok)| op == "scan" && tok == &pair2)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "re-pair must wake parked loop immediately without waiting 5 s"
        );
        assert_eq!(dispatcher_a.count_op("scan"), 2);
        let calls_after_repair = dispatcher_a.calls().len();
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(dispatcher_a.calls().len(), calls_after_repair);

        // Out-of-process CLI dispatch("on") + control("status") poke wakes immediately,
        // settles FINALS_CAPABILITY, and runs scan.
        let cli_started = std::time::Instant::now();
        dispatch(&state_a, "on", "claude_code", "").unwrap();
        let _ = control(state_a.clone(), "", "status", &wake_a).await;
        for _ in 0..100 {
            if dispatcher_a.count_op("scan") >= 3
                && dispatcher_a.calls().iter().any(|(op, mode, tok)| {
                    op == "scan" && mode == FINALS_CAPABILITY && tok == &pair2
                })
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            cli_started.elapsed() < Duration::from_secs(2),
            "CLI status poke must wake parked loop immediately"
        );
        assert!(dispatcher_a.count_op("scan") >= 3);
        task_a.abort();

        // Part B: Real dispatch + 15 s state_json_stamps fallback without D-Bus poke
        // under virtual time on a dedicated paused-clock runtime.
        std::thread::spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .start_paused(true)
                .build()
                .unwrap();
            rt.block_on(async {
                let temp_l = tempfile::tempdir().unwrap();
                let dir_l = temp_l.path().join("state");
                let backend_l =
                    FakeBackend::new(Some("pair-1"), vec![CAPABILITY, FINALS_CAPABILITY]);
                let dispatcher_l = RecordingRealDispatcher::new();
                let (_paused_tx_l, paused_rx_l) = watch::channel(snapshot(false));
                let wake_l = WakeSignal::default();
                let task_l = tokio::spawn(run_with(
                    dir_l.clone(),
                    Arc::clone(&backend_l),
                    Arc::clone(&dispatcher_l),
                    paused_rx_l,
                    wake_l.clone(),
                ));
                for _ in 0..100 {
                    if wake_l.last_known_idle.load(Ordering::Acquire)
                        && dispatcher_l.count_op("scan") >= 1
                    {
                        break;
                    }
                    tokio::task::yield_now().await;
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert!(wake_l.last_known_idle.load(Ordering::Acquire));
                assert_eq!(dispatcher_l.count_op("scan"), 1);

                // CLI edits real state.json WITHOUT any D-Bus poke.
                dispatch(&dir_l, "on", "claude_code", "").unwrap();
                tokio::time::advance(PARK_FALLBACK_INTERVAL).await;
                for _ in 0..100 {
                    if dispatcher_l.count_op("scan") >= 2
                        && dispatcher_l
                            .calls()
                            .iter()
                            .any(|(op, mode, _)| op == "scan" && mode == FINALS_CAPABILITY)
                    {
                        break;
                    }
                    tokio::task::yield_now().await;
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert!(dispatcher_l.count_op("scan") >= 2);
                assert!(
                    dispatcher_l
                        .calls()
                        .iter()
                        .any(|(op, mode, _)| op == "scan" && mode == FINALS_CAPABILITY)
                );
                task_l.abort();
            });
        })
        .join()
        .unwrap();

        // Part C: Real dispatch + real UploadClient — v2 -> v2 re-pair while active with
        // real finals marker re-checks FINALS_CAPABILITY on peer2 and settles finals(pair2)
        // strictly before scan(pair2).
        let temp_c = tempfile::tempdir().unwrap();
        let config_c = Config {
            base_dir: temp_c.path().join("data"),
            config_dir: temp_c.path().join("config"),
            ..Config::default()
        };
        let state_c = config_c.state_dir();
        dispatch(&state_c, "on", "claude_code", "").unwrap();
        let client_c = Arc::new(UploadClient::new(
            &config_c,
            Some(owner1.capability()),
            Arc::new(MutableClock::new(0.0, 0.0)),
        ));
        let dispatcher_c = RecordingRealDispatcher::new();
        let (_paused_tx_c, paused_rx_c) = watch::channel(snapshot(false));
        let wake_c = WakeSignal::default();
        let task_c = tokio::spawn(run_with(
            state_c,
            Arc::new(UploadClientBackend(Arc::clone(&client_c))),
            Arc::clone(&dispatcher_c),
            paused_rx_c,
            wake_c,
        ));
        for _ in 0..100 {
            if dispatcher_c
                .calls()
                .iter()
                .any(|(op, mode, tok)| op == "scan" && mode == FINALS_CAPABILITY && tok == &pair1)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            peer1
                .requests()
                .iter()
                .any(|r| r.path == "/api/system/status"),
            "peer1 capabilities checked"
        );

        // Immediately re-pair to peer2 (well within FINALS_RETRY = 600 s).
        client_c.prepare_new_owner();
        client_c.install_capability(owner2.capability());
        for _ in 0..100 {
            if dispatcher_c
                .calls()
                .iter()
                .any(|(op, mode, tok)| op == "scan" && mode == FINALS_CAPABILITY && tok == &pair2)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            peer2
                .requests()
                .iter()
                .any(|r| r.path == "/api/system/status"),
            "v2 -> v2 re-pair must re-check FINALS_CAPABILITY on peer2"
        );
        let calls_c = dispatcher_c.calls();
        let (_, mode, _) = calls_c
            .iter()
            .find(|(op, _, tok)| op == "scan" && tok == &pair2)
            .unwrap();
        assert_eq!(mode, FINALS_CAPABILITY);
        task_c.abort();
    }
}
