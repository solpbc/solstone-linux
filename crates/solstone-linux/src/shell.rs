// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use solstone_i18n::text;
use std::{
    future::Future,
    sync::{Arc, Mutex, mpsc::Sender},
    time::Duration,
};

use ksni::TrayMethods;
use tokio::{sync::watch, task::JoinHandle};
use zbus::{Connection, fdo};

use crate::{
    config::Config,
    dbus_service::{Observer1, ObserverCommands},
    desktop_component::{BusNameRequester, ComponentSignal, DesktopComponent, SignalState},
    observer::{Clock, StateSnapshot},
    run::SystemClock,
    shell_model::TileId,
    sync::SyncSampler,
    sync_health::SyncHealth,
    tray::{KsniTray, TrayCommand},
    tray_model::{self, TrayModel},
};

pub(crate) const OBSERVER_PATH: &str = "/org/solpbc/solstone/Observer1";

pub(crate) struct ConnectionRequester<'a> {
    pub runtime: &'a tokio::runtime::Runtime,
    pub connection: Arc<Mutex<Option<Connection>>>,
}

impl BusNameRequester for ConnectionRequester<'_> {
    fn request_name(
        &self,
        name: &str,
        flag: fdo::RequestNameFlags,
    ) -> Result<fdo::RequestNameReply, String> {
        let connection = self
            .runtime
            .block_on(Connection::session())
            .map_err(|e| e.to_string())?;
        // Start zbus's object-server dispatch task before claiming the name (still
        // strictly before serve_at, capture, or any other side effect -- the
        // singleton-gate ordering `acquire_singleton` documents is unchanged). This
        // closes the race zbus warns about: a method call arriving in that window now
        // gets a proper "unknown interface" reply instead of going unanswered.
        let _ = connection.object_server();
        let reply = self
            .runtime
            .block_on(connection.request_name_with_flags(name, flag.into()))
            .map_err(|e| e.to_string())?;
        stash_owned(&self.connection, connection, &reply)?;
        Ok(reply)
    }
}

fn stash_owned<T>(
    cell: &Arc<Mutex<Option<T>>>,
    value: T,
    reply: &fdo::RequestNameReply,
) -> Result<(), String> {
    if matches!(
        reply,
        fdo::RequestNameReply::PrimaryOwner | fdo::RequestNameReply::AlreadyOwner
    ) {
        match cell.lock() {
            Ok(mut slot) => *slot = Some(value),
            Err(_) => return Err("singleton connection lock poisoned".into()),
        }
    }
    Ok(())
}

pub(crate) fn stashed<T: Clone>(cell: &Arc<Mutex<Option<T>>>) -> Option<T> {
    cell.lock()
        .map(|slot| slot.clone())
        .unwrap_or_else(|error| error.into_inner().clone())
}

fn with_connection<T, R>(connection: Option<&T>, serve: impl FnOnce(&T) -> R) -> Option<R> {
    connection.map(serve)
}

#[derive(Clone)]
pub(crate) struct CommandSender {
    sender: Sender<TrayCommand>,
}

impl CommandSender {
    pub fn new(sender: Sender<TrayCommand>) -> Self {
        Self { sender }
    }

    pub fn tray_sender(&self) -> Sender<TrayCommand> {
        self.sender.clone()
    }
}

impl ObserverCommands for CommandSender {
    fn pause(&self, duration: Option<u64>) -> bool {
        crate::tray::Control::request(&self.sender, Some(duration.unwrap_or(0)))
    }

    fn resume(&self) -> bool {
        crate::tray::Control::request(&self.sender, None)
    }

    fn retry_screen(&self) {
        let _ = self.sender.send(TrayCommand::RetryScreen);
    }
}

trait ComponentSignalSink: Send + Sync + 'static {
    fn emit(&self, signal: ComponentSignal) -> impl Future<Output = zbus::Result<()>> + Send;
}

struct BusSignalSink {
    emitter: zbus::object_server::SignalEmitter<'static>,
}

impl ComponentSignalSink for BusSignalSink {
    async fn emit(&self, signal: ComponentSignal) -> zbus::Result<()> {
        match signal {
            ComponentSignal::StatusChanged(value) => {
                Observer1::<SystemClock, CommandSender>::status_changed(&self.emitter, &value).await
            }
            ComponentSignal::SyncProgressChanged(value) => {
                Observer1::<SystemClock, CommandSender>::sync_progress_changed(
                    &self.emitter,
                    &value,
                )
                .await
            }
        }
    }
}

pub(crate) struct ShellInputs {
    pub config: Config,
    pub clock: SystemClock,
    pub connection: Option<Connection>,
    pub snapshot: Arc<Mutex<StateSnapshot>>,
    pub health: Arc<Mutex<SyncHealth>>,
    pub progress: Arc<Mutex<String>>,
    pub tray_receiver: watch::Receiver<StateSnapshot>,
    pub signal_receiver: watch::Receiver<StateSnapshot>,
    pub sampler: SyncSampler,
    pub commands: CommandSender,
    pub open_journal: crate::private_link::OpenJournalAccess,
    pub window_control: crate::window_control::WindowControlHandler,
    pub shared: crate::shared_sources::Refresh,
    pub obsidian: crate::obsidian::ObsidianHandle,
    pub screenshots: crate::screenshots::ScreenshotsHandle,
    pub folders: crate::folders::FoldersHandle,
    pub imports: crate::import::ImportHandle,
    pub exports: crate::export_transfer::ExportTransferHandle,
    pub catalog: crate::sources_catalog::CatalogHandle,
    pub tiles: crate::tiles::TilesHandle,
    pub tile_view: crate::tile_view::TileViewHandle,
    pub notices: crate::notices::NoticesHandle,
    pub held_segments: crate::sync::HeldSegmentRemover,
    pub agent_sessions_wake: crate::agent_sessions::WakeSignal,
}

pub(crate) struct DesktopShell {
    render_task: Option<JoinHandle<()>>,
    apply_task: Option<JoinHandle<()>>,
    panel_icon_task: Option<JoinHandle<()>>,
    signal_task: JoinHandle<()>,
    shutdown: watch::Sender<bool>,
    connection: Option<Connection>,
    interface_served: bool,
}

#[derive(Clone)]
struct ShellCells {
    snapshot: Arc<Mutex<StateSnapshot>>,
    health: Arc<Mutex<SyncHealth>>,
    progress: Arc<Mutex<String>>,
}

#[derive(Clone)]
struct TraySources {
    config: Config,
    window_control: crate::window_control::WindowControlHandler,
    obsidian: crate::obsidian::ObsidianHandle,
    screenshots: crate::screenshots::ScreenshotsHandle,
    folders: crate::folders::FoldersHandle,
    imports: crate::import::ImportHandle,
    catalog: crate::sources_catalog::CatalogHandle,
}

#[derive(Default)]
struct TrayBrowserTracker {
    seen_report: bool,
    ever_active: bool,
    stale_grace: crate::shell_model::BrowserStaleGrace,
}

fn collect_tray_attention_sources(
    snapshot: &StateSnapshot,
    sources: &TraySources,
    browser_tracker: &mut TrayBrowserTracker,
    now_ms: i64,
    mono_now: std::time::Instant,
) -> Vec<crate::shell_model::TileId> {
    let screen_flags = sources.window_control.screen_runtime_flags(snapshot.paused);
    let takeout_json = sources
        .catalog
        .discovery
        .as_ref()
        .map(|discovery| discovery.photos_state());
    collect_tray_attention_from_inputs(
        snapshot,
        &sources.config,
        screen_flags,
        browser_tracker,
        now_ms,
        mono_now,
        &sources.obsidian.state_json(),
        &sources.screenshots.state_json(),
        &sources.folders.state_json(),
        &sources.imports.state_json(),
        takeout_json,
    )
}

