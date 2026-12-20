// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::{
    future::Future,
    os::fd::{AsRawFd, OwnedFd},
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use ashpd::desktop::{
    PersistMode, Session,
    screencast::{
        CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
        StartCastOptions,
    },
};
use tokio_util::sync::CancellationToken;
use tracing::warn;

use crate::{
    config::Config,
    matching::{PortalStream, match_streams_to_monitors},
    observer::{ScreenStartFailureKind, StoppedStream, VideoCapture, VideoStream},
    pipeline::pipeline_description,
    positions::Monitor,
    restore_token::{load_restore_token, save_restore_token},
    streams::{SILENT_STREAM_LOG_MESSAGE, is_healthy_file_size, stream_filename},
    video::{
        ReconnectStrategy,
        gstreamer::{CapturePipeline, PipelineFactory, StoppingPipeline, stop_pipelines},
        reconnect_strategy,
        wayland_geometry::{NativeWaylandGeometry, WAYLAND_ENUMERATION_TIMEOUT},
    },
};

type PortalFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

const DISPATCH_MARGIN: Duration = Duration::from_secs(10);
// Realistic single-session monitor ceiling with headroom. This derives the
// command budget only and never caps the number of runtime streams.
const MAX_STREAMS: u64 = 8;

// A start can consume both interactive budgets plus every short operation. Keep
// this derived from the operation table so the synchronous bridge cannot drift
// below a legitimate worker execution time.
const START_OPERATION_BUDGET: Duration = Duration::from_secs(
    portal_timeout(PortalOperation::CreateSession).as_secs() * 2
        + portal_timeout(PortalOperation::SelectSources).as_secs()
        + portal_timeout(PortalOperation::Start).as_secs()
        + MAX_STREAMS * portal_timeout(PortalOperation::OpenPipeWireRemote).as_secs()
        + WAYLAND_ENUMERATION_TIMEOUT.as_secs(),
);
const COMMAND_TIMEOUT: Duration =
    Duration::from_secs(START_OPERATION_BUDGET.as_secs() + DISPATCH_MARGIN.as_secs());
// A boundary stop ends the pipelines, then closes the portal session. Bound the
// caller's wait by those two, so a wedged worker is an error, not a silent hang.
const PIPELINE_STOP_TIMEOUT: Duration = Duration::from_secs(5);
const STOP_COMMAND_TIMEOUT: Duration = Duration::from_secs(
    PIPELINE_STOP_TIMEOUT.as_secs()
        + portal_timeout(PortalOperation::Close).as_secs()
        + DISPATCH_MARGIN.as_secs(),
);
const SHUTDOWN_CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
const SHUTDOWN_COMMAND_TIMEOUT: Duration = Duration::from_secs(10);
const SHUTDOWN_START_GRACE: Duration = Duration::from_secs(5);
pub(crate) const STARTUP_CANCELLED: &str = "portal startup cancelled";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalOperation {
    CreateSession,
    SelectSources,
    Start,
    OpenPipeWireRemote,
    Close,
}

pub const fn portal_timeout(operation: PortalOperation) -> Duration {
    match operation {
        PortalOperation::SelectSources | PortalOperation::Start => Duration::from_secs(600),
        PortalOperation::CreateSession
        | PortalOperation::OpenPipeWireRemote
        | PortalOperation::Close => Duration::from_secs(30),
    }
}

pub fn cursor_mode(draw_cursor: bool) -> u32 {
    if draw_cursor { 2 } else { 1 }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortalStartResult {
    pub streams: Vec<PortalStream>,
    pub restore_token: Option<String>,
}

pub trait PortalOps: Send + 'static {
    fn create_session(&mut self) -> PortalFuture<'_, ()>;
    fn select_sources(
        &mut self,
        restore_token: Option<String>,
        cursor_mode: u32,
    ) -> PortalFuture<'_, ()>;
    fn start(&mut self) -> PortalFuture<'_, PortalStartResult>;
    fn open_pipe_wire_remote(&mut self) -> PortalFuture<'_, OwnedFd>;
    fn close(&mut self) -> PortalFuture<'_, ()>;
    /// True when the latest portal request failed because screen sharing was cancelled.
    fn was_declined(&self) -> bool {
        false
    }
}

pub trait TokenStore: Send + 'static {
    fn load(&self) -> Option<String>;
    fn save(&self, token: &str) -> Result<(), String>;
}

pub struct FileTokenStore {
    path: PathBuf,
}

impl FileTokenStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn from_config(config: &Config) -> Self {
        Self::new(config.restore_token_path())
    }
}

impl TokenStore for FileTokenStore {
    fn load(&self) -> Option<String> {
        load_restore_token(&self.path)
    }

    fn save(&self, token: &str) -> Result<(), String> {
        save_restore_token(&self.path, token).map_err(|error| error.to_string())
    }
}

pub trait PortalGeometry: Send + 'static {
    fn monitors(&mut self) -> Result<Vec<Monitor>, String>;
}

impl PortalGeometry for NativeWaylandGeometry {
    fn monitors(&mut self) -> Result<Vec<Monitor>, String> {
        NativeWaylandGeometry::monitors(self)
    }
}

#[derive(Debug)]
struct PortalSession {
    streams: PortalStartResult,
    monitors: Vec<Monitor>,
}

async fn close_after_error<O: PortalOps>(ops: &mut O, original: String) -> String {
    match ops.close().await {
        Ok(()) => original,
        Err(close_error) => {
            format!("{original}; additionally failed to close portal session: {close_error}")
        }
    }
}

async fn cancelled_after(cancellation: &CancellationToken, grace: Duration) {
    cancellation.cancelled().await;
    tokio::time::sleep(grace).await;
}

async fn open_session<O: PortalOps, T: TokenStore, G: PortalGeometry>(
    ops: &mut O,
    tokens: &T,
    geometry: &mut G,
    draw_cursor: bool,
    cancellation: &CancellationToken,
) -> Result<PortalSession, String> {
    tokio::select! {
        result = ops.create_session() => result?,
        () = cancellation.cancelled() => return Err(STARTUP_CANCELLED.to_owned()),
    }
    let restore_token = tokens.load();
    // The portal spends a restore token once SelectSources hands it over, and stores the
    // grant again only when Start answers. A shutdown between the two would keep a token
    // the desktop no longer honours, so a start that carries one gets a short grace.
    let grace = if restore_token.is_some() {
        SHUTDOWN_START_GRACE
    } else {
        Duration::ZERO
    };
    let exchange = async {
        if let Err(error) = ops
            .select_sources(restore_token, cursor_mode(draw_cursor))
            .await
        {
            return Err(close_after_error(ops, error).await);
        }
        let streams = match ops.start().await {
            Ok(result) => result,
            Err(error) => return Err(close_after_error(ops, error).await),
        };
        if let Some(token) = streams
            .restore_token
            .as_deref()
            .map(str::trim)
            .filter(|token| !token.is_empty())
            && let Err(error) = tokens.save(token)
        {
            warn!(%error, "could not save rotated portal restore token");
        }
        Ok(streams)
    };
    let streams = tokio::select! {
        result = exchange => result?,
        () = cancelled_after(cancellation, grace) => return Err(STARTUP_CANCELLED.to_owned()),
    };
    if cancellation.is_cancelled() {
        return Err(STARTUP_CANCELLED.to_owned());
    }
    let monitors = match geometry.monitors() {
        Ok(monitors) => monitors,
        Err(error) => return Err(close_after_error(ops, error).await),
    };
    Ok(PortalSession { streams, monitors })
}

