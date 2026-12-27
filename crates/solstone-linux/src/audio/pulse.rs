// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::{
    collections::VecDeque,
    error::Error,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    audio::backend::FailureCounter,
    chunking::{ActiveLegs, AudioLeg, LegBlock, SAMPLE_RATE},
    sources::{SourceDescriptor, SourceSelection, classify_sources},
    subscription::{
        MuteStatus, SubscriptionAction, SubscriptionEvent, SubscriptionOperation,
        SubscriptionState, transition,
    },
};
use libpulse_binding as pulse;
use pulse::{
    callbacks::ListResult,
    context::{
        Context, FlagSet as ContextFlagSet, State as ContextState,
        subscribe::{Facility, InterestMaskSet, Operation},
    },
    mainloop::threaded::Mainloop,
    operation::Operation as PulseOperation,
    sample::{Format, Spec},
    stream::{FlagSet as StreamFlagSet, PeekResult, State as StreamState, Stream},
};
use tracing::{info, warn};

type AnyError = Box<dyn Error + Send + Sync>;
const PULSE_TIMEOUT: Duration = Duration::from_secs(5);
const SOURCE_METADATA_TIMEOUT: Duration = Duration::from_secs(3);
const REDETECT_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
struct RedetectSchedule {
    deadline: Duration,
}

impl RedetectSchedule {
    fn new(now: Duration) -> Self {
        Self {
            deadline: now + REDETECT_INTERVAL,
        }
    }

    fn remaining(self, now: Duration) -> Duration {
        self.deadline.saturating_sub(now)
    }

    fn due(self, now: Duration) -> bool {
        now >= self.deadline
    }

    fn reset(&mut self, now: Duration) {
        self.deadline = now + REDETECT_INTERVAL;
    }
}

enum DriverEvent {
    Subscription(Option<Facility>, Option<Operation>, u32),
    Backstop,
    Idle,
    Disconnected,
}

trait SubscriptionEventSource {
    fn receive(&mut self, timeout: Duration) -> DriverEvent;
}

trait DriverClock {
    fn elapsed(&self) -> Duration;
}

fn next_driver_event(
    events: &mut dyn SubscriptionEventSource,
    clock: &dyn DriverClock,
    schedule: RedetectSchedule,
) -> DriverEvent {
    let wait = schedule
        .remaining(clock.elapsed())
        .min(Duration::from_millis(100));
    match events.receive(wait) {
        DriverEvent::Idle if schedule.due(clock.elapsed()) => DriverEvent::Backstop,
        event => event,
    }
}

fn driver_subscription_event(event: &DriverEvent) -> Option<SubscriptionEvent> {
    match event {
        DriverEvent::Subscription(facility, operation, index) => {
            map_subscription_event(*facility, *operation, *index)
        }
        DriverEvent::Backstop => Some(SubscriptionEvent::Started),
        DriverEvent::Idle | DriverEvent::Disconnected => None,
    }
}

pub(crate) enum PulseMessage {
    Starting {
        muted: bool,
        active_legs: ActiveLegs,
    },
    Ready {
        muted: bool,
        mute_failure: Option<String>,
        active_legs: ActiveLegs,
    },
    MuteChanged {
        muted: bool,
        mute_failure: Option<String>,
    },
    Block(LegBlock),
    Hole(usize),
    GlowBlock(Instant, LegBlock),
    SuccessfulRecord,
    Detected,
    Degraded(String),
    Failed(String),
}

#[derive(Debug)]
pub(crate) enum PulseRunError {
    Degraded(String),
    Setup(String),
}

fn report_selection(selection: &SourceSelection) {
    info!(
        microphone = ?selection.microphone.as_ref().and_then(|s| s.name.as_deref()),
        monitor = ?selection.monitor.as_ref().and_then(|s| s.name.as_deref()),
        "selected audio sources"
    );
    if selection.microphone.is_some() {
        match selection.microphone_matches_default_source {
            Some(true) => {}
            Some(false) => warn!("chosen microphone is not the default source"),
            None => {
                warn!(
                    "chosen microphone has no name or server default-source comparison unavailable"
                )
            }
        }
    }
    if selection.monitor.is_some() {
        match selection.monitor_matches_default_sink {
            Some(true) => {}
            Some(false) => warn!("chosen monitor is not the default sink monitor"),
            None => warn!("chosen monitor has no sink name; default-sink comparison unavailable"),
        }
    }
}

struct SubscriptionOutcome {
    state: SubscriptionState,
    mute_changes: Vec<MuteStatus>,
    source_changed: bool,
}

