// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use solstone_i18n::{message, text};
use std::{
    env, io,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::RecvTimeoutError,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(test)]
use crate::private_link::{start_private_link_owner, start_private_link_session};
use crate::{
    activity::CompositeActivityProbe,
    audio::{backend::PulseAudioCapture, writer::FlacAudioWriter},
    config::Config,
    desktop_session::{CaptureTarget, DesktopKind, SessionFollower, SharedTarget, native_resolver},
    observer::{
        ActivityState, AudioCapture, Backends, BackgroundCaptureStats, Clock, EventSink, Mode,
        MuteProbe, Observer, ObserverError, SegmentCompletedEvent, StateSnapshot, StoppedStream,
        VideoCapture, VideoStream, WatchStateSink, lifecycle,
    },
    private_link::{PrivateLinkCapability, PrivateStateLock},
    recovery::{ClaxonMediaDurationProbe, recover_incomplete_segments},
    shell::{CommandSender, ConnectionRequester, ShellInputs, stashed},
    sync::{SyncService, SyncTrigger},
    sync_health::ProcessEpoch,
    tray::TrayCommand,
    upload::UploadClient,
    video::{
        BackendKind,
        gstreamer::GstreamerPipelineFactory,
        portal::{AshpdPortalOps, FileTokenStore, PortalVideoCapture, STARTUP_CANCELLED},
        select_backend,
        wayland_geometry::NativeWaylandGeometry,
        x11::X11VideoCapture,
    },
};
use ashpd::zbus::Connection;
use sd_notify::NotifyState;
use tokio_util::sync::CancellationToken;

const TICK_INTERVAL: Duration = Duration::from_secs(5);
const STARTUP_WATCHDOG_INTERVAL: Duration = Duration::from_secs(10);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) trait ServiceNotifier: Send + Sync {
    fn ready(&self) -> io::Result<()>;
    fn watchdog(&self) -> io::Result<()>;
    fn stopping(&self) -> io::Result<()>;
}

struct SdNotifier;
impl ServiceNotifier for SdNotifier {
    fn ready(&self) -> io::Result<()> {
        sd_notify::notify(&[NotifyState::Ready])
    }
    fn watchdog(&self) -> io::Result<()> {
        sd_notify::notify(&[NotifyState::Watchdog])
    }
    fn stopping(&self) -> io::Result<()> {
        sd_notify::notify(&[NotifyState::Stopping])
    }
}

struct WatchdogHeartbeat {
    stopped: Arc<(Mutex<bool>, Condvar)>,
    thread: Option<thread::JoinHandle<()>>,
}

impl WatchdogHeartbeat {
    fn spawn(notifier: Arc<dyn ServiceNotifier>, interval: Duration) -> Self {
        let stopped = Arc::new((Mutex::new(false), Condvar::new()));
        let worker_stopped = Arc::clone(&stopped);
        let thread = thread::spawn(move || {
            let (lock, wake) = &*worker_stopped;
            let mut stopped = lock.lock().expect("watchdog heartbeat lock");
            loop {
                let result = wake
                    .wait_timeout(stopped, interval)
                    .expect("watchdog heartbeat wait");
                stopped = result.0;
                if *stopped {
                    break;
                }
                if let Err(error) = notifier.watchdog() {
                    tracing::warn!(%error, "Failed to notify systemd watchdog");
                }
            }
        });
        Self {
            stopped,
            thread: Some(thread),
        }
    }
}