pub struct AshpdPortalOps {
    proxy: Option<Screencast>,
    session: Option<Session<Screencast>>,
    declined: bool,
}

impl AshpdPortalOps {
    pub fn new() -> Self {
        Self {
            proxy: None,
            session: None,
            declined: false,
        }
    }

    fn is_cancelled(error: &ashpd::Error) -> bool {
        matches!(
            error,
            ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)
                | ashpd::Error::Portal(ashpd::PortalError::Cancelled(_))
        )
    }
}

impl Default for AshpdPortalOps {
    fn default() -> Self {
        Self::new()
    }
}

impl PortalOps for AshpdPortalOps {
    fn create_session(&mut self) -> PortalFuture<'_, ()> {
        Box::pin(async move {
            self.declined = false;
            let proxy = tokio::time::timeout(
                portal_timeout(PortalOperation::CreateSession),
                Screencast::new(),
            )
            .await
            .map_err(|_| "CreateSession timed out".to_owned())?
            .map_err(|error| error.to_string())?;
            let session = tokio::time::timeout(
                portal_timeout(PortalOperation::CreateSession),
                proxy.create_session(Default::default()),
            )
            .await
            .map_err(|_| "CreateSession timed out".to_owned())?
            .map_err(|error| error.to_string())?;
            self.proxy = Some(proxy);
            self.session = Some(session);
            Ok(())
        })
    }

    fn select_sources(
        &mut self,
        restore_token: Option<String>,
        cursor: u32,
    ) -> PortalFuture<'_, ()> {
        Box::pin(async move {
            let proxy = self.proxy.as_ref().ok_or("portal proxy is not open")?;
            let session = self.session.as_ref().ok_or("portal session is not open")?;
            let cursor = if cursor == 2 {
                CursorMode::Embedded
            } else {
                CursorMode::Hidden
            };
            let options = SelectSourcesOptions::default()
                .set_sources(Some(SourceType::Monitor.into()))
                .set_multiple(true)
                .set_cursor_mode(cursor)
                .set_persist_mode(PersistMode::ExplicitlyRevoked)
                .set_restore_token(restore_token.as_deref());
            let request = tokio::time::timeout(
                portal_timeout(PortalOperation::SelectSources),
                proxy.select_sources(session, options),
            )
            .await
            .map_err(|_| "SelectSources timed out".to_owned())?
            .map_err(|error| {
                if Self::is_cancelled(&error) {
                    self.declined = true;
                }
                error.to_string()
            })?;
            request.response().map_err(|error| {
                if Self::is_cancelled(&error) {
                    self.declined = true;
                }
                error.to_string()
            })?;
            Ok(())
        })
    }

    fn start(&mut self) -> PortalFuture<'_, PortalStartResult> {
        Box::pin(async move {
            let proxy = self.proxy.as_ref().ok_or("portal proxy is not open")?;
            let session = self.session.as_ref().ok_or("portal session is not open")?;
            let request = tokio::time::timeout(
                portal_timeout(PortalOperation::Start),
                proxy.start(session, None, StartCastOptions::default()),
            )
            .await
            .map_err(|_| "Start timed out".to_owned())?
            .map_err(|error| {
                if Self::is_cancelled(&error) {
                    self.declined = true;
                }
                error.to_string()
            })?;
            let response = request.response().map_err(|error| {
                if Self::is_cancelled(&error) {
                    self.declined = true;
                }
                error.to_string()
            })?;
            Ok(PortalStartResult {
                streams: response
                    .streams()
                    .iter()
                    .enumerate()
                    .map(|(index, stream)| PortalStream {
                        index,
                        node_id: stream.pipe_wire_node_id(),
                        position: stream.position(),
                        size: stream.size(),
                    })
                    .collect(),
                restore_token: response.restore_token().map(str::to_owned),
            })
        })
    }

    fn open_pipe_wire_remote(&mut self) -> PortalFuture<'_, OwnedFd> {
        Box::pin(async move {
            let proxy = self.proxy.as_ref().ok_or("portal proxy is not open")?;
            let session = self.session.as_ref().ok_or("portal session is not open")?;
            tokio::time::timeout(
                portal_timeout(PortalOperation::OpenPipeWireRemote),
                proxy.open_pipe_wire_remote(session, OpenPipeWireRemoteOptions::default()),
            )
            .await
            .map_err(|_| "OpenPipeWireRemote timed out".to_owned())?
            .map_err(|error| error.to_string())
        })
    }

    fn close(&mut self) -> PortalFuture<'_, ()> {
        Box::pin(async move {
            let session = self.session.take();
            self.proxy = None;
            let Some(session) = session else {
                return Ok(());
            };
            tokio::time::timeout(portal_timeout(PortalOperation::Close), session.close())
                .await
                .map_err(|_| "Close timed out".to_owned())?
                .map_err(|error| error.to_string())
        })
    }

    fn was_declined(&self) -> bool {
        self.declined
    }
}

struct PortalPipeline {
    node_id: u32,
    connector: String,
    position: String,
    output: PathBuf,
    // Opened specifically for this pipeline via open_pipe_wire_remote() and
    // closed automatically when the pipeline is dropped.
    _remote: OwnedFd,
    pipeline: Box<dyn CapturePipeline>,
}

enum Command {
    Start {
        cancellation: CancellationToken,
        directory: PathBuf,
        draw_cursor: bool,
        reply: mpsc::Sender<Result<Vec<VideoStream>, String>>,
    },
    Stop {
        reply: mpsc::Sender<Result<Vec<StoppedStream>, String>>,
        shutdown: bool,
    },
    Shutdown {
        reply: mpsc::Sender<()>,
    },
}

pub struct PortalVideoCapture {
    startup_cancellation: CancellationToken,
    commands: mpsc::Sender<Command>,
    healthy: Arc<AtomicBool>,
    declined: Arc<AtomicBool>,
}

impl PortalVideoCapture {
    pub fn spawn<O, T, G, F>(ops: O, tokens: T, geometry: G, factory: F) -> Result<Self, String>
    where
        O: PortalOps,
        T: TokenStore,
        G: PortalGeometry,
        F: PipelineFactory + 'static,
    {
        Self::spawn_with_cancellation(ops, tokens, geometry, factory, CancellationToken::new())
    }