fn drive_subscription(
    mainloop: &mut Mainloop,
    context: &Context,
    mut state: SubscriptionState,
    event: SubscriptionEvent,
) -> Result<SubscriptionOutcome, AnyError> {
    let previous_selection = state.source_selection.clone();
    let mut events = VecDeque::from([event]);
    let mut mute_changes = Vec::new();
    while let Some(event) = events.pop_front() {
        let outcome = transition(state, event);
        state = outcome.state;
        for action in outcome.actions {
            match action {
                SubscriptionAction::QuerySources => {
                    let result = match query_sources(mainloop, context) {
                        Ok(sources) => classify_sources(
                            &sources,
                            state.default_sink.as_ref().map(|sink| sink.name.as_str()),
                            state
                                .default_sink
                                .as_ref()
                                .and_then(|sink| sink.default_source_name.as_deref()),
                            None,
                        ),
                        Err(error) => Err(crate::sources::SourceSelectionError::EnumerationFailed(
                            error.to_string(),
                        )),
                    };
                    events.push_back(SubscriptionEvent::SourcesResolved(result));
                }
                SubscriptionAction::QueryDefaultSink => events.push_back(
                    SubscriptionEvent::DefaultSinkResolved(query_default_sink(mainloop, context)),
                ),
                SubscriptionAction::QueryMute { sink_name } => {
                    events.push_back(SubscriptionEvent::MuteQueryResolved(query_sink_mute(
                        mainloop, context, &sink_name,
                    )))
                }
                SubscriptionAction::ApplySourceSelection(selection) => {
                    report_selection(&selection);
                }
                SubscriptionAction::EnterDegraded { reason } => {
                    warn!(%reason, "audio source enumeration degraded; keeping existing streams");
                }
                SubscriptionAction::ApplyMuteBoundary { status } => mute_changes.push(status),
            }
        }
    }
    Ok(SubscriptionOutcome {
        source_changed: previous_selection != state.source_selection,
        state,
        mute_changes,
    })
}

fn map_subscription_event(
    facility: Option<Facility>,
    operation: Option<Operation>,
    index: u32,
) -> Option<SubscriptionEvent> {
    let operation = match operation {
        Some(Operation::New) => SubscriptionOperation::New,
        Some(Operation::Changed) => SubscriptionOperation::Changed,
        Some(Operation::Removed) => SubscriptionOperation::Removed,
        None => return None,
    };
    match facility {
        Some(Facility::Source) => Some(SubscriptionEvent::SourceSubscription { operation, index }),
        Some(Facility::Sink) if operation == SubscriptionOperation::Changed => {
            Some(SubscriptionEvent::SinkSubscriptionChanged { index })
        }
        Some(Facility::Server) if operation == SubscriptionOperation::Changed => {
            Some(SubscriptionEvent::ServerSubscriptionChanged)
        }
        _ => None,
    }
}

fn mute_result(status: &MuteStatus) -> (bool, Option<String>) {
    match status {
        MuteStatus::Muted => (true, None),
        MuteStatus::Unknown | MuteStatus::Unmuted => (false, None),
        MuteStatus::UnmutedQueryFailed { reason } => (false, Some(reason.clone())),
    }
}

