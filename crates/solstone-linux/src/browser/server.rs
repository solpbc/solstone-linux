// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The running app's side of the browser path: a same-user unix socket that host-mode
//! processes connect to, one session per connected browser.
//!
//! The trust boundary is the OS user (any process of the same user could launch the
//! host itself), so the controls are the endpoint's ownership and mode and the peer
//! uid, and nothing more.

use super::custody::{Custody, Facts, Layout, Outcome};
use crate::observer::StateSnapshot;
use native_browser_frame::{
    Assembler, CONTROL_MAX, Chunk, DecodeOutcome, Direction, FRESHNESS_MS_MAX, HANDSHAKE_MS_BUDGET,
    STATE_RENEWAL_MS_INTERVAL, Step, build_reply, decode, encode,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs, io,
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{UnixListener, UnixStream},
    sync::{broadcast, watch},
    task::JoinHandle,
    time::{Instant, timeout},
};

const LOCAL_HELLO_MAX: usize = 512;
const MAX_SESSIONS: usize = 16;

#[derive(Clone, Debug)]
enum Event {
    Publish,
    Boundary {
        generation: String,
        period_id: String,
    },
    Bye(&'static str),
}

#[derive(Clone, Debug, Serialize)]
struct Connected {
    brand: String,
    since_ms: i64,
    #[serde(skip)]
    id: u64,
}

struct Shared {
    custody: Arc<Mutex<Custody>>,
    generation_fingerprint: Arc<dyn Fn() -> Option<String> + Send + Sync>,
    live_generation: Mutex<Option<(String, String)>>,
    active: std::sync::atomic::AtomicUsize,
    next_tick_due_ms: std::sync::atomic::AtomicI64,
    has_unfinished: std::sync::atomic::AtomicBool,
    last_status_written_ms: std::sync::atomic::AtomicI64,
    #[cfg(test)]
    clock_blocking_calls: std::sync::atomic::AtomicUsize,
    layout: Layout,
    events: broadcast::Sender<Event>,
    paused: watch::Receiver<StateSnapshot>,
    connected: Mutex<Vec<Connected>>,
    next_id: Mutex<u64>,
    dev_enabled: bool,
    uid: u32,
    on_period_finished: Arc<dyn Fn() + Send + Sync>,
    on_discard: Arc<dyn Fn() + Send + Sync>,
    about: Arc<dyn Fn(&Facts) -> crate::about::NativeAbout + Send + Sync>,
    state_dir: PathBuf,
}

impl Shared {
    fn state_message(&self, kind: &str, facts: &Facts) -> Value {
        state_message_with_about(kind, facts, &(self.about)(facts))
    }

    /// The owner's pause, and whether nobody is at this desktop. Either holds
    /// reads; `away` tells the extension which, since it can be set to keep
    /// reading through the owner's pause.
    fn hold(&self) -> (bool, bool) {
        let snapshot = self.paused.borrow();
        (snapshot.paused, snapshot.away)
    }

    fn facts(&self) -> Facts {
        let generation = self.current_generation();
        let (paused, away) = self.hold();
        let mut facts = self
            .custody
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .facts(generation.as_deref(), paused || away);
        facts.away = away;
        facts
    }

    fn current_generation(&self) -> Option<String> {
        let fingerprint = (self.generation_fingerprint)();
        let Some(fingerprint) = fingerprint else {
            *self
                .live_generation
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            return None;
        };
        let mut live = self
            .live_generation
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some((current, generation)) = live.as_ref()
            && current == &fingerprint
        {
            return Some(generation.clone());
        }
        let Ok(generation) = random_generation() else {
            *live = None;
            return None;
        };
        *live = Some((fingerprint, generation.clone()));
        Some(generation)
    }

    fn sync_clock_hints(&self, custody: &Custody) {
        use std::sync::atomic::Ordering;
        self.next_tick_due_ms
            .store(custody.next_tick_due_ms(), Ordering::Release);
        self.has_unfinished
            .store(custody.has_unfinished(), Ordering::Release);
    }

    /// Run `change` on custody off the async workers, then refresh clock hints.
    async fn with_custody<T: Send + 'static>(
        self: &Arc<Self>,
        change: impl FnOnce(&mut Custody) -> T + Send + 'static,
    ) -> io::Result<T> {
        let shared = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            let mut custody = shared.custody.lock().unwrap_or_else(|e| e.into_inner());
            let result = change(&mut custody);
            shared.sync_clock_hints(&custody);
            result
        })
        .await
        .map_err(io::Error::other)
    }

    /// One 1-second tick of `clock_loop`: skips blocking work on idle non-refresh ticks,
    /// runs `tick` + at most one `refresh_held` when needed, drops the custody guard before
    /// writing status, and broadcasts any period rotation.
    async fn clock_step_at(self: &Arc<Self>, refresh: bool, now_override: Option<jiff::Timestamp>) {
        use std::sync::atomic::Ordering;
        let probe_ms = now_override
            .unwrap_or_else(jiff::Timestamp::now)
            .as_millisecond();
        if !refresh
            && !Custody::clock_tick_due(
                self.has_unfinished.load(Ordering::Acquire),
                self.next_tick_due_ms.load(Ordering::Acquire),
                probe_ms,
            )
        {
            return;
        }
        #[cfg(test)]
        self.clock_blocking_calls.fetch_add(1, Ordering::Relaxed);
        let shared = Arc::clone(self);
        let Ok(rotated) = tokio::task::spawn_blocking(move || {
            let now = now_override.unwrap_or_else(jiff::Timestamp::now);
            let rotated = {
                let mut custody = shared.custody.lock().unwrap_or_else(|e| e.into_inner());
                let had_unfinished = custody.has_unfinished();
                let new_period = custody.tick(now);
                // `Custody::rotate()` already calls `refresh_held()` when returning `Some(_)`.
                if new_period.is_none()
                    && (refresh || (had_unfinished && !custody.has_unfinished()))
                {
                    custody.refresh_held();
                }
                shared.sync_clock_hints(&custody);
                new_period
            };
            if refresh {
                shared.write_status_at(now.as_millisecond());
            }
            rotated
        })
        .await
        else {
            return;
        };
        if let Some(period_id) = rotated
            && let Some(generation) = self.current_generation()
        {
            let _ = self.events.send(Event::Boundary {
                generation,
                period_id,
            });
            (self.on_period_finished)();
        }
    }

    fn write_status(&self) {
        self.write_status_at(jiff::Timestamp::now().as_millisecond());
    }

    fn write_status_at(&self, now_ms: i64) {
        use std::sync::atomic::Ordering;
        let facts = self.facts();
        let connected = self
            .connected
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let status = super::status::Running {
            updated_at_ms: now_ms,
            capture: facts.capture.to_owned(),
            delivery: facts.delivery.to_owned(),
            failure: facts.failure.map(str::to_owned),
            held_bytes: facts.held_bytes,
            full: facts.full,
            browsers: connected.iter().map(|c| c.brand.clone()).collect(),
        };
        match super::status::write_running_returning_timestamp(&self.layout, &status) {
            Ok(written_ms) => {
                self.last_status_written_ms
                    .store(written_ms, Ordering::Release);
            }
            Err(error) => {
                // Retry in 5 s rather than spinning every 1 s while disk writes fail.
                let backoff_anchor =
                    now_ms.saturating_sub(super::status::RUNNING_HEARTBEAT_MS - 5_000);
                self.last_status_written_ms
                    .store(backoff_anchor, Ordering::Release);
                tracing::debug!(%error, "Could not write browser status");
            }
        }
    }
}