    pub(crate) fn spawn_with_cancellation<O, T, G, F>(
        ops: O,
        tokens: T,
        geometry: G,
        factory: F,
        startup_cancellation: CancellationToken,
    ) -> Result<Self, String>
    where
        O: PortalOps,
        T: TokenStore,
        G: PortalGeometry,
        F: PipelineFactory + 'static,
    {
        Self::spawn_with_strategy(
            ops,
            tokens,
            geometry,
            factory,
            reconnect_strategy(false),
            startup_cancellation,
        )
    }

    fn spawn_with_strategy<O, T, G, F>(
        mut ops: O,
        tokens: T,
        mut geometry: G,
        mut factory: F,
        strategy: ReconnectStrategy,
        startup_cancellation: CancellationToken,
    ) -> Result<Self, String>
    where
        O: PortalOps,
        T: TokenStore,
        G: PortalGeometry,
        F: PipelineFactory + 'static,
    {
        let (commands, receiver) = mpsc::channel();
        let healthy = Arc::new(AtomicBool::new(false));
        let declined = Arc::new(AtomicBool::new(false));
        let worker_health = healthy.clone();
        let worker_declined = declined.clone();
        thread::Builder::new().name("solstone-portal".into()).spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(_) => { worker_health.store(false, Ordering::Release); return; }
            };
            let mut tracked: Vec<PortalPipeline> = Vec::new();
            let mut portal_session: Option<PortalSession> = None;
            loop {
                let command = match receiver.recv_timeout(Duration::from_millis(100)) {
                    Ok(command) => command,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let alive = !tracked.is_empty() && tracked.iter().all(|record| record.pipeline.is_healthy());
                        worker_health.store(alive, Ordering::Release);
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                match command {
                    Command::Start { directory, draw_cursor, reply, cancellation: worker_cancellation } => {
                        worker_declined.store(false, Ordering::Release);
                        if !tracked.is_empty() {
                            let _ = reply.send(Err("portal capture is already active".into()));
                            continue;
                        }
                        let attempt = catch_unwind(AssertUnwindSafe(|| {
                            if portal_session.is_none() {
                                let session = runtime.block_on(open_session(&mut ops, &tokens, &mut geometry, draw_cursor, &worker_cancellation))?;
                                portal_session = Some(session);
                            }
                            let session = portal_session.as_ref().ok_or_else(|| "portal session was not established".to_owned())?;
                            let matched = match_streams_to_monitors(&session.streams.streams, &session.monitors);
                            let mut streams = Vec::new();
                            for stream in matched {
                                let remote = match runtime.block_on(async {
                                    tokio::select! {
                                        result = ops.open_pipe_wire_remote() => result,
                                        () = worker_cancellation.cancelled() => Err(STARTUP_CANCELLED.to_owned()),
                                    }
                                }) {
                                    Ok(fd) => fd,
                                    Err(error) if error == STARTUP_CANCELLED => return Err(error),
                                    Err(error) => {
                                        warn!(connector = %stream.connector, %error, "could not open PipeWire remote; other streams continue");
                                        continue;
                                    }
                                };
                                let output = directory.join(stream_filename(&stream.position_label, &stream.connector));
                                let description = pipeline_description(remote.as_raw_fd(), stream.node_id, &output);
                                let mut pipeline = match factory.build(&description) { Ok(pipeline) => pipeline, Err(error) => { warn!(connector = %stream.connector, %error, "portal pipeline construction failed; other streams continue"); continue; } };
                                if let Err(error) = pipeline.start() { warn!(connector = %stream.connector, %error, "portal pipeline failed to enter Playing; other streams continue"); pipeline.force_stop(); continue; }
                                streams.push(VideoStream { connector: stream.connector.clone(), position: stream.position_label.clone(), file_path: output.to_string_lossy().into_owned() });
                                tracked.push(PortalPipeline { node_id: stream.node_id, connector: stream.connector, position: stream.position_label, output, _remote: remote, pipeline });
                            }
                            if streams.is_empty() { Err("No portal stream pipelines could be started".into()) } else { Ok(streams) }
                        }));
                        let result = match attempt {
                            Ok(result) => result,
                            Err(payload) => {
                                let _ = runtime.block_on(ops.close());
                                tracked.clear();
                                worker_health.store(false, Ordering::Release);
                                drop(reply);
                                resume_unwind(payload);
                            }
                        };
                        if result.is_err() {
                            worker_declined.store(ops.was_declined(), Ordering::Release);
                            let _ = runtime.block_on(ops.close());
                            portal_session = None;
                            tracked.clear();
                        } else {
                            worker_declined.store(false, Ordering::Release);
                        }
                        worker_health.store(result.is_ok(), Ordering::Release);
                        let started = result.is_ok();
                        if reply.send(result).is_err() && started {
                            for record in &mut tracked { record.pipeline.force_stop(); }
                            tracked.clear();
                            let _ = runtime.block_on(ops.close());
                            portal_session = None;
                            worker_health.store(false, Ordering::Release);
                        }
                    }
                    Command::Stop { reply, shutdown } => {
                        let mut pipelines: Vec<StoppingPipeline<'_>> = tracked.iter_mut().map(|record| StoppingPipeline { identity: format!("{} ({})", record.connector, record.node_id), pipeline: &mut record.pipeline }).collect();
                        stop_pipelines(&mut pipelines, PIPELINE_STOP_TIMEOUT);
                        drop(pipelines);
                        let stopped = tracked.drain(..).map(|record| {
                            let bytes = match std::fs::metadata(&record.output) { Ok(metadata) => metadata.len(), Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0, Err(error) => { warn!(path = %record.output.display(), %error, "could not stat portal stream file"); 0 } };
                            if !is_healthy_file_size(Some(bytes)) { warn!(connector = %record.connector, position = %record.position, file_bytes = bytes, path = %record.output.display(), "{SILENT_STREAM_LOG_MESSAGE}"); if let Err(error) = std::fs::remove_file(&record.output) && error.kind() != std::io::ErrorKind::NotFound { warn!(path = %record.output.display(), %error, "could not unlink silent portal stream file"); } }
                            StoppedStream { node_id: record.node_id, connector: record.connector, position: record.position, file_bytes: bytes }
                        }).collect();
                        match strategy {
                            ReconnectStrategy::NewPortalSession => {
                                // D2: each five-minute stop/start tears down and rebuilds the
                                // portal session. Restore normally avoids UI, but an invalid
                                // restore token can therefore re-prompt at every boundary.
                                let close = if shutdown {
                                    runtime.block_on(async {
                                        tokio::time::timeout(SHUTDOWN_CLOSE_TIMEOUT, ops.close())
                                            .await
                                            .map_err(|_| {
                                                "portal close timed out during app shutdown".to_owned()
                                            })?
                                    })
                                } else {
                                    runtime.block_on(ops.close())
                                };
                                portal_session = None;
                                if let Err(error) = close { warn!(%error, "failed to close portal session during stop"); }
                            }
                            ReconnectStrategy::ReusePortalSession => {
                                // D5: v1 never selects reuse, making the wlroots same-node
                                // reconnect quirk unreachable. This real branch is the swap
                                // point required before session reuse can safely be enabled.
                            }
                        }
                        worker_health.store(false, Ordering::Release);
                        let _ = reply.send(Ok(stopped));
                        if shutdown {
                            break;
                        }
                    }
                    Command::Shutdown { reply } => { let _ = runtime.block_on(ops.close()); worker_health.store(false, Ordering::Release); let _ = reply.send(()); break; }
                }
            }
            worker_health.store(false, Ordering::Release);
        }).map_err(|error| error.to_string())?;
        Ok(Self {
            startup_cancellation,
            commands,
            healthy,
            declined,
        })
    }

    pub(crate) fn reset_startup(&mut self, cancellation: CancellationToken) {
        self.startup_cancellation = cancellation;
    }

    fn request<T>(
        &self,
        timeout: Duration,
        build: impl FnOnce(mpsc::Sender<T>) -> Command,
    ) -> Result<T, String> {
        let (reply, receiver) = mpsc::channel();
        self.commands
            .send(build(reply))
            .map_err(|_| "portal worker disconnected".to_owned())?;
        receiver.recv_timeout(timeout).map_err(|error| match error {
            mpsc::RecvTimeoutError::Timeout => "portal worker reply timed out".into(),
            mpsc::RecvTimeoutError::Disconnected => "portal worker disconnected".into(),
        })
    }
}