pub(crate) fn run_pulse(
    sender: mpsc::Sender<PulseMessage>,
    stopped: Arc<AtomicBool>,
    failures: Arc<FailureCounter>,
    reset_on_detection: bool,
) -> Result<bool, PulseRunError> {
    let mut session =
        PulseSession::connect().map_err(|error| PulseRunError::Degraded(error.to_string()))?;

    let outcome = drive_subscription(
        &mut session.mainloop,
        &session.context,
        SubscriptionState::default(),
        SubscriptionEvent::Started,
    )
    .map_err(|error| PulseRunError::Degraded(error.to_string()))?;
    let state = outcome.state;
    let selection = state
        .source_selection
        .clone()
        .ok_or_else(|| {
            format!(
                "audio degraded: {}",
                state
                    .degraded_reason
                    .as_deref()
                    .unwrap_or("source selection was not resolved")
            )
        })
        .map_err(PulseRunError::Degraded)?;
    if reset_on_detection {
        failures.detected();
    }
    // Pulse streams are long-lived; Python's 1000-block rebuild is soundcard-library hygiene.
    // Python's 0.5-second read-error sleep paces blocking soundcard.record(); Pulse read
    // callbacks do not spin, so no equivalent delay is needed here.
    let restart = Arc::new(AtomicBool::new(false));
    let threshold_reached = Arc::new(AtomicBool::new(false));
    let microphone_name = match selection.microphone.as_ref() {
        Some(desc) => Some(
            desc.name
                .as_deref()
                .ok_or_else(|| PulseRunError::Degraded("microphone has no name".into()))?,
        ),
        None => None,
    };
    let system_name = match selection.monitor.as_ref() {
        Some(desc) => Some(
            desc.name
                .as_deref()
                .ok_or_else(|| PulseRunError::Degraded("monitor has no name".into()))?,
        ),
        None => None,
    };
    let active_legs = ActiveLegs {
        microphone: microphone_name.is_some(),
        system: system_name.is_some(),
    };
    if !active_legs.microphone && !active_legs.system {
        return Err(PulseRunError::Degraded(
            "audio degraded: missing microphone and system monitor sources".into(),
        ));
    }
    failures.set_active_legs(active_legs);
    let (muted, mute_failure) = mute_result(&state.mute_status);
    initialize_streams(&sender, muted, mute_failure, active_legs, || {
        if let Some(microphone_name) = microphone_name {
            start_stream(
                &mut session,
                microphone_name,
                AudioLeg::Microphone,
                sender.clone(),
                Arc::clone(&threshold_reached),
                Arc::clone(&failures),
                false,
            )?;
        }
        if let Some(system_name) = system_name {
            start_stream(
                &mut session,
                system_name,
                AudioLeg::System,
                sender.clone(),
                Arc::clone(&threshold_reached),
                Arc::clone(&failures),
                false,
            )?;
        }
        Ok(())
    })
    .map_err(|error| PulseRunError::Setup(error.to_string()))?;
    info!(default_sink = ?state.default_sink, "PulseAudio capture ready");

    let (event_tx, event_rx) = mpsc::channel();
    session.mainloop.lock();
    session
        .context
        .set_subscribe_callback(Some(Box::new(move |facility, operation, index| {
            let _ = event_tx.send((facility, operation, index));
        })));
    session.subscription = Some(session.context.subscribe(
        InterestMaskSet::SOURCE | InterestMaskSet::SINK | InterestMaskSet::SERVER,
        |_| {},
    ));
    session.mainloop.unlock();
    let mut state = state;
    let schedule_started = Instant::now();
    struct RealDriverClock(Instant);
    impl DriverClock for RealDriverClock {
        fn elapsed(&self) -> Duration {
            self.0.elapsed()
        }
    }
    struct ChannelSubscriptionEvents(mpsc::Receiver<(Option<Facility>, Option<Operation>, u32)>);
    impl SubscriptionEventSource for ChannelSubscriptionEvents {
        fn receive(&mut self, timeout: Duration) -> DriverEvent {
            match self.0.recv_timeout(timeout) {
                Ok((facility, operation, index)) => {
                    DriverEvent::Subscription(facility, operation, index)
                }
                Err(mpsc::RecvTimeoutError::Timeout) => DriverEvent::Idle,
                Err(mpsc::RecvTimeoutError::Disconnected) => DriverEvent::Disconnected,
            }
        }
    }
    let clock = RealDriverClock(schedule_started);
    let mut events = ChannelSubscriptionEvents(event_rx);
    let mut redetect = RedetectSchedule::new(clock.elapsed());
    while !stopped.load(Ordering::SeqCst)
        && !restart.load(Ordering::Acquire)
        && !threshold_reached.load(Ordering::Acquire)
    {
        let driver_event = next_driver_event(&mut events, &clock, redetect);
        match driver_event {
            DriverEvent::Subscription(..) | DriverEvent::Backstop => {
                let is_backstop = matches!(driver_event, DriverEvent::Backstop);
                let Some(event) = driver_subscription_event(&driver_event) else {
                    continue;
                };
                let outcome =
                    drive_subscription(&mut session.mainloop, &session.context, state, event)
                        .map_err(|error| PulseRunError::Degraded(error.to_string()))?;
                let source_changed = outcome.source_changed;
                state = outcome.state;
                if let Some(reason) = state.degraded_reason.clone() {
                    let _ = sender.send(PulseMessage::Degraded(reason));
                } else {
                    failures.detected();
                    let _ = sender.send(PulseMessage::Detected);
                }
                for status in outcome.mute_changes {
                    let (muted, mute_failure) = mute_result(&status);
                    sender
                        .send(PulseMessage::MuteChanged {
                            muted,
                            mute_failure,
                        })
                        .map_err(|error| PulseRunError::Degraded(error.to_string()))?;
                }
                if source_changed {
                    restart.store(true, Ordering::Release);
                }
                if is_backstop {
                    redetect.reset(clock.elapsed());
                }
            }
            DriverEvent::Idle => {}
            DriverEvent::Disconnected => break,
        }
    }
    Ok(threshold_reached.load(Ordering::Acquire))
}

/// One PulseAudio connection and every PulseAudio object made on it.
///
/// libpulse objects may be used, and released, only while the threaded-mainloop
/// lock is held or after the loop thread has stopped. Releasing a connected
/// context from another thread frees mainloop I/O events mid-iteration and
/// aborts the process inside libpulse. `Drop` therefore disconnects under the
/// lock and stops the loop thread before any field is released, on every exit
/// path. Fields then drop in declaration order: the subscription and streams,
/// then the context they reference, then the mainloop.
struct PulseSession {
    subscription: Option<PulseOperation<dyn FnMut(bool)>>,
    streams: Vec<Arc<Mutex<Stream>>>,
    context: Context,
    mainloop: Mainloop,
}