#[allow(clippy::too_many_arguments)]
fn collect_tray_attention_from_inputs(
    snapshot: &StateSnapshot,
    config: &Config,
    screen_flags: (bool, bool, bool, bool),
    browser_tracker: &mut TrayBrowserTracker,
    now_ms: i64,
    mono_now: std::time::Instant,
    obsidian_json: &str,
    screenshots_json: &str,
    folders_json: &str,
    imports_json: &str,
    takeout_json: Option<String>,
) -> Vec<crate::shell_model::TileId> {
    use crate::shell_model::{self, BrowserHost, StateWord};

    let mut out = Vec::new();
    let tray_status = tray_model::status(snapshot);
    let (desktop_capture, activity_only, activity_running, activity_fault) = screen_flags;
    let screen = shell_model::screen_tile(
        desktop_capture,
        activity_only,
        activity_running,
        snapshot.audio_available,
        activity_fault,
        tray_status,
    );
    if screen.word == StateWord::NeedsAttention {
        out.push(TileId::Screen);
    }

    if let Some(saved) = crate::terminal::state::TerminalState::read(&config.state_dir())
        && saved.terminal
        && shell_model::terminal_tile(
            true,
            true,
            saved.state,
            saved.escalated_restart(),
            snapshot.paused,
        ) == StateWord::NeedsAttention
    {
        out.push(TileId::Terminal);
    }

    #[cfg(feature = "browser")]
    {
        let running_path =
            crate::browser::status::running_path(&crate::browser::custody_root(&config.base_dir));
        let running = crate::browser::status::load_running(&running_path);
        if running.is_some() {
            browser_tracker.seen_report = true;
        }
        if running
            .as_ref()
            .is_some_and(|s| !s.browsers.is_empty() || s.held_bytes > 0)
        {
            browser_tracker.ever_active = true;
        }
        let configured = browser_tracker.ever_active
            || match crate::source_intake::read_rows(
                &config.state_dir().join(crate::source_intake::FILENAME),
            ) {
                crate::source_intake::IntakeFile::Rows(rows) => rows.browsers.total > 0,
                _ => false,
            };
        let updated_at_ms = running.as_ref().map(|s| s.updated_at_ms);
        let room_full = running.as_ref().is_some_and(|s| s.full);
        let capture_paused = running.as_ref().is_some_and(|s| s.capture == "paused");
        let stale_grace_elapsed = browser_tracker.stale_grace.evaluate(
            configured,
            true,
            updated_at_ms,
            now_ms,
            browser_tracker.seen_report,
            mono_now,
        );
        let host = BrowserHost {
            updated_at_ms,
            now_ms,
            seen_report: browser_tracker.seen_report,
            room_full,
            capture_paused,
            configured,
            daemon_answering: true,
            stale_grace_elapsed,
        };
        if shell_model::browsers_tile(host) == StateWord::NeedsAttention {
            out.push(TileId::Browsers);
        }
    }

    out.extend(tray_document_attention(
        obsidian_json,
        screenshots_json,
        folders_json,
        imports_json,
        takeout_json,
    ));

    out
}

fn tray_document_attention(
    obsidian_json: &str,
    screenshots_json: &str,
    folders_json: &str,
    imports_json: &str,
    takeout_json: Option<String>,
) -> Vec<TileId> {
    let mut out = Vec::new();

    if crate::obsidian::decode_document(obsidian_json)
        .is_some_and(|doc| doc.status.state == crate::obsidian::State::NeedsAttention)
    {
        out.push(TileId::Obsidian);
    }

    if crate::screenshots::decode_document(screenshots_json).is_some_and(|doc| {
        doc.mode == crate::screenshots::Mode::On && (doc.folder_gone || doc.folder_unreadable)
    }) {
        out.push(TileId::Screenshots);
    }

    if crate::folders::decode_document(folders_json)
        .is_some_and(|doc| doc.folders.iter().any(|folder| folder.attention.is_some()))
    {
        out.push(TileId::Folders);
    }

    let import_attention = serde_json::from_str::<crate::import::ImportDocument>(imports_json)
        .is_ok_and(|doc| {
            doc.store_error
                || doc.needs_attention > 0
                || doc.rows.iter().any(|r| r.state == "needs attention")
        });
    let takeout_attention = takeout_json.is_some_and(|raw| {
        let doc = crate::takeout_photos_model::parse_state(&raw);
        crate::takeout_photos_model::tile_signal(&doc).is_some_and(|sig| {
            sig.priority == crate::takeout_photos_model::TakeoutTilePriority::NeedsAttention
        })
    });
    if import_attention || takeout_attention {
        out.push(TileId::Import);
    }

    out
}

fn unix_ms_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone)]
struct TrayHealth {
    cell: Arc<Mutex<SyncHealth>>,
}

#[allow(clippy::too_many_arguments)]
fn bind_consumers<C: Clock, O: ObserverCommands>(
    snapshot: Arc<Mutex<StateSnapshot>>,
    health: Arc<Mutex<SyncHealth>>,
    progress: Arc<Mutex<String>>,
    config: Config,
    clock: C,
    commands: O,
    window_control: crate::window_control::WindowControlHandler,
    shared: crate::shared_sources::Refresh,
    obsidian: crate::obsidian::ObsidianHandle,
    screenshots: crate::screenshots::ScreenshotsHandle,
    folders: crate::folders::FoldersHandle,
    imports: crate::import::ImportHandle,
    exports: crate::export_transfer::ExportTransferHandle,
    catalog: crate::sources_catalog::CatalogHandle,
    tiles: crate::tiles::TilesHandle,
    tile_view: crate::tile_view::TileViewHandle,
    notices: crate::notices::NoticesHandle,
    held_segments: crate::sync::HeldSegmentRemover,
    agent_sessions_wake: crate::agent_sessions::WakeSignal,
) -> (Observer1<C, O>, TrayHealth) {
    let tray_health = TrayHealth {
        cell: Arc::clone(&health),
    };
    (
        Observer1 {
            snapshot,
            health,
            progress,
            config,
            clock,
            commands,
            window_control,
            shared,
            obsidian,
            screenshots,
            folders,
            imports,
            exports,
            auth: crate::auth_broker::AuthHandle::default(),
            catalog,
            tiles,
            tile_view,
            notices,
            held_segments,
            agent_sessions_wake,
        },
        tray_health,
    )
}

pub(crate) fn start(runtime: &tokio::runtime::Runtime, inputs: ShellInputs) -> DesktopShell {
    let component =
        DesktopComponent::with_open_journal(inputs.config.clone(), inputs.open_journal.clone());
    let initial_snapshot = inputs
        .snapshot
        .lock()
        .map(|value| value.clone())
        .unwrap_or_else(|error| error.into_inner().clone());
    let initial_health = inputs
        .health
        .lock()
        .map(|value| value.clone())
        .unwrap_or_else(|error| error.into_inner().clone());
    let initial_progress = inputs
        .progress
        .lock()
        .map(|value| value.clone())
        .unwrap_or_else(|error| error.into_inner().clone());

    let tray_sources = TraySources {
        config: inputs.config.clone(),
        window_control: inputs.window_control.clone(),
        obsidian: inputs.obsidian.clone(),
        screenshots: inputs.screenshots.clone(),
        folders: inputs.folders.clone(),
        imports: inputs.imports.clone(),
        catalog: inputs.catalog.clone(),
    };
    let mut interface_served = false;
    let (interface, tray_health) = bind_consumers(
        Arc::clone(&inputs.snapshot),
        Arc::clone(&inputs.health),
        Arc::clone(&inputs.progress),
        inputs.config.clone(),
        inputs.clock.clone(),
        inputs.commands.clone(),
        inputs.window_control,
        inputs.shared,
        inputs.obsidian,
        inputs.screenshots,
        inputs.folders,
        inputs.imports,
        inputs.exports,
        inputs.catalog,
        inputs.tiles,
        inputs.tile_view,
        inputs.notices,
        inputs.held_segments,
        inputs.agent_sessions_wake,
    );
    let signal_sink = with_connection(inputs.connection.as_ref(), |connection| {
        // Setup owns the bus name before recovery. Observer1 is mounted before observer
        // initialization, so the panel icon and control state answer immediately even while
        // initial Wayland portal consent waits on the owner.
        #[cfg(feature = "spl2")]
        let pairing = crate::dbus_service::Pairing(interface.window_control.clone());
        match runtime.block_on(connection.object_server().at(OBSERVER_PATH, interface)) {
            Ok(_) => {
                interface_served = true;
                #[cfg(feature = "spl2")]
                if runtime
                    .block_on(connection.object_server().at(OBSERVER_PATH, pairing))
                    .is_err()
                {
                    tracing::warn!("Pairing control unavailable");
                }
                #[cfg(feature = "glow")]
                if runtime
                    .block_on(
                        connection
                            .object_server()
                            .at(OBSERVER_PATH, crate::dbus_service::Glow),
                    )
                    .is_err()
                {
                    tracing::warn!("Private input control unavailable");
                }
                match runtime.block_on(
                    connection
                        .object_server()
                        .interface::<_, Observer1<SystemClock, CommandSender>>(OBSERVER_PATH),
                ) {
                    Ok(reference) => Some(BusSignalSink {
                        emitter: reference.signal_emitter().clone(),
                    }),
                    Err(error) => {
                        tracing::warn!(%error, "Failed to obtain Observer1 signal emitter");
                        None
                    }
                }
            }
            Err(error) => {
                tracing::warn!(%error, "Failed to serve Observer1 interface");
                None
            }
        }
    })
    .flatten();
    let signal_sink = if inputs.connection.is_some() {
        signal_sink
    } else {
        tracing::error!("Singleton connection absent; desktop D-Bus interface disabled");
        None
    };

    let (shutdown, shutdown_rx) = watch::channel(false);
    let signal_task = tokio::spawn(run_shell_state(
        inputs.signal_receiver,
        ShellCells {
            snapshot: Arc::clone(&inputs.snapshot),
            health: Arc::clone(&inputs.health),
            progress: Arc::clone(&inputs.progress),
        },
        inputs.sampler,
        SignalState::new(&initial_snapshot, &initial_health, &initial_progress),
        signal_sink,
        shutdown_rx.clone(),
    ));

    let mut initial_browser_tracker = TrayBrowserTracker::default();
    let mut initial_model = tray_model::build_with_open_journal(
        &initial_snapshot,
        inputs.clock.monotonic_seconds(),
        &initial_health,
        inputs.open_journal.available(),
    );
    let initial_attention = collect_tray_attention_sources(
        &initial_snapshot,
        &tray_sources,
        &mut initial_browser_tracker,
        unix_ms_now(),
        std::time::Instant::now(),
    );
    initial_model.set_attention_sources(initial_attention, &initial_health);
    #[cfg(feature = "glow")]
    {
        initial_model.glow_available = crate::glow::available();
    }
    let (watcher_tx, watcher_rx) = watch::channel(true);
    let tray = KsniTray {
        model: initial_model.clone(),
        commands: inputs.commands.tray_sender(),
        watcher: Some(watcher_tx),
    };
    let (render_task, apply_task) = match on_tray_thread(tray.assume_sni_available(true).spawn())
        .unwrap_or_else(|error| Err(ksni::Error::Dbus(zbus::Error::InputOutput(error.into()))))
    {
        Ok(handle) => {
            let (models, model_receiver) = watch::channel(initial_model);
            let render_task = tokio::spawn(run_tray_renderer(
                component,
                inputs.tray_receiver,
                watcher_rx,
                shutdown_rx.clone(),
                models,
                inputs.clock,
                tray_health,
                inputs.open_journal,
                tray_sources,
                initial_browser_tracker,
            ));
            let apply_task = tokio::spawn(run_tray_applier(
                handle,
                model_receiver,
                shutdown_rx.clone(),
            ));
            (Some(render_task), Some(apply_task))
        }
        Err(error) => {
            tracing::debug!(%error, "Failed to register status notifier item");
            (None, None)
        }
    };

    // The tray spawns with `assume_sni_available(true)` above, which is the right
    // resilient behaviour and needs no probe to decide. What the probe decides is whether
    // the owner is told anything, and that is a live question for the whole run rather
    // than a startup one — an owner who turns the extension on mid-session gets the panel
    // icon back without restarting the app, and must not then be offered a fix for it.
    let panel_icon_task = inputs.connection.as_ref().map(|connection| {
        tokio::spawn(run_panel_icon_offer(
            connection.clone(),
            inputs.config.clone(),
            shutdown_rx.clone(),
        ))
    });

    DesktopShell {
        render_task,
        apply_task,
        panel_icon_task,
        signal_task,
        shutdown,
        connection: inputs.connection,
        interface_served,
    }
}