fn random_generation() -> io::Result<String> {
    let mut bytes = [0_u8; 16];
    let mut random = fs::File::open("/dev/urandom")?;
    std::io::Read::read_exact(&mut random, &mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub struct ServerHandle {
    shared: Arc<Shared>,
    endpoint: PathBuf,
    tasks: Vec<JoinHandle<()>>,
}

impl ServerHandle {
    /// Tell every connected browser the app is going away, then close the endpoint.
    pub async fn shutdown(self) {
        let _ = self.shared.events.send(Event::Bye("shutdown"));
        tokio::time::sleep(Duration::from_millis(200)).await;
        for task in &self.tasks {
            task.abort();
        }
        let _ = fs::remove_file(&self.endpoint);
        super::status::clear_running(&self.shared.layout);
    }
}

pub struct ServerConfig {
    pub base_dir: PathBuf,
    pub endpoint: PathBuf,
    pub custody: Arc<Mutex<Custody>>,
    pub generation_fingerprint: Arc<dyn Fn() -> Option<String> + Send + Sync>,
    pub dev_enabled: bool,
    pub paused: watch::Receiver<StateSnapshot>,
    pub on_period_finished: Arc<dyn Fn() + Send + Sync>,
    pub on_discard: Arc<dyn Fn() + Send + Sync>,
    pub about: Arc<dyn Fn(&Facts) -> crate::about::NativeAbout + Send + Sync>,
}

/// Open custody and publish the endpoint. Must be called inside a tokio runtime.
pub fn start(config: ServerConfig) -> io::Result<ServerHandle> {
    let layout = Layout::new(&config.base_dir);
    let uid = rustix::process::geteuid().as_raw();
    let listener = bind(&config.endpoint, uid)?;
    let (events, _) = broadcast::channel(64);
    let (initial_due_ms, initial_unfinished) = {
        let custody = config.custody.lock().unwrap_or_else(|e| e.into_inner());
        (custody.next_tick_due_ms(), custody.has_unfinished())
    };
    let shared = Arc::new(Shared {
        custody: config.custody,
        generation_fingerprint: config.generation_fingerprint,
        live_generation: Mutex::new(None),
        active: std::sync::atomic::AtomicUsize::new(0),
        next_tick_due_ms: std::sync::atomic::AtomicI64::new(initial_due_ms),
        has_unfinished: std::sync::atomic::AtomicBool::new(initial_unfinished),
        last_status_written_ms: std::sync::atomic::AtomicI64::new(0),
        #[cfg(test)]
        clock_blocking_calls: std::sync::atomic::AtomicUsize::new(0),
        layout,
        events,
        paused: config.paused,
        connected: Mutex::new(Vec::new()),
        next_id: Mutex::new(0),
        dev_enabled: config.dev_enabled,
        uid,
        on_period_finished: config.on_period_finished,
        on_discard: config.on_discard,
        about: config.about,
        state_dir: config.base_dir.join("state"),
    });
    shared.write_status();
    let tasks = vec![
        tokio::spawn(accept_loop(Arc::clone(&shared), listener)),
        tokio::spawn(clock_loop(Arc::clone(&shared))),
        tokio::spawn(pause_loop(Arc::clone(&shared))),
    ];
    Ok(ServerHandle {
        shared,
        endpoint: config.endpoint,
        tasks,
    })
}

/// Publish the endpoint in a directory only this user can enter. A file already at the
/// endpoint path is never connected to: the app holds the single-instance lock, so
/// anything there is stale.
fn bind(endpoint: &Path, uid: u32) -> io::Result<UnixListener> {
    let directory = endpoint
        .parent()
        .ok_or_else(|| io::Error::other("browser endpoint has no directory"))?;
    match fs::DirBuilder::new().mode(0o700).create(directory) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let meta = fs::symlink_metadata(directory)?;
    if !meta.is_dir() || meta.uid() != uid {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "browser endpoint directory is not this user's",
        ));
    }
    if meta.mode() & 0o777 != 0o700 {
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    // Shorter than the endpoint's own name, so it always fits in sun_path.
    let staging = directory.join(format!(".bh{}", std::process::id()));
    let _ = fs::remove_file(&staging);
    let listener = std::os::unix::net::UnixListener::bind(&staging)?;
    fs::set_permissions(&staging, fs::Permissions::from_mode(0o600))?;
    fs::rename(&staging, endpoint)?;
    listener.set_nonblocking(true)?;
    UnixListener::from_std(listener)
}

async fn accept_loop(shared: Arc<Shared>, listener: UnixListener) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        if stream
            .peer_cred()
            .map_or(true, |credentials| credentials.uid() != shared.uid)
        {
            continue;
        }
        use std::sync::atomic::Ordering;
        if shared.active.fetch_add(1, Ordering::AcqRel) >= MAX_SESSIONS {
            shared.active.fetch_sub(1, Ordering::AcqRel);
            continue;
        }
        let worker = Arc::clone(&shared);
        tokio::spawn(async move {
            session(Arc::clone(&worker), stream).await;
            worker.active.fetch_sub(1, Ordering::AcqRel);
        });
    }
}

pub(crate) fn clock_refresh_due(now_ms: i64, last_status_written_ms: i64) -> bool {
    now_ms < last_status_written_ms
        || now_ms.saturating_sub(last_status_written_ms) >= super::status::RUNNING_HEARTBEAT_MS
}

async fn clock_loop(shared: Arc<Shared>) {
    use std::sync::atomic::Ordering;
    let mut ticks = tokio::time::interval(Duration::from_secs(1));
    // `start()` already wrote the initial status; consume Tokio's immediate t = 0 tick.
    ticks.tick().await;
    loop {
        ticks.tick().await;
        let now_ms = jiff::Timestamp::now().as_millisecond();
        let refresh = clock_refresh_due(
            now_ms,
            shared.last_status_written_ms.load(Ordering::Acquire),
        );
        shared.clock_step_at(refresh, None).await;
    }
}

async fn pause_loop(shared: Arc<Shared>) {
    let mut paused = shared.paused.clone();
    let mut last = shared.hold();
    while paused.changed().await.is_ok() {
        let now = shared.hold();
        if now != last {
            last = now;
            let _ = shared.events.send(Event::Publish);
            shared.write_status();
        }
    }
}

struct Session {
    stream: UnixStream,
    assembler: Assembler,
    pending: std::collections::VecDeque<Vec<u8>>,
}

impl Session {
    /// Read the next whole frame, or `None` at end of input or on a framing error.
    async fn next(&mut self) -> Option<Vec<u8>> {
        let mut buffer = vec![0_u8; 64 * 1024];
        loop {
            if let Some(frame) = self.pending.pop_front() {
                return Some(frame);
            }
            let count = self.stream.read(&mut buffer).await.ok()?;
            let chunk = if count == 0 {
                Chunk::Eof
            } else {
                Chunk::Data(&buffer[..count])
            };
            for step in self.assembler.feed(chunk).ok()? {
                match step {
                    Step::Message(body) => self.pending.push_back(body),
                    Step::CleanEof => return None,
                    Step::EmptyRead | Step::NeedMore => {}
                }
            }
        }
    }

    async fn send(&mut self, message: &Value) -> io::Result<()> {
        let body = encode(message).map_err(io::Error::other)?;
        // Never put a message on the wire the extension's own codec would refuse.
        if !matches!(
            decode(&body, Direction::HostToExtension),
            DecodeOutcome::Accept(_)
        ) {
            return Err(io::Error::other("refusing to send an invalid message"));
        }
        let mut frame = Vec::with_capacity(4 + body.len());
        frame.extend_from_slice(&(body.len() as u32).to_ne_bytes());
        frame.extend_from_slice(&body);
        timeout(
            Duration::from_millis(HANDSHAKE_MS_BUDGET),
            self.stream.write_all(&frame),
        )
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
    }