impl Drop for WatchdogHeartbeat {
    fn drop(&mut self) {
        let (lock, wake) = &*self.stopped;
        *lock.lock().expect("watchdog heartbeat lock") = true;
        wake.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn begin_startup(notifier: Arc<dyn ServiceNotifier>) -> WatchdogHeartbeat {
    begin_startup_with_interval(notifier, STARTUP_WATCHDOG_INTERVAL)
}

fn begin_startup_with_interval(
    notifier: Arc<dyn ServiceNotifier>,
    interval: Duration,
) -> WatchdogHeartbeat {
    if let Err(error) = notifier.ready() {
        tracing::warn!(%error, "Failed to notify systemd readiness");
    }
    // Portal consent and the subsequent observer initialization may each block. Keep the
    // startup heartbeat alive through both; the normal tick loop takes over after startup.
    WatchdogHeartbeat::spawn(notifier, interval)
}

pub(crate) fn tick_once(
    notifier: &dyn ServiceNotifier,
    tick: impl FnOnce() -> Result<(), ObserverError>,
) -> Result<(), ObserverError> {
    tick()?;
    if let Err(error) = notifier.watchdog() {
        tracing::warn!(%error, "Failed to notify systemd watchdog");
    }
    Ok(())
}

async fn shutdown_in_order<O, DF, SF, JF, LS, LF>(
    mut observer: O,
    shutdown_callbacks: (
        impl FnOnce(&mut O) -> Result<(), ObserverError>,
        impl FnOnce(),
    ),
    desktop_shutdown: DF,
    sync_shutdown: SF,
    linked_lifecycle: (JF, impl FnOnce(LS) -> LF),
    trace: &mut dyn FnMut(&'static str),
) -> (
    Result<(), ObserverError>,
    Result<(), ObserverError>,
    Result<(), ObserverError>,
)
where
    DF: std::future::Future<Output = ()>,
    SF: std::future::Future<Output = Result<(), tokio::task::JoinError>>,
    JF: std::future::Future<Output = LS>,
    LF: std::future::Future<Output = Result<(), ObserverError>>,
{
    let (observer_shutdown, disable_open_journal) = shutdown_callbacks;
    let (linked_start_join, linked_shutdown) = linked_lifecycle;
    trace("open_journal_disabled");
    disable_open_journal();
    trace("desktop_shutdown");
    desktop_shutdown.await;
    trace("observer_shutdown");
    let observer_result = observer_shutdown(&mut observer);
    trace("sync_shutdown");
    let sync_result = sync_shutdown
        .await
        .map_err(|error| ObserverError::Io(format!("sync shutdown failed: {error}")));
    trace("sync_join_complete");
    drop(observer);
    trace("linked_start_join");
    let linked_start = linked_start_join.await;
    trace("linked_start_join_complete");
    trace("linked_owner_shutdown");
    let linked_result = linked_shutdown(linked_start).await;
    trace("linked_owner_join_complete");
    (observer_result, sync_result, linked_result)
}

// Runtime order is a safety contract:
// 1. CLI session readiness gate completes before this module is entered.
// 2. lifecycle setup acquires the singleton bus name and performs no capture work.
// 3. recovery finalizes old incomplete segments while singleton ownership is held.
// 4. the run closure constructs capture backends, sync, and the observer.
// 5. desktop surfaces start with the initial snapshot (so the panel icon and Observer1 are live
//    even while initial portal consent waits), then initialize publishes the first observed
//    snapshot and commands wake the absolute-deadline tick loop.
// 6. desktop surfaces stop first, then observer capture/audio cleanup and sync.
// 7. the linked owner closes streams and joins bridge/carrier tasks last, then releases its lock.
const OBSERVER_RUNTIME_MIN_WORKERS: usize = 2;
const OBSERVER_RUNTIME_MAX_WORKERS: usize = 4;

fn build_observer_runtime_with(
    parallelism: Option<usize>,
) -> std::io::Result<tokio::runtime::Runtime> {
    let workers = parallelism.map_or(OBSERVER_RUNTIME_MIN_WORKERS, |n| {
        n.clamp(OBSERVER_RUNTIME_MIN_WORKERS, OBSERVER_RUNTIME_MAX_WORKERS)
    });
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .build()
}

fn take_starting_switches(config: &mut Config, force_off: bool) -> io::Result<std::fs::File> {
    let ownership = crate::terminal::control::own_switches(config)?;
    let saved = crate::config::load_config(crate::config::ConfigPaths {
        base_dir: Some(config.base_dir.clone()),
        config_dir: Some(config.config_dir.clone()),
    })
    .config;
    config.desktop_capture = !force_off && saved.desktop_capture;
    config.audio_capture = !force_off && saved.audio_capture;
    config.terminal = saved.terminal;
    Ok(ownership)
}

pub(crate) fn run_observer(
    config: Config,
    state_lock: PrivateStateLock,
    transport_enabled: bool,
    process_epoch: Option<ProcessEpoch>,
    force_off: bool,
) -> i32 {
    let parallelism = std::thread::available_parallelism()
        .ok()
        .map(std::num::NonZeroUsize::get);
    let runtime = match build_observer_runtime_with(parallelism) {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(%error, "Failed to create observer runtime");
            return 1;
        }
    };
    let _runtime_guard = runtime.enter();
    let singleton = Arc::new(Mutex::new(None::<Connection>));
    let requester = ConnectionRequester {
        runtime: &runtime,
        connection: Arc::clone(&singleton),
    };
    let desktop = crate::desktop_component::DesktopComponent::new(config.clone());
    let mut run_config = config.clone();
    let run_end = Arc::new(RunEnd::default());
    let capture_end = Arc::clone(&run_end);

    let code = lifecycle(
        &config,
        || desktop.acquire_singleton(&requester, |message| tracing::error!(%message)),
        |root, ceiling| {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64();
            let recovered = recover_incomplete_segments(
                root,
                ceiling.max(1) as u64,
                now,
                &ClaxonMediaDurationProbe,
            );
            if recovered != 0 {
                tracing::info!(recovered, "Recovered incomplete segments");
            }
        },
        || {
            let _switches = take_starting_switches(&mut run_config, force_off)
                .map_err(|error| ObserverError::Io(error.to_string()))?;
            let connection = stashed(&singleton);
            run_capture(
                &runtime,
                run_config,
                connection,
                state_lock,
                transport_enabled,
                process_epoch,
                capture_end,
            )
        },
        || Ok(()),
        || false,
    );
    exit_code_after_run(code, &run_end)
}

/// Why a run ended, for the exit code.
#[derive(Default)]
struct RunEnd {
    bus_lost: AtomicBool,
    signalled: AtomicBool,
}

/// A run that stopped because the session bus went away asks to be started again: the
/// service manager restarts a failed run, and a fresh process finds the bus the desktop
/// uses now. A stop the service manager asked for keeps its own code, whichever came
/// first, so a logout that takes the bus down with the app still ends as a plain stop.
fn exit_code_after_run(code: i32, end: &RunEnd) -> i32 {
    if end.bus_lost.load(Ordering::Acquire) && !end.signalled.load(Ordering::Acquire) {
        crate::session_env::EXIT_TEMPFAIL
    } else {
        code
    }
}

fn run_capture(
    runtime: &tokio::runtime::Runtime,
    config: Config,
    connection: Option<Connection>,
    state_lock: PrivateStateLock,
    transport_enabled: bool,
    process_epoch: Option<ProcessEpoch>,
    run_end: Arc<RunEnd>,
) -> Result<(), ObserverError> {
    let notifier: Arc<dyn ServiceNotifier> = Arc::new(SdNotifier);
    let stopped = Arc::new(AtomicBool::new(false));
    let activity_prefs = Arc::new(crate::activity_prefs::ActivityPrefs::new(&config));
    let portal_startup_cancellation = CancellationToken::new();
    let notice_stop = portal_startup_cancellation.child_token();
    let (observer_commands, command_receiver) = std::sync::mpsc::channel();
    let stop = || StopRequest {
        stopped: Arc::clone(&stopped),
        portal_startup_cancellation: portal_startup_cancellation.clone(),
        activity_prefs: Arc::clone(&activity_prefs),
        wake: observer_commands.clone(),
    };
    spawn_signal_task(stop(), Arc::clone(&run_end)).map_err(ObserverError::Io)?;
    if let Some(connection) = connection.clone() {
        spawn_bus_watch(connection, stop(), Arc::clone(&run_end));
    }
    let startup_heartbeat = begin_startup(Arc::clone(&notifier));
    // Resolve the session once before anything starts, so the video backend matches it
    // and the first tick already knows whether there is a live session to capture.
    let mut follower = SessionFollower::new(
        native_resolver().map_err(|error| ObserverError::Io(error.to_string()))?,
    );
    let first_target = follower.resolve();
    // Neither opens a device until capture starts: a computer with no desktop, or with
    // desktop capture off, never touches screen sharing or audio.
    let shared_probe: SharedMuteProbe = Arc::new(Mutex::new(None));
    // Device stops must reach a blocked observer even while the desktop is
    // asking for permission. A child token leaves shutdown and notices alone.
    let portal = Arc::new(Mutex::new(portal_startup_cancellation.child_token()));
    let media = open_media_stack(
        config.activity_only,
        || {
            Ok(VideoBackend::new(
                &config,
                portal_startup_cancellation,
                Arc::clone(&portal),
                follower.shared(),
                Arc::clone(&notifier),
                Some(runtime.handle().clone()),
            ))
        },
        || Ok(LazyAudio::new(Arc::clone(&shared_probe))),
    )?;
    let (video, audio, mute) = match media {
        Some((video, audio)) => (
            CaptureVideo::Live(video),
            CaptureAudio::Live(Arc::new(Mutex::new(audio))),
            CaptureMute::Live(shared_probe),
        ),
        None => (CaptureVideo::Idle, CaptureAudio::Idle, CaptureMute::Idle),
    };
    let audio_stop = match &audio {
        CaptureAudio::Live(a) => Some(Arc::clone(a)),
        CaptureAudio::Idle => None,
    };
    let activity_fault = Arc::new(crate::activity_source::ActivityFault::new());
    let activity_capability = Arc::new(Mutex::new(
        crate::activity_source::CapabilityStatus::default(),
    ));
    let clock = SystemClock::new();
    let upload = Arc::new(UploadClient::new(
        &config,
        None::<PrivateLinkCapability>,
        Arc::new(clock.clone()),
    ));
    let browser_custody = if crate::browser::ENABLED {
        match crate::browser::custody::Custody::open(
            crate::browser::custody::Layout::new(&config.base_dir),
            jiff::Timestamp::now(),
        ) {
            Ok(custody) => Some(Arc::new(Mutex::new(custody))),
            Err(error) => {
                tracing::warn!(%error, "Browser pages are unavailable");
                None
            }
        }
    } else {
        None
    };
    let config_paths = crate::config::ConfigPaths {
        base_dir: Some(config.base_dir.clone()),
        config_dir: Some(config.config_dir.clone()),
    };
    let initial_notice_alerts = crate::config::journal_notice_alerts_enabled(&config_paths);
    let open_journal = crate::private_link::OpenJournalAccess::default();
    struct NoticeStopGuard(CancellationToken);
    impl Drop for NoticeStopGuard {
        fn drop(&mut self) {
            self.0.cancel();
        }
    }
    let _notice_stop_guard = NoticeStopGuard(notice_stop.clone());
    let (notices_handle, notices_task) = crate::notices::start(
        runtime,
        crate::notices::NoticesInputs {
            stopped: notice_stop.clone(),
            connection: connection.clone(),
            upload: Arc::clone(&upload),
            open_journal: open_journal.clone(),
            state_dir: config.state_dir(),
            initial_alerts: initial_notice_alerts,
        },
    );
    if process_epoch.is_none() {
        upload.publish_link_fact(crate::private_link::LinkFact::PrivateStateInvalid);
    }
    let linked_upload = Arc::clone(&upload);
    let linked_root = config.config_dir.clone();
    let linked_stream = config.stream.clone();
    let linked_state_lock = state_lock
        .try_clone()
        .map_err(|error| ObserverError::Io(format!("linked state lock clone failed: {error}")))?;
    let (terminal_sync, terminal_activity) = crate::terminal::TerminalSync::new(config.terminal);
    let sleep_inhibit = crate::sleep_inhibit::SleepInhibit::system();
    let exports = crate::export_transfer::ExportTransferHandle::new(
        Arc::clone(&upload),
        sleep_inhibit.clone(),
    );
    let sync = SyncService::start_with_sources(
        config.clone(),
        Arc::clone(&upload),
        Arc::new(clock.clone()),
        process_epoch.clone(),
        browser_custody.clone(),
        terminal_sync.clone(),
        sleep_inhibit.clone(),
    );
    let sync_trigger = sync.trigger_handle();
    let sync_sampler = sync.sampler_handle();
    let local_seals = sync.local_seals(Arc::clone(&upload));
    sync.trigger();

    runtime.spawn(crate::network_watch::watch(sync.new_episode_handle()));
    struct SleepWatchGuard {
        sleep: crate::sleep_inhibit::SleepInhibit,
        task: tokio::task::JoinHandle<()>,
    }
    impl Drop for SleepWatchGuard {
        fn drop(&mut self) {
            self.task.abort();
            self.sleep.release_all();
        }
    }
    let discovery_sleep_rx = sleep_inhibit.subscribe();
    let folder_sleep_rx = sleep_inhibit.subscribe();
    let _sleep_watch_guard = SleepWatchGuard {
        sleep: sleep_inhibit.clone(),
        task: runtime.spawn(crate::sleep_inhibit::watch(
            sleep_inhibit,
            sync.new_episode_handle(),
        )),
    };
    // Read before anything subscribes to state: the browser host and the panel
    // must see a held pause from the first snapshot, not after initialization.
    let starting_pause = crate::pause_hold::StartingPause::read(
        &config,
        clock.wall_seconds(),
        clock.monotonic_seconds(),
    );
    let initial_snapshot = initial_snapshot(
        &config,
        &starting_pause,
        first_target.presence,
        clock.monotonic_seconds(),
    );
    let snapshot = Arc::new(Mutex::new(initial_snapshot.clone()));
    let (states, tray_receiver) = WatchStateSink::channel(initial_snapshot);
    crate::source_intake::ensure(&config.state_dir());
    let agent_sessions_wake = crate::agent_sessions::WakeSignal::default();
    let agent_task = runtime.spawn(crate::agent_sessions::run(
        config.state_dir(),
        Arc::clone(&upload),
        tray_receiver.clone(),
        agent_sessions_wake.clone(),
    ));
    let (obsidian, obsidian_task) = crate::obsidian::start(
        runtime,
        config.base_dir.join("obsidian"),
        Arc::clone(&upload),
        tray_receiver.clone(),
        config.state_dir(),
    );
    let (screenshots, screenshots_task) = crate::screenshots::start(
        runtime,
        config.state_dir().join("screenshots"),
        Arc::clone(&upload),
        tray_receiver.clone(),
        config.state_dir(),
    );
    let folders_home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| config.base_dir.clone());
    let overlap_obsidian_dir = config.base_dir.join("obsidian");
    let overlap_screenshots = screenshots.clone();
    let (folders, folders_task) = {
        let _guard = runtime.enter();
        crate::folders::start(
            Arc::clone(&upload),
            config.state_dir().join("folders"),
            folders_home,
            config.state_dir(),
            Arc::new(move || {
                let obsidian = std::fs::read(overlap_obsidian_dir.join("source.json"))
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                    .and_then(|val| {
                        let enabled = val.get("enabled").and_then(|v| v.as_bool())?;
                        if !enabled {
                            return None;
                        }
                        let root = val.get("vault_root").and_then(|v| v.as_str())?;
                        let name = val
                            .get("vault_name")
                            .and_then(|v| v.as_str())
                            .map(str::to_owned)
                            .unwrap_or_else(|| {
                                std::path::Path::new(root)
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| "Obsidian".into())
                            });
                        Some((std::path::PathBuf::from(root), name))
                    });
                let shots = crate::screenshots::decode_document(&overlap_screenshots.state_json())
                    .and_then(|doc| {
                        if doc.mode != crate::screenshots::Mode::On {
                            return None;
                        }
                        doc.folder.map(|p| {
                            let name = doc.folder_name.unwrap_or_else(|| "Screenshots".into());
                            (std::path::PathBuf::from(p), name)
                        })
                    });
                crate::folders::OverlapContext {
                    obsidian,
                    screenshots: shots,
                }
            }),
            folder_sleep_rx,
        )
    };
    {
        let mut pause_rx = tray_receiver.clone();
        let pause_folders = folders.clone();
        runtime.spawn(async move {
            pause_folders.set_computer_paused(pause_rx.borrow().paused);
            while pause_rx.changed().await.is_ok() {
                pause_folders.set_computer_paused(pause_rx.borrow().paused);
            }
        });
    }
    let (incoming_commands, router_receiver) = std::sync::mpsc::channel();
    let commands = CommandSender::new(incoming_commands.clone());
    let legacy_probe = crate::terminal::control::production_legacy_probe(config.state_dir());
    let (terminal_legacy_fresh, terminal_legacy_periodic) =
        crate::terminal::control::production_supervisor_legacy_probes(config.state_dir());
    let terminal = {
        let wake = sync_trigger.clone();
        let seals = local_seals.clone();
        let mut terminal_config = crate::terminal::supervisor::SupervisorConfig::new(
            config.captures_dir(),
            config.state_dir(),
            terminal_legacy_fresh,
            Arc::new(move |closed| {
                seals.terminal(&closed);
                wake.trigger();
            }),
            terminal_activity,
        );
        terminal_config.periodic_legacy = Some(terminal_legacy_periodic);
        terminal_config.enabled = config.terminal;
        terminal_config.paused = starting_pause.paused;
        terminal_config.settings = crate::terminal::settings::TerminalSettings::from_saved(
            config.terminal_settings.as_ref(),
        );
        terminal_config
            .settings
            .ignored
            .extend(config.misplaced_terminal_settings.iter().cloned());
        crate::terminal::supervisor::TerminalSupervisor::spawn(terminal_config)
            .map_err(|error| ObserverError::Io(format!("terminal thread: {error}")))?
    };
    let terminal_switches = terminal.switches();
    let pending_pauses = Arc::new(Mutex::new(0usize));
    let queued = Arc::clone(&pending_pauses);
    let immediate_hold = terminal_switches.clone();
    let effective_settings = Arc::new(Mutex::new(Some(crate::window_control::SettingsDocument {
        draw_cursor: config.draw_cursor,
        start_paused: config.start_paused,
        segment_interval: config.segment_interval,
        activity_source: config.activity_source,
        activity_titles: config.activity_titles,
        activity_urls: config.activity_urls,
        activity_exclude_apps: config.activity_exclude_apps.clone(),
        activity_exclude_titles: config.activity_exclude_titles.clone(),
        activity_through_pause: config.activity_through_pause,
        activity_only: config.activity_only,
        terminal: config.terminal,
        desktop_capture: config.desktop_capture,
        audio_capture: config.audio_capture,
        journal_notice_alerts: initial_notice_alerts,
        terminal_status: String::new(),
    })));
    let pause_portal = Arc::clone(&portal);
    let input_settings = Arc::clone(&effective_settings);
    let audio_status = audio_stop.clone();
    let live_settings: Arc<dyn crate::window_control::LiveSettings> =
        Arc::new(crate::terminal::control::DaemonLiveSettings {
            terminal: terminal_switches.clone(),
            terminal_sync: terminal_sync.clone(),
            commands: Mutex::new(commands.tray_sender()),
            audio_status: Arc::new(move || {
                audio_status
                    .as_ref()
                    .is_some_and(|device| device.lock().expect("audio input").audio_available())
            }),
            inputs: Arc::new(move |screen, audio| {
                // CLI and window writes both reach this point. Only a falling
                // edge owns a portal to cancel. A redundant off must leave the
                // next grant's child token intact.
                if let Some(effective) = input_settings.lock().expect("live settings").as_mut() {
                    if effective.desktop_capture && !screen {
                        portal.lock().expect("portal token").cancel();
                    }
                    effective.desktop_capture = screen;
                    effective.audio_capture = audio;
                }
                if let Some(a) = &audio_stop {
                    let mut device = a.lock().expect("audio input");
                    device.blocked = !audio;
                    if !audio {
                        // Off may arrive while the observer waits for a portal.
                        // Hand the authorized tail to the observer before dropping the worker.
                        if let LazyAudioState::Running(input) = &device.state {
                            device.tail = Some(input.final_chunk());
                        }
                        device.release();
                    }
                }
            }),
            notices: notices_handle.clone(),
        });
    let takeover = {
        let wake = sync_trigger.clone();
        crate::terminal::takeover_runner::TakeoverRunner::spawn(
            crate::terminal::takeover_runner::RunnerParts {
                state_dir: config.state_dir(),
                paths: config_paths.clone(),
                live: Arc::clone(&live_settings),
                runner: Arc::new(crate::cli::SystemRunner),
                sources: Arc::new(crate::terminal::legacy_find::LegacyRootSources::current),
                wake_sync: Arc::new(move || wake.trigger()),
                stop_timeout: crate::terminal::takeover::STOP_TIMEOUT,
                retry_interval: crate::terminal::takeover_runner::RETRY_INTERVAL,
            },
        )
        .map_err(|error| ObserverError::Io(format!("terminal move thread: {error}")))?
    };
    let requests = crate::control_request::RequestServer::spawn(
        &config.state_dir(),
        Arc::new(crate::terminal::control::DaemonApplier {
            paths: config_paths,
            live: Arc::clone(&live_settings),
            legacy: legacy_probe,
            state_dir: config.state_dir(),
            prepare: crate::terminal::control::production_takeover_prepare(),
            wake_takeover: Arc::new(takeover.wake()),
        }),
        crate::control_request::POLL_INTERVAL,
    )
    .map_err(|error| ObserverError::Io(format!("control requests: {error}")))?;
    let (initial_health, initial_progress) = sync_sampler.sample();
    let health = Arc::new(Mutex::new(initial_health));
    let progress = Arc::new(Mutex::new(initial_progress));
    let linked_shutdown_notify = Arc::new(tokio::sync::Notify::new());
    let (linked_start, window_control) = if process_epoch.is_some() {
        let shutdown_notify = Arc::clone(&linked_shutdown_notify);
        let on_confirmed = Some(sync_trigger.clone());
        let captures_dir = Some(config.captures_dir());
        let (mut supervisor, handler) = crate::window_control::WindowControlSupervisor::new(
            linked_state_lock,
            linked_upload,
            crate::config::ConfigPaths {
                base_dir: Some(config.base_dir.clone()),
                config_dir: Some(linked_root.clone()),
            },
            linked_stream,
            transport_enabled,
            open_journal.clone(),
            shutdown_notify,
            on_confirmed,
            sync.reset_handle(),
            Arc::new(crate::window_control::SystemCeremonyClock),
            crate::cli::hostname().unwrap_or_else(|_| "linux".into()),
            Arc::new(crate::window_control::ProductionOwnerStarter),
            Arc::new(crate::private_link::SplPairer),
            Arc::new(crate::private_file::NoWriteFault),
            Arc::clone(&health),
            Arc::clone(&snapshot),
            effective_settings,
            captures_dir,
            Some(Arc::clone(&activity_prefs)),
            Arc::new(Mutex::new(None)),
            Arc::new(crate::local_journal::SocketLocalJournal::default()),
        );
        supervisor.attach_live_settings(Arc::clone(&live_settings));
        let restart_obsidian = obsidian.clone();
        let restart_screenshots = screenshots.clone();
        let restart_folders = folders.clone();
        let source_cache_dir = config.state_dir();
        let notices_for_pairing = notices_handle.clone();
        supervisor.attach_new_pairing(Arc::new(move || {
            crate::shared_sources::forget(&source_cache_dir);
            crate::tiles::forget(&source_cache_dir);
            #[cfg(feature = "glow")]
            crate::glow::forget(&source_cache_dir);
            notices_for_pairing.reset_pairing();
            restart_obsidian.restart_send();
            restart_screenshots.restart_setup();
            restart_folders.restart_setup();
        }));
        supervisor.attach_activity_runtime(
            Arc::clone(&activity_fault),
            Arc::clone(&activity_capability),
        );
        handler.attach_activity_runtime(
            Arc::clone(&activity_fault),
            Arc::clone(&activity_capability),
        );
        (runtime.spawn(supervisor.run()), handler)
    } else {
        (
            runtime.spawn(async {
                Err::<(), _>(crate::private_link::PrivateStateError::BridgeUnavailable)
            }),
            crate::window_control::WindowControlHandler::default(),
        )
    };
    let browser = if crate::browser::ENABLED {
        browser_custody.clone().and_then(|custody| {
            start_browser(
                &config,
                tray_receiver.clone(),
                sync_trigger.clone(),
                local_seals.clone(),
                custody,
            )
        })
    } else {
        None
    };
    let signal_receiver = tray_receiver.clone();
    let _command_lifetime_sender = incoming_commands;
    let backends = Backends {
        video,
        audio,
        activity: CompositeActivityProbe::spawn_following(
            follower,
            ActivityState {
                session: first_target.presence,
                session_epoch: first_target.epoch,
                ..ActivityState::default()
            },
        ),
        mute,
        writer: FlacAudioWriter,
        events: UploadEventSink {
            sync: move |origin| {
                local_seals.note(origin);
                sync_trigger.trigger();
            },
        },
        clock,
        stats: BackgroundCaptureStats::new(),
        states,
    };
    let zone = Box::new(crate::segment::DeviceZoneReader::new(
        std::env::var_os("TZ"),
        std::path::PathBuf::from("/etc/localtime"),
        crate::segment::ZONE_INFO_DIRECTORIES
            .iter()
            .map(std::path::PathBuf::from)
            .collect(),
    ));
    let foreground = crate::activity_source::ProductionForeground::start(
        config.state_dir(),
        runtime.handle().clone(),
    );
    let mut observer = Observer::with_starting_pause(config, backends, zone, starting_pause);
    observer.install_activity(
        activity_prefs,
        Arc::clone(&activity_fault),
        activity_capability,
        Box::new(foreground),
    );
    // The supervisor closes the link when the last handler drops or on the notify below.
    // The desktop shell drops its handler as it stops, so hold one until sync has drained
    // the final segment over that link (runtime order step 7).
    let window_control_until_linked_stage = window_control.clone();
    let quit_pending = Arc::new(AtomicBool::new(false));
    let router_open_journal = open_journal.clone();
    let router_runtime = runtime.handle().clone();
    #[cfg(feature = "glow")]
    if crate::glow::start(
        runtime,
        observer.config.state_dir(),
        upload.clone(),
        observer_commands.clone(),
    )
    .is_err()
    {
        tracing::warn!("Could not start private input");
    }
    let command_router = thread::Builder::new()
        .name("tray-commands".into())
        .spawn(move || {
            route_incoming_commands(
                router_receiver,
                observer_commands,
                move || {
                    let mut count = queued.lock().expect("pause queue");
                    *count += 1;
                    immediate_hold.set_paused(true);
                    pause_portal.lock().expect("portal token").cancel();
                },
                move || trigger_open_journal(&router_open_journal, Some(&router_runtime)),
                move || trigger_quit_in_background(Arc::clone(&quit_pending)),
            );
        })
        .map_err(|error| ObserverError::Io(format!("tray command router: {error}")))?;
    let shared =
        crate::shared_sources::Worker::start(runtime, observer.config.clone(), Arc::clone(&upload));
    let tiles = crate::tiles::TilesHandle::new(Arc::clone(&upload), observer.config.state_dir());
    let tile_view = {
        let _runtime = runtime.enter();
        let view = crate::tile_view::TileViewHandle::new(
            tiles.clone(),
            Arc::clone(&upload),
            observer.config.state_dir(),
            window_control.clone(),
        );
        view.watch_away(tray_receiver.clone());
        view
    };
    let mut catalog = crate::sources_catalog::CatalogHandle::new(Arc::clone(&upload));
    catalog.discovery = crate::import_discovery::Service::start(
        runtime,
        Arc::clone(&upload),
        &observer.config,
        tray_receiver.clone(),
        discovery_sleep_rx,
    );
    sync.waiting_sources_registry().attach_sources(
        obsidian.clone(),
        screenshots.clone(),
        folders.clone(),
        catalog.discovery.clone(),
    );
    let desktop_shell = crate::shell::start(
        runtime,
        ShellInputs {
            config: observer.config.clone(),
            clock: observer.backends.clock.clone(),
            connection,
            snapshot,
            health,
            progress,
            tray_receiver,
            signal_receiver,
            sampler: sync_sampler,
            commands,
            open_journal: open_journal.clone(),
            window_control,
            shared: shared.refresh.clone(),
            obsidian: obsidian.clone(),
            screenshots: screenshots.clone(),
            folders: folders.clone(),
            imports: sync.import_handle(),
            exports,
            catalog,
            tiles,
            tile_view,
            notices: notices_handle,
            held_segments: crate::sync::HeldSegmentRemover::new(
                sync.segment_mutation_lock(),
                browser_custody.clone(),
                sync.facts_handle(),
                sync.segment_sources_handle(),
            ),
            agent_sessions_wake,
        },
    );
    let initialized = !stopped.load(Ordering::Acquire);
    let mut run_result = if initialized {
        observer.initialize()
    } else {
        Ok(())
    };
    if initialized && run_result.is_ok() {
        // systemd readiness precedes desktop-surface startup and observer initialization so its
        // watchdog can cover that work. This log marks the later point after both have completed.
        tracing::info!("observer initialization complete");
    }
    #[cfg(feature = "glow")]
    let mut glow: Option<crate::glow::Running> = None;
    let mut next_tick = Instant::now() + TICK_INTERVAL;
    // Startup can include portal consent and observer initialization. Once the tick loop is
    // ready, its successful five-second ticks own the watchdog heartbeat.
    drop(startup_heartbeat);
    let mut disconnected = false;
    while run_result.is_ok() && !stopped.load(Ordering::Acquire) {
        let browser_status = if browser.is_some() {
            crate::browser::status::read_running(
                &crate::browser::custody::Layout::new(&observer.config.base_dir),
                jiff::Timestamp::now().as_millisecond(),
            )
        } else {
            None
        };
        let browser_connected = browser_status
            .as_ref()
            .is_some_and(|b| !b.browsers.is_empty());
        let browser_room_full = browser_status.as_ref().is_some_and(|b| b.full);
        shared.update(crate::shared_sources::local(
            &observer.config,
            crate::shared_sources::LocalDesktop {
                session: observer.state.cached_activity.session,
                paused: observer.state.paused,
                screen_needs_attention: observer
                    .state
                    .screen_start_failure
                    .as_ref()
                    .is_some_and(crate::observer::ScreenStartFailure::needs_attention)
                    || activity_fault.token().is_some(),
                audio_available: observer.backends.audio.audio_available(),
            },
            &obsidian,
            &screenshots,
            &folders,
            terminal_sync.is_enabled(),
            browser_connected,
            browser_room_full,
        ));
        let now = Instant::now();
        let wake = if disconnected {
            thread::sleep(next_tick.saturating_duration_since(now));
            Err(RecvTimeoutError::Timeout)
        } else {
            let timeout = next_tick.saturating_duration_since(now);
            #[cfg(feature = "glow")]
            let timeout = if glow.is_some() {
                timeout.min(Duration::from_millis(100))
            } else {
                timeout
            };
            command_receiver.recv_timeout(timeout)
        };
        if stopped.load(Ordering::Acquire) {
            break;
        }
        #[cfg(feature = "glow")]
        if glow
            .as_ref()
            .is_some_and(|g| g.done() || Some(g.epoch) != observer.glow_epoch())
        {
            if let Some(active) = glow.take() {
                active.finish(runtime);
            }
            observer.release_glow();
            next_tick = Instant::now();
        }
        let was_paused = observer.state.paused;
        let applied_pause = wake.as_ref().is_ok_and(is_pause);
        match wake {
            #[cfg(feature = "glow")]
            Ok(TrayCommand::Glow) => {
                let epoch = observer.glow_epoch();
                if let Some(epoch) = epoch {
                    let started = Instant::now();
                    match observer.hold_for_glow() {
                        Ok(true) => {
                            // A cached unlocked sample from before admission is insufficient.
                            while started.elapsed() < Duration::from_secs(2)
                                && !stopped.load(Ordering::Acquire)
                            {
                                let current = observer.glow_epoch();
                                if crate::observer::ActivityProbe::activity_facts(
                                    &observer.backends.activity,
                                )
                                .sampled
                                .is_some_and(|at| at >= started)
                                {
                                    if current == Some(epoch) {
                                        glow = crate::glow::Running::launch(runtime, epoch);
                                    }
                                    break;
                                }
                                thread::sleep(Duration::from_millis(20));
                            }
                        }
                        Err(e) => run_result = Err(e),
                        _ => {}
                    }
                }
                if glow.is_none() {
                    let lock_unseen = observer.glow_lock_unseen();
                    let entered = runtime.enter();
                    crate::glow::refused(lock_unseen);
                    drop(entered);
                    observer.release_glow();
                    next_tick = Instant::now();
                }
            }
            #[cfg(feature = "glow")]
            Err(RecvTimeoutError::Timeout) if Instant::now() < next_tick => continue,
            Ok(command) => {
                let handle = runtime.handle();
                run_result = dispatch_wake(
                    &mut observer,
                    LoopWake::Command(command),
                    |observer, command| {
                        apply_command(observer, command, &open_journal, Some(handle))
                    },
                    |observer| tick_once(notifier.as_ref(), || observer.tick()),
                );
            }
            Err(RecvTimeoutError::Timeout) => {
                let handle = runtime.handle();
                run_result = dispatch_wake(
                    &mut observer,
                    LoopWake::Tick,
                    |observer, command| {
                        apply_command(observer, command, &open_journal, Some(handle))
                    },
                    |observer| tick_once(notifier.as_ref(), || observer.tick()),
                );
                next_tick = advance_tick_deadline(next_tick, Instant::now());
            }
            Err(RecvTimeoutError::Disconnected) => {
                tracing::error!("desktop command channel disconnected; using timed tick fallback");
                disconnected = true;
            }
        }
        // Only the observer can release a hold, on an actual resume. An
        // unpaused snapshot can be older than a pause queued during startup.
        if applied_pause || was_paused != observer.state.paused {
            finish_terminal_transition(
                &pending_pauses,
                applied_pause,
                observer.state.paused,
                || terminal_switches.set_paused(false),
            );
        }
    }
    notice_stop.cancel();
    runtime.block_on(shared.stop());
    #[cfg(feature = "glow")]
    if let Some(active) = glow.take() {
        active.finish(runtime);
    }
    observer.stop_activity_intake();
    if let Err(error) = notifier.stopping() {
        tracing::warn!(%error, "Failed to notify systemd stopping state");
    }
    requests.stop();
    takeover.stop();
    // The engine finalizes its open segment and restores the owner's tmux options
    // here, before sync takes its last pass.
    terminal.shutdown();
    if let Some(browser) = browser {
        runtime.block_on(browser.shutdown());
    }
    agent_task.abort();
    if let Some(task) = obsidian_task {
        runtime.block_on(obsidian.shutdown(task));
    }
    if let Some(task) = screenshots_task {
        runtime.block_on(screenshots.shutdown(task));
    }
    if let Some(task) = folders_task {
        runtime.block_on(folders.shutdown(task));
    }
    let linked_start = async move {
        linked_shutdown_notify.notify_one();
        drop(window_control_until_linked_stage);
        linked_start.await
    };
    let (shutdown, sync_shutdown, linked_shutdown) = runtime.block_on(shutdown_in_order(
        observer,
        (Observer::shutdown, || open_journal.close_current()),
        desktop_shell.shutdown(SHUTDOWN_TIMEOUT),
        sync.shutdown(SHUTDOWN_TIMEOUT),
        (linked_start, |linked_start| async move {
            match linked_start {
                Ok(Ok(())) => Ok(()),
                Ok(Err(error)) => {
                    tracing::warn!(%error, "Linked transport remained unavailable");
                    Ok(())
                }
                Err(error) => Err(ObserverError::Io(format!(
                    "linked startup task failed: {error}"
                ))),
            }
        }),
        &mut |stage| tracing::info!(stage, "shutdown progress"),
    ));
    if let Some(mut task) = notices_task {
        runtime.block_on(async {
            if tokio::time::timeout(SHUTDOWN_TIMEOUT, &mut task)
                .await
                .is_err()
            {
                tracing::warn!("Notice subscriber shutdown timed out; aborting");
                task.abort();
                let _ = tokio::time::timeout(Duration::from_millis(200), task).await;
            }
        });
    }
    drop(live_settings);
    drop(_command_lifetime_sender);
    // Detach rather than join: in normal shutdown all senders are already dropped so the
    // router exits immediately, while if a hung bus timed out DesktopShell::shutdown and
    // left a sender alive, shutdown must stay bounded.
    drop(command_router);
    stop_during_startup_is_clean(run_result, stopped.load(Ordering::Acquire))
        .and(shutdown)
        .and(sync_shutdown)
        .and(linked_shutdown)
}