fn publish_tray_model(models: &watch::Sender<TrayModel>, model: TrayModel) -> bool {
    models.send_if_modified(|current| {
        let changed =
            crate::tray::rendered_projection(current) != crate::tray::rendered_projection(&model);
        if changed {
            *current = model;
        }
        changed
    })
}

#[allow(clippy::too_many_arguments)]
async fn run_tray_renderer(
    component: DesktopComponent,
    receiver: watch::Receiver<StateSnapshot>,
    watcher_online: watch::Receiver<bool>,
    shutdown: watch::Receiver<bool>,
    models: watch::Sender<TrayModel>,
    clock: SystemClock,
    health: TrayHealth,
    open_journal: crate::private_link::OpenJournalAccess,
    sources: TraySources,
    mut browser_tracker: TrayBrowserTracker,
) {
    component
        .watch_until_lost_while_online(receiver, watcher_online, shutdown, move |snapshot| {
            let health = health
                .cell
                .lock()
                .map(|value| value.clone())
                .unwrap_or_else(|error| error.into_inner().clone());
            let mut model = tray_model::build_with_open_journal(
                snapshot,
                clock.monotonic_seconds(),
                &health,
                open_journal.available(),
            );
            let now_mono = std::time::Instant::now();
            let attention = collect_tray_attention_sources(
                snapshot,
                &sources,
                &mut browser_tracker,
                unix_ms_now(),
                now_mono,
            );
            model.set_attention_sources(attention, &health);
            #[cfg(feature = "glow")]
            {
                model.glow_available = crate::glow::available();
            }
            // The tray redraws on each send, so an unchanged rendered projection isn't sent.
            publish_tray_model(&models, model);
            Ok(())
        })
        .await;
}

/// Run `start` and every task it leaves behind on one thread, for the life of the
/// app. The menu library answers each request in a task of its own. A panel built on
/// libdbusmenu asks for a menu's rows, then for the rows inside them, and shows an
/// empty submenu if the second answer comes first. One thread runs tasks in the
/// order they arrive. The app's shared worker threads run the newest first.
fn on_tray_thread<T: Send + 'static>(
    start: impl Future<Output = T> + Send + 'static,
) -> std::io::Result<T> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let (started, result) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("tray".into())
        .spawn(move || {
            runtime.block_on(async move {
                let _ = started.send(start.await);
                std::future::pending::<()>().await;
            });
        })?;
    result
        .recv()
        .map_err(|_| std::io::Error::other("the tray thread stopped"))
}

async fn run_tray_applier(
    handle: ksni::Handle<KsniTray>,
    mut models: watch::Receiver<TrayModel>,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            changed = models.changed() => {
                if changed.is_err() {
                    break;
                }
                let model = models.borrow_and_update().clone();
                if handle.update(move |tray| tray.model = model).await.is_none() {
                    tracing::warn!("Status notifier item closed while applying a tray model");
                    return;
                }
            }
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
        }
    }
    handle.shutdown().await;
}

fn observe_panel_icon_readiness(
    gate: &mut crate::panel_icon::OfferGate,
    readiness: crate::panel_icon::PanelIconReadiness,
    now: f64,
    read_offer_enabled: impl FnOnce() -> bool,
) -> bool {
    let offer_enabled = if readiness.is_fixable() {
        read_offer_enabled()
    } else {
        false
    };
    gate.observe(readiness, offer_enabled, now)
}

async fn run_panel_icon_offer(
    connection: Connection,
    config: Config,
    mut shutdown: watch::Receiver<bool>,
) {
    use crate::panel_icon::{OfferGate, PROBE_INTERVAL};

    let mut gate = OfferGate::default();
    let started = std::time::Instant::now();
    let mut cadence = tokio::time::interval(PROBE_INTERVAL);
    cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = cadence.tick() => {
                let readiness = crate::panel_icon::probe(&connection).await;
                let now = started.elapsed().as_secs_f64();
                // Re-read the dismissal from disk only when the state is fixable, so an
                // owner who edits config.json by hand is obeyed without a restart while
                // non-fixable hosts avoid 20 s config reads. Always feed OfferGate so
                // transient recovery still resets its 90 s settle clock.
                if observe_panel_icon_readiness(&mut gate, readiness, now, || {
                    crate::config::panel_icon_offer_enabled(&config_paths(&config))
                }) {
                    present_panel_icon_offer(&connection, &config).await;
                }
                // One offer per run: once it is shown there is nothing left to probe for.
                if gate.offered() {
                    break;
                }
            }
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
        }
    }
}

fn config_paths(config: &Config) -> crate::config::ConfigPaths {
    crate::config::ConfigPaths {
        base_dir: Some(config.base_dir.clone()),
        config_dir: Some(config.config_dir.clone()),
    }
}

async fn present_panel_icon_offer(connection: &Connection, config: &Config) {
    use crate::panel_icon::{OFFER_ACTION_DISMISS, OFFER_ACTION_LATER, OFFER_ACTION_SET_UP};

    let handle = match notify_rust::Notification::new()
        .appname(text!("linux.metadata.name"))
        .summary(crate::panel_icon::offer_summary())
        .body(crate::panel_icon::offer_body())
        .action(OFFER_ACTION_SET_UP, crate::panel_icon::offer_label_set_up())
        .action(OFFER_ACTION_LATER, crate::panel_icon::offer_label_later())
        .action(
            OFFER_ACTION_DISMISS,
            crate::panel_icon::offer_label_dismiss(),
        )
        .timeout(notify_rust::Timeout::Never)
        .show_async()
        .await
    {
        Ok(handle) => handle,
        Err(error) => {
            tracing::debug!(%error, "Could not show the panel icon offer");
            return;
        }
    };
    let chosen: Mutex<Option<String>> = Mutex::new(None);
    handle
        .wait_for_action_async(|response| {
            if let notify_rust::NotificationResponse::Action(action) = response
                && let Ok(mut slot) = chosen.lock()
            {
                *slot = Some(action.clone());
            }
        })
        .await;
    let chosen = chosen
        .into_inner()
        .unwrap_or_else(|error| error.into_inner());
    match chosen.as_deref() {
        Some(OFFER_ACTION_SET_UP) => {
            // ⛔ Not the readiness the offer was raised with. The notification can sit
            // unanswered for hours, and an owner who turned the extension on by hand in
            // the meantime must not be handed GNOME's install dialog for it.
            let readiness = crate::panel_icon::probe(connection).await;
            let outcome = crate::panel_icon::set_up(connection, readiness).await;
            if let Some(body) = crate::panel_icon::offer_result_body(&outcome)
                && let Err(error) = notify_rust::Notification::new()
                    .appname(text!("linux.metadata.name"))
                    .summary(crate::panel_icon::offer_summary())
                    .body(&body)
                    .show_async()
                    .await
            {
                tracing::debug!(%error, "Could not show the panel icon result");
            }
        }
        Some(OFFER_ACTION_DISMISS) => {
            let paths = config_paths(config);
            let written = tokio::task::spawn_blocking(move || {
                crate::config::set_panel_icon_offer(&paths, false)
            })
            .await;
            match written {
                Ok(Ok(_)) => tracing::info!("Panel icon offer dismissed for good"),
                Ok(Err(error)) => tracing::warn!(%error, "Could not record the dismissal"),
                Err(error) => tracing::warn!(%error, "Dismissal writer did not run"),
            }
        }
        // "not now" and a plain close are the same thing: nothing is written, and the
        // gate has already spent this run's single offer.
        _ => {}
    }
}