    async fn send_local(&mut self, message: &Value) -> io::Result<()> {
        let body = serde_json::to_vec(message).map_err(io::Error::other)?;
        let mut frame = Vec::with_capacity(4 + body.len());
        frame.extend_from_slice(&(body.len() as u32).to_ne_bytes());
        frame.extend_from_slice(&body);
        timeout(
            Duration::from_millis(HANDSHAKE_MS_BUDGET),
            self.stream.write_all(&frame),
        )
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
    }
}

pub fn state_message(kind: &str, facts: &Facts) -> Value {
    let mut message = json!({
        "type": kind,
        "capture": facts.capture,
        "delivery": facts.delivery,
        "freshness_ms": FRESHNESS_MS_MAX,
        "destination_generation": facts.generation,
        "period_id": facts.period_id,
        "custody": {"full": facts.full, "stale": false},
        // A locked screen or a session not in front pauses with `away: true`; the
        // owner's pause alone is `away: false`. An extension set to read through
        // the owner's pause reads through it only when `away` is false.
        "away": facts.away,
    });
    if let Some(failure) = facts.failure {
        message["failure"] = json!(failure);
    }
    message
}

pub fn state_message_with_about(
    kind: &str,
    facts: &Facts,
    about: &crate::about::NativeAbout,
) -> Value {
    let mut message = state_message(kind, facts);
    message["about"] = serde_json::to_value(about).expect("public About strings serialize");
    message
}

struct Hello {
    brand: String,
    inst: String,
}

/// The handshake: the host's `local_hello`, then the extension's `hello`, both within
/// one budget. Anything unexpected closes the session without a reply.
async fn handshake(shared: &Shared, session: &mut Session, local: Vec<u8>) -> Option<Hello> {
    let deadline = Instant::now() + Duration::from_millis(HANDSHAKE_MS_BUDGET);
    if local.len() > LOCAL_HELLO_MAX {
        return None;
    }
    let local: Value = serde_json::from_slice(&local).ok()?;
    if local.get("type")?.as_str()? != "local_hello" {
        return None;
    }
    let launched_firefox = match local.get("brand")?.as_str()? {
        "chromium" => false,
        "firefox" => true,
        _ => return None,
    };
    match local.get("mode")?.as_str()? {
        "production" => {}
        "development" if shared.dev_enabled => {}
        _ => return None,
    }
    let hello = tokio::time::timeout_at(deadline, session.next())
        .await
        .ok()??;
    if hello.len() > CONTROL_MAX {
        return None;
    }
    match decode(&hello, Direction::ExtensionToHost) {
        DecodeOutcome::Accept(value) if value["type"] == "hello" => {
            let brand = value["brand"].as_str()?.to_owned();
            if !matches!(
                (brand.as_str(), launched_firefox),
                ("firefox", true) | ("chrome" | "edge", false)
            ) {
                return None;
            }
            Some(Hello {
                brand,
                inst: value["inst"].as_str()?.to_owned(),
            })
        }
        DecodeOutcome::Unsupported {
            protocol, behind, ..
        } => {
            let _ = session
                .send(&json!({"type": "unsupported", "protocol": protocol, "behind": behind}))
                .await;
            None
        }
        _ => None,
    }
}

async fn session(shared: Arc<Shared>, stream: UnixStream) {
    let mut events = shared.events.subscribe();
    // Handshake frames are small; only batches may be large.
    let mut session = Session {
        stream,
        assembler: Assembler::new(Direction::HostToExtension),
        pending: Default::default(),
    };
    let Some(first) =
        tokio::time::timeout(Duration::from_millis(HANDSHAKE_MS_BUDGET), session.next())
            .await
            .ok()
            .flatten()
    else {
        return;
    };
    if serde_json::from_slice::<Value>(&first)
        .ok()
        .is_some_and(|message| message.get("type").and_then(Value::as_str) == Some("local_discard"))
    {
        let discard = Arc::clone(&shared.on_discard);
        let result = shared
            .with_custody(move |custody| {
                let result = custody.discard_pending();
                // Even a failed discard may have deleted some directories.
                // Invalidate before a newer seal can publish.
                discard();
                result
            })
            .await
            .and_then(|result| result);
        shared.write_status();
        let response = match result {
            Ok(()) => json!({"type": "local_discard_result", "ok": true}),
            Err(error) => {
                json!({"type": "local_discard_result", "ok": false, "error": error.to_string()})
            }
        };
        let _ = session.send_local(&response).await;
        return;
    }
    let Some(hello) = handshake(&shared, &mut session, first).await else {
        return;
    };
    if session.assembler.retained() != 0 {
        return;
    }
    session.assembler = Assembler::new(Direction::ExtensionToHost);
    let id = {
        let mut next = shared.next_id.lock().unwrap_or_else(|e| e.into_inner());
        *next += 1;
        *next
    };
    shared
        .connected
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(Connected {
            brand: hello.brand.clone(),
            since_ms: jiff::Timestamp::now().as_millisecond(),
            id,
        });
    shared.write_status();
    let _ = run_session(&shared, &mut session, &hello, &mut events).await;
    shared
        .connected
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|connected| connected.id != id);
    shared.write_status();
}

async fn run_session(
    shared: &Arc<Shared>,
    session: &mut Session,
    hello: &Hello,
    events: &mut broadcast::Receiver<Event>,
) -> io::Result<()> {
    let facts = shared.facts();
    let generation = facts.generation.clone();
    session
        .send(&shared.state_message("hello_ack", &facts))
        .await?;
    session.send(&shared.state_message("state", &facts)).await?;
    let mut renewal = tokio::time::interval(Duration::from_millis(STATE_RENEWAL_MS_INTERVAL));
    renewal.tick().await;
    loop {
        tokio::select! {
            frame = session.next() => {
                let Some(frame) = frame else { return Ok(()) };
                let inst = hello.inst.clone();
                let handled = shared
                    .with_custody(move |custody| {
                        let DecodeOutcome::Accept(batch) = decode(&frame, Direction::ExtensionToHost)
                        else {
                            return None;
                        };
                        if batch["type"] != "batch" || batch["inst"].as_str() != Some(inst.as_str()) {
                            return None;
                        }
                        let ids = json!({
                            "destination_generation": batch["destination_generation"],
                            "inst": batch["inst"],
                            "batch_id": batch["batch_id"],
                        });
                        let page = snapshot_page(&batch);
                        let (outcome, rotated) = custody.accept(&batch, jiff::Timestamp::now());
                        Some((ids, outcome, rotated, page))
                    })
                    .await?;
                // Anything but a valid batch from this browser ends the session.
                let Some((batch, outcome, rotated, page)) = handled else {
                    return Ok(());
                };
                if matches!(outcome, Outcome::Accepted { .. })
                    && let Some((inst, ctx, url)) = page
                {
                    crate::source_intake::note_browser_batch(
                        &shared.state_dir,
                        &json!({
                            "inst": inst,
                            "records": [{"t": "segment_start", "ctx": ctx, "url": url}],
                        }),
                        true,
                    );
                }
                if let Some(period_id) = rotated
                    && let Some(generation) = &generation
                {
                    let _ = shared.events.send(Event::Boundary {
                        generation: generation.clone(),
                        period_id,
                    });
                    (shared.on_period_finished)();
                }
                let receipt_generation = shared
                    .current_generation()
                    .or_else(|| batch["destination_generation"].as_str().map(str::to_owned))
                    .ok_or_else(|| io::Error::other("batch has no destination generation"))?;
                session.send(&reply(&batch, outcome, &receipt_generation)?).await?;
                session.send(&shared.state_message("state", &shared.facts())).await?;
            }
            _ = renewal.tick() => {
                session.send(&shared.state_message("state", &shared.facts())).await?;
            }
            event = events.recv() => match event {
                Ok(Event::Publish) | Err(broadcast::error::RecvError::Lagged(_)) => {
                    session.send(&shared.state_message("state", &shared.facts())).await?;
                }
                Ok(Event::Boundary { generation: changed, period_id }) => {
                    if generation.as_deref() == Some(changed.as_str()) {
                        session
                            .send(&json!({"type": "boundary", "destination_generation": changed, "period_id": period_id}))
                            .await?;
                    }
                    session.send(&shared.state_message("state", &shared.facts())).await?;
                }
                Ok(Event::Bye(reason)) => {
                    let _ = session.send(&json!({"type": "bye", "reason": reason})).await;
                    return Ok(());
                }
                Err(broadcast::error::RecvError::Closed) => return Ok(()),
            },
        }
    }
}