pub(crate) fn initial_snapshot(
    config: &Config,
    starting_pause: &crate::pause_hold::StartingPause,
    session: crate::desktop_session::SessionPresence,
    mono: f64,
) -> StateSnapshot {
    StateSnapshot {
        mode: Mode::Idle,
        paused: starting_pause.paused,
        segment_open: false,
        captures_today: 0,
        total_size_mb: 0,
        pause_until: starting_pause.until_mono,
        segment_start_mono: None,
        process_start_mono: mono,
        session,
        activity_through_pause: false,
        // Wait for the first lock measurement, even on a live seat.
        away: true,
        screen_starting: initial_screen_starting(config, starting_pause.paused, session),
        screen_start_failure: None,
        screen_retry_seq: 0,
        audio_available: false,
        screen_lock_unseen: None,
    }
}

/// Whether `Observer::initialize` will attempt to start screen intake on this launch.
fn initial_screen_starting(
    config: &Config,
    starting_paused: bool,
    session: crate::desktop_session::SessionPresence,
) -> bool {
    !starting_paused && config.desktop_capture && !config.activity_only && session.is_live()
}

/// Handles observer-independent tray actions off the observer thread so Quit and Open Journal
/// still respond while `Observer::initialize` or a later retry waits on a portal prompt.
fn route_incoming_commands(
    incoming: std::sync::mpsc::Receiver<TrayCommand>,
    observer_commands: std::sync::mpsc::Sender<TrayCommand>,
    mut on_pause: impl FnMut(),
    mut on_open_journal: impl FnMut(),
    mut on_quit: impl FnMut(),
) {
    while let Ok(command) = incoming.recv() {
        match command {
            TrayCommand::Quit => on_quit(),
            TrayCommand::OpenJournal => on_open_journal(),
            other => {
                if is_pause(&other) {
                    on_pause();
                }
                if observer_commands.send(other).is_err() {
                    break;
                }
            }
        }
    }
}

fn trigger_quit_in_background(pending: Arc<AtomicBool>) {
    if pending.swap(true, Ordering::AcqRel) {
        return;
    }
    let worker = Arc::clone(&pending);
    if let Err(error) = thread::Builder::new()
        .name("tray-quit".into())
        .spawn(move || {
            if let Err(error) = crate::service::stop_for_window(&crate::cli::SystemRunner) {
                tracing::warn!(%error, "quit could not stop the user service");
            }
            worker.store(false, Ordering::Release);
        })
    {
        pending.store(false, Ordering::Release);
        tracing::warn!(%error, "failed to start background quit worker");
    }
}

const NOTIFICATION_TIMEOUT: Duration = Duration::from_secs(5);

fn dispatch_bounded<F>(
    runtime: Option<&tokio::runtime::Handle>,
    timeout: Duration,
    fut: F,
    on_timeout: impl FnOnce() + Send + 'static,
) where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let bounded = async move {
        if tokio::time::timeout(timeout, fut).await.is_err() {
            on_timeout();
        }
    };
    if let Some(handle) = runtime {
        handle.spawn(bounded);
    } else if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        rt.block_on(bounded);
    }
}

fn dispatch_notification(
    runtime: Option<&tokio::runtime::Handle>,
    notification: notify_rust::Notification,
    on_error: impl FnOnce(notify_rust::error::Error) + Send + 'static,
) {
    dispatch_bounded(
        runtime,
        NOTIFICATION_TIMEOUT,
        async move {
            if let Err(error) = notification.show_async().await {
                on_error(error);
            }
        },
        || tracing::debug!("desktop notification timed out"),
    );
}

fn trigger_open_journal_with(
    open_journal: &crate::private_link::OpenJournalAccess,
    runtime: Option<&tokio::runtime::Handle>,
    on_notify: impl Fn(Option<&tokio::runtime::Handle>) + Clone + Send + 'static,
) {
    let notify_runtime = runtime.cloned();
    let notify = move || {
        on_notify(notify_runtime.as_ref());
    };
    if open_journal.open_from_tray(notify.clone()).is_err() {
        notify();
    }
}

fn trigger_open_journal(
    open_journal: &crate::private_link::OpenJournalAccess,
    runtime: Option<&tokio::runtime::Handle>,
) {
    trigger_open_journal_with(open_journal, runtime, |notify_runtime| {
        let mut notification = notify_rust::Notification::new();
        notification
            .summary(text!("linux.panel.solstoneapp"))
            .body(crate::desktop_component::open_journal_remediation());
        dispatch_notification(notify_runtime, notification, |_| {});
    });
}

/// A stop that lands while screen sharing is still starting is an ordinary stop.
fn stop_during_startup_is_clean(
    run_result: Result<(), ObserverError>,
    stopped: bool,
) -> Result<(), ObserverError> {
    match run_result {
        Err(ObserverError::VideoStart(error)) if stopped && error == STARTUP_CANCELLED => {
            tracing::info!("stopped while screen sharing was still starting");
            Ok(())
        }
        other => other,
    }
}

pub(crate) fn browser_confirmed_pairing_id(config_dir: &std::path::Path) -> Option<String> {
    use crate::private_link::{DiskCredential, compute_pairing_id, read_disk_credential};
    if crate::journal_mark::pairing_commit_pending(config_dir) {
        return None;
    }
    match read_disk_credential(config_dir) {
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedConfirmed(credential)) => {
            Some(compute_pairing_id(&credential.client_cert_pem))
        }
        Ok(DiskCredential::Legacy(credential)) => {
            let id = compute_pairing_id(&credential.client_cert_pem);
            crate::journal_mark::is_pairing_confirmed(config_dir, &id).then_some(id)
        }
        _ => None,
    }
}

pub(crate) fn browser_generation_fingerprint(config_dir: &std::path::Path) -> Option<String> {
    use crate::private_link::{DiskCredential, journal_identity_key, read_disk_credential};
    match read_disk_credential(config_dir) {
        Ok(DiskCredential::Legacy(credential)) => Some(journal_identity_key(&credential)),
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedConfirmed(credential)) => Some(journal_identity_key(&credential)),
        _ => None,
    }
}

/// Write the browser registrations and open the browser endpoint. Pending pages stay
/// available across pairing changes. A failure here leaves the rest of the app running.
fn start_browser(
    config: &Config,
    paused: tokio::sync::watch::Receiver<StateSnapshot>,
    sync: SyncTrigger,
    seals: crate::sync::LocalSeals,
    custody_handle: Arc<Mutex<crate::browser::custody::Custody>>,
) -> Option<crate::browser::server::ServerHandle> {
    use crate::browser::{custody, registration, server};
    match (env::var_os("HOME"), crate::service::current_executable()) {
        (Some(home), Ok(executable)) => {
            if let Err(error) = registration::write_all(
                std::path::Path::new(&home),
                &registration::stable_binary(&executable),
                crate::browser::DEV_ENABLED,
            ) {
                tracing::warn!(%error, "Could not write every browser registration");
            }
        }
        _ => tracing::warn!("Could not locate the browser registrations"),
    }
    let endpoint = match crate::browser::production_endpoint_path() {
        Ok(endpoint) => endpoint,
        Err(error) => {
            tracing::warn!(%error, "Browser pages are unavailable");
            return None;
        }
    };
    let about_config = config.clone();
    let about_host = crate::about::host_facts();
    let about = Arc::new(move |facts: &custody::Facts| {
        let unknown = || crate::about::AboutBlock::unknown(about_host.clone()).native();
        let Some(pairing_id) = browser_confirmed_pairing_id(&about_config.config_dir) else {
            return unknown();
        };
        let block =
            crate::about::AboutBlock::snapshot(&about_config, &about_host, crate::about::now());
        if browser_confirmed_pairing_id(&about_config.config_dir).as_deref()
            != Some(pairing_id.as_str())
            || facts.generation.is_none()
        {
            return unknown();
        }
        block.native()
    });
    match server::start(server::ServerConfig {
        base_dir: config.base_dir.clone(),
        endpoint,
        custody: custody_handle,
        generation_fingerprint: Arc::new({
            let config_dir = config.config_dir.clone();
            move || browser_generation_fingerprint(&config_dir)
        }),
        dev_enabled: crate::browser::DEV_ENABLED,
        paused,
        on_period_finished: Arc::new(move || sync.trigger()),
        on_discard: Arc::new(move || seals.discard_browsers()),
        about,
    }) {
        Ok(handle) => Some(handle),
        Err(error) => {
            tracing::warn!(%error, "Browser pages are unavailable");
            None
        }
    }
}

fn apply_command<V, A, P, M, W, E, C, Q, N>(
    observer: &mut Observer<V, A, P, M, W, E, C, Q, N>,
    command: TrayCommand,
    open_journal: &crate::private_link::OpenJournalAccess,
    runtime: Option<&tokio::runtime::Handle>,
) where
    V: VideoCapture,
    A: crate::observer::AudioCapture,
    P: crate::observer::ActivityProbe,
    M: crate::observer::MuteProbe,
    W: crate::observer::AudioWriter,
    E: EventSink,
    C: Clock,
    Q: crate::observer::CaptureStatsSource,
    N: crate::observer::StateSink,
{
    match route_command(command) {
        ObserverAction::Desktop(TrayCommand::Control(control)) => {
            control.apply(|pause| match pause {
                Some(seconds) => observer.pause(seconds),
                None => observer.resume(),
            })
        }
        ObserverAction::Pause(seconds) => {
            observer.pause(seconds);
        }
        ObserverAction::Resume => {
            observer.resume();
        }
        ObserverAction::SetDesktopCapture(screen, audio) => {
            if let Err(error) = observer.set_inputs(screen, audio) {
                tracing::warn!(?error, "Failed to apply the desktop capture switch");
            }
        }
        ObserverAction::RetryScreen => {
            if let Err(error) = observer.retry_screen() {
                tracing::warn!(?error, "Failed to retry screen intake");
            }
        }
        ObserverAction::Quit => {
            if let Err(error) = crate::service::stop_for_window(&crate::cli::SystemRunner) {
                tracing::warn!(%error, "quit could not stop the user service");
            }
        }
        ObserverAction::Desktop(TrayCommand::OpenJournal) => {
            trigger_open_journal(open_journal, runtime);
        }
        ObserverAction::Desktop(command) => {
            if let Err(error) = crate::desktop_component::DesktopComponent::with_open_journal(
                observer.config.clone(),
                open_journal.clone(),
            )
            .perform_desktop_command(command.clone())
            {
                tracing::warn!(%error, "Failed to perform desktop command");
                if matches!(command, TrayCommand::CopyAbout(_)) {
                    let message = error.as_str();
                    let mut notification = notify_rust::Notification::new();
                    notification
                        .summary(text!("linux.panel.solstoneapp"))
                        .body(message);
                    dispatch_notification(runtime, notification, |notification_error| {
                        tracing::warn!(
                            %notification_error,
                            "Failed to show Open Journal notification"
                        );
                    });
                }
            } else if matches!(command, TrayCommand::CopyAbout(_)) {
                let mut notification = notify_rust::Notification::new();
                notification
                    .summary(text!("linux.panel.solstoneapp"))
                    .body(text!("linux.notification.copied"));
                dispatch_notification(runtime, notification, |error| {
                    tracing::debug!(%error, "Could not show clipboard confirmation");
                });
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ObserverAction {
    Pause(u64),
    Resume,
    SetDesktopCapture(bool, bool),
    RetryScreen,
    Quit,
    Desktop(TrayCommand),
}

fn route_command(command: TrayCommand) -> ObserverAction {
    match command {
        TrayCommand::Pause(seconds) => ObserverAction::Pause(seconds),
        TrayCommand::PauseIndefinite => ObserverAction::Pause(0),
        TrayCommand::Resume => ObserverAction::Resume,
        TrayCommand::SetDesktopCapture(screen, audio) => {
            ObserverAction::SetDesktopCapture(screen, audio)
        }
        TrayCommand::RetryScreen => ObserverAction::RetryScreen,
        TrayCommand::Quit => ObserverAction::Quit,
        command => ObserverAction::Desktop(command),
    }
}

fn advance_tick_deadline(previous: Instant, now: Instant) -> Instant {
    if now.saturating_duration_since(previous) > TICK_INTERVAL {
        now + TICK_INTERVAL
    } else {
        previous + TICK_INTERVAL
    }
}

enum LoopWake {
    Command(TrayCommand),
    Tick,
}

fn dispatch_wake<T, E>(
    owner: &mut T,
    wake: LoopWake,
    apply: impl FnOnce(&mut T, TrayCommand),
    tick: impl FnOnce(&mut T) -> Result<(), E>,
) -> Result<(), E> {
    match wake {
        LoopWake::Command(command) => {
            apply(owner, command);
            Ok(())
        }
        LoopWake::Tick => tick(owner),
    }
}

fn spawn_signal_task(stop: StopRequest, end: Arc<RunEnd>) -> Result<(), String> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut interrupt = signal(SignalKind::interrupt()).map_err(|error| error.to_string())?;
    let mut terminate = signal(SignalKind::terminate()).map_err(|error| error.to_string())?;
    tokio::spawn(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
        tracing::info!("Received shutdown signal");
        end.signalled.store(true, Ordering::Release);
        stop.begin();
    });
    Ok(())
}

/// Stops the run, asking to be started again, once this process's session bus
/// connection is closed by the bus.
fn spawn_bus_watch(
    connection: Connection,
    stop: StopRequest,
    end: Arc<RunEnd>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let reason = session_bus_gone(&connection).await;
        end.bus_lost.store(true, Ordering::Release);
        if stop.begin() {
            tracing::error!(
                %reason,
                "the session bus went away; stopping so the service starts again on the desktop's bus"
            );
        }
    })
}

/// One way to start a clean stop, shared by a signal and a lost session bus.
struct StopRequest {
    stopped: Arc<AtomicBool>,
    portal_startup_cancellation: CancellationToken,
    activity_prefs: Arc<crate::activity_prefs::ActivityPrefs>,
    /// The run loop's own queue. The loop sleeps on it until its next tick, so a stop has
    /// to arrive there too: at logout the desktop allows only a few seconds to exit.
    wake: std::sync::mpsc::Sender<TrayCommand>,
}

impl StopRequest {
    /// Whether this request started the stop: false when one was already under way.
    fn begin(&self) -> bool {
        if self.stopped.load(Ordering::Acquire) {
            return false;
        }
        self.activity_prefs
            .stop_intake_at(crate::activity_helpers::current_unix_ms());
        let first = !self.stopped.swap(true, Ordering::AcqRel);
        self.portal_startup_cancellation.cancel();
        // The loop reads `stopped` as soon as it wakes, before it looks at the command.
        let _ = self.wake.send(TrayCommand::Quit);
        first
    }
}