const ACTIVE_SHELL_STATE_INTERVAL: Duration = Duration::from_secs(1);
const HEADLESS_SHELL_STATE_INTERVAL: Duration = Duration::from_secs(30);

async fn run_shell_state<S: ComponentSignalSink>(
    mut receiver: watch::Receiver<StateSnapshot>,
    cells: ShellCells,
    sampler: SyncSampler,
    mut signals: SignalState,
    sink: Option<S>,
    mut shutdown: watch::Receiver<bool>,
) {
    let poll_interval = if sink.is_some() {
        ACTIVE_SHELL_STATE_INTERVAL
    } else {
        HEADLESS_SHELL_STATE_INTERVAL
    };
    let mut cadence = tokio::time::interval(poll_interval);
    cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut snapshots_open = true;
    if *shutdown.borrow() {
        return;
    }
    loop {
        tokio::select! {
            changed = receiver.changed(), if snapshots_open => match changed {
                Ok(()) => {
                    let value = receiver.borrow_and_update().clone();
                    match cells.snapshot.lock() {
                        Ok(mut current) => *current = value.clone(),
                        Err(error) => *error.into_inner() = value.clone(),
                    }
                    if let Some(signal) = signals.snapshot_changed(&value) {
                        emit(&sink, signal).await;
                    }
                }
                Err(_) => {
                    tracing::warn!("observer snapshot subscription lost; retaining last D-Bus snapshot");
                    snapshots_open = false;
                }
            },
            _ = cadence.tick() => {
                let (next_health, next_progress) = sampler.sample();
                match cells.health.lock() {
                    Ok(mut current) => *current = next_health.clone(),
                    Err(error) => *error.into_inner() = next_health.clone(),
                }
                match cells.progress.lock() {
                    Ok(mut current) => *current = next_progress.clone(),
                    Err(error) => *error.into_inner() = next_progress.clone(),
                }
                if let Some(signal) = signals.sync_changed(&next_health, &next_progress) {
                    emit(&sink, signal).await;
                }
            },
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
        }
    }
}

async fn emit<S: ComponentSignalSink>(sink: &Option<S>, signal: ComponentSignal) {
    if let Some(sink) = sink
        && let Err(error) = sink.emit(signal).await
    {
        tracing::warn!(%error, "Failed to emit Observer1 signal");
    }
}

impl DesktopShell {
    pub(crate) async fn shutdown(mut self, timeout: Duration) {
        let _ = self.shutdown.send(true);
        if let Some(task) = &self.render_task {
            task.abort();
        }
        // The offer task can be parked indefinitely inside a notification the owner has
        // not answered, or inside GNOME's own install confirmation. Neither returns to
        // the shutdown select, so it is aborted rather than waited on.
        if let Some(task) = &self.panel_icon_task {
            task.abort();
        }
        let removal = async {
            if self.interface_served
                && let Some(connection) = &self.connection
            {
                #[cfg(feature = "spl2")]
                let _ = connection
                    .object_server()
                    .remove::<crate::dbus_service::Pairing, _>(OBSERVER_PATH)
                    .await;
                #[cfg(feature = "glow")]
                let _ = connection
                    .object_server()
                    .remove::<crate::dbus_service::Glow, _>(OBSERVER_PATH)
                    .await;
                connection
                    .object_server()
                    .remove::<Observer1<SystemClock, CommandSender>, _>(OBSERVER_PATH)
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            } else {
                Ok(())
            }
        };
        // Four tasks can each consume two bounds (join, then post-abort join), and
        // interface removal consumes one: total worst case is nine times `timeout`.
        finish_shutdown(
            self.render_task.take(),
            self.apply_task.take(),
            self.panel_icon_task.take(),
            Some(self.signal_task),
            removal,
            timeout,
        )
        .await;
    }
}

async fn finish_shutdown<F>(
    render_task: Option<JoinHandle<()>>,
    apply_task: Option<JoinHandle<()>>,
    panel_icon_task: Option<JoinHandle<()>>,
    signal_task: Option<JoinHandle<()>>,
    removal: F,
    timeout: Duration,
) where
    F: Future<Output = Result<(), String>>,
{
    stop_task("tray renderer", render_task, timeout).await;
    stop_task("tray applier", apply_task, timeout).await;
    stop_task("panel icon offer", panel_icon_task, timeout).await;
    stop_task("desktop signal", signal_task, timeout).await;
    match tokio::time::timeout(timeout, removal).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, "Failed to remove Observer1 interface"),
        Err(_) => tracing::warn!("Observer1 interface removal timed out"),
    }
}

