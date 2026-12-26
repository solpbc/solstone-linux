// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use solstone_i18n::{message, text};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::gio;
use gtk::gio::prelude::*;
use gtk::glib;
use gtk::prelude::*;
use solstone_linux::copy::CopyKey;
use solstone_linux::dbus_client::ControlClientError;

use crate::controller::{
    Controller, HeldInviteRequestKind, PairingCommand, SettingsDraft, SettingsWriteOutcome,
};
use crate::copy_map::{
    map_held_invite, map_journal_health, map_obsidian, map_obsidian_refusal, map_pairing,
    map_settings_state, validate_pairing_link, validate_settings_changes,
};
use crate::format::{format_date, format_integer, parse_integer};
use crate::logs::{collect_recent_logs, save_frozen_log};

#[cfg(feature = "spl2")]
mod verified;
type Changed = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
fn notify(changed: &Changed) {
    let update = changed.borrow().clone();
    if let Some(update) = update {
        update();
    }
}

const SETTINGS_PAGE_NAME: &str = "settings";

/// Opens the window on the deck, with status showing.
pub fn show_settings(app: &gtk::Application) {
    let Some(window) = app.windows().into_iter().next() else {
        return;
    };
    window.present();
    crate::deck::show_home();
}

/// Opens the window directly on the screen page.
pub fn show_screen(app: &gtk::Application) {
    show_source(app, solstone_linux::shell_model::TileId::Screen);
}

/// Opens the window directly on a specific source page.
pub fn show_source(app: &gtk::Application, tile: solstone_linux::shell_model::TileId) {
    let Some(window) = app.windows().into_iter().next() else {
        return;
    };
    window.present();
    crate::deck::show_tile(tile);
}

/// Puts a clicked pairing link on the journal tab. It never pairs: that waits for the press.
type ShowClickedLink = Rc<dyn Fn(&str)>;

thread_local! {
    static SETUP_GOAL: Cell<Option<crate::welcome::Destination>> = const { Cell::new(None) };
    static SHOW_CLICKED_LINK: RefCell<Option<ShowClickedLink>> = const { RefCell::new(None) };
}

pub(crate) fn open_setup(goal: crate::welcome::Destination) {
    SETUP_GOAL.set(Some(goal));
    crate::deck::show_journal_setup(goal);
}

fn show_any_clicked_link() {
    SHOW_CLICKED_LINK.with_borrow(|show| {
        if let Some(show) = show
            && let Some(link) =
                solstone_linux::pending_link::take(&solstone_linux::pending_link::default_path())
        {
            show(&link);
        }
    });
}

pub fn build_ui(app: &gtk::Application) {
    if std::env::var("SOLSTONE_FRAME_PNG")
        .ok()
        .is_some_and(|path| !path.is_empty())
    {
        eprintln!("frame-file build");
    }
    if let Some(window) = app
        .active_window()
        .or_else(|| app.windows().into_iter().next())
    {
        window.present();
        show_any_clicked_link();
        return;
    }

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(CopyKey::WindowTitle.as_str())
        .default_width(1180)
        .default_height(760)
        .build();

    window.set_size_request(400, 480);

    // The shell is shown before the notebook pages are built, so the window can
    // paint before that work touches the session bus.
    let chrome = crate::sun_bg::attach(&window);
    window.set_child(Some(&chrome.root));
    crate::deck::mount(&window, &chrome);
    crate::window_keys::attach(&window);
    window.present();
    schedule_pages(window);
}