/// Resolves when the bus closes this connection: the user's bus stopped, or the login
/// whose bus it was ended. Every bus connection the process holds goes with it, the
/// screen-share portal's included (ashpd keeps one for the life of the process), and none
/// of them reconnects, so the only way back is a new process. A watch that can't be set
/// up on a live bus is not a lost bus: it logs and never resolves.
async fn session_bus_gone(connection: &Connection) -> String {
    use futures_util::StreamExt;
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.DBus")
        .and_then(|rule| rule.interface("org.freedesktop.DBus"))
        .and_then(|rule| rule.member("NameLost"))
        .and_then(|rule| rule.add_arg(crate::desktop_component::OBSERVER_BUS_NAME))
        .map(|rule| rule.build());
    let stream = match rule {
        Ok(rule) => zbus::MessageStream::for_match_rule(rule, connection, None).await,
        Err(error) => Err(error),
    };
    let mut stream = match stream {
        Ok(stream) => stream,
        Err(error) => {
            tracing::warn!(%error, "could not watch the session bus; a lost bus will need a restart");
            return std::future::pending().await;
        }
    };
    // Our name is never released or replaced, so this stream carries nothing until the
    // connection fails: an error, then its end.
    loop {
        match stream.next().await {
            Some(Ok(_)) => continue,
            Some(Err(error)) => return error.to_string(),
            None => return "the bus connection closed".to_owned(),
        }
    }
}

fn open_media_stack<V, A>(
    activity_only: bool,
    open_video: impl FnOnce() -> Result<V, ObserverError>,
    open_audio: impl FnOnce() -> Result<A, ObserverError>,
) -> Result<Option<(V, A)>, ObserverError> {
    if activity_only {
        return Ok(None);
    }
    Ok(Some((open_video()?, open_audio()?)))
}

enum CaptureVideo {
    Live(VideoBackend),
    Idle,
}

enum CaptureAudio {
    Live(Arc<Mutex<LazyAudio>>),
    Idle,
}

type SharedMuteProbe = Arc<Mutex<Option<crate::audio::backend::PulseMuteProbe>>>;

enum CaptureMute {
    Live(SharedMuteProbe),
    Idle,
}

enum LazyAudioState {
    NotStarted,
    Running(PulseAudioCapture),
    StartFailed,
}

/// The audio devices, opened when capture first starts and closed while desktop
/// capture is off.
struct LazyAudio {
    blocked: bool,
    tail: Option<crate::chunking::DrainedChunk>,
    #[cfg(feature = "glow")]
    detached: bool,
    state: LazyAudioState,
    probe: SharedMuteProbe,
}

impl LazyAudio {
    fn new(probe: SharedMuteProbe) -> Self {
        Self {
            #[cfg(feature = "glow")]
            detached: false,
            blocked: false,
            tail: None,
            state: LazyAudioState::NotStarted,
            probe,
        }
    }

    fn set_probe(&self, probe: Option<crate::audio::backend::PulseMuteProbe>) {
        *self.probe.lock().expect("mute probe lock") = probe;
    }
}

impl AudioCapture for LazyAudio {
    fn finish(&mut self) -> crate::chunking::DrainedChunk {
        let chunk = match &self.state {
            LazyAudioState::Running(audio) => audio.final_chunk(),
            _ => self
                .tail
                .take()
                .unwrap_or_else(crate::chunking::DrainedChunk::silent),
        };
        self.stop();
        chunk
    }
    fn drain(&mut self) -> crate::chunking::DrainedChunk {
        match &mut self.state {
            LazyAudioState::Running(audio) => audio.drain(),
            LazyAudioState::NotStarted | LazyAudioState::StartFailed => {
                crate::chunking::DrainedChunk::silent()
            }
        }
    }

    fn audio_available(&self) -> bool {
        match &self.state {
            LazyAudioState::NotStarted => false,
            LazyAudioState::Running(audio) => audio.audio_available(),
            LazyAudioState::StartFailed => false,
        }
    }

    fn fatal_error(&self) -> Option<String> {
        match &self.state {
            LazyAudioState::Running(audio) => audio.fatal_error(),
            LazyAudioState::NotStarted | LazyAudioState::StartFailed => None,
        }
    }

    fn stop(&mut self) {
        self.set_probe(None);
        if let LazyAudioState::Running(mut audio) =
            std::mem::replace(&mut self.state, LazyAudioState::NotStarted)
        {
            #[cfg(feature = "glow")]
            {
                self.detached |= !audio.stop_checked();
            }
            #[cfg(not(feature = "glow"))]
            audio.stop();
        }
    }

    #[cfg(feature = "glow")]
    fn stop_for_glow(&mut self) -> bool {
        self.stop();
        !self.detached
    }

    fn ensure_started(&mut self) -> Result<(), String> {
        if self.blocked {
            return Ok(());
        }
        if matches!(self.state, LazyAudioState::Running(_)) {
            return Ok(());
        }
        match PulseAudioCapture::spawn() {
            Ok((audio, probe)) => {
                self.state = LazyAudioState::Running(audio);
                self.set_probe(Some(probe));
                Ok(())
            }
            Err(error) => {
                self.state = LazyAudioState::StartFailed;
                Err(error)
            }
        }
    }

    fn release(&mut self) {
        self.stop();
    }
}

impl VideoCapture for CaptureVideo {
    fn start(
        &mut self,
        directory: &std::path::Path,
        draw_cursor: bool,
    ) -> Result<Vec<VideoStream>, String> {
        match self {
            Self::Live(video) => video.start(directory, draw_cursor),
            Self::Idle => Err("activity-only".into()),
        }
    }

    fn stop(&mut self) -> Result<Vec<StoppedStream>, String> {
        match self {
            Self::Live(video) => video.stop(),
            Self::Idle => Ok(Vec::new()),
        }
    }

    fn stop_for_shutdown(&mut self) -> Result<Vec<StoppedStream>, String> {
        match self {
            Self::Live(video) => video.stop_for_shutdown(),
            Self::Idle => Ok(Vec::new()),
        }
    }

    fn is_healthy(&self) -> bool {
        match self {
            Self::Live(video) => video.is_healthy(),
            Self::Idle => true,
        }
    }

    fn release(&mut self) {
        if let Self::Live(video) = self {
            // Stop closes the session. Keep the worker runtime alive for
            // ashpd's shared bus connection across later grants.
            let token = video.portal_startup_cancellation.child_token();
            if let Some(ActiveVideo::Portal(portal)) = video.active.as_mut() {
                portal.reset_startup(token.clone());
            }
            *video.portal.lock().expect("portal token") = token;
            video.last_failure = None;
        }
    }

    fn last_start_failure_kind(&self) -> Option<crate::observer::ScreenStartFailureKind> {
        match self {
            Self::Live(video) => video.last_start_failure_kind(),
            Self::Idle => None,
        }
    }
}

impl AudioCapture for CaptureAudio {
    fn finish(&mut self) -> crate::chunking::DrainedChunk {
        match self {
            Self::Live(audio) => audio.lock().expect("audio input").finish(),
            Self::Idle => crate::chunking::DrainedChunk::silent(),
        }
    }
    #[cfg(feature = "glow")]
    fn stop_for_glow(&mut self) -> bool {
        match self {
            Self::Live(a) => a.lock().expect("audio input").stop_for_glow(),
            Self::Idle => true,
        }
    }
    fn drain(&mut self) -> crate::chunking::DrainedChunk {
        match self {
            Self::Live(audio) => audio.lock().expect("audio input").drain(),
            Self::Idle => crate::chunking::DrainedChunk::silent(),
        }
    }

    fn audio_available(&self) -> bool {
        match self {
            Self::Live(audio) => audio.lock().expect("audio input").audio_available(),
            Self::Idle => false,
        }
    }

    fn fatal_error(&self) -> Option<String> {
        match self {
            Self::Live(audio) => audio.lock().expect("audio input").fatal_error(),
            Self::Idle => None,
        }
    }

    fn stop(&mut self) {
        if let Self::Live(audio) = self {
            audio.lock().expect("audio input").stop();
        }
    }

    fn ensure_started(&mut self) -> Result<(), String> {
        match self {
            Self::Live(audio) => audio.lock().expect("audio input").ensure_started(),
            Self::Idle => Ok(()),
        }
    }

    fn release(&mut self) {
        if let Self::Live(audio) = self {
            audio.lock().expect("audio input").release();
        }
    }
}

impl MuteProbe for CaptureMute {
    fn probe_muted(&mut self) -> Result<bool, String> {
        match self {
            Self::Live(probe) => match probe.lock().expect("mute probe lock").as_mut() {
                Some(probe) => probe.probe_muted(),
                None => Ok(false),
            },
            Self::Idle => Ok(false),
        }
    }
}

enum ActiveVideo {
    Portal(PortalVideoCapture),
    X11(X11VideoCapture),
}

/// Video capture pointed at the session the follower resolved. Every start reads the
/// current target, so a change of X display or of desktop kind is followed without a
/// restart.
struct VideoBackend {
    /// Built when capture first starts, so no desktop means no backend at all.
    active: Option<ActiveVideo>,
    target: SharedTarget,
    restore_token_path: std::path::PathBuf,
    portal_startup_cancellation: CancellationToken,
    portal: Arc<Mutex<CancellationToken>>,
    notifier: Arc<dyn ServiceNotifier>,
    runtime: Option<tokio::runtime::Handle>,
    last_failure: Option<crate::observer::ScreenStartFailureKind>,
}

fn backend_kind(target: &CaptureTarget) -> BackendKind {
    match target.kind {
        Some(DesktopKind::X11) => BackendKind::X11,
        Some(DesktopKind::Wayland) => BackendKind::Portal,
        // No live session yet: the startup environment is the only hint.
        None => select_backend(
            env::var("XDG_SESSION_TYPE").ok().as_deref(),
            env::var("WAYLAND_DISPLAY").ok().as_deref(),
            env::var("DISPLAY").ok().as_deref(),
        ),
    }
}

impl VideoBackend {
    fn new(
        config: &Config,
        portal_startup_cancellation: CancellationToken,
        portal: Arc<Mutex<CancellationToken>>,
        target: SharedTarget,
        notifier: Arc<dyn ServiceNotifier>,
        runtime: Option<tokio::runtime::Handle>,
    ) -> Self {
        Self {
            active: None,
            target,
            restore_token_path: config.restore_token_path(),
            portal_startup_cancellation,
            portal,
            notifier,
            runtime,
            last_failure: None,
        }
    }

    fn build(
        kind: BackendKind,
        target: &CaptureTarget,
        restore_token_path: &std::path::Path,
        portal_startup_cancellation: CancellationToken,
    ) -> Result<ActiveVideo, String> {
        match kind {
            BackendKind::X11 => X11VideoCapture::new(
                target
                    .display
                    .as_deref()
                    .or(env::var("DISPLAY").ok().as_deref()),
            )
            .map(ActiveVideo::X11),
            BackendKind::Portal => PortalVideoCapture::spawn_with_cancellation(
                AshpdPortalOps::new(),
                FileTokenStore::new(restore_token_path.to_path_buf()),
                NativeWaylandGeometry,
                GstreamerPipelineFactory::new()?,
                portal_startup_cancellation,
            )
            .map(ActiveVideo::Portal),
        }
    }

    fn follow_target(&mut self) -> Result<&mut ActiveVideo, String> {
        let target = self.target.lock().expect("capture target lock").clone();
        let wanted = backend_kind(&target);
        let rebuild = match (&mut self.active, target.kind) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(ActiveVideo::X11(capture)), Some(_)) if wanted == BackendKind::X11 => {
                if let Some(x_display) = target.display.as_deref()
                    && capture.display() != x_display
                {
                    tracing::info!(x_display, "X11 capture follows the active session");
                    capture.set_display(x_display);
                }
                false
            }
            (Some(ActiveVideo::Portal(_)), Some(_)) if wanted == BackendKind::Portal => false,
            (Some(_), Some(_)) => {
                tracing::info!(kind = ?wanted, "the active session is another kind of desktop; switching video backend");
                true
            }
        };
        if rebuild {
            self.active = Some(Self::build(
                wanted,
                &target,
                &self.restore_token_path,
                self.portal.lock().expect("portal token").clone(),
            )?);
        }
        self.active
            .as_mut()
            .ok_or_else(|| "no screen capture backend".to_owned())
    }
}

impl VideoCapture for VideoBackend {
    fn start(
        &mut self,
        directory: &std::path::Path,
        draw_cursor: bool,
    ) -> Result<Vec<VideoStream>, String> {
        self.last_failure = None;
        // A portal consent prompt can outlast the watchdog: this keeps feeding it
        // for as long as the start blocks the tick thread.
        let notifier = Arc::clone(&self.notifier);
        with_watchdog(notifier, STARTUP_WATCHDOG_INTERVAL, || {
            let runtime = self.runtime.clone();
            let active = self.follow_target()?;
            if let Err((elements, pipewire)) = screen_elements_present(active, runtime.as_ref()) {
                let joined = elements.join(", ");
                self.last_failure =
                    Some(crate::observer::ScreenStartFailureKind::MissingElements {
                        elements,
                        pipewire,
                    });
                return Err(format!("missing GStreamer element(s) {joined}"));
            }
            match active {
                ActiveVideo::Portal(value) => value.start(directory, draw_cursor),
                ActiveVideo::X11(value) => value.start(directory, draw_cursor),
            }
        })
    }
    fn stop(&mut self) -> Result<Vec<StoppedStream>, String> {
        match &mut self.active {
            // Every segment boundary closes the screen-share session. A desktop that has
            // stopped answering holds that close for its whole bounded budget, longer
            // than the watchdog: keep feeding it, as start does. The wait is bounded by
            // the portal's own stop budget, so a wedged worker still ends the run.
            Some(ActiveVideo::Portal(value)) => with_watchdog(
                Arc::clone(&self.notifier),
                STARTUP_WATCHDOG_INTERVAL,
                || value.stop(),
            ),
            Some(ActiveVideo::X11(value)) => value.stop(),
            None => Ok(Vec::new()),
        }
    }
    fn is_healthy(&self) -> bool {
        match &self.active {
            Some(ActiveVideo::Portal(value)) => value.is_healthy(),
            Some(ActiveVideo::X11(value)) => value.is_healthy(),
            None => true,
        }
    }
    fn last_start_failure_kind(&self) -> Option<crate::observer::ScreenStartFailureKind> {
        if let Some(failure) = &self.last_failure {
            return Some(failure.clone());
        }
        match &self.active {
            Some(ActiveVideo::Portal(value)) => value.last_start_failure_kind(),
            Some(ActiveVideo::X11(_)) | None => None,
        }
    }
}

static SCREEN_ELEMENTS_NOTICE_SHOWN: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// A screen pipeline can't be built while a GStreamer element it uses is missing.
/// Checked before the desktop is asked to share the screen, and the owner is told
/// once per run.
fn screen_elements_present(
    active: &ActiveVideo,
    runtime: Option<&tokio::runtime::Handle>,
) -> Result<(), (Vec<String>, bool)> {
    let output = std::path::Path::new("screen.webm");
    let (description, pipewire) = match active {
        ActiveVideo::Portal(_) => (crate::pipeline::pipeline_description(0, 0, output), true),
        ActiveVideo::X11(_) => (
            crate::pipeline::ximagesrc_pipeline_description(
                ":0",
                &crate::positions::BoxGeometry {
                    x1: 0,
                    y1: 0,
                    x2: 1,
                    y2: 1,
                },
                false,
                output,
            ),
            false,
        ),
    };
    let missing = crate::video::gstreamer::missing_elements(&description);
    if missing.is_empty() {
        return Ok(());
    }
    let elements = missing.join(", ");
    let body = if pipewire {
        message!("linux.notification.screenelementsmissing", "elements" => elements.as_str())
    } else {
        message!("linux.notification.screenelementsmissingx11", "elements" => elements.as_str())
    };
    if !SCREEN_ELEMENTS_NOTICE_SHOWN.swap(true, std::sync::atomic::Ordering::AcqRel) {
        let mut notification = notify_rust::Notification::new();
        notification
            .appname(text!("linux.metadata.name"))
            .summary(text!("linux.panel.solstoneapp"))
            .body(&body);
        dispatch_notification(runtime, notification, |error| {
            tracing::warn!(%error, "could not show the missing screen elements notice");
        });
    }
    Err((missing, pipewire))
}

/// Keeps the systemd watchdog fed while `work` blocks the tick thread.
fn with_watchdog<T>(
    notifier: Arc<dyn ServiceNotifier>,
    interval: Duration,
    work: impl FnOnce() -> T,
) -> T {
    let _heartbeat = WatchdogHeartbeat::spawn(notifier, interval);
    work()
}

fn is_pause(command: &TrayCommand) -> bool {
    matches!(
        command,
        TrayCommand::Pause(_)
            | TrayCommand::PauseIndefinite
            | TrayCommand::Control(crate::tray::Control { pause: Some(_), .. })
    )
}

fn finish_terminal_transition(
    pending: &Mutex<usize>,
    applied_pause: bool,
    paused: bool,
    release: impl FnOnce(),
) {
    let mut count = pending.lock().expect("pause queue");
    if applied_pause {
        *count -= 1;
    }
    if !paused && *count == 0 {
        release();
    }
}

struct UploadEventSink<W> {
    sync: W,
}

impl<W: Fn(&'static str) + Send> EventSink for UploadEventSink<W> {
    fn segment_completed(&mut self, event: SegmentCompletedEvent) {
        tracing::debug!(key = %event.key, "segment completed");
        (self.sync)(event.origin);
    }
}

/// Wall time is read from the system clock on every call, so it stays right across
/// suspend and clock corrections. Monotonic time measures how long capture ran and
/// does not advance while the computer is suspended.
#[derive(Clone)]
pub(crate) struct SystemClock {
    started: Instant,
}
impl SystemClock {
    pub(crate) fn new() -> Self {
        Self {
            started: Instant::now(),
        }
    }
}
impl Clock for SystemClock {
    fn wall_seconds(&self) -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64()
    }
    fn monotonic_seconds(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }
}

#[cfg(test)]
pub(crate) struct TestSupervisor {
    task: tokio::task::JoinHandle<Result<(), crate::private_link::PrivateStateError>>,
    shutdown: Arc<tokio::sync::Notify>,
    _handler: crate::window_control::WindowControlHandler,
}