async fn stop_task(name: &str, task: Option<JoinHandle<()>>, timeout: Duration) {
    let Some(mut task) = task else { return };
    if tokio::time::timeout(timeout, &mut task).await.is_err() {
        tracing::warn!(task = name, "Desktop task shutdown timed out; aborting");
        task.abort();
        if tokio::time::timeout(timeout, task).await.is_err() {
            tracing::warn!(
                task = name,
                "Aborted desktop task did not join before timeout"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        dbus_service::{ObserverCommands, clamp_pause},
        observer::{Mode, StateSink, WatchStateSink},
        sync_health::{SyncFacts, derive_health},
    };
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    #[derive(Clone)]
    struct TestClock(Arc<AtomicU64>);
    impl Clock for TestClock {
        fn wall_seconds(&self) -> f64 {
            self.0.load(Ordering::Acquire) as f64
        }
        fn monotonic_seconds(&self) -> f64 {
            self.wall_seconds()
        }
    }

    fn snapshot() -> StateSnapshot {
        StateSnapshot {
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
        }
    }

    fn sampler(facts: Arc<Mutex<SyncFacts>>) -> SyncSampler {
        let link_facts = crate::private_link::LinkFacts::default();
        let link = facts.lock().unwrap().link.clone().unwrap_or_default();
        if link.carrier_proven {
            link_facts.publish(crate::private_link::LinkFact::CarrierProven);
        }
        if link.observer_registered {
            link_facts.publish(crate::private_link::LinkFact::ObserverRegistered);
        }
        SyncSampler {
            imports: crate::import::ImportHandle::default(),
            facts,
            clock: Arc::new(TestClock(Arc::new(AtomicU64::new(0)))),
            stale_threshold: 600.0,
            poison_reports: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            link_facts,
            presenter: Arc::default(),
            fresh_check: Default::default(),
            state_dir: None,
            transfer_activity: None,
            waiting_sources: Default::default(),
            segment_sources: Arc::new(Mutex::new(Vec::new())),
            legacy_refused: Arc::new(Mutex::new(std::collections::HashSet::new())),
        }
    }

    #[derive(Clone)]
    struct FakeSink(Arc<Mutex<Vec<ComponentSignal>>>);
    impl ComponentSignalSink for FakeSink {
        async fn emit(&self, signal: ComponentSignal) -> zbus::Result<()> {
            self.0.lock().unwrap().push(signal);
            Ok(())
        }
    }

    // 1, 3 — the shell receiver mirrors published observer state before emitting its payload.
    #[tokio::test]
    async fn published_snapshot_is_mirrored_and_emitted() {
        let initial = snapshot();
        let (mut states, receiver) = WatchStateSink::channel(initial.clone());
        let mirror = Arc::new(Mutex::new(initial.clone()));
        let health_value = derive_health(&SyncFacts::default(), 0.0, 600.0);
        let health = Arc::new(Mutex::new(health_value.clone()));
        let progress = Arc::new(Mutex::new(String::new()));
        let facts = Arc::new(Mutex::new(SyncFacts::default()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (shutdown, shutdown_rx) = watch::channel(false);
        let task = tokio::spawn(run_shell_state(
            receiver,
            ShellCells {
                snapshot: Arc::clone(&mirror),
                health,
                progress,
            },
            sampler(facts),
            SignalState::new(&initial, &health_value, ""),
            Some(FakeSink(Arc::clone(&seen))),
            shutdown_rx,
        ));
        let mut next = initial;
        next.mode = Mode::Screencast;
        StateSink::publish(&mut states, next.clone());
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert_eq!(*mirror.lock().unwrap(), next);
        assert_eq!(
            *seen.lock().unwrap(),
            [ComponentSignal::StatusChanged("recording".into())]
        );
        shutdown.send(true).unwrap();
        task.await.unwrap();
    }

    // 2, 3 — one sampler cycle fans the same syncing state into both shared consumers and emits it.
    #[tokio::test(start_paused = true)]
    async fn sync_sample_fans_out_and_emits() {
        let initial = snapshot();
        let (_states, receiver) = WatchStateSink::channel(initial.clone());
        let mirror = Arc::new(Mutex::new(initial.clone()));
        let unknown = derive_health(&SyncFacts::default(), 0.0, 600.0);
        let health = Arc::new(Mutex::new(unknown.clone()));
        let progress = Arc::new(Mutex::new(String::new()));
        let (command_sender, _) = std::sync::mpsc::channel();
        let (interface, tray_health) = bind_consumers(
            Arc::new(Mutex::new(initial.clone())),
            Arc::clone(&health),
            Arc::clone(&progress),
            Config::default(),
            TestClock(Arc::new(AtomicU64::new(0))),
            CommandSender::new(command_sender),
            crate::window_control::WindowControlHandler::default(),
            crate::shared_sources::Refresh::default(),
            crate::obsidian::ObsidianHandle::default(),
            crate::screenshots::ScreenshotsHandle::default(),
            crate::folders::FoldersHandle::default(),
            crate::import::ImportHandle::default(),
            crate::export_transfer::ExportTransferHandle::default(),
            crate::sources_catalog::CatalogHandle::default(),
            crate::tiles::TilesHandle::default(),
            crate::tile_view::TileViewHandle::default(),
            crate::notices::NoticesHandle::default(),
            crate::sync::HeldSegmentRemover::default(),
            Default::default(),
        );
        assert!(Arc::ptr_eq(&interface.health, &tray_health.cell));
        assert!(Arc::ptr_eq(&interface.progress, &progress));
        let facts = Arc::new(Mutex::new(SyncFacts::default()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        facts.lock().unwrap().in_progress = true;
        facts.lock().unwrap().progress = "2/4".into();
        facts.lock().unwrap().last_successful_contact = Some(0.0);
        facts.lock().unwrap().link = Some(crate::private_link::LinkFactState {
            carrier_proven: true,
            observer_registered: true,
            ..Default::default()
        });
        let (shutdown, shutdown_rx) = watch::channel(false);
        let task = tokio::spawn(run_shell_state(
            receiver,
            ShellCells {
                snapshot: mirror,
                health: Arc::clone(&health),
                progress: Arc::clone(&progress),
            },
            sampler(facts),
            SignalState::new(&initial, &unknown, ""),
            Some(FakeSink(Arc::clone(&seen))),
            shutdown_rx,
        ));
        tokio::task::yield_now().await;
        assert_eq!(health.lock().unwrap().dbus, "syncing");
        assert_eq!(&*progress.lock().unwrap(), "2/4");
        assert_eq!(
            *seen.lock().unwrap(),
            [ComponentSignal::SyncProgressChanged("syncing:2/4".into())]
        );
        shutdown.send(true).unwrap();
        task.await.unwrap();
    }

    // tray and D-Bus pause commands share one wake channel and preserve clamp semantics.
    #[test]
    fn command_adapter_preserves_pause_variants() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let commands = CommandSender::new(sender);
        std::thread::scope(|scope| {
            let caller = scope.spawn(|| {
                for seconds in [900, 1800, 3600, 0, -1] {
                    assert!(commands.pause(clamp_pause(seconds)));
                }
                assert!(!commands.resume());
            });
            for expected in [Some(900), Some(1800), Some(3600), Some(0), Some(0), None] {
                let TrayCommand::Control(control) = receiver.recv().unwrap() else {
                    panic!()
                };
                assert_eq!(control.pause, expected);
                control.apply(|pause| pause.is_some());
            }
            caller.join().unwrap();
        });
        drop(receiver);
        assert!(!commands.pause(None));
        assert!(!commands.resume());
    }

    #[test]
    fn tray_tasks_run_in_the_order_they_arrive() {
        let order = on_tray_thread(async {
            let (sender, mut order) = tokio::sync::mpsc::unbounded_channel();
            // From inside a task, as the menu library's requests are: that is where
            // the shared worker threads would run the newest first.
            tokio::spawn(async move {
                for request in 0..8 {
                    let sender = sender.clone();
                    tokio::spawn(async move { sender.send(request).unwrap() });
                }
            });
            let mut seen = Vec::new();
            while let Some(request) = order.recv().await {
                seen.push(request);
            }
            seen
        })
        .unwrap();
        assert_eq!(order, (0..8).collect::<Vec<_>>());
    }

    #[test]
    fn production_start_requests_assume_sni_available_exactly_once() {
        use syn::visit::Visit;

        struct ReturnVisitor {
            has_return: bool,
        }
        impl<'ast> Visit<'ast> for ReturnVisitor {
            fn visit_expr_return(&mut self, _node: &'ast syn::ExprReturn) {
                self.has_return = true;
            }
        }

        struct StartInspector {
            in_start: bool,
            start_assume_sni_count: usize,
            total_assume_sni_count: usize,
            spawn_method_calls_in_start: Vec<syn::ExprMethodCall>,
            signal_task_seen_before_tray_match: bool,
            tray_match_seen: bool,
            err_arm_assigns_none_tuple_without_return: bool,
        }

        impl<'ast> Visit<'ast> for StartInspector {
            fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
                let was_in_start = self.in_start;
                if node.sig.ident == "start" {
                    self.in_start = true;
                    let mut saw_signal = false;
                    for stmt in &node.block.stmts {
                        if let syn::Stmt::Local(local) = stmt {
                            let pat_is_signal = match &local.pat {
                                syn::Pat::Ident(id) => id.ident == "signal_task",
                                _ => false,
                            };
                            if pat_is_signal {
                                saw_signal = true;
                            }
                            if let Some(syn::Expr::Match(expr_match)) =
                                local.init.as_ref().map(|init| init.expr.as_ref())
                            {
                                self.tray_match_seen = true;
                                if saw_signal {
                                    self.signal_task_seen_before_tray_match = true;
                                }
                                for arm in &expr_match.arms {
                                    let is_err = match &arm.pat {
                                        syn::Pat::TupleStruct(pts) => pts
                                            .path
                                            .segments
                                            .last()
                                            .is_some_and(|seg| seg.ident == "Err"),
                                        _ => false,
                                    };
                                    if is_err {
                                        let mut ret_vis = ReturnVisitor { has_return: false };
                                        ret_vis.visit_expr(&arm.body);
                                        let assigns_none_tuple = match arm.body.as_ref() {
                                            syn::Expr::Block(block) => {
                                                match block.block.stmts.last() {
                                                    Some(syn::Stmt::Expr(
                                                        syn::Expr::Tuple(tup),
                                                        None,
                                                    )) => {
                                                        tup.elems.len() == 2
                                                            && tup.elems.iter().all(|elem| {
                                                                match elem {
                                                                    syn::Expr::Path(p) => {
                                                                        p.path.is_ident("None")
                                                                    }
                                                                    _ => false,
                                                                }
                                                            })
                                                    }
                                                    _ => false,
                                                }
                                            }
                                            syn::Expr::Tuple(tup) => {
                                                tup.elems.len() == 2
                                                    && tup.elems.iter().all(|elem| match elem {
                                                        syn::Expr::Path(p) => {
                                                            p.path.is_ident("None")
                                                        }
                                                        _ => false,
                                                    })
                                            }
                                            _ => false,
                                        };
                                        if assigns_none_tuple && !ret_vis.has_return {
                                            self.err_arm_assigns_none_tuple_without_return = true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                syn::visit::visit_item_fn(self, node);
                self.in_start = was_in_start;
            }

            fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
                if node.method == "assume_sni_available" {
                    self.total_assume_sni_count += 1;
                    if self.in_start {
                        self.start_assume_sni_count += 1;
                        assert_eq!(node.args.len(), 1, "assume_sni_available must take 1 arg");
                        if let syn::Expr::Lit(syn::ExprLit {
                            lit: syn::Lit::Bool(lit_bool),
                            ..
                        }) = &node.args[0]
                        {
                            assert!(lit_bool.value, "assume_sni_available argument must be true");
                        } else {
                            panic!("expected literal bool true argument");
                        }
                    }
                } else if self.in_start && node.method == "spawn" {
                    self.spawn_method_calls_in_start.push(node.clone());
                }
                syn::visit::visit_expr_method_call(self, node);
            }
        }

        let syntax: syn::File = syn::parse_str(include_str!("shell.rs")).unwrap();
        let mut inspector = StartInspector {
            in_start: false,
            start_assume_sni_count: 0,
            total_assume_sni_count: 0,
            spawn_method_calls_in_start: Vec::new(),
            signal_task_seen_before_tray_match: false,
            tray_match_seen: false,
            err_arm_assigns_none_tuple_without_return: false,
        };
        inspector.visit_file(&syntax);

        assert_eq!(
            inspector.start_assume_sni_count, 1,
            "shell::start must call assume_sni_available(true) exactly once"
        );
        assert_eq!(
            inspector.total_assume_sni_count, 1,
            "assume_sni_available must only be called from production start"
        );
        assert_eq!(
            inspector.spawn_method_calls_in_start.len(),
            1,
            "start must contain exactly 1 method .spawn() call for the tray"
        );
        let spawn_call = &inspector.spawn_method_calls_in_start[0];
        match spawn_call.receiver.as_ref() {
            syn::Expr::MethodCall(recv_call) => {
                assert_eq!(
                    recv_call.method, "assume_sni_available",
                    "tray .spawn() must have receiver assume_sni_available, bare spawn is forbidden"
                );
            }
            _ => panic!("bare .spawn() on tray without assume_sni_available is forbidden"),
        }
        assert!(
            inspector.signal_task_seen_before_tray_match,
            "signal_task must start before the tray spawn match"
        );
        assert!(
            inspector.tray_match_seen,
            "tray registration match must be present"
        );
        assert!(
            inspector.err_arm_assigns_none_tuple_without_return,
            "tray spawn Err arm must assign (None, None) and not return from start"
        );
    }

    // only the exact name-owning value is stashed and handed to the object-server path.
    #[test]
    fn singleton_stash_preserves_owner_identity_for_both_success_replies() {
        for reply in [
            fdo::RequestNameReply::PrimaryOwner,
            fdo::RequestNameReply::AlreadyOwner,
        ] {
            let cell = Arc::new(Mutex::new(None));
            let requested_on = Arc::new(());
            stash_owned(&cell, Arc::clone(&requested_on), &reply).unwrap();
            let handed_to_shell = stashed(&cell).expect("owner connection is handed to shell");
            let served_on = with_connection(Some(&handed_to_shell), Arc::clone).unwrap();
            assert!(Arc::ptr_eq(&requested_on, &served_on));
        }
    }

    // non-owner replies never make a connection available to the object server.
    #[test]
    fn singleton_stash_rejects_both_non_owner_replies() {
        for reply in [
            fdo::RequestNameReply::Exists,
            fdo::RequestNameReply::InQueue,
        ] {
            let cell = Arc::new(Mutex::new(None));
            stash_owned(&cell, Arc::new(()), &reply).unwrap();
            assert!(stashed(&cell).is_none());
        }
    }

    // hung tasks and interface removal are both bounded without a live bus or tray.
    #[tokio::test]
    async fn shutdown_bounds_hung_task_and_removal() {
        let task = tokio::spawn(std::future::pending::<()>());
        let removal_started = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&removal_started);
        let removal = async move {
            seen.store(true, Ordering::Release);
            std::future::pending::<Result<(), String>>().await
        };
        let started = tokio::time::Instant::now();
        finish_shutdown(
            Some(task),
            None,
            None,
            None,
            removal,
            Duration::from_millis(5),
        )
        .await;
        assert!(removal_started.load(Ordering::Acquire));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn tray_document_attention_decodes_obsidian_screenshots_folders_imports_and_takeout() {
        let obsidian_doc = serde_json::to_string(&crate::obsidian::ObsidianDocument {
            v: 1,
            status: crate::obsidian::Status {
                state: crate::obsidian::State::NeedsAttention,
                vault: Some("Notes".into()),
                warning: None,
                last_checked_ms: None,
                waiting: 0,
                sealed_waiting: 0,
                first_sync: None,
                not_on_device: 0,
                too_large: 0,
                aside_count: 0,
                attention: Some(crate::obsidian::Attention::VaultUnreadable),
            },
            refusal: None,
            has_chosen_vault: None,
            choice_unsaved: false,
            save_retrying: false,
        })
        .unwrap();
        let screenshots_doc = serde_json::to_string(&crate::screenshots::ScreenshotsDocument {
            v: 1,
            mode: crate::screenshots::Mode::On,
            folder_unreadable: true,
            ..Default::default()
        })
        .unwrap();
        let folders_doc = crate::folders::FoldersDocument {
            v: 1,
            folders: vec![crate::folders::FolderSummary {
                id: "f1".into(),
                name: "Docs".into(),
                path: "/tmp/docs".into(),
                label: "Docs".into(),
                mode: crate::folders::FolderMode::On,
                returning: false,
                kinds: crate::folders::FolderKinds::default(),
                facet: None,
                overlap: None,
                attention: Some(crate::folders::FolderAttention::Unreadable),
                preview: None,
                progress: None,
                waiting: 0,
                items_taken_in: 0,
                last_taken_in_ms: None,
                last_checked_ms: None,
                cant_read: 0,
                limited_mount: false,
                read_mount_contents: false,
                mount_waiting: 0,
                mount_waiting_bytes: 0,
                mount_hold: None,
                fallback_to_details: 0,
                journal_lists: None,
                paused_by_computer: false,
                photo_path_opted_in: false,
                photo_interpretation: crate::folders::FolderInterpretation::default(),
                keep_originals: false,
                photo_history_opted_in: false,
                has_held_out_photo_history: false,
                older_photo_history_scanned: false,
                photo_status: None,
                include_software_packages: false,
                excluded_packages: Vec::new(),
                software_packages_rechecking: false,
            }],
            ..Default::default()
        }
        .encoded();
        let imports_doc = serde_json::to_string(&crate::import::ImportDocument {
            store_error: true,
            ..Default::default()
        })
        .unwrap();

        let all = tray_document_attention(
            &obsidian_doc,
            &screenshots_doc,
            &folders_doc,
            &imports_doc,
            None,
        );
        assert_eq!(
            all,
            vec![
                TileId::Obsidian,
                TileId::Screenshots,
                TileId::Folders,
                TileId::Import,
            ]
        );

        // Takeout photos fault alone surfaces TileId::Import, while NoPhotos stays calm.
        let takeout_fault = r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"corrupt_archive","can_retry":false}}"#.to_owned();
        assert_eq!(
            tray_document_attention("", "", "", "", Some(takeout_fault)),
            vec![TileId::Import]
        );
        let takeout_calm = r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"no_photos","can_retry":false}}"#.to_owned();
        assert!(tray_document_attention("", "", "", "", Some(takeout_calm)).is_empty());
    }

    #[test]
    fn collect_tray_attention_tracks_live_terminal_screen_toggle_and_browser_grace() {
        use crate::desktop_session::SessionPresence;
        use crate::observer::{Mode, ScreenStartFailure, ScreenStartFailureKind};
        use crate::terminal::state::{EngineState, TerminalState};
        use std::time::{Duration, Instant};

        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        std::fs::create_dir_all(config.state_dir()).unwrap();

        let mut snap = StateSnapshot {
            mode: Mode::Idle,
            session: SessionPresence::Live,
            paused: false,
            segment_open: false,
            captures_today: 0,
            total_size_mb: 0,
            pause_until: None,
            segment_start_mono: None,
            process_start_mono: 0.0,
            activity_through_pause: false,
            away: false,
            screen_starting: false,
            screen_start_failure: Some(ScreenStartFailure {
                kind: ScreenStartFailureKind::PortalDeclined,
                consecutive_failures: 1,
            }),
            screen_retry_seq: 0,
            audio_available: true,
            screen_lock_unseen: None,
        };
        let mut tracker = TrayBrowserTracker::default();
        let mono = Instant::now();
        let now_ms = 1_700_000_000_000i64;

        // 1. desktop_capture = false suppresses stale ScreenAttention; true surfaces it.
        assert!(
            collect_tray_attention_from_inputs(
                &snap,
                &config,
                (false, false, false, false),
                &mut tracker,
                now_ms,
                mono,
                "",
                "",
                "",
                "",
                None,
            )
            .is_empty()
        );
        assert_eq!(
            collect_tray_attention_from_inputs(
                &snap,
                &config,
                (true, false, false, false),
                &mut tracker,
                now_ms,
                mono,
                "",
                "",
                "",
                "",
                None,
            ),
            vec![TileId::Screen]
        );
        snap.screen_start_failure = None;

        // 2. Runtime TerminalState toggle reflects on the next poll without daemon restart.
        TerminalState {
            terminal: true,
            state: EngineState::WaitingForTmuxApp,
            tmux_path: None,
            error: None,
            ignored_settings: Vec::new(),
            failures: 0,
        }
        .write(&config.state_dir());
        assert!(
            collect_tray_attention_from_inputs(
                &snap,
                &config,
                (false, false, false, false),
                &mut tracker,
                now_ms,
                mono,
                "",
                "",
                "",
                "",
                None,
            )
            .is_empty()
        );
        TerminalState {
            terminal: true,
            state: EngineState::TmuxNotFound,
            tmux_path: None,
            error: None,
            ignored_settings: Vec::new(),
            failures: 0,
        }
        .write(&config.state_dir());
        assert_eq!(
            collect_tray_attention_from_inputs(
                &snap,
                &config,
                (false, false, false, false),
                &mut tracker,
                now_ms,
                mono,
                "",
                "",
                "",
                "",
                None,
            ),
            vec![TileId::Terminal]
        );
        TerminalState {
            terminal: false,
            state: EngineState::TmuxNotFound,
            tmux_path: None,
            error: None,
            ignored_settings: Vec::new(),
            failures: 0,
        }
        .write(&config.state_dir());
        assert!(
            collect_tray_attention_from_inputs(
                &snap,
                &config,
                (false, false, false, false),
                &mut tracker,
                now_ms,
                mono,
                "",
                "",
                "",
                "",
                None,
            )
            .is_empty()
        );

        // 3. Stale browser host stays calm during BrowserStaleGrace, then alerts after grace elapses.
        #[cfg(feature = "browser")]
        {
            let custody_root = crate::browser::custody_root(&config.base_dir);
            std::fs::create_dir_all(&custody_root).unwrap();
            let running_path = crate::browser::status::running_path(&custody_root);
            let stale_doc = crate::browser::status::Running {
                updated_at_ms: now_ms - 180_000,
                capture: "permitted".into(),
                delivery: "idle".into(),
                failure: None,
                held_bytes: 0,
                full: false,
                browsers: vec!["chrome".into()],
            };
            std::fs::write(&running_path, serde_json::to_vec(&stale_doc).unwrap()).unwrap();
            assert!(
                collect_tray_attention_from_inputs(
                    &snap,
                    &config,
                    (false, false, false, false),
                    &mut tracker,
                    now_ms,
                    mono,
                    "",
                    "",
                    "",
                    "",
                    None,
                )
                .is_empty()
            );
            assert_eq!(
                collect_tray_attention_from_inputs(
                    &snap,
                    &config,
                    (false, false, false, false),
                    &mut tracker,
                    now_ms,
                    mono + Duration::from_secs(16),
                    "",
                    "",
                    "",
                    "",
                    None,
                ),
                vec![TileId::Browsers]
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn tray_watcher_offline_parks_and_online_renders_once_with_latest_state() {
        use ksni::Tray;
        use std::sync::atomic::AtomicUsize;

        let initial = snapshot();
        let (mut states, receiver) = WatchStateSink::channel(initial.clone());
        let (watcher_tx, watcher_rx) = watch::channel(true);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (cmd_tx, _cmd_rx) = std::sync::mpsc::channel();
        let health = derive_health(&SyncFacts::default(), 0.0, 600.0);
        let tray = KsniTray {
            model: tray_model::build(&initial, 0.0, &health),
            commands: cmd_tx,
            watcher: Some(watcher_tx),
        };

        // Simulates ksni's synchronous watcher_offline callback during spawn().
        assert!(tray.watcher_offline(ksni::OfflineReason::No));
        assert!(!*watcher_rx.borrow());

        let renders = Arc::new(AtomicUsize::new(0));
        let last_seen = Arc::new(Mutex::new(None::<StateSnapshot>));
        let renders_seen = Arc::clone(&renders);
        let last_seen_cell = Arc::clone(&last_seen);
        let component = DesktopComponent::new(Config::default());
        let task = tokio::spawn(async move {
            component
                .watch_until_lost_while_online(receiver, watcher_rx, shutdown_rx, move |snap| {
                    renders_seen.fetch_add(1, Ordering::AcqRel);
                    *last_seen_cell.lock().unwrap() = Some(snap.clone());
                    Ok(())
                })
                .await;
        });

        // While offline, published snapshots and elapsed timer ticks perform zero renders.
        for captures in [1u64, 2, 3] {
            let mut next = initial.clone();
            next.captures_today = captures;
            next.mode = Mode::Screencast;
            StateSink::publish(&mut states, next);
            tokio::time::advance(Duration::from_secs(10)).await;
            tokio::task::yield_now().await;
        }
        assert_eq!(renders.load(Ordering::Acquire), 0);

        // watcher_online wakes and renders exactly once with the latest snapshot (no backlog).
        tray.watcher_online();
        tokio::time::advance(Duration::from_millis(100)).await;
        tokio::task::yield_now().await;
        assert_eq!(renders.load(Ordering::Acquire), 1);
        assert_eq!(
            last_seen.lock().unwrap().as_ref().map(|s| s.captures_today),
            Some(3)
        );

        // Next 1 Hz tick resumes cleanly after a full second.
        tokio::time::advance(Duration::from_secs(1)).await;
        tokio::task::yield_now().await;
        assert_eq!(renders.load(Ordering::Acquire), 2);

        // true -> false -> true re-parks cleanly and wakes once with latest snapshot.
        assert!(tray.watcher_offline(ksni::OfflineReason::No));
        tokio::task::yield_now().await;
        let mut later = initial.clone();
        later.captures_today = 9;
        StateSink::publish(&mut states, later);
        tokio::time::advance(Duration::from_secs(20)).await;
        tokio::task::yield_now().await;
        assert_eq!(renders.load(Ordering::Acquire), 2);

        tray.watcher_online();
        tokio::time::advance(Duration::from_millis(100)).await;
        tokio::task::yield_now().await;
        assert_eq!(renders.load(Ordering::Acquire), 3);
        assert_eq!(
            last_seen.lock().unwrap().as_ref().map(|s| s.captures_today),
            Some(9)
        );

        shutdown_tx.send(true).unwrap();
        task.await.unwrap();

        // Already-true shutdown before parking exits immediately without hanging.
        let (_s2, rx2) = WatchStateSink::channel(initial.clone());
        let (_wtx2, wrx2) = watch::channel(false);
        let (_stx2, srx2) = watch::channel(true);
        let count2 = Arc::new(AtomicUsize::new(0));
        let count2_seen = Arc::clone(&count2);
        DesktopComponent::new(Config::default())
            .watch_until_lost_while_online(rx2, wrx2, srx2, move |_| {
                count2_seen.fetch_add(1, Ordering::AcqRel);
                Ok(())
            })
            .await;
        assert_eq!(count2.load(Ordering::Acquire), 0);

        // Dropping watcher_tx while parked exits promptly without hanging.
        let (_s3, rx3) = WatchStateSink::channel(initial);
        let (wtx3, wrx3) = watch::channel(false);
        let (_stx3, srx3) = watch::channel(false);
        let task3 = tokio::spawn(async move {
            DesktopComponent::new(Config::default())
                .watch_until_lost_while_online(rx3, wrx3, srx3, |_| Ok(()))
                .await;
        });
        tokio::task::yield_now().await;
        drop(wtx3);
        task3.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn run_tray_renderer_publishes_latest_snapshot_and_health_on_watcher_online() {
        use ksni::Tray;

        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let initial = snapshot();
        let (mut states, receiver) = WatchStateSink::channel(initial.clone());
        let initial_health = derive_health(&SyncFacts::default(), 0.0, 600.0);
        let health_cell = Arc::new(Mutex::new(initial_health.clone()));
        let initial_model = tray_model::build(&initial, 0.0, &initial_health);
        let (models_tx, mut models_rx) = watch::channel(initial_model.clone());
        let (watcher_tx, watcher_rx) = watch::channel(true);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (cmd_tx, _cmd_rx) = std::sync::mpsc::channel();
        let tray = KsniTray {
            model: initial_model,
            commands: cmd_tx,
            watcher: Some(watcher_tx),
        };
        assert!(tray.watcher_offline(ksni::OfflineReason::No));

        let sources = TraySources {
            config: config.clone(),
            window_control: crate::window_control::WindowControlHandler::default(),
            obsidian: crate::obsidian::ObsidianHandle::default(),
            screenshots: crate::screenshots::ScreenshotsHandle::default(),
            folders: crate::folders::FoldersHandle::default(),
            imports: crate::import::ImportHandle::default(),
            catalog: crate::sources_catalog::CatalogHandle::default(),
        };
        let task = tokio::spawn(run_tray_renderer(
            DesktopComponent::new(config),
            receiver,
            watcher_rx,
            shutdown_rx,
            models_tx,
            SystemClock::new(),
            TrayHealth {
                cell: Arc::clone(&health_cell),
            },
            crate::private_link::OpenJournalAccess::default(),
            sources,
            TrayBrowserTracker::default(),
        ));

        // Update both StateSnapshot and SyncHealth while parked: nothing publishes.
        let mut next = initial;
        next.mode = Mode::Screencast;
        StateSink::publish(&mut states, next);
        let connected = derive_health(
            &SyncFacts {
                last_successful_contact: Some(0.0),
                pending_confirmed: Some(0),
                link: Some(crate::private_link::LinkFactState {
                    carrier_proven: true,
                    observer_registered: true,
                    ..Default::default()
                }),
                ..SyncFacts::default()
            },
            0.0,
            600.0,
        );
        *health_cell.lock().unwrap() = connected;
        tokio::time::advance(Duration::from_secs(15)).await;
        tokio::task::yield_now().await;
        assert!(!models_rx.has_changed().unwrap());

        // Returning online publishes the latest combined StateSnapshot and SyncHealth.
        tray.watcher_online();
        models_rx.changed().await.unwrap();
        let published = models_rx.borrow_and_update().clone();
        assert_eq!(published.status, tray_model::TrayStatus::Recording);
        assert_eq!(
            published.health_state,
            crate::sync_health::HealthState::Connected
        );

        shutdown_tx.send(true).unwrap();
        task.await.unwrap();
    }

    #[test]
    fn publish_tray_model_ignores_unread_fields_and_tracks_rendered_transitions() {
        let health = derive_health(
            &SyncFacts {
                last_successful_contact: Some(0.0),
                pending_confirmed: Some(0),
                link: Some(crate::private_link::LinkFactState {
                    carrier_proven: true,
                    observer_registered: true,
                    ..Default::default()
                }),
                ..SyncFacts::default()
            },
            0.0,
            600.0,
        );
        let mut snap = snapshot();
        snap.paused = true;
        snap.pause_until = Some(120.0);
        let mut base = tray_model::build_with_open_journal(&snap, 0.0, &health, false);
        let (tx, _rx) = watch::channel(base.clone());

        // Timed pause countdowns within the same displayed minute/sub-minute bucket do not publish.
        let at_seconds = |secs: i32| {
            let mut s = snap.clone();
            s.pause_until = if secs > 0 { Some(secs as f64) } else { None };
            tray_model::build_with_open_journal(&s, 0.0, &health, false)
        };
        assert!(!publish_tray_model(&tx, at_seconds(119)));
        assert!(!publish_tray_model(&tx, at_seconds(61)));
        assert!(publish_tray_model(&tx, at_seconds(60)));
        assert!(publish_tray_model(&tx, at_seconds(59)));
        assert!(!publish_tray_model(&tx, at_seconds(1)));
        assert!(publish_tray_model(&tx, at_seconds(0)));

        // Unread cache size changes (total_size_mb) do not publish.
        let mut bigger_cache = snap.clone();
        bigger_cache.pause_until = None;
        bigger_cache.total_size_mb = 512;
        assert!(!publish_tray_model(
            &tx,
            tray_model::build_with_open_journal(&bigger_cache, 0.0, &health, false)
        ));

        // Unpause into Offline and verify waiting_count transitions publish.
        base.pause_visible = true;
        base.resume_visible = false;
        base.pause_seconds = 0;
        base.health_state = crate::sync_health::HealthState::Offline;
        base.waiting_count = None;
        assert!(publish_tray_model(&tx, base.clone()));
        base.waiting_count = Some(2);
        assert!(publish_tray_model(&tx, base.clone()));
        base.waiting_count = Some(5);
        assert!(publish_tray_model(&tx, base.clone()));

        // Waiting state waiting_count transitions publish.
        base.health_state = crate::sync_health::HealthState::Waiting;
        base.waiting_count = None;
        assert!(publish_tray_model(&tx, base.clone()));
        base.waiting_count = Some(2);
        assert!(publish_tray_model(&tx, base.clone()));
        base.waiting_count = Some(5);
        assert!(publish_tray_model(&tx, base.clone()));

        // Connected state import_held and sync line transitions publish.
        base.health_state = crate::sync_health::HealthState::Connected;
        base.import_held = false;
        base.sync = "holding imports".into();
        assert!(publish_tray_model(&tx, base.clone()));
        base.import_held = true;
        assert!(publish_tray_model(&tx, base.clone()));
        base.sync = "imports paused".into();
        assert!(publish_tray_model(&tx, base.clone()));

        // open_journal_enabled and attention_sources changes publish.
        base.open_journal_enabled = true;
        assert!(publish_tray_model(&tx, base.clone()));
        base.attention_sources = vec![TileId::Terminal];
        assert!(publish_tray_model(&tx, base.clone()));

        // glow_available flips publish even when every other TrayModel field is unchanged.
        #[cfg(feature = "glow")]
        {
            base.glow_available = true;
            assert!(publish_tray_model(&tx, base.clone()));
            assert!(!publish_tray_model(&tx, base.clone()));
            base.glow_available = false;
            assert!(publish_tray_model(&tx, base));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn run_shell_state_uses_30s_cadence_when_headless_and_1s_when_connected() {
        // Headless (sink = None): 30 s periodic polling while watch snapshots update immediately.
        let initial = snapshot();
        let (mut states, receiver) = WatchStateSink::channel(initial.clone());
        let mirror = Arc::new(Mutex::new(initial.clone()));
        let health_val = derive_health(&SyncFacts::default(), 0.0, 600.0);
        let headless_sampler = sampler(Arc::new(Mutex::new(SyncFacts::default())));
        let waiting = headless_sampler.waiting_sources.clone();
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let task = tokio::spawn(run_shell_state::<FakeSink>(
            receiver,
            ShellCells {
                snapshot: Arc::clone(&mirror),
                health: Arc::new(Mutex::new(health_val.clone())),
                progress: Arc::new(Mutex::new(String::new())),
            },
            headless_sampler,
            SignalState::new(&initial, &health_val, ""),
            None,
            shutdown_rx,
        ));
        tokio::task::yield_now().await;
        assert_eq!(waiting.test_sample_count(), 1);

        tokio::time::advance(Duration::from_secs(5)).await;
        let mut recording = initial.clone();
        recording.mode = Mode::Screencast;
        StateSink::publish(&mut states, recording.clone());
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        assert_eq!(*mirror.lock().unwrap(), recording);
        assert_eq!(waiting.test_sample_count(), 1);

        tokio::time::advance(Duration::from_secs(24)).await;
        tokio::task::yield_now().await;
        assert_eq!(waiting.test_sample_count(), 1);

        tokio::time::advance(Duration::from_secs(1)).await;
        tokio::task::yield_now().await;
        assert_eq!(waiting.test_sample_count(), 2);

        shutdown_tx.send(true).unwrap();
        task.await.unwrap();

        // Connected (sink = Some): retains 1 s periodic polling.
        let (_s2, rx2) = WatchStateSink::channel(initial.clone());
        let active_sampler = sampler(Arc::new(Mutex::new(SyncFacts::default())));
        let active_waiting = active_sampler.waiting_sources.clone();
        let (shutdown2, shutdown_rx2) = watch::channel(false);
        let task2 = tokio::spawn(run_shell_state(
            rx2,
            ShellCells {
                snapshot: Arc::new(Mutex::new(initial.clone())),
                health: Arc::new(Mutex::new(health_val.clone())),
                progress: Arc::new(Mutex::new(String::new())),
            },
            active_sampler,
            SignalState::new(&initial, &health_val, ""),
            Some(FakeSink(Arc::new(Mutex::new(Vec::new())))),
            shutdown_rx2,
        ));
        tokio::task::yield_now().await;
        assert_eq!(active_waiting.test_sample_count(), 1);
        for expected in 2..=4 {
            tokio::time::advance(Duration::from_secs(1)).await;
            tokio::task::yield_now().await;
            assert_eq!(active_waiting.test_sample_count(), expected);
        }
        shutdown2.send(true).unwrap();
        task2.await.unwrap();
    }

    #[test]
    fn panel_icon_offer_skips_config_reads_unless_fixable_and_resets_settle_clock() {
        use crate::panel_icon::{OfferGate, PanelIconReadiness};

        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let paths = config_paths(&config);
        let mut gate = OfferGate::default();
        let mut config_reads = 0usize;

        // Non-fixable states perform zero config reads.
        for readiness in [
            PanelIconReadiness::Available,
            PanelIconReadiness::NotApplicable,
            PanelIconReadiness::Unknown,
            PanelIconReadiness::ExtensionActiveNoHost,
            PanelIconReadiness::ExtensionNeedsRelogin,
        ] {
            assert!(!observe_panel_icon_readiness(
                &mut gate,
                readiness,
                0.0,
                || {
                    config_reads += 1;
                    crate::config::panel_icon_offer_enabled(&paths)
                }
            ));
        }
        assert_eq!(config_reads, 0);

        // Fixable state reads config.json; transient recovery reads zero times AND resets the 90 s clock.
        assert!(!observe_panel_icon_readiness(
            &mut gate,
            PanelIconReadiness::ExtensionMissing,
            0.0,
            || {
                config_reads += 1;
                crate::config::panel_icon_offer_enabled(&paths)
            }
        ));
        assert!(!observe_panel_icon_readiness(
            &mut gate,
            PanelIconReadiness::ExtensionMissing,
            60.0,
            || {
                config_reads += 1;
                crate::config::panel_icon_offer_enabled(&paths)
            }
        ));
        assert_eq!(config_reads, 2);

        assert!(!observe_panel_icon_readiness(
            &mut gate,
            PanelIconReadiness::Available,
            70.0,
            || {
                config_reads += 1;
                crate::config::panel_icon_offer_enabled(&paths)
            }
        ));
        assert_eq!(config_reads, 2);

        // Without the reset at t=70, t=100 would have exceeded 90 s and offered immediately.
        assert!(!observe_panel_icon_readiness(
            &mut gate,
            PanelIconReadiness::ExtensionMissing,
            100.0,
            || {
                config_reads += 1;
                crate::config::panel_icon_offer_enabled(&paths)
            }
        ));
        assert_eq!(config_reads, 3);
        assert!(observe_panel_icon_readiness(
            &mut gate,
            PanelIconReadiness::ExtensionMissing,
            190.0,
            || {
                config_reads += 1;
                crate::config::panel_icon_offer_enabled(&paths)
            }
        ));
        assert_eq!(config_reads, 4);
        assert!(gate.offered());

        // Fixable state honors panel_icon_offer: false from config.json.
        std::fs::create_dir_all(&config.config_dir).unwrap();
        std::fs::write(
            config.config_path(),
            r#"{"config_version":1,"panel_icon_offer":false}"#,
        )
        .unwrap();
        let mut dismissed_gate = OfferGate::default();
        let mut dismissed_reads = 0usize;
        assert!(!observe_panel_icon_readiness(
            &mut dismissed_gate,
            PanelIconReadiness::ExtensionOff,
            0.0,
            || {
                dismissed_reads += 1;
                crate::config::panel_icon_offer_enabled(&paths)
            }
        ));
        assert!(!observe_panel_icon_readiness(
            &mut dismissed_gate,
            PanelIconReadiness::ExtensionOff,
            100.0,
            || {
                dismissed_reads += 1;
                crate::config::panel_icon_offer_enabled(&paths)
            }
        ));
        assert_eq!(dismissed_reads, 2);
        assert!(!dismissed_gate.offered());
    }
}