impl VideoCapture for PortalVideoCapture {
    fn start(&mut self, directory: &Path, draw_cursor: bool) -> Result<Vec<VideoStream>, String> {
        self.request(COMMAND_TIMEOUT, |reply| Command::Start {
            cancellation: self.startup_cancellation.clone(),
            directory: directory.to_owned(),
            draw_cursor,
            reply,
        })?
    }
    fn stop(&mut self) -> Result<Vec<StoppedStream>, String> {
        self.request(STOP_COMMAND_TIMEOUT, |reply| Command::Stop {
            reply,
            shutdown: false,
        })?
    }
    fn stop_for_shutdown(&mut self) -> Result<Vec<StoppedStream>, String> {
        self.request(SHUTDOWN_COMMAND_TIMEOUT, |reply| Command::Stop {
            reply,
            shutdown: true,
        })?
    }
    fn is_healthy(&self) -> bool {
        self.healthy.load(Ordering::Acquire)
    }
    fn last_start_failure_kind(&self) -> Option<ScreenStartFailureKind> {
        self.declined
            .load(Ordering::Acquire)
            .then_some(ScreenStartFailureKind::PortalDeclined)
    }
}

impl Drop for PortalVideoCapture {
    fn drop(&mut self) {
        let (reply, _) = mpsc::channel();
        // Destructors run after all normal shutdown bounds. Signal the worker but never add a
        // second, hidden portal-close wait that can make systemd abort a clean stop.
        let _ = self.commands.send(Command::Shutdown { reply });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pipeline::{PipelineDescription, PropertyValue},
        positions::BoxGeometry,
    };
    use std::{
        collections::VecDeque,
        sync::{Arc, Mutex, mpsc},
    };