#[cfg(test)]
impl TestSupervisor {
    pub(crate) fn start(
        config: &Config,
        lock: PrivateStateLock,
        upload: &Arc<UploadClient>,
        transport_enabled: bool,
        sync: Option<&SyncService>,
    ) -> Self {
        let shutdown = Arc::new(tokio::sync::Notify::new());
        let reset = sync.map_or_else(
            || {
                crate::sync::SyncResetHandle::new_for_test(
                    Arc::default(),
                    upload.link_facts(),
                    config.state_dir(),
                )
            },
            SyncService::reset_handle,
        );
        let snapshot = initial_snapshot(
            config,
            &crate::pause_hold::StartingPause::read(config, 0.0, 0.0),
            Default::default(),
            0.0,
        );
        let (supervisor, handler) = crate::window_control::WindowControlSupervisor::new(
            lock,
            Arc::clone(upload),
            crate::config::ConfigPaths {
                base_dir: Some(config.base_dir.clone()),
                config_dir: Some(config.config_dir.clone()),
            },
            config.stream.clone(),
            transport_enabled,
            Default::default(),
            Arc::clone(&shutdown),
            sync.map(SyncService::trigger_handle),
            reset,
            Arc::new(crate::window_control::SystemCeremonyClock),
            "test-device".into(),
            Arc::new(crate::window_control::ProductionOwnerStarter),
            Arc::new(crate::private_link::SplPairer),
            Arc::new(crate::private_file::NoWriteFault),
            Arc::new(Mutex::new(crate::sync_health::derive_health(
                &Default::default(),
                0.0,
                600.0,
            ))),
            Arc::new(Mutex::new(snapshot)),
            Arc::default(),
            Some(config.captures_dir()),
            None,
            Arc::default(),
            Arc::new(crate::local_journal::SocketLocalJournal::default()),
        );
        Self {
            task: tokio::spawn(supervisor.run()),
            shutdown,
            _handler: handler,
        }
    }

    pub(crate) async fn wait_for(&self, ready: impl Fn() -> bool) {
        // Some tests pause Tokio time to drive the mark recheck separately.
        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready() {
            if self.task.is_finished() {
                assert!(ready(), "supervisor exited during startup");
                break;
            }
            assert!(Instant::now() < deadline, "supervisor state did not change");
            tokio::task::yield_now().await;
        }
    }

    pub(crate) async fn shutdown(self) -> Result<(), crate::private_link::PrivateStateError> {
        self.shutdown.notify_one();
        tokio::time::timeout(Duration::from_secs(15), self.task)
            .await
            .expect("supervisor did not shut down")
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_only_skips_media_constructors() {
        let video_calls = std::cell::Cell::new(0);
        let audio_calls = std::cell::Cell::new(0);
        let opened = open_media_stack(
            true,
            || {
                video_calls.set(video_calls.get() + 1);
                Ok(())
            },
            || {
                audio_calls.set(audio_calls.get() + 1);
                Ok(())
            },
        )
        .unwrap();
        assert!(opened.is_none());
        assert_eq!(video_calls.get(), 0);
        assert_eq!(audio_calls.get(), 0);
    }

    #[test]
    fn a_stop_while_screen_sharing_starts_exits_cleanly() {
        let cancelled = || Err(ObserverError::VideoStart(STARTUP_CANCELLED.into()));
        assert!(stop_during_startup_is_clean(cancelled(), true).is_ok());
        assert!(stop_during_startup_is_clean(cancelled(), false).is_err());
        assert!(
            stop_during_startup_is_clean(
                Err(ObserverError::VideoStart("Start timed out".into())),
                true
            )
            .is_err()
        );
    }

    #[test]
    fn the_watchdog_stays_fed_while_a_screen_share_start_blocks() {
        #[derive(Default)]
        struct Counting(std::sync::atomic::AtomicUsize);
        impl ServiceNotifier for Counting {
            fn ready(&self) -> io::Result<()> {
                Ok(())
            }
            fn watchdog(&self) -> io::Result<()> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
            fn stopping(&self) -> io::Result<()> {
                Ok(())
            }
        }
        let notifier = Arc::new(Counting::default());
        with_watchdog(notifier.clone(), Duration::from_millis(5), || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while notifier.0.load(Ordering::SeqCst) < 3 {
                assert!(Instant::now() < deadline, "no heartbeat while blocked");
                thread::yield_now();
            }
        });
        let seen = notifier.0.load(Ordering::SeqCst);
        thread::sleep(Duration::from_millis(30));
        assert_eq!(
            notifier.0.load(Ordering::SeqCst),
            seen,
            "it stops with the work"
        );
    }

    #[test]
    fn media_intake_calls_both_constructors() {
        let opened = open_media_stack(false, || Ok("video"), || Ok("audio")).unwrap();
        assert_eq!(opened, Some(("video", "audio")));
    }