impl PulseSession {
    fn connect() -> Result<Self, AnyError> {
        let mut session = Self::start(None, ContextFlagSet::NOFLAGS)?;
        wait_for_context(&mut session.mainloop, &session.context)?;
        Ok(session)
    }

    fn start(server: Option<&str>, flags: ContextFlagSet) -> Result<Self, AnyError> {
        let mainloop = Mainloop::new().ok_or("failed to create PulseAudio threaded mainloop")?;
        let context = Context::new(&mainloop, "solstone-linux")
            .ok_or("failed to create PulseAudio context")?;
        let mut session = Self {
            subscription: None,
            streams: Vec::new(),
            context,
            mainloop,
        };
        session
            .context
            .connect(server, flags, None)
            .map_err(|error| format!("{error:?}"))?;
        session
            .mainloop
            .start()
            .map_err(|error| format!("{error:?}"))?;
        Ok(session)
    }
}

impl Drop for PulseSession {
    fn drop(&mut self) {
        self.mainloop.lock();
        for stream in &self.streams {
            let _ = stream
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .disconnect();
        }
        self.context.disconnect();
        self.mainloop.unlock();
        self.mainloop.stop();
    }
}

/// Releases a PulseAudio object, such as an introspection `Operation`, under the
/// mainloop lock so its final unref never runs beside the loop thread.
fn release_locked<T>(mainloop: &mut Mainloop, value: T) {
    mainloop.lock();
    drop(value);
    mainloop.unlock();
}

pub(crate) fn probe_server() -> Result<(), String> {
    PulseSession::connect()
        .map(drop)
        .map_err(|error| error.to_string())
}

pub(super) fn initialize_streams<T>(
    sender: &mpsc::Sender<PulseMessage>,
    muted: bool,
    mute_failure: Option<String>,
    active_legs: ActiveLegs,
    mut setup: impl FnMut() -> Result<T, AnyError>,
) -> Result<T, AnyError> {
    // A read callback can deliver a block before setup returns.
    sender.send(PulseMessage::Starting { muted, active_legs })?;
    let streams = setup()?;
    sender.send(PulseMessage::Ready {
        muted,
        mute_failure,
        active_legs,
    })?;
    Ok(streams)
}

fn wait_for_context(mainloop: &mut Mainloop, context: &Context) -> Result<(), AnyError> {
    let deadline = Instant::now() + PULSE_TIMEOUT;
    loop {
        mainloop.lock();
        let state = context.get_state();
        mainloop.unlock();
        match state {
            ContextState::Ready => return Ok(()),
            ContextState::Failed | ContextState::Terminated => {
                return Err(format!("PulseAudio context failed: {state:?}").into());
            }
            _ if Instant::now() >= deadline => {
                return Err("PulseAudio context readiness timed out after 5 seconds".into());
            }
            _ => thread::sleep(Duration::from_millis(10)),
        }
    }
}

fn query_sources(
    mainloop: &mut Mainloop,
    context: &Context,
) -> Result<Vec<SourceDescriptor>, AnyError> {
    let (tx, rx) = mpsc::channel();
    mainloop.lock();
    let operation = context.introspect().get_source_info_list(move |result| {
        let mapped = match result {
            ListResult::Item(source) => Ok(Some(SourceDescriptor {
                index: source.index,
                name: source.name.as_deref().map(Into::into),
                monitor_of_sink: source.monitor_of_sink,
                monitor_of_sink_name: source.monitor_of_sink_name.as_deref().map(Into::into),
            })),
            ListResult::End => Ok(None),
            ListResult::Error => Err("PulseAudio source enumeration failed"),
        };
        let _ = tx.send(mapped);
    });
    mainloop.unlock();
    struct ChannelEvents(mpsc::Receiver<Result<Option<SourceDescriptor>, &'static str>>);
    impl SourceEventSource for ChannelEvents {
        fn next(&mut self, timeout: Duration) -> SourceEvent {
            match self.0.recv_timeout(timeout) {
                Ok(Ok(Some(source))) => SourceEvent::Item(source),
                Ok(Ok(None)) => SourceEvent::End,
                Ok(Err(reason)) => SourceEvent::Failed(reason.into()),
                Err(mpsc::RecvTimeoutError::Timeout) => SourceEvent::Pending,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    SourceEvent::Failed("PulseAudio source enumeration disconnected".into())
                }
            }
        }
    }
    struct RealClock(Instant);
    impl MetadataClock for RealClock {
        fn elapsed(&self) -> Duration {
            self.0.elapsed()
        }
    }
    let mut events = ChannelEvents(rx);
    let clock = RealClock(Instant::now());
    let sources = collect_source_metadata(&mut events, &clock);
    release_locked(mainloop, operation);
    sources
}