fn snapshot_page(batch: &Value) -> Option<(String, String, String)> {
    let records = batch.get("records")?.as_array()?;
    let first = records.first()?;
    if first.get("t").and_then(Value::as_str) != Some("segment_start") {
        return None;
    }
    let url = first
        .get("url")
        .and_then(Value::as_str)
        .filter(|url| !url.is_empty())?;
    let inst = batch
        .get("inst")
        .and_then(Value::as_str)
        .filter(|inst| !inst.is_empty())?;
    let ctx = first
        .get("ctx")
        .and_then(Value::as_str)
        .filter(|ctx| !ctx.is_empty())?;
    Some((inst.to_owned(), ctx.to_owned(), url.to_owned()))
}

fn reply(ids: &Value, outcome: Outcome, generation: &str) -> io::Result<Value> {
    let mut receipt = ids.clone();
    receipt["destination_generation"] = json!(generation);
    match outcome {
        Outcome::Accepted { period_id } => {
            receipt["result"] = json!("accepted");
            receipt["period_id"] = json!(period_id);
        }
        Outcome::Duplicate { period_id } => {
            receipt["result"] = json!("duplicate");
            receipt["period_id"] = json!(period_id);
        }
        Outcome::Rejected { reason } => {
            receipt["result"] = json!("rejected");
            receipt["reason"] = json!(reason);
        }
    }
    build_reply(&receipt).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::host::write_frame;
    use crate::observer::Mode;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::AsyncReadExt;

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
            audio_available: true,
            screen_lock_unseen: None,
        }
    }

    struct Rig {
        _temp: tempfile::TempDir,
        endpoint: PathBuf,
        pause: watch::Sender<StateSnapshot>,
        fingerprint: Arc<Mutex<Option<String>>>,
        discards: Arc<AtomicUsize>,
        handle: ServerHandle,
    }

    fn rig(journal: Option<&str>, dev_enabled: bool) -> Rig {
        let temp = tempfile::tempdir().unwrap();
        let endpoint = temp.path().join("run/solstone-linux/browser-host.sock");
        fs::create_dir_all(endpoint.parent().unwrap().parent().unwrap()).unwrap();
        let (pause, paused) = watch::channel(snapshot(false));
        let base_dir = temp.path().join("data");
        let custody = Arc::new(Mutex::new(
            Custody::open(Layout::new(&base_dir), jiff::Timestamp::now()).unwrap(),
        ));
        let fingerprint = Arc::new(Mutex::new(journal.map(str::to_owned)));
        let fingerprint_source = Arc::clone(&fingerprint);
        let discards = Arc::new(AtomicUsize::new(0));
        let observed = Arc::clone(&discards);
        let handle = start(ServerConfig {
            base_dir,
            endpoint: endpoint.clone(),
            custody,
            generation_fingerprint: Arc::new(move || {
                fingerprint_source
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .clone()
            }),
            dev_enabled,
            paused,
            on_period_finished: Arc::new(|| {}),
            on_discard: Arc::new(move || {
                observed.fetch_add(1, Ordering::Relaxed);
            }),
            about: Arc::new(|_| {
                crate::about::AboutBlock::unknown(crate::about::HostFacts::default()).native()
            }),
        })
        .unwrap();
        Rig {
            _temp: temp,
            endpoint,
            pause,
            fingerprint,
            discards,
            handle,
        }
    }

    async fn frame(stream: &mut UnixStream, body: &[u8]) {
        let mut out = Vec::new();
        write_frame(&mut out, body).unwrap();
        stream.write_all(&out).await.unwrap();
    }

    async fn read(stream: &mut UnixStream) -> Value {
        let mut length = [0_u8; 4];
        timeout(Duration::from_secs(10), stream.read_exact(&mut length))
            .await
            .unwrap()
            .unwrap();
        let mut body = vec![0_u8; u32::from_ne_bytes(length) as usize];
        stream.read_exact(&mut body).await.unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    async fn read_type(stream: &mut UnixStream, kind: &str) -> Value {
        loop {
            let message = read(stream).await;
            if message["type"] == kind {
                return message;
            }
        }
    }

    /// The next `state` whose capture is `capture`, skipping a few stale ones.
    async fn read_capture(stream: &mut UnixStream, capture: &str) -> Value {
        for _ in 0..4 {
            let state = read_type(stream, "state").await;
            if state["capture"] == capture {
                return state;
            }
        }
        panic!("no state with capture {capture}");
    }

    async fn connect(rig: &Rig, brand: &str, mode: &str, hello_brand: &str) -> UnixStream {
        let mut stream = UnixStream::connect(&rig.endpoint).await.unwrap();
        frame(
            &mut stream,
            format!(r#"{{"brand":"{brand}","mode":"{mode}","type":"local_hello"}}"#).as_bytes(),
        )
        .await;
        frame(
            &mut stream,
            format!(r#"{{"type":"hello","protocol":1,"version":"0.2.0","brand":"{hello_brand}","inst":"inst-a"}}"#)
                .as_bytes(),
        )
        .await;
        stream
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_paired_app_permits_capture_accepts_batches_and_answers_replays() {
        let rig = rig(Some("journal-a"), false);
        let meta = fs::metadata(rig.endpoint.parent().unwrap()).unwrap();
        assert_eq!(meta.mode() & 0o777, 0o700);
        let mut stream = connect(&rig, "chromium", "production", "edge").await;
        let ack = read(&mut stream).await;
        assert_eq!(ack["type"], "hello_ack");
        assert_eq!(ack["capture"], "permitted");
        assert_eq!(ack["freshness_ms"], 15000);
        let generation = ack["destination_generation"].as_str().unwrap().to_owned();
        assert_eq!(read(&mut stream).await["type"], "state");
        let batch = json!({
            "type": "batch", "destination_generation": generation, "inst": "inst-a",
            "batch_id": "0123456789abcdef0123456789abcdef",
            "queued_at_ms": jiff::Timestamp::now().as_millisecond(),
            "records": [{"t": "segment_start", "ts": 1, "ctx": "c1", "inst": "inst-a",
                         "blocks": [{"id": "b", "text": "marker"}]}],
        });
        let bytes = encode(&batch).unwrap();
        frame(&mut stream, &bytes).await;
        let first = read_type(&mut stream, "accepted").await;
        assert_eq!(first["result"], "accepted");
        assert_eq!(first["destination_generation"], generation);
        let mut replay_batch = batch.clone();
        replay_batch["destination_generation"] = json!("older-extension-generation");
        frame(&mut stream, &encode(&replay_batch).unwrap()).await;
        let replay = read_type(&mut stream, "accepted").await;
        assert_eq!(replay["result"], "duplicate");
        assert_eq!(replay["destination_generation"], generation);
        assert_eq!(replay["period_id"], first["period_id"]);

        rig.pause.send_replace(snapshot(true));
        let paused = read_type(&mut stream, "state").await;
        let paused = if paused["capture"] == "paused" {
            paused
        } else {
            read_type(&mut stream, "state").await
        };
        assert_eq!(paused["capture"], "paused");
        assert_eq!(paused["away"], false);
        rig.pause.send_replace(snapshot(false));
        read_capture(&mut stream, "permitted").await;

        // Nobody here (a locked screen, another session in front): paused with
        // `away: true`, so an extension that reads through the owner's pause stops.
        rig.pause.send_replace(StateSnapshot {
            away: true,
            ..snapshot(false)
        });
        let locked = read_capture(&mut stream, "paused").await;
        assert_eq!(locked["away"], true);
        rig.pause.send_replace(StateSnapshot {
            away: true,
            ..snapshot(true)
        });
        rig.pause.send_replace(snapshot(false));
        let back = read_capture(&mut stream, "permitted").await;
        assert_eq!(back["away"], false);

        rig.handle.shutdown().await;
        assert_eq!(read_type(&mut stream, "bye").await["reason"], "shutdown");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_unpaired_app_says_so() {
        let rig = rig(None, false);
        let mut stream = connect(&rig, "firefox", "production", "firefox").await;
        let ack = read(&mut stream).await;
        assert_eq!(ack["capture"], "not_paired");
        assert_eq!(ack["destination_generation"], Value::Null);
        assert_eq!(ack["period_id"], Value::Null);
        let batch = json!({
            "type": "batch", "destination_generation": "extension-generation",
            "inst": "inst-a", "batch_id": "0123456789abcdef0123456789abcdef",
            "queued_at_ms": jiff::Timestamp::now().as_millisecond(),
            "records": [{"t": "segment_start", "ts": 1, "ctx": "c1", "inst": "inst-a",
                         "blocks": [{"id": "b", "text": "held while unpaired"}]}],
        });
        frame(&mut stream, &encode(&batch).unwrap()).await;
        let accepted = read_type(&mut stream, "accepted").await;
        assert_eq!(accepted["result"], "accepted");
        assert_eq!(accepted["destination_generation"], "extension-generation");
        rig.handle.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn live_generation_tracks_only_the_loaded_credential_fingerprint() {
        let rig = rig(Some("journal-a"), false);
        let shared = &rig.handle.shared;
        let first = shared.current_generation().unwrap();
        assert_eq!(shared.current_generation().as_deref(), Some(first.as_str()));

        *rig.fingerprint
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some("journal-b".to_owned());
        let second = shared.current_generation().unwrap();
        assert_ne!(first, second);

        *rig.fingerprint
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        assert_eq!(shared.current_generation(), None);
        let facts = shared.facts();
        assert_eq!(facts.capture, "not_paired");
        assert_eq!(facts.generation, None);
        assert_eq!(facts.period_id, None);

        *rig.fingerprint
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some("journal-c".to_owned());
        let third = shared.current_generation().unwrap();
        assert_ne!(second, third);
        assert!(!shared.layout.root.join("generation.json").exists());
        rig.handle.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn local_discard_uses_the_existing_socket_without_extension_handshake() {
        let rig = rig(None, false);
        let pending_pages = {
            let mut custody = rig
                .handle
                .shared
                .custody
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let now = jiff::Timestamp::now();
            let batch = json!({
                "type": "batch", "destination_generation": "g1", "inst": "inst-a",
                "batch_id": "0123456789abcdef0123456789abcdef",
                "queued_at_ms": now.as_millisecond(),
                "records": [{"t": "segment_start", "ts": 1, "ctx": "c1", "inst": "inst-a",
                             "blocks": [{"id": "b", "text": "waiting"}]}],
            });
            let period_id = match custody.accept(&batch, now).0 {
                Outcome::Accepted { period_id } => period_id,
                outcome => panic!("expected accepted batch, got {outcome:?}"),
            };
            rig.handle
                .shared
                .layout
                .root
                .join("open")
                .join(period_id)
                .join(crate::browser::PAGES_FILENAME)
        };
        let mut stream = UnixStream::connect(&rig.endpoint).await.unwrap();
        frame(&mut stream, br#"{"type":"local_discard"}"#).await;
        let reply = read(&mut stream).await;
        assert_eq!(reply["type"], "local_discard_result");
        assert_eq!(reply["ok"], true);
        let facts = rig.handle.shared.facts();
        assert_eq!(facts.held_bytes, 0);
        assert_eq!(facts.delivery, "unknown");
        assert!(!pending_pages.exists());
        assert_eq!(rig.discards.load(Ordering::Relaxed), 1);
        rig.handle.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn local_discard_reports_partial_failure_without_a_journal_generation() {
        let rig = rig(None, false);
        let browser = rig.handle.shared.layout.captures.join("20261214/_browser");
        let first = browser.join("120000_300");
        let second = browser.join("130000_300");
        for dir in [&first, &second] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join(crate::browser::PAGES_FILENAME), b"{} \n").unwrap();
            fs::write(
                dir.join(crate::browser::custody::PERIOD_FILE),
                json!({"period_id":dir.file_name().unwrap().to_str().unwrap(),"created_at_ms":1})
                    .to_string(),
            )
            .unwrap();
            let line = json!({"inst":"one","batch_id":dir.file_name().unwrap().to_str().unwrap(),"at_ms":1,"end":4});
            fs::write(
                dir.join(crate::browser::custody::RECEIPTS_FILE),
                format!("{line}\n"),
            )
            .unwrap();
        }
        let mut reopened = crate::browser::custody::Custody::open(
            rig.handle.shared.layout.clone(),
            jiff::Timestamp::now(),
        )
        .unwrap();
        reopened.discard_remove_fault = Some(second.clone());
        *rig.handle.shared.custody.lock().unwrap() = reopened;
        let mut stream = UnixStream::connect(&rig.endpoint).await.unwrap();
        frame(&mut stream, br#"{"type":"local_discard"}"#).await;
        let reply = read(&mut stream).await;
        assert_eq!(reply["ok"], false);
        assert!(!first.exists());
        assert!(second.exists());
        assert_eq!(rig.discards.load(Ordering::Relaxed), 1);
        rig.handle.shutdown().await;
    }

    #[test]
    fn built_receipts_decode_and_legacy_reasons_are_never_buildable() {
        use native_browser_frame::{DecodeOutcome, Direction, decode};

        let ids = json!({
            "destination_generation":"g1",
            "inst":"inst-a",
            "batch_id":"0123456789abcdef0123456789abcdef"
        });
        for outcome in [
            Outcome::Accepted {
                period_id: "period-a".into(),
            },
            Outcome::Duplicate {
                period_id: "period-a".into(),
            },
            Outcome::Rejected {
                reason: "age_policy",
            },
        ] {
            let receipt = reply(&ids, outcome, "live-generation").unwrap();
            let encoded = encode(&receipt).unwrap();
            assert!(matches!(
                decode(&encoded, Direction::HostToExtension),
                DecodeOutcome::Accept(_)
            ));
            assert_eq!(receipt["destination_generation"], "live-generation");
        }
        for reason in ["stale_generation", "expired_unaccepted"] {
            assert!(reply(&ids, Outcome::Rejected { reason }, "g1").is_err());
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_development_launch_is_closed_unless_the_build_admits_it() {
        let rig = rig(Some("journal-a"), false);
        // The refusal comes on `local_hello` alone, before the server reads `hello`;
        // sending `hello` as well races that close and can fail with a broken pipe.
        let mut stream = UnixStream::connect(&rig.endpoint).await.unwrap();
        frame(
            &mut stream,
            br#"{"brand":"chromium","mode":"development","type":"local_hello"}"#,
        )
        .await;
        // Well inside the handshake budget, so a launch the server wrongly admits,
        // which would wait for `hello` and only close at the budget, fails here.
        let mut byte = [0_u8; 1];
        assert_eq!(
            timeout(
                Duration::from_millis(HANDSHAKE_MS_BUDGET / 2),
                stream.read(&mut byte)
            )
            .await
            .unwrap()
            .unwrap(),
            0
        );
        rig.handle.shutdown().await;
        let dev = super::tests::rig(Some("journal-a"), true);
        let mut stream = connect(&dev, "chromium", "development", "chrome").await;
        assert_eq!(read(&mut stream).await["type"], "hello_ack");
        dev.handle.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_brand_that_contradicts_the_launch_is_closed() {
        let rig = rig(Some("journal-a"), false);
        for brand in ["firefox", "safari"] {
            let mut stream = connect(&rig, "chromium", "production", brand).await;
            let mut byte = [0_u8; 1];
            assert_eq!(
                timeout(Duration::from_secs(10), stream.read(&mut byte))
                    .await
                    .unwrap()
                    .unwrap(),
                0,
                "unexpected reply to {brand} on a Chromium launch"
            );
        }
        rig.handle.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_newer_protocol_is_told_the_app_is_behind() {
        let rig = rig(Some("journal-a"), false);
        let mut stream = UnixStream::connect(&rig.endpoint).await.unwrap();
        frame(
            &mut stream,
            br#"{"brand":"firefox","mode":"production","type":"local_hello"}"#,
        )
        .await;
        frame(
            &mut stream,
            br#"{"type":"hello","protocol":2,"version":"9.0.0","brand":"firefox","inst":"i"}"#,
        )
        .await;
        let message = read(&mut stream).await;
        assert_eq!(message["type"], "unsupported");
        assert_eq!(message["behind"], "app");
        rig.handle.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn clock_step_skips_idle_ticks_rotates_once_and_retries_unfinished() {
        let temp = tempfile::tempdir().unwrap();
        let base_dir = temp.path().to_path_buf();
        let layout = Layout::new(&base_dir);
        let opened = jiff::Timestamp::from_millisecond(1_765_000_020_000).unwrap();
        let custody = Arc::new(Mutex::new(Custody::open(layout.clone(), opened).unwrap()));
        let finished_calls = Arc::new(AtomicUsize::new(0));
        let finished_counter = Arc::clone(&finished_calls);
        let (_pause_tx, paused) = watch::channel(snapshot(false));
        let (events, mut event_rx) = broadcast::channel(16);
        let (due_ms, unfinished) = {
            let guard = custody.lock().unwrap();
            (guard.next_tick_due_ms(), guard.has_unfinished())
        };
        let shared = Arc::new(Shared {
            custody: Arc::clone(&custody),
            generation_fingerprint: Arc::new(|| Some("journal-a".to_owned())),
            live_generation: Mutex::new(None),
            active: AtomicUsize::new(0),
            next_tick_due_ms: std::sync::atomic::AtomicI64::new(due_ms),
            has_unfinished: std::sync::atomic::AtomicBool::new(unfinished),
            last_status_written_ms: std::sync::atomic::AtomicI64::new(0),
            clock_blocking_calls: AtomicUsize::new(0),
            layout: layout.clone(),
            events,
            paused,
            connected: Mutex::new(Vec::new()),
            next_id: Mutex::new(0),
            dev_enabled: false,
            uid: rustix::process::geteuid().as_raw(),
            on_discard: Arc::new(|| {}),
            on_period_finished: Arc::new(move || {
                finished_counter.fetch_add(1, Ordering::Relaxed);
            }),
            about: Arc::new(|_| {
                crate::about::AboutBlock::unknown(crate::about::HostFacts::default()).native()
            }),
            state_dir: base_dir.join("state"),
        });

        // Reset test counters after open() so we count only clock_step_at().
        {
            let mut guard = custody.lock().unwrap();
            guard.refresh_held_calls = 0;
            guard.tick_calls = 0;
        }
        let status_file = super::super::status::running_path(&layout.root);
        assert!(!status_file.exists());

        // 1. Five ticks inside the same 5-minute bucket: ticks 1-4 skip spawn_blocking
        //    completely; tick 5 runs 1 blocking step, 1 refresh_held, and writes status.json.
        let inside_bucket = jiff::Timestamp::from_millisecond(due_ms - 10_000).unwrap();
        for step in 1..=5 {
            shared.clock_step_at(step == 5, Some(inside_bucket)).await;
        }
        assert_eq!(shared.clock_blocking_calls.load(Ordering::Relaxed), 1);
        {
            let guard = custody.lock().unwrap();
            assert_eq!(guard.tick_calls, 1);
            assert_eq!(guard.refresh_held_calls, 1);
        }
        assert!(
            status_file.exists(),
            "tick 5 must write browser/status.json"
        );

        // 2. Non-refresh tick crossing the 5-minute boundary rotates immediately,
        //    calls refresh_held exactly ONCE (not twice), emits Event::Boundary,
        //    and invokes on_period_finished.
        let boundary1 = jiff::Timestamp::from_millisecond(due_ms + 1_000).unwrap();
        shared.clock_step_at(false, Some(boundary1)).await;
        assert_eq!(shared.clock_blocking_calls.load(Ordering::Relaxed), 2);
        {
            let guard = custody.lock().unwrap();
            assert_eq!(guard.refresh_held_calls, 2);
        }
        assert!(matches!(event_rx.try_recv(), Ok(Event::Boundary { .. })));
        assert_eq!(finished_calls.load(Ordering::Relaxed), 1);

        // 3. Refresh tick crossing the next 5-minute boundary also calls refresh_held
        //    exactly ONCE (rotate's refresh_held is not duplicated by refresh=true)
        //    and still writes status.json.
        let _ = fs::remove_file(&status_file);
        let due_ms2 = shared.next_tick_due_ms.load(Ordering::Acquire);
        let boundary2 = jiff::Timestamp::from_millisecond(due_ms2 + 1_000).unwrap();
        shared.clock_step_at(true, Some(boundary2)).await;
        {
            let guard = custody.lock().unwrap();
            assert_eq!(guard.refresh_held_calls, 3);
        }
        assert!(
            status_file.exists(),
            "refresh rotation tick must write browser/status.json"
        );
        assert!(matches!(event_rx.try_recv(), Ok(Event::Boundary { .. })));
        assert_eq!(finished_calls.load(Ordering::Relaxed), 2);

        // 4. Non-empty unfinished forces 1 Hz tick on non-refresh ticks inside the same bucket
        //    without writing status.json, refreshes held bytes once when unfinished clears, and
        //    returns to skipping blocking ticks once unfinished is empty again.
        let _ = fs::remove_file(&status_file);
        let due_ms3 = shared.next_tick_due_ms.load(Ordering::Acquire);
        let inside3 = jiff::Timestamp::from_millisecond(due_ms3 - 10_000).unwrap();
        {
            let mut guard = custody.lock().unwrap();
            guard.push_unfinished_for_test(inside3);
            shared.sync_clock_hints(&guard);
        }
        let ticks_before = custody.lock().unwrap().tick_calls;
        let refresh_before = custody.lock().unwrap().refresh_held_calls;
        shared.clock_step_at(false, Some(inside3)).await;
        {
            let guard = custody.lock().unwrap();
            assert_eq!(guard.tick_calls, ticks_before + 1);
            assert_eq!(guard.refresh_held_calls, refresh_before + 1);
        }
        assert!(
            !status_file.exists(),
            "non-refresh tick must not write status.json"
        );
        let blocking_after_clear = shared.clock_blocking_calls.load(Ordering::Relaxed);
        shared.clock_step_at(false, Some(inside3)).await;
        assert_eq!(
            shared.clock_blocking_calls.load(Ordering::Relaxed),
            blocking_after_clear,
            "idle non-refresh tick after unfinished cleared must skip spawn_blocking"
        );
    }

    #[tokio::test]
    async fn first_hello_reports_away_even_through_an_owner_pause() {
        let rig = rig(Some("journal-a"), false);
        rig.pause.send_replace(crate::run::initial_snapshot(
            &crate::config::Config::default(),
            &crate::pause_hold::StartingPause {
                paused: true,
                until_mono: None,
                until_wall: None,
            },
            crate::desktop_session::SessionPresence::NoDesktop,
            0.0,
        ));
        let mut stream = connect(&rig, "chromium", "production", "edge").await;
        let ack = read(&mut stream).await;
        assert_eq!(ack["type"], "hello_ack");
        assert_eq!(ack["capture"], "paused");
        assert_eq!(ack["away"], true);
        rig.pause.send_replace(snapshot(true));
        // Publication of the initial state can still be in flight.
        for _ in 0..3 {
            let back = read_capture(&mut stream, "paused").await;
            if back["away"] == false {
                rig.handle.shutdown().await;
                return;
            }
        }
        panic!("no unlocked state");
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test(flavor = "multi_thread")]
    async fn refresh_unblocks_a_full_upgraded_browser_without_an_acceptance() {
        let rig = rig(Some("journal-a"), false);
        let shared = &rig.handle.shared;
        let now = jiff::Timestamp::now();
        let mut history = String::new();
        for id in 0..2100 {
            for kind in ["accepted", "removed"] {
                history.push_str(
                    &json!({"inst":"inst-a","batch_id":format!("{id:032x}"),"kind":kind})
                        .to_string(),
                );
                history.push('\n');
            }
        }
        {
            let mut guard = shared.custody.lock().unwrap();
            fs::write(shared.layout.evidence(), history).unwrap();
            let upgraded = Custody::open(shared.layout.clone(), now).unwrap();
            *guard = upgraded.with_bound(fs::metadata(shared.layout.evidence()).unwrap().len());
        }
        assert!(shared.facts().full);
        let deadline = now + jiff::SignedDuration::from_mins(20);
        shared.clock_step_at(true, Some(deadline)).await;
        assert!(shared.facts().full);
        shared
            .clock_step_at(true, Some(deadline + jiff::SignedDuration::from_millis(1)))
            .await;
        assert!(!shared.facts().full);
        let mut stream = connect(&rig, "chromium", "production", "edge").await;
        let ack = read(&mut stream).await;
        assert_eq!(ack["capture"], "permitted");
        for (id, result) in [(2099, "duplicate"), (2100, "accepted")] {
            let page = json!({"type":"batch","destination_generation":ack["destination_generation"],
                "inst":"inst-a","batch_id":format!("{id:032x}"),"queued_at_ms":now.as_millisecond(),
                "records":[{"t":"segment_start","ts":1,"ctx":"c1","inst":"inst-a","blocks":[{"id":"b","text":"next"}]}]});
            frame(&mut stream, &encode(&page).unwrap()).await;
            let answer = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                read_type(&mut stream, "accepted"),
            )
            .await
            .unwrap();
            assert_eq!(answer["result"], result);
        }
        rig.handle.shutdown().await;
    }

    #[tokio::test]
    async fn with_custody_skips_redundant_refresh_held_on_accept_and_discard() {
        let rig = rig(Some("journal-a"), false);
        let shared = &rig.handle.shared;
        let now = jiff::Timestamp::now();
        let b1 = json!({
            "type": "batch",
            "destination_generation": "g1",
            "inst": "inst-a",
            "batch_id": format!("{:032x}", 1_u8),
            "queued_at_ms": now.as_millisecond() - 500,
            "records": [{"t": "segment_start", "ts": 1, "ctx": "c1", "inst": "inst-a", "blocks": [{"id": "b1", "text": "one"}]}],
        });
        let b2 = json!({
            "type": "batch",
            "destination_generation": "g1",
            "inst": "inst-a",
            "batch_id": format!("{:032x}", 2_u8),
            "queued_at_ms": now.as_millisecond() - 400,
            "records": [{"t": "delta", "ts": 2, "ctx": "c1", "inst": "inst-a", "op": "add", "block": {"id": "b2", "text": "two"}}],
        });
        let bad = json!({
            "type": "batch",
            "destination_generation": "g1",
            "inst": "inst-a",
            "batch_id": format!("{:032x}", 3_u8),
            "queued_at_ms": now.as_millisecond() - 300,
            "records": [{"t": "delta", "ts": 3, "ctx": "unseen", "inst": "inst-a", "op": "add", "block": {"id": "b3", "text": "bad"}}],
        });

        // Batch 1 creates the period (1 refresh_held from commit(first), NOT 2).
        shared.custody.lock().unwrap().refresh_held_calls = 0;
        let b1_clone = b1.clone();
        let (out1, _) = shared
            .with_custody(move |c| c.accept(&b1_clone, now))
            .await
            .unwrap();
        assert!(matches!(
            out1,
            super::super::custody::Outcome::Accepted { .. }
        ));
        assert_eq!(shared.custody.lock().unwrap().refresh_held_calls, 1);

        // Batch 2 (clean non-rotating), duplicate b1, and early reject must add 0 refreshes.
        let (out2, _) = shared
            .with_custody(move |c| c.accept(&b2, now))
            .await
            .unwrap();
        assert!(matches!(
            out2,
            super::super::custody::Outcome::Accepted { .. }
        ));
        let (out_dup, _) = shared
            .with_custody(move |c| c.accept(&b1, now))
            .await
            .unwrap();
        assert!(matches!(
            out_dup,
            super::super::custody::Outcome::Duplicate { .. }
        ));
        let (out_bad, _) = shared
            .with_custody(move |c| c.accept(&bad, now))
            .await
            .unwrap();
        assert_eq!(
            out_bad,
            super::super::custody::Outcome::Rejected {
                reason: "snapshot_required"
            }
        );
        assert_eq!(
            shared.custody.lock().unwrap().refresh_held_calls,
            1,
            "with_custody must not run redundant refresh_held on accept/duplicate/reject"
        );

        // discard_pending increments refresh_held_calls by 1 (not 2).
        shared
            .with_custody(|c| c.discard_pending())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(shared.custody.lock().unwrap().refresh_held_calls, 2);

        rig.handle.shutdown().await;
    }

    #[tokio::test]
    async fn clock_refresh_cadence_suspend_awake_grace_error_backoff_and_backward_jump() {
        use std::os::unix::fs::PermissionsExt;

        struct RestorePerm(PathBuf);
        impl Drop for RestorePerm {
            fn drop(&mut self) {
                let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
            }
        }

        let temp = tempfile::tempdir().unwrap();
        let base_dir = temp.path().to_path_buf();
        let layout = Layout::new(&base_dir);
        let t0_ms: i64 = 1_765_000_020_000;
        let t0 = jiff::Timestamp::from_millisecond(t0_ms).unwrap();
        let custody = Arc::new(Mutex::new(Custody::open(layout.clone(), t0).unwrap()));
        let (_pause_tx, paused) = watch::channel(snapshot(false));
        let (events, _event_rx) = broadcast::channel(16);
        let (due_ms, unfinished) = {
            let guard = custody.lock().unwrap();
            (guard.next_tick_due_ms(), guard.has_unfinished())
        };
        let shared = Arc::new(Shared {
            custody,
            generation_fingerprint: Arc::new(|| Some("journal-a".to_owned())),
            live_generation: Mutex::new(None),
            active: AtomicUsize::new(0),
            next_tick_due_ms: std::sync::atomic::AtomicI64::new(due_ms),
            has_unfinished: std::sync::atomic::AtomicBool::new(unfinished),
            last_status_written_ms: std::sync::atomic::AtomicI64::new(0),
            clock_blocking_calls: AtomicUsize::new(0),
            layout: layout.clone(),
            events,
            paused,
            connected: Mutex::new(Vec::new()),
            next_id: Mutex::new(0),
            dev_enabled: false,
            uid: rustix::process::geteuid().as_raw(),
            on_discard: Arc::new(|| {}),
            on_period_finished: Arc::new(|| {}),
            about: Arc::new(|_| {
                crate::about::AboutBlock::unknown(crate::about::HostFacts::default()).native()
            }),
            state_dir: base_dir.join("state"),
        });

        // 1. 100 simulated 1 s ticks with initial t = 0 write, ±250 ms jitter, and an
        //    out-of-phase pause_loop write at t = 23 s: status.json never goes stale
        //    (max_age_ms <= 16_500 < RUNNING_STALE_MS) and clock_blocking_calls <= 8.
        shared.write_status_at(t0_ms);
        let mut max_age_ms = 0_i64;
        for sec in 1_i64..=100 {
            let jitter_ms = match sec % 4 {
                0 => -250,
                1 => 250,
                2 => -120,
                _ => 120,
            };
            let now_ms = t0_ms + sec * 1_000 + jitter_ms;
            if sec == 23 {
                shared.write_status_at(now_ms);
            }
            let ts = jiff::Timestamp::from_millisecond(now_ms).unwrap();
            let refresh = clock_refresh_due(
                now_ms,
                shared.last_status_written_ms.load(Ordering::Acquire),
            );
            shared.clock_step_at(refresh, Some(ts)).await;
            let running = super::super::status::read_running(&layout, now_ms)
                .expect("status.json must stay fresh across 100 ticks");
            let age = now_ms - running.updated_at_ms;
            max_age_ms = max_age_ms.max(age);
            assert!(
                age <= 16_500,
                "status age {age} ms exceeded 16_500 ms at sec={sec}"
            );
        }
        let blocking_calls = shared.clock_blocking_calls.load(Ordering::Relaxed);
        assert!(
            blocking_calls <= 8,
            "expected <= 8 idle blocking clock ticks per 100 s (no double-fires), saw {blocking_calls}"
        );
        assert!(max_age_ms < super::super::status::RUNNING_STALE_MS);

        // 2. Suspend/resume (+60_000 ms wall jump from every offset 0..15 s after write):
        //    fires on the very next 1 s tick (<= 1_000 ms << BROWSER_STALE_AWAKE_GRACE),
        //    and shell_model::browsers_tile never escalates to NeedsAttention.
        let mono_base = std::time::Instant::now();
        for phase_sec in 0_i64..15 {
            let write_ms = t0_ms + 200_000 + phase_sec * 1_000;
            shared.write_status_at(write_ms);
            let wake_ms = write_ms + 60_000;
            let mut grace = crate::shell_model::BrowserStaleGrace::default();
            // Right on wake, status.json is 60 s old -> grace starts, not yet elapsed.
            let before_tick_ts = super::super::status::load_running(
                &super::super::status::running_path(&layout.root),
            )
            .map(|r| r.updated_at_ms);
            let stale_at_wake =
                grace.evaluate(true, true, before_tick_ts, wake_ms, true, mono_base);
            assert!(!stale_at_wake);
            assert_ne!(
                crate::shell_model::browsers_tile(crate::shell_model::BrowserHost {
                    updated_at_ms: before_tick_ts,
                    now_ms: wake_ms,
                    seen_report: true,
                    room_full: false,
                    capture_paused: false,
                    configured: true,
                    daemon_answering: true,
                    stale_grace_elapsed: stale_at_wake,
                }),
                crate::shell_model::StateWord::NeedsAttention
            );
            // Very next 1 s tick after wake refreshes immediately.
            let tick_ms = wake_ms + 1_000;
            let refresh = clock_refresh_due(
                tick_ms,
                shared.last_status_written_ms.load(Ordering::Acquire),
            );
            assert!(
                refresh,
                "post-suspend wake must refresh on first 1 s tick (phase={phase_sec})"
            );
            shared
                .clock_step_at(
                    refresh,
                    Some(jiff::Timestamp::from_millisecond(tick_ms).unwrap()),
                )
                .await;
            let after_tick_ts = super::super::status::load_running(
                &super::super::status::running_path(&layout.root),
            )
            .map(|r| r.updated_at_ms);
            let stale_after_tick = grace.evaluate(
                true,
                true,
                after_tick_ts,
                tick_ms,
                true,
                mono_base + Duration::from_secs(1),
            );
            assert!(!stale_after_tick);
            assert_ne!(
                crate::shell_model::browsers_tile(crate::shell_model::BrowserHost {
                    updated_at_ms: after_tick_ts,
                    now_ms: tick_ms,
                    seen_report: true,
                    room_full: false,
                    capture_paused: false,
                    configured: true,
                    daemon_answering: true,
                    stale_grace_elapsed: stale_after_tick,
                }),
                crate::shell_model::StateWord::NeedsAttention
            );
        }

        // 3. Backward wall-clock jump triggers one refresh and re-anchors last_status_written_ms.
        let anchor_ms = t0_ms + 400_000;
        shared.write_status_at(anchor_ms);
        let back_ms = anchor_ms - 10_000;
        assert!(clock_refresh_due(
            back_ms,
            shared.last_status_written_ms.load(Ordering::Acquire)
        ));
        shared
            .clock_step_at(
                true,
                Some(jiff::Timestamp::from_millisecond(back_ms).unwrap()),
            )
            .await;
        assert_eq!(
            shared.last_status_written_ms.load(Ordering::Acquire),
            back_ms
        );
        assert!(!clock_refresh_due(
            back_ms + 1_000,
            shared.last_status_written_ms.load(Ordering::Acquire)
        ));

        // 4. Failed write_status_at backs off for 5 s (false for +1..4 s, true at +5 s).
        if rustix::process::geteuid().as_raw() != 0 {
            let err_ms = anchor_ms + 50_000;
            let _restore = RestorePerm(layout.root.clone());
            fs::set_permissions(&layout.root, fs::Permissions::from_mode(0o500)).unwrap();
            shared.write_status_at(err_ms);
            let anchor = shared.last_status_written_ms.load(Ordering::Acquire);
            for offset_s in 1_i64..=4 {
                assert!(
                    !clock_refresh_due(err_ms + offset_s * 1_000, anchor),
                    "write error backoff must stay false at +{offset_s}s"
                );
            }
            assert!(
                clock_refresh_due(err_ms + 5_000, anchor),
                "write error backoff must retry at +5s"
            );
        }
    }
}