    use crate::{
        observer::StateSink,
        private_link::{
            CREDENTIALS_FILENAME, LinkFactState, PRIVATE_STATE_READY_LOCK_FILENAME,
            PrivateStateError, PrivateStateLock, persist_credential,
        },
        private_link_test_peer::PrivateLinkPeer,
        sync_health::{
            ProcessEpoch, SyncFacts, derive_health, load_facts_with_liveness, save_facts,
        },
        test_support::{MockServer, OpportunisticDefaultListenerTrap},
    };
    use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::atomic::AtomicUsize};

    #[derive(Default)]
    struct RecordingNotifier {
        events: Mutex<Vec<&'static str>>,
        watchdogs: AtomicUsize,
    }
    impl ServiceNotifier for RecordingNotifier {
        fn ready(&self) -> io::Result<()> {
            self.events.lock().unwrap().push("ready");
            Ok(())
        }
        fn watchdog(&self) -> io::Result<()> {
            self.watchdogs.fetch_add(1, Ordering::AcqRel);
            Ok(())
        }
        fn stopping(&self) -> io::Result<()> {
            self.events.lock().unwrap().push("stopping");
            Ok(())
        }
    }

    // Wall time comes from the system clock, not from the monotonic origin: monotonic
    // time stops during suspend, so wall time derived from it would fall behind.
    #[test]
    fn system_clock_wall_time_does_not_follow_the_monotonic_origin() {
        let started = Instant::now()
            .checked_sub(Duration::from_secs(60))
            .unwrap_or_else(Instant::now);
        let clock = SystemClock { started };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        assert!((clock.wall_seconds() - now).abs() < 5.0);
    }

    // READY precedes the startup watchdog, which covers every blocking startup phase.
    #[test]
    fn ready_precedes_startup_watchdog() {
        let notifier = Arc::new(RecordingNotifier::default());
        let dynamic: Arc<dyn ServiceNotifier> = notifier.clone();
        let heartbeat = begin_startup_with_interval(dynamic, Duration::from_millis(1));
        assert_eq!(&*notifier.events.lock().unwrap(), &["ready"]);
        let deadline = Instant::now() + Duration::from_secs(1);
        while notifier.watchdogs.load(Ordering::Acquire) == 0 && Instant::now() < deadline {
            thread::yield_now();
        }
        assert!(notifier.watchdogs.load(Ordering::Acquire) > 0);
        drop(heartbeat);
    }

    // construction heartbeat Drop stops and joins its worker before ticks can begin.
    #[test]
    fn construction_heartbeat_stops_on_drop() {
        let notifier = Arc::new(RecordingNotifier::default());
        let dynamic: Arc<dyn ServiceNotifier> = notifier.clone();
        let heartbeat = WatchdogHeartbeat::spawn(dynamic, Duration::from_millis(1));
        let deadline = Instant::now() + Duration::from_secs(1);
        while notifier.watchdogs.load(Ordering::Acquire) == 0 && Instant::now() < deadline {
            thread::yield_now();
        }
        drop(heartbeat);
        let stopped_at = notifier.watchdogs.load(Ordering::Acquire);
        thread::sleep(Duration::from_millis(5));
        assert!(stopped_at > 0);
        assert_eq!(notifier.watchdogs.load(Ordering::Acquire), stopped_at);
    }

    // successful ticks emit exactly one watchdog and failed ticks emit none.
    #[test]
    fn tick_once_watchdog_contract() {
        let notifier = RecordingNotifier::default();
        assert!(tick_once(&notifier, || Ok(())).is_ok());
        assert_eq!(notifier.watchdogs.load(Ordering::Acquire), 1);
        let failure = tick_once(&notifier, || {
            Err(ObserverError::VideoStart("failed".into()))
        });
        assert!(failure.is_err());
        assert_eq!(notifier.watchdogs.load(Ordering::Acquire), 1);
    }

    struct CommandObserver {
        now: f64,
        snapshot: StateSnapshot,
        states: WatchStateSink,
    }

    impl CommandObserver {
        fn pause(&mut self, seconds: u64) {
            self.snapshot.paused = true;
            self.snapshot.pause_until = (seconds > 0).then_some(self.now + seconds as f64);
            self.states.publish(self.snapshot.clone());
        }
    }

    fn command_observer() -> (CommandObserver, tokio::sync::watch::Receiver<StateSnapshot>) {
        let snapshot = StateSnapshot {
            mode: Mode::Idle,
            paused: false,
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
        };
        let (states, receiver) = WatchStateSink::channel(snapshot.clone());
        (
            CommandObserver {
                now: 42.0,
                snapshot,
                states,
            },
            receiver,
        )
    }

    fn apply_test_action(observer: &mut CommandObserver, action: ObserverAction) {
        if let ObserverAction::Pause(seconds) = action {
            observer.pause(seconds);
        }
    }

    fn route_test_command(observer: &mut CommandObserver, command: TrayCommand) {
        apply_test_action(observer, route_command(command));
    }

    #[test]
    fn every_tray_command_routes_to_one_action() {
        assert_eq!(
            route_command(TrayCommand::Pause(900)),
            ObserverAction::Pause(900)
        );
        assert_eq!(
            route_command(TrayCommand::PauseIndefinite),
            ObserverAction::Pause(0)
        );
        assert_eq!(route_command(TrayCommand::Resume), ObserverAction::Resume);
        for command in [
            TrayCommand::OpenJournal,
            TrayCommand::OpenUrl("https://example.test"),
            TrayCommand::ReportProblem(
                crate::tray_model::TrayStatus::Recording,
                crate::about::AboutBlock::unknown(crate::about::HostFacts::default()),
            ),
            TrayCommand::OpenConfig,
            TrayCommand::CopyInstructions,
        ] {
            assert_eq!(
                route_command(command.clone()),
                ObserverAction::Desktop(command)
            );
        }
    }

    // the production wake dispatcher applies a command before the next tick.
    #[test]
    fn command_between_ticks_has_bounded_latency() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(10));
            sender.send(TrayCommand::Pause(900)).unwrap();
        });
        let (mut observer, _) = command_observer();
        let ticks = Arc::new(AtomicUsize::new(0));
        let tick_count = Arc::clone(&ticks);
        let started = Instant::now();
        let command = receiver.recv_timeout(TICK_INTERVAL).unwrap();
        dispatch_wake(
            &mut observer,
            LoopWake::Command(command),
            route_test_command,
            move |_| {
                tick_count.fetch_add(1, Ordering::AcqRel);
                Ok::<(), ()>(())
            },
        )
        .unwrap();
        worker.join().unwrap();
        assert!(observer.snapshot.paused);
        assert_eq!(ticks.load(Ordering::Acquire), 0);
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    // real command routing publishes distinct timed anchors and all indefinite variants.
    #[test]
    fn pause_durations_produce_distinct_anchors() {
        let (mut observer, receiver) = command_observer();
        let mut anchors = Vec::new();
        for seconds in [900, 1800, 3600] {
            dispatch_wake(
                &mut observer,
                LoopWake::Command(TrayCommand::Pause(seconds)),
                route_test_command,
                |_| Ok::<(), ()>(()),
            )
            .unwrap();
            let published = receiver.borrow().clone();
            assert!(published.paused);
            anchors.push(published.pause_until.unwrap());
        }
        assert_eq!(anchors, [942.0, 1842.0, 3642.0]);

        dispatch_wake(
            &mut observer,
            LoopWake::Command(TrayCommand::PauseIndefinite),
            route_test_command,
            |_| Ok::<(), ()>(()),
        )
        .unwrap();
        let published = receiver.borrow().clone();
        assert!(published.paused);
        assert_eq!(published.pause_until, None);
    }

    struct TestVideo;
    impl crate::observer::VideoCapture for TestVideo {
        fn start(
            &mut self,
            _directory: &std::path::Path,
            _draw_cursor: bool,
        ) -> Result<Vec<crate::observer::VideoStream>, String> {
            Ok(vec![])
        }
        fn stop(&mut self) -> Result<Vec<crate::observer::StoppedStream>, String> {
            Ok(vec![])
        }
        fn is_healthy(&self) -> bool {
            true
        }
    }

    struct TestAudio;
    impl crate::observer::AudioCapture for TestAudio {
        fn drain(&mut self) -> crate::chunking::DrainedChunk {
            crate::chunking::StereoAccumulator::default().drain()
        }
        fn audio_available(&self) -> bool {
            true
        }
        fn fatal_error(&self) -> Option<String> {
            None
        }
        fn stop(&mut self) {}
    }

    struct TestActivity;
    impl crate::observer::ActivityProbe for TestActivity {
        fn probe(&mut self) -> Result<crate::observer::ActivityState, String> {
            Ok(crate::observer::ActivityState::default())
        }
    }

    struct TestMute;
    impl crate::observer::MuteProbe for TestMute {
        fn probe_muted(&mut self) -> Result<bool, String> {
            Ok(false)
        }
    }

    struct TestWriter;
    impl crate::observer::AudioWriter for TestWriter {
        fn write(
            &mut self,
            _frames: &[f32],
            _plan: &crate::encoding::AudioOutputPlan,
            _directory: &std::path::Path,
        ) -> Result<(), String> {
            Ok(())
        }
    }

    struct TestEventSink;
    impl crate::observer::EventSink for TestEventSink {
        fn segment_completed(&mut self, _event: crate::observer::SegmentCompletedEvent) {}
    }

    #[derive(Clone)]
    struct TestClock(f64);
    impl crate::observer::Clock for TestClock {
        fn wall_seconds(&self) -> f64 {
            self.0
        }
        fn monotonic_seconds(&self) -> f64 {
            self.0
        }
    }

    struct TestStats;
    impl crate::observer::CaptureStatsSource for TestStats {
        fn snapshot(
            &mut self,
            _root: &std::path::Path,
            _today: &str,
        ) -> crate::capture_stats::CaptureStats {
            crate::capture_stats::CaptureStats {
                captures_today: 0,
                total_size_mb: 0,
            }
        }
    }

    #[test]
    fn tray_menu_actions_drive_observer_pause_and_resume_transitions() {
        use ksni::Tray;
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
        let commands = CommandSender::new(cmd_tx);

        let initial_snapshot = StateSnapshot {
            mode: Mode::Idle,
            paused: false,
            segment_open: false,
            captures_today: 0,
            total_size_mb: 0,
            pause_until: None,
            segment_start_mono: None,
            process_start_mono: 42.0,
            session: Default::default(),
            activity_through_pause: false,
            away: false,
            screen_starting: false,
            screen_start_failure: None,
            screen_retry_seq: 0,
            audio_available: true,
            screen_lock_unseen: None,
        };
        let health = crate::sync_health::derive_health(
            &crate::sync_health::SyncFacts::default(),
            0.0,
            600.0,
        );
        let mut tray = crate::tray::KsniTray {
            model: crate::tray_model::build_with_open_journal(
                &initial_snapshot,
                42.0,
                &health,
                true,
            ),
            commands: commands.tray_sender(),
            watcher: None,
        };

        let (states, receiver) = WatchStateSink::channel(initial_snapshot);
        let backends = crate::observer::Backends {
            video: TestVideo,
            audio: TestAudio,
            activity: TestActivity,
            mute: TestMute,
            writer: TestWriter,
            events: TestEventSink,
            clock: TestClock(42.0),
            stats: TestStats,
            states,
        };
        struct DummyZone;
        impl crate::segment::ZoneSource for DummyZone {
            fn read_zone(&mut self, _: f64) -> crate::segment::ZoneReading {
                crate::segment::ZoneReading {
                    day: "20260101".into(),
                    hms: "000000".into(),
                    utc_offset_seconds: 0,
                    tz: None,
                }
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().into(),
            ..Config::default()
        };
        let mut observer = Observer::new(config, backends, Box::new(DummyZone));
        let open_journal = crate::private_link::OpenJournalAccess::default();

        let menu_items = tray.menu();
        let pause_submenu = menu_items
            .into_iter()
            .find_map(|item| match item {
                ksni::menu::MenuItem::SubMenu(sub) if sub.label == "pause" => Some(sub),
                _ => None,
            })
            .expect("pause submenu exists");

        // 1. 15 minutes -> Pause(900)
        let item_15m = match &pause_submenu.submenu[0] {
            ksni::menu::MenuItem::Standard(item) => item,
            _ => panic!("expected standard item"),
        };
        (item_15m.activate)(&mut tray);
        let cmd = cmd_rx.recv().unwrap();
        assert_eq!(cmd, TrayCommand::Pause(900));
        apply_command(&mut observer, cmd, &open_journal, None);
        let published = receiver.borrow().clone();
        assert!(published.paused);
        assert_eq!(published.pause_until, Some(942.0));

        // 2. 30 minutes -> Pause(1800)
        let item_30m = match &pause_submenu.submenu[1] {
            ksni::menu::MenuItem::Standard(item) => item,
            _ => panic!("expected standard item"),
        };
        (item_30m.activate)(&mut tray);
        let cmd = cmd_rx.recv().unwrap();
        assert_eq!(cmd, TrayCommand::Pause(1800));
        apply_command(&mut observer, cmd, &open_journal, None);
        let published = receiver.borrow().clone();
        assert!(published.paused);
        assert_eq!(published.pause_until, Some(1842.0));

        // 3. 1 hour -> Pause(3600)
        let item_1h = match &pause_submenu.submenu[2] {
            ksni::menu::MenuItem::Standard(item) => item,
            _ => panic!("expected standard item"),
        };
        (item_1h.activate)(&mut tray);
        let cmd = cmd_rx.recv().unwrap();
        assert_eq!(cmd, TrayCommand::Pause(3600));
        apply_command(&mut observer, cmd, &open_journal, None);
        let published = receiver.borrow().clone();
        assert!(published.paused);
        assert_eq!(published.pause_until, Some(3642.0));

        // 4. until I resume -> PauseIndefinite
        let item_indefinite = match &pause_submenu.submenu[3] {
            ksni::menu::MenuItem::Standard(item) => item,
            _ => panic!("expected standard item"),
        };
        (item_indefinite.activate)(&mut tray);
        let cmd = cmd_rx.recv().unwrap();
        assert_eq!(cmd, TrayCommand::PauseIndefinite);
        apply_command(&mut observer, cmd, &open_journal, None);
        let published = receiver.borrow().clone();
        assert!(published.paused);
        assert_eq!(published.pause_until, None);

        // 5. resume -> Resume. The menu offers resume only while paused, so the tray
        // takes the paused state the way the run loop gives it.
        tray.model = crate::tray_model::build_with_open_journal(&published, 42.0, &health, true);
        let menu_items = tray.menu();
        let resume_item = menu_items
            .into_iter()
            .find_map(|item| match item {
                ksni::menu::MenuItem::Standard(item) if item.label == "resume" => Some(item),
                _ => None,
            })
            .expect("resume item exists");
        (resume_item.activate)(&mut tray);
        let cmd = cmd_rx.recv().unwrap();
        assert_eq!(cmd, TrayCommand::Resume);
        apply_command(&mut observer, cmd, &open_journal, None);
        let published = receiver.borrow().clone();
        assert!(!published.paused);
        assert_eq!(published.pause_until, None);
    }

    // absolute deadlines advance without drift and skip catch-up storms.
    #[test]
    fn tick_deadline_advances_absolutely_and_skips_storms() {
        let start = Instant::now();
        assert_eq!(advance_tick_deadline(start, start), start + TICK_INTERVAL);
        let one_second_late = start + Duration::from_secs(1);
        assert_eq!(
            advance_tick_deadline(start, one_second_late),
            start + TICK_INTERVAL
        );
        let six_seconds_late = start + Duration::from_secs(6);
        let reset = advance_tick_deadline(start, six_seconds_late);
        assert_eq!(reset, six_seconds_late + TICK_INTERVAL);
        assert!(reset > six_seconds_late);
        let late = start + TICK_INTERVAL * 4;
        assert_eq!(advance_tick_deadline(start, late), late + TICK_INTERVAL);
    }

    // Segment completion wakes sync.
    #[tokio::test]
    async fn segment_completion_is_the_only_sync_trigger() {
        let count = Arc::new(AtomicUsize::new(0));
        let mut sink = UploadEventSink {
            sync: |origin| {
                assert_eq!(origin, "audio");
                count.fetch_add(1, Ordering::AcqRel);
            },
        };
        sink.segment_completed(SegmentCompletedEvent {
            key: "120000_300".into(),
            origin: "audio",
        });
        assert_eq!(count.load(Ordering::Acquire), 1);
    }

    // Desktop tasks stop before final observer work, sync, and linked-owner shutdown.
    #[tokio::test]
    async fn shutdown_order_includes_linked_owner_last() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let observer_events = Arc::clone(&events);
        let disable_events = Arc::clone(&events);
        let trace_events = Arc::clone(&events);
        let mut trace = move |event| trace_events.lock().unwrap().push(event);
        let results = shutdown_in_order(
            (),
            (
                move |_| {
                    observer_events
                        .lock()
                        .unwrap()
                        .push("final_segment_trigger");
                    Ok(())
                },
                move || {
                    disable_events.lock().unwrap().push("capability_closed");
                },
            ),
            async {
                events.lock().unwrap().push("desktop_stopped");
            },
            async { Ok(()) },
            (async {}, |()| async { Ok(()) }),
            &mut trace,
        )
        .await;
        assert!(results.0.is_ok() && results.1.is_ok() && results.2.is_ok());
        assert_eq!(
            &*events.lock().unwrap(),
            &[
                "open_journal_disabled",
                "capability_closed",
                "desktop_shutdown",
                "desktop_stopped",
                "observer_shutdown",
                "final_segment_trigger",
                "sync_shutdown",
                "sync_join_complete",
                "linked_start_join",
                "linked_start_join_complete",
                "linked_owner_shutdown",
                "linked_owner_join_complete",
            ]
        );
    }

    #[tokio::test]
    async fn linked_shutdown_failure_preserves_prior_shutdown_results() {
        let results = shutdown_in_order(
            (),
            (|_| Err(ObserverError::Io("observer failed".into())), || {}),
            async {},
            async {
                Err(tokio::task::spawn(async { panic!("sync failed") })
                    .await
                    .unwrap_err())
            },
            (async {}, |()| async {
                Err(ObserverError::Io("linked failed".into()))
            }),
            &mut |_| {},
        )
        .await;
        assert!(results.0.is_err());
        assert!(results.1.is_err());
        assert!(results.2.is_err());
    }

    #[tokio::test]
    async fn shutdown_waits_for_active_sync_and_linked_work() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sync_events = events.clone();
        let linked_events = events.clone();
        let results = shutdown_in_order(
            (),
            (|_| Ok(()), || {}),
            async {},
            async move {
                tokio::task::yield_now().await;
                sync_events.lock().unwrap().push("sync_complete");
                Ok(())
            },
            (async {}, move |()| async move {
                linked_events.lock().unwrap().push("linked_complete");
                Ok(())
            }),
            &mut |_| {},
        )
        .await;
        assert!(results.0.is_ok());
        assert!(results.1.is_ok());
        assert!(results.2.is_ok());
        assert_eq!(
            &*events.lock().unwrap(),
            &["sync_complete", "linked_complete"]
        );
    }

    async fn drive_real_link_start(
        temp: &tempfile::TempDir,
        transport_enabled: bool,
    ) -> (TestSupervisor, Arc<UploadClient>) {
        let legacy_origin = MockServer::new(Vec::new()).await;
        let default_listener = OpportunisticDefaultListenerTrap::bind();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().to_path_buf(),
            stream: "stream".to_owned(),
            ..Config::default()
        };
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        let lock = PrivateStateLock::acquire(temp.path()).unwrap();
        let owner = TestSupervisor::start(&config, lock, &upload, transport_enabled, None);
        assert_real_observer_ticks_advance();
        owner
            .wait_for(|| {
                let facts = upload.link_facts().snapshot();
                facts.pairing_required
                    || facts.journal_mark_held
                    || facts.private_state_invalid
                    || facts.config_sanitation_failed
                    || upload.has_capability()
            })
            .await;
        assert!(legacy_origin.requests().is_empty());
        default_listener.assert_zero_connections();
        (owner, upload)
    }

    fn assert_real_observer_ticks_advance() {
        let notifier = RecordingNotifier::default();
        tick_once(&notifier, || {
            crate::observer::tests::drive_real_observer_ticks();
            Ok(())
        })
        .unwrap();
        assert_eq!(notifier.watchdogs.load(Ordering::Acquire), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn missing_credentials_observer_ticks_without_transport() {
        let temp = tempfile::tempdir().unwrap();
        let (owner, upload) = drive_real_link_start(&temp, true).await;
        assert!(!upload.has_capability());
        assert!(upload.link_facts().snapshot().pairing_required);
        owner.shutdown().await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn malformed_credentials_observer_ticks_without_transport() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join(CREDENTIALS_FILENAME), b"{").unwrap();
        let (owner, upload) = drive_real_link_start(&temp, true).await;
        assert!(!upload.has_capability());
        #[cfg(feature = "spl2")]
        assert!(upload.link_facts().snapshot().private_state_invalid);
        #[cfg(not(feature = "spl2"))]
        assert!(upload.link_facts().snapshot().journal_mark_held);
        owner.shutdown().await.unwrap();
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test(start_paused = true)]
    async fn legacy_startup_requires_the_pairing_answer_lock() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().to_path_buf(),
            ..Config::default()
        };
        let peer = PrivateLinkPeer::start().await;
        persist_credential(temp.path(), &peer.credential()).unwrap();
        let lock = PrivateStateLock::acquire(temp.path()).unwrap();
        let _answer = crate::journal_mark::AnswerLock::acquire(temp.path())
            .await
            .unwrap();
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        let owner = TestSupervisor::start(&config, lock, &upload, true, None);
        assert!(
            matches!(owner.shutdown().await, Err(PrivateStateError::Io { source, .. })
            if source.kind() == io::ErrorKind::TimedOut)
        );
        assert!(!upload.has_capability());
        assert!(peer.requests().is_empty());
        peer.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn unavailable_peer_owner_starts_without_a_carrier_dial() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        persist_credential(temp.path(), &peer.credential()).unwrap();
        peer.shutdown().await;
        let (owner, upload) = drive_real_link_start(&temp, true).await;
        assert!(upload.has_capability());
        let facts = upload.link_facts().snapshot();
        assert!(facts.listener_ready);
        assert!(!facts.transport_unavailable);
        owner.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn linked_owner_holds_lock_through_bridge_task_join() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let mut owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let open_journal = crate::private_link::OpenJournalAccess::default();
        owner.install_open_journal_access(open_journal.clone());
        assert!(open_journal.available());
        assert!(matches!(
            PrivateStateLock::acquire(temp.path()),
            Err(PrivateStateError::LockContended)
        ));
        let joined = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let shutdown =
            tokio::spawn(owner.shutdown_with_join_probe(joined.clone(), release.clone()));
        joined.notified().await;
        assert!(!shutdown.is_finished());
        assert!(!open_journal.available());
        assert!(open_journal.open().is_err());
        assert!(matches!(
            PrivateStateLock::acquire(temp.path()),
            Err(PrivateStateError::LockContended)
        ));
        release.notify_one();
        shutdown.await.unwrap().unwrap();
        let lock = PrivateStateLock::acquire(temp.path()).unwrap();
        drop(lock);
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn private_state_lock_releases_only_after_join() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        assert!(matches!(
            PrivateStateLock::acquire(temp.path()),
            Err(PrivateStateError::LockContended)
        ));
        let joined = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let shutdown =
            tokio::spawn(owner.shutdown_with_join_probe(joined.clone(), release.clone()));
        joined.notified().await;
        assert!(matches!(
            PrivateStateLock::acquire(temp.path()),
            Err(PrivateStateError::LockContended)
        ));
        release.notify_one();
        shutdown.await.unwrap().unwrap();
        assert!(PrivateStateLock::acquire(temp.path()).is_ok());
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn setup_and_runtime_contend_on_same_canonical_lock() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let owner = start_private_link_owner(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        assert!(matches!(
            crate::private_link::setup(
                temp.path(),
                &temp.path().join("state"),
                "device",
                std::io::Cursor::new(b"pair")
            )
            .await,
            Err(PrivateStateError::LockContended)
        ));
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    fn tree_snapshot(root: &std::path::Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        let mut entries = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    entries.push((path.clone(), None));
                    pending.push(path);
                } else {
                    entries.push((path.clone(), Some(std::fs::read(&path).unwrap())));
                }
            }
        }
        entries.sort();
        entries
    }

    #[cfg(feature = "full-tests")]
    #[test]
    fn startup_waits_for_the_last_offline_owner_write_before_opening_inputs() {
        use crate::config::{ConfigPaths, OwnerSwitch, set_owner_switch};
        for (old, new, forced) in [
            (true, false, false),
            (false, true, false),
            (false, true, true),
        ] {
            let t = tempfile::tempdir().unwrap();
            let paths = ConfigPaths {
                base_dir: Some(t.path().join("data")),
                config_dir: Some(t.path().join("settings")),
            };
            let prepared = crate::config::resolve_config_paths(&paths);
            std::fs::create_dir_all(&prepared.config_dir).unwrap();
            std::fs::write(
                prepared.config_path(),
                serde_json::json!({
                    "desktop_capture": old, "terminal": old,
                    "activity_exclude_apps": ["private"], "config_version": 2
                })
                .to_string(),
            )
            .unwrap();
            let (_root, mut config, ..) = crate::cli::prepare_run_config(paths.clone()).unwrap();
            assert_eq!(
                (
                    config.desktop_capture,
                    config.audio_capture,
                    config.terminal
                ),
                (old, old, old)
            );
            config.stream = "override".into();
            config.segment_interval = 17;
            let writer = crate::terminal::control::own_switches(&config).unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            let joining = thread::spawn(move || {
                tx.send(()).unwrap();
                let owner = take_starting_switches(&mut config, forced).unwrap();
                (owner, config)
            });
            rx.recv().unwrap();
            for which in [
                OwnerSwitch::Screen,
                OwnerSwitch::Audio,
                OwnerSwitch::Terminal,
            ] {
                set_owner_switch(&paths, which, new).unwrap();
            }
            drop(writer);
            let (_owner, config) = joining.join().unwrap();
            assert_eq!(
                (
                    config.desktop_capture,
                    config.audio_capture,
                    config.terminal
                ),
                (new && !forced, new && !forced, new)
            );
            assert_eq!(config.activity_exclude_apps, ["private"]);
            assert_eq!(config.stream, "override");
            assert_eq!(config.segment_interval, 17);
        }
    }

    #[tokio::test]
    async fn second_instance_on_one_capture_root_refuses_and_leaves_the_first_intact() {
        let temp = tempfile::tempdir().unwrap();
        let base_dir = temp.path().join("home/.local/share/solstone-linux");
        let paths_for = |config: &str| crate::config::ConfigPaths {
            base_dir: Some(base_dir.clone()),
            config_dir: Some(temp.path().join(config)),
        };
        let (first, first_config, ..) =
            crate::cli::prepare_run_config(paths_for("config-a")).unwrap();
        let live_segment = first_config
            .captures_dir()
            .join("20260924/120000_300.incomplete");
        std::fs::create_dir_all(&live_segment).unwrap();
        std::fs::write(live_segment.join("audio.flac"), b"live").unwrap();
        let before = tree_snapshot(&base_dir);

        assert!(matches!(
            crate::cli::prepare_run_config_waiting(paths_for("config-b"), Duration::ZERO),
            Err(PrivateStateError::CaptureRootInUse)
        ));
        assert_eq!(tree_snapshot(&base_dir), before);
        assert!(live_segment.join("audio.flac").exists());

        drop(first);
        let (second, ..) = crate::cli::prepare_run_config(paths_for("config-b")).unwrap();
        drop(second);
    }

    #[tokio::test]
    async fn prepare_run_config_lock_failure_does_not_mutate_config_or_private_state() {
        let temp = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let lock = PrivateStateLock::acquire(temp.path()).unwrap();
        let before = std::fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        assert!(matches!(
            crate::cli::prepare_run_config(crate::config::ConfigPaths {
                base_dir: Some(data.path().to_path_buf()),
                config_dir: Some(temp.path().to_path_buf()),
            }),
            Err(PrivateStateError::LockContended)
        ));
        let after = std::fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        assert_eq!(after, before);
        drop(lock);
    }

    #[tokio::test]
    async fn prepare_run_config_reset_failure_releases_lock_and_starts_no_private_link_transport() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let base_dir = temp.path().join("data");
        let config_dir = temp.path().join("config");
        std::fs::create_dir_all(&base_dir).unwrap();
        let state_path = base_dir.join("state");
        let prior_bytes = br#"{"schema_version":2,"link_epoch":"0808080808080808080808080808080808080808080808080808080808080808","link":{"listener_ready":true,"carrier_proven":true,"observer_registered":true}}"#;
        std::fs::write(&state_path, prior_bytes).unwrap();

        assert!(matches!(
            crate::cli::prepare_run_config(crate::config::ConfigPaths {
                base_dir: Some(base_dir.clone()),
                config_dir: Some(config_dir.clone()),
            }),
            Err(PrivateStateError::HealthInitializationFailed)
        ));
        assert_eq!(std::fs::read(&state_path).unwrap(), prior_bytes);
        assert!(!config_dir.join(PRIVATE_STATE_READY_LOCK_FILENAME).exists());
        let reacquired = PrivateStateLock::acquire(&config_dir).unwrap();
        drop(reacquired);
        assert!(peer.requests().is_empty());
        assert_eq!(peer.accepted_carriers(), 0);

        std::fs::remove_file(&state_path).unwrap();
        save_facts(
            &state_path,
            &SyncFacts {
                pending_confirmed: Some(0),
                link: Some(LinkFactState {
                    listener_ready: true,
                    carrier_proven: true,
                    observer_registered: true,
                    ..Default::default()
                }),
                link_epoch: Some(ProcessEpoch::for_test(8)),
                ..Default::default()
            },
        )
        .unwrap();
        let unready_owner = PrivateStateLock::acquire(&config_dir).unwrap();
        let liveness = PrivateStateLock::try_probe(&config_dir).unwrap();
        assert_eq!(
            liveness,
            crate::private_link::PrivateStateLockLiveness::LiveOwnerNotReady
        );
        let facts = load_facts_with_liveness(&state_path, liveness);
        assert!(facts.link.is_none());
        assert!(!matches!(
            derive_health(&facts, 1_000.0, 600.0).state,
            crate::sync_health::HealthState::ListenerReady
                | crate::sync_health::HealthState::Syncing
                | crate::sync_health::HealthState::Waiting
                | crate::sync_health::HealthState::Connected
        ));
        drop(unready_owner);
        let mut ready_owner = PrivateStateLock::acquire(&config_dir).unwrap();
        ready_owner.mark_ready().unwrap();
        let ready_liveness = PrivateStateLock::try_probe(&config_dir).unwrap();
        assert_eq!(
            ready_liveness,
            crate::private_link::PrivateStateLockLiveness::LiveOwner
        );
        assert!(
            load_facts_with_liveness(&state_path, ready_liveness)
                .link
                .is_some()
        );
        peer.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn disabled_transport_keeps_observer_ticks_advancing_and_exposes_sanitation_fact() {
        let temp = tempfile::tempdir().unwrap();
        let (owner, upload) = drive_real_link_start(&temp, false).await;
        assert!(!upload.has_capability());
        assert!(upload.link_facts().snapshot().config_sanitation_failed);
        assert!(matches!(
            owner.shutdown().await,
            Err(PrivateStateError::BridgeUnavailable)
        ));
    }

    async fn linked_upload_fixture(
        temp: &tempfile::TempDir,
        peer: &PrivateLinkPeer,
    ) -> (crate::private_link::PrivateLinkSession, Arc<UploadClient>) {
        let session = start_private_link_session(temp.path(), peer.credential(), "stream")
            .await
            .unwrap();
        let config = Config {
            config_dir: temp.path().to_path_buf(),
            stream: "stream".to_owned(),
            ..Config::default()
        };
        let client = Arc::new(UploadClient::new(
            &config,
            session.capability(),
            Arc::new(SystemClock::new()),
        ));
        (session, client)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn slow_large_upload_response_does_not_stop_observer_ticks() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, br#"{"status":"ok","segment":"large"}"#.to_vec());
        let gate = Arc::new(AtomicBool::new(false));
        peer.gate_next_response_nonblocking(gate.clone());
        let (session, client) = linked_upload_fixture(&temp, &peer).await;
        let media = temp.path().join("large.webm");
        std::fs::write(&media, vec![b'x'; 17 * 1024 * 1024]).unwrap();
        let upload =
            tokio::spawn(async move { client.upload_segment("20260101", "large", &[media]).await });
        peer.wait_for_requests(1).await;
        assert_real_observer_ticks_advance();
        assert!(!upload.is_finished());
        gate.store(true, Ordering::Release);
        peer.notify_response_gates();
        assert!(upload.await.unwrap().success);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn chunked_rejection_does_not_stop_observer_ticks() {
        let temp = tempfile::tempdir().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let (session, _client) = linked_upload_fixture(&temp, &peer).await;
        let stream =
            futures_util::stream::once(async { Ok::<_, std::io::Error>(vec![b'x'; 1024]) });
        let form = reqwest::multipart::Form::new().part(
            "files",
            reqwest::multipart::Part::stream(reqwest::Body::wrap_stream(stream)),
        );
        let request = tokio::spawn({
            let capability = session.capability();
            async move { capability.ingest(form, 1024).await }
        });
        assert_real_observer_ticks_advance();
        match request.await.unwrap() {
            crate::private_link::LinkOutcome::LocalRejected { status } => {
                assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
            }
            crate::private_link::LinkOutcome::Success { status, .. } => {
                panic!("chunked request unexpectedly succeeded with {status}");
            }
            crate::private_link::LinkOutcome::Forbidden => {
                panic!("chunked request unexpectedly reached guard");
            }
            crate::private_link::LinkOutcome::TransportUnavailable => {
                panic!("chunked rejection was reported as transport unavailable");
            }
        }
        assert!(peer.requests().is_empty());
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    // an unexpected shared UploadClient is still cancelled before shutdown reports the bug.
    #[test]
    fn singleton_lock_precedes_recovery_exactly() {
        let config = Config::default();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let setup_calls = Rc::clone(&calls);
        let recover_calls = Rc::clone(&calls);
        let run_calls = Rc::clone(&calls);
        assert_eq!(
            lifecycle(
                &config,
                move || {
                    setup_calls.borrow_mut().push("lock");
                    true
                },
                move |_, _| recover_calls.borrow_mut().push("recover"),
                move || {
                    run_calls.borrow_mut().push("construct");
                    Ok(())
                },
                || Ok(()),
                || false,
            ),
            0
        );
        assert_eq!(&*calls.borrow(), &["lock", "recover", "construct"]);
    }

    #[test]
    fn failed_singleton_lock_prevents_recovery_and_construction() {
        let config = Config::default();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let setup_calls = Rc::clone(&calls);
        let recover_calls = Rc::clone(&calls);
        assert_eq!(
            lifecycle(
                &config,
                move || {
                    setup_calls.borrow_mut().push("lock");
                    false
                },
                move |_, _| recover_calls.borrow_mut().push("recover"),
                || Ok(()),
                || Ok(()),
                || false,
            ),
            1
        );
        assert_eq!(&*calls.borrow(), &["lock"]);
    }

    mod upgrade_composition {
        use super::*;
        use crate::{
            cli::dispatch_setup_with_pairer_for_test,
            config::{ConfigPaths, sanitize_link_authority_with_fault},
            private_file::{DurableWriteFault, DurableWriteStage},
            private_link::{Pairer, PrivateStateLock, load_credential},
            sync::cleanup_synced_day_for_composition,
        };
        use std::{
            fs,
            future::Future,
            io::Cursor,
            os::unix::fs::PermissionsExt,
            path::PathBuf,
            pin::Pin,
            sync::atomic::{AtomicUsize, Ordering},
        };

        struct CompositionPairer {
            credential: spl_transport::credential::Credential,
            calls: Arc<AtomicUsize>,
            fail: bool,
        }

        impl Pairer for CompositionPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> Pin<
                Box<
                    dyn Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                Box::pin(async move {
                    self.calls.fetch_add(1, Ordering::SeqCst);
                    if self.fail {
                        Err(PrivateStateError::PairingFailed)
                    } else {
                        Ok(self.credential.clone())
                    }
                })
            }
        }

        struct FailStage(DurableWriteStage);

        impl DurableWriteFault for FailStage {
            fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
                if stage == self.0 {
                    Err(io::Error::other("injected upgrade sanitation failure"))
                } else {
                    Ok(())
                }
            }
        }

        fn old_config() -> serde_json::Value {
            serde_json::json!({
                "server_url": "https://legacy.invalid/private",
                "key": "legacy-key-sentinel",
                "chat_bridge_enabled": true,
                "stream": "desktop",
                "segment_interval": 173,
                "sync_max_retries": 0,
                "cache_retention_days": 0,
                "draw_cursor": false,
                "start_paused": false
            })
        }

        fn write_old_config(paths: &ConfigPaths) {
            let root = paths.config_dir.as_ref().unwrap();
            fs::create_dir_all(root).unwrap();
            fs::set_permissions(root, fs::Permissions::from_mode(0o700)).unwrap();
            fs::write(
                root.join("config.json"),
                serde_json::to_vec_pretty(&old_config()).unwrap(),
            )
            .unwrap();
        }

        fn create_pending(config: &Config, day: &str) -> Vec<(PathBuf, Vec<u8>)> {
            ["120000_173", "120173_173", "120346_173"]
                .into_iter()
                .enumerate()
                .map(|(index, name)| {
                    let path = config.captures_dir().join(day).join("archon").join(name);
                    let body = format!("byte-distinct-upgrade-segment-{index}").into_bytes();
                    fs::create_dir_all(&path).unwrap();
                    fs::write(path.join("screen.webm"), &body).unwrap();
                    (path, body)
                })
                .collect()
        }

        fn assert_pending_unchanged(pending: &[(PathBuf, Vec<u8>)], present: &[bool]) {
            for ((path, bytes), expected) in pending.iter().zip(present) {
                assert_eq!(path.exists(), *expected, "{}", path.display());
                assert!(!path.with_extension("failed").exists());
                if *expected {
                    assert_eq!(fs::read(path.join("screen.webm")).unwrap(), *bytes);
                }
            }
        }

        async fn start_owner(
            config: &Config,
            lock: PrivateStateLock,
        ) -> (TestSupervisor, Arc<UploadClient>) {
            let upload = Arc::new(UploadClient::new(
                config,
                None::<PrivateLinkCapability>,
                Arc::new(SystemClock::new()),
            ));
            let owner = TestSupervisor::start(config, lock, &upload, true, None);
            owner.wait_for(|| upload.has_capability()).await;
            assert_real_observer_ticks_advance();
            (owner, upload)
        }

        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn old_config_unpaired_capture_pair_once_custody_and_restart() {
            for stage in [
                DurableWriteStage::Create,
                DurableWriteStage::Write,
                DurableWriteStage::Fsync,
                DurableWriteStage::Rename,
                DurableWriteStage::DirSync,
            ] {
                let temp = tempfile::tempdir().unwrap();
                let paths = ConfigPaths {
                    base_dir: Some(temp.path().join("data")),
                    config_dir: Some(temp.path().join("config")),
                };
                write_old_config(&paths);
                let before =
                    fs::read(paths.config_dir.as_ref().unwrap().join("config.json")).unwrap();
                assert!(
                    sanitize_link_authority_with_fault(&paths, &FailStage(stage)).is_err(),
                    "{stage:?}"
                );
                if stage != DurableWriteStage::DirSync {
                    assert_eq!(
                        fs::read(paths.config_dir.as_ref().unwrap().join("config.json")).unwrap(),
                        before
                    );
                }
            }

            let temp = tempfile::tempdir().unwrap();
            let paths = ConfigPaths {
                base_dir: Some(temp.path().join("data")),
                config_dir: Some(temp.path().join("config")),
            };
            write_old_config(&paths);
            let peer = PrivateLinkPeer::start().await;
            let (lock, config, transport_enabled, _process_epoch, _) =
                crate::cli::prepare_run_config(paths.clone()).unwrap();
            assert!(transport_enabled);
            let persisted: serde_json::Value =
                serde_json::from_slice(&fs::read(config.config_path()).unwrap()).unwrap();
            for legacy in [
                "server_url",
                "key",
                "chat_bridge_enabled",
                "cache_retention_days",
            ] {
                assert!(persisted.get(legacy).is_none());
            }
            assert_eq!(config.segment_interval, 173);
            assert!(!config.draw_cursor);
            let day = "20260101";
            let pending = create_pending(&config, day);
            assert_pending_unchanged(&pending, &[true, true, true]);

            let upload = Arc::new(UploadClient::new(
                &config,
                None::<PrivateLinkCapability>,
                Arc::new(SystemClock::new()),
            ));
            let first = TestSupervisor::start(&config, lock, &upload, true, None);
            first
                .wait_for(|| upload.link_facts().snapshot().pairing_required)
                .await;
            assert!(!upload.has_capability());
            assert!(matches!(
                PrivateStateLock::acquire(&config.config_dir),
                Err(PrivateStateError::LockContended)
            ));
            assert_real_observer_ticks_advance();
            assert!(peer.requests().is_empty());
            assert_eq!(peer.accepted_carriers(), 0);
            assert_pending_unchanged(&pending, &[true, true, true]);
            first.shutdown().await.unwrap();
            drop(upload);
            let released = PrivateStateLock::acquire(&config.config_dir).unwrap();
            drop(released);

            let failed_calls = Arc::new(AtomicUsize::new(0));
            let failed_pairer = CompositionPairer {
                credential: peer.credential(),
                calls: Arc::clone(&failed_calls),
                fail: true,
            };
            let failure_root = temp.path().join("failed-pairing");
            let mut failure_output = Vec::new();
            let mut failure_errors = Vec::new();
            assert_eq!(
                dispatch_setup_with_pairer_for_test(
                    &failed_pairer,
                    &failure_root,
                    &failure_root.join("state"),
                    "desktop",
                    Some("bramble quokka"),
                    Cursor::new(b"pair link with whitespace\n"),
                    &mut failure_output,
                    &mut failure_errors,
                )
                .await,
                1
            );
            assert_eq!(failed_calls.load(Ordering::SeqCst), 0);
            assert_eq!(
                String::from_utf8(failure_errors.clone()).unwrap(),
                format!("{}\n", crate::journal_mark::setup_bad_link_line())
            );
            failure_output.clear();
            failure_errors.clear();
            assert_eq!(
                dispatch_setup_with_pairer_for_test(
                    &failed_pairer,
                    &failure_root,
                    &failure_root.join("state"),
                    "desktop",
                    Some("bramble quokka"),
                    Cursor::new(format!(
                        "{}\n",
                        crate::private_link::DIRECT_PAIR_LINK_FOR_TEST
                    )),
                    &mut failure_output,
                    &mut failure_errors,
                )
                .await,
                1
            );
            assert_eq!(failed_calls.load(Ordering::SeqCst), 1);
            assert!(load_credential(&failure_root).unwrap().is_none());

            let pair_calls = Arc::new(AtomicUsize::new(0));
            let pairer = CompositionPairer {
                credential: peer.credential(),
                calls: Arc::clone(&pair_calls),
                fail: false,
            };
            let mut output = Vec::new();
            let mut errors = Vec::new();
            let mark = spl_core::mark::mark_from_jid(&peer.credential().instance_id).unwrap();
            let spec = mark.to_render_spec();
            let mark_str = format!("{} {}", spec.words[0], spec.words[1]);
            assert_eq!(
                dispatch_setup_with_pairer_for_test(
                    &pairer,
                    &config.config_dir,
                    &config.state_dir(),
                    "desktop",
                    Some(&mark_str),
                    Cursor::new(format!(
                        "{}\n",
                        crate::private_link::DIRECT_PAIR_LINK_FOR_TEST
                    )),
                    &mut output,
                    &mut errors,
                )
                .await,
                0
            );
            assert_eq!(pair_calls.load(Ordering::SeqCst), 1);
            assert!(errors.is_empty());
            assert!(load_credential(&config.config_dir).unwrap().is_some());

            let contended_lock = PrivateStateLock::acquire(&config.config_dir).unwrap();
            let (failed_owner, _) = start_owner(&config, contended_lock).await;
            assert_pending_unchanged(&pending, &[true, true, true]);
            failed_owner.shutdown().await.unwrap();

            let restart_lock = PrivateStateLock::acquire(&config.config_dir).unwrap();
            let (owner, upload) = start_owner(&config, restart_lock).await;
            assert_eq!(pair_calls.load(Ordering::SeqCst), 1);

            peer.enqueue_response(503, Vec::new());
            let transport_failure = upload
                .upload_segment(
                    day,
                    pending[0].0.file_name().unwrap().to_str().unwrap(),
                    &[pending[0].0.join("screen.webm")],
                )
                .await;
            assert_eq!(
                transport_failure.error_type,
                Some(crate::sync_health::ErrorType::Transient)
            );
            assert_pending_unchanged(&pending, &[true, true, true]);

            cleanup_synced_day_for_composition(
                config.clone(),
                Arc::clone(&upload),
                Arc::new(SystemClock::new()),
                day,
            )
            .await;
            assert_pending_unchanged(&pending, &[false, false, false]);
            assert_real_observer_ticks_advance();
            owner.shutdown().await.unwrap();
            drop(upload);
            let released = PrivateStateLock::acquire(&config.config_dir).unwrap();
            drop(released);

            let requests_before_final_restart = peer.requests().len();
            let (final_lock, final_config, final_transport, _process_epoch, _) =
                crate::cli::prepare_run_config(paths).unwrap();
            assert!(final_transport);
            let (final_owner, final_upload) = start_owner(&final_config, final_lock).await;
            assert_eq!(pair_calls.load(Ordering::SeqCst), 1);
            assert_eq!(peer.requests().len(), requests_before_final_restart);
            assert_real_observer_ticks_advance();
            final_owner.shutdown().await.unwrap();
            drop(final_upload);
            assert!(PrivateStateLock::acquire(&final_config.config_dir).is_ok());
            peer.shutdown().await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn held_wait_does_not_start_after_credential_disappears() {
        let temp = tempfile::tempdir().unwrap();
        let config_root = temp.path().join("config");
        let state_dir = temp.path().join("state");
        std::fs::create_dir_all(&config_root).unwrap();
        std::fs::create_dir_all(&state_dir).unwrap();

        let peer = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred = peer.credential();
        crate::private_link::persist_credential(&config_root, &cred).unwrap();

        let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);
        crate::journal_mark::write_pairing_answer(&config_root, "").unwrap();

        let paths = crate::config::ConfigPaths {
            base_dir: Some(state_dir.clone()),
            config_dir: Some(config_root.clone()),
        };
        let config = crate::config::load_config(paths).config;
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        let state_lock = PrivateStateLock::acquire(&config_root).unwrap();
        let owner = TestSupervisor::start(&config, state_lock, &upload, true, None);
        owner
            .wait_for(|| upload.link_facts().snapshot().journal_mark_held)
            .await;

        std::fs::remove_file(config_root.join("credentials.json")).unwrap();
        crate::journal_mark::write_pairing_answer(&config_root, &pairing_id).unwrap();

        tokio::time::advance(crate::journal_mark::JOURNAL_MARK_RECHECK_INTERVAL).await;
        owner
            .wait_for(|| upload.link_facts().snapshot().pairing_required)
            .await;
        assert!(!upload.link_facts().snapshot().journal_mark_held);
        assert!(!upload.has_capability());
        assert!(!owner.task.is_finished());
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn held_pairing_sends_nothing_until_confirm() {
        let temp = tempfile::tempdir().unwrap();
        let config_root = temp.path().join("config");
        let base_dir = temp.path().join("data");

        let paths = crate::config::ConfigPaths {
            base_dir: Some(base_dir),
            config_dir: Some(config_root.clone()),
        };
        let mut config = crate::config::load_config(paths).config;
        config.stream = "main".into();
        config.ensure_dirs().unwrap();
        std::fs::write(
            config
                .state_dir()
                .join(crate::sync::INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[]}\n",
        )
        .unwrap();
        let captures_dir = config.captures_dir();

        let peer = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred = peer.credential();
        let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);
        crate::private_link::persist_credential(&config_root, &cred).unwrap();
        crate::journal_mark::write_pairing_answer(&config_root, "").unwrap();

        let day = "2026-03-31";
        let stream_dir = captures_dir.join(day).join(&config.stream);
        std::fs::create_dir_all(&stream_dir).unwrap();
        let seg1 = stream_dir.join("120000_300");
        let seg2 = stream_dir.join("120500_300");
        std::fs::create_dir_all(&seg1).unwrap();
        std::fs::create_dir_all(&seg2).unwrap();
        std::fs::write(seg1.join("screen.webm"), b"video").unwrap();
        std::fs::write(seg2.join("screen.webm"), b"video").unwrap();

        let sha = spl_core::ca::sha256_hex(b"video");
        peer.enqueue_response(
            200,
            serde_json::to_vec(&serde_json::json!({
                "status": "ok",
                "segment": "k1",
                "file_descriptors": [{
                    "submitted": "screen.webm",
                    "written": "screen.webm",
                    "size": 5,
                    "sha256": sha,
                    "disposition": "written",
                }]
            }))
            .unwrap(),
        );
        peer.enqueue_response(
            200,
            serde_json::to_vec(&serde_json::json!({
                "status": "ok",
                "segment": "k2",
                "file_descriptors": [{
                    "submitted": "screen.webm",
                    "written": "screen.webm",
                    "size": 5,
                    "sha256": sha,
                    "disposition": "written",
                }]
            }))
            .unwrap(),
        );

        let state_lock = PrivateStateLock::acquire(&config_root).unwrap();
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        let sync = crate::sync::SyncService::start(
            config.clone(),
            upload.clone(),
            Arc::new(SystemClock::new()),
        );

        let owner = TestSupervisor::start(&config, state_lock, &upload, true, Some(&sync));
        owner
            .wait_for(|| upload.link_facts().snapshot().journal_mark_held)
            .await;

        tokio::time::advance(Duration::from_secs(59)).await;
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        assert!(!upload.has_capability());
        assert!(!owner.task.is_finished());
        assert!(
            !peer
                .requests()
                .iter()
                .any(|r| r.path.starts_with("/app/devices/ingest"))
        );

        crate::journal_mark::write_pairing_answer(&config_root, &pairing_id).unwrap();
        tokio::time::advance(Duration::from_secs(1)).await;
        owner.wait_for(|| upload.has_capability()).await;
        tokio::time::resume();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let ingest_count = peer
                    .requests()
                    .iter()
                    .filter(|r| r.method == "POST" && r.path == "/app/devices/ingest")
                    .count();
                if ingest_count >= 2 {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();

        let requests = peer.requests();
        let ingest_requests: Vec<_> = requests
            .iter()
            .filter(|r| r.method == "POST" && r.path == "/app/devices/ingest")
            .collect();
        assert_eq!(ingest_requests.len(), 2);

        sync.shutdown(Duration::from_secs(1)).await.unwrap();
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn held_pairing_sends_no_local_endpoints_until_confirm() {
        let temp = tempfile::tempdir().unwrap();
        let config_root = temp.path().join("config");
        let base_dir = temp.path().join("data");

        let paths = crate::config::ConfigPaths {
            base_dir: Some(base_dir),
            config_dir: Some(config_root.clone()),
        };
        let mut config = crate::config::load_config(paths).config;
        config.stream = "main".into();
        config.ensure_dirs().unwrap();
        std::fs::write(
            config
                .state_dir()
                .join(crate::sync::INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[]}\n",
        )
        .unwrap();
        let captures_dir = config.captures_dir();

        let peer = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let mut cred = peer.credential();
        cred.endpoints
            .push(spl_transport::credential::EndpointAddr {
                host: "192.0.2.9".into(),
                port: 7657,
            });
        let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);
        crate::private_link::persist_credential(&config_root, &cred).unwrap();
        crate::journal_mark::write_pairing_answer(&config_root, "").unwrap();

        let day = "2026-03-31";
        let stream_dir = captures_dir.join(day).join(&config.stream);
        std::fs::create_dir_all(&stream_dir).unwrap();
        let seg1 = stream_dir.join("120000_300");
        let seg2 = stream_dir.join("120500_300");
        std::fs::create_dir_all(&seg1).unwrap();
        std::fs::create_dir_all(&seg2).unwrap();
        std::fs::write(seg1.join("screen.webm"), b"video").unwrap();
        std::fs::write(seg2.join("screen.webm"), b"video").unwrap();

        let sha = spl_core::ca::sha256_hex(b"video");
        peer.enqueue_response(
            200,
            serde_json::to_vec(&serde_json::json!({
                "status": "ok",
                "segment": "k1",
                "file_descriptors": [{
                    "submitted": "screen.webm",
                    "written": "screen.webm",
                    "size": 5,
                    "sha256": sha,
                    "disposition": "written",
                }]
            }))
            .unwrap(),
        );
        peer.enqueue_response(
            200,
            serde_json::to_vec(&serde_json::json!({
                "status": "ok",
                "segment": "k2",
                "file_descriptors": [{
                    "submitted": "screen.webm",
                    "written": "screen.webm",
                    "size": 5,
                    "sha256": sha,
                    "disposition": "written",
                }]
            }))
            .unwrap(),
        );

        let state_lock = PrivateStateLock::acquire(&config_root).unwrap();
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        let sync = crate::sync::SyncService::start(
            config.clone(),
            upload.clone(),
            Arc::new(SystemClock::new()),
        );

        let owner = TestSupervisor::start(&config, state_lock, &upload, true, Some(&sync));
        owner
            .wait_for(|| upload.link_facts().snapshot().journal_mark_held)
            .await;

        tokio::time::advance(Duration::from_secs(59)).await;
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        assert!(!upload.has_capability());
        assert!(!owner.task.is_finished());

        sync.trigger();
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        assert!(!upload.has_capability());
        assert!(!owner.task.is_finished());

        assert!(peer.requests().is_empty());

        crate::journal_mark::write_pairing_answer(&config_root, &pairing_id).unwrap();
        tokio::time::advance(Duration::from_secs(1)).await;
        owner.wait_for(|| upload.has_capability()).await;
        tokio::time::resume();
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let endpoints_count = peer
                    .requests()
                    .iter()
                    .filter(|r| r.path == "/app/network/local-endpoints")
                    .count();
                if endpoints_count == 1 {
                    break;
                }
                assert!(
                    endpoints_count <= 1,
                    "expected at most 1 local-endpoints request, got {endpoints_count}"
                );
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();

        sync.shutdown(Duration::from_secs(1)).await.unwrap();
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn repair_grandfathers_and_syncs_to_original_peer() {
        use rustix::fd::AsFd;
        use std::fs;
        use std::io::Write;

        let temp = tempfile::tempdir().unwrap();
        let config_root = temp.path().join("config");
        let base_dir = temp.path().join("data");

        let paths = crate::config::ConfigPaths {
            base_dir: Some(base_dir),
            config_dir: Some(config_root.clone()),
        };
        let mut config = crate::config::load_config(paths).config;
        config.stream = "main".into();
        config.ensure_dirs().unwrap();
        let captures_dir = config.captures_dir();
        let state_dir = config.state_dir();

        let peer_x = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred_x = peer_x.credential();
        let id_x = crate::private_link::compute_pairing_id(&cred_x.client_cert_pem);
        crate::private_link::persist_credential(&config_root, &cred_x).unwrap();
        let cred_x_bytes_before = fs::read(config_root.join("credentials.json")).unwrap();

        let peer_y = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred_y = peer_y.credential();

        struct CustomPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for CustomPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        tty_peer.write_all(b"no\n").unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let res = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &CustomPairer(cred_y.clone()),
            &config_root,
            &state_dir,
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;
        let status = crate::cli::render_setup_result(res, &mut out, &mut err);
        assert_eq!(status, 1);
        assert_eq!(
            fs::read(config_root.join("credentials.json")).unwrap(),
            cred_x_bytes_before
        );

        let answer = crate::journal_mark::read_pairing_answer(&config_root)
            .unwrap()
            .unwrap();
        assert_eq!(answer.confirmed, id_x);

        let hex_y = spl_core::ca::sha256_hex(peer_y.client_der());
        let requests_y = peer_y.requests();
        assert_eq!(requests_y.len(), 1);
        assert_eq!(requests_y[0].method, "DELETE");
        assert_eq!(
            requests_y[0].path,
            format!("/app/network/api/clients/sha256:{hex_y}")
        );

        // Segment setup and sync pass
        let day = "2026-03-31";
        let stream_dir = captures_dir.join(day).join(&config.stream);
        std::fs::create_dir_all(&stream_dir).unwrap();
        std::fs::write(
            config
                .state_dir()
                .join(crate::sync::INGEST_CUTOVER_FILENAME),
            b"{\"segments\":[]}\n",
        )
        .unwrap();
        let seg = stream_dir.join("120000_300");
        std::fs::create_dir_all(&seg).unwrap();
        std::fs::write(seg.join("screen.webm"), b"video1").unwrap();

        let sha1 = spl_core::ca::sha256_hex(b"video1");
        peer_x.enqueue_response(
            200,
            serde_json::to_vec(&serde_json::json!({
                "status": "ok",
                "segment": "k1",
                "file_descriptors": [{
                    "submitted": "screen.webm",
                    "written": "screen.webm",
                    "size": 6,
                    "sha256": sha1,
                    "disposition": "written",
                }]
            }))
            .unwrap(),
        );

        let state_lock = PrivateStateLock::acquire(&config_root).unwrap();
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        let sync = crate::sync::SyncService::start(
            config.clone(),
            upload.clone(),
            Arc::new(SystemClock::new()),
        );

        let owner = TestSupervisor::start(&config, state_lock, &upload, true, Some(&sync));
        sync.trigger();
        let mut completed = false;
        for _ in 0..100 {
            tokio::task::yield_now().await;
            tokio::time::sleep(Duration::from_millis(20)).await;
            if !peer_x.requests().is_empty() {
                completed = true;
                break;
            }
        }
        assert!(completed);
        let requests_x = peer_x.requests();
        let ingest_requests: Vec<_> = requests_x
            .iter()
            .filter(|r| r.method == "POST" && r.path == "/app/devices/ingest")
            .collect();
        assert_eq!(ingest_requests.len(), 1);

        sync.shutdown(Duration::from_secs(1)).await.unwrap();
        owner.shutdown().await.unwrap();
        peer_x.shutdown().await;
        peer_y.shutdown().await;
    }

    #[test]
    fn terminal_stays_held_until_all_queued_pauses_have_finished() {
        let pending = Mutex::new(2);
        finish_terminal_transition(&pending, false, false, || panic!("stale startup"));
        finish_terminal_transition(&pending, true, true, || panic!("paused"));
        finish_terminal_transition(&pending, false, false, || panic!("another pending"));
        finish_terminal_transition(&pending, true, true, || panic!("paused"));
        let mut resumed = false;
        finish_terminal_transition(&pending, false, false, || resumed = true);
        assert!(resumed);
    }

    #[test]
    fn initial_screen_starting_matches_conditions_that_start_screen_intake() {
        let mut config = Config {
            desktop_capture: true,
            activity_only: false,
            ..Default::default()
        };
        assert!(initial_screen_starting(
            &config,
            false,
            crate::desktop_session::SessionPresence::Live
        ));
        assert!(!initial_screen_starting(
            &config,
            true,
            crate::desktop_session::SessionPresence::Live
        ));
        assert!(!initial_screen_starting(
            &config,
            false,
            crate::desktop_session::SessionPresence::NoDesktop
        ));
        config.desktop_capture = false;
        assert!(!initial_screen_starting(
            &config,
            false,
            crate::desktop_session::SessionPresence::Live
        ));
        config.desktop_capture = true;
        config.activity_only = true;
        assert!(!initial_screen_starting(
            &config,
            false,
            crate::desktop_session::SessionPresence::Live
        ));
    }

    #[test]
    fn command_router_handles_quit_and_open_journal_without_draining_observer_queue() {
        let (incoming_tx, incoming_rx) = std::sync::mpsc::channel();
        let (observer_tx, observer_rx) = std::sync::mpsc::channel();
        let (immediate_tx, immediate_rx) = std::sync::mpsc::channel();
        let quit_tx = immediate_tx.clone();
        let router = thread::spawn(move || {
            route_incoming_commands(
                incoming_rx,
                observer_tx,
                || {},
                move || {
                    let _ = immediate_tx.send("open_journal");
                },
                move || {
                    let _ = quit_tx.send("quit");
                },
            );
        });

        incoming_tx.send(TrayCommand::Pause(900)).unwrap();
        incoming_tx.send(TrayCommand::OpenJournal).unwrap();
        incoming_tx.send(TrayCommand::Quit).unwrap();
        incoming_tx.send(TrayCommand::Resume).unwrap();

        // Quit and OpenJournal complete before anyone drains the observer queue.
        assert_eq!(
            immediate_rx.recv_timeout(Duration::from_secs(1)),
            Ok("open_journal")
        );
        assert_eq!(
            immediate_rx.recv_timeout(Duration::from_secs(1)),
            Ok("quit")
        );
        assert_eq!(
            observer_rx.recv_timeout(Duration::from_secs(1)),
            Ok(TrayCommand::Pause(900))
        );
        assert_eq!(
            observer_rx.recv_timeout(Duration::from_secs(1)),
            Ok(TrayCommand::Resume)
        );
        assert!(observer_rx.try_recv().is_err());

        drop(incoming_tx);
        router.join().unwrap();
    }

    // A run ended by a lost session bus exits so the service manager starts it again.
    #[test]
    fn a_lost_session_bus_ends_the_run_with_the_restart_code() {
        let end = |bus_lost: bool, signalled: bool| RunEnd {
            bus_lost: AtomicBool::new(bus_lost),
            signalled: AtomicBool::new(signalled),
        };
        assert_eq!(exit_code_after_run(0, &end(true, false)), 75);
        assert_eq!(exit_code_after_run(1, &end(true, false)), 75);
        assert_eq!(exit_code_after_run(0, &end(false, false)), 0);
        assert_eq!(exit_code_after_run(1, &end(false, false)), 1);
        // A logout's SIGTERM and its bus going away arrive in either order: a plain stop.
        assert_eq!(exit_code_after_run(0, &end(true, true)), 0);
        assert_eq!(exit_code_after_run(0, &end(false, true)), 0);
    }

    // The second stop request finds the first under way and changes nothing.
    #[test]
    fn only_the_first_stop_request_starts_the_stop() {
        let config = Config::default();
        let stop = StopRequest {
            stopped: Arc::new(AtomicBool::new(false)),
            portal_startup_cancellation: CancellationToken::new(),
            activity_prefs: Arc::new(crate::activity_prefs::ActivityPrefs::new(&config)),
            wake: std::sync::mpsc::channel().0,
        };
        assert!(stop.begin());
        assert!(stop.stopped.load(Ordering::Acquire));
        assert!(stop.portal_startup_cancellation.is_cancelled());
        assert!(!stop.begin());
    }

    // The run loop sleeps on its queue until the next tick. A stop must not wait that out.
    #[test]
    fn a_stop_request_wakes_the_run_loop_before_its_next_tick() {
        let config = Config::default();
        let (wake, queue) = std::sync::mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = StopRequest {
            stopped: Arc::clone(&stopped),
            portal_startup_cancellation: CancellationToken::new(),
            activity_prefs: Arc::new(crate::activity_prefs::ActivityPrefs::new(&config)),
            wake,
        };
        let waiting = thread::spawn(move || {
            let woken = queue.recv_timeout(TICK_INTERVAL).is_ok();
            (woken, stopped.load(Ordering::Acquire))
        });
        assert!(stop.begin());
        assert_eq!(waiting.join().unwrap(), (true, true));
    }

    // The watch resolves when the other end of the bus connection goes away, and not before.
    #[cfg(feature = "full-tests")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_bus_watch_resolves_when_the_bus_closes_the_connection() {
        let (server_socket, client_socket) = tokio::net::UnixStream::pair().unwrap();
        let guid = zbus::Guid::generate();
        let (server, client) = tokio::join!(
            zbus::connection::Builder::unix_stream(server_socket)
                .server(guid)
                .unwrap()
                .p2p()
                .build(),
            zbus::connection::Builder::unix_stream(client_socket)
                .p2p()
                .build(),
        );
        let (server, client) = (server.unwrap(), client.unwrap());
        let config = Config::default();
        let stopped = Arc::new(AtomicBool::new(false));
        let end = Arc::new(RunEnd::default());
        let watch = spawn_bus_watch(
            client,
            StopRequest {
                stopped: Arc::clone(&stopped),
                portal_startup_cancellation: CancellationToken::new(),
                activity_prefs: Arc::new(crate::activity_prefs::ActivityPrefs::new(&config)),
                wake: std::sync::mpsc::channel().0,
            },
            Arc::clone(&end),
        );
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!watch.is_finished(), "the watch fired while the bus was up");
        assert!(!stopped.load(Ordering::Acquire));
        server.close().await.unwrap();
        tokio::time::timeout(Duration::from_secs(5), watch)
            .await
            .expect("the watch did not notice the closed connection")
            .unwrap();
        assert!(stopped.load(Ordering::Acquire));
        assert_eq!(exit_code_after_run(0, &end), 75);
    }

    #[test]
    fn lazy_audio_tracks_not_started_start_failed_and_stop_reset() {
        let probe: SharedMuteProbe = Arc::new(std::sync::Mutex::new(None));
        let mut audio = LazyAudio::new(Arc::clone(&probe));
        assert!(!audio.audio_available());
        assert!(audio.fatal_error().is_none());
        assert!(audio.drain().interleaved().is_empty());

        audio.state = LazyAudioState::StartFailed;
        assert!(!audio.audio_available());
        assert!(audio.fatal_error().is_none());
        assert!(audio.drain().interleaved().is_empty());

        audio.stop();
        assert!(matches!(audio.state, LazyAudioState::NotStarted));
        assert!(!audio.audio_available());
    }

    #[test]
    fn observer_runtime_clamps_workers_between_two_and_four() {
        for (parallelism, expected) in [
            (None, 2),
            (Some(1), 2),
            (Some(2), 2),
            (Some(4), 4),
            (Some(8), 4),
            (Some(32), 4),
        ] {
            let runtime = build_observer_runtime_with(parallelism).unwrap();
            assert_eq!(
                runtime.metrics().num_workers(),
                expected,
                "parallelism={parallelism:?}"
            );
        }
    }

    #[test]
    fn trigger_open_journal_captures_runtime_across_worker_thread_and_bounds_fallback() {
        let runtime = build_observer_runtime_with(Some(2)).unwrap();
        let access = crate::private_link::OpenJournalAccess::default();
        // A closed capability passes open_from_tray's snapshot check, spawns the real
        // "journal-open" OS thread, fails capability.open() without launching a browser,
        // and runs the failure callback on that non-Tokio worker thread.
        access.install(crate::private_link::OpenJournalCapability::closed_for_test());

        let (tx, rx) = std::sync::mpsc::channel();
        trigger_open_journal_with(&access, Some(runtime.handle()), move |captured_rt| {
            let worker_name = std::thread::current().name().map(str::to_owned);
            let worker_tid = std::thread::current().id();
            assert_eq!(worker_name.as_deref(), Some("journal-open"));
            assert!(
                tokio::runtime::Handle::try_current().is_err(),
                "journal-open worker thread must not already be inside a Tokio context"
            );
            assert!(
                captured_rt.is_some(),
                "trigger_open_journal must retain the captured daemon Handle across open_from_tray"
            );
            let tx = tx.clone();
            dispatch_bounded(
                captured_rt,
                NOTIFICATION_TIMEOUT,
                async move {
                    let on_runtime_tid = std::thread::current().id();
                    assert_ne!(on_runtime_tid, worker_tid);
                    assert!(tokio::runtime::Handle::try_current().is_ok());
                    let _ = tx.send(true);
                },
                || {},
            );
        });
        assert!(rx.recv_timeout(Duration::from_secs(2)).unwrap());

        // No-runtime fallback must enforce the timeout inside dispatch_bounded itself
        // when handed an unwrapped std::future::pending().
        let timed_out = Arc::new(AtomicBool::new(false));
        let timed_out_flag = Arc::clone(&timed_out);
        let started = Instant::now();
        dispatch_bounded(
            None,
            Duration::from_millis(50),
            std::future::pending::<()>(),
            move || {
                timed_out_flag.store(true, Ordering::Release);
            },
        );
        assert!(timed_out.load(Ordering::Acquire));
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