    #[derive(Default)]
    struct Store(Arc<Mutex<Option<String>>>);
    impl TokenStore for Store {
        fn load(&self) -> Option<String> {
            self.0.lock().unwrap().clone()
        }
        fn save(&self, token: &str) -> Result<(), String> {
            *self.0.lock().unwrap() = Some(token.into());
            Ok(())
        }
    }
    struct Geometry(Vec<Monitor>);
    impl PortalGeometry for Geometry {
        fn monitors(&mut self) -> Result<Vec<Monitor>, String> {
            Ok(self.0.clone())
        }
    }
    struct FakeOps {
        calls: Arc<Mutex<Vec<&'static str>>>,
        fail: Option<&'static str>,
        token: Option<String>,
        streams: Vec<PortalStream>,
        opens: Arc<Mutex<usize>>,
        open_outcomes: VecDeque<bool>,
        started: bool,
    }
    impl PortalOps for FakeOps {
        fn create_session(&mut self) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("create");
                if self.fail == Some("create") {
                    Err("create failed".into())
                } else {
                    Ok(())
                }
            })
        }
        fn select_sources(&mut self, _: Option<String>, _: u32) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("select");
                if self.fail.is_some_and(|failure| failure.contains("select")) {
                    Err("select failed".into())
                } else {
                    Ok(())
                }
            })
        }
        fn start(&mut self) -> PortalFuture<'_, PortalStartResult> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("start");
                if self.fail == Some("start") || self.fail == Some("declined") {
                    Err("start failed".into())
                } else {
                    self.started = true;
                    Ok(PortalStartResult {
                        streams: self.streams.clone(),
                        restore_token: self.token.clone(),
                    })
                }
            })
        }
        fn open_pipe_wire_remote(&mut self) -> PortalFuture<'_, OwnedFd> {
            Box::pin(async move {
                *self.opens.lock().unwrap() += 1;
                self.calls.lock().unwrap().push("open");
                if !self.started {
                    Err("open before Start: No streams available".into())
                } else if self.open_outcomes.pop_front() == Some(true) {
                    Err("open failed".into())
                } else {
                    Ok(std::fs::File::open("/dev/null").unwrap().into())
                }
            })
        }
        fn close(&mut self) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("close");
                if self.fail.is_some_and(|failure| failure.contains("close")) {
                    Err("close failed".into())
                } else {
                    Ok(())
                }
            })
        }
        fn was_declined(&self) -> bool {
            self.fail == Some("declined")
        }
    }

    struct BlockingSelectOps {
        calls: Arc<Mutex<Vec<&'static str>>>,
        select_entered: mpsc::Sender<()>,
    }

    impl PortalOps for BlockingSelectOps {
        fn create_session(&mut self) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("create");
                Ok(())
            })
        }

        fn select_sources(&mut self, _: Option<String>, _: u32) -> PortalFuture<'_, ()> {
            let select_entered = self.select_entered.clone();
            Box::pin(async move {
                self.calls.lock().unwrap().push("select");
                let _ = select_entered.send(());
                std::future::pending::<Result<(), String>>().await
            })
        }

        fn start(&mut self) -> PortalFuture<'_, PortalStartResult> {
            Box::pin(async { Err("start must not follow a cancelled selection".into()) })
        }

        fn open_pipe_wire_remote(&mut self) -> PortalFuture<'_, OwnedFd> {
            Box::pin(async { Err("open must not follow a cancelled selection".into()) })
        }

        fn close(&mut self) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("close");
                Ok(())
            })
        }
    }

    struct BlockingOpenOps {
        calls: Arc<Mutex<Vec<&'static str>>>,
        open_entered: mpsc::Sender<()>,
    }

    impl PortalOps for BlockingOpenOps {
        fn create_session(&mut self) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("create");
                Ok(())
            })
        }

        fn select_sources(&mut self, _: Option<String>, _: u32) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("select");
                Ok(())
            })
        }

        fn start(&mut self) -> PortalFuture<'_, PortalStartResult> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("start");
                Ok(PortalStartResult {
                    streams: vec![PortalStream {
                        index: 0,
                        node_id: 10,
                        position: Some((0, 0)),
                        size: Some((1920, 1080)),
                    }],
                    restore_token: None,
                })
            })
        }

        fn open_pipe_wire_remote(&mut self) -> PortalFuture<'_, OwnedFd> {
            let open_entered = self.open_entered.clone();
            Box::pin(async move {
                self.calls.lock().unwrap().push("open");
                let _ = open_entered.send(());
                std::future::pending::<Result<OwnedFd, String>>().await
            })
        }

        fn close(&mut self) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("close");
                Ok(())
            })
        }
    }
    /// Start that a shutdown interrupts: it cancels startup, then answers shortly after,
    /// or never.
    struct ShutdownDuringStartOps {
        calls: Arc<Mutex<Vec<&'static str>>>,
        cancellation: CancellationToken,
        answers: bool,
    }

    impl PortalOps for ShutdownDuringStartOps {
        fn create_session(&mut self) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("create");
                Ok(())
            })
        }

        fn select_sources(&mut self, _: Option<String>, _: u32) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("select");
                Ok(())
            })
        }

        fn start(&mut self) -> PortalFuture<'_, PortalStartResult> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("start");
                self.cancellation.cancel();
                if !self.answers {
                    std::future::pending::<()>().await;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
                Ok(PortalStartResult {
                    streams: vec![PortalStream {
                        index: 0,
                        node_id: 10,
                        position: Some((0, 0)),
                        size: Some((1920, 1080)),
                    }],
                    restore_token: Some("granted".into()),
                })
            })
        }

        fn open_pipe_wire_remote(&mut self) -> PortalFuture<'_, OwnedFd> {
            Box::pin(async { Err("open must not follow a shutdown".into()) })
        }

        fn close(&mut self) -> PortalFuture<'_, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push("close");
                Ok(())
            })
        }
    }

    #[derive(Default)]
    struct PipelineState {
        healthy: bool,
        stopped: bool,
        start_fails: bool,
    }
    struct FakePipeline(Arc<Mutex<PipelineState>>);
    impl CapturePipeline for FakePipeline {
        fn start(&mut self) -> Result<(), String> {
            if self.0.lock().unwrap().start_fails {
                Err("fake start failed".into())
            } else {
                Ok(())
            }
        }
        fn is_healthy(&self) -> bool {
            self.0.lock().unwrap().healthy
        }
        fn send_eos(&mut self) -> bool {
            true
        }
        fn poll_terminal(&mut self) -> Option<Result<(), String>> {
            Some(Ok(()))
        }
        fn state_label(&self) -> String {
            "Playing".into()
        }
        fn force_stop(&mut self) {
            self.0.lock().unwrap().stopped = true;
        }
    }
    #[derive(Default)]
    struct FakeFactory {
        states: Arc<Mutex<Vec<Arc<Mutex<PipelineState>>>>>,
        descriptions: Arc<Mutex<Vec<PipelineDescription>>>,
        fail: bool,
        start_outcomes: VecDeque<bool>,
    }
    impl PipelineFactory for FakeFactory {
        fn build(
            &mut self,
            description: &PipelineDescription,
        ) -> Result<Box<dyn CapturePipeline>, String> {
            self.descriptions.lock().unwrap().push(description.clone());
            if self.fail {
                return Err("pipeline construction failed".into());
            }
            let state = Arc::new(Mutex::new(PipelineState {
                healthy: true,
                stopped: false,
                start_fails: self.start_outcomes.pop_front().unwrap_or(false),
            }));
            self.states.lock().unwrap().push(state.clone());
            Ok(Box::new(FakePipeline(state)))
        }
    }
    fn monitor() -> Monitor {
        Monitor {
            id: "DP-1".into(),
            bounds: BoxGeometry {
                x1: 0,
                y1: 0,
                x2: 1920,
                y2: 1080,
            },
            position: Some("center".into()),
        }
    }

    fn two_stream_ops() -> FakeOps {
        FakeOps {
            calls: Arc::new(Mutex::new(vec![])),
            fail: None,
            token: None,
            streams: vec![
                PortalStream {
                    index: 0,
                    node_id: 10,
                    position: Some((0, 0)),
                    size: Some((1920, 1080)),
                },
                PortalStream {
                    index: 1,
                    node_id: 11,
                    position: Some((9000, 0)),
                    size: Some((800, 600)),
                },
            ],
            opens: Arc::new(Mutex::new(0)),
            open_outcomes: VecDeque::new(),
            started: false,
        }
    }

    #[test]
    fn timeout_budgets_ignore_token_presence() {
        assert_eq!(
            portal_timeout(PortalOperation::SelectSources),
            Duration::from_secs(600)
        );
        assert_eq!(
            portal_timeout(PortalOperation::Start),
            Duration::from_secs(600)
        );
        assert_eq!(
            portal_timeout(PortalOperation::CreateSession),
            Duration::from_secs(30)
        );
        assert_eq!(cursor_mode(true), 2);
        assert_eq!(cursor_mode(false), 1);
        for _token in [None, Some("present")] {
            assert_eq!(
                portal_timeout(PortalOperation::SelectSources),
                Duration::from_secs(600)
            );
            assert_eq!(
                portal_timeout(PortalOperation::Start),
                Duration::from_secs(600)
            );
        }
        assert!(COMMAND_TIMEOUT > START_OPERATION_BUDGET);
    }

    #[test]
    fn start_operation_budget_accounts_for_maximum_remote_opens() {
        assert_eq!(
            START_OPERATION_BUDGET,
            Duration::from_secs(2 * 30 + 600 + 600 + MAX_STREAMS * 30 + 5)
        );
        assert_eq!(
            portal_timeout(PortalOperation::OpenPipeWireRemote),
            Duration::from_secs(30)
        );
        assert!(COMMAND_TIMEOUT > START_OPERATION_BUDGET);
    }

    #[test]
    fn cancellation_unblocks_pending_portal_start_before_shutdown() {
        let calls = Arc::new(Mutex::new(vec![]));
        let (select_entered, selected) = mpsc::channel();
        let cancellation = CancellationToken::new();
        let mut capture = PortalVideoCapture::spawn_with_cancellation(
            BlockingSelectOps {
                calls: calls.clone(),
                select_entered,
            },
            Store::default(),
            Geometry(vec![monitor()]),
            FakeFactory::default(),
            cancellation.clone(),
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();
        let directory_path = directory.path().to_path_buf();
        let (finished, result) = mpsc::channel();
        let worker = thread::spawn(move || {
            let start = capture.start(&directory_path, true);
            let shutdown = capture.stop_for_shutdown();
            let _keep_directory = directory;
            let _ = finished.send((start, shutdown));
        });

        selected.recv_timeout(Duration::from_secs(1)).unwrap();
        cancellation.cancel();
        let (start, shutdown) = result.recv_timeout(Duration::from_secs(1)).unwrap();
        worker.join().unwrap();

        assert!(start.unwrap_err().contains("portal startup cancelled"));
        assert!(shutdown.unwrap().is_empty());
        assert_eq!(
            &*calls.lock().unwrap(),
            &["create", "select", "close", "close"]
        );
    }

    #[test]
    fn cancellation_unblocks_pending_pipewire_open_before_shutdown() {
        let calls = Arc::new(Mutex::new(vec![]));
        let (open_entered, opened) = mpsc::channel();
        let cancellation = CancellationToken::new();
        let mut capture = PortalVideoCapture::spawn_with_cancellation(
            BlockingOpenOps {
                calls: calls.clone(),
                open_entered,
            },
            Store::default(),
            Geometry(vec![monitor()]),
            FakeFactory::default(),
            cancellation.clone(),
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();
        let directory_path = directory.path().to_path_buf();
        let (finished, result) = mpsc::channel();
        let worker = thread::spawn(move || {
            let start = capture.start(&directory_path, true);
            let shutdown = capture.stop_for_shutdown();
            let _keep_directory = directory;
            let _ = finished.send((start, shutdown));
        });

        opened.recv_timeout(Duration::from_secs(1)).unwrap();
        cancellation.cancel();
        let (start, shutdown) = result.recv_timeout(Duration::from_secs(1)).unwrap();
        worker.join().unwrap();

        assert!(start.unwrap_err().contains(STARTUP_CANCELLED));
        assert!(shutdown.unwrap().is_empty());
        assert_eq!(
            &*calls.lock().unwrap(),
            &["create", "select", "start", "open", "close", "close"]
        );
    }

    #[test]
    fn a_shutdown_during_a_remembered_start_lets_the_portal_keep_the_grant() {
        let calls = Arc::new(Mutex::new(vec![]));
        let cancellation = CancellationToken::new();
        let store = Store::default();
        *store.0.lock().unwrap() = Some("remembered".into());
        let saved = store.0.clone();
        let mut capture = PortalVideoCapture::spawn_with_cancellation(
            ShutdownDuringStartOps {
                calls: calls.clone(),
                cancellation: cancellation.clone(),
                answers: true,
            },
            store,
            Geometry(vec![monitor()]),
            FakeFactory::default(),
            cancellation,
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();

        let start = capture.start(directory.path(), true);
        let shutdown = capture.stop_for_shutdown();

        assert_eq!(start.unwrap_err(), STARTUP_CANCELLED);
        assert!(shutdown.unwrap().is_empty());
        assert_eq!(saved.lock().unwrap().as_deref(), Some("granted"));
        assert_eq!(
            &*calls.lock().unwrap(),
            &["create", "select", "start", "close", "close"]
        );
    }

    #[test]
    fn a_shutdown_waits_only_the_grace_for_a_start_that_never_answers() {
        let calls = Arc::new(Mutex::new(vec![]));
        let cancellation = CancellationToken::new();
        let mut ops = ShutdownDuringStartOps {
            calls: calls.clone(),
            cancellation: cancellation.clone(),
            answers: false,
        };
        let store = Store::default();
        *store.0.lock().unwrap() = Some("remembered".into());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap();

        let (error, waited) = runtime.block_on(async {
            let began = tokio::time::Instant::now();
            let error = open_session(
                &mut ops,
                &store,
                &mut Geometry(vec![monitor()]),
                true,
                &cancellation,
            )
            .await
            .unwrap_err();
            (error, began.elapsed())
        });

        assert_eq!(error, STARTUP_CANCELLED);
        assert_eq!(waited, SHUTDOWN_START_GRACE);
        assert_eq!(store.load().as_deref(), Some("remembered"));
        assert_eq!(&*calls.lock().unwrap(), &["create", "select", "start"]);
    }
    #[test]
    fn failures_after_create_always_close() {
        for fail in ["select", "start"] {
            let calls = Arc::new(Mutex::new(vec![]));
            let mut ops = FakeOps {
                calls: calls.clone(),
                fail: Some(fail),
                token: None,
                streams: vec![],
                opens: Arc::new(Mutex::new(0)),
                open_outcomes: VecDeque::new(),
                started: false,
            };
            let store = Store::default();
            let mut geometry = Geometry(vec![monitor()]);
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let error = runtime
                .block_on(open_session(
                    &mut ops,
                    &store,
                    &mut geometry,
                    true,
                    &CancellationToken::new(),
                ))
                .unwrap_err();
            assert!(error.contains("failed"));
            assert_eq!(calls.lock().unwrap().last(), Some(&"close"));
        }
    }
    #[test]
    fn close_failure_preserves_original_error_and_attempts_close() {
        // tests/test_screencast.py::test_close_session_call_close_failure_logs_and_clears_handle
        let calls = Arc::new(Mutex::new(vec![]));
        let mut ops = FakeOps {
            calls: calls.clone(),
            fail: Some("select+close"),
            token: None,
            streams: vec![],
            opens: Arc::new(Mutex::new(0)),
            open_outcomes: VecDeque::new(),
            started: false,
        };
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let error = runtime
            .block_on(open_session(
                &mut ops,
                &Store::default(),
                &mut Geometry(vec![monitor()]),
                true,
                &CancellationToken::new(),
            ))
            .unwrap_err();
        assert!(error.starts_with("select failed"));
        assert!(error.contains("additionally failed to close"));
        assert_eq!(calls.lock().unwrap().last(), Some(&"close"));
    }
    #[test]
    fn token_absent_or_blank_is_untouched_and_nonempty_overwrites() {
        for (returned, expected) in [
            (None, "old"),
            (Some("   ".into()), "old"),
            (Some("new".into()), "new"),
        ] {
            let calls = Arc::new(Mutex::new(vec![]));
            let mut ops = FakeOps {
                calls,
                fail: None,
                token: returned,
                streams: vec![],
                opens: Arc::new(Mutex::new(0)),
                open_outcomes: VecDeque::new(),
                started: false,
            };
            let store = Store::default();
            *store.0.lock().unwrap() = Some("old".into());
            let mut geometry = Geometry(vec![monitor()]);
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime
                .block_on(open_session(
                    &mut ops,
                    &store,
                    &mut geometry,
                    true,
                    &CancellationToken::new(),
                ))
                .unwrap();
            assert_eq!(store.load().as_deref(), Some(expected));
        }
    }

    #[test]
    fn real_geometry_reaches_matching_and_unmatched_stream_falls_back() {
        let calls = Arc::new(Mutex::new(vec![]));
        let ops = FakeOps {
            calls,
            fail: None,
            token: None,
            streams: vec![
                PortalStream {
                    index: 0,
                    node_id: 10,
                    position: Some((0, 0)),
                    size: Some((1920, 1080)),
                },
                PortalStream {
                    index: 1,
                    node_id: 11,
                    position: Some((9000, 0)),
                    size: Some((800, 600)),
                },
            ],
            opens: Arc::new(Mutex::new(0)),
            open_outcomes: VecDeque::new(),
            started: false,
        };
        let factory = FakeFactory::default();
        let states = factory.states.clone();
        let mut capture =
            PortalVideoCapture::spawn(ops, Store::default(), Geometry(vec![monitor()]), factory)
                .unwrap();
        let directory = tempfile::tempdir().unwrap();
        let streams = capture.start(directory.path(), true).unwrap();
        assert_eq!(
            streams[0].file_path,
            directory
                .path()
                .join("center_DP-1_screen.webm")
                .to_string_lossy()
        );
        assert_eq!(
            streams[1].file_path,
            directory
                .path()
                .join("unknown_monitor-1_screen.webm")
                .to_string_lossy()
        );
        assert!(capture.is_healthy());
        states.lock().unwrap()[0].lock().unwrap().healthy = false;
        thread::sleep(Duration::from_millis(150));
        assert!(!capture.is_healthy());
        assert!(!capture.is_healthy());
        let stopped = capture.stop().unwrap();
        assert_eq!(stopped.len(), 2);
    }

    #[test]
    fn matched_streams_each_open_a_pipewire_remote() {
        let ops = two_stream_ops();
        let opens = ops.opens.clone();
        let mut capture = PortalVideoCapture::spawn(
            ops,
            Store::default(),
            Geometry(vec![monitor()]),
            FakeFactory::default(),
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();

        assert_eq!(capture.start(directory.path(), true).unwrap().len(), 2);
        assert_eq!(*opens.lock().unwrap(), 2);
        capture.stop().unwrap();
    }

    #[test]
    fn pipelines_receive_distinct_pipewire_remote_fds() {
        let factory = FakeFactory::default();
        let descriptions = factory.descriptions.clone();
        let mut capture = PortalVideoCapture::spawn(
            two_stream_ops(),
            Store::default(),
            Geometry(vec![monitor()]),
            factory,
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();

        capture.start(directory.path(), true).unwrap();
        let descriptions = descriptions.lock().unwrap();
        let fds: Vec<i32> = descriptions
            .iter()
            .map(|description| {
                description.elements[0]
                    .properties
                    .iter()
                    .find_map(|property| match (&*property.name, &property.value) {
                        ("fd", PropertyValue::I32(fd)) => Some(*fd),
                        _ => None,
                    })
                    .unwrap()
            })
            .collect();
        assert_eq!(fds.len(), 2);
        assert_ne!(fds[0], fds[1]);
        drop(descriptions);
        capture.stop().unwrap();
    }

    #[test]
    fn open_before_start_is_a_modeled_violation() {
        let mut ops = two_stream_ops();
        let runtime = tokio::runtime::Runtime::new().unwrap();

        let error = runtime.block_on(ops.open_pipe_wire_remote()).unwrap_err();

        assert!(error.contains("No streams available"));
    }

    #[test]
    fn individual_open_failure_keeps_the_other_stream_healthy() {
        for (outcomes, connector) in [
            (VecDeque::from([false, true]), "DP-1"),
            (VecDeque::from([true, false]), "monitor-1"),
        ] {
            let mut ops = two_stream_ops();
            ops.open_outcomes = outcomes;
            let opens = ops.opens.clone();
            let factory = FakeFactory::default();
            let states = factory.states.clone();
            let descriptions = factory.descriptions.clone();
            let mut capture = PortalVideoCapture::spawn(
                ops,
                Store::default(),
                Geometry(vec![monitor()]),
                factory,
            )
            .unwrap();
            let directory = tempfile::tempdir().unwrap();

            let streams = capture.start(directory.path(), true).unwrap();

            assert_eq!(streams.len(), 1);
            assert_eq!(streams[0].connector, connector);
            assert_eq!(*opens.lock().unwrap(), 2);
            assert_eq!(descriptions.lock().unwrap().len(), 1);
            assert!(states.lock().unwrap()[0].lock().unwrap().healthy);
            assert!(capture.is_healthy());
            assert_eq!(capture.stop().unwrap().len(), 1);
        }
    }

    #[test]
    fn all_open_failures_close_the_portal_session_once() {
        let mut ops = two_stream_ops();
        ops.open_outcomes = VecDeque::from([true, true]);
        let calls = ops.calls.clone();
        let opens = ops.opens.clone();
        let mut capture = PortalVideoCapture::spawn(
            ops,
            Store::default(),
            Geometry(vec![monitor()]),
            FakeFactory::default(),
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();

        let error = capture.start(directory.path(), true).unwrap_err();

        assert!(error.contains("No portal stream pipelines could be started"));
        assert_eq!(*opens.lock().unwrap(), 2);
        assert_eq!(
            calls
                .lock()
                .unwrap()
                .iter()
                .filter(|call| **call == "close")
                .count(),
            1
        );
    }

    #[test]
    fn partial_start_failure_keeps_healthy_sibling() {
        let factory = FakeFactory {
            start_outcomes: VecDeque::from([true, false]),
            ..Default::default()
        };
        let states = factory.states.clone();
        let mut capture = PortalVideoCapture::spawn(
            two_stream_ops(),
            Store::default(),
            Geometry(vec![monitor()]),
            factory,
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();

        let streams = capture.start(directory.path(), true).unwrap();

        assert_eq!(streams.len(), 1);
        assert_eq!(streams[0].connector, "monitor-1");
        assert!(capture.is_healthy());
        assert!(states.lock().unwrap()[0].lock().unwrap().stopped);
        assert!(states.lock().unwrap()[1].lock().unwrap().healthy);
        assert_eq!(capture.stop().unwrap().len(), 1);
    }

    #[test]
    fn one_pipeline_teardown_does_not_invalidate_sibling_state() {
        let factory = FakeFactory {
            start_outcomes: VecDeque::from([false, true]),
            ..Default::default()
        };
        let states = factory.states.clone();
        let mut capture = PortalVideoCapture::spawn(
            two_stream_ops(),
            Store::default(),
            Geometry(vec![monitor()]),
            factory,
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();

        let streams = capture.start(directory.path(), true).unwrap();

        assert_eq!(streams.len(), 1);
        assert_eq!(streams[0].connector, "DP-1");
        assert!(states.lock().unwrap()[0].lock().unwrap().healthy);
        assert!(states.lock().unwrap()[1].lock().unwrap().stopped);
        assert!(capture.is_healthy());
        assert_eq!(capture.stop().unwrap().len(), 1);
    }

    #[test]
    fn all_pipeline_start_failures_return_error() {
        let factory = FakeFactory {
            start_outcomes: VecDeque::from([true, true]),
            ..Default::default()
        };
        let states = factory.states.clone();
        let mut capture = PortalVideoCapture::spawn(
            two_stream_ops(),
            Store::default(),
            Geometry(vec![monitor()]),
            factory,
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();

        assert!(capture.start(directory.path(), true).is_err());
        assert!(
            states
                .lock()
                .unwrap()
                .iter()
                .all(|state| state.lock().unwrap().stopped)
        );
        assert!(!capture.is_healthy());
    }

    #[test]
    fn pipeline_construction_failure_closes_portal_session_once() {
        // tests/test_screencast.py::test_wayland_closes_pw_fd_on_spawn_failure_once
        // Rust's OwnedFd drop is RAII and is not observed here; this test covers
        // the associated portal-session cleanup trigger only.
        let calls = Arc::new(Mutex::new(vec![]));
        let ops = FakeOps {
            calls: calls.clone(),
            fail: None,
            token: None,
            streams: vec![PortalStream {
                index: 0,
                node_id: 10,
                position: Some((0, 0)),
                size: Some((1920, 1080)),
            }],
            opens: Arc::new(Mutex::new(0)),
            open_outcomes: VecDeque::new(),
            started: false,
        };
        let mut capture = PortalVideoCapture::spawn(
            ops,
            Store::default(),
            Geometry(vec![monitor()]),
            FakeFactory {
                fail: true,
                ..Default::default()
            },
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();
        assert!(capture.start(directory.path(), true).is_err());
        assert_eq!(
            calls
                .lock()
                .unwrap()
                .iter()
                .filter(|call| **call == "close")
                .count(),
            1
        );
    }

    struct PanicGeometry;
    impl PortalGeometry for PanicGeometry {
        fn monitors(&mut self) -> Result<Vec<Monitor>, String> {
            panic!("worker died")
        }
    }
    #[test]
    fn worker_panic_is_a_disconnect_not_an_observer_unwind() {
        let calls = Arc::new(Mutex::new(vec![]));
        let ops = FakeOps {
            calls: calls.clone(),
            fail: None,
            token: None,
            streams: vec![],
            opens: Arc::new(Mutex::new(0)),
            open_outcomes: VecDeque::new(),
            started: false,
        };
        let mut capture =
            PortalVideoCapture::spawn(ops, Store::default(), PanicGeometry, FakeFactory::default())
                .unwrap();
        let error = capture.start(Path::new("/tmp"), true).unwrap_err();
        assert!(error.contains("disconnected"));
        assert!(!capture.is_healthy());
        assert_eq!(calls.lock().unwrap().last(), Some(&"close"));
    }

    #[test]
    fn start_rejects_an_already_active_capture() {
        let ops = FakeOps {
            calls: Arc::new(Mutex::new(vec![])),
            fail: None,
            token: None,
            streams: vec![PortalStream {
                index: 0,
                node_id: 10,
                position: Some((0, 0)),
                size: Some((1920, 1080)),
            }],
            opens: Arc::new(Mutex::new(0)),
            open_outcomes: VecDeque::new(),
            started: false,
        };
        let mut capture = PortalVideoCapture::spawn(
            ops,
            Store::default(),
            Geometry(vec![monitor()]),
            FakeFactory::default(),
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();
        capture.start(directory.path(), true).unwrap();
        assert!(
            capture
                .start(directory.path(), true)
                .unwrap_err()
                .contains("already active")
        );
        capture.stop().unwrap();
    }

    #[test]
    fn shutdown_stop_finalizes_streams_and_closes_the_portal_session() {
        let ops = two_stream_ops();
        let calls = ops.calls.clone();
        let mut capture = PortalVideoCapture::spawn(
            ops,
            Store::default(),
            Geometry(vec![monitor()]),
            FakeFactory::default(),
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();
        capture.start(directory.path(), true).unwrap();

        let stopped = capture.stop_for_shutdown().unwrap();

        assert_eq!(stopped.len(), 2);
        assert_eq!(calls.lock().unwrap().last(), Some(&"close"));
        assert!(!capture.is_healthy());
    }

    #[test]
    fn reconnect_strategy_controls_real_session_teardown_branch() {
        let calls = Arc::new(Mutex::new(vec![]));
        let opens = Arc::new(Mutex::new(0));
        let ops = FakeOps {
            calls: calls.clone(),
            fail: None,
            token: None,
            streams: vec![PortalStream {
                index: 0,
                node_id: 10,
                position: Some((0, 0)),
                size: Some((1920, 1080)),
            }],
            opens: opens.clone(),
            open_outcomes: VecDeque::new(),
            started: false,
        };
        let mut capture = PortalVideoCapture::spawn_with_strategy(
            ops,
            Store::default(),
            Geometry(vec![monitor()]),
            FakeFactory::default(),
            ReconnectStrategy::ReusePortalSession,
            CancellationToken::new(),
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();
        capture.start(directory.path(), true).unwrap();
        capture.stop().unwrap();
        capture.start(directory.path(), true).unwrap();
        assert_eq!(
            calls
                .lock()
                .unwrap()
                .iter()
                .filter(|call| **call == "create")
                .count(),
            1
        );
        assert_eq!(
            calls
                .lock()
                .unwrap()
                .iter()
                .filter(|call| **call == "close")
                .count(),
            0
        );
        assert_eq!(*opens.lock().unwrap(), 2);
        capture.stop().unwrap();
    }

    #[test]
    fn declined_portal_reports_portal_declined_failure_kind() {
        let dir = tempfile::tempdir().unwrap();
        let ops = FakeOps {
            calls: Arc::new(Mutex::new(Vec::new())),
            fail: Some("declined"),
            token: None,
            streams: vec![],
            opens: Arc::new(Mutex::new(0)),
            open_outcomes: VecDeque::new(),
            started: false,
        };
        let mut capture = PortalVideoCapture::spawn(
            ops,
            Store(Arc::new(Mutex::new(None))),
            Geometry(vec![]),
            FakeFactory::default(),
        )
        .unwrap();
        assert!(capture.start(dir.path(), true).is_err());
        assert_eq!(
            capture.last_start_failure_kind(),
            Some(ScreenStartFailureKind::PortalDeclined)
        );
    }
}
