// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Capture-loop policy, independent of desktop and network backends.

use crate::{
    activity_prefs::ActivityPrefs,
    activity_source::{
        ActivityContinuation, ActivityFault, ActivityRuntime, CapabilityStatus, ForegroundProvider,
        NoForeground, PollInput, route_name,
    },
    activity_writer::ActivityWriter,
    capture_stats::{CaptureStats, compute_capture_stats},
    chunking::{DrainedChunk, HitGate},
    config::Config,
    desktop_session::SessionPresence,
    encoding::{AudioOutputPlan, audio_output_plan},
    pause_hold::{self, HeldPause, StartingPause},
    recovery::{
        CAPTURE_ZONE_FILENAME, CaptureZone, is_segment_sidecar, write_capture_zone,
        write_segment_metadata,
    },
    segment::{
        ZoneReading, ZoneSource, clamp_duration, finalize_segment_dir, segment_key, timestamp_parts,
    },
};
#[cfg(test)]
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const CAPTURE_STATS_REFRESH_INTERVAL: f64 = 60.0;

fn wall_millis(wall_seconds: f64) -> u64 {
    (wall_seconds.max(0.0) * 1000.0) as u64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Idle,
    Screencast,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoStream {
    pub connector: String,
    pub position: String,
    pub file_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoppedStream {
    pub node_id: u32,
    pub connector: String,
    pub position: String,
    pub file_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenStartFailureKind {
    /// One or more GStreamer elements needed for screen intake are absent on this
    /// computer. Deterministic and owner-actionable on the first attempt.
    MissingElements {
        elements: Vec<String>,
        pipewire: bool,
    },
    /// Desktop screen sharing was cancelled or declined.
    PortalDeclined,
    /// Screen intake failed to start for another reason (refused stream, portal
    /// or compositor error, X11 display error, or pipeline start failure).
    StartFailed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenStartFailure {
    pub kind: ScreenStartFailureKind,
    /// Consecutive start failures since the last successful start or reset.
    pub consecutive_failures: u32,
}

impl ScreenStartFailure {
    /// Missing GStreamer elements and a declined Wayland screen-sharing prompt
    /// are owner-actionable on attempt 1 (declined stops background re-prompts
    /// until the owner explicitly retries). Other transient start failures get
    /// one quiet automatic retry first and need attention from attempt 2.
    #[must_use]
    pub fn needs_attention(&self) -> bool {
        match self.kind {
            ScreenStartFailureKind::MissingElements { .. }
            | ScreenStartFailureKind::PortalDeclined => self.consecutive_failures >= 1,
            ScreenStartFailureKind::StartFailed => self.consecutive_failures >= 2,
        }
    }

    /// First non-missing-component failure with an automatic retry pending.
    #[must_use]
    pub fn retrying(&self) -> bool {
        self.consecutive_failures > 0 && !self.needs_attention()
    }
}

pub trait VideoCapture {
    fn start(&mut self, directory: &Path, draw_cursor: bool) -> Result<Vec<VideoStream>, String>;
    fn stop(&mut self) -> Result<Vec<StoppedStream>, String>;
    fn stop_for_shutdown(&mut self) -> Result<Vec<StoppedStream>, String> {
        self.stop()
    }
    fn is_healthy(&self) -> bool;
    /// Lets go of the backend while desktop capture is off; the next start opens
    /// it again.
    fn release(&mut self) {}
    /// Structured reason for the latest `start` failure, when known.
    fn last_start_failure_kind(&self) -> Option<ScreenStartFailureKind> {
        None
    }
}
pub trait AudioCapture {
    /// Must be a nonblocking drain; device probing belongs to the backend worker.
    fn drain(&mut self) -> DrainedChunk;
    fn audio_available(&self) -> bool;
    fn fatal_error(&self) -> Option<String>;
    fn stop(&mut self);
    fn finish(&mut self) -> DrainedChunk {
        let chunk = self.drain();
        self.stop();
        chunk
    }
    #[cfg(feature = "glow")]
    fn stop_for_glow(&mut self) -> bool {
        false
    }
    /// Opens the audio stream if it is not open yet. Called as capture starts.
    fn ensure_started(&mut self) -> Result<(), String> {
        Ok(())
    }
    /// Closes the audio stream while desktop capture is off.
    fn release(&mut self) {}
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActivityState {
    pub screen_locked: bool,
    pub power_save: bool,
    pub user_idle: bool,
    pub power_unreadable: bool,
    /// Whether capture has a live desktop session to follow. Anything but `Live`
    /// captures nothing at all, screen or audio, until one is back.
    pub session: SessionPresence,
    /// Changes whenever the followed session changes; a change closes the segment.
    pub session_epoch: u64,
    /// True only after an idle backend has reported a real sample. A cold bind is not active.
    pub idle_observed: bool,
}
pub trait ActivityProbe {
    fn probe(&mut self) -> Result<ActivityState, String>;
    fn presence_sampled(&self) -> bool {
        true
    }

    fn activity_facts(&self) -> crate::activity::ActivityFacts {
        crate::activity::ActivityFacts::default()
    }

    fn current_session_epoch(&self) -> u64 {
        self.activity_facts().session_epoch
    }
}
pub trait MuteProbe {
    fn probe_muted(&mut self) -> Result<bool, String>;
}
pub trait AudioWriter {
    fn write(
        &mut self,
        frames: &[f32],
        plan: &AudioOutputPlan,
        directory: &Path,
    ) -> Result<(), String>;
}
pub trait Clock {
    fn wall_seconds(&self) -> f64;
    fn monotonic_seconds(&self) -> f64;
}
pub trait CaptureStatsSource {
    /// Returns a cached value without performing filesystem work on the tick thread.
    fn snapshot(&mut self, root: &Path, today: &str) -> CaptureStats;
}
pub struct BackgroundCaptureStats {
    requests: std::sync::mpsc::SyncSender<(PathBuf, String)>,
    results: std::sync::mpsc::Receiver<CaptureStats>,
    latest: CaptureStats,
}
impl BackgroundCaptureStats {
    pub fn new() -> Self {
        let (request_tx, request_rx) = std::sync::mpsc::sync_channel::<(PathBuf, String)>(1);
        let (result_tx, result_rx) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            while let Ok((root, today)) = request_rx.recv() {
                let _ = result_tx.send(compute_capture_stats(&root, &today));
            }
        });
        Self {
            requests: request_tx,
            results: result_rx,
            latest: CaptureStats {
                captures_today: 0,
                total_size_mb: 0,
            },
        }
    }
}
impl Default for BackgroundCaptureStats {
    fn default() -> Self {
        Self::new()
    }
}
impl CaptureStatsSource for BackgroundCaptureStats {
    fn snapshot(&mut self, root: &Path, today: &str) -> CaptureStats {
        if let Ok(value) = self.results.try_recv() {
            self.latest = value;
        }
        let _ = self
            .requests
            .try_send((root.to_path_buf(), today.to_owned()));
        CaptureStats {
            captures_today: self.latest.captures_today,
            total_size_mb: self.latest.total_size_mb,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentCompletedEvent {
    pub key: String,
    pub origin: &'static str,
}
pub trait EventSink {
    fn segment_completed(&mut self, event: SegmentCompletedEvent);
}
#[derive(Clone, Debug, PartialEq)]
pub struct StateSnapshot {
    pub mode: Mode,
    pub paused: bool,
    // `segment_open` is the legacy boolean; desktop readers use `segment_start_mono` as the
    // authoritative active-segment fact. Publishers must keep the pair consistent.
    pub segment_open: bool,
    pub captures_today: u64,
    pub total_size_mb: u64,
    // Additive desktop-surface anchors. Countdowns are derived when read, never stored.
    pub pause_until: Option<f64>,
    pub segment_start_mono: Option<f64>,
    pub process_start_mono: f64,
    pub session: SessionPresence,
    /// Paused, while desktop activity keeps going because the owner kept it on
    /// through the pause.
    pub activity_through_pause: bool,
    /// Nobody is at this desktop: its screen is locked, or this owner's session
    /// is not the live one in front of the seat. Browser reads hold here.
    pub away: bool,
    /// True on the initial startup snapshot while `Observer::initialize` is still
    /// running its first screen-start attempt.
    pub screen_starting: bool,
    /// Present while screen intake failed to start and has not succeeded since.
    pub screen_start_failure: Option<ScreenStartFailure>,
    /// Incremented after each explicit owner retry attempt completes.
    pub screen_retry_seq: u64,
    /// True only when at least one audio input is available.
    pub audio_available: bool,
    /// Technical diagnostic when a live desktop session has no screen-lock
    /// signal, fresh and without a timed-out lookup. `None` otherwise.
    pub screen_lock_unseen: Option<String>,
}
pub trait StateSink {
    fn publish(&mut self, snapshot: StateSnapshot);
}
pub struct WatchStateSink {
    sender: tokio::sync::watch::Sender<StateSnapshot>,
}
impl WatchStateSink {
    pub fn channel(initial: StateSnapshot) -> (Self, tokio::sync::watch::Receiver<StateSnapshot>) {
        let (sender, receiver) = tokio::sync::watch::channel(initial);
        (Self { sender }, receiver)
    }
}
impl StateSink for WatchStateSink {
    fn publish(&mut self, snapshot: StateSnapshot) {
        self.sender.send_replace(snapshot);
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum ObserverError {
    VideoStart(String),
    VideoStop(String),
    AudioWrite(String),
    Io(String),
    AudioFatal(String),
}
impl From<io::Error> for ObserverError {
    fn from(e: io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

pub struct Backends<V, A, P, M, W, E, C, Q, N> {
    pub video: V,
    pub audio: A,
    pub activity: P,
    pub mute: M,
    pub writer: W,
    pub events: E,
    pub clock: C,
    pub stats: Q,
    pub states: N,
}

pub struct ObserverState {
    pub mode: Mode,
    pub paused: bool,
    pub pause_until: Option<f64>,
    // The owner's deadline on the wall clock. A suspend stops the monotonic clock,
    // so a timed pause also ends once wall time reaches the deadline.
    pub pause_until_wall: Option<f64>,
    pub segment_dir: Option<PathBuf>,
    pub segment_start_wall: f64,
    pub segment_start_mono: f64,
    // Process uptime for tray/GetStats. The observe/status uptime remains segment elapsed.
    pub process_start_mono: f64,
    pub segment_is_muted: bool,
    pub cached_is_muted: bool,
    pub cached_is_active: bool,
    pub cached_activity: ActivityState,
    pub current_streams: Vec<VideoStream>,
    // Survives stop_video: the watchdog must not look like "video never started".
    pub video_started: bool,
    pub hit_gate: HitGate,
    pub frames: Vec<f32>,
    checkpoint: crate::audio::checkpoint::Checkpoint,
    checkpoint_failed: bool,
    // A video segment has one audio timeline. Fill gaps only when Audio
    // resumes inside it, excluding that silence from the intake counter.
    audio_padding: usize,
    audio_resuming: bool,
    audio_start_pending: bool,
    resumed_mute: Option<bool>,
    pub capture_stats: CaptureStats,
    pub last_stats_refresh: f64,
    /// The session epoch the open segment was started under.
    pub segment_session_epoch: u64,
    /// Set while capture waits for a session, so the first live tick discards the
    /// sound gathered before the session came back.
    pub waited_for_session: bool,
    /// Until this monotonic time, a video start that fails right after a session
    /// change takes in sound only and retries, rather than stopping the app.
    pub session_settle_until: f64,
    /// Until this monotonic time, video that died on its own is not restarted, so
    /// the restart waits for a fresh reading of the lock.
    pub video_retry_after: f64,
    /// Screen-share starts that have failed in a row; each waits longer.
    pub video_start_failures: u32,
    /// Latest diagnosed screen-start failure, cleared on successful start or switch off.
    pub screen_start_failure: Option<ScreenStartFailure>,
    /// Sequence number bumped after each explicit owner retry completes.
    pub screen_retry_seq: u64,
    /// Set when the owner dismissed/declined the portal screen-share prompt;
    /// suppresses background video start retries until explicit owner retry or
    /// toggling desktop capture.
    pub portal_declined_awaiting_owner: bool,
    /// The owner just turned the screen on and its first start is in flight.
    pub screen_starting: bool,
    /// The main pause is holding desktop activity, and the desktop readers know it.
    #[cfg(feature = "glow")]
    pub(crate) glow_held: bool,
    pub activity_held: bool,
    /// Screen and audio are paused while desktop activity keeps going on its own,
    /// because the owner chose to keep activity on through the pause.
    pub activity_alone: bool,
    /// Kept audio for the open segment, counted once the segment finishes.
    pub pending_audio_seconds: u64,
    /// Screen time for the open segment. One span, however many displays.
    pub pending_screen_seconds: u64,
    /// When the screen stream opened, on the monotonic clock.
    pub screen_open_mono: Option<f64>,
    /// Technical diagnostic when the live session has no screen-lock signal.
    pub screen_lock_unseen: Option<String>,
}

pub struct Observer<V, A, P, M, W, E, C, Q, N> {
    pub config: Config,
    pub state: ObserverState,
    pub backends: Backends<V, A, P, M, W, E, C, Q, N>,
    zone: Box<dyn ZoneSource>,
    activity: Option<ActivityRuntime>,
    foreground: Box<dyn ForegroundProvider>,
}

impl<V, A, P, M, W, E, C, Q, N> Observer<V, A, P, M, W, E, C, Q, N>
where
    V: VideoCapture,
    A: AudioCapture,
    P: ActivityProbe,
    M: MuteProbe,
    W: AudioWriter,
    E: EventSink,
    C: Clock,
    Q: CaptureStatsSource,
    N: StateSink,
{
    /// Build reading the held pause itself. The app reads it once up front
    /// instead, so its first published state agrees (`with_starting_pause`).
    #[cfg(test)]
    pub(crate) fn new(
        config: Config,
        backends: Backends<V, A, P, M, W, E, C, Q, N>,
        zone: Box<dyn ZoneSource>,
    ) -> Self {
        let starting = StartingPause::read(
            &config,
            backends.clock.wall_seconds(),
            backends.clock.monotonic_seconds(),
        );
        Self::with_starting_pause(config, backends, zone, starting)
    }

    /// Build with a starting pause already read, so the first published state
    /// and the observer agree on it.
    pub(crate) fn with_starting_pause(
        config: Config,
        backends: Backends<V, A, P, M, W, E, C, Q, N>,
        zone: Box<dyn ZoneSource>,
        starting: StartingPause,
    ) -> Self {
        let wall = backends.clock.wall_seconds();
        let mono = backends.clock.monotonic_seconds();
        Self {
            config,
            backends,
            zone,
            activity: None,
            foreground: Box::new(NoForeground),
            state: ObserverState {
                mode: Mode::Idle,
                paused: starting.paused,
                pause_until: starting.until_mono,
                pause_until_wall: starting.until_wall,
                segment_dir: None,
                segment_start_wall: wall,
                segment_start_mono: mono,
                process_start_mono: mono,
                segment_is_muted: false,
                cached_is_muted: false,
                cached_is_active: false,
                cached_activity: ActivityState::default(),
                current_streams: vec![],
                video_started: false,
                hit_gate: HitGate::default(),
                frames: vec![],
                checkpoint: Default::default(),
                checkpoint_failed: false,
                audio_padding: 0,
                audio_resuming: false,
                audio_start_pending: false,
                resumed_mute: None,
                capture_stats: CaptureStats {
                    captures_today: 0,
                    total_size_mb: 0,
                },
                last_stats_refresh: -CAPTURE_STATS_REFRESH_INTERVAL,
                segment_session_epoch: 0,
                waited_for_session: false,
                session_settle_until: f64::NEG_INFINITY,
                video_retry_after: f64::NEG_INFINITY,
                video_start_failures: 0,
                screen_start_failure: None,
                screen_retry_seq: 0,
                portal_declined_awaiting_owner: false,
                screen_starting: false,
                #[cfg(feature = "glow")]
                glow_held: false,
                activity_held: starting.paused,
                activity_alone: false,
                pending_audio_seconds: 0,
                pending_screen_seconds: 0,
                screen_open_mono: None,
                screen_lock_unseen: None,
            },
        }
    }

    pub(crate) fn install_activity(
        &mut self,
        prefs: std::sync::Arc<ActivityPrefs>,
        fault: std::sync::Arc<ActivityFault>,
        capability: std::sync::Arc<std::sync::Mutex<CapabilityStatus>>,
        foreground: Box<dyn ForegroundProvider>,
    ) {
        self.foreground = foreground;
        self.foreground.bind_prefs(std::sync::Arc::clone(&prefs));
        self.activity = Some(ActivityRuntime {
            prefs,
            sampler: crate::activity_source::ActivitySampler::new(),
            writer: None,
            fault,
            capability,
        });
    }

    pub fn initialize(&mut self) -> Result<(), ObserverError> {
        let now_ms = wall_millis(self.backends.clock.wall_seconds());
        self.set_activity_hold(self.activity_paused(), now_ms);
        let target = self
            .probe_status()
            .unwrap_or(if self.config.desktop_capture {
                Mode::Screencast
            } else {
                Mode::Idle
            });
        self.state.segment_is_muted = self.state.cached_is_muted;
        self.state.cached_is_active = target == Mode::Screencast;
        self.state.mode = target;
        if self.config.activity_only {
            // As for screen and sound: with no session in front at startup, there
            // is nothing to close and nothing to take in, so no segment opens
            // until a session is in front.
            if self.session_live() {
                self.note_activity();
                self.ensure_activity_segment()?;
                let _ = self.persist_activity();
            } else {
                self.state.mode = Mode::Idle;
            }
            self.publish();
            return Ok(());
        }
        if !self.state.paused && self.session_live() {
            match self.start_capture(target) {
                Err(ObserverError::VideoStart(error)) => self.note_video_start_failure(&error),
                other => other?,
            }
        } else if !self.session_live() {
            self.state.mode = Mode::Idle;
        }
        self.publish();
        Ok(())
    }

    /// The owner's pause. `seconds == 0` is "until I resume". It is recorded so a
    /// restart keeps it.
    pub fn pause(&mut self, seconds: u64) -> bool {
        let now_ms = wall_millis(self.backends.clock.wall_seconds());
        self.state.paused = true;
        self.state.pause_until =
            (seconds > 0).then(|| self.backends.clock.monotonic_seconds() + seconds as f64);
        self.state.pause_until_wall =
            (seconds > 0).then(|| self.backends.clock.wall_seconds() + seconds as f64);
        let held = match self.state.pause_until_wall {
            Some(deadline) => HeldPause::Until(deadline),
            None => HeldPause::UntilResumed,
        };
        // Desktop activity pauses with screen and audio, at this instant, unless the
        // owner chose to keep it on through the pause.
        self.sync_activity_hold(now_ms);
        let saved = pause_hold::save(&self.config.state_dir(), held).inspect_err(|error| {
            tracing::warn!(%error, "Could not record the pause; it holds until this app stops");
        });
        let _ = self.persist_activity();
        // Do not wait for a tick: Resume can be next in the command queue.
        let closed = if !self.config.activity_only && !self.state.activity_alone {
            self.finish_audio();
            let result = self.end_media_for_pause();
            if result.is_ok() {
                self.state.activity_alone = !self.state.activity_held;
            }
            result
        } else {
            Ok(())
        };
        self.backends.video.release();
        if let Err(error) = &closed {
            tracing::error!(?error, "Could not finish media at pause");
        }
        self.publish();
        saved.is_ok() && closed.is_ok()
    }
    /// Ends the owner's pause. The next tick starts a fresh input.
    pub fn resume(&mut self) -> bool {
        if self.state.paused
            && !self.config.activity_only
            && !self.state.activity_alone
            && self.state.segment_dir.is_some()
            && self.end_media_for_pause().is_err()
        {
            return false;
        }
        if let Err(error) = pause_hold::clear(&self.config.state_dir()) {
            tracing::warn!(%error, "Could not remove the recorded pause");
            return false;
        }
        self.state.paused = false;
        self.state.pause_until = None;
        self.state.pause_until_wall = None;
        if !self.state.portal_declined_awaiting_owner {
            self.state.video_retry_after = f64::NEG_INFINITY;
        }
        let now_ms = wall_millis(self.backends.clock.wall_seconds());
        self.sync_activity_hold(now_ms);
        self.publish();
        true
    }

    /// Owner asked to try starting screen intake again right away instead of
    /// waiting out exponential backoff, or to retry saving desktop activity /
    /// re-probing an unreachable desktop session.
    pub fn retry_screen(&mut self) -> Result<(), ObserverError> {
        self.state.portal_declined_awaiting_owner = false;
        self.state.video_retry_after = f64::NEG_INFINITY;
        if self
            .activity
            .as_ref()
            .is_some_and(|activity| activity.fault.token().is_some())
        {
            let _ = self.persist_activity();
        }
        let result = if !self.state.paused
            && (!self.session_live()
                || (!self.config.activity_only && self.state.mode == Mode::Idle))
        {
            self.tick()
        } else {
            Ok(())
        };
        self.state.screen_retry_seq = self.state.screen_retry_seq.wrapping_add(1);
        self.publish();
        result
    }

    /// The main pause holds desktop activity, unless the owner chose to keep
    /// activity on through it.
    fn activity_paused(&self) -> bool {
        #[cfg(feature = "glow")]
        if self.state.glow_held {
            return true;
        }
        !self.config.desktop_capture
            || self.state.paused
                && !self
                    .activity
                    .as_ref()
                    .is_some_and(|activity| activity.prefs.runs_through_pause())
    }

    fn sync_activity_hold(&mut self, at_ms: u64) {
        let held = self.activity_paused();
        if held != self.state.activity_held {
            self.set_activity_hold(held, at_ms);
        }
    }

    fn set_activity_hold(&mut self, held: bool, at_ms: u64) {
        self.state.activity_held = held;
        if !held {
            self.foreground.set_paused(false);
            return;
        }
        if let Some(activity) = self.activity.as_ref() {
            activity.prefs.bump_generation();
        }
        // Seal at this instant. The next tick must not extend the interval, and it
        // must not ask the desktop what is in front.
        self.foreground.set_reading(false);
        self.foreground.set_paused(true);
        if let Some(activity) = self.activity.as_mut() {
            let cutoff = activity
                .prefs
                .take_policy_boundary_before(at_ms)
                .unwrap_or(at_ms);
            activity.sampler.seal(cutoff);
        }
    }

    pub fn tick(&mut self) -> Result<(), ObserverError> {
        let now = self.backends.clock.monotonic_seconds();
        // Reference order: stats refresh precedes auto-resume and the paused branch.
        if now - self.state.last_stats_refresh >= CAPTURE_STATS_REFRESH_INTERVAL {
            self.state.last_stats_refresh = now;
            self.refresh_stats();
        }
        if self.state.paused
            && (self
                .state
                .pause_until
                .is_some_and(|deadline| now >= deadline)
                || self
                    .state
                    .pause_until_wall
                    .is_some_and(|deadline| self.backends.clock.wall_seconds() >= deadline))
        {
            self.resume();
        }
        self.sync_activity_hold(wall_millis(self.backends.clock.wall_seconds()));
        #[cfg(feature = "glow")]
        if self.state.glow_held {
            self.publish();
            return Ok(());
        }
        if self.config.activity_only {
            return self.tick_activity_only();
        }
        if self.state.paused {
            if !self.state.activity_held {
                return self.tick_activity_through_pause();
            }
            self.finish_paused_segment()?;
            self.state.activity_alone = false;
            let _ = self.backends.audio.drain();
            // Nothing is taken in, but whether anyone is here still reaches the
            // browser intake, which an owner can keep reading through a pause.
            match self.backends.activity.probe() {
                Ok(activity) => self.take_activity(activity),
                Err(_) => self.state.screen_lock_unseen = None,
            }
            self.publish();
            return Ok(());
        }
        if self.state.activity_alone {
            self.end_activity_alone()?;
        }
        if self.state.segment_dir.is_none() {
            // Deliberate reference parity: resume-reopen ticks do not drain audio.
            let mut target = self.probe_status().unwrap_or(self.state.mode);
            if !self.session_live() {
                self.wait_for_session()?;
                return Ok(());
            }
            if target == Mode::Screencast && self.state.portal_declined_awaiting_owner {
                target = Mode::Idle;
            }
            if std::mem::take(&mut self.state.waited_for_session) {
                // Sound gathered while no session was live never goes into a segment.
                let _ = self.backends.audio.drain();
            }
            self.state.segment_is_muted = self.state.cached_is_muted;
            self.state.mode = target;
            self.note_activity();
            match self.start_capture(target) {
                Err(ObserverError::VideoStart(error)) => {
                    // Deliberate reference parity: failed resume start leaves its first .incomplete potentially orphaned for recovery.
                    self.note_video_start_failure(&error);
                    self.start_segment()?;
                }
                Err(error) => return Err(error),
                Ok(()) => {}
            }
            let _ = self.persist_activity();
            self.publish();
            return Ok(());
        }
        let mut target = self.probe_status().unwrap_or(self.state.mode);
        if !self.session_live() {
            // The session in front of the seat stopped being this owner's: keep what
            // was taken in while it was, then take in nothing until one is back.
            self.wait_for_session()?;
            return Ok(());
        }
        if self.state.mode == Mode::Screencast && !self.backends.video.is_healthy() {
            self.stop_video()?;
            self.state.mode = Mode::Idle;
            // A desktop ends its screen stream as it locks or logs out, and can say so
            // before it reports the lock. Restarting on this tick's reading would ask
            // a locking desktop for the screen and block on its answer.
            self.state.video_retry_after =
                self.backends.clock.monotonic_seconds() + VIDEO_RETRY_SECONDS;
            tracing::info!("screen stream ended; restarting it after a fresh lock check");
        }
        if target == Mode::Screencast
            && (self.state.portal_declined_awaiting_owner
                || self.backends.clock.monotonic_seconds() < self.state.video_retry_after)
        {
            target = Mode::Idle;
        }
        self.note_activity();
        let _ = self.persist_activity();
        let mode_changed = target != self.state.mode;
        let screen_transition =
            mode_changed && (self.state.mode == Mode::Screencast || target == Mode::Screencast);
        // A pause and resume can both arrive between ticks. Only start
        // after this tick's pause and live-session checks have succeeded.
        if self.config.audio_capture && std::mem::take(&mut self.state.audio_start_pending) {
            let elapsed = (self.backends.clock.monotonic_seconds() - self.state.segment_start_mono)
                .clamp(0.0, self.config.segment_interval as f64);
            let offset = (elapsed * f64::from(crate::chunking::SAMPLE_RATE)) as usize * 2;
            if offset > self.state.frames.len() {
                self.state.audio_padding += offset - self.state.frames.len();
                self.state.frames.resize(offset, 0.0);
            }
            self.state.audio_resuming = true;
            if let Err(error) = self.backends.audio.ensure_started() {
                tracing::warn!(%error, "audio did not start");
            }
        }
        let mute_transition = self.config.audio_capture
            && !self.state.audio_resuming
            && self.state.cached_is_muted
                != self
                    .state
                    .resumed_mute
                    .unwrap_or(self.state.segment_is_muted);
        let session_transition =
            self.state.cached_activity.session_epoch != self.state.segment_session_epoch;
        if self.config.audio_capture {
            let chunk = self.backends.audio.drain();
            if self.state.audio_resuming && !chunk.interleaved().is_empty() {
                // One file plan per segment. Keep the plan of any audio
                // already taken in and track later mute transitions separately.
                if self.state.frames.len() == self.state.audio_padding {
                    self.state.segment_is_muted = self.state.cached_is_muted;
                }
                self.state.resumed_mute = Some(self.state.cached_is_muted);
                self.state.audio_resuming = false;
            }
            self.append_audio(&chunk);
            self.save_audio();
            self.state.hit_gate.observe(&chunk);
        }
        let elapsed = now - self.state.segment_start_mono;
        if elapsed >= self.config.segment_interval as f64
            || screen_transition
            || mute_transition
            || session_transition
        {
            match self.handle_boundary(target) {
                Err(ObserverError::VideoStart(error))
                    if self.backends.video.last_start_failure_kind()
                        == Some(ScreenStartFailureKind::PortalDeclined) =>
                {
                    self.note_video_start_failure(&error);
                }
                Err(ObserverError::VideoStart(error)) if now < self.state.session_settle_until => {
                    // A desktop that just came to the front can refuse the first start;
                    // keep the segment open for sound and retry on the next tick.
                    tracing::warn!(%error, "video did not start right after a session change; retrying");
                }
                Err(ObserverError::VideoStart(error)) => self.note_video_start_failure(&error),
                other => other?,
            }
        }
        self.publish();
        Ok(())
    }

    pub fn handle_boundary(&mut self, target: Mode) -> Result<(), ObserverError> {
        let end_ms = wall_millis(self.backends.clock.wall_seconds());
        let generation = self
            .activity
            .as_ref()
            .map(|activity| activity.prefs.generation());
        let continued: ActivityContinuation = self
            .activity
            .as_ref()
            .map(|activity| {
                activity
                    .sampler
                    .continuation_for_generation(activity.prefs.generation())
            })
            .unwrap_or_default();
        if self.state.mode == Mode::Screencast && !self.config.activity_only {
            self.stop_video()?;
        }
        self.save_audio();
        self.finalize_segment_at(end_ms)?;
        self.state.segment_is_muted = self.state.cached_is_muted;
        self.state.mode = target;
        let started = self.start_capture(target);
        if self.state.segment_dir.is_some()
            && let Some(activity) = self.activity.as_mut()
            && generation == Some(activity.prefs.generation())
        {
            activity.sampler.resume_continuation(continued, end_ms);
        }
        started
    }

    pub fn shutdown(&mut self) -> Result<(), ObserverError> {
        self.stop_activity_intake();
        self.finish_audio();
        let video = if self.state.mode == Mode::Screencast && !self.config.activity_only {
            self.close_screen_span();
            let result = self
                .backends
                .video
                .stop_for_shutdown()
                .map_err(ObserverError::VideoStop);
            self.state.current_streams.clear();
            result.map(|_| ())
        } else {
            Ok(())
        };
        if !self.config.activity_only {
            self.save_audio();
        }
        video?;
        let activity_result = self.finalize_segment();
        self.backends.audio.stop();
        self.publish();
        if let Some(error) = self.backends.audio.fatal_error() {
            return Err(ObserverError::AudioFatal(error));
        }
        activity_result
    }

    pub fn stop_activity_intake(&mut self) {
        let now_ms = wall_millis(self.backends.clock.wall_seconds());
        if let Some(activity) = self.activity.as_mut() {
            activity.prefs.stop_intake_at(now_ms);
            let cutoff = activity
                .prefs
                .take_policy_boundary_before(now_ms)
                .unwrap_or(now_ms);
            activity.sampler.seal(cutoff);
        }
        self.foreground.set_reading(false);
        self.foreground.set_paused(true);
    }

    /// A session of the owner's is in front and desktop capture is on: the only
    /// time screen, audio and desktop activity are taken in.
    fn session_live(&self) -> bool {
        (self.config.desktop_capture || (self.config.audio_capture && !self.config.activity_only))
            && self.session_in_front()
    }

    fn session_in_front(&self) -> bool {
        self.state.cached_activity.session.is_live()
    }

    pub fn set_desktop_capture(&mut self, enabled: bool) -> Result<(), ObserverError> {
        self.set_inputs(enabled, enabled)
    }

    /// Change the two inputs independently, retaining any granted screen session.
    pub fn set_inputs(&mut self, screen: bool, audio: bool) -> Result<(), ObserverError> {
        let screen_changed = self.config.desktop_capture != screen;
        if !screen_changed && self.config.audio_capture == audio {
            return Ok(());
        }
        if self.config.audio_capture && (!audio || screen_changed) {
            self.finish_audio();
        }
        self.config.desktop_capture = screen;
        self.config.audio_capture = audio;
        self.sync_activity_hold(wall_millis(self.backends.clock.wall_seconds()));
        if screen_changed {
            self.state.video_start_failures = 0;
            self.state.screen_start_failure = None;
            self.state.portal_declined_awaiting_owner = false;
            self.state.video_retry_after = f64::NEG_INFINITY;
        }

        // A segment boundary would tear down the owner's granted portal
        // session. Keep the video and activity timelines intact.
        if !screen_changed && screen {
            self.save_audio();
            self.state.audio_start_pending =
                audio && !self.config.activity_only && self.state.segment_dir.is_some();
            // Audio starts now too, not at the next tick.
            if self.state.audio_start_pending && !self.state.paused {
                return self.tick();
            }
            self.publish();
            return Ok(());
        }
        // Turning the screen on starts it now, as a launch or a retry does,
        // and says so while it starts, rather than reading idle until the
        // next tick. Audio alone starts now as well.
        let live = !self.state.paused && !self.config.activity_only;
        let starting = screen && live;
        self.state.screen_starting = starting;
        let mut result = self.wait_for_session();
        self.state.activity_alone = false;
        if !screen {
            self.backends.video.release();
        }
        if starting {
            if result.is_ok() {
                result = self.tick();
            }
            self.state.screen_starting = false;
            self.publish();
        } else if audio && live && result.is_ok() {
            result = self.tick();
        }
        result
    }

    /// No live session: close any open segment with what it already holds, discard
    /// audio as it arrives, and stay idle until a session is live again.
    #[cfg(feature = "glow")]
    pub(crate) fn glow_epoch(&mut self) -> Option<u64> {
        let a = self.backends.activity.probe().ok()?;
        let f = self.backends.activity.activity_facts();
        if !a.session.is_live()
            || a.screen_locked
            || a.power_save
            || f.bound.lock_signal().is_none()
            || f.session_epoch != a.session_epoch
            || f.sampled?.elapsed()
                > if self.state.glow_held {
                    std::time::Duration::from_secs(2)
                } else {
                    crate::activity::POLL_INTERVAL * 2
                }
        {
            return None;
        }
        Some(a.session_epoch)
    }

    /// Why glow can't open when nothing says whether the screen is locked, as
    /// technical text. `None` while that may only be for a moment: no fresh
    /// reading, or a lookup that ran out of time.
    #[cfg(feature = "glow")]
    pub(crate) fn glow_lock_unseen(&mut self) -> Option<String> {
        let a = self.backends.activity.probe().ok()?;
        let f = self.backends.activity.activity_facts();
        unseen_lock_report(a, &f)
    }

    #[cfg(feature = "glow")]
    pub(crate) fn hold_for_glow(&mut self) -> Result<bool, ObserverError> {
        crate::activity::watch_lock(true);
        self.state.glow_held = true;
        self.sync_activity_hold(wall_millis(self.backends.clock.wall_seconds()));
        self.wait_for_session()?;
        self.state.activity_alone = false;
        self.backends.video.release();
        Ok(self.backends.audio.stop_for_glow())
    }

    #[cfg(feature = "glow")]
    pub(crate) fn release_glow(&mut self) {
        crate::activity::watch_lock(false);
        self.state.glow_held = false;
        self.sync_activity_hold(wall_millis(self.backends.clock.wall_seconds()));
    }

    fn wait_for_session(&mut self) -> Result<(), ObserverError> {
        // Discard both the queued samples and any unmatched channel before
        // a failed close can send us to shutdown with an open segment.
        let _ = self.backends.audio.finish();
        // The segment open when the session left closes here, with desktop activity
        // up to that instant; so do intervals a pause carried past its segment.
        // Once nothing is open, the only rows left would repeat that no session is
        // in front, and writing them opened a segment of their own every few
        // seconds, so nothing is taken in until a session is back.
        if self.state.segment_dir.is_some()
            || self
                .activity
                .as_ref()
                .is_some_and(|activity| activity.sampler.has_open())
        {
            self.finish_paused_segment()?;
        }
        self.state.mode = Mode::Idle;
        self.state.cached_is_active = false;
        self.state.waited_for_session = true;
        if !self.state.portal_declined_awaiting_owner {
            self.state.video_retry_after = f64::NEG_INFINITY;
        }
        self.publish();
        Ok(())
    }

    fn finish_paused_segment(&mut self) -> Result<(), ObserverError> {
        self.note_activity();
        let _ = self.persist_activity();
        if self.state.segment_dir.is_none() {
            return Ok(());
        }
        if self.state.mode == Mode::Screencast && !self.config.activity_only {
            self.stop_video()?
        }
        if !self.config.activity_only {
            self.save_audio();
        }
        self.finalize_segment()
    }
    fn finish_audio(&mut self) {
        let tail = self.backends.audio.finish();
        if self.config.audio_capture
            && self.state.segment_dir.is_some()
            && !self.config.activity_only
            && !self.state.activity_alone
        {
            self.append_audio(&tail);
        }
    }

    fn append_audio(&mut self, chunk: &DrainedChunk) {
        // Before Pulse opens, the mute probe has no reading. Choose the
        // layout with the first samples, even if they arrive on close.
        if self.state.frames.len() == self.state.audio_padding
            && chunk.frames() > 0
            && let Some(muted) = chunk.muted
        {
            self.state.segment_is_muted = muted;
            if self.state.resumed_mute.is_some() {
                self.state.resumed_mute = Some(muted);
            }
        }
        self.state.frames.extend_from_slice(chunk.interleaved());
    }

    fn clear_audio(&mut self) {
        self.state.frames.clear();
        self.state.checkpoint = Default::default();
        self.state.audio_padding = 0;
        self.state.audio_resuming = false;
        self.state.audio_start_pending = false;
        self.state.resumed_mute = None;
        self.state.hit_gate = HitGate::default();
    }

    // Checkpoints are extra protection between closes. A full disk must
    // not end the recording. Keep the unsaved suffix in memory and still
    // try the smaller FLAC at close even when the PCM would not fit.
    fn save_audio(&mut self) {
        if self.state.frames.len() > self.state.audio_padding
            && let Some(dir) = self.state.segment_dir.as_deref()
        {
            let result =
                self.state
                    .checkpoint
                    .save(dir, &self.state.frames, self.state.segment_is_muted);
            if !self.state.checkpoint_failed
                && let Err(error) = &result
            {
                tracing::warn!(%error, "Could not checkpoint audio; retaining samples in memory");
            }
            self.state.checkpoint_failed = result.is_err();
        }
    }

    fn write_audio(&mut self) -> Result<(), ObserverError> {
        if self.state.frames.len() > self.state.audio_padding
            && let Some(directory) = self.state.segment_dir.as_deref()
        {
            self.backends
                .writer
                .write(
                    &self.state.frames,
                    &audio_output_plan(self.state.segment_is_muted),
                    directory,
                )
                .map_err(ObserverError::AudioWrite)?;
            let seconds = crate::source_intake::audio_seconds(
                self.state
                    .frames
                    .len()
                    .saturating_sub(self.state.audio_padding),
                crate::chunking::SAMPLE_RATE,
            );
            self.state.pending_audio_seconds =
                self.state.pending_audio_seconds.saturating_add(seconds);
        }
        Ok(())
    }
    fn start_capture(&mut self, target: Mode) -> Result<(), ObserverError> {
        // A segment that starts with audio has none to line up later.
        self.state.audio_start_pending = false;
        if self.config.audio_capture
            && let Err(error) = self.backends.audio.ensure_started()
        {
            tracing::warn!(%error, "audio did not start; the segment goes on without it");
        }
        let dir = self.start_segment()?;
        self.state.segment_session_epoch = self.state.cached_activity.session_epoch;
        if self.config.desktop_capture
            && target == Mode::Screencast
            && !self.state.cached_activity.screen_locked
            && !self.state.portal_declined_awaiting_owner
        {
            let streams = self
                .backends
                .video
                .start(&dir, self.config.draw_cursor)
                .map_err(ObserverError::VideoStart)?;
            if streams.is_empty() {
                return Err(ObserverError::VideoStart("no streams available".into()));
            }
            self.state.current_streams = streams;
            self.state.video_started = true;
            self.state.video_start_failures = 0;
            self.state.screen_start_failure = None;
            self.state.portal_declined_awaiting_owner = false;
            self.state.screen_open_mono = Some(self.backends.clock.monotonic_seconds());
        }
        Ok(())
    }

    /// Screen share didn't start: the portal refused, the owner dismissed its
    /// prompt, or no compositor is reachable yet. Sync and terminal capture run
    /// regardless, so the app stays up; portal refusal waits for an explicit
    /// owner retry instead of re-prompting in the background.
    fn note_video_start_failure(&mut self, error: &str) {
        self.state.video_start_failures = self.state.video_start_failures.saturating_add(1);
        let kind = self
            .backends
            .video
            .last_start_failure_kind()
            .unwrap_or(ScreenStartFailureKind::StartFailed);
        self.state.screen_start_failure = Some(ScreenStartFailure {
            kind: kind.clone(),
            consecutive_failures: self.state.video_start_failures,
        });
        if kind == ScreenStartFailureKind::PortalDeclined {
            tracing::warn!(%error, "screen share prompt declined; waiting for owner retry");
            self.state.portal_declined_awaiting_owner = true;
            self.state.video_retry_after = f64::INFINITY;
        } else {
            let doublings = self.state.video_start_failures.saturating_sub(1).min(16);
            let delay =
                (VIDEO_RETRY_SECONDS * f64::from(1u32 << doublings)).min(VIDEO_RETRY_MAX_SECONDS);
            tracing::warn!(%error, retry_seconds = delay, "screen share did not start; trying again later");
            self.state.video_retry_after = self.backends.clock.monotonic_seconds() + delay;
        }
        self.state.mode = Mode::Idle;
    }

    fn start_segment(&mut self) -> Result<PathBuf, ObserverError> {
        let wall = self.backends.clock.wall_seconds();
        let mono = self.backends.clock.monotonic_seconds();
        self.start_segment_at(wall, mono)
    }

    fn start_segment_at(&mut self, wall: f64, mono: f64) -> Result<PathBuf, ObserverError> {
        if let Some(ref dir) = self.state.segment_dir
            && (wall.floor() as i64) == (self.state.segment_start_wall.floor() as i64)
        {
            return Ok(dir.clone());
        }
        let reading = self.zone.read_zone(wall);
        let (date, time) = self.choose_stem(&reading);
        let dir = self
            .config
            .captures_dir()
            .join(date)
            .join(&self.config.stream)
            .join(format!("{time}.incomplete"));
        // Resume may fall back after video startup fails. Only this observer's
        // still-open segment can be reused; never adopt a directory from disk.
        if self.state.segment_dir.as_ref() == Some(&dir) {
            return Ok(dir);
        }
        fs::create_dir_all(dir.parent().expect("segment directory has a parent"))?;
        fs::create_dir(&dir)?;
        write_segment_metadata(&dir, wall);
        write_capture_zone(
            &dir,
            &CaptureZone {
                tz: reading.tz,
                utc_offset_seconds: reading.utc_offset_seconds,
            },
        );
        self.state.segment_start_wall = wall;
        self.state.segment_start_mono = mono;
        self.state.segment_dir = Some(dir.clone());
        self.state.video_started = false;
        self.state.screen_open_mono = None;
        self.state.pending_audio_seconds = 0;
        self.state.pending_screen_seconds = 0;
        Ok(dir)
    }
    fn choose_stem(&self, reading: &ZoneReading) -> (String, String) {
        let mut curr_day = reading.day.clone();
        let mut curr_hms = reading.hms.clone();
        loop {
            let dir = self
                .config
                .captures_dir()
                .join(&curr_day)
                .join(&self.config.stream);
            match fs::read_dir(&dir) {
                Ok(entries) => {
                    let mut taken = false;
                    for entry in entries {
                        let Ok(entry) = entry else {
                            tracing::warn!("could not list segment names; using the unbumped stem");
                            return (reading.day.clone(), reading.hms.clone());
                        };
                        let path = entry.path();
                        if self.state.segment_dir.as_ref() == Some(&path) {
                            continue;
                        }
                        if let Some(file_name) = path.file_name().and_then(|n| n.to_str())
                            && file_name.starts_with(&curr_hms)
                        {
                            taken = true;
                            break;
                        }
                    }
                    if !taken {
                        return (curr_day, curr_hms);
                    }
                }
                Err(err) if err.kind() == io::ErrorKind::NotFound => {
                    return (curr_day, curr_hms);
                }
                Err(_) => {
                    tracing::warn!("could not list segment names; using the unbumped stem");
                    return (reading.day.clone(), reading.hms.clone());
                }
            }

            let (next_day, next_hms) = bump_stem(&curr_day, &curr_hms);
            if next_day == curr_day && next_hms == curr_hms {
                return (curr_day, curr_hms);
            }
            curr_day = next_day;
            curr_hms = next_hms;
        }
    }
    fn finalize_segment(&mut self) -> Result<(), ObserverError> {
        let end_ms = wall_millis(self.backends.clock.wall_seconds());
        self.finalize_segment_at(end_ms)
    }

    fn finalize_segment_at(&mut self, end_ms: u64) -> Result<(), ObserverError> {
        if let Some(activity) = self.activity.as_mut() {
            let cutoff = activity
                .prefs
                .take_policy_boundary_before(end_ms)
                .unwrap_or(end_ms);
            activity.sampler.seal(cutoff);
        }
        self.persist_activity()?;
        // Keep the checkpoint and frames together until activity succeeds.
        // On failure shutdown can still append the final Pulse tail.
        self.write_audio()?;
        self.clear_audio();
        self.finish_segment_directory()
    }

    fn finish_segment_directory(&mut self) -> Result<(), ObserverError> {
        if let Some(activity) = self.activity.as_mut() {
            activity.writer = None;
        }
        self.close_screen_span();
        let audio_seconds = std::mem::take(&mut self.state.pending_audio_seconds);
        let screen_seconds = std::mem::take(&mut self.state.pending_screen_seconds);
        let Some(dir) = self.state.segment_dir.take() else {
            return Ok(());
        };
        let mut payloads = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let Ok(entry) = entry else {
                continue;
            };
            let path = entry.path();
            if !path.is_file() || is_segment_sidecar(&entry.file_name()) {
                continue;
            }
            if fs::metadata(&path).is_ok_and(|meta| meta.len() == 0) {
                let _ = fs::remove_file(&path);
                continue;
            }
            payloads.push(path);
        }
        if payloads.is_empty() {
            let _ = fs::remove_file(dir.join(".metadata"));
            let _ = fs::remove_file(dir.join(CAPTURE_ZONE_FILENAME));
            let _ = fs::remove_dir(&dir);
            return Ok(());
        }
        let Some(time) = dir
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(".incomplete"))
        else {
            return Err(ObserverError::Io(
                "invalid incomplete directory name".into(),
            ));
        };
        // Length is how long capture ran, never a wall-clock difference: wall time
        // keeps moving while the computer is suspended.
        let duration = clamp_duration(
            self.backends.clock.monotonic_seconds() - self.state.segment_start_mono,
            self.config.segment_interval.max(1) as u64,
        );
        let key = segment_key(time, duration);
        let final_dir = finalize_segment_dir(&dir, &key)?;
        fs::File::open(final_dir.parent().unwrap())?.sync_all()?;
        let _ = fs::remove_file(final_dir.join(".metadata"));
        self.backends
            .events
            .segment_completed(SegmentCompletedEvent {
                key,
                origin: crate::sync::primary_origin_for_segment(&final_dir, &payloads),
            });
        if !self.config.activity_only {
            crate::source_intake::add_audio_seconds(&self.config.state_dir(), audio_seconds);
            crate::source_intake::add_screen_seconds(&self.config.state_dir(), screen_seconds);
        }
        Ok(())
    }

    fn close_screen_span(&mut self) {
        let Some(opened) = self.state.screen_open_mono.take() else {
            return;
        };
        let elapsed = self.backends.clock.monotonic_seconds() - opened;
        self.state.pending_screen_seconds = self
            .state
            .pending_screen_seconds
            .saturating_add(crate::source_intake::nearest_second(elapsed));
    }

    fn stop_video(&mut self) -> Result<(), ObserverError> {
        self.close_screen_span();
        let _ = self
            .backends
            .video
            .stop()
            .map_err(ObserverError::VideoStop)?;
        self.state.current_streams.clear();
        Ok(())
    }
    fn refresh_stats(&mut self) {
        let (today, _) = timestamp_parts(self.backends.clock.wall_seconds());
        self.state.capture_stats = self
            .backends
            .stats
            .snapshot(&self.config.captures_dir(), &today);
    }
    /// Paused, with desktop activity kept on: screen and audio stop as for any
    /// pause, and desktop activity carries on by itself, the way activity-only
    /// intake does.
    fn tick_activity_through_pause(&mut self) -> Result<(), ObserverError> {
        if !self.state.activity_alone {
            self.end_media_for_pause()?;
            self.state.activity_alone = true;
        }
        let _ = self.backends.audio.drain();
        let _ = self.probe_status();
        if !self.session_live() {
            self.wait_for_session()?;
            return Ok(());
        }
        self.split_activity_interval()?;
        self.note_activity();
        self.ensure_activity_segment()?;
        let _ = self.persist_activity();
        self.publish();
        Ok(())
    }

    /// Close the screen and audio segment at the pause. Open desktop activity
    /// intervals continue in the next segment from the same instant.
    fn end_media_for_pause(&mut self) -> Result<(), ObserverError> {
        let end_ms = wall_millis(self.backends.clock.wall_seconds());
        let continued = self.activity_continuation();
        let video = if self.state.mode == Mode::Screencast && self.state.segment_dir.is_some() {
            self.stop_video()
        } else {
            Ok(())
        };
        self.save_audio();
        if let Err(error) = video {
            // Pause already closed Pulse. Finish its last drain even if
            // the screen prevents this segment from closing.
            self.write_audio()?;
            self.clear_audio();
            return Err(error);
        }
        self.state.mode = Mode::Idle;
        self.finalize_segment_at(end_ms)?;
        self.resume_activity_continuation(continued, end_ms);
        Ok(())
    }

    /// The pause that kept desktop activity on has ended. Its activity segment
    /// closes here, and open intervals continue as screen and audio start again.
    fn end_activity_alone(&mut self) -> Result<(), ObserverError> {
        self.state.activity_alone = false;
        if self.state.segment_dir.is_none() {
            return Ok(());
        }
        let end_ms = wall_millis(self.backends.clock.wall_seconds());
        let continued = self.activity_continuation();
        self.finalize_segment_at(end_ms)?;
        self.resume_activity_continuation(continued, end_ms);
        Ok(())
    }

    fn activity_continuation(&self) -> (Option<u64>, ActivityContinuation) {
        self.activity
            .as_ref()
            .map(|activity| {
                let generation = activity.prefs.generation();
                (
                    Some(generation),
                    activity.sampler.continuation_for_generation(generation),
                )
            })
            .unwrap_or_default()
    }

    fn resume_activity_continuation(
        &mut self,
        (generation, continued): (Option<u64>, ActivityContinuation),
        at_ms: u64,
    ) {
        if let Some(activity) = self.activity.as_mut()
            && generation == Some(activity.prefs.generation())
        {
            activity.sampler.resume_continuation(continued, at_ms);
        }
    }

    fn tick_activity_only(&mut self) -> Result<(), ObserverError> {
        if self.state.activity_held {
            self.finish_paused_segment()?;
            match self.backends.activity.probe() {
                Ok(activity) => self.take_activity(activity),
                Err(_) => self.state.screen_lock_unseen = None,
            }
            self.publish();
            return Ok(());
        }
        let target = self.probe_status().unwrap_or(self.state.mode);
        if !self.session_live() {
            self.wait_for_session()?;
            return Ok(());
        }
        self.state.mode = target;
        self.state.segment_is_muted = self.state.cached_is_muted;
        self.split_activity_interval()?;
        self.note_activity();
        self.ensure_activity_segment()?;
        let _ = self.persist_activity();
        self.publish();
        Ok(())
    }

    fn note_activity(&mut self) {
        if !self.config.desktop_capture {
            return;
        }
        let Some(activity) = self.activity.as_ref() else {
            return;
        };
        let prefs = std::sync::Arc::clone(&activity.prefs);
        // The policy and timestamp share its lock, so enabling cannot create a
        // span before the enable and disabling cannot extend the old span.
        let (snap, now_ms) =
            prefs.take_policy_snapshot(|| wall_millis(self.backends.clock.wall_seconds()));
        let has_open = activity.sampler.has_open();
        if !snap.source && !has_open {
            return;
        }
        let facts = self.backends.activity.activity_facts();
        let route = route_name(facts.kind, &facts.desktop_token);
        let held = self.state.activity_held;
        let input = PollInput {
            now_ms,
            prefs: snap.clone(),
            activity: self.state.cached_activity,
            bound: facts.bound,
            paused: held,
            route,
        };
        let start_generation = snap.generation;
        let start_epoch = self.state.cached_activity.session_epoch;
        let Observer {
            foreground,
            backends,
            activity,
            ..
        } = self;
        let mut sampler = match activity.as_mut() {
            Some(activity) => std::mem::take(&mut activity.sampler),
            None => return,
        };
        let mut still_ok = || {
            if prefs.generation() != start_generation
                || held
                || backends.activity.current_session_epoch() != start_epoch
            {
                return false;
            }
            backends.activity.probe().is_ok_and(|probe_state| {
                !probe_state.screen_locked
                    && probe_state.session.is_live()
                    && probe_state.session_epoch == start_epoch
            })
        };
        sampler.poll(&input, foreground.as_mut(), &facts, &mut still_ok);
        let status = sampler.status();
        let Some(activity) = activity.as_mut() else {
            return;
        };
        activity.sampler = sampler;
        if let Ok(mut slot) = activity.capability.lock() {
            *slot = status;
        }
    }

    fn restore_activity_rows(&mut self, rows: Vec<crate::activity_writer::DesktopActivityRow>) {
        if let Some(activity) = self.activity.as_mut() {
            activity.fault.record_write_error();
            activity.sampler.restore_pending(rows);
        }
    }

    fn persist_activity(&mut self) -> Result<(), ObserverError> {
        let pending = match self.activity.as_mut() {
            Some(activity) => activity.sampler.take_pending(),
            None => return Ok(()),
        };
        if pending.is_empty() {
            return Ok(());
        }
        if self.state.segment_dir.is_none() && self.start_segment().is_err() {
            self.restore_activity_rows(pending);
            return Err(ObserverError::Io("activity-write-failed".into()));
        }
        let Some(dir) = self.state.segment_dir.clone() else {
            self.restore_activity_rows(pending);
            return Err(ObserverError::Io("activity-write-failed".into()));
        };
        let Some(hms) = dir
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(".incomplete"))
            .map(str::to_string)
        else {
            self.restore_activity_rows(pending);
            return Err(ObserverError::Io("activity-write-failed".into()));
        };
        let Some(activity) = self.activity.as_mut() else {
            return Err(ObserverError::Io("activity-write-failed".into()));
        };
        let reuse = activity
            .writer
            .as_ref()
            .is_some_and(|(path, _)| path == &dir);
        if !reuse {
            activity.writer = Some((dir.clone(), ActivityWriter::new(dir, hms)));
        }
        let mut failed_at = None;
        for (index, row) in pending.iter().enumerate() {
            let wrote = activity
                .writer
                .as_mut()
                .and_then(|(_, writer)| writer.write_row(row).ok())
                .is_some();
            if !wrote {
                failed_at = Some(index);
                break;
            }
        }
        if let Some(index) = failed_at {
            activity.fault.record_write_error();
            activity.sampler.restore_pending(pending[index..].to_vec());
            return Err(ObserverError::Io("activity-write-failed".into()));
        }
        activity.fault.clear();
        Ok(())
    }

    /// Activity-only: the open segment begins when the interval begins. At the
    /// boundary, close rows at that instant and continue them in the next segment.
    fn split_activity_interval(&mut self) -> Result<(), ObserverError> {
        if self.state.segment_dir.is_none() {
            return Ok(());
        }
        let interval = self.config.segment_interval.max(1) as f64;
        let now = self.backends.clock.monotonic_seconds();
        if now - self.state.segment_start_mono < interval {
            return Ok(());
        }
        let boundary_mono = self.state.segment_start_mono + interval;
        let boundary_wall = self.state.segment_start_wall + interval;
        let boundary_ms = wall_millis(boundary_wall);
        let policy_cutoff = self
            .activity
            .as_ref()
            .and_then(|activity| activity.prefs.take_policy_boundary_before(boundary_ms));
        let continued: ActivityContinuation = self
            .activity
            .as_ref()
            .filter(|_| policy_cutoff.is_none())
            .map(|activity| {
                activity
                    .sampler
                    .continuation_for_generation(activity.prefs.generation())
            })
            .unwrap_or_default();
        if let Some(activity) = self.activity.as_mut() {
            activity.sampler.seal(policy_cutoff.unwrap_or(boundary_ms));
        }
        self.persist_activity()?;
        self.finish_segment_directory()?;
        if let Some(activity) = self.activity.as_mut() {
            activity.sampler.resume_continuation(continued, boundary_ms);
        }
        self.start_segment_at(boundary_wall, boundary_mono)?;
        Ok(())
    }

    fn ensure_activity_segment(&mut self) -> Result<(), ObserverError> {
        if !(self.config.activity_only || self.state.activity_alone)
            || self.state.segment_dir.is_some()
        {
            return Ok(());
        }
        let open = self
            .activity
            .as_ref()
            .is_some_and(|activity| activity.sampler.has_open());
        if !open {
            return Ok(());
        }
        self.start_segment()?;
        Ok(())
    }

    fn probe_status(&mut self) -> Result<Mode, String> {
        let activity = match self.backends.activity.probe() {
            Ok(activity) => activity,
            Err(error) => {
                self.state.screen_lock_unseen = None;
                return Err(error);
            }
        };
        self.take_activity(activity);
        let muted = self.backends.mute.probe_muted()?;
        self.state.cached_is_muted = muted;
        let target = if self.config.desktop_capture {
            mode(activity)
        } else {
            Mode::Idle
        };
        // Deliberate reference parity: activity.active observes hits from before this tick drains.
        self.state.cached_is_active = target == Mode::Screencast || self.state.hit_gate.is_active();
        Ok(target)
    }
    fn take_activity(&mut self, activity: ActivityState) {
        if activity.session_epoch != self.state.cached_activity.session_epoch {
            self.state.session_settle_until =
                self.backends.clock.monotonic_seconds() + SESSION_SETTLE_SECONDS;
            if let Some(runtime) = self.activity.as_ref() {
                runtime.prefs.bump_generation();
            }
        }
        self.state.cached_activity = activity;
        let facts = self.backends.activity.activity_facts();
        self.state.screen_lock_unseen = unseen_lock_report(activity, &facts);
    }
    fn publish(&mut self) {
        self.backends.states.publish(StateSnapshot {
            mode: self.state.mode,
            paused: self.state.paused,
            segment_open: self.state.segment_dir.is_some(),
            captures_today: self.state.capture_stats.captures_today,
            total_size_mb: self.state.capture_stats.total_size_mb,
            pause_until: self.state.pause_until,
            segment_start_mono: self
                .state
                .segment_dir
                .as_ref()
                .map(|_| self.state.segment_start_mono),
            process_start_mono: self.state.process_start_mono,
            session: self.state.cached_activity.session,
            activity_through_pause: self.config.desktop_capture
                && self.state.paused
                && !self.state.activity_held,
            // The same test desktop activity uses for someone being here.
            away: !self.backends.activity.presence_sampled()
                || self.state.cached_activity.screen_locked
                || !self.session_in_front(),
            screen_starting: self.state.screen_starting,
            screen_start_failure: self.state.screen_start_failure.clone(),
            screen_retry_seq: self.state.screen_retry_seq,
            audio_available: self.config.audio_capture
                && !self.config.activity_only
                && self.session_live()
                && self.backends.audio.audio_available(),
            screen_lock_unseen: self.state.screen_lock_unseen.clone(),
        })
    }
}

/// Technical diagnostic when a live desktop session has no bound screen-lock
/// signal. Returns `None` while that may only be transient (never sampled,
/// stale sample, mismatched session epoch, or a lookup that timed out).
pub(crate) fn unseen_lock_report(
    activity: ActivityState,
    facts: &crate::activity::ActivityFacts,
) -> Option<String> {
    if !activity.session.is_live()
        || facts.bound.lock_signal().is_some()
        || facts.session_epoch != activity.session_epoch
        || facts.sampled?.elapsed() > crate::activity::POLL_INTERVAL * 2
        || facts
            .lock_lookups
            .errors
            .iter()
            .any(|error| error.contains(crate::activity::TIMED_OUT))
    {
        return None;
    }
    Some(facts.lock_lookups.report())
}

/// How long after a session change a refused video start is retried instead of fatal.
const SESSION_SETTLE_SECONDS: f64 = 30.0;

/// How long video that died on its own stays down before a restart: at least one
/// more activity poll.
const VIDEO_RETRY_SECONDS: f64 = 10.0;
const VIDEO_RETRY_MAX_SECONDS: f64 = 1800.0;

fn bump_stem(day: &str, hms: &str) -> (String, String) {
    if hms.len() != 6 {
        return (day.to_string(), hms.to_string());
    }
    let Ok(hh) = hms[0..2].parse::<u32>() else {
        return (day.to_string(), hms.to_string());
    };
    let Ok(mm) = hms[2..4].parse::<u32>() else {
        return (day.to_string(), hms.to_string());
    };
    let Ok(ss) = hms[4..6].parse::<u32>() else {
        return (day.to_string(), hms.to_string());
    };

    let (new_hh, new_mm, new_ss, rollover_day) = if ss < 59 {
        (hh, mm, ss + 1, false)
    } else if mm < 59 {
        (hh, mm + 1, 0, false)
    } else if hh < 23 {
        (hh + 1, 0, 0, false)
    } else {
        (0, 0, 0, true)
    };

    let bumped_hms = format!("{new_hh:02}{new_mm:02}{new_ss:02}");
    if rollover_day {
        // A signed year is no day key.
        if !day.starts_with(['+', '-'])
            && let Ok(date) = jiff::civil::Date::strptime("%Y%m%d", day)
            && let Ok(next_date) = date.tomorrow()
        {
            return (next_date.strftime("%Y%m%d").to_string(), bumped_hms);
        }
        (day.to_string(), hms.to_string())
    } else {
        (day.to_string(), bumped_hms)
    }
}

fn mode(a: ActivityState) -> Mode {
    if a.screen_locked || a.power_save || (a.power_unreadable && a.user_idle) {
        Mode::Idle
    } else {
        Mode::Screencast
    }
}

/// Reference lifecycle policy. Session readiness (exit 75) remains owned by `cli`.
pub fn lifecycle<Setup, Recover, Run, Clean, Fatal>(
    config: &Config,
    setup: Setup,
    mut recover: Recover,
    run: Run,
    cleanup: Clean,
    audio_fatal: Fatal,
) -> i32
where
    Setup: FnOnce() -> bool,
    Recover: FnMut(&Path, i64),
    Run: FnOnce() -> Result<(), ObserverError>,
    Clean: FnOnce() -> Result<(), ObserverError>,
    Fatal: FnOnce() -> bool,
{
    if !setup() {
        return 1;
    }
    recover(&config.captures_dir(), config.segment_interval);
    let run_result = run();
    let cleanup_result = cleanup();
    if let Err(error) = &run_result {
        tracing::error!(?error, "observer run failed");
    }
    if let Err(error) = &cleanup_result {
        tracing::error!(?error, "observer cleanup failed");
    }
    if run_result.is_err() || cleanup_result.is_err() || audio_fatal() {
        1
    } else {
        0
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::chunking::{AudioLeg, LegBlock, StereoAccumulator};
    use std::{
        cell::{Cell, RefCell},
        collections::VecDeque,
        os::unix::fs::PermissionsExt,
        rc::Rc,
        time::Instant,
    };

    #[test]
    fn a_bumped_stem_carries_into_the_next_day() {
        let bump = |day: &str, hms: &str| bump_stem(day, hms);
        assert_eq!(
            bump("20261108", "094210"),
            ("20261108".into(), "094211".into())
        );
        assert_eq!(
            bump("20261108", "235959"),
            ("20261109".into(), "000000".into())
        );
        assert_eq!(
            bump("20261231", "235959"),
            ("20270101".into(), "000000".into())
        );
        assert_eq!(
            bump("20280228", "235959"),
            ("20280229".into(), "000000".into())
        );
        // A day that does not read keeps the stem as it was.
        assert_eq!(
            bump("+2026110", "235959"),
            ("+2026110".into(), "235959".into())
        );
        assert_eq!(
            bump("20261332", "235959"),
            ("20261332".into(), "235959".into())
        );
    }

    #[derive(Clone)]
    struct FakeClock {
        wall: Rc<Cell<f64>>,
        mono: Rc<Cell<f64>>,
        wall_step: Rc<Cell<f64>>,
    }
    impl Clock for FakeClock {
        fn wall_seconds(&self) -> f64 {
            let value = self.wall.get();
            self.wall.set(value + self.wall_step.get());
            value
        }
        fn monotonic_seconds(&self) -> f64 {
            self.mono.get()
        }
    }
    struct FakeVideo {
        healthy: bool,
        starts: Rc<Cell<usize>>,
        stops: Rc<Cell<usize>>,
        fail_start: bool,
        fail_kind: Option<ScreenStartFailureKind>,
        empty_start: bool,
        fail_stop: bool,
        stopped: Vec<StoppedStream>,
        streams: usize,
        /// What the owner was last shown when each start began, when watched.
        watch: Option<Rc<RefCell<Vec<StateSnapshot>>>>,
        shown_at_start: Vec<Option<StateSnapshot>>,
    }
    impl VideoCapture for FakeVideo {
        fn start(&mut self, d: &Path, _: bool) -> Result<Vec<VideoStream>, String> {
            self.starts.set(self.starts.get() + 1);
            if let Some(watch) = &self.watch {
                self.shown_at_start.push(watch.borrow().last().cloned());
            }
            if self.fail_start {
                return Err("start".into());
            }
            if self.empty_start {
                return Ok(vec![]);
            }
            fs::write(d.join("screen.webm"), b"video").unwrap();
            let count = self.streams.max(1);
            Ok((0..count)
                .map(|index| VideoStream {
                    connector: format!("HDMI-{index}"),
                    position: "left".into(),
                    file_path: "screen.webm".into(),
                })
                .collect())
        }
        fn stop(&mut self) -> Result<Vec<StoppedStream>, String> {
            if self.fail_stop {
                return Err("stop".into());
            }
            self.stops.set(self.stops.get() + 1);
            Ok(std::mem::take(&mut self.stopped))
        }
        fn is_healthy(&self) -> bool {
            self.healthy
        }
        fn last_start_failure_kind(&self) -> Option<ScreenStartFailureKind> {
            self.fail_kind.clone()
        }
    }
    struct FakeAudio {
        opens: usize,
        chunks: VecDeque<DrainedChunk>,
        drains: Rc<Cell<usize>>,
        available: bool,
        fatal: Option<String>,
        stopped: Rc<Cell<bool>>,
        probe_release: std::sync::Arc<std::sync::atomic::AtomicBool>,
        probe_started: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }
    impl FakeAudio {
        fn start_hanging_probe(&self) -> std::thread::JoinHandle<()> {
            let release = self.probe_release.clone();
            let started = self.probe_started.clone();
            std::thread::spawn(move || {
                started.store(true, std::sync::atomic::Ordering::Release);
                while !release.load(std::sync::atomic::Ordering::Acquire) {
                    std::thread::yield_now();
                }
            })
        }
    }
    impl AudioCapture for FakeAudio {
        fn ensure_started(&mut self) -> Result<(), String> {
            self.opens += 1;
            if self.stopped.replace(false) {
                self.chunks.clear();
            }
            Ok(())
        }
        fn release(&mut self) {
            self.stop();
        }
        #[cfg(feature = "glow")]
        fn stop_for_glow(&mut self) -> bool {
            self.stop();
            self.fatal.is_none()
        }
        fn drain(&mut self) -> DrainedChunk {
            self.drains.set(self.drains.get() + 1);
            self.chunks.pop_front().unwrap_or_else(empty)
        }
        fn audio_available(&self) -> bool {
            self.available
        }
        fn fatal_error(&self) -> Option<String> {
            self.fatal.clone()
        }
        fn stop(&mut self) {
            self.chunks.clear();
            self.stopped.set(true)
        }
    }
    struct FakeActivity(
        VecDeque<Result<ActivityState, String>>,
        bool,
        crate::activity::ActivityFacts,
    );
    impl ActivityProbe for FakeActivity {
        fn presence_sampled(&self) -> bool {
            self.1
        }
        fn activity_facts(&self) -> crate::activity::ActivityFacts {
            self.2.clone()
        }
        fn probe(&mut self) -> Result<ActivityState, String> {
            self.0.pop_front().unwrap_or(Ok(active()))
        }
    }
    struct FakeMute(VecDeque<Result<bool, String>>);
    impl MuteProbe for FakeMute {
        fn probe_muted(&mut self) -> Result<bool, String> {
            self.0.pop_front().unwrap_or(Ok(false))
        }
    }
    #[derive(Clone, Default)]
    struct Writes(
        Rc<RefCell<Vec<AudioOutputPlan>>>,
        Rc<Cell<bool>>,
        Rc<Cell<bool>>,
    );
    impl AudioWriter for Writes {
        fn write(&mut self, frames: &[f32], p: &AudioOutputPlan, d: &Path) -> Result<(), String> {
            if self.1.get() {
                return Err("write".into());
            }
            self.0.borrow_mut().push(p.clone());
            if self.2.get() {
                return crate::audio::writer::FlacAudioWriter.write(frames, p, d);
            }
            for f in &p.files {
                let path = d.join(f.filename);
                fs::write(&path, b"flac").unwrap();
            }
            crate::audio::checkpoint::retire(d).map_err(|e| e.to_string())
        }
    }
    #[derive(Clone, Default)]
    struct FakeStats(Rc<Cell<usize>>);
    impl CaptureStatsSource for FakeStats {
        fn snapshot(&mut self, _: &Path, _: &str) -> CaptureStats {
            self.0.set(self.0.get() + 1);
            CaptureStats {
                captures_today: self.0.get() as u64,
                total_size_mb: 7,
            }
        }
    }
    #[derive(Clone, Default)]
    struct Events {
        completed: Rc<RefCell<Vec<SegmentCompletedEvent>>>,
    }
    impl EventSink for Events {
        fn segment_completed(&mut self, v: SegmentCompletedEvent) {
            self.completed.borrow_mut().push(v)
        }
    }
    #[derive(Clone, Default)]
    struct States(Rc<RefCell<Vec<StateSnapshot>>>);
    impl StateSink for States {
        fn publish(&mut self, s: StateSnapshot) {
            self.0.borrow_mut().push(s)
        }
    }
    type TestObserver = Observer<
        FakeVideo,
        FakeAudio,
        FakeActivity,
        FakeMute,
        Writes,
        Events,
        FakeClock,
        FakeStats,
        States,
    >;
    #[derive(Clone)]
    struct CountingZone {
        reads: Rc<Cell<usize>>,
    }
    impl ZoneSource for CountingZone {
        fn read_zone(&mut self, wall_seconds: f64) -> ZoneReading {
            self.reads.set(self.reads.get() + 1);
            let dt = jiff::tz::Offset::UTC.to_datetime(
                jiff::Timestamp::from_second(wall_seconds.floor() as i64)
                    .expect("valid unix seconds"),
            );
            ZoneReading {
                day: dt.strftime("%Y%m%d").to_string(),
                hms: dt.strftime("%H%M%S").to_string(),
                utc_offset_seconds: 46800,
                tz: Some("Pacific/Auckland".into()),
            }
        }
    }

    struct Fixture {
        _temp: tempfile::TempDir,
        observer: TestObserver,
        wall: Rc<Cell<f64>>,
        mono: Rc<Cell<f64>>,
        wall_step: Rc<Cell<f64>>,
        starts: Rc<Cell<usize>>,
        stops: Rc<Cell<usize>>,
        drains: Rc<Cell<usize>>,
        audio_stopped: Rc<Cell<bool>>,
        zone_reads: Rc<Cell<usize>>,
        writes: Writes,
        events: Events,
        states: States,
        stats: FakeStats,
    }
    fn active() -> ActivityState {
        ActivityState {
            screen_locked: false,
            power_save: false,
            user_idle: false,
            power_unreadable: false,
            ..ActivityState::default()
        }
    }
    fn idle() -> ActivityState {
        ActivityState {
            screen_locked: true,
            power_save: false,
            user_idle: false,
            power_unreadable: false,
            ..ActivityState::default()
        }
    }

    #[test]
    fn user_idle_only_changes_mode_when_power_is_unreadable() {
        // No 1:1 Python ancestor: user idle is a screen-off proxy only without readable power.
        assert_eq!(mode(ActivityState::default()), Mode::Screencast);
        assert_eq!(
            mode(ActivityState {
                user_idle: true,
                ..ActivityState::default()
            }),
            Mode::Screencast
        );
        assert_eq!(
            mode(ActivityState {
                user_idle: true,
                power_unreadable: true,
                ..ActivityState::default()
            }),
            Mode::Idle
        );
    }
    fn chunk(level: f32) -> DrainedChunk {
        let mut a = StereoAccumulator::default();
        a.push(LegBlock::new(AudioLeg::Microphone, vec![level; 4]));
        a.push(LegBlock::new(AudioLeg::System, vec![0.0; 4]));
        a.drain()
    }
    fn empty() -> DrainedChunk {
        StereoAccumulator::default().drain()
    }
    fn fixture(start_paused: bool) -> Fixture {
        let temp = tempfile::tempdir().unwrap();
        let zone_reads = Rc::new(Cell::new(0));
        let zone = Box::new(CountingZone {
            reads: zone_reads.clone(),
        });
        fixture_in(start_paused, temp, zone, zone_reads)
    }

    fn fixture_in(
        start_paused: bool,
        temp: tempfile::TempDir,
        zone: Box<dyn ZoneSource>,
        zone_reads: Rc<Cell<usize>>,
    ) -> Fixture {
        let wall = Rc::new(Cell::new(1_700_000_000.0));
        let mono = Rc::new(Cell::new(0.0));
        let wall_step = Rc::new(Cell::new(0.0));
        let starts = Rc::new(Cell::new(0));
        let stops = Rc::new(Cell::new(0));
        let drains = Rc::new(Cell::new(0));
        let audio_stopped = Rc::new(Cell::new(false));
        let writes = Writes::default();
        let events = Events::default();
        let states = States::default();
        let stats = FakeStats::default();
        let mut config = Config {
            base_dir: temp.path().into(),
            stream: "desk".into(),
            desktop_capture: true,
            audio_capture: true,
            start_paused,
            ..Config::default()
        };
        config.segment_interval = 300;
        let backends = Backends {
            video: FakeVideo {
                healthy: true,
                starts: starts.clone(),
                stops: stops.clone(),
                fail_start: false,
                fail_kind: None,
                empty_start: false,
                fail_stop: false,
                stopped: vec![],
                streams: 1,
                watch: None,
                shown_at_start: vec![],
            },
            audio: FakeAudio {
                opens: 0,
                chunks: VecDeque::new(),
                drains: drains.clone(),
                available: true,
                fatal: None,
                stopped: audio_stopped.clone(),
                probe_release: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
                probe_started: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            },
            activity: FakeActivity(VecDeque::new(), true, Default::default()),
            mute: FakeMute(VecDeque::new()),
            writer: writes.clone(),
            events: events.clone(),
            clock: FakeClock {
                wall: wall.clone(),
                mono: mono.clone(),
                wall_step: wall_step.clone(),
            },
            stats: stats.clone(),
            states: states.clone(),
        };
        Fixture {
            _temp: temp,
            observer: Observer::new(config, backends, zone),
            wall,
            mono,
            wall_step,
            starts,
            stops,
            drains,
            audio_stopped,
            zone_reads,
            writes,
            events,
            states,
            stats,
        }
    }
    fn initialize(f: &mut Fixture) {
        f.observer.initialize().unwrap()
    }

    #[test]
    fn existing_incomplete_segment_is_not_adopted_or_overwritten() {
        let mut f = fixture(false);
        let reading = f.observer.zone.read_zone(f.wall.get());
        f.zone_reads.set(0);
        let (day, time) = (reading.day, reading.hms);
        let dir = f
            .observer
            .config
            .captures_dir()
            .join(day)
            .join("desk")
            .join(format!("{time}.incomplete"));
        fs::create_dir_all(&dir).unwrap();
        let files = [
            ("screen.webm", b"first hour".as_slice()),
            (".metadata", b"first progress".as_slice()),
            (CAPTURE_ZONE_FILENAME, b"first zone".as_slice()),
        ];
        for (name, bytes) in files {
            fs::write(dir.join(name), bytes).unwrap();
        }
        let bumped_dir = f.observer.start_segment().unwrap();
        assert_ne!(bumped_dir, dir);
        for (name, bytes) in files {
            assert_eq!(fs::read(dir.join(name)).unwrap(), bytes);
        }
        assert_eq!(f.observer.state.segment_dir, Some(bumped_dir));
        assert_eq!(f.starts.get(), 0);
        assert!(f.events.completed.borrow().is_empty());
    }

    #[test]
    fn final_name_collision_preserves_media_and_recovery_metadata() {
        let mut f = fixture(false);
        let dir = f.observer.start_segment().unwrap();
        fs::write(dir.join("screen.webm"), b"second hour").unwrap();
        let metadata = fs::read(dir.join(".metadata")).unwrap();
        let zone = fs::read(dir.join(CAPTURE_ZONE_FILENAME)).unwrap();
        f.wall.set(f.wall.get() + 300.0);
        f.mono.set(f.mono.get() + 300.0);
        let stem = dir
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".incomplete"))
            .unwrap();
        let destination = dir.with_file_name(segment_key(stem, 300));
        fs::create_dir(&destination).unwrap();
        fs::write(destination.join("screen.webm"), b"first hour").unwrap();

        assert!(matches!(
            f.observer.finalize_segment(),
            Err(ObserverError::Io(_))
        ));
        assert_eq!(fs::read(dir.join("screen.webm")).unwrap(), b"second hour");
        assert_eq!(fs::read(dir.join(".metadata")).unwrap(), metadata);
        assert_eq!(fs::read(dir.join(CAPTURE_ZONE_FILENAME)).unwrap(), zone);
        assert_eq!(
            fs::read(destination.join("screen.webm")).unwrap(),
            b"first hour"
        );
        assert!(f.events.completed.borrow().is_empty());
    }

    fn intake(f: &Fixture) -> Value {
        let bytes = fs::read(crate::source_intake::path(&f.observer.config.state_dir())).unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[test]
    fn kept_audio_counts_the_stereo_buffer_once() {
        let mut f = fixture(false);
        initialize(&mut f);
        let per_channel = (1.6 * f64::from(crate::chunking::SAMPLE_RATE)) as usize;
        f.observer.state.frames = vec![0.2; per_channel * 2];
        f.observer.state.segment_is_muted = true;
        f.observer.shutdown().unwrap();
        let file = intake(&f);
        assert_eq!(file["audio"]["seconds"], 2);
        assert!(file["audio"]["last"].is_string());
        assert_eq!(file["screen"]["seconds"], 0);
        assert!(file["screen"]["last"].is_null());
        assert_eq!(f.writes.0.borrow().len(), 1);
        assert_eq!(f.writes.0.borrow()[0].files.len(), 2);
    }

    #[test]
    fn short_audio_rounds_down_and_padding_alone_does_not_move_last() {
        let mut f = fixture(false);
        initialize(&mut f);
        let per_channel = (0.4 * f64::from(crate::chunking::SAMPLE_RATE)) as usize;
        f.observer.state.frames = vec![0.2; per_channel * 2];
        f.observer.shutdown().unwrap();
        let file = intake(&f);
        assert_eq!(file["audio"]["seconds"], 0);
        assert!(file["audio"]["last"].is_null());

        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.state.frames =
            vec![0.0; (1.6 * f64::from(crate::chunking::SAMPLE_RATE) * 2.0) as usize];
        f.observer.state.audio_padding = f.observer.state.frames.len();
        f.observer.shutdown().unwrap();
        assert!(f.writes.0.borrow().is_empty());
        let file = intake(&f);
        assert_eq!(file["audio"]["seconds"], 0);
        assert!(file["audio"]["last"].is_null());
    }

    #[test]
    fn screen_time_stops_when_the_stream_stops_and_is_not_per_display() {
        let mut f = fixture(false);
        f.observer.backends.video.streams = 2;
        initialize(&mut f);
        assert_eq!(f.observer.state.current_streams.len(), 2);
        f.mono.set(10.0);
        f.observer.backends.video.healthy = false;
        f.observer.tick().unwrap();
        f.mono.set(40.0);
        f.observer.shutdown().unwrap();
        let file = intake(&f);
        assert_eq!(file["screen"]["seconds"], 10);
        assert!(file["screen"]["last"].is_string());
        assert_eq!(file["audio"]["seconds"], 0);
        assert!(file["audio"]["last"].is_null());
    }

    pub(crate) fn drive_real_observer_ticks() {
        let mut fixture = fixture(true);
        initialize(&mut fixture);
        let published_after_initialize = fixture.states.0.borrow().len();
        fixture.observer.tick().unwrap();
        fixture.observer.tick().unwrap();
        assert_eq!(
            fixture.states.0.borrow().len(),
            published_after_initialize + 2
        );
    }

    // tests/test_observer.py::test_finalize_segment_clamps_duration_to_interval
    // tests/test_observer.py::test_finalize_segment_floor_is_one
    // No 1:1 Python ancestor: wall/monotonic separation.
    #[test]
    fn interval_uses_monotonic_and_wall_jump_does_not_rotate() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.wall.set(f.wall.get() + 10_000.0);
        f.observer.tick().unwrap();
        assert_eq!(f.events.completed.borrow().len(), 0);
        f.mono.set(300.0);
        f.observer.tick().unwrap();
        assert_eq!(f.events.completed.borrow().len(), 1)
    }
    // A suspend stops monotonic time while wall time keeps going. The segment open
    // across it keeps its own start and its length is the capture time; the next
    // segment is named and filed by the real wall time.
    #[test]
    fn segment_after_suspend_uses_real_wall_time_and_capture_length() {
        let mut f = fixture(false);
        initialize(&mut f);
        let opened = f.wall.get();
        let first = f.observer.state.segment_dir.clone().unwrap();
        f.mono.set(60.0);
        f.wall.set(opened + 60.0);
        f.observer.tick().unwrap();
        // Eight hours suspended: wall time moves, monotonic time does not.
        let suspend = 8.0 * 3600.0;
        f.wall.set(opened + 60.0 + suspend);
        f.observer.tick().unwrap();
        assert!(f.events.completed.borrow().is_empty());
        // Capture continues for another minute, then a mute change closes the segment.
        f.mono.set(120.0);
        let resumed_wall = opened + 120.0 + suspend;
        f.wall.set(resumed_wall);
        f.observer.backends.mute.0.push_back(Ok(true));
        f.observer.tick().unwrap();

        let completed = f.events.completed.borrow();
        assert_eq!(completed.len(), 1);
        let first_stem = first
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .strip_suffix(".incomplete")
            .unwrap()
            .to_owned();
        let (stem, len) = completed[0].key.split_once('_').unwrap();
        assert_eq!(stem, first_stem);
        // Two minutes of capture, not eight hours of wall time.
        assert_eq!(len, "120");

        let expected = f.observer.zone.read_zone(resumed_wall);
        assert_ne!(
            expected.day,
            f.observer.zone.read_zone(opened).day,
            "the suspend crosses midnight"
        );
        let next = f.observer.state.segment_dir.clone().unwrap();
        assert_eq!(
            next,
            f.observer
                .config
                .captures_dir()
                .join(&expected.day)
                .join("desk")
                .join(format!("{}.incomplete", expected.hms))
        );
        assert_eq!(f.observer.state.segment_start_wall, resumed_wall);
    }
    // No 1:1 Python ancestor: interval+mute witness.
    #[test]
    fn interval_and_mute_flip_rotate_once() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.mono.set(300.0);
        f.observer.backends.mute.0.push_back(Ok(true));
        f.observer.tick().unwrap();
        assert_eq!(f.events.completed.borrow().len(), 1);
    }
    // tests/test_observer.py::test_start_paused_false_starts_capture
    // No 1:1 Python ancestor: screencast entry and exit triggers.
    #[test]
    fn screencast_entry_and_exit_rotate() {
        let mut f = fixture(false);
        f.observer.backends.activity.0.push_back(Ok(idle()));
        initialize(&mut f);
        f.observer.backends.activity.0.push_back(Ok(active()));
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 1);
        f.observer.backends.activity.0.push_back(Ok(idle()));
        f.observer.tick().unwrap();
        assert_eq!(f.stops.get(), 1);
        assert_eq!(f.events.completed.borrow().len(), 1)
    }
    fn away() -> ActivityState {
        ActivityState {
            session: SessionPresence::NotActive,
            ..active()
        }
    }
    fn segment_dirs(f: &Fixture) -> usize {
        let root = f.observer.config.captures_dir();
        fs::read_dir(&root)
            .map(|days| {
                days.flatten()
                    .map(|day| {
                        fs::read_dir(day.path().join("desk"))
                            .map(|entries| entries.count())
                            .unwrap_or(0)
                    })
                    .sum()
            })
            .unwrap_or(0)
    }

    // No Python ancestor: the browser intake holds reads while nobody is here, and an
    // extension set to read through the owner's pause needs to tell the two apart.
    #[test]
    fn a_locked_screen_or_a_session_not_in_front_publishes_away_even_while_paused() {
        let mut f = fixture(false);
        f.observer.backends.activity.0.push_back(Ok(active()));
        initialize(&mut f);
        let last_away = |f: &Fixture| f.states.0.borrow().last().unwrap().away;
        assert!(!last_away(&f));

        f.observer.backends.activity.0.push_back(Ok(idle()));
        f.observer.tick().unwrap();
        assert!(last_away(&f), "a locked screen is away");
        f.observer.backends.activity.0.push_back(Ok(active()));
        f.observer.tick().unwrap();
        assert!(!last_away(&f));
        f.observer.backends.activity.0.push_back(Ok(away()));
        f.observer.tick().unwrap();
        assert!(last_away(&f), "another session in front is away");
        f.observer.backends.activity.0.push_back(Ok(active()));
        f.observer.tick().unwrap();
        assert!(!last_away(&f));

        // The owner's pause holds everything else, but a lock during it still shows.
        f.observer.pause(0);
        let paused = f.states.0.borrow().last().cloned().unwrap();
        assert!(paused.paused && !paused.away);
        f.observer.backends.activity.0.push_back(Ok(idle()));
        f.observer.tick().unwrap();
        let locked = f.states.0.borrow().last().cloned().unwrap();
        assert!(locked.paused && locked.away);
        f.observer.backends.activity.0.push_back(Ok(active()));
        f.observer.tick().unwrap();
        let back = f.states.0.borrow().last().cloned().unwrap();
        assert!(back.paused && !back.away);
    }

    // No Python ancestor: no live desktop session means nothing is taken in at all.
    #[test]
    fn no_live_session_at_startup_takes_in_nothing_until_one_is() {
        let mut f = fixture(false);
        f.observer.backends.activity.0.push_back(Ok(away()));
        initialize(&mut f);
        for _ in 0..3 {
            f.observer.backends.activity.0.push_back(Ok(away()));
            f.observer.backends.audio.chunks.push_back(chunk(0.5));
            f.mono.set(f.mono.get() + 5.0);
            f.observer.tick().unwrap();
        }
        assert_eq!(f.starts.get(), 0);
        assert_eq!(segment_dirs(&f), 0);
        assert!(f.writes.0.borrow().is_empty());
        let published = f.states.0.borrow().last().cloned().unwrap();
        assert_eq!(published.session, SessionPresence::NotActive);
        assert!(!published.segment_open);
        f.observer.backends.activity.0.push_back(Ok(active()));
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 1);
        assert_eq!(
            f.states.0.borrow().last().unwrap().session,
            SessionPresence::Live
        );
        // Sound gathered while waiting is discarded when the session comes back.
        let mut g = fixture(false);
        g.observer.backends.activity.0.push_back(Ok(away()));
        initialize(&mut g);
        g.observer.backends.activity.0.push_back(Ok(away()));
        g.observer.tick().unwrap();
        g.observer.backends.audio.chunks.push_back(chunk(0.5));
        g.observer.backends.activity.0.push_back(Ok(active()));
        g.observer.tick().unwrap();
        g.mono.set(g.mono.get() + 5.0);
        g.observer.tick().unwrap();
        assert!(g.observer.state.frames.is_empty());
    }

    // No Python ancestor: a refused start right after a session change is retried.
    #[test]
    fn a_refused_start_after_a_session_change_is_retried_not_fatal() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.backends.video.fail_start = true;
        f.observer.backends.activity.0.push_back(Ok(ActivityState {
            session_epoch: 3,
            ..active()
        }));
        f.mono.set(f.mono.get() + 5.0);
        f.wall.set(f.wall.get() + 5.0);
        assert!(f.observer.tick().is_ok());
        assert!(f.observer.state.segment_dir.is_some());
        f.observer.backends.video.fail_start = false;
        f.observer.backends.video.healthy = false;
        f.observer.backends.activity.0.push_back(Ok(ActivityState {
            session_epoch: 3,
            ..active()
        }));
        f.mono.set(f.mono.get() + 5.0);
        f.wall.set(f.wall.get() + 5.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 2);
        f.mono.set(f.mono.get() + 10.0);
        f.wall.set(f.wall.get() + 10.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 3);
    }

    // No Python ancestor: losing the session keeps what was taken in while it was live.
    #[test]
    fn losing_the_session_closes_the_segment_and_takes_in_nothing() {
        let mut f = fixture(false);
        initialize(&mut f);
        assert_eq!(f.starts.get(), 1);
        f.observer.backends.activity.0.push_back(Ok(away()));
        f.observer.tick().unwrap();
        assert_eq!(f.stops.get(), 1);
        assert_eq!(f.events.completed.borrow().len(), 1);
        assert!(f.observer.state.segment_dir.is_none());
        for _ in 0..3 {
            f.observer.backends.activity.0.push_back(Ok(away()));
            f.observer.backends.audio.chunks.push_back(chunk(0.5));
            f.mono.set(f.mono.get() + 5.0);
            f.observer.tick().unwrap();
        }
        assert_eq!(f.starts.get(), 1);
        assert_eq!(segment_dirs(&f), 1);
        assert!(f.drains.get() >= 3);
        assert!(f.writes.0.borrow().is_empty());
    }

    // No Python ancestor: following a new session closes the segment and starts over.
    #[test]
    fn a_session_change_closes_the_segment_and_restarts_capture() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.backends.activity.0.push_back(Ok(ActivityState {
            session_epoch: 7,
            ..active()
        }));
        f.mono.set(f.mono.get() + 5.0);
        f.wall.set(f.wall.get() + 5.0);
        f.observer.tick().unwrap();
        assert_eq!(f.stops.get(), 1);
        assert_eq!(f.starts.get(), 2);
        assert_eq!(f.observer.state.segment_session_epoch, 7);
        f.observer.backends.activity.0.push_back(Ok(ActivityState {
            session_epoch: 7,
            ..active()
        }));
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 2);
    }

    // tests/test_observer.py::test_save_audio_segment_unmuted_writes_combined
    #[test]
    fn short_audio_is_saved_independently_of_activity() {
        let mut f = fixture(false);
        initialize(&mut f);
        for _ in 0..2 {
            f.observer.backends.audio.chunks.push_back(chunk(0.02));
            f.observer.tick().unwrap()
        }
        f.observer.handle_boundary(Mode::Screencast).unwrap();
        assert_eq!(f.writes.0.borrow().len(), 1);
        assert_eq!(f.observer.state.hit_gate.hits(), 0);
        f.wall.set(f.wall.get() + 2.0);
        for _ in 0..3 {
            f.observer.backends.audio.chunks.push_back(chunk(0.02));
            f.observer.tick().unwrap()
        }
        assert_eq!(f.observer.state.hit_gate.hits(), 3);
        f.observer.handle_boundary(Mode::Screencast).unwrap();
        assert_eq!(f.writes.0.borrow().len(), 2);
        assert_eq!(f.observer.state.hit_gate.hits(), 0)
    }
    // tests/test_observer.py::test_save_audio_segment_muted_writes_split_files
    #[test]
    fn mute_flip_saves_pre_flip_plan_then_adopts_new_mute() {
        let mut f = fixture(false);
        initialize(&mut f);
        for _ in 0..3 {
            f.observer.backends.audio.chunks.push_back(chunk(0.02));
            f.observer.tick().unwrap()
        }
        f.observer.backends.mute.0.push_back(Ok(true));
        f.observer.tick().unwrap();
        let w = f.writes.0.borrow();
        assert_eq!(w[0], audio_output_plan(false));
        drop(w);
        assert!(f.observer.state.segment_is_muted)
    }
    // tests/test_observer.py::test_observer_init_not_paused
    // tests/test_observer.py::test_start_paused_true_skips_initial_capture
    #[test]
    fn start_paused_is_observable_and_has_no_segment() {
        let mut f = fixture(true);
        initialize(&mut f);
        assert!(f.observer.state.paused);
        assert!(f.observer.state.segment_dir.is_none());
        assert!(f.states.0.borrow().last().unwrap().paused)
    }
    /// A second observer on the same data directory: the app after a restart.
    fn restarted(previous: &Fixture) -> Fixture {
        let temp = tempfile::tempdir().unwrap();
        let state = Config {
            base_dir: temp.path().into(),
            ..Config::default()
        }
        .state_dir();
        let held = previous.observer.config.state_dir().join("pause.json");
        if held.exists() {
            fs::create_dir_all(&state).unwrap();
            fs::copy(held, state.join("pause.json")).unwrap();
        }
        let zone_reads = Rc::new(Cell::new(0));
        let zone = Box::new(CountingZone {
            reads: zone_reads.clone(),
        });
        fixture_in(false, temp, zone, zone_reads)
    }
    #[test]
    fn until_resumed_survives_a_restart_and_captures_nothing() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.pause(0);
        let mut after = restarted(&f);
        assert!(after.observer.state.paused);
        initialize(&mut after);
        for _ in 0..3 {
            after.mono.set(after.mono.get() + 3600.0);
            after.wall.set(after.wall.get() + 3600.0);
            after.observer.tick().unwrap();
        }
        assert_eq!(
            after.starts.get(),
            0,
            "nothing starts while the pause is held"
        );
        assert!(after.observer.state.segment_dir.is_none());
        let published = after.states.0.borrow().last().unwrap().clone();
        assert!(published.paused);
        assert_eq!(published.pause_until, None);
        // Resume ends it, and the next restart observes.
        after.observer.resume();
        after.observer.tick().unwrap();
        assert_eq!(after.starts.get(), 1);
        let mut again = restarted(&after);
        assert!(!again.observer.state.paused);
        initialize(&mut again);
        assert_eq!(again.starts.get(), 1);
    }
    #[test]
    fn timed_pause_survives_a_restart_and_ends_at_its_original_deadline() {
        let mut f = fixture(false);
        initialize(&mut f);
        // Paused for 15 minutes, 600 seconds before the restart below.
        let restart_at = f.wall.get();
        f.wall.set(restart_at - 600.0);
        f.observer.pause(900);
        let mut after = restarted(&f);
        assert!(after.observer.state.paused);
        assert_eq!(after.observer.state.pause_until, Some(300.0));
        initialize(&mut after);
        assert_eq!(after.starts.get(), 0);
        after.wall.set(restart_at + 299.0);
        after.observer.tick().unwrap();
        assert!(after.observer.state.paused);
        // The monotonic clock has not moved (a suspend, say); the wall deadline still ends it.
        after.wall.set(restart_at + 300.0);
        after.observer.tick().unwrap();
        assert!(!after.observer.state.paused);
        assert_eq!(after.starts.get(), 1);
        assert!(
            !after
                .observer
                .config
                .state_dir()
                .join("pause.json")
                .exists()
        );
    }
    #[test]
    fn timed_pause_restarted_after_its_deadline_observes() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.wall.set(f.wall.get() - 1_000.0);
        f.observer.pause(900);
        let mut after = restarted(&f);
        assert!(!after.observer.state.paused);
        initialize(&mut after);
        assert_eq!(after.starts.get(), 1);
        assert!(
            !after
                .observer
                .config
                .state_dir()
                .join("pause.json")
                .exists()
        );
    }
    #[test]
    fn pause_closes_before_publishing_even_when_video_stop_fails() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.backends.video.fail_stop = true;
        f.observer.backends.audio.chunks.push_back(chunk(0.002));
        assert!(!f.observer.pause(0));
        assert!(!f.observer.resume());
        assert!(f.observer.shutdown().is_err());
        assert_eq!(f.writes.0.borrow().len(), 1);
        assert!(f.audio_stopped.get());
        assert!(f.states.0.borrow().last().unwrap().paused);
    }
    #[test]
    fn paused_finalize_saves_three_hits_with_capture_length_and_timed_pause_resumes() {
        let mut f = fixture(false);
        initialize(&mut f);
        for _ in 0..3 {
            f.observer.backends.audio.chunks.push_back(chunk(0.02));
            f.observer.tick().unwrap()
        }
        f.wall.set(f.wall.get() + 999.0);
        f.mono.set(f.mono.get() + 4.0);
        f.observer.pause(5);
        f.mono.set(f.mono.get() + 4.0);
        f.observer.tick().unwrap();
        assert!(f.observer.state.paused);
        f.mono.set(f.mono.get() + 1.0);
        f.observer.tick().unwrap();
        assert!(!f.observer.state.paused);
        assert_eq!(f.writes.0.borrow().len(), 1);
        // The wall jump does not stretch the length: four seconds of capture ran.
        assert!(f.events.completed.borrow()[0].key.ends_with("_4"))
    }
    // observer.py:663-733 restarts on the same tick; this waits for a fresh poll.
    // A failed restart leaves the app running and tries again later.
    #[test]
    fn watchdog_active_restarts_after_a_fresh_poll_and_failure_backs_off() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.backends.video.healthy = false;
        f.observer.backends.video.fail_start = true;
        f.observer.tick().unwrap();
        assert_eq!(f.stops.get(), 1);
        assert_eq!(f.starts.get(), 1);
        assert_eq!(f.observer.state.mode, Mode::Idle);
        f.mono.set(f.mono.get() + 5.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 1);
        f.mono.set(f.mono.get() + 5.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 2);
        assert_eq!(f.observer.state.mode, Mode::Idle);
        f.mono.set(f.mono.get() + 9.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 2, "the first retry waits its full interval");
        f.mono.set(f.mono.get() + 2.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 3);
        f.mono.set(f.mono.get() + 15.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 3, "each failure waits longer than the last");
        f.mono.set(f.mono.get() + 6.0);
        f.observer.backends.video.fail_start = false;
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 4);
        assert_eq!(f.observer.state.mode, Mode::Screencast);
        assert_eq!(f.observer.state.video_start_failures, 0);
    }
    // No Python ancestor: the stream ends as the desktop locks, and the lock is
    // only reported on the next poll. Nothing asks the locked desktop for the screen.
    #[test]
    fn video_ending_before_the_lock_is_reported_is_not_restarted_into_the_lock() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.backends.video.healthy = false;
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 1);
        for _ in 0..4 {
            f.mono.set(f.mono.get() + 5.0);
            f.observer.backends.activity.0.push_back(Ok(idle()));
            f.observer.tick().unwrap();
        }
        assert_eq!(f.starts.get(), 1);
        assert_eq!(f.observer.state.mode, Mode::Idle);
        f.observer.backends.video.healthy = true;
        f.mono.set(f.mono.get() + 5.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 2);
        assert_eq!(f.observer.state.mode, Mode::Screencast)
    }
    // No 1:1 Python ancestor: unhealthy idle continues audio-only.
    #[test]
    fn watchdog_idle_continues_audio_only() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.backends.video.healthy = false;
        f.observer.backends.activity.0.push_back(Ok(idle()));
        f.observer.tick().unwrap();
        assert_eq!(f.observer.state.mode, Mode::Idle)
    }
    // real Observer state branches all flow through run::tick_once's single watchdog point.
    #[test]
    fn runtime_watchdog_covers_real_observer_state_matrix() {
        use crate::run::{ServiceNotifier, tick_once};
        struct Notifier(std::sync::atomic::AtomicUsize);
        impl ServiceNotifier for Notifier {
            fn ready(&self) -> io::Result<()> {
                Ok(())
            }
            fn watchdog(&self) -> io::Result<()> {
                self.0.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
                Ok(())
            }
            fn stopping(&self) -> io::Result<()> {
                Ok(())
            }
        }
        let notifier = Notifier(std::sync::atomic::AtomicUsize::new(0));

        let mut timed = fixture(false);
        initialize(&mut timed);
        timed.observer.pause(30);
        tick_once(&notifier, || timed.observer.tick()).unwrap();

        let mut indefinite = fixture(false);
        initialize(&mut indefinite);
        indefinite.observer.pause(0);
        tick_once(&notifier, || indefinite.observer.tick()).unwrap();

        let mut idle_state = fixture(false);
        initialize(&mut idle_state);
        idle_state
            .observer
            .backends
            .activity
            .0
            .push_back(Ok(idle()));
        tick_once(&notifier, || idle_state.observer.tick()).unwrap();

        let mut unhealthy = fixture(false);
        initialize(&mut unhealthy);
        unhealthy.observer.backends.video.healthy = false;
        tick_once(&notifier, || unhealthy.observer.tick()).unwrap();

        assert_eq!(notifier.0.load(std::sync::atomic::Ordering::Acquire), 4);
    }
    // No 1:1 Python ancestor: startup activity failure defaults to screencast.
    #[test]
    fn startup_activity_failure_defaults_screencast_and_start_failure_keeps_running() {
        let mut f = fixture(false);
        f.observer
            .backends
            .activity
            .0
            .push_back(Err("probe".into()));
        f.observer.backends.video.fail_start = true;
        f.observer.initialize().unwrap();
        assert_eq!(f.observer.state.mode, Mode::Idle);
        assert!(f.observer.state.video_retry_after > f.mono.get());
    }
    // No 1:1 Python ancestor: empty stream lists follow initialize_screencast's RuntimeError policy.
    #[test]
    fn empty_streams_are_fatal_at_boundary_and_fall_back_on_resume() {
        let mut fatal = fixture(false);
        initialize(&mut fatal);
        fatal.observer.backends.video.empty_start = true;
        assert!(matches!(
            fatal.observer.handle_boundary(Mode::Screencast),
            Err(ObserverError::VideoStart(_))
        ));
        let mut resume = fixture(true);
        initialize(&mut resume);
        resume.observer.resume();
        resume.observer.backends.video.empty_start = true;
        resume.observer.tick().unwrap();
        assert!(resume.observer.state.segment_dir.is_some());
    }
    // No 1:1 Python ancestor: regular and resume activity failures keep mode.
    #[test]
    fn activity_failure_regular_and_resume_keep_mode() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.backends.activity.0.push_back(Err("x".into()));
        f.observer.backends.mute.0.push_back(Ok(true));
        f.observer.tick().unwrap();
        assert_eq!(f.observer.state.mode, Mode::Screencast);
        assert!(!f.observer.state.cached_is_muted);
        assert_eq!(f.observer.backends.mute.0.len(), 1);
        f.observer.finalize_segment().unwrap();
        f.observer.backends.activity.0.push_back(Err("x".into()));
        f.observer.tick().unwrap();
        assert_eq!(f.observer.state.mode, Mode::Screencast);
        assert!(!f.observer.state.cached_is_muted)
    }
    // No 1:1 Python ancestor: resume failure calls start_segment twice, potentially orphaning the first directory.
    #[test]
    fn resume_reopen_failure_falls_back_and_double_starts() {
        let mut f = fixture(true);
        initialize(&mut f);
        f.observer.resume();
        f.observer.backends.video.fail_start = true;
        f.wall_step.set(1.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 1);
        assert!(f.observer.state.segment_dir.is_some());
        assert_eq!(
            fs::read_dir(
                f.observer
                    .state
                    .segment_dir
                    .as_ref()
                    .unwrap()
                    .parent()
                    .unwrap()
            )
            .unwrap()
            .count(),
            2
        );
        assert_eq!(f.zone_reads.get(), 2);
    }
    // tests/test_observer.py::test_async_run_returns_1_when_audio_recorder_has_fatal_error
    #[test]
    fn audio_fatal_surfaces_after_clean_shutdown() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.backends.audio.fatal = Some("fatal".into());
        assert!(matches!(
            f.observer.shutdown(),
            Err(ObserverError::AudioFatal(_))
        ));
        assert!(f.audio_stopped.get());
        assert!(f.observer.state.segment_dir.is_none())
    }
    // tests/test_observer.py::test_async_run_returns_1_when_main_loop_runtime_error
    // tests/test_observer.py::test_async_run_returns_0_on_normal_main_loop_return
    // tests/test_observer.py::test_async_run_returns_0_when_audio_degraded_no_fatal
    #[test]
    fn lifecycle_maps_outcomes_and_always_cleans_after_run() {
        let f = fixture(false);
        let cleaned = Rc::new(Cell::new(false));
        let clean = cleaned.clone();
        assert_eq!(
            lifecycle(
                &f.observer.config,
                || true,
                |_, _| {},
                || Err(ObserverError::VideoStart("x".into())),
                move || {
                    clean.set(true);
                    Ok(())
                },
                || false
            ),
            1
        );
        assert!(cleaned.get());
        assert_eq!(
            lifecycle(
                &f.observer.config,
                || true,
                |_, _| {},
                || Ok(()),
                || Ok(()),
                || false
            ),
            0
        );
        let order = Rc::new(RefCell::new(Vec::new()));
        let cleaned = order.clone();
        let checked = order.clone();
        assert_eq!(
            lifecycle(
                &f.observer.config,
                || true,
                |_, _| {},
                || Ok(()),
                move || {
                    cleaned.borrow_mut().push("cleanup");
                    Ok(())
                },
                move || {
                    checked.borrow_mut().push("fatal");
                    true
                }
            ),
            1
        );
        assert_eq!(&*order.borrow(), &["cleanup", "fatal"]);
    }
    // tests/test_observer.py::test_initial_screencast_failure_runs_shutdown_and_propagates
    #[test]
    fn lifecycle_initial_capture_failure_runs_cleanup() {
        let f = fixture(false);
        let cleaned = Rc::new(Cell::new(false));
        let seen = cleaned.clone();
        let code = lifecycle(
            &f.observer.config,
            || true,
            |_, _| {},
            || Err(ObserverError::VideoStart("portal".into())),
            move || {
                seen.set(true);
                Ok(())
            },
            || false,
        );
        assert_eq!(code, 1);
        assert!(cleaned.get());
    }
    // tests/test_observer.py::test_degraded_segment_finalizes_with_video_only.
    #[test]
    fn completed_once_for_nonempty_and_none_for_empty() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.handle_boundary(Mode::Idle).unwrap();
        assert_eq!(f.events.completed.borrow().len(), 1);
        let dir = f.observer.state.segment_dir.clone().unwrap();
        f.observer.finalize_segment().unwrap();
        assert!(!dir.exists());
        assert_eq!(f.events.completed.borrow().len(), 1)
    }
    // No 1:1 Python ancestor: empty cleanup races are nonfatal like observer.py:322-330.
    #[test]
    fn empty_segment_rmdir_failure_is_nonfatal() {
        let mut f = fixture(true);
        initialize(&mut f);
        f.observer.resume();
        f.observer.backends.activity.0.push_back(Ok(idle()));
        f.observer.tick().unwrap();
        fs::create_dir(
            f.observer
                .state
                .segment_dir
                .as_ref()
                .unwrap()
                .join("racing-child"),
        )
        .unwrap();
        f.observer.finalize_segment().unwrap();
        assert!(f.events.completed.borrow().is_empty())
    }
    // tests/test_observer.py::test_hanging_redetect_does_not_block_tick
    #[test]
    fn hung_audio_probe_does_not_block_tick() {
        let mut f = fixture(false);
        initialize(&mut f);
        let handle = f.observer.backends.audio.start_hanging_probe();
        while !f
            .observer
            .backends
            .audio
            .probe_started
            .load(std::sync::atomic::Ordering::Acquire)
        {
            std::thread::yield_now();
        }
        let began = Instant::now();
        f.observer.tick().unwrap();
        assert!(began.elapsed().as_millis() < 200);
        f.observer
            .backends
            .audio
            .probe_release
            .store(true, std::sync::atomic::Ordering::Release);
        handle.join().unwrap()
    }
    // No 1:1 Python ancestor: Observer::shutdown() is the deterministic seam a signal handler will call.
    #[test]
    fn shutdown_mid_segment_saves_and_finalizes() {
        let mut f = fixture(false);
        initialize(&mut f);
        for _ in 0..3 {
            f.observer.backends.audio.chunks.push_back(chunk(0.02));
            f.observer.tick().unwrap()
        }
        f.observer.shutdown().unwrap();
        assert_eq!(f.writes.0.borrow().len(), 1);
        assert_eq!(f.events.completed.borrow().len(), 1)
    }
    // No 1:1 Python ancestor: typed backend/filesystem failures remain distinguishable.
    #[test]
    fn typed_stop_write_and_io_errors_propagate() {
        let mut stop = fixture(false);
        initialize(&mut stop);
        stop.observer.backends.video.fail_stop = true;
        assert!(matches!(
            stop.observer.shutdown(),
            Err(ObserverError::VideoStop(_))
        ));
        let mut write = fixture(false);
        initialize(&mut write);
        for _ in 0..3 {
            write.observer.backends.audio.chunks.push_back(chunk(0.02));
            write.observer.tick().unwrap();
        }
        write.observer.backends.writer.1.set(true);
        assert!(matches!(
            write.observer.shutdown(),
            Err(ObserverError::AudioWrite(_))
        ));
        let mut io = fixture(true);
        io.observer.resume();
        fs::write(io.observer.config.captures_dir(), b"blocker").unwrap();
        let result = io.observer.tick();
        assert!(matches!(result, Err(ObserverError::Io(_))), "{result:?}");
    }
    // No 1:1 Python ancestor: first/60s/paused stats and snapshot.
    #[test]
    fn stats_first_tick_then_sixty_seconds_and_while_paused() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.pause(0);
        f.observer.tick().unwrap();
        assert_eq!(f.observer.state.last_stats_refresh, 0.0);
        assert_eq!(f.stats.0.get(), 1);
        f.mono.set(59.0);
        f.observer.tick().unwrap();
        assert_eq!(f.observer.state.last_stats_refresh, 0.0);
        assert_eq!(f.stats.0.get(), 1);
        f.mono.set(60.0);
        f.observer.tick().unwrap();
        assert_eq!(f.observer.state.last_stats_refresh, 60.0);
        assert_eq!(f.stats.0.get(), 2);
        assert_eq!(f.states.0.borrow().last().unwrap().captures_today, 2)
    }
    // tests/test_observer.py::test_pause_state_fields_exist; ordered subscription.
    #[test]
    fn subscriber_observes_pause_resume_in_order() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.pause(0);
        f.observer.resume();
        f.observer.backends.activity.0.push_back(Ok(idle()));
        f.observer.tick().unwrap();
        let states = f.states.0.borrow();
        assert_eq!(
            states
                .iter()
                .map(|s| (s.mode, s.paused, s.segment_open))
                .collect::<Vec<_>>(),
            vec![
                (Mode::Screencast, false, true),
                (Mode::Idle, true, false),
                (Mode::Idle, false, false),
                (Mode::Idle, false, true)
            ]
        );
        assert_eq!(states.last().unwrap().total_size_mb, 7)
    }
    // tests/test_observer.py::test_async_run_returns_0_on_normal_main_loop_return
    // tests/test_observer.py::test_async_run_returns_1_and_skips_recovery_when_setup_fails
    #[test]
    fn recovery_runs_once_with_interval_and_skips_setup_failure() {
        let f = fixture(false);
        let calls = Rc::new(RefCell::new(Vec::new()));
        let recorded = calls.clone();
        assert_eq!(
            lifecycle(
                &f.observer.config,
                || true,
                move |path, ceiling| recorded.borrow_mut().push((path.to_path_buf(), ceiling)),
                || Ok(()),
                || Ok(()),
                || false
            ),
            0
        );
        assert_eq!(&*calls.borrow(), &[(f.observer.config.captures_dir(), 300)]);
        let skipped = Rc::new(Cell::new(0));
        let seen = skipped.clone();
        assert_eq!(
            lifecycle(
                &f.observer.config,
                || false,
                move |_, _| seen.set(seen.get() + 1),
                || Ok(()),
                || Ok(()),
                || false
            ),
            1
        );
        assert_eq!(skipped.get(), 0)
    }
    // audit imports rather than prose, so comments cannot false-positive.
    #[test]
    fn observer_dependency_surface_contains_no_network_backend() {
        let source = include_str!("observer.rs");
        let mut uses = Vec::new();
        let mut current = String::new();
        for line in source.lines().map(str::trim) {
            if !current.is_empty() || line.starts_with("use ") {
                current.push_str(line);
            }
            if !current.is_empty() && line.ends_with(';') {
                uses.push(std::mem::take(&mut current));
            }
        }
        for forbidden in ["reqwest", "hyper", "socket", "upload", "sync"] {
            assert!(
                !uses.iter().any(|statement| statement.contains(forbidden)),
                "{forbidden}"
            );
        }
    }

    fn sidecar(dir: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(dir.join(".metadata")).unwrap()).unwrap()
    }

    // The sidecar is written once when the segment opens; ticks leave it alone.
    #[test]
    fn ticks_leave_the_open_sidecar_alone() {
        let mut f = fixture(false);
        f.observer.backends.activity.0.push_back(Ok(idle()));
        initialize(&mut f);
        let dir = f.observer.state.segment_dir.clone().unwrap();
        let written = fs::read(dir.join(".metadata")).unwrap();
        assert_eq!(sidecar(&dir)["start_timestamp"], 1_700_000_000.0);
        fs::write(dir.join("planted.bin"), b"abcd").unwrap();
        fs::write(dir.join(".metadata"), b"sentinel").unwrap();
        for _ in 0..10 {
            f.wall.set(f.wall.get() + 5.0);
            f.observer.backends.activity.0.push_back(Ok(idle()));
            f.observer.tick().unwrap();
        }
        assert_eq!(f.observer.state.segment_dir.as_ref(), Some(&dir));
        assert_eq!(fs::read(dir.join(".metadata")).unwrap(), b"sentinel");
        assert!(!written.is_empty());
    }

    // Idle→Idle boundary that keeps planted media completes.
    #[test]
    fn idle_boundary_with_media_completes() {
        let mut f = fixture(false);
        f.observer.backends.activity.0.push_back(Ok(idle()));
        initialize(&mut f);
        fs::write(
            f.observer
                .state
                .segment_dir
                .as_ref()
                .unwrap()
                .join("kept.bin"),
            b"keep",
        )
        .unwrap();
        f.observer.backends.activity.0.push_back(Ok(idle()));
        f.mono.set(300.0);
        f.observer.tick().unwrap();
        assert_eq!(f.events.completed.borrow().len(), 1);
    }

    #[test]
    fn capture_zone_written_on_init_and_unchanged_on_tick() {
        let mut f = fixture(false);
        f.observer.backends.activity.0.push_back(Ok(idle()));
        initialize(&mut f);
        let dir = f.observer.state.segment_dir.clone().unwrap();
        let zone = crate::recovery::read_capture_zone(&dir).expect("capture zone exists");
        assert_eq!(zone.utc_offset_seconds, 46800);
        assert_eq!(zone.tz, Some("Pacific/Auckland".into()));
        let initial_bytes = fs::read(dir.join(CAPTURE_ZONE_FILENAME)).unwrap();

        // Advance wall clock and tick
        f.wall.set(1_700_000_050.0);
        f.observer.backends.activity.0.push_back(Ok(idle()));
        f.observer.tick().unwrap();

        let meta = sidecar(&dir);
        assert_eq!(meta["start_timestamp"], 1_700_000_000.0);
        let updated_bytes = fs::read(dir.join(CAPTURE_ZONE_FILENAME)).unwrap();
        assert_eq!(initial_bytes, updated_bytes);
        assert_eq!(f.zone_reads.get(), 1);
    }

    #[test]
    fn idle_boundary_with_media_preserves_capture_zone() {
        let mut f = fixture(false);
        f.observer.backends.activity.0.push_back(Ok(idle()));
        initialize(&mut f);
        let dir = f.observer.state.segment_dir.clone().unwrap();
        let initial_bytes = fs::read(dir.join(CAPTURE_ZONE_FILENAME)).unwrap();
        fs::write(dir.join("screen.webm"), b"video").unwrap();

        f.observer.backends.activity.0.push_back(Ok(idle()));
        f.mono.set(300.0);
        f.observer.tick().unwrap();
        assert_eq!(f.events.completed.borrow().len(), 1);

        let sealed_key = &f.events.completed.borrow()[0].key;
        let sealed_dir = dir.with_file_name(sealed_key);
        assert!(sealed_dir.exists());
        assert!(!sealed_dir.join(crate::recovery::METADATA_FILENAME).exists());
        let sealed_bytes = fs::read(sealed_dir.join(CAPTURE_ZONE_FILENAME)).unwrap();
        assert_eq!(initial_bytes, sealed_bytes);
    }

    #[test]
    fn pause_finalize_with_no_media_cleans_up_capture_zone() {
        let mut f = fixture(false);
        f.observer.backends.activity.0.push_back(Ok(idle()));
        initialize(&mut f);
        let dir = f.observer.state.segment_dir.clone().unwrap();
        assert!(dir.join(CAPTURE_ZONE_FILENAME).exists());

        f.observer.pause(0);
        f.observer.tick().unwrap();

        assert!(!dir.exists());
        assert!(!dir.join(CAPTURE_ZONE_FILENAME).exists());
        assert_eq!(f.events.completed.borrow().len(), 0);
    }

    #[test]
    fn repeated_hour_preserves_planted_and_finalizes_bumped() {
        use crate::segment::DeviceZoneReader;
        let temp = tempfile::tempdir().unwrap();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/zoneinfo");
        let link = temp.path().join("localtime");
        let reader = DeviceZoneReader::new(
            Some(std::ffi::OsString::from("Europe/Berlin")),
            link,
            vec![root],
        );
        let zone_reads = Rc::new(Cell::new(0));
        let mut f = fixture_in(false, temp, Box::new(reader), zone_reads);

        let planted_dir = f
            .observer
            .config
            .captures_dir()
            .join("20261025/desk/023000_300");
        fs::create_dir_all(&planted_dir).unwrap();
        fs::write(planted_dir.join("screen.webm"), b"planted media").unwrap();

        f.wall.set(1792891800.0);
        let dir = f.observer.start_segment().unwrap();
        assert_eq!(
            dir.file_name().unwrap().to_str().unwrap(),
            "023001.incomplete"
        );
        fs::write(dir.join("screen.webm"), b"new video").unwrap();

        f.wall.set(1792891800.0 + 300.0);
        f.mono.set(f.mono.get() + 300.0);
        f.observer.finalize_segment().unwrap();

        assert_eq!(
            fs::read(planted_dir.join("screen.webm")).unwrap(),
            b"planted media"
        );

        let final_dir = f
            .observer
            .config
            .captures_dir()
            .join("20261025/desk/023001_300");
        assert!(final_dir.exists());
        let zone = crate::recovery::read_capture_zone(&final_dir).unwrap();
        assert_eq!(zone.tz, Some("Europe/Berlin".into()));
        assert_eq!(zone.utc_offset_seconds, 3600);

        assert!(f.observer.start_segment().is_ok());
    }

    #[test]
    fn travel_link_retargeting() {
        use crate::segment::DeviceZoneReader;
        let temp = tempfile::tempdir().unwrap();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/zoneinfo");
        let link = temp.path().join("localtime");
        std::os::unix::fs::symlink(root.join("Asia/Kolkata"), &link).unwrap();

        let reader = DeviceZoneReader::new(None, link.clone(), vec![root.clone()]);
        let zone_reads = Rc::new(Cell::new(0));
        let mut f = fixture_in(false, temp, Box::new(reader), zone_reads);

        f.wall.set(1790706000.0);
        let dir1 = f.observer.start_segment().unwrap();
        assert_eq!(
            dir1.file_name().unwrap().to_str().unwrap(),
            "235000.incomplete"
        );
        fs::write(dir1.join("screen.webm"), b"video1").unwrap();
        f.wall.set(1790706000.0 + 300.0);
        f.mono.set(f.mono.get() + 300.0);
        f.observer.finalize_segment().unwrap();

        let final_dir1 = f
            .observer
            .config
            .captures_dir()
            .join("20260929/desk/235000_300");
        assert!(final_dir1.exists());
        let zone1 = crate::recovery::read_capture_zone(&final_dir1).unwrap();
        assert_eq!(zone1.tz, Some("Asia/Kolkata".into()));
        assert_eq!(zone1.utc_offset_seconds, 19800);

        fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(root.join("Pacific/Auckland"), &link).unwrap();

        f.wall.set(1790706300.0);
        let dir2 = f.observer.start_segment().unwrap();
        let expected_dir2 = f
            .observer
            .config
            .captures_dir()
            .join("20260930/desk/072500.incomplete");
        assert_eq!(dir2, expected_dir2);
        let zone2 = crate::recovery::read_capture_zone(&dir2).unwrap();
        assert_eq!(zone2.tz, Some("Pacific/Auckland".into()));
        assert_eq!(zone2.utc_offset_seconds, 46800);
    }

    #[test]
    fn one_read_per_new_segment() {
        let mut f = fixture(false);
        assert_eq!(f.zone_reads.get(), 0);

        let _dir1 = f.observer.start_segment().unwrap();
        assert_eq!(f.zone_reads.get(), 1);

        let _dir1_again = f.observer.start_segment().unwrap();
        assert_eq!(f.zone_reads.get(), 1);

        f.observer.finalize_segment().unwrap();
        f.wall.set(f.wall.get() + 10.0);
        let _dir2 = f.observer.start_segment().unwrap();
        assert_eq!(f.zone_reads.get(), 2);
    }

    #[test]
    fn chained_stem_bump() {
        let mut f = fixture(false);
        f.wall.set(1704076200.0);
        let base = f.observer.config.captures_dir().join("20240101/desk");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir(base.join("023000_300")).unwrap();
        fs::create_dir(base.join("023001_300")).unwrap();

        let dir = f.observer.start_segment().unwrap();
        assert_eq!(
            dir.file_name().unwrap().to_str().unwrap(),
            "023002.incomplete"
        );
    }

    #[test]
    fn failed_dir_alone_bumps() {
        let mut f = fixture(false);
        f.wall.set(1704076200.0);
        let base = f.observer.config.captures_dir().join("20240101/desk");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir(base.join("023000.failed")).unwrap();

        let dir = f.observer.start_segment().unwrap();
        assert_eq!(
            dir.file_name().unwrap().to_str().unwrap(),
            "023001.incomplete"
        );

        let mut f2 = fixture(false);
        f2.wall.set(1704076200.0);
        let base2 = f2.observer.config.captures_dir().join("20240101/desk");
        fs::create_dir_all(&base2).unwrap();
        fs::create_dir(base2.join("023000_300.failed")).unwrap();

        let dir2 = f2.observer.start_segment().unwrap();
        assert_eq!(
            dir2.file_name().unwrap().to_str().unwrap(),
            "023001.incomplete"
        );
    }

    #[test]
    fn midnight_rollover_bump() {
        let mut f = fixture(false);
        f.wall.set(1798761599.0);
        let base = f.observer.config.captures_dir().join("20261231/desk");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir(base.join("235959_300")).unwrap();

        let dir = f.observer.start_segment().unwrap();
        let expected_dir = f
            .observer
            .config
            .captures_dir()
            .join("20270101/desk/000000.incomplete");
        assert_eq!(dir, expected_dir);
        let meta = sidecar(&dir);
        assert_eq!(meta["start_timestamp"], 1798761599.0);
        let zone = crate::recovery::read_capture_zone(&dir).unwrap();
        assert_eq!(zone.tz, Some("Pacific/Auckland".into()));
        assert_eq!(zone.utc_offset_seconds, 46800);

        fs::write(dir.join("screen.webm"), b"video").unwrap();
        f.wall.set(1798761599.0 + 300.0);
        f.mono.set(f.mono.get() + 300.0);
        f.observer.finalize_segment().unwrap();

        let final_dir = f
            .observer
            .config
            .captures_dir()
            .join("20270101/desk/000000_300");
        assert!(final_dir.exists());
    }

    #[test]
    fn negative_twin_different_stream_or_day_does_not_bump() {
        let mut f = fixture(false);
        f.wall.set(1704076200.0);
        let other_stream = f.observer.config.captures_dir().join("20240101/room");
        fs::create_dir_all(&other_stream).unwrap();
        fs::create_dir(other_stream.join("023000_300")).unwrap();

        let other_day = f.observer.config.captures_dir().join("20240102/desk");
        fs::create_dir_all(&other_day).unwrap();
        fs::create_dir(other_day.join("023000_300")).unwrap();

        let dir = f.observer.start_segment().unwrap();
        assert_eq!(
            dir.file_name().unwrap().to_str().unwrap(),
            "023000.incomplete"
        );
    }

    #[test]
    fn resume_reopen_bumped_stem_same_second() {
        let mut f = fixture(true);
        initialize(&mut f);
        f.observer.resume();

        let (day, time) = ("20231114", "221320");
        let base = f.observer.config.captures_dir().join(day).join("desk");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir(base.join(format!("{time}_300"))).unwrap();

        f.observer.backends.video.fail_start = true;
        f.wall_step.set(0.0);
        f.observer.tick().unwrap();

        assert_eq!(f.starts.get(), 1);
        assert!(f.observer.state.segment_dir.is_some());
        let seg_dir = f.observer.state.segment_dir.clone().unwrap();
        assert_eq!(
            seg_dir.file_name().unwrap().to_str().unwrap(),
            "221321.incomplete"
        );
        assert_eq!(
            fs::read_dir(seg_dir.parent().unwrap())
                .unwrap()
                .filter(|e| e
                    .as_ref()
                    .unwrap()
                    .file_name()
                    .to_str()
                    .unwrap()
                    .ends_with(".incomplete"))
                .count(),
            1
        );
        let zone_path = seg_dir.join(".capture_zone");
        let zone_bytes = fs::read(&zone_path).unwrap();
        let reopened = f.observer.start_segment().unwrap();
        assert_eq!(reopened, seg_dir);
        assert_eq!(fs::read(&zone_path).unwrap(), zone_bytes);
        assert_eq!(f.zone_reads.get(), 1);
    }

    struct CountingForeground {
        reads: Rc<Cell<usize>>,
        title_reads: Rc<Cell<usize>>,
        app: String,
    }

    impl crate::activity_source::ForegroundProvider for CountingForeground {
        fn read_foreground(
            &mut self,
            want_title: bool,
            _: &crate::activity::ActivityFacts,
        ) -> crate::activity_source::ForegroundRead {
            if want_title {
                self.title_reads.set(self.title_reads.get() + 1);
            } else {
                self.reads.set(self.reads.get() + 1);
            }
            crate::activity_source::ForegroundRead::Window(
                crate::activity_source::ForegroundWindow {
                    app: self.app.clone(),
                    app_id: None,
                    title: None,
                    pid: None,
                    window_id: 0,
                    window_token: String::new(),
                },
            )
        }
    }

    fn install_notes(
        f: &mut Fixture,
        source: bool,
    ) -> (
        std::sync::Arc<crate::activity_source::ActivityFault>,
        Rc<Cell<usize>>,
    ) {
        let pref_config = Config {
            activity_source: source,
            ..Config::default()
        };
        let reads = Rc::new(Cell::new(0));
        let fault = std::sync::Arc::new(crate::activity_source::ActivityFault::new());
        f.observer.install_activity(
            std::sync::Arc::new(crate::activity_prefs::ActivityPrefs::new(&pref_config)),
            std::sync::Arc::clone(&fault),
            std::sync::Arc::new(std::sync::Mutex::new(
                crate::activity_source::CapabilityStatus::default(),
            )),
            Box::new(CountingForeground {
                reads: reads.clone(),
                title_reads: Rc::new(Cell::new(0)),
                app: "Notes".into(),
            }),
        );
        f.observer.config.activity_only = true;
        (fault, reads)
    }

    fn activity_jsonl_paths(root: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut found = Vec::new();
        let captures = root.join("captures");
        if !captures.exists() {
            return found;
        }
        for day in fs::read_dir(&captures).unwrap().flatten() {
            for stream in fs::read_dir(day.path()).unwrap().flatten() {
                for segment in fs::read_dir(stream.path()).unwrap().flatten() {
                    if segment.path().is_dir() {
                        for file in fs::read_dir(segment.path()).unwrap().flatten() {
                            let name = file.file_name().to_string_lossy().into_owned();
                            if name.ends_with("_desktop_activity.jsonl") {
                                found.push(file.path());
                            }
                        }
                    }
                }
            }
        }
        found
    }

    #[test]
    fn activity_only_source_off_skips_video_and_writes_no_file() {
        let mut f = fixture(false);
        let (_fault, reads) = install_notes(&mut f, false);
        initialize(&mut f);
        f.observer.shutdown().unwrap();
        assert_eq!(f.starts.get(), 0);
        assert_eq!(reads.get(), 0);
        assert!(activity_jsonl_paths(f.observer.config.base_dir.as_path()).is_empty());
    }

    #[test]
    fn activity_only_closed_row_is_a_stable_activity_file() {
        let mut f = fixture(false);
        let (_fault, reads) = install_notes(&mut f, true);
        initialize(&mut f);
        assert_eq!(f.starts.get(), 0);
        assert!(activity_jsonl_paths(f.observer.config.base_dir.as_path()).is_empty());
        f.observer.shutdown().unwrap();
        assert_eq!(f.starts.get(), 0);
        assert!(reads.get() >= 1);
        let files = activity_jsonl_paths(f.observer.config.base_dir.as_path());
        assert_eq!(files.len(), 1);
        let name = files[0].file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.contains("_desktop_activity.jsonl"));
        assert!(
            !files[0]
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with(".incomplete")
        );
        let text = fs::read_to_string(&files[0]).unwrap();
        assert!(text.contains("Notes"));
        assert!(text.contains("\"v\":1"));
        assert!(text.contains("desktop_activity"));
        assert!(!text.contains("pairing_id"));
    }

    fn activity_rows(
        paths: &[std::path::PathBuf],
    ) -> Vec<crate::activity_writer::DesktopActivityRow> {
        let mut rows = Vec::new();
        for path in paths {
            let text = fs::read_to_string(path).unwrap();
            for line in text.lines().filter(|line| !line.is_empty()) {
                rows.push(serde_json::from_str(line).unwrap());
            }
        }
        rows
    }

    fn segment_names(root: &std::path::Path) -> Vec<String> {
        let mut names = Vec::new();
        let captures = root.join("captures");
        if !captures.exists() {
            return names;
        }
        for day in fs::read_dir(&captures).unwrap().flatten() {
            for stream in fs::read_dir(day.path()).unwrap().flatten() {
                for segment in fs::read_dir(stream.path()).unwrap().flatten() {
                    if segment.path().is_dir() {
                        names.push(segment.file_name().to_string_lossy().into_owned());
                    }
                }
            }
        }
        names.sort();
        names
    }

    fn rows_in_segment(
        root: &std::path::Path,
        segment: &str,
    ) -> Vec<crate::activity_writer::DesktopActivityRow> {
        let paths: Vec<_> = activity_jsonl_paths(root)
            .into_iter()
            .filter(|path| {
                path.parent()
                    .and_then(|parent| parent.file_name())
                    .and_then(|name| name.to_str())
                    == Some(segment)
            })
            .collect();
        activity_rows(&paths)
    }

    #[test]
    fn policy_off_and_on_between_ticks_preserves_the_disabled_gap() {
        let mut f = fixture(false);
        install_notes(&mut f, true);
        f.wall.set(0.0);
        initialize(&mut f);
        let prefs = f.observer.activity.as_ref().unwrap().prefs.clone();
        let policy = |source| crate::activity_prefs::ActivityPolicy {
            activity_source: source,
            activity_titles: false,
            activity_urls: false,
            activity_exclude_apps: Vec::new(),
            activity_exclude_titles: Vec::new(),
            activity_through_pause: false,
        };
        prefs.apply_policy_at(policy(false), 1_000);
        prefs.apply_policy_at(policy(true), 2_000);
        f.wall.set(5.0);
        f.mono.set(5.0);
        f.observer.tick().unwrap();
        f.wall.set(6.0);
        f.observer.shutdown().unwrap();
        let rows = activity_rows(&activity_jsonl_paths(f.observer.config.base_dir.as_path()));
        assert!(!rows.is_empty());
        assert!(rows.iter().any(|row| row.ts == 0 && row.end_ts == 1_000));
        assert!(
            rows.iter()
                .all(|row| row.end_ts <= 1_000 || row.ts >= 2_000)
        );
    }

    #[test]
    fn policy_change_before_shutdown_closes_at_the_saved_instant() {
        let mut f = fixture(false);
        install_notes(&mut f, true);
        f.wall.set(0.0);
        initialize(&mut f);
        let prefs = f.observer.activity.as_ref().unwrap().prefs.clone();
        prefs.apply_policy_at(
            crate::activity_prefs::ActivityPolicy {
                activity_source: false,
                activity_titles: false,
                activity_urls: false,
                activity_exclude_apps: Vec::new(),
                activity_exclude_titles: Vec::new(),
                activity_through_pause: false,
            },
            1_000,
        );
        f.wall.set(2.0);
        f.observer.shutdown().unwrap();
        let rows = activity_rows(&activity_jsonl_paths(f.observer.config.base_dir.as_path()));
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|row| row.end_ts <= 1_000));
    }

    /// Desktop activity beside screen and audio intake, from a settings file the
    /// owner has never touched except for `through_pause`.
    fn install_screen_activity(
        f: &mut Fixture,
        source: bool,
        through_pause: bool,
    ) -> (
        std::sync::Arc<crate::activity_prefs::ActivityPrefs>,
        Rc<Cell<usize>>,
    ) {
        let pref_config = Config {
            activity_source: source,
            activity_through_pause: through_pause,
            ..Config::default()
        };
        let prefs = std::sync::Arc::new(crate::activity_prefs::ActivityPrefs::new(&pref_config));
        let reads = Rc::new(Cell::new(0));
        f.observer.install_activity(
            std::sync::Arc::clone(&prefs),
            std::sync::Arc::new(crate::activity_source::ActivityFault::new()),
            std::sync::Arc::new(std::sync::Mutex::new(
                crate::activity_source::CapabilityStatus::default(),
            )),
            Box::new(CountingForeground {
                reads: reads.clone(),
                title_reads: Rc::new(Cell::new(0)),
                app: "Notes".into(),
            }),
        );
        (prefs, reads)
    }

    fn foreground_rows(f: &Fixture) -> Vec<crate::activity_writer::DesktopActivityRow> {
        activity_rows(&activity_jsonl_paths(f.observer.config.base_dir.as_path()))
            .into_iter()
            .filter(|row| {
                matches!(
                    row.payload,
                    crate::activity_writer::DesktopActivityPayload::Foreground { .. }
                )
            })
            .collect()
    }

    fn at(f: &mut Fixture, seconds: f64) {
        f.wall.set(seconds);
        f.mono.set(seconds);
    }

    #[test]
    fn default_activity_starts_with_screen_and_pauses_with_it() {
        let defaults = Config::default();
        assert!(defaults.activity_source && defaults.activity_titles);
        assert!(!defaults.activity_through_pause);
        let mut f = fixture(false);
        let (_prefs, reads) = install_screen_activity(&mut f, true, false);
        at(&mut f, 1.0);
        initialize(&mut f);
        assert_eq!(f.starts.get(), 1);
        at(&mut f, 2.0);
        f.observer.tick().unwrap();
        let before_pause = reads.get();
        assert!(before_pause >= 1, "activity runs once screen intake starts");

        at(&mut f, 3.0);
        f.observer.pause(0);
        for second in [4.0, 5.0] {
            at(&mut f, second);
            f.observer.tick().unwrap();
        }
        assert_eq!(f.stops.get(), 1, "pause stops the screen");
        assert_eq!(
            reads.get(),
            before_pause,
            "pause stops desktop activity too"
        );
        let published = f.states.0.borrow().last().cloned().unwrap();
        assert!(published.paused && !published.activity_through_pause);

        at(&mut f, 6.0);
        f.observer.resume();
        at(&mut f, 7.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 2, "resume starts the screen again");
        at(&mut f, 8.0);
        f.observer.tick().unwrap();
        assert!(
            reads.get() > before_pause,
            "resume starts desktop activity again"
        );
        f.observer.shutdown().unwrap();

        let rows = foreground_rows(&f);
        assert!(rows.iter().any(|row| row.ts >= 7_000));
        assert!(
            rows.iter()
                .all(|row| row.end_ts <= 3_000 || row.ts >= 6_000),
            "nothing is taken in while paused"
        );
    }

    // No Python ancestor: with desktop activity on, the segment that closes as the
    // session leaves records activity up to that instant, and nothing more is
    // written and no segment opens until a session is in front again.
    #[test]
    fn desktop_activity_opens_no_segment_while_no_session_is_in_front() {
        let mut f = fixture(false);
        let (_prefs, _reads) = install_screen_activity(&mut f, true, false);
        at(&mut f, 1.0);
        initialize(&mut f);
        assert_eq!(f.starts.get(), 1);
        at(&mut f, 2.0);
        f.observer.tick().unwrap();
        for _ in 0..64 {
            f.observer.backends.activity.0.push_back(Ok(away()));
        }
        at(&mut f, 3.0);
        f.observer.tick().unwrap();
        assert!(f.observer.state.segment_dir.is_none());
        assert_eq!(f.events.completed.borrow().len(), 1);
        let closed = activity_rows(&activity_jsonl_paths(f.observer.config.base_dir.as_path()));
        assert!(
            closed.iter().any(|row| row.end_ts == 3_000),
            "the closing segment records activity up to the instant the session left"
        );
        for second in [8.0, 13.0, 18.0, 23.0, 28.0] {
            at(&mut f, second);
            f.observer.tick().unwrap();
        }
        assert_eq!(
            segment_dirs(&f),
            1,
            "no segment opens while no session is in front"
        );
        assert_eq!(f.events.completed.borrow().len(), 1);
        assert_eq!(
            activity_rows(&activity_jsonl_paths(f.observer.config.base_dir.as_path())),
            closed,
            "nothing more is written while no session is in front"
        );
        f.observer.backends.activity.0.clear();
        at(&mut f, 33.0);
        f.observer.tick().unwrap();
        assert_eq!(
            f.starts.get(),
            2,
            "intake starts again when a session is back"
        );
    }

    // No Python ancestor: desktop activity alone, started with no session in front,
    // writes nothing and opens no segment until a session is in front.
    #[test]
    fn activity_only_start_with_no_session_in_front_opens_no_segment() {
        let mut f = fixture(false);
        let (_fault, _reads) = install_notes(&mut f, true);
        for _ in 0..64 {
            f.observer.backends.activity.0.push_back(Ok(away()));
        }
        at(&mut f, 1.0);
        initialize(&mut f);
        for second in [6.0, 11.0, 16.0] {
            at(&mut f, second);
            f.observer.tick().unwrap();
        }
        assert!(f.observer.state.segment_dir.is_none());
        assert_eq!(
            segment_dirs(&f),
            0,
            "no segment opens while no session is in front"
        );
        assert!(
            activity_jsonl_paths(f.observer.config.base_dir.as_path()).is_empty(),
            "nothing is written while no session is in front"
        );
        f.observer.backends.activity.0.clear();
        at(&mut f, 21.0);
        f.observer.tick().unwrap();
        assert!(
            f.observer.state.segment_dir.is_some(),
            "a segment opens when a session is back"
        );
        at(&mut f, 26.0);
        f.observer.tick().unwrap();
        f.observer.shutdown().unwrap();
        let rows = activity_rows(&activity_jsonl_paths(f.observer.config.base_dir.as_path()));
        assert!(
            !rows.is_empty(),
            "activity is written once a session is back"
        );
        assert!(
            rows.iter().all(|row| row.ts >= 21_000),
            "no row covers the time before a session was in front: {rows:?}"
        );
    }

    // No Python ancestor: a session that leaves while desktop activity runs through
    // a pause closes activity at that instant; no row spans the time away.
    #[test]
    fn leaving_during_a_kept_on_pause_closes_activity_at_that_instant() {
        let mut f = fixture(false);
        let (_prefs, _reads) = install_screen_activity(&mut f, true, true);
        at(&mut f, 1.0);
        initialize(&mut f);
        at(&mut f, 2.0);
        f.observer.tick().unwrap();
        f.observer.pause(0);
        for _ in 0..64 {
            f.observer.backends.activity.0.push_back(Ok(away()));
        }
        at(&mut f, 3.0);
        f.observer.tick().unwrap();
        for second in [8.0, 13.0, 18.0, 23.0, 28.0] {
            at(&mut f, second);
            f.observer.tick().unwrap();
        }
        f.observer.backends.activity.0.clear();
        at(&mut f, 33.0);
        f.observer.tick().unwrap();
        at(&mut f, 40.0);
        f.observer.tick().unwrap();
        f.observer.shutdown().unwrap();
        let rows = activity_rows(&activity_jsonl_paths(f.observer.config.base_dir.as_path()));
        assert!(rows.iter().any(|row| row.ts >= 33_000), "activity resumes");
        assert!(
            rows.iter()
                .all(|row| row.end_ts <= 3_000 || row.ts >= 33_000),
            "no row spans the time no session was in front: {rows:?}"
        );
    }

    #[test]
    fn activity_turned_off_never_runs() {
        for through_pause in [false, true] {
            let mut f = fixture(false);
            let (_prefs, reads) = install_screen_activity(&mut f, false, through_pause);
            at(&mut f, 1.0);
            initialize(&mut f);
            for second in [2.0, 3.0] {
                at(&mut f, second);
                f.observer.tick().unwrap();
            }
            f.observer.pause(0);
            for second in [4.0, 5.0] {
                at(&mut f, second);
                f.observer.tick().unwrap();
            }
            f.observer.resume();
            at(&mut f, 6.0);
            f.observer.tick().unwrap();
            f.observer.shutdown().unwrap();
            assert_eq!(f.starts.get(), 2, "screen intake is unaffected");
            assert_eq!(reads.get(), 0);
            assert!(activity_jsonl_paths(f.observer.config.base_dir.as_path()).is_empty());
        }
    }

    #[cfg(feature = "glow")]
    #[test]
    fn glow_requires_a_fresh_unlocked_same_session() {
        let mut f = fixture(false);
        let obs = &mut f.observer;
        obs.state.glow_held = true;
        let now = std::time::Instant::now();
        obs.backends.activity.2.sampled = Some(now);
        assert_eq!(obs.glow_epoch(), None);
        obs.backends.activity.2.bound.logind_lock = true;
        let epoch = obs.glow_epoch().unwrap();
        obs.backends.activity.0.push_back(Ok(idle()));
        assert_eq!(obs.glow_epoch(), None);
        obs.backends.activity.2.sampled = Some(now - std::time::Duration::from_secs(3));
        assert_eq!(obs.glow_epoch(), None);
        obs.backends.activity.2.sampled = Some(now);
        obs.backends.activity.2.session_epoch = epoch + 1;
        assert_eq!(obs.glow_epoch(), None);
        obs.backends.activity.0.push_back(Ok(ActivityState {
            session_epoch: epoch + 1,
            ..active()
        }));
        assert_eq!(obs.glow_epoch(), Some(epoch + 1));
    }

    #[cfg(feature = "glow")]
    #[test]
    fn glow_names_the_screen_lock_only_when_nothing_answers_for_it() {
        let mut f = fixture(false);
        let obs = &mut f.observer;
        // Never sampled: it may only be early.
        assert_eq!(obs.glow_lock_unseen(), None);
        let now = std::time::Instant::now();
        obs.backends.activity.2.sampled = Some(now);
        obs.backends.activity.2.lock_lookups.desktop = "lxqt".into();
        let report = obs.glow_lock_unseen().unwrap();
        assert!(
            report.starts_with("desktop: lxqt\nasked: org.freedesktop.ScreenSaver"),
            "{report}"
        );
        assert!(!report.contains("login1"), "{report}");
        obs.backends.activity.2.lock_lookups.errors = vec!["a lock lookup was refused".into()];
        assert!(obs.glow_lock_unseen().unwrap().ends_with("was refused"));
        // A lookup that ran out of time may answer next time.
        obs.backends
            .activity
            .2
            .lock_lookups
            .errors
            .push(format!("a lock lookup {} 2s", crate::activity::TIMED_OUT));
        assert_eq!(obs.glow_lock_unseen(), None);
        obs.backends.activity.2.lock_lookups.errors.clear();
        obs.backends.activity.2.bound.logind_lock = true;
        assert_eq!(obs.glow_lock_unseen(), None);
        obs.backends.activity.2.bound.logind_lock = false;
        obs.backends.activity.2.sampled = now.checked_sub(crate::activity::POLL_INTERVAL * 3);
        assert_eq!(obs.glow_lock_unseen(), None);
        obs.backends.activity.2.sampled = Some(std::time::Instant::now());
        obs.backends.activity.2.session_epoch += 1;
        assert_eq!(obs.glow_lock_unseen(), None);
    }

    #[cfg(feature = "glow")]
    #[test]
    fn glow_hold_wins_over_pause_expiration_and_restart() {
        let mut f = fixture(false);
        let (_prefs, reads) = install_screen_activity(&mut f, true, true);
        at(&mut f, 1.);
        initialize(&mut f);
        at(&mut f, 2.);
        f.observer.tick().unwrap();
        assert!(f.observer.hold_for_glow().unwrap());
        assert!(f.observer.backends.audio.stopped.get());
        assert_eq!(f.stops.get(), 1);
        let count = reads.get();
        assert!(count > 0);
        f.observer.pause(1);
        at(&mut f, 5.);
        f.observer.tick().unwrap();
        f.observer.retry_screen().unwrap();
        f.observer.set_desktop_capture(false).unwrap();
        f.observer.set_desktop_capture(true).unwrap();
        f.observer.resume();
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 1);
        assert_eq!(reads.get(), count);
        f.observer.release_glow();
        at(&mut f, 8.);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 2);
        f.observer.backends.audio.fatal = Some("detached".into());
        assert!(!f.observer.hold_for_glow().unwrap());
    }

    #[test]
    fn activity_kept_on_through_pause_runs_while_screen_and_audio_pause() {
        let mut f = fixture(false);
        let (_prefs, reads) = install_screen_activity(&mut f, true, true);
        at(&mut f, 1.0);
        initialize(&mut f);
        at(&mut f, 2.0);
        f.observer.tick().unwrap();
        let before_pause = reads.get();
        assert!(before_pause >= 1);

        at(&mut f, 3.0);
        f.observer.pause(0);
        at(&mut f, 4.0);
        f.observer.tick().unwrap();
        assert_eq!(f.stops.get(), 1, "pause still stops the screen");
        let published = f.states.0.borrow().last().cloned().unwrap();
        assert!(published.paused && published.activity_through_pause);
        let in_pause = reads.get();
        assert!(in_pause > before_pause, "desktop activity keeps going");
        at(&mut f, 5.0);
        f.observer.tick().unwrap();
        assert!(reads.get() > in_pause);
        assert_eq!(f.starts.get(), 1, "the screen stays off while paused");

        at(&mut f, 6.0);
        f.observer.resume();
        at(&mut f, 7.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 2);
        assert!(!f.states.0.borrow().last().unwrap().activity_through_pause);
        at(&mut f, 8.0);
        f.observer.shutdown().unwrap();

        // Three segments: screen and audio, activity alone through the pause, then
        // screen and audio again. The paused one carries no screen.
        let root = f.observer.config.base_dir.clone();
        let names = segment_names(&root);
        assert_eq!(names.len(), 3, "{names:?}");
        let paused_segment = &names[1];
        let paused_dir = fs::read_dir(root.join("captures"))
            .unwrap()
            .flatten()
            .flat_map(|day| fs::read_dir(day.path().join("desk")).unwrap().flatten())
            .map(|entry| entry.path())
            .find(|path| path.file_name().unwrap().to_string_lossy() == paused_segment.as_str())
            .unwrap();
        assert!(!paused_dir.join("screen.webm").exists());
        assert!(!rows_in_segment(&root, paused_segment).is_empty());

        // The interval carries across both boundaries without a gap.
        let mut rows = foreground_rows(&f);
        rows.sort_by_key(|row| row.ts);
        assert_eq!(rows.first().unwrap().ts, 2_000);
        assert_eq!(rows.last().unwrap().end_ts, 8_000);
        for pair in rows.windows(2) {
            assert_eq!(pair[0].end_ts, pair[1].ts, "{rows:?}");
        }
    }

    #[test]
    fn activity_kept_on_through_pause_runs_without_the_screen() {
        // Starting paused, the screen never starts; desktop activity still runs.
        let mut f = fixture(true);
        let (prefs, reads) = install_screen_activity(&mut f, true, true);
        at(&mut f, 1.0);
        initialize(&mut f);
        for second in [2.0, 3.0] {
            at(&mut f, second);
            f.observer.tick().unwrap();
        }
        assert_eq!(f.starts.get(), 0);
        let running = reads.get();
        assert!(running >= 1);

        // The owner turns the choice back off while paused: activity stops then.
        prefs.apply_policy_at(
            crate::activity_prefs::ActivityPolicy {
                activity_through_pause: false,
                ..crate::activity_prefs::ActivityPolicy::from_config(&Config::default())
            },
            3_500,
        );
        for second in [4.0, 5.0] {
            at(&mut f, second);
            f.observer.tick().unwrap();
        }
        assert_eq!(reads.get(), running);
        assert_eq!(f.starts.get(), 0);
        f.observer.shutdown().unwrap();
        let rows = foreground_rows(&f);
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|row| row.end_ts <= 4_000), "{rows:?}");
    }

    #[test]
    fn pause_seals_activity_at_the_pause_instant() {
        let mut f = fixture(false);
        let (_fault, reads) = install_notes(&mut f, true);
        f.wall.set(1.0);
        initialize(&mut f);
        let after_init = reads.get();
        assert!(after_init >= 1);
        f.observer.pause(0);
        assert_eq!(reads.get(), after_init);
        f.wall.set(5.0);
        f.mono.set(5.0);
        f.observer.tick().unwrap();
        assert_eq!(reads.get(), after_init);
        let rows = activity_rows(&activity_jsonl_paths(f.observer.config.base_dir.as_path()));
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|row| row.end_ts == 1_000));
    }

    #[test]
    fn resume_does_not_continue_a_paused_interval() {
        let mut f = fixture(false);
        let (_fault, reads) = install_notes(&mut f, true);
        f.wall.set(0.0);
        initialize(&mut f);
        let after_init = reads.get();
        f.wall.set(1.0);
        f.observer.pause(0);
        assert_eq!(reads.get(), after_init);
        f.wall.set(2.0);
        f.observer.resume();
        assert_eq!(reads.get(), after_init);
        f.wall.set(5.0);
        f.mono.set(5.0);
        f.observer.tick().unwrap();
        let rows = activity_rows(&activity_jsonl_paths(f.observer.config.base_dir.as_path()));
        assert!(!rows.is_empty());
        assert!(
            rows.iter()
                .all(|row| row.end_ts <= 1_000 || row.ts >= 2_000)
        );
        assert!(rows.iter().all(|row| row.ts < 2_000));
    }

    #[test]
    fn activity_only_segments_split_on_the_interval_without_a_gap() {
        let mut f = fixture(false);
        let (_fault, _reads) = install_notes(&mut f, true);
        initialize(&mut f);
        let root = f.observer.config.base_dir.clone();
        assert!(
            segment_names(&root)
                .iter()
                .any(|name| name == "221320.incomplete")
        );
        assert!(activity_jsonl_paths(&root).is_empty());
        assert_eq!(f.starts.get(), 0);

        f.wall.set(1_700_000_300.0);
        f.mono.set(300.0);
        f.observer.tick().unwrap();
        let names = segment_names(&root);
        assert!(names.iter().any(|name| name == "221320_300"));
        assert!(names.iter().any(|name| name == "221820.incomplete"));
        let boundary = 1_700_000_300_000;
        let first = rows_in_segment(&root, "221320_300");
        assert!(!first.is_empty());
        assert!(first.iter().all(|row| row.end_ts == boundary));
        let next = root
            .join("captures")
            .join("20231114")
            .join("desk")
            .join("221820.incomplete");
        let meta: Value =
            serde_json::from_str(&fs::read_to_string(next.join(".metadata")).unwrap()).unwrap();
        assert_eq!(meta["start_timestamp"].as_f64(), Some(1_700_000_300.0));

        f.wall.set(1_700_000_600.0);
        f.mono.set(600.0);
        f.observer.tick().unwrap();
        let second = rows_in_segment(&root, "221820_300");
        assert!(!second.is_empty());
        assert!(
            second
                .iter()
                .all(|row| row.ts == boundary && row.end_ts == 1_700_000_600_000)
        );
        assert_eq!(f.starts.get(), 0);
    }

    #[test]
    fn activity_write_failure_sets_payload_free_fault() {
        let mut f = fixture(false);
        let (fault, _reads) = install_notes(&mut f, true);
        initialize(&mut f);
        let dir = f.observer.config.base_dir.join("221320.incomplete");
        fs::create_dir_all(&dir).unwrap();
        let mut perms = fs::metadata(&dir).unwrap().permissions();
        perms.set_mode(0o555);
        fs::set_permissions(&dir, perms).unwrap();
        f.observer.state.segment_dir = Some(dir.clone());
        let result = f.observer.shutdown();
        if dir.exists() {
            let mut perms = fs::metadata(&dir).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&dir, perms).unwrap();
        }
        match result {
            Err(ObserverError::Io(message)) => {
                assert_eq!(message, "activity-write-failed");
                assert!(!message.contains("Notes"));
            }
            other => panic!("expected an activity write failure, got {other:?}"),
        }
        assert_eq!(
            fault.token().as_deref(),
            Some(crate::activity_source::ACTIVITY_FAULT)
        );
        assert!(fs::read_dir(&dir).unwrap().flatten().all(|entry| {
            !entry
                .file_name()
                .to_string_lossy()
                .ends_with("_desktop_activity.jsonl")
        }));
        f.observer.shutdown().unwrap();
        let mut files = Vec::new();
        for entry in fs::read_dir(f.observer.config.base_dir.as_path())
            .unwrap()
            .flatten()
        {
            if !entry.path().is_dir() {
                continue;
            }
            for file in fs::read_dir(entry.path()).unwrap().flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                if name.ends_with("_desktop_activity.jsonl") {
                    files.push(file.path());
                }
            }
        }
        assert_eq!(files.len(), 1);
        let text = fs::read_to_string(&files[0]).unwrap();
        assert_eq!(text.matches("Notes").count(), 1);
        let lines: Vec<_> = text.lines().filter(|line| !line.is_empty()).collect();
        let mut unique = lines.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), lines.len());
        assert!(!text.contains("pairing_id"));
    }

    #[test]
    fn desktop_capture_off_opens_nothing_with_a_session_in_front() {
        let mut f = fixture(false);
        f.observer.config.desktop_capture = false;
        f.observer.config.audio_capture = false;
        initialize(&mut f);
        for _ in 0..3 {
            f.observer.backends.activity.0.push_back(Ok(active()));
            f.mono.set(f.mono.get() + 5.0);
            f.observer.tick().unwrap();
        }
        assert_eq!(f.starts.get(), 0, "no screen sharing starts");
        assert_eq!(segment_dirs(&f), 0);
        assert!(f.events.completed.borrow().is_empty());
    }

    #[test]
    fn audio_changes_leave_a_granted_screen_alone_and_do_not_count_the_gap() {
        let mut f = fixture(false);
        f.observer.config.audio_capture = false;
        initialize(&mut f);
        let start = f.mono.get();
        for seconds in [3.0, 9.0] {
            f.mono.set(start + seconds);
            f.observer.set_inputs(true, true).unwrap();
            f.observer.tick().unwrap();
            assert!(!f.observer.backends.audio.stopped.get());
            assert_eq!(
                f.observer.state.frames.len(),
                seconds as usize * crate::chunking::SAMPLE_RATE as usize * 2
            );
            for _ in 0..3 {
                f.observer.backends.audio.chunks.push_back(chunk(0.5));
                f.observer.backends.mute.0.push_back(Ok(seconds == 3.0));
                f.observer.tick().unwrap();
            }
            f.observer.set_inputs(true, false).unwrap();
            f.observer.tick().unwrap();
            assert_eq!((f.starts.get(), f.stops.get()), (1, 0));
        }
        assert!(f.observer.state.segment_is_muted);
        let kept = f.observer.state.frames.len() - f.observer.state.audio_padding;
        assert_eq!(kept, chunk(0.5).interleaved().len() * 6);
        f.observer.shutdown().unwrap();
        assert_eq!(
            intake(&f)["audio"]["seconds"],
            crate::source_intake::audio_seconds(kept, crate::chunking::SAMPLE_RATE)
        );
    }

    #[test]
    fn turning_screen_on_alone_starts_it_now_and_never_reads_idle() {
        use crate::tray_model::{TrayStatus, status};
        let mut f = fixture(false);
        f.observer.config.desktop_capture = false;
        f.observer.config.audio_capture = false;
        initialize(&mut f);
        assert_eq!(f.starts.get(), 0);
        f.observer.backends.video.watch = Some(f.states.0.clone());
        let before = f.states.0.borrow().len();
        f.observer.set_inputs(true, false).unwrap();
        // No tick: the switch itself starts the screen, and while it starts
        // (a share prompt can be up) the owner is told so.
        assert_eq!(f.starts.get(), 1);
        let shown = f.observer.backends.video.shown_at_start[0]
            .as_ref()
            .unwrap();
        assert_eq!(status(shown), TrayStatus::ScreenStarting);
        let seen: Vec<TrayStatus> = f.states.0.borrow()[before..].iter().map(status).collect();
        assert!(!seen.contains(&TrayStatus::Idle), "{seen:?}");
        assert_eq!(seen.last(), Some(&TrayStatus::Recording));
        assert_eq!(f.observer.backends.audio.opens, 0);
        assert!(!f.states.0.borrow().last().unwrap().audio_available);
        // The next tick does not start it a second time.
        f.mono.set(f.mono.get() + 5.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 1);
    }

    #[test]
    fn turning_audio_on_starts_it_now_beside_the_screen_or_alone() {
        for screen in [true, false] {
            let mut f = fixture(false);
            f.observer.config.desktop_capture = screen;
            f.observer.config.audio_capture = false;
            initialize(&mut f);
            let screens = f.starts.get();
            assert_eq!(f.observer.backends.audio.opens, 0);
            f.observer.set_inputs(screen, true).unwrap();
            // No tick: the switch itself starts it.
            assert_eq!(f.observer.backends.audio.opens, 1, "screen {screen}");
            assert!(f.observer.state.segment_dir.is_some());
            // The screen the owner already shared goes on as it was.
            assert_eq!((f.starts.get(), f.stops.get()), (screens, 0));
            f.mono.set(f.mono.get() + 5.0);
            f.observer.tick().unwrap();
            assert_eq!(f.observer.backends.audio.opens, 1, "screen {screen}");
        }
        // Paused, it waits for the owner to resume.
        let mut f = fixture(false);
        f.observer.config.audio_capture = false;
        initialize(&mut f);
        f.observer.pause(0);
        f.observer.set_inputs(true, true).unwrap();
        assert_eq!(f.observer.backends.audio.opens, 0);
    }

    #[test]
    fn audio_turned_on_while_paused_starts_with_the_segment_after_it() {
        let mut f = fixture(true);
        install_screen_activity(&mut f, true, true);
        f.observer.config.audio_capture = false;
        at(&mut f, 1.0);
        initialize(&mut f);
        at(&mut f, 2.0);
        f.observer.tick().unwrap();
        // Desktop activity goes on through the pause, in its own segment.
        assert!(f.observer.state.segment_dir.is_some());
        f.observer.set_inputs(true, true).unwrap();
        assert_eq!(f.observer.backends.audio.opens, 0);
        f.observer.resume();
        for second in [3.0, 8.0] {
            at(&mut f, second);
            f.observer.tick().unwrap();
        }
        assert_eq!(f.observer.backends.audio.opens, 1);
        // Audio was there from this segment's start: no silence goes before it.
        assert_eq!(f.observer.state.audio_padding, 0);
        assert!(f.observer.state.frames.is_empty());
    }

    #[test]
    fn a_declined_screen_start_reads_declined_not_starting() {
        use crate::tray_model::{ScreenStartFault, TrayStatus, status};
        let mut f = fixture(false);
        f.observer.config.desktop_capture = false;
        f.observer.config.audio_capture = false;
        initialize(&mut f);
        f.observer.backends.video.fail_start = true;
        f.observer.backends.video.fail_kind = Some(ScreenStartFailureKind::PortalDeclined);
        f.observer.set_inputs(true, false).unwrap();
        assert_eq!(f.starts.get(), 1);
        assert_eq!(
            status(f.states.0.borrow().last().unwrap()),
            TrayStatus::ScreenAttention(ScreenStartFault::PortalDeclined)
        );
    }

    #[test]
    fn audio_alone_never_opens_video_or_foreground_and_refusal_keeps_only_chosen_inputs() {
        let mut f = fixture(false);
        f.observer.config.desktop_capture = false;
        initialize(&mut f);
        assert_eq!(f.starts.get(), 0);
        assert!(f.observer.state.activity_held);
        assert_eq!(f.observer.backends.audio.opens, 1);
        f.observer.backends.video.fail_start = true;
        f.observer.backends.video.fail_kind = Some(ScreenStartFailureKind::PortalDeclined);
        f.observer.set_inputs(true, false).unwrap();
        assert!(f.observer.backends.audio.stopped.get());
        assert_eq!(f.starts.get(), 1);
        assert_eq!(f.observer.backends.audio.opens, 1);
        assert!(!f.observer.state.activity_held);
        assert!(!f.states.0.borrow().last().unwrap().audio_available);
        f.observer.set_inputs(true, true).unwrap();
        for i in 1..=4 {
            f.mono.set(i as f64 * 5.0);
            f.wall.set(f.wall.get() + 5.0);
            f.observer.backends.audio.chunks.push_back(chunk(0.5));
            f.observer.tick().unwrap();
        }
        assert!(f.states.0.borrow().last().unwrap().audio_available);
        f.observer.set_inputs(true, false).unwrap();
        assert!(f.observer.backends.audio.stopped.get());
        assert!(!f.states.0.borrow().last().unwrap().audio_available);
        assert!(f.observer.state.portal_declined_awaiting_owner);
        assert_eq!(f.starts.get(), 1);
        f.observer.set_inputs(false, false).unwrap();
        assert!(f.observer.state.activity_held);
        assert!(f.observer.state.segment_dir.is_none());
        assert_eq!(f.writes.0.borrow().len(), 1);
    }

    #[test]
    fn the_desktop_capture_switch_closes_the_open_segment_and_reopens_later() {
        let mut f = fixture(false);
        initialize(&mut f);
        assert_eq!(f.starts.get(), 1);
        f.observer.set_desktop_capture(false).unwrap();
        assert_eq!(f.stops.get(), 1);
        assert_eq!(f.events.completed.borrow().len(), 1);
        assert!(f.observer.state.segment_dir.is_none());
        f.observer.backends.activity.0.push_back(Ok(active()));
        f.mono.set(f.mono.get() + 5.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 1, "off stays off");
        f.observer.set_desktop_capture(true).unwrap();
        assert_eq!(f.starts.get(), 2, "on takes in again at once");
        f.observer.backends.activity.0.push_back(Ok(active()));
        f.mono.set(f.mono.get() + 5.0);
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), 2, "and the next tick keeps that start");
    }

    #[test]
    fn screen_start_failure_thresholds_retry_and_clear_follow_cause() {
        // Missing GStreamer component needs attention on attempt 1.
        let mut missing = fixture(false);
        missing.observer.backends.video.fail_start = true;
        missing.observer.backends.video.fail_kind = Some(ScreenStartFailureKind::MissingElements {
            elements: vec!["pipewiresrc".into()],
            pipewire: true,
        });
        missing.observer.initialize().unwrap();
        let snap = missing.states.0.borrow().last().unwrap().clone();
        assert_eq!(snap.mode, Mode::Idle);
        let failure = snap.screen_start_failure.expect("failure recorded");
        assert!(failure.needs_attention());
        assert!(!failure.retrying());

        // retry_screen clears backoff immediately, retries, and clears the fault on success.
        missing.observer.backends.video.fail_start = false;
        missing.observer.backends.video.fail_kind = None;
        missing.observer.retry_screen().unwrap();
        let recovered = missing.states.0.borrow().last().unwrap().clone();
        assert_eq!(recovered.mode, Mode::Screencast);
        assert_eq!(recovered.screen_start_failure, None);
        assert_eq!(recovered.screen_retry_seq, 1);

        // Declined portal needs attention immediately on attempt 1 and NEVER auto-retries in background.
        let mut declined = fixture(false);
        declined.observer.backends.video.fail_start = true;
        declined.observer.backends.video.fail_kind = Some(ScreenStartFailureKind::PortalDeclined);
        declined.observer.initialize().unwrap();
        let starts_after_decline = declined.starts.get();
        let first = declined
            .states
            .0
            .borrow()
            .last()
            .unwrap()
            .screen_start_failure
            .clone()
            .expect("first failure recorded");
        assert!(!first.retrying());
        assert!(first.needs_attention());
        assert_eq!(first.consecutive_failures, 1);

        // Advancing past 10s, pausing/resuming, or ticking never re-pops the portal prompt.
        declined.mono.set(declined.mono.get() + 60.0);
        declined.observer.tick().unwrap();
        assert_eq!(declined.starts.get(), starts_after_decline);
        declined.observer.pause(300);
        declined.observer.resume();
        declined.mono.set(declined.mono.get() + 60.0);
        declined.observer.tick().unwrap();
        assert_eq!(declined.starts.get(), starts_after_decline);

        // Turning desktop capture off clears the failure state and portal-declined gate.
        declined.observer.set_desktop_capture(false).unwrap();
        assert_eq!(
            declined
                .states
                .0
                .borrow()
                .last()
                .unwrap()
                .screen_start_failure,
            None
        );
        assert_eq!(declined.observer.state.video_start_failures, 0);

        // Generic StartFailed retries quietly on attempt 1, needs attention on attempt 2.
        let mut generic = fixture(false);
        generic.observer.backends.video.fail_start = true;
        generic.observer.backends.video.fail_kind = Some(ScreenStartFailureKind::StartFailed);
        generic.observer.initialize().unwrap();
        let first_generic = generic
            .states
            .0
            .borrow()
            .last()
            .unwrap()
            .screen_start_failure
            .clone()
            .expect("first generic failure recorded");
        assert!(first_generic.retrying());
        assert!(!first_generic.needs_attention());
        generic.mono.set(generic.mono.get() + 11.0);
        generic.observer.tick().unwrap();
        let second_generic = generic
            .states
            .0
            .borrow()
            .last()
            .unwrap()
            .screen_start_failure
            .clone()
            .expect("second generic failure recorded");
        assert!(!second_generic.retrying());
        assert!(second_generic.needs_attention());
        assert_eq!(second_generic.consecutive_failures, 2);

        // Resume reopen start failure records failure and sets Mode::Idle instead of Mode::Screencast.
        let mut resumed = fixture(true);
        initialize(&mut resumed);
        resumed.observer.resume();
        resumed.observer.backends.video.fail_start = true;
        resumed.observer.backends.video.fail_kind = Some(ScreenStartFailureKind::StartFailed);
        resumed.observer.tick().unwrap();
        let after_resume = resumed.states.0.borrow().last().unwrap().clone();
        assert_eq!(after_resume.mode, Mode::Idle);
        assert!(
            after_resume
                .screen_start_failure
                .as_ref()
                .is_some_and(ScreenStartFailure::retrying)
        );
    }

    #[test]
    fn finalize_removes_zero_byte_files_and_empty_segment_dir() {
        let mut f = fixture(false);
        let dir = f.observer.start_segment_at(1000.0, 100.0).unwrap();
        fs::write(dir.join("screen.webm"), b"").unwrap();
        fs::write(dir.join("audio.flac"), b"").unwrap();
        f.observer.finalize_segment().unwrap();
        assert!(!dir.exists());
        assert_eq!(segment_dirs(&f), 0);
        assert!(f.events.completed.borrow().is_empty());
    }

    #[test]
    fn portal_declined_inside_settle_window_latches_and_reopens_segment_without_repopping_video() {
        let mut f = fixture(false);
        // Start in an active session at epoch 1 so a segment is open, then trigger a
        // session-epoch change inside tick() which opens the 30s session_settle_until window.
        f.observer.backends.activity.0.push_back(Ok(ActivityState {
            session_epoch: 1,
            ..away()
        }));
        initialize(&mut f);
        f.observer.backends.video.fail_start = true;
        f.observer.backends.video.fail_kind = Some(ScreenStartFailureKind::PortalDeclined);
        f.observer.backends.activity.0.push_back(Ok(ActivityState {
            session_epoch: 2,
            ..active()
        }));
        f.observer.tick().unwrap();
        assert!(
            f.mono.get() < f.observer.state.session_settle_until,
            "test must exercise PortalDeclined while strictly inside session_settle_until"
        );
        let starts_after_decline = f.starts.get();
        let snap = f.states.0.borrow().last().unwrap().clone();
        assert!(
            snap.screen_start_failure
                .as_ref()
                .is_some_and(ScreenStartFailure::needs_attention),
            "PortalDeclined inside settle window must latch immediately"
        );

        // Subsequent ticks while STILL inside the settle window must NOT re-pop video.
        f.mono.set(f.mono.get() + 5.0);
        assert!(f.mono.get() < f.observer.state.session_settle_until);
        f.observer.backends.activity.0.push_back(Ok(ActivityState {
            session_epoch: 2,
            ..active()
        }));
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), starts_after_decline);

        // Pausing and resuming reopens the segment for audio/activity without re-popping video.
        f.observer.pause(300);
        f.observer.resume();
        f.mono.set(f.mono.get() + 60.0);
        f.observer.backends.activity.0.push_back(Ok(ActivityState {
            session_epoch: 2,
            ..active()
        }));
        f.observer.tick().unwrap();
        assert_eq!(f.starts.get(), starts_after_decline);
        assert!(
            f.observer.state.segment_dir.is_some(),
            "segment must reopen for audio/activity even while portal_declined gate holds video"
        );

        // Explicit retry_screen() invokes video.start() and clears the fault on success.
        f.observer.backends.video.fail_start = false;
        f.observer.backends.video.fail_kind = None;
        f.observer.retry_screen().unwrap();
        assert!(f.starts.get() > starts_after_decline);
        let recovered = f.states.0.borrow().last().unwrap().clone();
        assert_eq!(recovered.mode, Mode::Screencast);
        assert_eq!(recovered.screen_start_failure, None);
    }

    #[test]
    fn activity_write_failed_latches_retains_while_unwritable_and_clears_on_retry_screen() {
        use std::os::unix::fs::PermissionsExt;

        for activity_only in [false, true] {
            let mut f = fixture(false);
            let (fault, _) = install_notes(&mut f, true);
            f.observer.config.activity_only = activity_only;
            initialize(&mut f);
            // Advance clock and transition to idle so the open "Notes" interval closes into pending.
            f.mono.set(f.mono.get() + 10.0);
            f.wall.set(f.wall.get() + 10.0);
            let seg_dir = f.observer.state.segment_dir.clone().expect("open segment");
            fs::set_permissions(&seg_dir, fs::Permissions::from_mode(0o555)).unwrap();
            f.observer.backends.activity.0.push_back(Ok(idle()));

            // Tick fails persist_activity() and latches ACTIVITY_FAULT.
            let tick_result = f.observer.tick();
            if activity_only {
                tick_result.unwrap();
            } else {
                assert!(
                    matches!(
                        tick_result,
                        Err(ObserverError::Io(ref msg)) if msg == "activity-write-failed"
                    ),
                    "unwritable segment must fail handle_boundary persist_activity"
                );
            }
            assert_eq!(
                fault.token().as_deref(),
                Some(crate::activity_source::ACTIVITY_FAULT),
                "unwritable segment must latch activity-write-failed (activity_only={activity_only})"
            );

            // Calling retry_screen() while still unwritable must NOT clear the fault.
            f.observer.retry_screen().unwrap();
            assert_eq!(
                fault.token().as_deref(),
                Some(crate::activity_source::ACTIVITY_FAULT),
                "retry_screen must keep fault latched while write still fails"
            );

            // Restore permissions and call retry_screen(): flushes pending row and clears fault.
            fs::set_permissions(&seg_dir, fs::Permissions::from_mode(0o755)).unwrap();
            f.observer.retry_screen().unwrap();
            assert_eq!(
                fault.token(),
                None,
                "successful persist_activity on retry_screen must clear ActivityFault"
            );
            assert!(!activity_jsonl_paths(f.observer.config.base_dir.as_path()).is_empty());
        }
    }

    #[test]
    fn retry_screen_reprobes_session_when_desktop_unreachable() {
        let mut f = fixture(false);
        f.observer.backends.activity.0.push_back(Ok(ActivityState {
            session: SessionPresence::Unreachable,
            ..active()
        }));
        f.observer.initialize().unwrap();
        assert!(!f.observer.session_live());

        f.observer.backends.activity.0.push_back(Ok(active()));
        f.observer.retry_screen().unwrap();
        assert!(f.observer.session_live());
        let snap = f.states.0.borrow().last().unwrap().clone();
        assert_eq!(snap.mode, Mode::Screencast);
    }

    #[test]
    fn quiet_tail_is_kept_at_pause_off_and_shutdown() {
        for close in 0..3 {
            let mut f = fixture(false);
            initialize(&mut f);
            f.observer.backends.audio.chunks.push_back(chunk(0.002));
            match close {
                0 => assert!(f.observer.pause(0)),
                1 => f.observer.set_inputs(true, false).unwrap(),
                _ => {}
            }
            f.observer.shutdown().unwrap();
            assert_eq!(f.writes.0.borrow().len(), 1);
        }
    }

    fn decoded_audio(root: &Path) -> Vec<Vec<i16>> {
        let mut files = Vec::new();
        for day in fs::read_dir(root).unwrap().flatten() {
            for stream in fs::read_dir(day.path()).unwrap().flatten() {
                for segment in fs::read_dir(stream.path()).unwrap().flatten() {
                    files.push(segment.path().join("audio.flac"));
                }
            }
        }
        files.sort();
        files
            .into_iter()
            .map(|path| {
                claxon::FlacReader::open(path)
                    .unwrap()
                    .samples()
                    .map(|v| v.unwrap() as i16)
                    .collect()
            })
            .collect()
    }

    fn marker(level: f32) -> Vec<i16> {
        chunk(level)
            .interleaved()
            .iter()
            .copied()
            .map(crate::chunking::to_i16)
            .collect()
    }

    #[test]
    fn failed_drains_keep_recording_and_retry_without_new_samples() {
        let mut f = fixture(false);
        f.writes.2.set(true);
        initialize(&mut f);
        let dir = f.observer.state.segment_dir.clone().unwrap();
        let path = dir.join(crate::audio::checkpoint::NAME);
        f.observer.backends.audio.chunks.push_back(chunk(0.002));
        f.observer.tick().unwrap();
        let saved = dir.join("saved");
        fs::rename(&path, &saved).unwrap();
        fs::create_dir(&path).unwrap();
        let mut expected = marker(0.002);
        for i in 1..=6 {
            f.mono.set(f.mono.get() + 5.);
            let level = i as f32 / 100.;
            expected.extend(marker(level));
            f.observer.backends.audio.chunks.push_back(chunk(level));
            f.observer.tick().unwrap();
            assert!(f.observer.state.checkpoint_failed);
            assert_eq!(f.observer.state.segment_dir.as_ref(), Some(&dir));
            assert_eq!(f.stops.get(), 0);
        }
        fs::remove_dir(&path).unwrap();
        fs::rename(saved, &path).unwrap();
        f.observer.tick().unwrap();
        assert!(!f.observer.state.checkpoint_failed);
        assert_eq!(
            crate::audio::checkpoint::read(&fs::read(path).unwrap()).1,
            expected
        );
        f.observer.shutdown().unwrap();
        assert_eq!(
            decoded_audio(&f.observer.config.captures_dir()),
            vec![expected]
        );
    }

    #[test]
    fn leaving_session_discards_tail_even_when_screen_close_fails() {
        let mut f = fixture(false);
        initialize(&mut f);
        f.observer.append_audio(&chunk(0.002));
        f.observer.save_audio();
        f.observer.backends.video.fail_stop = true;
        f.observer.backends.activity.0.push_back(Ok(away()));
        f.observer.backends.audio.chunks.push_back(chunk(0.5));
        assert!(f.observer.tick().is_err());
        assert!(f.observer.shutdown().is_err());
        let root = f.observer.config.captures_dir();
        assert_eq!(
            crate::recovery::recover_incomplete_segments(
                &root,
                300,
                2e9,
                &crate::recovery::ClaxonMediaDurationProbe
            ),
            1
        );
        assert_eq!(decoded_audio(&root), vec![marker(0.002)]);
    }

    #[test]
    fn activity_failure_at_rotation_keeps_audio_for_shutdown() {
        let mut f = fixture(false);
        install_notes(&mut f, true);
        f.observer.config.activity_only = false;
        f.writes.2.set(true);
        initialize(&mut f);
        f.observer.append_audio(&chunk(0.002));
        f.mono.set(f.mono.get() + 10.);
        f.wall.set(f.wall.get() + 10.);
        let dir = f.observer.state.segment_dir.clone().unwrap();
        // Invalid name prevents activity persistence but allows audio writes.
        let bad = dir.with_file_name("bad");
        fs::rename(&dir, &bad).unwrap();
        f.observer.state.segment_dir = Some(bad.clone());
        f.observer.backends.activity.0.push_back(Ok(idle()));
        assert!(
            matches!(f.observer.tick(), Err(ObserverError::Io(ref message)) if message == "activity-write-failed")
        );
        fs::rename(&bad, &dir).unwrap();
        f.observer.state.segment_dir = Some(dir);
        f.observer.backends.audio.chunks.push_back(chunk(0.1));
        f.observer.shutdown().unwrap();
        let root = f.observer.config.captures_dir();
        assert_eq!(
            crate::recovery::recover_incomplete_segments(
                &root,
                300,
                0.,
                &crate::recovery::ClaxonMediaDurationProbe
            ),
            0
        );
        assert_eq!(
            decoded_audio(&root),
            vec![[marker(0.002), marker(0.1)].concat()]
        );
    }

    #[test]
    fn pause_separates_inputs_even_when_resume_precedes_the_next_tick() {
        for paused_tick in [false, true] {
            let mut f = fixture(false);
            f.writes.2.set(true);
            initialize(&mut f);
            f.observer.backends.audio.chunks.push_back(chunk(0.002));
            assert!(f.observer.pause(0));
            assert_eq!(f.stops.get(), 1);
            assert_eq!(f.writes.0.borrow().len(), 1);
            assert!(!f.states.0.borrow().last().unwrap().segment_open);
            f.observer.backends.audio.chunks.push_back(chunk(0.5));
            if paused_tick {
                f.observer.tick().unwrap();
                assert!(f.observer.state.segment_dir.is_none());
            }
            assert!(f.audio_stopped.get());
            f.observer.backends.audio.chunks.push_back(chunk(0.5));
            f.wall.set(f.wall.get() + 5.);
            assert!(f.observer.resume());
            f.observer.tick().unwrap();
            f.observer.backends.audio.chunks.push_back(chunk(0.1));
            f.observer.tick().unwrap();
            assert_eq!(f.observer.state.frames, chunk(0.1).interleaved());
            let dir = f.observer.state.segment_dir.as_ref().unwrap();
            let bytes = fs::read(dir.join(crate::audio::checkpoint::NAME)).unwrap();
            let expected: Vec<_> = chunk(0.1)
                .interleaved()
                .iter()
                .copied()
                .map(crate::chunking::to_i16)
                .collect();
            assert_eq!(crate::audio::checkpoint::read(&bytes).1, expected);
            f.observer.shutdown().unwrap();
            assert_ne!(marker(0.5), expected);
            assert_eq!(
                decoded_audio(&f.observer.config.captures_dir()),
                vec![marker(0.002), expected]
            );
            assert_eq!(
                crate::recovery::recover_incomplete_segments(
                    &f.observer.config.captures_dir(),
                    300,
                    0.,
                    &crate::recovery::ClaxonMediaDurationProbe
                ),
                0
            );
        }
    }
    #[test]
    fn held_activity_only_still_tracks_lock_and_switch() {
        for desktop in [true, false] {
            let mut f = fixture(false);
            f.observer.config.activity_only = true;
            f.observer.config.desktop_capture = desktop;
            f.observer.backends.activity.0.push_back(Ok(active()));
            f.observer.backends.activity.1 = false;
            initialize(&mut f);
            assert!(f.states.0.borrow().last().unwrap().away);
            f.observer.backends.activity.1 = true;
            if desktop {
                f.observer.pause(0);
            }
            for (probe, expected) in [
                (idle(), true),
                (active(), false),
                (away(), true),
                (active(), false),
            ] {
                f.observer.backends.activity.0.push_back(Ok(probe));
                f.observer.tick().unwrap();
                let s = f.states.0.borrow().last().cloned().unwrap();
                assert_eq!(s.away, expected);
                assert!(!s.segment_open);
            }
        }
    }

    #[test]
    fn changing_only_screen_keeps_the_queued_audio_once() {
        for screen in [false, true] {
            let mut f = fixture(false);
            f.observer.config.desktop_capture = !screen;
            initialize(&mut f);
            f.observer.backends.audio.chunks.push_back(chunk(0.002));
            f.observer.set_inputs(screen, true).unwrap();
            f.observer.shutdown().unwrap();
            assert_eq!(f.writes.0.borrow().len(), 1);
        }
    }

    #[test]
    fn resumed_muted_worker_chooses_split_files_even_on_a_quick_close() {
        for tick in [false, true] {
            let mut f = fixture(false);
            initialize(&mut f);
            assert!(f.observer.pause(0));
            assert!(f.observer.resume());
            f.observer.tick().unwrap();
            assert!(!f.observer.state.segment_is_muted);
            let mut first = chunk(0.002);
            first.muted = Some(true);
            f.observer.backends.audio.chunks.push_back(first);
            if tick {
                f.observer.backends.mute.0.push_back(Ok(true));
                f.observer.tick().unwrap();
            }
            assert!(f.observer.pause(0));
            assert_eq!(*f.writes.0.borrow(), [audio_output_plan(true)]);
        }
    }

    #[test]
    fn unseen_lock_report_distinguishes_absent_lock_from_transient_and_non_live_states() {
        let now = std::time::Instant::now();
        let mut facts = crate::activity::ActivityFacts::default();
        // Never sampled: may only be early startup.
        assert_eq!(unseen_lock_report(active(), &facts), None);

        // Fresh live sample with no lock backend bound.
        facts.sampled = Some(now);
        facts.lock_lookups.desktop = "lxqt".into();
        let report = unseen_lock_report(active(), &facts).unwrap();
        assert!(
            report.starts_with("desktop: lxqt\nasked: org.freedesktop.ScreenSaver"),
            "{report}"
        );
        assert!(!report.contains("login1"), "{report}");

        // Non-timeout error (e.g., AccessDenied) still reports unseen lock with that error line.
        facts.lock_lookups.errors = vec!["AccessDenied: lock lookup refused".into()];
        let report = unseen_lock_report(active(), &facts).unwrap();
        assert!(
            report.ends_with("AccessDenied: lock lookup refused"),
            "{report}"
        );

        // A timed-out lookup may answer on the next poll: suppress notice.
        facts
            .lock_lookups
            .errors
            .push(format!("a lock lookup {} 2s", crate::activity::TIMED_OUT));
        assert_eq!(unseen_lock_report(active(), &facts), None);

        // Any bound lock signal suppresses the notice.
        facts.lock_lookups.errors.clear();
        facts.bound.logind_lock = true;
        assert_eq!(unseen_lock_report(active(), &facts), None);
        facts.bound.logind_lock = false;
        facts.bound.fdo_lock = true;
        assert_eq!(unseen_lock_report(active(), &facts), None);
        facts.bound.fdo_lock = false;

        // Stale sample suppresses the notice.
        facts.sampled = now.checked_sub(crate::activity::POLL_INTERVAL * 3);
        assert_eq!(unseen_lock_report(active(), &facts), None);

        // Mismatched session epoch suppresses the notice.
        facts.sampled = Some(std::time::Instant::now());
        facts.session_epoch = active().session_epoch + 1;
        assert_eq!(unseen_lock_report(active(), &facts), None);
        facts.session_epoch = active().session_epoch;

        // Non-live sessions suppress the notice.
        for session in [
            SessionPresence::NotActive,
            SessionPresence::NoDesktop,
            SessionPresence::Unreachable,
            SessionPresence::LoginUnavailable,
        ] {
            let non_live = ActivityState {
                session,
                ..active()
            };
            assert_eq!(unseen_lock_report(non_live, &facts), None);
        }
    }

    #[test]
    fn observer_publishes_clears_and_preserves_screen_lock_unseen() {
        let mut f = fixture(false);
        initialize(&mut f);
        // Never sampled at startup -> None.
        assert_eq!(f.states.0.borrow().last().unwrap().screen_lock_unseen, None);

        // Tick 1: fresh unseen lock on lxqt with a non-timeout error.
        let now = std::time::Instant::now();
        f.observer.backends.activity.2.sampled = Some(now);
        f.observer.backends.activity.2.lock_lookups.desktop = "lxqt".into();
        f.observer.backends.activity.2.lock_lookups.errors =
            vec!["AccessDenied: lock lookup refused".into()];
        f.observer.tick().unwrap();
        let published = f
            .states
            .0
            .borrow()
            .last()
            .unwrap()
            .screen_lock_unseen
            .clone()
            .expect("unseen lock should publish");
        assert!(published.starts_with("desktop: lxqt\n"), "{published}");
        assert!(
            published.ends_with("AccessDenied: lock lookup refused"),
            "{published}"
        );

        // Age sampled past POLL_INTERVAL * 2 between ticks: pause/resume must not flicker to None,
        // and the subsequent tick must clear it once the stale reading is observed.
        f.observer.backends.activity.2.sampled =
            now.checked_sub(crate::activity::POLL_INTERVAL * 3);
        assert!(f.observer.pause(0));
        assert_eq!(
            f.states
                .0
                .borrow()
                .last()
                .unwrap()
                .screen_lock_unseen
                .as_deref(),
            Some(published.as_str())
        );
        assert!(f.observer.resume());
        assert_eq!(
            f.states
                .0
                .borrow()
                .last()
                .unwrap()
                .screen_lock_unseen
                .as_deref(),
            Some(published.as_str())
        );
        f.observer.tick().unwrap();
        assert_eq!(f.states.0.borrow().last().unwrap().screen_lock_unseen, None);

        // Re-establish unseen lock, then bind a lock backend -> clears to None.
        f.observer.backends.activity.2.sampled = Some(std::time::Instant::now());
        f.observer.tick().unwrap();
        assert!(
            f.states
                .0
                .borrow()
                .last()
                .unwrap()
                .screen_lock_unseen
                .is_some()
        );
        f.observer.backends.activity.2.bound.logind_lock = true;
        f.observer.tick().unwrap();
        assert_eq!(f.states.0.borrow().last().unwrap().screen_lock_unseen, None);

        // Re-establish unseen lock, then leave the live session -> clears to None.
        f.observer.backends.activity.2.bound.logind_lock = false;
        f.observer.tick().unwrap();
        assert!(
            f.states
                .0
                .borrow()
                .last()
                .unwrap()
                .screen_lock_unseen
                .is_some()
        );
        f.observer.backends.activity.0.push_back(Ok(away()));
        f.observer.tick().unwrap();
        assert_eq!(f.states.0.borrow().last().unwrap().screen_lock_unseen, None);

        // Activity probe succeeds while mute probe fails -> screen_lock_unseen still updates.
        f.observer.backends.activity.0.push_back(Ok(active()));
        f.observer
            .backends
            .mute
            .0
            .push_back(Err("pulse unavailable".into()));
        f.observer.tick().unwrap();
        assert!(
            f.states
                .0
                .borrow()
                .last()
                .unwrap()
                .screen_lock_unseen
                .is_some()
        );
        f.observer.backends.activity.2.bound.fdo_lock = true;
        f.observer.backends.activity.0.push_back(Ok(active()));
        f.observer
            .backends
            .mute
            .0
            .push_back(Err("pulse unavailable".into()));
        f.observer.tick().unwrap();
        assert_eq!(f.states.0.borrow().last().unwrap().screen_lock_unseen, None);
        f.observer.backends.activity.2.bound.fdo_lock = false;

        // Probe error transitions Some -> None in probe_status (active tick).
        f.observer.tick().unwrap();
        assert!(
            f.states
                .0
                .borrow()
                .last()
                .unwrap()
                .screen_lock_unseen
                .is_some()
        );
        f.observer
            .backends
            .activity
            .0
            .push_back(Err("probe failed".into()));
        f.observer.tick().unwrap();
        assert_eq!(f.states.0.borrow().last().unwrap().screen_lock_unseen, None);

        // Probe error transitions Some -> None in paused/held tick.
        f.observer.tick().unwrap();
        assert!(
            f.states
                .0
                .borrow()
                .last()
                .unwrap()
                .screen_lock_unseen
                .is_some()
        );
        assert!(f.observer.pause(0));
        f.observer
            .backends
            .activity
            .0
            .push_back(Err("probe failed".into()));
        f.observer.tick().unwrap();
        assert_eq!(f.states.0.borrow().last().unwrap().screen_lock_unseen, None);
        assert!(f.observer.resume());

        // Probe error transitions Some -> None in tick_activity_only (held branch).
        let mut ao = fixture(false);
        ao.observer.config.activity_only = true;
        ao.observer.config.desktop_capture = false;
        ao.observer.backends.activity.2.sampled = Some(std::time::Instant::now());
        ao.observer.backends.activity.2.lock_lookups.desktop = "lxqt".into();
        initialize(&mut ao);
        ao.observer.tick().unwrap();
        assert!(
            ao.states
                .0
                .borrow()
                .last()
                .unwrap()
                .screen_lock_unseen
                .is_some()
        );
        ao.observer
            .backends
            .activity
            .0
            .push_back(Err("probe failed".into()));
        ao.observer.tick().unwrap();
        assert_eq!(
            ao.states.0.borrow().last().unwrap().screen_lock_unseen,
            None
        );
    }
}