enum SourceEvent {
    Item(SourceDescriptor),
    End,
    Pending,
    Failed(String),
}

trait SourceEventSource {
    fn next(&mut self, timeout: Duration) -> SourceEvent;
}

trait MetadataClock {
    fn elapsed(&self) -> Duration;
}

fn collect_source_metadata(
    events: &mut dyn SourceEventSource,
    clock: &dyn MetadataClock,
) -> Result<Vec<SourceDescriptor>, AnyError> {
    let mut sources = Vec::new();
    // Pulse emits one callback per source and then End. Preserve descriptors that
    // arrived before a wedged operation omits End; the fixed three-second deadline
    // is the native analogue of abandoning one hung Python device-metadata call.
    while clock.elapsed() < SOURCE_METADATA_TIMEOUT {
        let remaining = SOURCE_METADATA_TIMEOUT.saturating_sub(clock.elapsed());
        if remaining.is_zero() {
            break;
        }
        match events.next(remaining) {
            SourceEvent::Item(source) => sources.push(source),
            SourceEvent::End => break,
            SourceEvent::Pending => continue,
            SourceEvent::Failed(reason) => return Err(reason.into()),
        }
    }
    Ok(sources)
}

fn query_default_sink(
    mainloop: &mut Mainloop,
    context: &Context,
) -> Result<crate::subscription::DefaultSink, String> {
    let (tx, rx) = mpsc::channel();
    mainloop.lock();
    let operation = context.introspect().get_server_info(move |server| {
        let _ = tx.send((
            server.default_sink_name.as_deref().map(str::to_owned),
            server.default_source_name.as_deref().map(str::to_owned),
        ));
    });
    mainloop.unlock();
    let server = rx.recv_timeout(PULSE_TIMEOUT);
    release_locked(mainloop, operation);
    let (name, default_source_name) = match server {
        Ok((Some(name), default_source_name)) => (name, default_source_name),
        Ok((None, _)) => return Err("server has no default sink".into()),
        Err(error) => return Err(format!("default sink query failed: {error}")),
    };
    let (tx, rx) = mpsc::channel();
    mainloop.lock();
    let operation = context
        .introspect()
        .get_sink_info_by_name(&name, move |result| {
            let value = match result {
                ListResult::Item(sink) => Some(sink.index),
                ListResult::End | ListResult::Error => None,
            };
            let _ = tx.send(value);
        });
    mainloop.unlock();
    let result = rx.recv_timeout(PULSE_TIMEOUT);
    release_locked(mainloop, operation);
    match result {
        Ok(Some(index)) => Ok(crate::subscription::DefaultSink {
            index,
            name,
            default_source_name,
        }),
        Ok(None) => Err("default sink lookup failed".into()),
        Err(error) => Err(format!("default sink lookup failed: {error}")),
    }
}

fn query_sink_mute(
    mainloop: &mut Mainloop,
    context: &Context,
    sink_name: &str,
) -> Result<bool, String> {
    let (tx, rx) = mpsc::channel();
    mainloop.lock();
    let operation = context
        .introspect()
        .get_sink_info_by_name(sink_name, move |result| {
            let value = match result {
                ListResult::Item(sink) => Some(sink.mute),
                ListResult::End | ListResult::Error => None,
            };
            let _ = tx.send(value);
        });
    mainloop.unlock();
    let result = rx.recv_timeout(PULSE_TIMEOUT);
    release_locked(mainloop, operation);
    match result {
        Ok(Some(muted)) => Ok(muted),
        Ok(None) => Err("default sink mute lookup failed".into()),
        Err(error) => Err(format!("mute query failed: {error}")),
    }
}