/// Page setup waits until a requested frame file is written, so that work cannot
/// block the paint. A normal launch builds the pages on idle.
fn schedule_pages(window: gtk::ApplicationWindow) {
    #[cfg(feature = "pseudo-locale")]
    if std::env::var("SOLSTONE_PSEUDO_PAGE").is_ok_and(|page| !page.is_empty()) {
        let _ = glib::idle_add_local_once(move || build_deferred_pages(&window));
        return;
    }
    if std::env::var("SOLSTONE_FRAME_PNG")
        .ok()
        .is_none_or(|path| path.is_empty())
    {
        let _ = glib::idle_add_local_once(move || build_deferred_pages(&window));
        return;
    }
    let tries = Rc::new(Cell::new(0u8));
    let _ = glib::timeout_add_local(Duration::from_millis(250), move || {
        let attempt = tries.get().saturating_add(1);
        tries.set(attempt);
        if crate::sun_bg::try_frame_file(&window) || attempt >= 16 {
            build_deferred_pages(&window);
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

fn build_deferred_pages(window: &gtk::ApplicationWindow) {
    let notebook = gtk::Notebook::new();

    let controller = Rc::new(RefCell::new(Controller::new()));
    let changed: Changed = Rc::new(RefCell::new(None));

    // The journal page sits under the shelf's "your journal" row.
    let (journal_page, update_journal, link_entry) =
        create_journal_page(Rc::clone(&controller), Rc::clone(&changed));

    let link_controller = Rc::clone(&controller);
    let link_changed = Rc::clone(&changed);
    let link_window = window.clone();
    SHOW_CLICKED_LINK.set(Some(Rc::new(move |link: &str| {
        use solstone_linux::journal_link::{Incoming, classify, social_join_space_ref};
        match classify(link) {
            Incoming::Other => link_entry.set_text(link),
            Incoming::Open(path) => {
                if let Some(space_ref) = social_join_space_ref(&path) {
                    let _ = solstone_linux::held_social_join::store_preserving_same(
                        &solstone_linux::held_social_join::default_state_dir(),
                        &space_ref,
                    );
                    let mut c = link_controller.borrow_mut();
                    c.pending_social_join.replace(path);
                    c.held_invite_feedback = None;
                    c.browser_error = None;
                } else {
                    let mut c = link_controller.borrow_mut();
                    c.pending_journal_link
                        .replace(crate::controller::PendingOpenTarget::Path(path));
                    c.browser_error = None;
                }
            }
            Incoming::Journal => {
                link_controller.borrow_mut().arm_journal_root_open();
            }
            Incoming::Invalid => show_invalid_link(&link_window),
            Incoming::Tile(tile_id) => {
                // The app opens it in its own window; a build without tiles
                // answers `unsupported`, and the link is then not one we take.
                let window = link_window.clone();
                glib::MainContext::default().spawn_local(async move {
                    let handled = match crate::dbus_session::session_client().await {
                        Ok(client) => crate::dbus_session::note_result(
                            &client,
                            client.open_web_tile(&tile_id, "", "").await,
                        )
                        .is_ok_and(|answer| solstone_linux::tile_view::answer_is_handled(&answer)),
                        Err(_) => false,
                    };
                    if !handled {
                        show_invalid_link(&window);
                    }
                });
                return;
            }
        }
        crate::deck::show_journal();
        notify(&link_changed);
    })));

    // Page 3: Settings
    let (settings_page, update_settings) =
        create_settings_page(Rc::clone(&controller), Rc::clone(&changed));
    settings_page.set_widget_name(SETTINGS_PAGE_NAME);
    notebook.append_page(
        &settings_page,
        Some(&gtk::Label::new(Some(CopyKey::NavSettings.as_str()))),
    );

    // The help page sits under the shelf's "help" row.
    let (help_page, quit_row) = create_help_page(Rc::clone(&controller), window);
    crate::deck::adopt_pages(&journal_page, &help_page, &quit_row);

    // The settings page stays built for its state. The deck carries status,
    // and the screen page carries its settings.
    let update_all: Rc<dyn Fn()> = {
        let update_journal = update_journal.clone();
        let update_settings = update_settings.clone();
        let ctrl = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        Rc::new(move || {
            update_journal();
            update_settings();
            if ctrl.borrow().pending_journal_link.current().is_some()
                && ctrl.borrow().browser_error.is_none()
                && ctrl.borrow().document.durable == "confirmed"
                && matches!(
                    ctrl.borrow().document.health.as_str(),
                    "connected" | "syncing" | "waiting"
                )
            {
                begin_open_journal(Rc::clone(&ctrl), Rc::clone(&changed));
            }
            if ctrl.borrow().pending_social_join.current().is_some()
                && ctrl.borrow().held_invite_request.is_none()
                && ctrl.borrow().browser_request.is_none()
                && ctrl.borrow().bus_owner.is_some()
                && ctrl.borrow().document.durable == "confirmed"
            {
                begin_social_join(Rc::clone(&ctrl), Rc::clone(&changed));
            }
        })
    };

    *changed.borrow_mut() = Some(Rc::clone(&update_all));
    let poll_driver = crate::poll_park::PollParkDriver::attach(
        window,
        Rc::new(tokio::sync::Notify::new()),
        || {},
        || {},
    );
    {
        let on_start_or_layout = Rc::clone(&update_all);
        let ctrl_answering = Rc::clone(&controller);
        let upd_answering = Rc::clone(&update_all);
        let driver_answering = poll_driver.clone();
        crate::deck::register_ui_callbacks(
            on_start_or_layout,
            Rc::new(move || {
                if driver_answering.is_destroyed() {
                    return;
                }
                let ctrl = Rc::clone(&ctrl_answering);
                let upd = Rc::clone(&upd_answering);
                let driver = driver_answering.clone();
                glib::MainContext::default().spawn_local(async move {
                    refresh_state(&ctrl).await;
                    if driver.is_destroyed() {
                        return;
                    }
                    upd();
                });
            }),
        );
    }
    update_all();

    show_any_clicked_link();

    // Kick off async poll loop
    spawn_poll_loop(poll_driver, Rc::clone(&controller), Rc::clone(&update_all));
}

const SERVICE_PID_ERROR_RETRY: Duration = Duration::from_secs(5);
const SERVICE_PID_FOREGROUND_RECHECK: Duration = Duration::from_secs(30);
const OBSIDIAN_VAULT_SCAN_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObsidianVaultAction {
    Clear,
    Scan,
    Keep,
}

#[allow(clippy::too_many_arguments)]
fn should_query_service_pid(
    owner: &str,
    bus_pid: Option<u32>,
    service_owner_pid: Option<u32>,
    start_in_flight: bool,
    restart_expected: bool,
    cache: &crate::controller::ServicePidCache,
    now: Instant,
) -> bool {
    if start_in_flight || restart_expected {
        return true;
    }
    if bus_pid.is_none() || bus_pid == Some(0) {
        return true;
    }
    let Some(last_checked) = cache.last_checked else {
        return true;
    };
    if cache.last_owner.as_deref() != Some(owner) || cache.last_bus_pid != bus_pid {
        return true;
    }
    if service_owner_pid == bus_pid && bus_pid.is_some() {
        return false;
    }
    let retry_after = if cache.last_errored {
        SERVICE_PID_ERROR_RETRY
    } else {
        SERVICE_PID_FOREGROUND_RECHECK
    };
    now.saturating_duration_since(last_checked) >= retry_after
}

fn should_scan_obsidian_vaults(
    is_off: bool,
    was_off: bool,
    obsidian_page_open: bool,
    last_scanned: Option<Instant>,
    now: Instant,
) -> ObsidianVaultAction {
    if !is_off {
        return ObsidianVaultAction::Clear;
    }
    if !was_off || last_scanned.is_none() {
        return ObsidianVaultAction::Scan;
    }
    if obsidian_page_open
        && last_scanned
            .is_some_and(|at| now.saturating_duration_since(at) >= OBSIDIAN_VAULT_SCAN_INTERVAL)
    {
        return ObsidianVaultAction::Scan;
    }
    ObsidianVaultAction::Keep
}

fn apply_absent_owner_state(c: &mut Controller, local_pairing_absent: bool) {
    c.local_pairing_absent = local_pairing_absent;
    c.service_pid_cache = crate::controller::ServicePidCache::default();
    c.obsidian = None;
    c.obsidian_found.clear();
    c.obsidian_scan_cache = crate::controller::ObsidianScanCache::default();
    c.local_journal_offer = None;
    c.set_bus_owner(None);
}

fn should_abort_daemon_rpc(err: &ControlClientError) -> bool {
    matches!(err, ControlClientError::Transport(_))
}

async fn refresh_state(controller: &Rc<RefCell<Controller>>) {
    {
        let mut c = controller.borrow_mut();
        if c.refreshing {
            return;
        }
        c.refreshing = true;
    }
    use solstone_linux::service::user_service_pid;
    let id = controller.borrow_mut().alloc_id();
    let result = crate::dbus_session::run_with_client(|client| async move {
        client
            .with_verified_owner(|pinned| async move {
                let pid = match pinned.get_connection_unix_process_id().await {
                    Ok(pid) => Some(pid),
                    Err(err) if err.is_connection_broken() => return Err(err),
                    Err(_) => None,
                };
                let reply = pinned.get_control_state().await;
                if let Err(ref err) = reply {
                    if should_abort_daemon_rpc(err) {
                        return Err(err.clone());
                    }
                    if matches!(err, ControlClientError::Timeout) {
                        // A slow/hung daemon should not stack extra 5 s timeouts on optional
                        // methods; let the closing get_owner() verify whether the bus and owner
                        // are still live so observe_service_reply preserves bus_owner and
                        // service_owner_pid for Restart.
                        return Ok((pid, reply, None, None));
                    }
                }
                let obsidian = match pinned.obsidian_state().await {
                    Ok(raw) => Some(raw),
                    Err(err) if should_abort_daemon_rpc(&err) => return Err(err),
                    Err(_) => None,
                };
                // An older running app doesn't know this call, which reads as no offer.
                let offer = match reply
                    .as_deref()
                    .map(solstone_linux::window_control::decode_control_str)
                {
                    Ok(Ok(model)) if crate::controller::offer_applies(&model) => {
                        match pinned.local_journal_offer().await {
                            Ok(raw) => solstone_linux::local_journal::decode_offer(&raw),
                            Err(err) if should_abort_daemon_rpc(&err) => return Err(err),
                            Err(_) => None,
                        }
                    }
                    _ => None,
                };
                Ok((pid, reply, offer, obsidian))
            })
            .await
    })
    .await
    .ok();

    if let Some((owner, (pid, reply, offer, obsidian))) = result {
        let now = Instant::now();
        let (need_service_pid, cached_service_pid) = {
            let c = controller.borrow();
            let need = should_query_service_pid(
                &owner,
                pid,
                c.service_owner_pid,
                c.start.is_some(),
                c.restart_expected.is_some(),
                &c.service_pid_cache,
                now,
            );
            let preserved = if c.service_owner_pid == pid && pid.is_some() {
                c.service_owner_pid
            } else {
                c.service_pid_cache.last_service_pid
            };
            (need, preserved)
        };
        let service_pid_update = if need_service_pid {
            let queried = gio::spawn_blocking(|| {
                let runner = solstone_linux::cli::SystemRunner;
                user_service_pid(&runner)
            })
            .await
            .ok();
            let errored = queried.as_ref().is_none_or(Result::is_err);
            let value = queried.and_then(Result::ok);
            Some((value, errored))
        } else {
            None
        };
        let service_pid = service_pid_update
            .map(|(value, _)| value)
            .unwrap_or(cached_service_pid);

        let obsidian_doc = obsidian
            .as_deref()
            .and_then(solstone_linux::obsidian::decode_document);
        let is_off = obsidian_doc
            .as_ref()
            .is_some_and(|doc| doc.status.state == solstone_linux::obsidian::State::Off);
        let obsidian_action = {
            let c = controller.borrow();
            should_scan_obsidian_vaults(
                is_off,
                c.obsidian_scan_cache.was_off,
                crate::deck::obsidian_page_open(),
                c.obsidian_scan_cache.last_scanned,
                now,
            )
        };
        let scanned_vaults = match obsidian_action {
            ObsidianVaultAction::Scan => Some(
                gio::spawn_blocking(solstone_linux::obsidian::found_vaults)
                    .await
                    .unwrap_or_default(),
            ),
            ObsidianVaultAction::Clear | ObsidianVaultAction::Keep => None,
        };

        let mut c = controller.borrow_mut();
        c.local_pairing_absent = false;
        if let Some((value, errored)) = service_pid_update {
            c.service_pid_cache = crate::controller::ServicePidCache {
                last_owner: Some(owner.clone()),
                last_bus_pid: pid,
                last_service_pid: value,
                last_checked: Some(Instant::now()),
                last_errored: errored,
            };
        }
        c.obsidian = obsidian_doc;
        match obsidian_action {
            ObsidianVaultAction::Clear => {
                c.obsidian_found.clear();
                c.obsidian_scan_cache.was_off = false;
                c.obsidian_scan_cache.last_scanned = None;
            }
            ObsidianVaultAction::Scan => {
                c.obsidian_found = scanned_vaults.unwrap_or_default();
                c.obsidian_scan_cache.was_off = true;
                c.obsidian_scan_cache.last_scanned = Some(Instant::now());
            }
            ObsidianVaultAction::Keep => {
                c.obsidian_scan_cache.was_off = true;
            }
        }
        c.local_journal_offer = offer;
        c.observe_service_reply(id, &owner, pid, service_pid, reply);
    } else {
        let local_pairing_absent =
            gio::spawn_blocking(solstone_linux::local_journal::app_pairing_is_absent)
                .await
                .unwrap_or(false);
        let mut c = controller.borrow_mut();
        apply_absent_owner_state(&mut c, local_pairing_absent);
    }
    let mut c = controller.borrow_mut();
    let now = std::time::Instant::now();
    if c.start_deadline.is_some_and(|deadline| now >= deadline) {
        c.start = None;
        c.start_deadline = None;
        c.start_error = Some("unavailable".into());
    }
    if c.restart_expected
        .as_ref()
        .is_some_and(|(_, _, _, deadline)| now >= *deadline)
    {
        c.restart = None;
        c.restart_expected = None;
        c.restart_error = Some("unavailable".into());
    }
    c.expire_intake(now);
    c.refreshing = false;
}

/// Every 2 s while the window is on screen. Parks with zero timers armed when the
/// window is unmapped or minimized, waking immediately on remap for catch-up.
fn spawn_poll_loop(
    driver: crate::poll_park::PollParkDriver,
    controller: Rc<RefCell<Controller>>,
    update_all: Rc<dyn Fn()>,
) {
    glib::MainContext::default().spawn_local(async move {
        let mut first_poll = true;
        loop {
            if !driver.wait_until_pollable(first_poll).await {
                return;
            }
            first_poll = false;
            refresh_state(&controller).await;
            if driver.is_destroyed() {
                return;
            }
            update_all();
            if !driver.wait_next(Duration::from_secs(2)).await {
                return;
            }
        }
    });
}

fn begin_restart(controller: Rc<RefCell<Controller>>, changed: Changed) {
    let (owner, expected_pid, wanted) = {
        let c = controller.borrow();
        if c.restart.is_some()
            || c.settings_draft.is_dirty()
            || c.settings_draft.in_flight.is_some()
        {
            return;
        }
        let (Some(owner), Some(pid)) = (&c.bus_owner, c.service_owner_pid) else {
            return;
        };
        (
            owner.clone(),
            pid,
            (!c.older_daemon).then(|| c.document.settings.clone()),
        )
    };
    let id = controller.borrow_mut().start_service_restart(&owner);
    {
        let mut c = controller.borrow_mut();
        c.restart_verified = false;
        c.restart_expected = Some((
            owner.clone(),
            expected_pid,
            wanted,
            std::time::Instant::now() + Duration::from_secs(45),
        ));
    }
    notify(&changed);
    glib::MainContext::default().spawn_local(async move {
        use solstone_linux::service::{MatchingRestart, restart_matching_pid_guarded};
        let (result, diagnostic) = match crate::dbus_session::session_client().await {
            Ok(client)
                if crate::dbus_session::note_result(&client, client.get_owner().await)
                    .as_deref()
                    == Ok(owner.as_str())
                    && crate::dbus_session::note_result(
                        &client,
                        client.get_connection_unix_process_id(&owner).await,
                    ) == Ok(expected_pid) =>
            {
                let runtime = tokio::runtime::Handle::current();
                gio::spawn_blocking(move || {
                    let mut output = Vec::new();
                    let result = restart_matching_pid_guarded(
                        &solstone_linux::cli::SystemRunner,
                        expected_pid,
                        &mut output,
                        &|| {
                            crate::dbus_session::note_result(
                                &client,
                                runtime.block_on(client.get_owner()),
                            )
                            .as_deref()
                                == Ok(owner.as_str())
                        },
                    );
                    (result, String::from_utf8_lossy(&output).into_owned())
                })
                .await
                .unwrap_or((MatchingRestart::Uncertain, String::new()))
            }
            _ => (MatchingRestart::NotMatching, String::new()),
        };
        {
            let mut c = controller.borrow_mut();
            if c.restart.as_ref().is_some_and(|flight| flight.id == id)
                && result != MatchingRestart::Restarted
            {
                c.restart = None;
                c.restart_expected = None;
                c.service_diagnostic = (!diagnostic.is_empty()).then_some(diagnostic);
                c.restart_error = Some(
                    if result == MatchingRestart::Failed {
                        "failed"
                    } else {
                        "unavailable"
                    }
                    .into(),
                );
            }
        }
        notify(&changed);
    });
}

fn connect_refresh(button: &gtk::Button, controller: Rc<RefCell<Controller>>, changed: Changed) {
    button.connect_clicked(move |_| {
        let controller = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        glib::MainContext::default().spawn_local(async move {
            refresh_state(&controller).await;
            notify(&changed);
        });
    });
}

fn connect_open_journal(
    button: &gtk::Button,
    controller: Rc<RefCell<Controller>>,
    changed: Changed,
) {
    button.connect_clicked(move |_| {
        begin_open_journal(Rc::clone(&controller), Rc::clone(&changed));
    });
}

fn begin_open_journal(controller: Rc<RefCell<Controller>>, changed: Changed) {
    if controller.borrow().browser_request.is_some()
        || controller.borrow().held_invite_request.is_some()
    {
        return;
    }
    let Some(owner) = controller.borrow().bus_owner.clone() else {
        return;
    };
    let target = controller.borrow().pending_journal_link.current();
    let id = {
        let mut c = controller.borrow_mut();
        let id = c.alloc_id();
        c.browser_error = None;
        c.browser_request = Some(crate::controller::InFlight {
            id,
            bus_owner: owner.clone(),
            payload: (),
        });
        id
    };
    notify(&changed);
    let ctrl = Rc::clone(&controller);
    let changed = Rc::clone(&changed);
    glib::MainContext::default().spawn_local(async move {
        let result = crate::dbus_session::run_with_client(|client| {
            let owner = owner.clone();
            let target = target.clone();
            async move {
                let client = client.expect_owner(owner);
                match crate::controller::open_journal_method_target(target.as_ref().map(|(_, t)| t))
                {
                    Some(path) => client.open_journal_at_path(path).await,
                    None => client.open_journal().await,
                }
            }
        })
        .await;
        ctrl.borrow_mut().apply_open_journal_reply(
            id,
            &owner,
            target.map(|(generation, _)| generation),
            result,
        );
        let let_go = crate::copy_map::let_go(&ctrl.borrow().document.health);
        notify(&changed);
        if let_go {
            crate::deck::show_journal();
        }
    });
}

fn begin_social_join(controller: Rc<RefCell<Controller>>, changed: Changed) {
    let Some(owner) = controller.borrow().bus_owner.clone() else {
        return;
    };
    let Some((generation, path)) = controller.borrow().pending_social_join.current() else {
        return;
    };
    let Some(id) = controller
        .borrow_mut()
        .start_held_invite_request(&owner, HeldInviteRequestKind::Initial)
    else {
        return;
    };
    notify(&changed);
    let ctrl = Rc::clone(&controller);
    let changed = Rc::clone(&changed);
    glib::MainContext::default().spawn_local(async move {
        let result = crate::dbus_session::run_with_client(|client| {
            let owner = owner.clone();
            let path = path.clone();
            async move { client.expect_owner(owner).open_journal_at_path(&path).await }
        })
        .await;
        ctrl.borrow_mut()
            .apply_held_invite_reply(id, &owner, Some(generation), result);
        notify(&changed);
    });
}

fn begin_retry_held_invite(controller: Rc<RefCell<Controller>>, changed: Changed) {
    let Some(owner) = controller.borrow().bus_owner.clone() else {
        return;
    };
    let Some(id) = controller
        .borrow_mut()
        .start_held_invite_request(&owner, HeldInviteRequestKind::Retry)
    else {
        return;
    };
    notify(&changed);
    let ctrl = Rc::clone(&controller);
    let changed = Rc::clone(&changed);
    glib::MainContext::default().spawn_local(async move {
        let result = crate::dbus_session::run_with_client(|client| {
            let owner = owner.clone();
            async move { client.expect_owner(owner).retry_held_invite().await }
        })
        .await;
        ctrl.borrow_mut()
            .apply_held_invite_reply(id, &owner, None, result);
        notify(&changed);
    });
}

fn begin_discard_held_invite(controller: Rc<RefCell<Controller>>, changed: Changed) {
    let Some(owner) = controller.borrow().bus_owner.clone() else {
        return;
    };
    let Some(id) = controller
        .borrow_mut()
        .start_held_invite_request(&owner, HeldInviteRequestKind::Discard)
    else {
        return;
    };
    notify(&changed);
    let ctrl = Rc::clone(&controller);
    let changed = Rc::clone(&changed);
    glib::MainContext::default().spawn_local(async move {
        let result = crate::dbus_session::run_with_client(|client| {
            let owner = owner.clone();
            async move { client.expect_owner(owner).discard_held_invite().await }
        })
        .await;
        ctrl.borrow_mut()
            .apply_held_invite_reply(id, &owner, None, result);
        notify(&changed);
    });
}

/// A labelled mark for the two-mark comparison: `slot` is that side's card.
fn unknown_journal_mark_block(
    label: CopyKey,
    slot: &gtk::Widget,
    caption: Option<CopyKey>,
) -> gtk::FlowBoxChild {
    let block = gtk::Box::new(gtk::Orientation::Vertical, 6);
    block.set_halign(gtk::Align::Center);
    block.append(&gtk::Label::new(Some(label.as_str())));
    block.append(slot);
    if let Some(caption) = caption {
        block.append(&gtk::Label::new(Some(caption.as_str())));
    }
    let child = gtk::FlowBoxChild::new();
    child.set_focusable(false);
    child.set_child(Some(&block));
    child
}

/// One row: the address first, its own expand, and "pair again" only in the detail.
fn unknown_journal_row(
    row: &crate::copy_map::UnknownJournalRow,
    your_journal: &gtk::Widget,
) -> (gtk::Expander, gtk::Button) {
    let title = gtk::Label::new(Some(&row.row));
    crate::format::wrap_label(&title);
    title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    title.set_xalign(0.0);
    let view_details = gtk::Label::new(Some(CopyKey::UnknownJournalViewDetails.as_str()));
    view_details.add_css_class("dim-label");
    let summary = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    summary.append(&title);
    summary.append(&view_details);

    let heading = crate::mark_card::semibold_label(CopyKey::UnknownJournalHeading.as_str());
    crate::format::wrap_label(&heading);
    heading.set_xalign(0.0);
    let body = gtk::Label::new(Some(&row.body));
    crate::format::wrap_label(&body);
    body.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    body.set_xalign(0.0);

    let what_answered = match row.what_answered.clone() {
        Some(mark) => crate::mark_card::create_mark_card_widget(mark),
        None => crate::mark_card::create_not_presented_mark_widget(),
    };
    let marks = gtk::FlowBox::new();
    marks.set_selection_mode(gtk::SelectionMode::None);
    marks.set_max_children_per_line(2);
    marks.set_column_spacing(12);
    marks.set_row_spacing(12);
    marks.insert(
        &unknown_journal_mark_block(
            CopyKey::UnknownJournalWhatAnswered,
            &what_answered,
            Some(row.caption),
        ),
        -1,
    );
    marks.insert(
        &unknown_journal_mark_block(CopyKey::UnknownJournalYourJournal, your_journal, None),
        -1,
    );

    let pair_again = gtk::Button::with_label(CopyKey::UnknownJournalPairAgain.as_str());
    pair_again.set_halign(gtk::Align::Start);

    let detail = gtk::Box::new(gtk::Orientation::Vertical, 12);
    detail.set_margin_top(8);
    detail.append(&heading);
    detail.append(&body);
    detail.append(&marks);
    detail.append(&pair_again);

    let expander = gtk::Expander::new(None);
    expander.set_label_widget(Some(&summary));
    expander.set_child(Some(&detail));
    (expander, pair_again)
}

fn create_journal_page(
    controller: Rc<RefCell<Controller>>,
    changed: Changed,
) -> (gtk::ScrolledWindow, Rc<dyn Fn()>, gtk::Entry) {
    let presented = Rc::new(RefCell::new(None::<crate::controller::PairingPresentation>));
    let rendered_mark = Rc::new(RefCell::new(
        None::<(
            Option<solstone_linux::window_control::MarkRenderDocument>,
            bool,
            Option<CopyKey>,
        )>,
    ));
    let scrolled = gtk::ScrolledWindow::new();
    let container = gtk::Box::new(gtk::Orientation::Vertical, 16);
    container.set_margin_top(24);
    container.set_margin_bottom(24);
    container.set_margin_start(24);
    container.set_margin_end(24);

    let status_label = gtk::Label::new(None);
    status_label.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&status_label);

    let detail_label = gtk::Label::new(None);
    detail_label.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&detail_label);

    let open_button = gtk::Button::with_label(CopyKey::ActionOpenJournal.as_str());
    open_button.set_halign(gtk::Align::Start);
    open_button.set_visible(false);

    let held_invite_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    held_invite_box.set_margin_top(4);
    held_invite_box.set_margin_bottom(4);
    let held_invite_title = crate::mark_card::semibold_label("");
    held_invite_title.set_halign(gtk::Align::Start);
    held_invite_title.set_xalign(0.0);
    crate::format::wrap_label(&held_invite_title);
    let held_invite_body = gtk::Label::new(None);
    held_invite_body.set_halign(gtk::Align::Start);
    held_invite_body.set_xalign(0.0);
    crate::format::wrap_label(&held_invite_body);
    let held_invite_feedback = gtk::Label::new(None);
    held_invite_feedback.set_halign(gtk::Align::Start);
    held_invite_feedback.set_xalign(0.0);
    crate::format::wrap_label(&held_invite_feedback);
    held_invite_feedback.set_visible(false);
    let held_invite_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    held_invite_actions.set_halign(gtk::Align::Start);
    let held_invite_retry = gtk::Button::with_label(CopyKey::ActionRetry.as_str());
    held_invite_retry.add_css_class("sol-action");
    held_invite_retry.add_css_class("sol-primary");
    let held_invite_discard = gtk::Button::with_label(CopyKey::HeldInviteDiscard.as_str());
    held_invite_discard.add_css_class("flat");
    held_invite_actions.append(&held_invite_retry);
    held_invite_actions.append(&held_invite_discard);
    held_invite_box.append(&held_invite_title);
    held_invite_box.append(&held_invite_body);
    held_invite_box.append(&held_invite_feedback);
    held_invite_box.append(&held_invite_actions);
    held_invite_box.set_visible(false);

    let check_button = gtk::Button::with_label(CopyKey::PairingCheckStatus.as_str());
    check_button.add_css_class("sol-action");
    check_button.set_halign(gtk::Align::Start);
    check_button.set_visible(false);
    connect_refresh(&check_button, Rc::clone(&controller), Rc::clone(&changed));
    let unknown_journals_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let rendered_unknown_journals = Rc::new(RefCell::new(
        None::<(
            Vec<crate::copy_map::UnknownJournalRow>,
            Option<solstone_linux::window_control::MarkRenderDocument>,
            bool,
        )>,
    ));
    let unknown_journal_rows = Rc::new(RefCell::new(Vec::<(
        Option<String>,
        gtk::Expander,
        gtk::Button,
    )>::new()));
    let mark_container = gtk::Box::new(gtk::Orientation::Vertical, 8);
    mark_container.set_halign(gtk::Align::Start);

    let local_connect_button = gtk::Button::with_label(CopyKey::LocalJournalConnect.as_str());
    local_connect_button.add_css_class("sol-action");
    local_connect_button.add_css_class("sol-primary");
    local_connect_button.set_height_request(44);
    local_connect_button.set_halign(gtk::Align::Start);
    local_connect_button.set_visible(false);

    let setup_running = Rc::new(Cell::new(false));
    let setup_outcome = Rc::new(Cell::new(None::<crate::journal_setup::Outcome>));
    let setup_button = gtk::Button::with_label(solstone_linux::copy::journal_setup_action());
    setup_button.set_halign(gtk::Align::Start);
    setup_button.set_height_request(44);
    setup_button.add_css_class("sol-action");
    setup_button.add_css_class("sol-primary");
    setup_button.set_visible(false);
    let setup_notice = gtk::Label::new(None);
    setup_notice.set_halign(gtk::Align::Start);
    setup_notice.set_xalign(0.0);
    crate::format::wrap_label(&setup_notice);
    setup_notice.set_visible(false);
    let setup_install = gtk::LinkButton::with_label(
        "https://solstone.app/install#linux",
        solstone_linux::copy::journal_setup_install(),
    );
    setup_install.add_css_class("sol-link-btn");
    setup_install.set_halign(gtk::Align::Start);
    setup_install.set_visible(false);
    {
        let running = Rc::clone(&setup_running);
        let outcome = Rc::clone(&setup_outcome);
        let ctrl = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        setup_button.connect_clicked(move |_| {
            if !ctrl.borrow().can_setup_local_journal() {
                return;
            }
            if running.replace(true) {
                return;
            }
            outcome.set(None);
            notify(&changed);
            let running = Rc::clone(&running);
            let outcome = Rc::clone(&outcome);
            let ctrl = Rc::clone(&ctrl);
            let changed = Rc::clone(&changed);
            glib::MainContext::default().spawn_local(async move {
                let result = gio::spawn_blocking(crate::journal_setup::run)
                    .await
                    .unwrap_or(crate::journal_setup::Outcome::SetupFailed);
                running.set(false);
                outcome.set(Some(result));
                if matches!(
                    result,
                    crate::journal_setup::Outcome::Opened
                        | crate::journal_setup::Outcome::OpenFailed
                ) && ctrl.borrow().bus_owner.is_none()
                {
                    crate::deck::retry_service_start();
                }
                refresh_state(&ctrl).await;
                notify(&changed);
            });
        });
    }

    let pairing_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    pairing_box.set_hexpand(true);
    let link_entry = gtk::Entry::new();
    link_entry.set_hexpand(true);
    let submitted_link = Rc::new(RefCell::new(None::<glib::GString>));
    link_entry.set_placeholder_text(Some(CopyKey::JournalLinkPlaceholder.as_str()));
    let pair_button = gtk::Button::with_label(text!("linux.welcome.connectsubmit"));
    pair_button.add_css_class("sol-action");
    pair_button.add_css_class("sol-primary");
    pair_button.set_height_request(44);
    pair_button.set_halign(gtk::Align::Start);

    #[cfg(not(feature = "spl2"))]
    let pairing_notice = gtk::Label::new(None);
    #[cfg(feature = "spl2")]
    let pairing_notice = gtk::Label::builder()
        .accessible_role(gtk::AccessibleRole::Alert)
        .build();
    pairing_notice.set_halign(gtk::Align::Start);
    pairing_notice.set_xalign(0.0);
    crate::format::wrap_label(&pairing_notice);
    pairing_notice.set_visible(false);
    let pairing_detail = gtk::Label::new(None);
    pairing_detail.set_halign(gtk::Align::Start);
    pairing_detail.set_xalign(0.0);
    crate::format::wrap_label(&pairing_detail);
    pairing_detail.set_visible(false);

    let link_label = gtk::Label::new(Some(CopyKey::JournalLinkLabel.as_str()));
    link_label.add_css_class("sol-ink");
    link_label.set_halign(gtk::Align::Start);
    link_label.set_mnemonic_widget(Some(&link_entry));
    let question = gtk::Label::new(Some(CopyKey::PairingQuestion.as_str()));
    crate::format::wrap_label(&question);
    question.set_halign(gtk::Align::Start);
    question.set_xalign(0.0);
    let question_detail = gtk::Label::new(Some(CopyKey::PairingQuestionDetail.as_str()));
    crate::format::wrap_label(&question_detail);
    question_detail.set_halign(gtk::Align::Start);
    question_detail.set_xalign(0.0);
    let held_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    held_box.append(&question);
    held_box.append(&question_detail);
    let confirm_btn = gtk::Button::with_label(CopyKey::PairingConfirm.as_str());
    confirm_btn.add_css_class("sol-action");
    confirm_btn.add_css_class("sol-primary");
    confirm_btn.set_halign(gtk::Align::Start);
    let reject_btn = gtk::Button::with_label(CopyKey::PairingReject.as_str());
    reject_btn.add_css_class("sol-action");
    reject_btn.set_halign(gtk::Align::Start);
    let cancel_btn = gtk::Button::with_label(CopyKey::PairingCancel.as_str());
    cancel_btn.add_css_class("sol-action");
    cancel_btn.set_halign(gtk::Align::Start);
    held_box.append(&confirm_btn);
    held_box.append(&reject_btn);
    held_box.append(&cancel_btn);
    held_box.set_visible(false);

    let build_where_expander = |include_find_text: bool| {
        let expander = gtk::Expander::new(Some(text!("linux.welcome.where")));
        expander.add_css_class("sol-ink");
        expander.set_halign(gtk::Align::Fill);
        let guide = crate::deck::labeled_group_box(
            gtk::Orientation::Vertical,
            8,
            text!("linux.welcome.find"),
        );
        guide.set_margin_top(8);
        if include_find_text {
            guide.append(&crate::deck::note_label(Some(text!("linux.welcome.find"))));
        }
        guide.append(&crate::welcome::dashboard());
        expander.set_child(Some(&guide));
        let viewport = scrolled.downgrade();
        expander.connect_expanded_notify(move |expander| {
            if expander.is_expanded() {
                let viewport = viewport.clone();
                expander.add_tick_callback(move |expander, _| {
                    // The window's link set is closed: `compute_bounds` hands back a graphene rectangle and
                    // would make `libgraphene` a direct import of the window binary (the package audit refuses it).
                    if let Some(view) = viewport.upgrade()
                        && expander.allocated_height() > 100
                        && let Some((_, top)) = expander.translate_coordinates(&view, 0., 0.)
                    {
                        let scroll = view.vadjustment();
                        scroll.set_value(scroll.value() + top - 18.);
                        return gtk::glib::ControlFlow::Break;
                    }
                    if expander.is_expanded() {
                        gtk::glib::ControlFlow::Continue
                    } else {
                        gtk::glib::ControlFlow::Break
                    }
                });
            }
        });
        expander
    };
    let help = build_where_expander(false);
    let paired_help = build_where_expander(true);

    // Calm starting banner & honest failure + retry box for transparent auto-start.
    let start_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    start_box.set_visible(false);
    let start_heading = gtk::Label::new(Some(text!("linux.copy.starting")));
    start_heading.add_css_class("sol-state");
    start_heading.add_css_class("sol-ink");
    start_heading.set_halign(gtk::Align::Start);
    start_heading.set_xalign(0.0);
    crate::format::wrap_label(&start_heading);
    let start_detail = crate::deck::note_label(Some(text!("linux.welcome.startingdetail")));
    let start_diag = gtk::Label::new(None);
    start_diag.add_css_class("sol-faint");
    start_diag.add_css_class("sol-quiet");
    start_diag.set_halign(gtk::Align::Start);
    start_diag.set_xalign(0.0);
    crate::format::wrap_label(&start_diag);
    start_diag.set_selectable(true);
    start_diag.set_visible(false);
    let start_retry_btn = gtk::Button::with_label(text!("linux.copy.tryagain"));
    start_retry_btn.add_css_class("sol-action");
    start_retry_btn.set_halign(gtk::Align::Start);
    start_retry_btn.set_visible(false);
    start_retry_btn.connect_clicked(|_| crate::deck::retry_service_start());
    start_box.append(&start_heading);
    start_box.append(&start_detail);
    start_box.append(&start_diag);
    start_box.append(&start_retry_btn);

    pairing_box.append(&paired_help);
    pairing_box.append(&link_label);
    pairing_box.append(&link_entry);
    pairing_box.append(&pair_button);
    pairing_box.append(&pairing_notice);
    pairing_box.append(&pairing_detail);
    #[cfg(feature = "spl2")]
    let recover = {
        let action = gtk::Button::new();
        action.add_css_class("sol-action");
        action.set_height_request(44);
        pair_button.set_height_request(44);
        local_connect_button.set_height_request(44);
        action.set_halign(gtk::Align::Start);
        let field = link_entry.downgrade();
        action.connect_clicked(move |_| {
            if let Some(field) = field.upgrade() {
                field.grab_focus();
            }
        });
        let button = pair_button.downgrade();
        let recover = action.downgrade();
        link_entry.connect_changed(move |field| {
            if let (Some(button), Some(recover)) = (button.upgrade(), recover.upgrade())
                && recover.is_visible()
            {
                button.set_visible(!field.text().is_empty());
            }
        });
        pairing_box.append(&action);
        action
    };
    pairing_box.append(&held_box);

    // Top navigation bar: Welcome-origin Connect shows wordmark + `‹ back`; normal journal shows `‹ home`.
    let top_bar = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    top_bar.set_hexpand(true);
    top_bar.set_halign(gtk::Align::Fill);
    let welcome_wordmark = crate::welcome::wordmark();
    welcome_wordmark.set_visible(false);
    let back_to_welcome = gtk::Button::with_label(text!("linux.welcome.back"));
    back_to_welcome.add_css_class("sol-back");
    back_to_welcome.set_has_frame(false);
    back_to_welcome.set_halign(gtk::Align::Start);
    back_to_welcome.set_visible(false);
    back_to_welcome.connect_clicked(|_| crate::deck::return_to_welcome());
    let home = gtk::Button::with_label(text!("linux.window.home"));
    home.set_halign(gtk::Align::Start);
    home.add_css_class("sol-back");
    home.set_has_frame(false);
    home.connect_clicked(|_| crate::deck::show_home());
    top_bar.append(&welcome_wordmark);
    top_bar.append(&back_to_welcome);
    top_bar.append(&home);
    container.append(&top_bar);

    container.append(&status_label);
    container.append(&detail_label);
    container.append(&check_button);
    container.append(&open_button);
    container.append(&held_invite_box);
    container.append(&unknown_journals_box);

    let create = gtk::Expander::new(Some(text!("linux.welcome.create")));
    create.add_css_class("sol-ink");
    create.set_halign(gtk::Align::Start);
    let setup = gtk::Box::new(gtk::Orientation::Vertical, 8);
    setup.set_margin_top(12);
    setup.set_halign(gtk::Align::Start);
    setup.append(&setup_button);
    setup.append(&setup_notice);
    setup.append(&setup_install);
    let another_label = gtk::Label::new(Some(text!("linux.welcome.another")));
    another_label.add_css_class("sol-faint");
    another_label.set_halign(gtk::Align::Start);
    another_label.set_xalign(0.0);
    setup.append(&another_label);
    let platforms = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    platforms.set_halign(gtk::Align::Start);
    for (url, label) in [
        (
            "https://solstone.app/install#macos",
            text!("linux.welcome.mac"),
        ),
        (
            "https://solstone.app/install#windows",
            text!("linux.welcome.windows"),
        ),
        (
            "https://solstone.app/install#linux",
            text!("linux.welcome.linux"),
        ),
    ] {
        let link = gtk::LinkButton::with_label(url, label);
        link.add_css_class("sol-link-btn");
        link.set_halign(gtk::Align::Start);
        platforms.append(&link);
    }
    setup.append(&platforms);
    create.set_child(Some(&setup));
    container.append(&create);

    // Unified responsive two-column Connect section (left: heading + instructions + inline guide;
    // right: pairing card + secondary create + Welcome-origin `let's start remembering`).
    let connect_columns = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    connect_columns.set_hexpand(true);
    connect_columns.set_halign(gtk::Align::Fill);

    let connect_left = gtk::Box::new(gtk::Orientation::Vertical, 12);
    connect_left.set_hexpand(true);
    connect_left.set_halign(gtk::Align::Fill);
    connect_left.set_valign(gtk::Align::Start);
    let connect_heading = gtk::Label::new(Some(text!("linux.welcome.connect")));
    connect_heading.add_css_class("sol-display");
    connect_heading.add_css_class("sol-greet");
    connect_heading.add_css_class("sol-ink");
    connect_heading.set_halign(gtk::Align::Start);
    connect_heading.set_xalign(0.0);
    crate::format::wrap_label(&connect_heading);
    let connect_instructions = crate::deck::note_label(Some(text!("linux.welcome.find")));
    connect_instructions.remove_css_class("sol-faint");
    connect_instructions.add_css_class("sol-ink");
    connect_left.append(&connect_heading);
    connect_left.append(&connect_instructions);
    connect_left.append(&help);

    let connect_card = gtk::Box::new(gtk::Orientation::Vertical, 12);
    connect_card.add_css_class("sol-connect-card");
    connect_card.set_hexpand(true);
    connect_card.set_halign(gtk::Align::Fill);
    connect_card.set_valign(gtk::Align::Start);

    connect_card.append(&start_box);
    let waiting = crate::deck::note_label(None);
    connect_card.append(&waiting);
    connect_card.append(&mark_container);
    #[cfg(feature = "spl2")]
    let replacement_note = {
        let note = gtk::Label::builder()
            .accessible_role(gtk::AccessibleRole::Status)
            .xalign(0.)
            .build();
        crate::format::wrap_label(&note);
        note.set_visible(false);
        connect_card.append(&note);
        let weak = note.downgrade();
        let ctrl = controller.clone();
        link_entry.connect_changed(move |field| {
            if let (Some(note), Ok(c)) = (weak.upgrade(), ctrl.try_borrow()) {
                let text = verified::replacement_note(&c, !field.text().trim().is_empty());
                note.set_text(text.unwrap_or_default());
                note.set_visible(text.is_some());
            }
        });
        note
    };
    #[cfg(feature = "spl2")]
    let verified = verified::Panel::new(&connect_card, &controller, &changed);
    connect_card.append(&local_connect_button);
    connect_card.append(&pairing_box);

    let connect_alt_actions = gtk::Box::new(gtk::Orientation::Vertical, 6);
    connect_alt_actions.set_margin_top(8);
    connect_alt_actions.set_halign(gtk::Align::Start);
    let connect_create_btn = crate::welcome::action_styled(
        text!("linux.welcome.create"),
        crate::welcome::Destination::Create,
        false,
    );
    connect_create_btn.set_halign(gtk::Align::Start);
    let connect_start_remembering = gtk::Button::with_label(text!("linux.welcome.begin"));
    connect_start_remembering.add_css_class("flat");
    connect_start_remembering.add_css_class("sol-welcome-link");
    connect_start_remembering.set_halign(gtk::Align::Start);
    connect_start_remembering.set_height_request(44);
    connect_start_remembering.connect_clicked(|_| crate::deck::begin_from_welcome_home());
    connect_alt_actions.append(&connect_create_btn);
    connect_alt_actions.append(&connect_start_remembering);
    connect_card.append(&connect_alt_actions);

    connect_columns.append(&connect_left);
    connect_columns.append(&connect_card);
    container.append(&connect_columns);
    scrolled.set_child(Some(&container));

    connect_open_journal(&open_button, Rc::clone(&controller), Rc::clone(&changed));

    {
        let ctrl = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        held_invite_retry.connect_clicked(move |_| {
            begin_retry_held_invite(Rc::clone(&ctrl), Rc::clone(&changed));
        });
    }
    {
        let ctrl = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        held_invite_discard.connect_clicked(move |_| {
            begin_discard_held_invite(Rc::clone(&ctrl), Rc::clone(&changed));
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        let link_entry = link_entry.clone();
        local_connect_button.connect_clicked(move |_| {
            let Some(owner) = ctrl.borrow().bus_owner.clone() else {
                return;
            };
            let Some((id, instance_id)) = ctrl.borrow_mut().start_connect_local_journal(&owner)
            else {
                return;
            };
            notify(&changed);
            let c_inner = Rc::clone(&ctrl);
            let changed = Rc::clone(&changed);
            let link_entry = link_entry.clone();
            glib::MainContext::default().spawn_local(async move {
                let res = crate::dbus_session::run_with_client(|client| {
                    let owner = owner.clone();
                    let instance_id = instance_id.clone();
                    async move {
                        let client = client.expect_owner(owner);
                        #[cfg(feature = "spl2")]
                        return client.verified_pairing("local", &instance_id, "").await;
                        #[cfg(not(feature = "spl2"))]
                        client.connect_local_journal(&instance_id).await
                    }
                })
                .await;
                c_inner.borrow_mut().apply_pairing_reply(id, &owner, res);
                // A link waiting in the field has nothing left to do.
                if c_inner.borrow().connected_from_offer {
                    link_entry.set_text("");
                }
                notify(&changed);
            });
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let link_entry = link_entry.clone();
        let submitted_link = Rc::clone(&submitted_link);
        let pairing_notice = pairing_notice.clone();
        let changed = Rc::clone(&changed);
        pair_button.connect_clicked(move |_| {
            if ctrl.borrow().pairing.is_some() {
                return;
            }
            let text = link_entry.text();
            match validate_pairing_link(&text) {
                Ok(valid_link) => {
                    pairing_notice.set_visible(false);
                    let owner = ctrl.borrow().bus_owner.clone();
                    if let Some(owner) = owner {
                        let id = ctrl
                            .borrow_mut()
                            .start_pairing(&owner, PairingCommand::Begin(valid_link.clone()));
                        *submitted_link.borrow_mut() = Some(text.clone());
                        notify(&changed);
                        let changed = Rc::clone(&changed);
                        let c_inner = Rc::clone(&ctrl);
                        glib::MainContext::default().spawn_local(async move {
                            let res = crate::dbus_session::run_with_client(|client| {
                                let owner = owner.clone();
                                let valid_link = valid_link.clone();
                                async move {
                                    let client = client.expect_owner(owner);
                                    #[cfg(feature = "spl2")]
                                    return client.verified_pairing("link", &valid_link, "").await;
                                    #[cfg(not(feature = "spl2"))]
                                    client.begin_pairing(&valid_link).await
                                }
                            })
                            .await;
                            c_inner.borrow_mut().apply_pairing_reply(id, &owner, res);
                            notify(&changed);
                        });
                    }
                }
                Err(err_key) => {
                    pairing_notice.set_text(err_key.as_str());
                    pairing_notice.set_visible(true);
                }
            }
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let presented = Rc::clone(&presented);
        let pairing_notice = pairing_notice.clone();
        let changed = Rc::clone(&changed);
        confirm_btn.connect_clicked(move |_| {
            let shown = presented.borrow().clone();
            if let Some(shown) = shown {
                let owner = shown.bus_owner.clone();
                let (id, command) = match ctrl.borrow_mut().answer_presented(&shown, true) {
                    Ok(request) => request,
                    Err(key) => {
                        pairing_notice.set_text(key.as_str());
                        pairing_notice.set_visible(true);
                        return;
                    }
                };
                let PairingCommand::Answer {
                    attempt_id: att_id,
                    pairing_id: pair_id,
                    ..
                } = command
                else {
                    return;
                };
                notify(&changed);
                let changed = Rc::clone(&changed);
                let c_inner = Rc::clone(&ctrl);
                glib::MainContext::default().spawn_local(async move {
                    let res = crate::dbus_session::run_with_client(|client| {
                        let owner = owner.clone();
                        let att_id = att_id.clone();
                        let pair_id = pair_id.clone();
                        async move {
                            client
                                .expect_owner(owner)
                                .answer_pairing(&att_id, &pair_id, true)
                                .await
                        }
                    })
                    .await;
                    c_inner.borrow_mut().apply_pairing_reply(id, &owner, res);
                    notify(&changed);
                });
            }
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let presented = Rc::clone(&presented);
        let pairing_notice = pairing_notice.clone();
        let changed = Rc::clone(&changed);
        reject_btn.connect_clicked(move |_| {
            let shown = presented.borrow().clone();
            if let Some(shown) = shown {
                let owner = shown.bus_owner.clone();
                let (id, command) = match ctrl.borrow_mut().answer_presented(&shown, false) {
                    Ok(request) => request,
                    Err(key) => {
                        pairing_notice.set_text(key.as_str());
                        pairing_notice.set_visible(true);
                        return;
                    }
                };
                let PairingCommand::Answer {
                    attempt_id: att_id,
                    pairing_id: pair_id,
                    ..
                } = command
                else {
                    return;
                };
                notify(&changed);
                let changed = Rc::clone(&changed);
                let c_inner = Rc::clone(&ctrl);
                glib::MainContext::default().spawn_local(async move {
                    let res = crate::dbus_session::run_with_client(|client| {
                        let owner = owner.clone();
                        let att_id = att_id.clone();
                        let pair_id = pair_id.clone();
                        async move {
                            client
                                .expect_owner(owner)
                                .answer_pairing(&att_id, &pair_id, false)
                                .await
                        }
                    })
                    .await;
                    c_inner.borrow_mut().apply_pairing_reply(id, &owner, res);
                    notify(&changed);
                });
            }
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let presented = Rc::clone(&presented);
        let pairing_notice = pairing_notice.clone();
        let changed = Rc::clone(&changed);
        cancel_btn.connect_clicked(move |_| {
            let shown = presented.borrow().clone();
            if let Some(shown) = shown {
                let owner = shown.bus_owner.clone();
                let (id, command) = match ctrl.borrow_mut().cancel_presented(&shown) {
                    Ok(request) => request,
                    Err(key) => {
                        pairing_notice.set_text(key.as_str());
                        pairing_notice.set_visible(true);
                        return;
                    }
                };
                let PairingCommand::Cancel(att_id) = command else {
                    return;
                };
                notify(&changed);
                let changed = Rc::clone(&changed);
                let c_inner = Rc::clone(&ctrl);
                glib::MainContext::default().spawn_local(async move {
                    let res = crate::dbus_session::run_with_client(|client| {
                        let owner = owner.clone();
                        let att_id = att_id.clone();
                        async move { client.expect_owner(owner).cancel_pairing(&att_id).await }
                    })
                    .await;
                    c_inner.borrow_mut().apply_pairing_reply(id, &owner, res);
                    notify(&changed);
                });
            }
        });
    }

    let clicked_link_entry = link_entry.clone();
    let journal_page = scrolled.downgrade();
    scrolled.connect_unmap(|_| SETUP_GOAL.set(None));

    let update = {
        let ctrl = Rc::clone(&controller);
        let presented = Rc::clone(&presented);
        Rc::new(move || {
            let c = ctrl.borrow();
            let journal_keys = map_journal_health(&c.document);
            let welcome_origin = crate::deck::is_welcome_connect();
            let start_snap = crate::deck::start_snapshot();
            let wide = crate::deck::window_width() >= 760;
            connect_columns.set_orientation(if wide {
                gtk::Orientation::Horizontal
            } else {
                gtk::Orientation::Vertical
            });
            welcome_wordmark.set_visible(welcome_origin);
            back_to_welcome.set_visible(welcome_origin);
            home.set_visible(!welcome_origin);

            let offer = c.offer_to_show();
            let can_setup = c.can_setup_local_journal();
            let can_create = can_setup || (offer.is_some() && c.pairing.is_none());
            let asking = crate::copy_map::attempt_pending(&c.document);
            let is_paired = c.document.durable == "confirmed";
            let confirming = asking || c.document.durable == "held" || offer.is_some();
            let banner = journal_banner_state(
                welcome_origin,
                is_paired,
                can_create,
                confirming,
                c.bus_owner.is_some(),
                journal_keys.status,
                start_snap.phase,
            );

            if let Some(k) = journal_keys.status
                && banner.show_status_and_detail
            {
                status_label.set_text(k.as_str());
                status_label.set_visible(true);
            } else {
                status_label.set_visible(false);
            }

            if let Some(k) = journal_keys.detail
                && banner.show_status_and_detail
            {
                detail_label.set_text(k.as_str());
                detail_label.set_visible(true);
            } else {
                detail_label.set_visible(false);
            }

            check_button.set_visible(banner.show_check_button);

            open_button
                .set_sensitive(c.browser_request.is_none() && c.held_invite_request.is_none());
            open_button.set_visible(journal_keys.action_open.is_some());

            let held_keys = map_held_invite(
                &c.document,
                c.held_invite_feedback,
                c.held_invite_request
                    .as_ref()
                    .map(|request| request.payload),
                c.browser_request.is_some(),
                c.bus_owner.is_some(),
            );
            held_invite_box.set_visible(held_keys.visible);
            if let Some(title) = held_keys.title {
                held_invite_title.set_text(title.as_str());
                held_invite_title.set_visible(true);
            } else {
                held_invite_title.set_visible(false);
            }
            if let Some(body) = held_keys.body {
                held_invite_body.set_text(body.as_str());
                held_invite_body.set_visible(true);
            } else {
                held_invite_body.set_visible(false);
            }
            if let Some(feedback) = held_keys.feedback {
                held_invite_feedback.set_text(feedback.as_str());
                if held_keys.body.is_some() {
                    held_invite_feedback.add_css_class("dim-label");
                } else {
                    held_invite_feedback.remove_css_class("dim-label");
                }
                held_invite_feedback.set_visible(true);
            } else {
                held_invite_feedback.set_visible(false);
            }
            held_invite_retry.set_label(held_keys.retry_label.as_str());
            held_invite_retry.set_sensitive(held_keys.retry_sensitive);
            held_invite_discard.set_label(held_keys.discard_label.as_str());
            held_invite_discard.set_sensitive(held_keys.discard_sensitive);

            // Unknown journals: rebuilt only when what they show changes, so a row
            // stays open across polls, and across another sighting coming or going.
            let unknown_rows = crate::copy_map::unknown_journal_rows(&c.document);
            let unknown_state = (
                unknown_rows.clone(),
                c.document.confirmed_mark.clone(),
                crate::copy_map::empty_mark_is_unavailable(&c.document),
            );
            if rendered_unknown_journals.borrow().as_ref() != Some(&unknown_state) {
                let mut rows = unknown_journal_rows.borrow_mut();
                let was_open: Vec<Option<String>> = rows
                    .iter()
                    .filter(|(_, expander, _)| expander.is_expanded())
                    .map(|(address, _, _)| address.clone())
                    .collect();
                while let Some(child) = unknown_journals_box.first_child() {
                    unknown_journals_box.remove(&child);
                }
                rows.clear();
                for row in &unknown_rows {
                    let your_journal = match c.document.confirmed_mark.clone() {
                        Some(mark) => crate::mark_card::create_mark_card_widget(mark),
                        None => crate::mark_card::create_empty_mark_widget(unknown_state.2),
                    };
                    let (expander, pair_again) = unknown_journal_row(row, &your_journal);
                    expander.set_expanded(was_open.contains(&row.address));
                    let link_entry = link_entry.clone();
                    pair_again.connect_clicked(move |_| {
                        link_entry.grab_focus();
                    });
                    unknown_journals_box.append(&expander);
                    rows.push((row.address.clone(), expander, pair_again));
                }
                *rendered_unknown_journals.borrow_mut() = Some(unknown_state);
            }
            unknown_journals_box.set_visible(!unknown_rows.is_empty());
            // The pairing row it goes to is hidden while a mark question is open.
            for (_, _, pair_again) in unknown_journal_rows.borrow().iter() {
                pair_again.set_visible(!crate::copy_map::attempt_pending(&c.document));
            }

            // Mark chip rendering
            // A journal found here only rules out creating a second one here.
            create.set_visible(can_create && !welcome_origin);
            connect_heading.set_visible(can_create || welcome_origin);
            connect_instructions.set_visible(!asking && (can_create || welcome_origin));
            setup_button.set_visible(can_setup);
            setup_button.set_sensitive(!setup_running.get());
            setup_button.set_label(if setup_running.get() {
                solstone_linux::copy::journal_setup_preparing()
            } else {
                solstone_linux::copy::journal_setup_action()
            });
            let notice = match setup_outcome.get() {
                Some(crate::journal_setup::Outcome::Opened) => {
                    solstone_linux::copy::journal_setup_in_browser()
                }
                Some(crate::journal_setup::Outcome::NotInstalled) => {
                    solstone_linux::copy::journal_setup_not_installed()
                }
                Some(crate::journal_setup::Outcome::SetupFailed) => {
                    solstone_linux::copy::journal_setup_failed()
                }
                Some(crate::journal_setup::Outcome::OpenFailed) => {
                    solstone_linux::copy::journal_setup_open_failed()
                }
                None => "",
            };
            setup_notice.set_text(notice);
            setup_notice.set_visible(can_setup && !notice.is_empty());
            setup_install.set_visible(
                can_setup
                    && setup_outcome.get() == Some(crate::journal_setup::Outcome::NotInstalled),
            );
            let mark = offer
                .map(|offer| offer.mark.clone())
                .or_else(|| crate::copy_map::mark_to_show(&c.document));
            let unavailable = crate::copy_map::empty_mark_is_unavailable(&c.document)
                && !(c.bus_owner.is_none() && c.local_pairing_absent);
            let heading = if offer.is_some() {
                Some(CopyKey::LocalJournalFound)
            } else if c.connected_from_offer {
                crate::copy_map::mark_heading_after_connect(&c.document)
            } else {
                crate::copy_map::mark_heading(&c.document)
            };
            local_connect_button.set_visible(offer.is_some());
            local_connect_button.set_sensitive(c.pairing.is_none());
            local_connect_button.set_label(
                if c.pairing.as_ref().is_some_and(|command| {
                    matches!(command.payload, PairingCommand::ConnectLocalJournal(_))
                }) {
                    CopyKey::LocalJournalConnecting
                } else {
                    CopyKey::LocalJournalConnect
                }
                .as_str(),
            );
            let mark_state = Some((mark.clone(), unavailable, heading));
            if *rendered_mark.borrow() != mark_state {
                while let Some(child) = mark_container.first_child() {
                    mark_container.remove(&child);
                }
                if let (Some(mark), Some(heading)) = (mark.clone(), heading) {
                    mark_container.append(&crate::mark_card::create_headed_mark_card_widget(
                        mark, heading,
                    ));
                } else if let Some(mark) = mark.clone() {
                    mark_container.append(&crate::mark_card::create_mark_card_widget(mark));
                } else {
                    mark_container.append(&crate::mark_card::create_empty_mark_widget(unavailable));
                }
                *rendered_mark.borrow_mut() = mark_state;
            }
            mark_container.set_visible(!can_setup || mark.is_some());

            // A later confirmation or status refresh must not erase a new link.
            let consumed = c.pairing_attempt_outcome.as_deref() == Some("confirmed");
            #[cfg(feature = "spl2")]
            let consumed = consumed || verified::consumed(&c);
            if consumed
                && let Some(used_link) = submitted_link.borrow_mut().take()
                && link_entry.text() == used_link
            {
                link_entry.set_text("");
            }

            let pairing_keys = map_pairing(&c.document, c.pairing_attempt_outcome.as_deref());
            let notice = c.browser_error.or(pairing_keys.title);
            pairing_notice.set_text(notice.map_or("", |key| key.as_str()));
            pairing_notice.set_visible(notice.is_some());
            question.set_visible(pairing_keys.secondary_title.is_some());
            question_detail.set_visible(pairing_keys.secondary_detail.is_some());
            pairing_detail.set_text(pairing_keys.detail.map_or("", |key| key.as_str()));
            pairing_detail.set_visible(pairing_keys.detail.is_some());
            // Nothing stands between the mark and the question it's asking about.
            waiting.set_visible(confirming);
            if confirming {
                let count = crate::deck::pairing_waiting(c.bus_owner.as_deref(), &c.document);
                let mut summary = count.label();
                if asking
                    && matches!(
                        count,
                        crate::welcome::Waiting::Count(1..)
                            | crate::welcome::Waiting::Uncounted
                            | crate::welcome::Waiting::ImportsOnly(_)
                    )
                {
                    summary.push('\n');
                    summary.push_str(text!("linux.welcome.confirm"));
                }
                waiting.set_text(&summary);
            }
            match banner.start_box {
                JournalStartBoxMode::Starting => {
                    start_box.set_visible(true);
                    start_heading.set_text(text!("linux.copy.starting"));
                    start_heading.remove_css_class("sol-attn");
                    start_heading.add_css_class("sol-ink");
                    start_detail.set_text(text!("linux.welcome.startingdetail"));
                    start_detail.set_visible(true);
                    start_diag.set_visible(false);
                    start_retry_btn.set_visible(false);
                }
                JournalStartBoxMode::Failed => {
                    start_box.set_visible(true);
                    start_heading.set_text(text!(
                        "linux.copy.couldntstartthesolstoneappcheckthedetailsth"
                    ));
                    start_heading.remove_css_class("sol-ink");
                    start_heading.add_css_class("sol-attn");
                    start_detail.set_visible(false);
                    if start_snap.detail.is_empty() {
                        start_diag.set_visible(false);
                    } else {
                        start_diag.set_text(&start_snap.detail);
                        start_diag.set_visible(true);
                    }
                    start_retry_btn.set_label(CopyKey::ActionRetry.as_str());
                    start_retry_btn.set_visible(true);
                }
                JournalStartBoxMode::IdleStopped => {
                    start_box.set_visible(true);
                    start_heading.set_text(crate::deck::start_disclosure().as_str());
                    start_heading.remove_css_class("sol-attn");
                    start_heading.add_css_class("sol-ink");
                    start_detail.set_visible(false);
                    start_diag.set_visible(false);
                    start_retry_btn.set_label(CopyKey::ActionStart.as_str());
                    start_retry_btn.set_visible(true);
                }
                JournalStartBoxMode::Hidden => {
                    start_box.set_visible(false);
                }
            }
            let show_connect_left = connect_left_visible(can_create, welcome_origin, asking);
            help.set_visible(show_connect_left);
            connect_left.set_visible(show_connect_left);
            paired_help.set_visible(!asking && !show_connect_left);
            let show_alt = show_connect_left && welcome_origin;
            connect_alt_actions.set_visible(show_alt);
            connect_create_btn.set_visible(show_alt);
            connect_start_remembering.set_visible(show_alt);
            // Initial navigation may precede construction of the deferred pages.
            // Consume the destination once, when the controls can actually receive focus.
            if (can_create || welcome_origin)
                && journal_page.upgrade().is_some_and(|page| page.is_mapped())
                && let Some(goal) = SETUP_GOAL.take()
            {
                use crate::welcome::Destination;
                let creating = matches!(goal, Destination::Create);
                create.set_expanded(creating);
                help.set_expanded(false);
                if creating && can_setup {
                    setup_button.grab_focus();
                } else if creating {
                    platforms.child_focus(gtk::DirectionType::TabForward);
                } else if offer.is_some() {
                    local_connect_button.grab_focus();
                } else {
                    link_entry.grab_focus();
                }
            }
            link_label.set_visible(!asking);
            link_entry.set_visible(!asking);
            pair_button.set_visible(!asking);

            held_box.set_visible(
                pairing_keys.confirm_action.is_some() || pairing_keys.reject_action.is_some(),
            );
            confirm_btn.set_visible(pairing_keys.confirm_action.is_some());
            reject_btn.set_visible(pairing_keys.reject_action.is_some());
            cancel_btn.set_visible(pairing_keys.cancel_action.is_some());
            let presentation = c.pairing_presentation();
            confirm_btn.set_label(
                if c.pairing.as_ref().is_some_and(|command| {
                    matches!(command.payload, PairingCommand::Answer { accept: true, .. })
                }) {
                    CopyKey::PairingConfirming
                } else {
                    CopyKey::PairingConfirm
                }
                .as_str(),
            );
            confirm_btn.set_sensitive(
                presentation
                    .as_ref()
                    .is_some_and(|shown| shown.mark.is_some()),
            );
            reject_btn.set_sensitive(presentation.is_some());
            cancel_btn.set_sensitive(presentation.is_some());
            pair_button.set_sensitive(
                c.pairing.is_none()
                    && c.bus_owner.is_some()
                    && c.document.view != solstone_linux::window_control::SessionView::Unknown,
            );
            pair_button.set_label(if c.pairing.is_some() {
                CopyKey::ActionPairing.as_str()
            } else {
                text!("linux.welcome.connectsubmit")
            });
            *presented.borrow_mut() = presentation;
            #[cfg(feature = "spl2")]
            {
                let note = verified::replacement_note(&c, !link_entry.text().trim().is_empty());
                replacement_note.set_text(note.unwrap_or_default());
                replacement_note.set_visible(note.is_some());
                if c.document.fault.as_deref() == Some("local-connect-failed")
                    && c.pairing.is_none()
                {
                    local_connect_button.set_label(text!("linux.copy.tryagain"));
                }
                let active = verified.update(&c);
                let asking = active && c.document.durable == "held";
                pairing_box.set_visible(!active);
                if active {
                    connect_left.set_visible(false);
                    connect_alt_actions.set_visible(false);
                }
                recover.set_visible(false);
                if asking {
                    mark_container.set_visible(false);
                    status_label.set_visible(false);
                    detail_label.set_visible(false);
                } else if let Some(reason) = verified::failure(&c) {
                    pairing_notice.set_text(reason);
                    pairing_notice.set_visible(true);
                    let ended = c.document.fault.as_deref() == Some("pairing-ended")
                        && c.document.durable == "unpaired";
                    pairing_detail.set_visible(ended);
                    if ended {
                        pairing_detail.set_text(text!("linux.pair.endedbody"));
                    }
                    if let Some(action) = verified::recovery(&c) {
                        recover.set_label(action);
                        recover.set_visible(true);
                        pair_button.set_visible(!link_entry.text().is_empty());
                    }
                }
                if c.document.durable == "unavailable" {
                    local_connect_button.set_sensitive(false);
                    link_entry.set_sensitive(false);
                } else {
                    link_entry.set_sensitive(true);
                }
                if matches!(c.document.durable.as_str(), "confirmed" | "unavailable")
                    && !verified::replaceable(&c)
                {
                    pair_button.set_sensitive(false);
                }
            }
        })
    };

    (scrolled, update, clicked_link_entry)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JournalStartBoxMode {
    Hidden,
    Starting,
    Failed,
    IdleStopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct JournalBannerState {
    show_status_and_detail: bool,
    show_check_button: bool,
    start_box: JournalStartBoxMode,
}

fn connect_left_visible(can_create: bool, welcome_origin: bool, asking: bool) -> bool {
    !asking && (can_create || welcome_origin)
}

fn journal_banner_state(
    welcome_origin: bool,
    is_paired: bool,
    can_create: bool,
    confirming: bool,
    bus_owner_present: bool,
    status_key: Option<CopyKey>,
    start_phase: crate::deck::ServiceStartPhase,
) -> JournalBannerState {
    use crate::deck::ServiceStartPhase;

    let service_unavailable = start_phase == ServiceStartPhase::Unavailable;
    let start_box = if confirming {
        JournalStartBoxMode::Hidden
    } else {
        match start_phase {
            ServiceStartPhase::Starting => JournalStartBoxMode::Starting,
            ServiceStartPhase::Answering if !bus_owner_present => JournalStartBoxMode::Starting,
            ServiceStartPhase::Failed => JournalStartBoxMode::Failed,
            ServiceStartPhase::Idle if !bus_owner_present => JournalStartBoxMode::IdleStopped,
            ServiceStartPhase::Idle
            | ServiceStartPhase::Answering
            | ServiceStartPhase::Unavailable => JournalStartBoxMode::Hidden,
        }
    };

    // Never suppress ServiceStartPhase::Unavailable — including on Welcome-origin Connect —
    // so an unreachable service always shows honest status, detail, and check/retry.
    let suppress_service_banner = !service_unavailable
        && status_key == Some(CopyKey::StatusUnavailable)
        && start_box != JournalStartBoxMode::Hidden;
    let suppress_unpaired_banner =
        (welcome_origin || can_create) && status_key == Some(CopyKey::JournalNotPaired);

    JournalBannerState {
        show_status_and_detail: !suppress_service_banner && !suppress_unpaired_banner,
        show_check_button: service_unavailable || (!welcome_origin && is_paired),
        start_box,
    }
}

fn split_exclusion_list(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn join_exclusion_list(items: &[String]) -> String {
    items.join("\n")
}

fn exclusion_text_view() -> gtk::TextView {
    let view = gtk::TextView::new();
    view.set_accepts_tab(false);
    view.set_wrap_mode(gtk::WrapMode::None);
    view
}

fn text_view_text(view: &gtk::TextView) -> String {
    let buffer = view.buffer();
    buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), false)
        .to_string()
}

fn set_text_view_text(view: &gtk::TextView, text: &str) {
    let buffer = view.buffer();
    let current = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
    if current.as_str() != text {
        buffer.set_text(text);
    }
}

fn activity_route_line(
    status: Option<&solstone_linux::window_control::RouteStatusModel>,
) -> String {
    fn label(value: Option<&str>) -> &str {
        match value {
            Some("available") => text!("linux.window.available"),
            None | Some("" | "unavailable") => text!("linux.copy.unavailable"),
            Some(other) => other,
        }
    }

    message!(
        "linux.window.foregroundtitleurlidle",
        "route" => label(status.and_then(|item| item.route.as_deref())),
        "foreground" => label(status.map(|item| item.foreground.as_str())),
        "title" => label(status.map(|item| item.title.as_str())),
        "url" => label(status.map(|item| item.url.as_str())),
        "idle" => label(status.map(|item| item.idle.as_str())),
    )
}

fn create_settings_page(
    controller: Rc<RefCell<Controller>>,
    changed: Changed,
) -> (gtk::ScrolledWindow, Rc<dyn Fn()>) {
    let rendering = Rc::new(Cell::new(false));
    let scrolled = gtk::ScrolledWindow::new();
    let container = gtk::Box::new(gtk::Orientation::Vertical, 16);
    container.set_margin_top(24);
    container.set_margin_bottom(24);
    container.set_margin_start(24);
    container.set_margin_end(24);

    let load_failed_label = gtk::Label::new(Some(CopyKey::SettingsLoadFailed.as_str()));
    load_failed_label.set_halign(gtk::Align::Start);
    let reload_button = gtk::Button::with_label(CopyKey::SettingsReload.as_str());
    reload_button.set_halign(gtk::Align::Start);

    let form_box = gtk::Box::new(gtk::Orientation::Vertical, 12);

    let cursor_switch = gtk::Switch::new();
    cursor_switch.set_halign(gtk::Align::Start);
    let cursor_label = gtk::Label::new(Some(CopyKey::SettingsCursor.as_str()));
    cursor_label.set_halign(gtk::Align::Start);

    let start_paused_switch = gtk::Switch::new();
    start_paused_switch.set_halign(gtk::Align::Start);
    let start_paused_label = gtk::Label::new(Some(CopyKey::SettingsStartPaused.as_str()));
    start_paused_label.set_halign(gtk::Align::Start);

    let segment_entry = gtk::Entry::new();
    let segment_help = gtk::Label::new(Some(CopyKey::SettingsSegmentHelp.as_str()));
    segment_help.set_halign(gtk::Align::Start);

    let activity_explain = gtk::Label::new(Some(CopyKey::SettingsActivityExplain.as_str()));
    activity_explain.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&activity_explain);
    let activity_source_switch = gtk::Switch::new();
    activity_source_switch.set_halign(gtk::Align::Start);
    let activity_source_label = gtk::Label::new(Some(CopyKey::SettingsActivitySource.as_str()));
    activity_source_label.set_halign(gtk::Align::Start);
    activity_source_label.set_mnemonic_widget(Some(&activity_source_switch));
    let activity_through_pause_switch = gtk::Switch::new();
    activity_through_pause_switch.set_halign(gtk::Align::Start);
    let activity_through_pause_label =
        gtk::Label::new(Some(CopyKey::SettingsActivityThroughPause.as_str()));
    activity_through_pause_label.set_halign(gtk::Align::Start);
    activity_through_pause_label.set_mnemonic_widget(Some(&activity_through_pause_switch));
    let activity_through_pause_help =
        gtk::Label::new(Some(CopyKey::SettingsActivityThroughPauseHelp.as_str()));
    activity_through_pause_help.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&activity_through_pause_help);
    let activity_titles_switch = gtk::Switch::new();
    activity_titles_switch.set_halign(gtk::Align::Start);
    let activity_titles_label = gtk::Label::new(Some(CopyKey::SettingsActivityTitles.as_str()));
    activity_titles_label.set_halign(gtk::Align::Start);
    activity_titles_label.set_mnemonic_widget(Some(&activity_titles_switch));
    let activity_urls_switch = gtk::Switch::new();
    activity_urls_switch.set_halign(gtk::Align::Start);
    let activity_urls_label = gtk::Label::new(Some(CopyKey::SettingsActivityUrls.as_str()));
    activity_urls_label.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&activity_urls_label);
    activity_urls_label.set_mnemonic_widget(Some(&activity_urls_switch));
    let activity_exclude_apps_entry = exclusion_text_view();
    let activity_exclude_apps_label =
        gtk::Label::new(Some(CopyKey::SettingsActivityExcludeApps.as_str()));
    activity_exclude_apps_label.set_halign(gtk::Align::Start);
    activity_exclude_apps_label.set_mnemonic_widget(Some(&activity_exclude_apps_entry));
    let activity_exclude_titles_entry = exclusion_text_view();
    let activity_exclude_titles_label =
        gtk::Label::new(Some(CopyKey::SettingsActivityExcludeTitles.as_str()));
    activity_exclude_titles_label.set_halign(gtk::Align::Start);
    activity_exclude_titles_label.set_mnemonic_widget(Some(&activity_exclude_titles_entry));
    let terminal_switch = gtk::Switch::new();
    terminal_switch.set_halign(gtk::Align::Start);
    let terminal_settings_label = gtk::Label::new(Some(CopyKey::SettingsTerminal.as_str()));
    terminal_settings_label.set_halign(gtk::Align::Start);
    terminal_settings_label.set_mnemonic_widget(Some(&terminal_switch));
    let terminal_help = gtk::Label::new(Some(CopyKey::SettingsTerminalHelp.as_str()));
    terminal_help.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&terminal_help);
    let desktop_capture_switch = gtk::Switch::new();
    desktop_capture_switch.set_halign(gtk::Align::Start);
    let desktop_capture_label = gtk::Label::new(Some(CopyKey::SettingsDesktopCapture.as_str()));
    desktop_capture_label.set_halign(gtk::Align::Start);
    desktop_capture_label.set_mnemonic_widget(Some(&desktop_capture_switch));
    let desktop_capture_help = gtk::Label::new(Some(CopyKey::SettingsDesktopCaptureHelp.as_str()));
    desktop_capture_help.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&desktop_capture_help);
    let activity_only_switch = gtk::Switch::new();
    activity_only_switch.set_halign(gtk::Align::Start);
    let activity_only_label = gtk::Label::new(Some(CopyKey::SettingsActivityOnly.as_str()));
    activity_only_label.set_halign(gtk::Align::Start);
    activity_only_label.set_mnemonic_widget(Some(&activity_only_switch));
    let activity_only_help = gtk::Label::new(Some(CopyKey::SettingsActivityOnlyHelp.as_str()));
    activity_only_help.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&activity_only_help);
    let activity_private_note =
        gtk::Label::new(Some(CopyKey::SettingsActivityPrivateWindowsNote.as_str()));
    activity_private_note.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&activity_private_note);
    let activity_route_label = gtk::Label::new(Some(CopyKey::SettingsActivityRoute.as_str()));
    activity_route_label.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&activity_route_label);

    let save_button = gtk::Button::with_label(CopyKey::SettingsSave.as_str());
    save_button.set_halign(gtk::Align::Start);

    let saved_banner = gtk::Label::new(Some(CopyKey::SettingsSaved.as_str()));
    saved_banner.set_halign(gtk::Align::Start);
    saved_banner.set_visible(false);

    let restart_needed_label = gtk::Label::new(Some(CopyKey::SettingsRestartNeeded.as_str()));
    restart_needed_label.set_halign(gtk::Align::Start);
    restart_needed_label.set_visible(false);

    let restart_detail_label = gtk::Label::new(Some(CopyKey::SettingsRestartDetail.as_str()));
    restart_detail_label.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&restart_detail_label);
    restart_detail_label.set_visible(false);

    let restart_button = gtk::Button::with_label(CopyKey::SettingsRestart.as_str());
    restart_button.set_halign(gtk::Align::Start);
    restart_button.set_visible(false);

    let error_label = gtk::Label::new(None);
    error_label.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&error_label);
    error_label.set_visible(false);
    let save_error_label = gtk::Label::new(None);
    save_error_label.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&save_error_label);
    save_error_label.set_visible(false);

    form_box.append(&cursor_label);
    form_box.append(&cursor_switch);
    form_box.append(&start_paused_label);
    form_box.append(&start_paused_switch);
    let segment_label = gtk::Label::new(Some(CopyKey::SettingsSegment.as_str()));
    segment_label.set_halign(gtk::Align::Start);
    segment_label.set_mnemonic_widget(Some(&segment_entry));
    cursor_label.set_mnemonic_widget(Some(&cursor_switch));
    start_paused_label.set_mnemonic_widget(Some(&start_paused_switch));
    form_box.append(&segment_label);
    form_box.append(&segment_entry);
    form_box.append(&segment_help);
    form_box.append(&activity_explain);
    form_box.append(&activity_source_label);
    form_box.append(&activity_source_switch);
    form_box.append(&activity_through_pause_label);
    form_box.append(&activity_through_pause_switch);
    form_box.append(&activity_through_pause_help);
    form_box.append(&activity_titles_label);
    form_box.append(&activity_titles_switch);
    form_box.append(&activity_urls_label);
    form_box.append(&activity_urls_switch);
    form_box.append(&activity_exclude_apps_label);
    form_box.append(&activity_exclude_apps_entry);
    form_box.append(&activity_exclude_titles_label);
    form_box.append(&activity_exclude_titles_entry);
    form_box.append(&terminal_settings_label);
    form_box.append(&terminal_switch);
    form_box.append(&terminal_help);
    form_box.append(&desktop_capture_label);
    form_box.append(&desktop_capture_switch);
    form_box.append(&desktop_capture_help);
    form_box.append(&activity_only_label);
    form_box.append(&activity_only_switch);
    form_box.append(&activity_only_help);
    form_box.append(&activity_private_note);
    form_box.append(&activity_route_label);
    form_box.append(&save_button);
    form_box.append(&saved_banner);
    form_box.append(&restart_needed_label);
    form_box.append(&error_label);

    container.append(&load_failed_label);
    container.append(&reload_button);
    container.append(&form_box);
    container.append(&restart_detail_label);
    container.append(&restart_button);
    container.append(&save_error_label);
    // The Obsidian flow lives on the shell's Obsidian page, not on this page.
    let (obsidian_section, update_obsidian) =
        create_obsidian_section(Rc::clone(&controller), Rc::clone(&changed));
    crate::deck::adopt_obsidian(&obsidian_section);
    scrolled.set_child(Some(&container));

    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        segment_entry.connect_changed(move |e| {
            if !rendering.get() {
                let mut state = ctrl.borrow_mut();
                state.settings_draft.segment = parse_integer(&e.text());
                state.settings_draft.segment_dirty = !state.document.saved_available
                    || state.settings_draft.segment
                        != Some(state.document.settings.segment_interval);
            }
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        cursor_switch.connect_state_set(move |_, state| {
            if !rendering.get() {
                let mut c = ctrl.borrow_mut();
                c.settings_draft.cursor = Some(state);
                c.settings_draft.cursor_dirty =
                    !c.document.saved_available || state != c.document.settings.draw_cursor;
            }
            glib::Propagation::Proceed
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        start_paused_switch.connect_state_set(move |_, state| {
            if !rendering.get() {
                let mut c = ctrl.borrow_mut();
                c.settings_draft.start_paused = Some(state);
                c.settings_draft.start_paused_dirty =
                    !c.document.saved_available || state != c.document.settings.start_paused;
            }
            glib::Propagation::Proceed
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        activity_source_switch.connect_state_set(move |_, state| {
            if !rendering.get() {
                let mut c = ctrl.borrow_mut();
                c.settings_draft.activity_source = Some(state);
                c.settings_draft.activity_source_dirty =
                    !c.document.saved_available || state != c.document.settings.activity_source;
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        activity_through_pause_switch.connect_state_set(move |_, state| {
            if !rendering.get() {
                let mut c = ctrl.borrow_mut();
                c.settings_draft.activity_through_pause = Some(state);
                c.settings_draft.activity_through_pause_dirty = !c.document.saved_available
                    || state != c.document.settings.activity_through_pause;
            }
            glib::Propagation::Proceed
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        activity_titles_switch.connect_state_set(move |_, state| {
            if !rendering.get() {
                let mut c = ctrl.borrow_mut();
                c.settings_draft.activity_titles = Some(state);
                c.settings_draft.activity_titles_dirty =
                    !c.document.saved_available || state != c.document.settings.activity_titles;
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        activity_urls_switch.connect_state_set(move |_, state| {
            if !rendering.get() {
                let mut c = ctrl.borrow_mut();
                c.settings_draft.activity_urls = Some(state);
                c.settings_draft.activity_urls_dirty =
                    !c.document.saved_available || state != c.document.settings.activity_urls;
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        terminal_switch.connect_state_set(move |switch, state| {
            if !rendering.get() {
                {
                    let mut c = ctrl.borrow_mut();
                    c.settings_draft.terminal = Some(state);
                    c.settings_draft.terminal_dirty =
                        !c.document.saved_available || state != c.document.settings.terminal;
                }
                if state {
                    offer_tmux_move(switch.clone(), Rc::clone(&ctrl), Rc::clone(&rendering));
                }
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        desktop_capture_switch.connect_state_set(move |_, state| {
            if !rendering.get() {
                let mut c = ctrl.borrow_mut();
                c.settings_draft.desktop_capture = Some(state);
                c.settings_draft.desktop_capture_dirty =
                    !c.document.saved_available || state != c.document.settings.desktop_capture;
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        activity_only_switch.connect_state_set(move |_, state| {
            if !rendering.get() {
                let mut c = ctrl.borrow_mut();
                c.settings_draft.activity_only = Some(state);
                c.settings_draft.activity_only_dirty =
                    !c.document.saved_available || state != c.document.settings.activity_only;
            }
            glib::Propagation::Proceed
        });
    }
    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        let apps_view = activity_exclude_apps_entry.clone();
        activity_exclude_apps_entry
            .buffer()
            .connect_changed(move |_| {
                if !rendering.get() {
                    let mut c = ctrl.borrow_mut();
                    let parsed = split_exclusion_list(&text_view_text(&apps_view));
                    c.settings_draft.activity_exclude_apps_dirty = !c.document.saved_available
                        || parsed != c.document.settings.activity_exclude_apps;
                    c.settings_draft.activity_exclude_apps = Some(parsed);
                }
            });
    }
    {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        let titles_view = activity_exclude_titles_entry.clone();
        activity_exclude_titles_entry
            .buffer()
            .connect_changed(move |_| {
                if !rendering.get() {
                    let mut c = ctrl.borrow_mut();
                    let parsed = split_exclusion_list(&text_view_text(&titles_view));
                    c.settings_draft.activity_exclude_titles_dirty = !c.document.saved_available
                        || parsed != c.document.settings.activity_exclude_titles;
                    c.settings_draft.activity_exclude_titles = Some(parsed);
                }
            });
    }

    let update: Rc<dyn Fn()> = {
        let ctrl = Rc::clone(&controller);
        let rendering = Rc::clone(&rendering);
        let save_button = save_button.clone();
        let load_failed_label = load_failed_label.clone();
        let reload_button = reload_button.clone();
        let form_box = form_box.clone();
        let cursor_switch = cursor_switch.clone();
        let start_paused_switch = start_paused_switch.clone();
        let segment_entry = segment_entry.clone();
        let activity_source_switch = activity_source_switch.clone();
        let activity_through_pause_switch = activity_through_pause_switch.clone();
        let activity_titles_switch = activity_titles_switch.clone();
        let activity_urls_switch = activity_urls_switch.clone();
        let activity_exclude_apps_entry = activity_exclude_apps_entry.clone();
        let activity_exclude_titles_entry = activity_exclude_titles_entry.clone();
        let activity_only_switch = activity_only_switch.clone();
        let terminal_switch = terminal_switch.clone();
        let desktop_capture_switch = desktop_capture_switch.clone();
        let activity_route_label = activity_route_label.clone();
        let cursor_switch_for_mode = cursor_switch.clone();
        let segment_entry_for_mode = segment_entry.clone();
        let saved_banner = saved_banner.clone();
        let restart_needed_label = restart_needed_label.clone();
        let restart_detail_label = restart_detail_label.clone();
        let restart_button = restart_button.clone();
        let save_error_label = save_error_label.clone();
        Rc::new(move || {
            let (
                keys,
                cursor_dirty,
                start_paused_dirty,
                segment_dirty,
                activity_source_dirty,
                activity_titles_dirty,
                activity_urls_dirty,
                activity_exclude_apps_dirty,
                activity_exclude_titles_dirty,
                activity_through_pause_dirty,
                activity_only_dirty,
                terminal_dirty,
                desktop_capture_dirty,
                saved_cursor,
                saved_start_paused,
                saved_segment,
                saved_activity_source,
                saved_activity_titles,
                saved_activity_urls,
                saved_exclude_apps,
                saved_exclude_titles,
                saved_activity_through_pause,
                saved_activity_only,
                saved_terminal,
                saved_desktop_capture,
                route_line,
                write_failed,
                write_uncertain,
                waiting_read,
                write_in_flight,
            ) = {
                let c = ctrl.borrow();
                let keys = map_settings_state(
                    c.document.saved_available,
                    &c.document.settings,
                    c.document.effective.as_ref(),
                    c.settings_draft.saved_verified && !c.settings_draft.is_dirty(),
                    c.service_owner_pid.is_some() && !c.settings_draft.is_dirty(),
                    c.settings_draft.saved_verified && c.restart_error.as_deref() == Some("failed"),
                    !c.settings_draft.saved_verified
                        && c.restart_error.as_deref() == Some("failed"),
                );
                (
                    keys,
                    c.settings_draft.cursor_dirty,
                    c.settings_draft.start_paused_dirty,
                    c.settings_draft.segment_dirty,
                    c.settings_draft.activity_source_dirty,
                    c.settings_draft.activity_titles_dirty,
                    c.settings_draft.activity_urls_dirty,
                    c.settings_draft.activity_exclude_apps_dirty,
                    c.settings_draft.activity_exclude_titles_dirty,
                    c.settings_draft.activity_through_pause_dirty,
                    c.settings_draft.activity_only_dirty,
                    c.settings_draft.terminal_dirty,
                    c.settings_draft.desktop_capture_dirty,
                    c.document.settings.draw_cursor,
                    c.document.settings.start_paused,
                    c.document.settings.segment_interval,
                    c.document.settings.activity_source,
                    c.document.settings.activity_titles,
                    c.document.settings.activity_urls,
                    c.document.settings.activity_exclude_apps.clone(),
                    c.document.settings.activity_exclude_titles.clone(),
                    c.document.settings.activity_through_pause,
                    c.document.settings.activity_only,
                    c.document.settings.terminal,
                    c.document.settings.desktop_capture,
                    activity_route_line(c.document.route_status.as_ref()),
                    c.settings_draft.write_failed,
                    c.settings_draft.write_uncertain,
                    c.settings_draft.waiting_confirming_read,
                    c.settings_draft.in_flight.is_some(),
                )
            };

            rendering.set(true);
            if keys.load_failed.is_some() {
                load_failed_label.set_visible(true);
                reload_button.set_visible(true);
                form_box.set_visible(false);
            } else {
                load_failed_label.set_visible(false);
                reload_button.set_visible(false);
                form_box.set_visible(true);

                // GTK must not replace a dirty or focused settings buffer
                if !cursor_dirty
                    && !cursor_switch.has_focus()
                    && cursor_switch.is_active() != saved_cursor
                {
                    cursor_switch.set_active(saved_cursor);
                }
                if !start_paused_dirty
                    && !start_paused_switch.has_focus()
                    && start_paused_switch.is_active() != saved_start_paused
                {
                    start_paused_switch.set_active(saved_start_paused);
                }
                if !segment_dirty
                    && !segment_entry
                        .state_flags()
                        .contains(gtk::StateFlags::FOCUS_WITHIN)
                    && segment_entry.text().as_str() != format_integer(saved_segment)
                {
                    segment_entry.set_text(&format_integer(saved_segment));
                }
                if !activity_source_dirty
                    && !activity_source_switch.has_focus()
                    && activity_source_switch.is_active() != saved_activity_source
                {
                    activity_source_switch.set_active(saved_activity_source);
                }
                if !activity_through_pause_dirty
                    && !activity_through_pause_switch.has_focus()
                    && activity_through_pause_switch.is_active() != saved_activity_through_pause
                {
                    activity_through_pause_switch.set_active(saved_activity_through_pause);
                }
                if !activity_titles_dirty
                    && !activity_titles_switch.has_focus()
                    && activity_titles_switch.is_active() != saved_activity_titles
                {
                    activity_titles_switch.set_active(saved_activity_titles);
                }
                if !activity_urls_dirty
                    && !activity_urls_switch.has_focus()
                    && activity_urls_switch.is_active() != saved_activity_urls
                {
                    activity_urls_switch.set_active(saved_activity_urls);
                }
                if !activity_exclude_apps_dirty
                    && !activity_exclude_apps_entry
                        .state_flags()
                        .contains(gtk::StateFlags::FOCUS_WITHIN)
                {
                    set_text_view_text(
                        &activity_exclude_apps_entry,
                        &join_exclusion_list(&saved_exclude_apps),
                    );
                }
                if !activity_exclude_titles_dirty
                    && !activity_exclude_titles_entry
                        .state_flags()
                        .contains(gtk::StateFlags::FOCUS_WITHIN)
                {
                    set_text_view_text(
                        &activity_exclude_titles_entry,
                        &join_exclusion_list(&saved_exclude_titles),
                    );
                }
                if !terminal_dirty
                    && !terminal_switch.has_focus()
                    && terminal_switch.is_active() != saved_terminal
                {
                    terminal_switch.set_active(saved_terminal);
                }
                if !desktop_capture_dirty
                    && !desktop_capture_switch.has_focus()
                    && desktop_capture_switch.is_active() != saved_desktop_capture
                {
                    desktop_capture_switch.set_active(saved_desktop_capture);
                }
                if !activity_only_dirty
                    && !activity_only_switch.has_focus()
                    && activity_only_switch.is_active() != saved_activity_only
                {
                    activity_only_switch.set_active(saved_activity_only);
                }
                let activity_only_selected = if activity_only_dirty {
                    activity_only_switch.state()
                } else {
                    saved_activity_only
                };
                cursor_switch_for_mode.set_sensitive(!activity_only_selected);
                segment_entry_for_mode.set_sensitive(!activity_only_selected);
                activity_route_label.set_text(&route_line);

                saved_banner.set_visible(keys.saved_banner.is_some());
                restart_needed_label.set_visible(keys.restart_needed.is_some());
                restart_detail_label.set_visible(keys.restart_detail.is_some());
                restart_button.set_visible(keys.restart_action.is_some());

                save_button.set_sensitive(!write_in_flight && (!waiting_read || write_uncertain));
                save_button.set_label(
                    if write_in_flight || (waiting_read && !write_uncertain) {
                        CopyKey::SettingsSaving
                    } else {
                        CopyKey::SettingsSave
                    }
                    .as_str(),
                );
            }
            {
                let c = ctrl.borrow();
                let recover = c.older_daemon && c.service_owner_pid.is_some();
                #[cfg(feature = "spl2")]
                let recover =
                    recover || (verified::needs_restart(&c) && c.service_owner_pid.is_some());
                restart_button
                    .set_visible(keys.restart_action.is_some() || recover || c.restart.is_some());
                restart_button.set_sensitive(
                    c.restart.is_none()
                        && c.service_owner_pid.is_some()
                        && !c.settings_draft.is_dirty(),
                );
                restart_button.set_label(
                    if c.restart.is_some() {
                        CopyKey::SettingsRestarting
                    } else {
                        CopyKey::SettingsRestart
                    }
                    .as_str(),
                );
                if let Some(key) = keys.restart_failed {
                    restart_detail_label.set_text(key.as_str());
                    restart_detail_label.set_visible(true);
                } else if c.restart_error.is_some() {
                    restart_detail_label.set_text(CopyKey::StatusStartUnavailable.as_str());
                    restart_detail_label.set_visible(true);
                } else if c.restart_verified
                    && !c.settings_draft.is_dirty()
                    && c.document.saved_available
                    && c.document.effective.as_ref() == Some(&c.document.settings)
                {
                    restart_detail_label.set_text(CopyKey::SettingsRestarted.as_str());
                    restart_detail_label.set_visible(true);
                } else {
                    restart_detail_label.set_text(CopyKey::SettingsRestartDetail.as_str());
                }
            }
            reload_button.set_visible(keys.load_failed.is_some() || write_uncertain);
            if write_failed {
                save_error_label.set_text(CopyKey::SettingsSaveIncomplete.as_str());
                save_error_label.set_visible(true);
            } else if write_uncertain || (waiting_read && keys.load_failed.is_some()) {
                save_error_label.set_text(CopyKey::SettingsSaveUnavailable.as_str());
                save_error_label.set_visible(true);
            } else {
                save_error_label.set_visible(false);
            }
            rendering.set(false);
            update_obsidian();
        })
    };

    {
        let ctrl = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        reload_button.connect_clicked(move |_| {
            let ctrl = Rc::clone(&ctrl);
            let changed = Rc::clone(&changed);
            glib::MainContext::default().spawn_local(async move {
                refresh_state(&ctrl).await;
                notify(&changed);
            });
        });
    }
    {
        let ctrl = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        restart_button
            .connect_clicked(move |_| begin_restart(Rc::clone(&ctrl), Rc::clone(&changed)));
    }

    {
        let ctrl = Rc::clone(&controller);
        let segment_entry = segment_entry.clone();
        let cursor_switch = cursor_switch.clone();
        let start_paused_switch = start_paused_switch.clone();
        let error_label = error_label.clone();
        let update_fn = Rc::clone(&update);
        save_button.connect_clicked(move |_| {
            if ctrl.borrow().settings_draft.in_flight.is_some() {
                return;
            }
            let segment_text = segment_entry.text();
            let res = {
                let c = ctrl.borrow();
                validate_settings_changes(&c.document.settings,
                    c.settings_draft.segment_dirty.then_some(segment_text.as_str()))
            };
            match res {
                Ok(mut settings) => {
                    error_label.set_visible(false);
                    let writes = ctrl.borrow().settings_draft.changed_writes();
                    if writes.is_empty() {
                        return;
                    }
                    settings.draw_cursor = cursor_switch.state();
                    settings.start_paused = start_paused_switch.state();
                    let owner = ctrl.borrow().bus_owner.clone();
                    if let Some(owner) = owner {
                        let id = ctrl.borrow_mut().start_settings_save(&owner, settings);
                        update_fn();
                        let c_inner = Rc::clone(&ctrl);
                        let upd = Rc::clone(&update_fn);
                        glib::MainContext::default().spawn_local(async move {
                            match crate::dbus_session::session_client().await {
                                Ok(client) => {
                                    let client = client.expect_owner(owner.clone());
                                    let mut write_res = SettingsWriteOutcome::Complete;
                                    for (field, value) in writes {
                                        match crate::dbus_session::note_result(
                                            &client,
                                            client.write_setting(field, &value).await,
                                        ) {
                                            Ok(res) => {
                                                match solstone_linux::window_control::decode_control_str(&res) {
                                                    Ok(model) if model.saved_available && model.view != solstone_linux::window_control::SessionView::Unknown => {
                                                        if matches!(model.fault.as_deref(), Some("invalid-setting" | "invalid-config"))
                                                            || !SettingsDraft::matches_writes(&model.settings, &[(field, value)]) {
                                                            write_res = SettingsWriteOutcome::Rejected;
                                                            break;
                                                        }
                                                    }
                                                    _ => {
                                                        write_res = SettingsWriteOutcome::Unknown;
                                                        break;
                                                    }
                                                }
                                            }
                                            Err(_) => {
                                                write_res = SettingsWriteOutcome::Unknown;
                                                break;
                                            }
                                        }
                                    }
                                    c_inner
                                        .borrow_mut()
                                        .apply_settings_write_reply(id, &owner, write_res);
                                    upd();
                                }
                                Err(_) => {
                                    c_inner.borrow_mut().apply_settings_write_reply(
                                        id,
                                        &owner,
                                        SettingsWriteOutcome::Unknown,
                                    );
                                    upd();
                                }
                            }
                        });
                    }
                }
                Err(err_key) => {
                    error_label.set_text(err_key.as_str());
                    error_label.set_visible(true);
                }
            }
        });
    }

    (scrolled, update)
}

/// Ask the running app to change the Obsidian source, and take its answer.
#[derive(Clone)]
enum ObsidianOp {
    TurnOn(String),
    TurnOff,
    TryAgain,
    Continue,
    Cancel,
}

async fn obsidian_request(op: ObsidianOp) -> Option<String> {
    let client = crate::dbus_session::session_client().await.ok()?;
    let result = match op {
        ObsidianOp::TurnOn(path) => client.obsidian_turn_on(&path).await,
        ObsidianOp::TurnOff => client.obsidian_turn_off().await,
        ObsidianOp::TryAgain => client.obsidian_try_again().await,
        ObsidianOp::Continue => client.obsidian_continue().await,
        ObsidianOp::Cancel => client.obsidian_cancel().await,
    };
    crate::dbus_session::note_result(&client, result).ok()
}

fn run_obsidian_op(controller: Rc<RefCell<Controller>>, changed: Changed, op: ObsidianOp) {
    {
        let mut c = controller.borrow_mut();
        if c.obsidian_busy {
            return;
        }
        c.obsidian_busy = true;
        c.obsidian_refusal = None;
    }
    notify(&changed);
    glib::MainContext::default().spawn_local(async move {
        let answer = obsidian_request(op).await;
        {
            let mut c = controller.borrow_mut();
            c.obsidian_busy = false;
            if let Some(doc) = answer
                .as_deref()
                .and_then(solstone_linux::obsidian::decode_document)
            {
                c.obsidian_refusal = doc.refusal;
                c.obsidian = Some(doc);
            }
        }
        notify(&changed);
    });
}

fn format_note_count(count: u64) -> String {
    format_integer(count.min(i64::MAX as u64) as i64)
}

/// A line in the Obsidian section, in the pane's width.
fn obsidian_line(text: Option<&str>) -> gtk::Label {
    let label = crate::deck::note_label(text);
    label.set_visible(true);
    label
}

/// Picks and shows the Obsidian source: found vaults or a chosen folder, the refusal
/// line, the warning before the first send, progress, status and turning it off.
/// It sits on the shell's Obsidian page, under the page's own name and breath.
fn create_obsidian_section(
    controller: Rc<RefCell<Controller>>,
    changed: Changed,
) -> (gtk::Box, Rc<dyn Fn()>) {
    let section = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let heading = crate::deck::section_label(solstone_linux::copy::obsidian_vault_label());
    heading.add_css_class("sol-rule");
    section.append(&heading);

    // Turning it on.
    let off_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let found_label = obsidian_line(Some(solstone_linux::copy::obsidian_found_label()));
    off_box.append(&found_label);
    let found_list = gtk::Box::new(gtk::Orientation::Vertical, 4);
    off_box.append(&found_list);
    let none_found = obsidian_line(Some(solstone_linux::copy::obsidian_none_found()));
    off_box.append(&none_found);
    let choose_button = help_button(solstone_linux::copy::obsidian_choose_folder());
    off_box.append(&choose_button);
    section.append(&off_box);

    // The warning before the first send.
    let warning_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let warning_heading = obsidian_line(Some(solstone_linux::copy::obsidian_warning_heading()));
    warning_heading.remove_css_class("sol-faint");
    warning_heading.add_css_class("sol-ink");
    warning_box.append(&warning_heading);
    let warning_detail = obsidian_line(None);
    warning_box.append(&warning_detail);
    let warning_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let continue_button = help_button(solstone_linux::copy::obsidian_continue());
    let cancel_button = help_button(solstone_linux::copy::obsidian_cancel());
    warning_actions.append(&continue_button);
    warning_actions.append(&cancel_button);
    warning_box.append(&warning_actions);
    section.append(&warning_box);

    // While it's on.
    let on_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let vault_label = obsidian_line(None);
    vault_label.remove_css_class("sol-faint");
    vault_label.add_css_class("sol-ink");
    on_box.append(&vault_label);
    let state_label = obsidian_line(None);
    on_box.append(&state_label);
    let detail_label = obsidian_line(None);
    on_box.append(&detail_label);
    let progress_label = obsidian_line(None);
    on_box.append(&progress_label);
    let last_checked_label = obsidian_line(None);
    on_box.append(&last_checked_label);
    let waiting_label = obsidian_line(None);
    on_box.append(&waiting_label);
    let not_on_device_label = obsidian_line(None);
    on_box.append(&not_on_device_label);
    let too_large_label = obsidian_line(None);
    on_box.append(&too_large_label);
    let turn_off_note = obsidian_line(Some(solstone_linux::copy::obsidian_turn_off_note()));
    on_box.append(&turn_off_note);
    let on_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let on_choose_button = help_button(solstone_linux::copy::obsidian_choose_folder());
    on_choose_button.set_visible(false);
    let on_try_again_button = help_button(text!("linux.copy.tryagain"));
    on_try_again_button.set_visible(false);
    let turn_off_button = help_button(solstone_linux::copy::obsidian_turn_off());
    on_actions.append(&on_choose_button);
    on_actions.append(&on_try_again_button);
    on_actions.append(&turn_off_button);
    on_box.append(&on_actions);
    section.append(&on_box);

    // Keep folder-pick refusals outside off_box so switching vaults from NeedsAttention
    // surfaces any refusal visibly.
    let refusal_label = obsidian_line(None);
    refusal_label.add_css_class("sol-attn");
    refusal_label.set_visible(false);
    section.append(&refusal_label);

    // The native chooser has to outlive this function, or it closes at once.
    let chooser: Rc<RefCell<Option<gtk::FileChooserNative>>> = Rc::new(RefCell::new(None));

    for picker_button in [&choose_button, &on_choose_button] {
        let controller = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        let chooser = Rc::clone(&chooser);
        picker_button.connect_clicked(move |button| {
            let dialog = gtk::FileChooserNative::new(
                Some(solstone_linux::copy::obsidian_chooser_title()),
                button.root().and_downcast::<gtk::Window>().as_ref(),
                gtk::FileChooserAction::SelectFolder,
                Some(solstone_linux::copy::obsidian_chooser_accept()),
                Some(solstone_linux::copy::obsidian_cancel()),
            );
            let controller = Rc::clone(&controller);
            let changed = Rc::clone(&changed);
            let chooser_for_close = Rc::clone(&chooser);
            dialog.connect_response(move |dialog, response| {
                if response == gtk::ResponseType::Accept
                    && let Some(path) = dialog.file().and_then(|file| file.path())
                {
                    if let Some(path) = path.to_str() {
                        run_obsidian_op(
                            Rc::clone(&controller),
                            Rc::clone(&changed),
                            ObsidianOp::TurnOn(path.to_owned()),
                        );
                    } else {
                        controller.borrow_mut().obsidian_refusal =
                            Some(solstone_linux::obsidian::Refusal::UnusableName);
                        notify(&changed);
                    }
                }
                dialog.destroy();
                chooser_for_close.borrow_mut().take();
            });
            dialog.show();
            *chooser.borrow_mut() = Some(dialog);
        });
    }
    {
        let controller = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        on_try_again_button.connect_clicked(move |_| {
            run_obsidian_op(
                Rc::clone(&controller),
                Rc::clone(&changed),
                ObsidianOp::TryAgain,
            );
        });
    }
    {
        let controller = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        continue_button.connect_clicked(move |_| {
            run_obsidian_op(
                Rc::clone(&controller),
                Rc::clone(&changed),
                ObsidianOp::Continue,
            );
        });
    }
    {
        let controller = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        cancel_button.connect_clicked(move |_| {
            run_obsidian_op(
                Rc::clone(&controller),
                Rc::clone(&changed),
                ObsidianOp::Cancel,
            );
        });
    }
    {
        let controller = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        turn_off_button.connect_clicked(move |_| {
            run_obsidian_op(
                Rc::clone(&controller),
                Rc::clone(&changed),
                ObsidianOp::TurnOff,
            );
        });
    }

    let shown_vaults: Rc<RefCell<Vec<solstone_linux::obsidian::FoundVault>>> =
        Rc::new(RefCell::new(Vec::new()));
    let section_ref = section.clone();
    let update = {
        let controller = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        let found_list = found_list.clone();
        Rc::new(move || {
            let (doc, found, busy, refusal) = {
                let c = controller.borrow();
                (
                    c.obsidian.clone(),
                    c.obsidian_found.clone(),
                    c.obsidian_busy,
                    c.obsidian_refusal,
                )
            };
            let Some(doc) = doc else {
                section_ref.set_visible(false);
                return;
            };
            section_ref.set_visible(true);
            let status = doc.status;
            use solstone_linux::obsidian::State;

            if *shown_vaults.borrow() != found {
                while let Some(child) = found_list.first_child() {
                    found_list.remove(&child);
                }
                for vault in &found {
                    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                    row.add_css_class("sol-row");
                    let name = gtk::Label::new(Some(&vault.name));
                    name.add_css_class("sol-ink");
                    name.set_halign(gtk::Align::Start);
                    name.set_xalign(0.0);
                    name.set_hexpand(true);
                    crate::format::wrap_label(&name);
                    let use_button = help_button(solstone_linux::copy::obsidian_use_this());
                    use_button.set_valign(gtk::Align::Center);
                    let controller = Rc::clone(&controller);
                    let changed = Rc::clone(&changed);
                    let path = vault.path.clone();
                    use_button.connect_clicked(move |_| {
                        run_obsidian_op(
                            Rc::clone(&controller),
                            Rc::clone(&changed),
                            ObsidianOp::TurnOn(path.clone()),
                        );
                    });
                    row.append(&name);
                    row.append(&use_button);
                    found_list.append(&row);
                }
                *shown_vaults.borrow_mut() = found.clone();
            }

            off_box.set_visible(status.state == State::Off);
            found_label.set_visible(!found.is_empty());
            found_list.set_visible(!found.is_empty());
            none_found.set_visible(found.is_empty());
            choose_button.set_sensitive(!busy);
            found_list.set_sensitive(!busy);
            match refusal {
                Some(refusal) => {
                    refusal_label.set_text(map_obsidian_refusal(refusal));
                    refusal_label.set_visible(true);
                }
                None => refusal_label.set_visible(false),
            }

            warning_box.set_visible(status.state == State::Confirm);
            if let Some(warning) = &status.warning {
                let date = warning.last_synced_at.as_deref().and_then(format_date);
                warning_detail.set_text(&solstone_linux::copy::obsidian_warning_detail(
                    &warning.vault,
                    warning.device.as_deref(),
                    date.as_deref(),
                ));
            }
            continue_button.set_sensitive(!busy);
            cancel_button.set_sensitive(!busy);

            on_box.set_visible(status.state != State::Off && status.state != State::Confirm);
            let lines = map_obsidian(&status);
            state_label.set_text(lines.state.unwrap_or_default());
            // The page's verdict above already names on, paused and needs attention.
            state_label.set_visible(
                lines.state.is_some()
                    && !matches!(
                        status.state,
                        State::On | State::Paused | State::NeedsAttention
                    ),
            );
            detail_label.set_text(lines.detail.unwrap_or_default());
            detail_label.set_visible(lines.detail.is_some());
            // The section's heading already says `vault`.
            if let Some(vault) = &status.vault {
                vault_label.set_text(vault);
            }
            match status.first_sync {
                Some(sync) => {
                    progress_label.set_text(&solstone_linux::copy::obsidian_progress(
                        &format_note_count(sync.sent),
                        &format_note_count(sync.found),
                        sync.found,
                    ));
                    progress_label.set_visible(true);
                }
                None => progress_label.set_visible(false),
            }
            match status.last_checked_ms {
                Some(ms) => {
                    let when = solstone_linux::shell_model::format_relative_millis(ms);
                    last_checked_label.set_text(&format!(
                        "{}: {}",
                        solstone_linux::copy::obsidian_last_checked(),
                        when
                    ));
                    last_checked_label.set_visible(!when.is_empty());
                }
                None => last_checked_label.set_visible(false),
            }
            waiting_label.set_text(&solstone_linux::copy::obsidian_waiting(&format_note_count(
                status.waiting,
            )));
            waiting_label.set_visible(status.waiting > 0);
            not_on_device_label.set_text(&format!(
                "{}: {}",
                solstone_linux::copy::obsidian_not_on_device(),
                format_note_count(status.not_on_device)
            ));
            not_on_device_label.set_visible(status.not_on_device > 0);
            too_large_label.set_text(&format!(
                "{}: {}",
                solstone_linux::copy::obsidian_too_large(),
                format_note_count(status.too_large)
            ));
            too_large_label.set_visible(status.too_large > 0);
            let show_choose_on_attention = status.state == State::NeedsAttention
                && matches!(
                    status.attention,
                    Some(
                        solstone_linux::obsidian::Attention::VaultUnreadable
                            | solstone_linux::obsidian::Attention::PartUnreadable
                    )
                );
            on_choose_button.set_visible(show_choose_on_attention);
            on_choose_button.set_sensitive(!busy);
            on_try_again_button.set_visible(status.state == State::NeedsAttention);
            on_try_again_button.set_sensitive(!busy);
            turn_off_button.set_sensitive(!busy);
        }) as Rc<dyn Fn()>
    };

    (section, update)
}

/// A line of help text in the shell's ink.
fn help_line(text: Option<&str>) -> gtk::Label {
    let label = gtk::Label::new(text);
    label.add_css_class("sol-ink");
    label.set_halign(gtk::Align::Start);
    label.set_xalign(0.0);
    crate::format::wrap_label(&label);
    label
}

/// A status line that takes no room until it has something to say.
fn help_status_line() -> gtk::Label {
    let label = help_line(None);
    label.set_visible(false);
    label.connect_label_notify(|label| label.set_visible(!label.label().is_empty()));
    label
}

/// Buttons side by side, on a second line where the window is too narrow for one. In a
/// plain row they set the page's narrowest width and push the rest of it off screen.
pub(crate) struct ButtonRow(gtk::FlowBox);

impl ButtonRow {
    pub(crate) fn new() -> Self {
        let row = gtk::FlowBox::builder()
            .accessible_role(gtk::AccessibleRole::Group)
            .build();
        row.add_css_class("sol-button-row");
        row.set_selection_mode(gtk::SelectionMode::None);
        row.set_halign(gtk::Align::Start);
        row.set_column_spacing(8);
        row.set_row_spacing(8);
        Self(row)
    }

    pub(crate) fn append(&self, button: &gtk::Button) {
        let child = gtk::FlowBoxChild::builder()
            .accessible_role(gtk::AccessibleRole::Presentation)
            .focusable(false)
            .child(button)
            .build();
        // The keyboard gets stuck at a child that is enabled while its button isn't, and a
        // hidden button would leave a gap.
        for property in ["sensitive", "visible"] {
            button
                .bind_property(property, &child, property)
                .sync_create()
                .build();
        }
        self.0.insert(&child, -1);
    }
}

impl std::ops::Deref for ButtonRow {
    type Target = gtk::FlowBox;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// One of the shell's pill buttons.
fn help_button(text: &str) -> gtk::Button {
    let button = gtk::Button::with_label(text);
    button.add_css_class("sol-action");
    button.set_halign(gtk::Align::Start);
    button
}

/// The help page, on the same card as `this computer`, and its quit row. The quit
/// row shows only while no panel menu carries `quit solstone`.
fn create_help_page(
    controller: Rc<RefCell<Controller>>,
    parent_window: &gtk::ApplicationWindow,
) -> (gtk::ScrolledWindow, gtk::Box) {
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.add_css_class("sol-page");
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let container = gtk::Box::new(gtk::Orientation::Vertical, 8);

    let title = gtk::Label::new(Some(text!("linux.window.help")));
    title.add_css_class("sol-name");
    title.add_css_class("sol-display");
    title.add_css_class("sol-ink");
    title.set_halign(gtk::Align::Start);

    let heading = crate::deck::section_label(CopyKey::HelpHeading.as_str());
    heading.add_css_class("sol-rule");
    let intro = help_line(Some(CopyKey::HelpIntro.as_str()));

    let open_button = help_button(CopyKey::HelpOpen.as_str());
    let help_error = help_status_line();
    {
        let help_error = help_error.clone();
        open_button.connect_clicked(move |button| {
            let button = button.clone();
            let help_error = help_error.clone();
            button.set_sensitive(false);
            glib::MainContext::default().spawn_local(async move {
                let result = tokio::time::timeout(
                    Duration::from_secs(10),
                    gio::AppInfo::launch_default_for_uri_future(
                        solstone_linux::support::HELP_URL,
                        None::<&gio::AppLaunchContext>,
                    ),
                )
                .await;
                help_error.set_text(if matches!(result, Ok(Ok(()))) {
                    ""
                } else {
                    CopyKey::HelpLinkFailed.as_str()
                });
                button.set_sensitive(true);
            });
        });
    }
    let report_button = help_button(CopyKey::HelpReport.as_str());
    {
        let help_error = help_error.clone();
        let controller = Rc::clone(&controller);
        report_button.connect_clicked(move |button| {
            let button = button.clone();
            let help_error = help_error.clone();
            // The same status word the tray used to put in the draft.
            let capture = controller.borrow().document.capture.clone();
            button.set_sensitive(false);
            glib::MainContext::default().spawn_local(async move {
                let url = gio::spawn_blocking(move || {
                    let loaded = solstone_linux::config::load_config(
                        solstone_linux::config::ConfigPaths::default(),
                    );
                    let about = solstone_linux::about::AboutBlock::snapshot(
                        &loaded.config,
                        &solstone_linux::about::host_facts(),
                        solstone_linux::about::now(),
                    );
                    solstone_linux::support::report_url(&capture, &about)
                })
                .await;
                let opened = match url {
                    Ok(url) => matches!(
                        tokio::time::timeout(
                            Duration::from_secs(10),
                            gio::AppInfo::launch_default_for_uri_future(
                                &url,
                                None::<&gio::AppLaunchContext>,
                            ),
                        )
                        .await,
                        Ok(Ok(()))
                    ),
                    Err(_) => false,
                };
                help_error.set_text(if opened {
                    ""
                } else {
                    CopyKey::HelpLinkFailed.as_str()
                });
                button.set_sensitive(true);
            });
        });
    }
    let email_button = help_button(CopyKey::HelpEmail.as_str());
    {
        let help_error = help_error.clone();
        email_button.connect_clicked(move |button| {
            let button = button.clone();
            let help_error = help_error.clone();
            button.set_sensitive(false);
            glib::MainContext::default().spawn_local(async move {
                let result = tokio::time::timeout(
                    Duration::from_secs(10),
                    gio::AppInfo::launch_default_for_uri_future(
                        "mailto:support@solstone.app",
                        None::<&gio::AppLaunchContext>,
                    ),
                )
                .await;
                help_error.set_text(if matches!(result, Ok(Ok(()))) {
                    ""
                } else {
                    CopyKey::HelpLinkFailed.as_str()
                });
                button.set_sensitive(true);
            });
        });
    }

    let logs_title = crate::deck::section_label(CopyKey::LogsTitle.as_str());
    logs_title.add_css_class("sol-rule");
    let logs_intro = help_line(Some(CopyKey::LogsIntro.as_str()));

    let read_logs_btn = help_button(CopyKey::LogsRead.as_str());

    let logs_view = gtk::TextView::new();
    logs_view.add_css_class("sol-log");
    logs_view.set_editable(false);
    logs_view.set_wrap_mode(gtk::WrapMode::WordChar);
    logs_view.set_left_margin(12);
    logs_view.set_right_margin(12);
    logs_view.set_top_margin(10);
    logs_view.set_bottom_margin(10);
    let logs_scrolled = gtk::ScrolledWindow::new();
    logs_scrolled.add_css_class("sol-log");
    logs_scrolled.set_overflow(gtk::Overflow::Hidden);
    logs_scrolled.set_min_content_height(140);
    logs_scrolled.set_child(Some(&logs_view));

    let save_logs_btn = help_button(CopyKey::LogsSave.as_str());

    let log_status = help_status_line();
    let busy = Rc::new(Cell::new(false));
    let chooser = Rc::new(RefCell::new(None::<gtk::FileChooserNative>));
    save_logs_btn.set_sensitive(false);
    let save_help = crate::deck::note_label(Some(CopyKey::LogsSaveHelp.as_str()));
    save_help.set_max_width_chars(-1);

    // Linux with no panel menu has nowhere else for about and quit.
    let about_title = crate::deck::section_label(solstone_linux::copy::about_heading());
    about_title.add_css_class("sol-rule");
    let (version_row, version) = crate::deck::fact_row(CopyKey::StatusVersion.as_str());
    version.set_text(env!("CARGO_PKG_VERSION"));
    let made_by = crate::deck::note_label(Some(solstone_linux::copy::about_made_by()));
    let quit_row = gtk::Box::new(gtk::Orientation::Vertical, 8);
    quit_row.set_margin_top(8);
    let quit_button = help_button(solstone_linux::copy::quit());
    let quit_error = help_status_line();
    quit_row.append(&quit_button);
    quit_row.append(&quit_error);
    {
        let window = parent_window.clone();
        let quit_error = quit_error.clone();
        quit_button.connect_clicked(move |button| {
            let button = button.clone();
            let window = window.clone();
            let quit_error = quit_error.clone();
            button.set_sensitive(false);
            quit_error.set_text("");
            glib::MainContext::default().spawn_local(async move {
                // Stops the user service and leaves the start at login choice alone.
                // The window exits only once the stop is done.
                let stopped = gio::spawn_blocking(|| {
                    solstone_linux::service::stop_for_window(&solstone_linux::cli::SystemRunner)
                })
                .await;
                if matches!(stopped, Ok(Ok(()))) {
                    match window.application() {
                        Some(app) => app.quit(),
                        None => window.close(),
                    }
                } else {
                    quit_error.set_text(solstone_linux::copy::quit_failed());
                    button.set_sensitive(true);
                }
            });
        });
    }

    let help_buttons = ButtonRow::new();
    for key in solstone_linux::copy::help_action_keys() {
        let button = match key {
            CopyKey::HelpOpen => &open_button,
            CopyKey::HelpReport => &report_button,
            CopyKey::HelpEmail => &email_button,
            _ => continue,
        };
        help_buttons.append(button);
    }

    container.append(&title);
    container.append(&heading);
    container.append(&intro);
    container.append(&*help_buttons);
    container.append(&help_error);
    container.append(&logs_title);
    container.append(&logs_intro);
    container.append(&read_logs_btn);
    container.append(&logs_scrolled);
    container.append(&log_status);
    container.append(&save_logs_btn);
    container.append(&save_help);
    container.append(&about_title);
    container.append(&version_row);
    container.append(&made_by);
    container.append(&quit_row);
    scrolled.set_child(Some(&container));

    {
        let ctrl = Rc::clone(&controller);
        let logs_view = logs_view.clone();
        let busy = Rc::clone(&busy);
        let save_button = save_logs_btn.clone();
        let status = log_status.clone();
        read_logs_btn.connect_clicked(move |button| {
            if busy.replace(true) {
                return;
            }
            button.set_sensitive(false);
            save_button.set_sensitive(false);
            status.set_text(CopyKey::LogsReading.as_str());

            let ctrl = Rc::clone(&ctrl);
            let logs_view = logs_view.clone();
            let busy = Rc::clone(&busy);
            let read_button = button.clone();
            let save_button = save_button.clone();
            let status = status.clone();
            glib::MainContext::default().spawn_local(async move {
                let frozen = gio::spawn_blocking(collect_recent_logs).await.unwrap_or(
                    crate::logs::FrozenLog {
                        content: String::new(),
                        outcome: crate::logs::LogOutcome::Failed,
                    },
                );
                let key = match frozen.outcome {
                    crate::logs::LogOutcome::Complete => CopyKey::LogsReady,
                    crate::logs::LogOutcome::Partial => CopyKey::LogsPartial,
                    crate::logs::LogOutcome::Empty => CopyKey::LogsEmpty,
                    crate::logs::LogOutcome::Missing => CopyKey::LogsMissing,
                    crate::logs::LogOutcome::Unreadable => CopyKey::LogsUnreadable,
                    crate::logs::LogOutcome::Failed => CopyKey::LogsReadFailed,
                };
                status.set_text(key.as_str());
                if !matches!(
                    frozen.outcome,
                    crate::logs::LogOutcome::Failed
                        | crate::logs::LogOutcome::Missing
                        | crate::logs::LogOutcome::Unreadable
                ) {
                    logs_view.buffer().set_text(&frozen.content);
                    ctrl.borrow_mut().logs.frozen = Some(frozen);
                }
                save_button.set_sensitive(
                    ctrl.borrow()
                        .logs
                        .frozen
                        .as_ref()
                        .is_some_and(|preview| !preview.content.is_empty()),
                );
                read_button.set_sensitive(true);
                busy.set(false);
            });
        });
    }

    {
        let ctrl = Rc::clone(&controller);
        let parent = parent_window.clone();
        let busy = Rc::clone(&busy);
        let chooser = Rc::clone(&chooser);
        let read_button = read_logs_btn.clone();
        let status = log_status.clone();
        save_logs_btn.connect_clicked(move |button| {
            if busy.get() {
                return;
            }
            let Some(frozen) = ctrl.borrow().logs.frozen.clone() else {
                return;
            };
            busy.set(true);
            button.set_sensitive(false);
            read_button.set_sensitive(false);
            let dialog = gtk::FileChooserNative::new(
                Some(CopyKey::LogsSave.as_str()),
                Some(&parent),
                gtk::FileChooserAction::Save,
                None,
                None,
            );
            dialog.set_current_name(CopyKey::LogsFilename.as_str());
            let busy = Rc::clone(&busy);
            let read_button = read_button.clone();
            let save_button = button.clone();
            let status = status.clone();
            *chooser.borrow_mut() = Some(dialog.clone());
            let chooser = Rc::downgrade(&chooser);
            dialog.connect_response(move |dialog, response| {
                let _retained = chooser.upgrade().and_then(|slot| slot.borrow_mut().take());
                dialog.hide();
                if response != gtk::ResponseType::Accept {
                    busy.set(false);
                    read_button.set_sensitive(true);
                    save_button.set_sensitive(true);
                    return;
                }
                let Some(path) = dialog.file().and_then(|file| file.path()) else {
                    status.set_text(CopyKey::LogsSaveFailed.as_str());
                    busy.set(false);
                    read_button.set_sensitive(true);
                    save_button.set_sensitive(true);
                    return;
                };
                status.set_text(CopyKey::LogsSaving.as_str());
                let frozen = frozen.clone();
                let busy = Rc::clone(&busy);
                let read_button = read_button.clone();
                let save_button = save_button.clone();
                let status = status.clone();
                glib::MainContext::default().spawn_local(async move {
                    let result = gio::spawn_blocking(move || save_frozen_log(&frozen, &path)).await;
                    status.set_text(
                        if matches!(result, Ok(Ok(()))) {
                            CopyKey::LogsSaved
                        } else {
                            CopyKey::LogsSaveFailed
                        }
                        .as_str(),
                    );
                    busy.set(false);
                    read_button.set_sensitive(true);
                    save_button.set_sensitive(true);
                });
            });
            dialog.show();
        });
    }

    (scrolled, quit_row)
}

/// A solstone tmux app on this computer moves in only with the owner's agreement,
/// so the switch goes back until the app has finished moving it.
fn offer_tmux_move(switch: gtk::Switch, ctrl: Rc<RefCell<Controller>>, rendering: Rc<Cell<bool>>) {
    glib::spawn_future_local(async move {
        let needed = gio::spawn_blocking(solstone_linux::terminal::control::window_move_needed)
            .await
            .unwrap_or(false);
        if !needed {
            return;
        }
        {
            let mut c = ctrl.borrow_mut();
            c.settings_draft.terminal = None;
            c.settings_draft.terminal_dirty = false;
        }
        rendering.set(true);
        switch.set_active(false);
        rendering.set(false);
        let parent = switch.root().and_downcast::<gtk::Window>();
        let dialog = gtk::MessageDialog::builder()
            .modal(true)
            .message_type(gtk::MessageType::Question)
            .text(CopyKey::SettingsMoveTmuxTitle.as_str())
            .secondary_text(CopyKey::SettingsMoveTmuxBody.as_str())
            .build();
        dialog.set_transient_for(parent.as_ref());
        dialog.add_button(
            CopyKey::SettingsMoveTmuxCancel.as_str(),
            gtk::ResponseType::Cancel,
        );
        dialog.add_button(
            CopyKey::SettingsMoveTmuxConfirm.as_str(),
            gtk::ResponseType::Accept,
        );
        dialog.connect_response(move |dialog, response| {
            dialog.close();
            if response == gtk::ResponseType::Accept {
                glib::spawn_future_local(async {
                    let refused =
                        gio::spawn_blocking(solstone_linux::terminal::control::window_request_move)
                            .await
                            .unwrap_or(None);
                    if let Some(line) = refused {
                        let notice = gtk::MessageDialog::builder()
                            .modal(true)
                            .message_type(gtk::MessageType::Warning)
                            .buttons(gtk::ButtonsType::Close)
                            .text(line)
                            .build();
                        notice.connect_response(|notice, _| notice.close());
                        notice.present();
                    }
                });
            }
        });
        dialog.present();
    });
}

/// Today's notice for a link the app doesn't take.
fn show_invalid_link(window: &gtk::ApplicationWindow) {
    let notice = gtk::MessageDialog::builder()
        .transient_for(window)
        .modal(true)
        .message_type(gtk::MessageType::Warning)
        .text(solstone_linux::copy::journal_link_invalid_title())
        .secondary_text(solstone_linux::copy::journal_link_invalid_body())
        .build();
    notice.add_button(text!("linux.window.close"), gtk::ResponseType::Close);
    notice.connect_response(|dialog, _| dialog.close());
    notice.present();
}

#[cfg(test)]
mod tests {
    use super::{
        JournalBannerState, JournalStartBoxMode, ObsidianVaultAction, apply_absent_owner_state,
        connect_left_visible, join_exclusion_list, journal_banner_state, should_abort_daemon_rpc,
        should_query_service_pid, should_scan_obsidian_vaults, split_exclusion_list,
    };
    use crate::controller::{Controller, ServicePidCache};
    use crate::deck::ServiceStartPhase;
    use solstone_linux::copy::CopyKey;
    use solstone_linux::dbus_client::ControlClientError;
    use std::time::{Duration, Instant};

    #[test]
    fn activity_route_uses_localized_availability_and_keeps_route_and_unknown_values() {
        use solstone_i18n::{message, text};
        use solstone_linux::window_control::RouteStatusModel;

        let missing = text!("linux.copy.unavailable");
        let present = text!("linux.window.available");
        let status = RouteStatusModel {
            route: Some("X11".into()),
            foreground: "available".into(),
            title: "unavailable".into(),
            url: "other".into(),
            idle: "available".into(),
        };
        assert_eq!(
            super::activity_route_line(Some(&status)),
            message!(
                "linux.window.foregroundtitleurlidle",
                "route" => "X11", "foreground" => present, "title" => missing,
                "url" => "other", "idle" => present,
            )
        );
        assert_eq!(
            super::activity_route_line(None),
            message!(
                "linux.window.foregroundtitleurlidle",
                "route" => missing, "foreground" => missing, "title" => missing,
                "url" => missing, "idle" => missing,
            )
        );
    }

    #[test]
    fn journal_banner_keeps_unavailable_honest_and_handles_idle_stopped() {
        // Unavailable on Welcome-origin Connect MUST show status/detail and check button.
        assert_eq!(
            journal_banner_state(
                true,
                false,
                true,
                false,
                false,
                Some(CopyKey::StatusUnavailable),
                ServiceStartPhase::Unavailable,
            ),
            JournalBannerState {
                show_status_and_detail: true,
                show_check_button: true,
                start_box: JournalStartBoxMode::Hidden,
            }
        );

        // Starting replaces generic StatusUnavailable with the calm starting box.
        assert_eq!(
            journal_banner_state(
                true,
                false,
                true,
                false,
                false,
                Some(CopyKey::StatusUnavailable),
                ServiceStartPhase::Starting,
            ),
            JournalBannerState {
                show_status_and_detail: false,
                show_check_button: false,
                start_box: JournalStartBoxMode::Starting,
            }
        );

        // Idle with no bus owner never leaves a silent disabled connect button: it shows
        // the start disclosure + start action.
        assert_eq!(
            journal_banner_state(
                true,
                false,
                true,
                false,
                false,
                Some(CopyKey::StatusUnavailable),
                ServiceStartPhase::Idle,
            ),
            JournalBannerState {
                show_status_and_detail: false,
                show_check_button: false,
                start_box: JournalStartBoxMode::IdleStopped,
            }
        );

        // Paired journal hides connect_left to avoid an empty half-width column.
        assert!(!connect_left_visible(false, false, false));
        assert!(connect_left_visible(true, false, false));
        assert!(connect_left_visible(false, true, false));
        assert!(!connect_left_visible(true, true, true));
    }

    #[test]
    fn exclusion_list_keeps_a_comma_inside_one_title() {
        let items = split_exclusion_list("Budget, confidential\nOther");
        assert_eq!(
            items,
            vec!["Budget, confidential".to_string(), "Other".to_string()]
        );
        assert_eq!(join_exclusion_list(&items), "Budget, confidential\nOther");
    }

    #[test]
    fn should_query_service_pid_skips_steady_systemd_owner_and_throttles_mismatches() {
        let t0 = Instant::now();
        let empty = ServicePidCache::default();

        // Startup always queries.
        assert!(should_query_service_pid(
            ":1.10",
            Some(1234),
            None,
            false,
            false,
            &empty,
            t0,
        ));

        // Steady systemd-owned daemon skips indefinitely without spawning systemctl.
        let matched = ServicePidCache {
            last_owner: Some(":1.10".into()),
            last_bus_pid: Some(1234),
            last_service_pid: Some(1234),
            last_checked: Some(t0),
            last_errored: false,
        };
        assert!(!should_query_service_pid(
            ":1.10",
            Some(1234),
            Some(1234),
            false,
            false,
            &matched,
            t0 + Duration::from_secs(3600),
        ));

        // Owner change or PID change forces re-query immediately.
        assert!(should_query_service_pid(
            ":1.11",
            Some(1234),
            Some(1234),
            false,
            false,
            &matched,
            t0 + Duration::from_secs(2),
        ));
        assert!(should_query_service_pid(
            ":1.10",
            Some(5678),
            Some(1234),
            false,
            false,
            &matched,
            t0 + Duration::from_secs(2),
        ));

        // Start or restart in flight forces re-query immediately.
        assert!(should_query_service_pid(
            ":1.10",
            Some(1234),
            Some(1234),
            true,
            false,
            &matched,
            t0 + Duration::from_secs(2),
        ));
        assert!(should_query_service_pid(
            ":1.10",
            Some(1234),
            Some(1234),
            false,
            true,
            &matched,
            t0 + Duration::from_secs(2),
        ));

        // Missing or zero bus PID forces re-query.
        assert!(should_query_service_pid(
            ":1.10",
            None,
            None,
            false,
            false,
            &matched,
            t0 + Duration::from_secs(2),
        ));
        assert!(should_query_service_pid(
            ":1.10",
            Some(0),
            None,
            false,
            false,
            &matched,
            t0 + Duration::from_secs(2),
        ));

        // Foreground daemon (non-matching PID, no error) throttles to 30 s.
        let foreground = ServicePidCache {
            last_owner: Some(":1.10".into()),
            last_bus_pid: Some(5678),
            last_service_pid: Some(0),
            last_checked: Some(t0),
            last_errored: false,
        };
        assert!(!should_query_service_pid(
            ":1.10",
            Some(5678),
            None,
            false,
            false,
            &foreground,
            t0 + Duration::from_secs(29),
        ));
        assert!(should_query_service_pid(
            ":1.10",
            Some(5678),
            None,
            false,
            false,
            &foreground,
            t0 + Duration::from_secs(30),
        ));

        // Transient error retries after 5 s.
        let errored = ServicePidCache {
            last_owner: Some(":1.10".into()),
            last_bus_pid: Some(1234),
            last_service_pid: None,
            last_checked: Some(t0),
            last_errored: true,
        };
        assert!(!should_query_service_pid(
            ":1.10",
            Some(1234),
            None,
            false,
            false,
            &errored,
            t0 + Duration::from_secs(4),
        ));
        assert!(should_query_service_pid(
            ":1.10",
            Some(1234),
            None,
            false,
            false,
            &errored,
            t0 + Duration::from_secs(5),
        ));

        // Preserving cached service_owner_pid across skipped ticks retains service_owner_pid
        // and keeps UnknownMethod -> older_daemon and absent local_pairing_absent intact.
        let mut c = Controller::new();
        let id1 = c.alloc_id();
        c.observe_service_reply(
            id1,
            ":1.10",
            Some(1234),
            Some(1234),
            Err(ControlClientError::UnknownMethod),
        );
        assert_eq!(c.service_owner_pid, Some(1234));
        assert!(c.older_daemon);
        let id2 = c.alloc_id();
        let preserved = c.service_owner_pid;
        c.observe_service_reply(
            id2,
            ":1.10",
            Some(1234),
            preserved,
            Err(ControlClientError::UnknownMethod),
        );
        assert_eq!(c.service_owner_pid, Some(1234));
        assert!(c.older_daemon);

        // Live daemon Timeout does not abort the verified-owner batch (unlike Transport),
        // so observe_service_reply keeps bus_owner and service_owner_pid intact for Restart.
        assert!(!should_abort_daemon_rpc(&ControlClientError::Timeout));
        assert!(should_abort_daemon_rpc(&ControlClientError::Transport(
            "broken pipe".into()
        )));
        let id3 = c.alloc_id();
        let preserved_for_timeout = c.service_owner_pid;
        c.observe_service_reply(
            id3,
            ":1.10",
            Some(1234),
            preserved_for_timeout,
            Err(ControlClientError::Timeout),
        );
        assert_eq!(c.bus_owner.as_deref(), Some(":1.10"));
        assert_eq!(c.service_owner_pid, Some(1234));

        // Absent-owner helper clears cached service/Obsidian state while recording local_pairing_absent.
        c.service_pid_cache = matched.clone();
        c.obsidian_scan_cache.was_off = true;
        c.obsidian_scan_cache.last_scanned = Some(t0);
        apply_absent_owner_state(&mut c, true);
        assert!(c.bus_owner.is_none());
        assert!(c.service_owner_pid.is_none());
        assert!(c.service_pid_cache.last_checked.is_none());
        assert!(!c.obsidian_scan_cache.was_off);
        assert!(c.obsidian_scan_cache.last_scanned.is_none());
        assert!(c.local_pairing_absent);
    }

    #[test]
    fn should_scan_obsidian_vaults_scans_on_off_entry_and_throttles_off_pane() {
        let t0 = Instant::now();
        // Entering Off scans immediately even if Obsidian page is closed.
        assert_eq!(
            should_scan_obsidian_vaults(true, false, false, None, t0),
            ObsidianVaultAction::Scan
        );
        // Staying Off while Obsidian page is closed keeps existing found_vaults indefinitely.
        assert_eq!(
            should_scan_obsidian_vaults(true, true, false, Some(t0), t0 + Duration::from_secs(600)),
            ObsidianVaultAction::Keep
        );
        // Staying Off while Obsidian page is open scans every 10 s.
        assert_eq!(
            should_scan_obsidian_vaults(true, true, true, Some(t0), t0 + Duration::from_secs(9)),
            ObsidianVaultAction::Keep
        );
        assert_eq!(
            should_scan_obsidian_vaults(true, true, true, Some(t0), t0 + Duration::from_secs(10)),
            ObsidianVaultAction::Scan
        );
        // Leaving Off clears found_vaults.
        assert_eq!(
            should_scan_obsidian_vaults(false, true, true, Some(t0), t0 + Duration::from_secs(2)),
            ObsidianVaultAction::Clear
        );
    }
}