fn start_stream(
    session: &mut PulseSession,
    source_name: &str,
    leg: AudioLeg,
    sender: mpsc::Sender<PulseMessage>,
    restart: Arc<AtomicBool>,
    failures: Arc<FailureCounter>,
    fixed: bool,
) -> Result<(), AnyError> {
    let spec = Spec {
        format: Format::F32le,
        channels: 1,
        rate: SAMPLE_RATE,
    };
    // The session keeps a reference, so a stream that fails below is released
    // only by the session's teardown, never beside the running loop thread.
    session.mainloop.lock();
    let stream =
        Stream::new(&mut session.context, "solstone audio leg", &spec, None).map(|stream| {
            let stream = Arc::new(Mutex::new(stream));
            let weak: Weak<Mutex<Stream>> = Arc::downgrade(&stream);
            stream
                .lock()
                .expect("stream lock")
                .set_read_callback(Some(Box::new(move |_| {
                    read_stream(&weak, leg, &sender, &restart, &failures, fixed)
                })));
            session.streams.push(Arc::clone(&stream));
            stream
        });
    session.mainloop.unlock();
    let stream = stream.ok_or("failed to create PulseAudio record stream")?;
    let mainloop = &mut session.mainloop;
    mainloop.lock();
    let connect_result = stream.lock().expect("stream lock").connect_record(
        Some(source_name),
        fixed.then_some(&pulse::def::BufferAttr {
            maxlength: u32::MAX,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: 1280,
        }),
        if fixed {
            StreamFlagSet::ADJUST_LATENCY | StreamFlagSet::DONT_MOVE
        } else {
            StreamFlagSet::ADJUST_LATENCY
        },
    );
    mainloop.unlock();
    connect_result?;
    let deadline = Instant::now() + PULSE_TIMEOUT;
    loop {
        mainloop.lock();
        let state = stream.lock().expect("stream lock").get_state();
        mainloop.unlock();
        match state {
            StreamState::Ready => break,
            StreamState::Failed | StreamState::Terminated => {
                return Err(format!("record stream failed: {state:?}").into());
            }
            _ if Instant::now() >= deadline => {
                return Err("PulseAudio stream readiness timed out after 5 seconds".into());
            }
            _ => thread::sleep(Duration::from_millis(10)),
        }
    }
    mainloop.lock();
    let attributes = stream
        .lock()
        .expect("stream lock")
        .get_buffer_attr()
        .copied();
    mainloop.unlock();
    info!(?leg, ?attributes, "negotiated PulseAudio buffer attributes");
    Ok(())
}

#[cfg(feature = "glow")]
pub fn glow_devices() -> Option<Vec<String>> {
    let mut session = PulseSession::connect().ok()?;
    Some(
        query_sources(&mut session.mainloop, &session.context)
            .ok()?
            .into_iter()
            .filter(|s| s.monitor_of_sink.is_none() && s.monitor_of_sink_name.is_none())
            .filter_map(|s| s.name)
            .collect(),
    )
}

#[cfg(feature = "glow")]
pub(crate) fn glow_input(
    selected: Option<String>,
    tx: tokio::sync::mpsc::Sender<(Instant, usize, Vec<i16>)>,
    stop: Arc<AtomicBool>,
) -> Result<(), AnyError> {
    let mut session = PulseSession::connect()?;
    let (answer, rx) = mpsc::channel();
    session.mainloop.lock();
    let op = session.context.introspect().get_server_info(move |server| {
        let _ = answer.send(server.default_source_name.as_deref().map(str::to_owned));
    });
    session.mainloop.unlock();
    let name = rx.recv_timeout(PULSE_TIMEOUT);
    release_locked(&mut session.mainloop, op);
    let name = selected.or(name?).ok_or("no microphone")?;
    let sources = query_sources(&mut session.mainloop, &session.context)?;
    if !sources.iter().any(|s| {
        s.name.as_ref() == Some(&name)
            && s.monitor_of_sink.is_none()
            && s.monitor_of_sink_name.is_none()
    }) {
        return Err("no microphone".into());
    }
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let (sender, rx) = mpsc::channel();
    start_stream(
        &mut session,
        &name,
        AudioLeg::Microphone,
        sender,
        Arc::default(),
        Arc::default(),
        true,
    )?;
    let mut last = Instant::now();
    let mut gap = 0;
    loop {
        let wait = if stop.load(Ordering::Acquire) {
            Duration::ZERO
        } else {
            Duration::from_millis(25)
        };
        match rx.recv_timeout(wait) {
            Ok(PulseMessage::GlowBlock(at, block)) => {
                let pcm = block
                    .samples
                    .into_iter()
                    .map(|x| (x * 32768.0) as i16)
                    .collect();
                if tx.try_send((at, std::mem::take(&mut gap), pcm)).is_err() {
                    break;
                }
                last = Instant::now();
            }
            Ok(PulseMessage::Hole(n)) => gap += n,
            Err(mpsc::RecvTimeoutError::Timeout) if stop.load(Ordering::Acquire) => break,
            Ok(PulseMessage::Failed(_)) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
        // Hole events carry no PCM and must not keep a lost source alive.
        if last.elapsed() > Duration::from_secs(2) {
            break;
        }
    }
    if !stop.load(Ordering::Acquire)
        && let Ok(sources) = query_sources(&mut session.mainloop, &session.context)
        && !sources.iter().any(|s| s.name.as_ref() == Some(&name))
    {
        return Err("no microphone".into());
    }
    Ok(())
}

fn read_stream(
    weak: &Weak<Mutex<Stream>>,
    leg: AudioLeg,
    sender: &mpsc::Sender<PulseMessage>,
    restart: &AtomicBool,
    failures: &FailureCounter,
    glow: bool,
) {
    let Some(stream) = weak.upgrade() else { return };
    let mut stream = stream.lock().expect("stream callback lock");
    let bytes = match stream.peek() {
        Ok(PeekResult::Data(data)) => Some(data.to_vec()),
        Ok(PeekResult::Hole(length)) => {
            warn!(?leg, length, "PulseAudio record hole");
            let _ = sender.send(PulseMessage::Hole(length / size_of::<f32>()));
            None
        }
        Ok(PeekResult::Empty) => return,
        Err(error) => {
            report_read_failure(
                sender,
                restart,
                failures,
                format!("record peek failed: {error}"),
            );
            return;
        }
    };
    let captured = Instant::now();
    if let Err(error) = stream.discard() {
        report_read_failure(
            sender,
            restart,
            failures,
            format!("record discard failed: {error}"),
        );
        return;
    }
    drop(stream);
    if let Some(bytes) = bytes {
        let successful_record = failures.block_succeeded(leg);
        let remainder = bytes.len() % size_of::<f32>();
        if remainder != 0 {
            warn!(?leg, remainder, "float32 record buffer has trailing bytes");
        }
        let samples = bytes
            .chunks_exact(4)
            .map(|bytes| f32::from_le_bytes(bytes.try_into().expect("four-byte float")))
            .collect();
        let block = LegBlock::new(leg, samples);
        let _ = sender.send(if glow {
            PulseMessage::GlowBlock(captured, block)
        } else {
            PulseMessage::Block(block)
        });
        if successful_record {
            let _ = sender.send(PulseMessage::SuccessfulRecord);
        }
    }
}

fn report_read_failure(
    sender: &mpsc::Sender<PulseMessage>,
    restart: &AtomicBool,
    failures: &FailureCounter,
    reason: String,
) {
    let _ = sender.send(PulseMessage::Failed(reason));
    if failures.failed() {
        restart.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, collections::VecDeque, rc::Rc};

    #[derive(Clone, Default)]
    struct FakeClock(Rc<Cell<Duration>>);
    impl FakeClock {
        fn now(&self) -> Duration {
            self.0.get()
        }
    }
    impl MetadataClock for FakeClock {
        fn elapsed(&self) -> Duration {
            self.now()
        }
    }
    impl DriverClock for FakeClock {
        fn elapsed(&self) -> Duration {
            self.now()
        }
    }

    struct FakeEvents {
        clock: FakeClock,
        ready: VecDeque<SourceDescriptor>,
    }
    impl SourceEventSource for FakeEvents {
        fn next(&mut self, timeout: Duration) -> SourceEvent {
            if let Some(source) = self.ready.pop_front() {
                return SourceEvent::Item(source);
            }
            self.clock.0.set(self.clock.now() + timeout);
            SourceEvent::Pending
        }
    }

    #[test]
    fn metadata_deadline_keeps_earlier_sources() {
        // tests/test_audio_detect.py::test_input_detect_hung_device_treated_absent_within_bound
        let clock = FakeClock::default();
        let mut events = FakeEvents {
            clock: clock.clone(),
            ready: VecDeque::from([
                SourceDescriptor {
                    index: 1,
                    name: Some("mic".into()),
                    monitor_of_sink: None,
                    monitor_of_sink_name: None,
                },
                SourceDescriptor {
                    index: 2,
                    name: Some("sink.monitor".into()),
                    monitor_of_sink: Some(7),
                    monitor_of_sink_name: Some("sink".into()),
                },
            ]),
        };
        let sources = collect_source_metadata(&mut events, &clock).unwrap();
        assert_eq!(clock.now(), Duration::from_secs(3));
        let selection = classify_sources(&sources, Some("sink"), None, None).unwrap();
        assert_eq!(
            selection
                .microphone
                .as_ref()
                .and_then(|s| s.name.as_deref()),
            Some("mic")
        );
        assert_eq!(
            selection.monitor.as_ref().and_then(|s| s.name.as_deref()),
            Some("sink.monitor")
        );
    }

    #[test]
    fn failed_stream_setup_never_publishes_ready() {
        let (sender, receiver) = mpsc::channel();
        let result: Result<(), AnyError> =
            initialize_streams(&sender, false, None, ActiveLegs::default(), || {
                Err("stream start failed".into())
            });
        assert!(result.is_err());
        assert!(matches!(
            receiver.try_recv(),
            Ok(PulseMessage::Starting { .. })
        ));
        assert_eq!(receiver.try_iter().count(), 0);
    }

    #[test]
    fn third_read_failure_requests_reconstruction() {
        // tests/test_audio_recorder.py::test_record_both_inner_record_failures_trigger_redetect
        let failures = FailureCounter::default();
        let restart = AtomicBool::new(false);
        let (sender, receiver) = mpsc::channel();
        report_read_failure(&sender, &restart, &failures, "one".into());
        assert!(!restart.load(Ordering::Acquire));
        report_read_failure(&sender, &restart, &failures, "two".into());
        assert!(!restart.load(Ordering::Acquire));
        report_read_failure(&sender, &restart, &failures, "three".into());
        assert!(restart.load(Ordering::Acquire));
        assert_eq!(receiver.try_iter().count(), 3);
    }

    #[test]
    fn stream_setup_success_does_not_reset_failures() {
        // tests/test_audio_recorder.py::test_record_both_success_resets_counter
        let failures = FailureCounter::default();
        assert!(!failures.failed());
        assert!(!failures.failed());
        let (sender, _receiver) = mpsc::channel();
        initialize_streams(&sender, false, None, ActiveLegs::default(), || Ok(())).unwrap();
        assert_eq!(failures.count(), 2);
        let restart = AtomicBool::new(false);
        report_read_failure(&sender, &restart, &failures, "three".into());
        assert!(restart.load(Ordering::Acquire));

        failures.detected();
        assert_eq!(failures.count(), 0);
        assert!(!failures.failed());
        assert!(!failures.block_succeeded(AudioLeg::Microphone));
        assert!(failures.block_succeeded(AudioLeg::System));
        assert_eq!(failures.count(), 0);
    }

    struct FakeSubscriptions {
        clock: FakeClock,
        event: Option<(Duration, Option<Facility>, Option<Operation>, u32)>,
    }
    impl SubscriptionEventSource for FakeSubscriptions {
        fn receive(&mut self, timeout: Duration) -> DriverEvent {
            let end = self.clock.now() + timeout;
            if let Some((at, facility, operation, index)) = self.event
                && at <= end
            {
                self.clock.0.set(at);
                self.event = None;
                return DriverEvent::Subscription(facility, operation, index);
            }
            self.clock.0.set(end);
            DriverEvent::Idle
        }
    }

    #[test]
    fn driver_synthesizes_started_at_five_second_backstop() {
        let clock = FakeClock::default();
        let schedule = RedetectSchedule::new(clock.now());
        let mut events = FakeSubscriptions {
            clock: clock.clone(),
            event: None,
        };
        let mut driver_event = DriverEvent::Idle;
        while !matches!(&driver_event, DriverEvent::Backstop) {
            driver_event = next_driver_event(&mut events, &clock, schedule);
        }
        assert_eq!(clock.now(), Duration::from_secs(5));
        assert_eq!(
            driver_subscription_event(&driver_event),
            Some(SubscriptionEvent::Started)
        );
    }

    #[test]
    fn driver_consumes_subscription_before_backstop() {
        let clock = FakeClock::default();
        let schedule = RedetectSchedule::new(clock.now());
        let mut events = FakeSubscriptions {
            clock: clock.clone(),
            event: Some((
                Duration::from_secs(2),
                Some(Facility::Source),
                Some(Operation::Changed),
                9,
            )),
        };
        let mut driver_event = DriverEvent::Idle;
        while matches!(&driver_event, DriverEvent::Idle) {
            driver_event = next_driver_event(&mut events, &clock, schedule);
        }
        assert_eq!(clock.now(), Duration::from_secs(2));
        let event = driver_subscription_event(&driver_event).expect("source event");
        let outcome = transition(SubscriptionState::default(), event);
        assert_eq!(outcome.actions, vec![SubscriptionAction::QuerySources]);
    }

    #[test]
    fn session_teardown_never_races_the_loop_thread() {
        // A context connected to a socket holds live mainloop I/O events. Releasing
        // it beside the running loop thread crashed libpulse within a few hundred
        // teardowns (SIGSEGV, hangs, or mainloop assertion aborts). The fake
        // server accepts and never answers, so no PulseAudio daemon is needed.
        use std::os::unix::net::UnixListener;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pulse.sock");
        let listener = UnixListener::bind(&path).unwrap();
        thread::spawn(move || {
            let mut held = Vec::new();
            for connection in listener.incoming() {
                held.push(connection);
            }
        });
        let server = format!("unix:{}", path.display());
        for _ in 0..500 {
            let mut session =
                PulseSession::start(Some(&server), ContextFlagSet::NOAUTOSPAWN).unwrap();
            let deadline = Instant::now() + PULSE_TIMEOUT;
            loop {
                session.mainloop.lock();
                let state = session.context.get_state();
                session.mainloop.unlock();
                if !matches!(state, ContextState::Unconnected | ContextState::Connecting) {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "fake server connection timed out"
                );
                thread::yield_now();
            }
            drop(session);
        }
    }
}
