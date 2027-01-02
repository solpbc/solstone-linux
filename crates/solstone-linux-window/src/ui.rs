// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use solstone_i18n::text;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::gio;
use gtk::gio::prelude::*;
use gtk::glib;
use gtk::prelude::*;
use solstone_linux::copy::CopyKey;
use solstone_linux::dbus_client::ControlClientError;

use crate::controller::{Controller, HeldInviteRequestKind, PairingCommand};
use crate::copy_map::{
    map_held_invite, map_journal_health, map_obsidian, map_obsidian_refusal, map_pairing,
    validate_pairing_link,
};
use crate::format::{format_date, format_integer};
use crate::logs::{collect_recent_logs, save_frozen_log};

#[cfg(feature = "spl2")]
mod verified;
mod window_setup;
type Changed = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
fn notify(changed: &Changed) {
    let update = changed.borrow().clone();
    if let Some(update) = update {
        update();
    }
}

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

/// Shared poll snapshot handed from `deck::watch_service` to `ui::Controller`.
#[derive(Clone, Debug)]
pub(crate) enum UiPollUpdate {
    OwnerLive {
        owner: String,
        control_reply: Result<String, ControlClientError>,
        obsidian_raw: Option<String>,
        offer: Option<Box<solstone_linux::local_journal::LocalJournalOffer>>,
    },
    OwnerAbsent {
        local_pairing_absent: bool,
    },
}

type UiPollHandler = Rc<dyn Fn(u64, UiPollUpdate)>;

struct UiPollBridge {
    seq: Rc<Cell<u64>>,
    pending: Option<(u64, UiPollUpdate)>,
    handler: Option<UiPollHandler>,
}

impl Default for UiPollBridge {
    fn default() -> Self {
        Self {
            seq: Rc::new(Cell::new(1)),
            pending: None,
            handler: None,
        }
    }
}

impl UiPollBridge {
    fn alloc_poll_id(&self) -> u64 {
        let id = self.seq.get();
        self.seq.set(id + 1);
        id
    }

    fn deliver_or_buffer(
        &mut self,
        poll_id: u64,
        update: UiPollUpdate,
    ) -> Option<(UiPollHandler, u64, UiPollUpdate)> {
        if let Some(handler) = self.handler.clone() {
            Some((handler, poll_id, update))
        } else {
            if self
                .pending
                .as_ref()
                .is_none_or(|(prev_id, _)| poll_id >= *prev_id)
            {
                self.pending = Some((poll_id, update));
            }
            None
        }
    }

    fn register_and_take_pending(&mut self, handler: UiPollHandler) -> Option<(u64, UiPollUpdate)> {
        self.handler = Some(handler);
        self.pending.take()
    }

    fn clear_handler(&mut self) {
        self.handler = None;
        self.pending = None;
    }
}

thread_local! {
    static SETUP_GOAL: Cell<Option<crate::welcome::Destination>> = const { Cell::new(None) };
    static SHOW_CLICKED_LINK: RefCell<Option<ShowClickedLink>> = const { RefCell::new(None) };
    static JOURNAL_DIDNT_OPEN: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    static OPEN_JOURNAL: RefCell<Option<OpenJournal>> = const { RefCell::new(None) };
    static UI_POLL_BRIDGE: RefCell<UiPollBridge> = RefCell::new(UiPollBridge::default());
}

/// Allocates a monotonic `Controller` sequence ID before dispatching a D-Bus
/// poll so slower polls can never overwrite fresher action replies.
pub(crate) fn alloc_poll_id() -> u64 {
    UI_POLL_BRIDGE.with(|bridge| bridge.borrow().alloc_poll_id())
}

/// Delivers a `deck::watch_service` poll result to the deferred `ui` pages,
/// buffering tick 1 if deferred pages have not finished registering yet.
pub(crate) fn deliver_poll_update(poll_id: u64, update: UiPollUpdate) {
    let to_call =
        UI_POLL_BRIDGE.with(|bridge| bridge.borrow_mut().deliver_or_buffer(poll_id, update));
    if let Some((handler, poll_id, update)) = to_call {
        handler(poll_id, update);
    }
}

pub(crate) fn open_setup(goal: crate::welcome::Destination) {
    SETUP_GOAL.set(Some(goal));
    crate::deck::show_journal_setup(goal);
}

/// Say beside the open button that the journal couldn't open.
type OpenedJournal = Box<dyn FnOnce(bool)>;
type OpenJournal = Rc<dyn Fn(OpenedJournal)>;

/// Opens the journal the way its own page does, then says whether it opened.
/// One press at a time: another while the first is still going does nothing.
pub(crate) fn open_journal(then: impl FnOnce(bool) + 'static) {
    if let Some(open) = OPEN_JOURNAL.with_borrow(Clone::clone) {
        open(Box::new(then));
    }
}

pub(crate) fn journal_didnt_open() {
    if let Some(say) = JOURNAL_DIDNT_OPEN.with_borrow(Clone::clone) {
        say();
    }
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
    let shared_seq = UI_POLL_BRIDGE.with(|bridge| Rc::clone(&bridge.borrow().seq));
    let controller = Rc::new(RefCell::new(Controller::with_shared_seq(shared_seq)));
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
    let failed_controller = Rc::clone(&controller);
    let failed_changed = Rc::clone(&changed);
    JOURNAL_DIDNT_OPEN.set(Some(Rc::new(move || {
        failed_controller.borrow_mut().browser_error = Some(CopyKey::BrowserOpenFailed);
        notify(&failed_changed);
    })));
    let open_controller = Rc::clone(&controller);
    let open_changed = Rc::clone(&changed);
    OPEN_JOURNAL.set(Some(Rc::new(move |then| {
        begin_open_journal(Rc::clone(&open_controller), Rc::clone(&open_changed), then);
    })));

    let (obsidian_section, update_obsidian) =
        create_obsidian_section(Rc::clone(&controller), Rc::clone(&changed));
    crate::deck::adopt_obsidian(&obsidian_section);

    // The help page sits under the shelf's "help" row.
    let (help_page, quit_row) = create_help_page(Rc::clone(&controller), window);
    crate::deck::adopt_pages(&journal_page, &help_page, &quit_row);

    let update_all: Rc<dyn Fn()> = {
        let ctrl = Rc::clone(&controller);
        let changed = Rc::clone(&changed);
        Rc::new(move || {
            update_journal();
            update_obsidian();
            if ctrl.borrow().pending_journal_link.current().is_some()
                && ctrl.borrow().browser_error.is_none()
                && ctrl.borrow().document.durable == "confirmed"
                && matches!(
                    ctrl.borrow().document.health.as_str(),
                    "connected" | "syncing" | "waiting"
                )
            {
                begin_open_journal(Rc::clone(&ctrl), Rc::clone(&changed), |_| {});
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
    let destroyed = Rc::new(Cell::new(false));
    {
        let destroyed = Rc::clone(&destroyed);
        window.connect_destroy(move |_| {
            destroyed.set(true);
            UI_POLL_BRIDGE.with(|bridge| bridge.borrow_mut().clear_handler());
        });
    }
    crate::deck::register_ui_callbacks(Rc::clone(&update_all));

    {
        let ctrl_poll = Rc::clone(&controller);
        let upd_poll = Rc::clone(&update_all);
        let destroyed_poll = Rc::clone(&destroyed);
        let handler: UiPollHandler = Rc::new(move |poll_id, update| {
            if destroyed_poll.get() {
                return;
            }
            let action = {
                let mut c = ctrl_poll.borrow_mut();
                apply_ui_poll_update(
                    &mut c,
                    poll_id,
                    update,
                    crate::deck::obsidian_page_open(),
                    Instant::now(),
                )
            };
            // Home has just painted this reading, so it opens on the journal and its count.
            let connected =
                crate::deck::journal_confirmed() && ctrl_poll.borrow_mut().take_first_connection();
            upd_poll();
            if connected {
                crate::deck::leave_journal_page();
            }
            if action == ObsidianVaultAction::Scan {
                let ctrl_scan = Rc::clone(&ctrl_poll);
                let upd_scan = Rc::clone(&upd_poll);
                let destroyed_scan = Rc::clone(&destroyed_poll);
                glib::MainContext::default().spawn_local(async move {
                    let vaults = gio::spawn_blocking(solstone_linux::obsidian::found_vaults)
                        .await
                        .unwrap_or_default();
                    if destroyed_scan.get() {
                        return;
                    }
                    let should_paint = {
                        let mut c = ctrl_scan.borrow_mut();
                        let still_off = c.obsidian.as_ref().is_some_and(|doc| {
                            doc.status.state == solstone_linux::obsidian::State::Off
                        });
                        if still_off {
                            c.obsidian_found = vaults;
                            true
                        } else {
                            false
                        }
                    };
                    if should_paint {
                        upd_scan();
                    }
                });
            }
        });
        let pending = UI_POLL_BRIDGE.with(|bridge| {
            bridge
                .borrow_mut()
                .register_and_take_pending(Rc::clone(&handler))
        });
        if let Some((poll_id, update)) = pending {
            handler(poll_id, update);
        } else {
            update_all();
        }
    }

    show_any_clicked_link();
}

const OBSIDIAN_VAULT_SCAN_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObsidianVaultAction {
    Clear,
    Scan,
    Keep,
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
    c.obsidian = None;
    c.obsidian_found.clear();
    c.obsidian_scan_cache = crate::controller::ObsidianScanCache::default();
    c.local_journal_offer = None;
    c.set_bus_owner(None);
}

fn apply_ui_poll_update(
    c: &mut Controller,
    poll_id: u64,
    update: UiPollUpdate,
    obsidian_page_open: bool,
    now: Instant,
) -> ObsidianVaultAction {
    let action = if c.is_stale_observation(poll_id) {
        ObsidianVaultAction::Keep
    } else {
        c.record_observation_id(poll_id);
        match update {
            UiPollUpdate::OwnerLive {
                owner,
                control_reply,
                obsidian_raw,
                offer,
            } => {
                let obsidian_doc = obsidian_raw
                    .as_deref()
                    .and_then(solstone_linux::obsidian::decode_document);
                let is_off = obsidian_doc
                    .as_ref()
                    .is_some_and(|doc| doc.status.state == solstone_linux::obsidian::State::Off);
                let obsidian_action = should_scan_obsidian_vaults(
                    is_off,
                    c.obsidian_scan_cache.was_off,
                    obsidian_page_open,
                    c.obsidian_scan_cache.last_scanned,
                    now,
                );
                c.local_pairing_absent = false;
                c.obsidian = obsidian_doc;
                match obsidian_action {
                    ObsidianVaultAction::Clear => {
                        c.obsidian_found.clear();
                        c.obsidian_scan_cache.was_off = false;
                        c.obsidian_scan_cache.last_scanned = None;
                    }
                    ObsidianVaultAction::Scan => {
                        c.obsidian_scan_cache.was_off = true;
                        c.obsidian_scan_cache.last_scanned = Some(now);
                    }
                    ObsidianVaultAction::Keep => {
                        c.obsidian_scan_cache.was_off = true;
                    }
                }
                c.local_journal_offer = offer.map(|boxed| *boxed);
                c.observe_service_reply(poll_id, &owner, None, None, control_reply);
                obsidian_action
            }
            UiPollUpdate::OwnerAbsent {
                local_pairing_absent,
            } => {
                apply_absent_owner_state(c, local_pairing_absent);
                ObsidianVaultAction::Keep
            }
        }
    };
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
    action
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
    let id = controller.borrow_mut().alloc_id();
    let result = crate::dbus_session::run_with_client(|client| async move {
        client
            .with_verified_owner(|pinned| async move {
                let reply = pinned.get_control_state().await;
                if let Err(ref err) = reply {
                    if should_abort_daemon_rpc(err) {
                        return Err(err.clone());
                    }
                    if matches!(err, ControlClientError::Timeout) {
                        // A slow/hung daemon should not stack extra 5 s timeouts on optional
                        // methods; let the closing get_owner() verify whether the bus and owner
                        // are still live so observe_service_reply preserves bus_owner.
                        return Ok((reply, None, None));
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
                Ok((reply, offer, obsidian))
            })
            .await
    })
    .await
    .ok();

    let update = if let Some((owner, (control_reply, offer, obsidian_raw))) = result {
        UiPollUpdate::OwnerLive {
            owner,
            control_reply,
            obsidian_raw,
            offer: offer.map(Box::new),
        }
    } else {
        let local_pairing_absent =
            gio::spawn_blocking(solstone_linux::local_journal::app_pairing_is_absent)
                .await
                .unwrap_or(false);
        UiPollUpdate::OwnerAbsent {
            local_pairing_absent,
        }
    };

    let action = {
        let mut c = controller.borrow_mut();
        apply_ui_poll_update(
            &mut c,
            id,
            update,
            crate::deck::obsidian_page_open(),
            Instant::now(),
        )
    };
    if action == ObsidianVaultAction::Scan {
        let vaults = gio::spawn_blocking(solstone_linux::obsidian::found_vaults)
            .await
            .unwrap_or_default();
        let mut c = controller.borrow_mut();
        if c.obsidian
            .as_ref()
            .is_some_and(|doc| doc.status.state == solstone_linux::obsidian::State::Off)
        {
            c.obsidian_found = vaults;
        }
    }
    controller.borrow_mut().refreshing = false;
}

#[expect(dead_code, reason = "guarded service restart has no visible control")]
fn begin_restart(controller: Rc<RefCell<Controller>>, changed: Changed) {
    let (owner, expected_pid, wanted) = {
        let c = controller.borrow();
        if c.restart.is_some() {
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

// At most one pair of checks at a time. Leaving the page invalidates the
// result. If we return before it arrives, the same task checks again.
#[derive(Default)]
struct WindowChecks {
    finished: Cell<Option<solstone_linux::doctor::WindowOutcome>>,
    running: Cell<bool>,
    stale: Cell<bool>,
}

impl WindowChecks {
    // Discard a status snapshot taken before the child exited. Retain the
    // outcome until a fresh check can actually be shown.
    fn complete(&self, outcome: solstone_linux::doctor::WindowOutcome) -> bool {
        self.finished.set(Some(outcome));
        self.stale.set(self.running.get());
        !self.running.get()
    }

    fn start(&self, mapped: bool) -> bool {
        mapped && !self.running.replace(true)
    }

    fn unmap(&self) {
        self.stale.set(self.running.get());
    }

    fn repeat(&self, mapped: bool) -> bool {
        let repeat = self.stale.replace(false) && mapped;
        self.running.set(repeat);
        repeat
    }
}

fn connect_open_journal(
    button: &gtk::Button,
    controller: Rc<RefCell<Controller>>,
    changed: Changed,
) {
    button.connect_clicked(move |_| {
        begin_open_journal(Rc::clone(&controller), Rc::clone(&changed), |_| {});
    });
}

fn begin_open_journal(
    controller: Rc<RefCell<Controller>>,
    changed: Changed,
    then: impl FnOnce(bool) + 'static,
) {
    if controller.borrow().browser_request.is_some()
        || controller.borrow().held_invite_request.is_some()
    {
        return;
    }
    let Some(owner) = controller.borrow().bus_owner.clone() else {
        return;
    };
    let token = crate::window_keys::press_token();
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
                let path = crate::controller::open_journal_method_target(
                    target.as_ref().map(|(_, target)| target),
                );
                client
                    .expect_owner(owner)
                    .open_journal_in_front(path, &token)
                    .await
            }
        })
        .await;
        let opened = result
            .as_ref()
            .is_ok_and(|reply| crate::copy_map::map_open_journal_outcome(reply).is_none());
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
        then(opened);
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

// The controller retains the outcome for link cleanup. The success notice
// belongs only to the visit where the owner paired this computer.
#[derive(Default)]
struct PairingSuccess {
    armed: Cell<bool>,
}

impl PairingSuccess {
    fn leave_page(&self) -> bool {
        self.armed.replace(false)
    }

    fn show(&self, pairing: bool, connected: bool, title: Option<CopyKey>) -> bool {
        if pairing {
            self.armed.set(true);
        } else if !connected || title != Some(CopyKey::PairingSuccess) {
            self.armed.set(false);
        }
        !pairing && self.armed.get()
    }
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
    // Beside the button, not with the pairing notice: that one is hidden while
    // this computer is connected, which is when the button shows.
    let open_notice = gtk::Label::builder()
        .accessible_role(gtk::AccessibleRole::Alert)
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .visible(false)
        .build();
    crate::format::wrap_label(&open_notice);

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
            let token = crate::window_keys::press_token();
            glib::MainContext::default().spawn_local(async move {
                let result = gio::spawn_blocking(move || crate::journal_setup::run(&token))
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

    let success = Rc::new(PairingSuccess::default());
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
    // Validation belongs to the text in the entry. A status refresh can
    // change the journal notice independently, including a prior failure.
    let link_error = gtk::Label::builder()
        .accessible_role(gtk::AccessibleRole::Alert)
        .xalign(0.)
        .visible(false)
        .build();
    crate::format::wrap_label(&link_error);
    {
        let error = link_error.clone();
        link_entry.connect_changed(move |_| error.set_visible(false));
    }
    {
        let success = success.clone();
        let notice = pairing_notice.downgrade();
        scrolled.connect_unmap(move |_| {
            if success.leave_page()
                && let Some(notice) = notice.upgrade()
            {
                notice.set_visible(false);
            }
        });
    }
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
    pairing_box.append(&link_error);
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
    container.append(&open_notice);
    container.append(&window_setup::section(&open_button, &check_button));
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
        let link_error = link_error.clone();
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
                    link_error.set_text(err_key.as_str());
                    link_error.set_visible(true);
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
                    crate::deck::read_service_soon();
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
            // A wrapping validation message must not resize the two columns.
            connect_columns.set_homogeneous(wide);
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
            open_notice.set_text(c.browser_error.map_or("", |key| key.as_str()));
            open_notice.set_visible(open_button.is_visible() && c.browser_error.is_some());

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
            let pairing = c.pairing.is_some() || asking;
            if pairing {
                link_error.set_visible(false);
            }
            let mapped = journal_page.upgrade().is_some_and(|page| page.is_mapped());
            let show_success = success.show(
                mapped && pairing,
                mapped && journal_keys.status == Some(CopyKey::JournalConnected),
                pairing_keys.title,
            );
            let title = pairing_keys
                .title
                .filter(|key| *key != CopyKey::PairingSuccess || show_success);
            pairing_notice.set_text(title.map_or("", |key| key.as_str()));
            pairing_notice.set_visible(title.is_some());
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
                None if doc.choice_unsaved => {
                    refusal_label.set_text(if doc.save_retrying {
                        text!("linux.welcome.saveretrying")
                    } else {
                        text!("linux.welcome.save")
                    });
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

/// Open a link in the owner's own app for it. gio looks that app up in a list some
/// desktops never write, Debian's KDE among them, and xdg-open finds it anyway.
/// Either way the app is given the focus, or it would open behind this window.
pub(crate) async fn open_link(uri: String) -> bool {
    let context = gtk::gdk::Display::default().map(|display| display.app_launch_context());
    let asked = gio::AppInfo::launch_default_for_uri_future(&uri, context.as_ref());
    match tokio::time::timeout(Duration::from_secs(10), asked).await {
        Ok(Ok(())) => true,
        Ok(Err(_)) => {
            let token = crate::window_keys::press_token();
            gio::spawn_blocking(move || {
                solstone_linux::browser_launch::start_opener(
                    "/usr/bin/xdg-open",
                    &uri,
                    &token,
                    std::time::Instant::now(),
                )
            })
            .await
            .unwrap_or(false)
        }
        // It may still be opening.
        Err(_) => false,
    }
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
                let opened = open_link(solstone_linux::support::HELP_URL.to_owned()).await;
                help_error.set_text(if opened {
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
                    let loaded = solstone_linux::config::load_config(crate::window_paths());
                    let about = solstone_linux::about::AboutBlock::snapshot(
                        &loaded.config,
                        &solstone_linux::about::host_facts(),
                        solstone_linux::about::now(),
                    );
                    solstone_linux::support::report_url(&capture, &about)
                })
                .await;
                let opened = match url {
                    Ok(url) => open_link(url).await,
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
                let opened = open_link("mailto:support@solstone.app".to_owned()).await;
                help_error.set_text(if opened {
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
    // Measure at the width the row will actually receive. Older GTK versions
    // otherwise allocate one line of height but stack the buttons at the start.
    help_buttons.set_halign(gtk::Align::Fill);
    help_buttons.set_max_children_per_line(3);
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
        JournalBannerState, JournalStartBoxMode, ObsidianVaultAction, UiPollBridge, UiPollUpdate,
        apply_absent_owner_state, apply_ui_poll_update, connect_left_visible, journal_banner_state,
        should_abort_daemon_rpc, should_scan_obsidian_vaults,
    };
    use crate::controller::{Controller, IntakeCommand, PairingCommand};
    use crate::deck::ServiceStartPhase;
    use solstone_linux::copy::CopyKey;
    use solstone_linux::dbus_client::ControlClientError;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    #[test]
    fn pairing_success_expires_on_disconnect_or_leaving_the_page() {
        let notice = super::PairingSuccess::default();
        let success = Some(CopyKey::PairingSuccess);
        assert!(!notice.show(false, true, success));
        for leave in [false, true] {
            assert!(!notice.show(true, false, None));
            assert!(notice.show(false, true, success));
            if leave {
                assert!(notice.leave_page());
            } else {
                assert!(!notice.show(false, false, success));
            }
            assert!(!notice.show(false, true, success));
        }
    }

    #[test]
    fn recheck_only_when_the_journal_action_is_mapped_again() {
        let checks = super::WindowChecks::default();
        assert!(!checks.start(false));
        assert!(checks.start(true));
        assert!(!checks.start(true));
        checks.unmap();
        assert!(!checks.start(true));
        assert!(checks.repeat(true));
        assert!(!checks.repeat(true));
        assert!(checks.start(true));
        checks.unmap();
        assert!(!checks.repeat(false));
        assert!(checks.start(true));
        assert!(!checks.repeat(true));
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

    fn sample_control_json(durable: &str, capture: &str) -> String {
        format!(
            r#"{{"v":1,"durable":"{durable}","owner":"running","health":"connected","capture":"{capture}","settings":{{"draw_cursor":true,"start_paused":false,"segment_interval":300}},"saved_available":true}}"#
        )
    }

    #[test]
    fn shared_poll_sequence_prevents_stale_poll_overwrite_and_false_intake_confirm() {
        let bridge = UiPollBridge::default();
        let mut c = Controller::with_shared_seq(Rc::clone(&bridge.seq));
        let t0 = Instant::now();

        // Establish initial live owner.
        let id0 = bridge.alloc_poll_id();
        apply_ui_poll_update(
            &mut c,
            id0,
            UiPollUpdate::OwnerLive {
                owner: ":1.10".into(),
                control_reply: Ok(sample_control_json("unpaired", "recording")),
                obsidian_raw: None,
                offer: None,
            },
            false,
            t0,
        );
        assert_eq!(c.bus_owner.as_deref(), Some(":1.10"));
        assert_eq!(c.document.durable, "unpaired");

        // Pre-dispatch poll allocates id BEFORE D-Bus round-trip.
        let slow_poll_id = bridge.alloc_poll_id();

        // While slow poll is in flight, a pairing action starts and replies FIRST.
        let pair_id = c.start_pairing(":1.10", PairingCommand::Begin("solstone://pair".into()));
        assert!(pair_id > slow_poll_id);
        c.apply_pairing_reply(
            pair_id,
            ":1.10",
            Ok(sample_control_json("confirmed", "recording")),
        );
        assert_eq!(c.document.durable, "confirmed");

        // Slower poll now arrives with stale "unpaired" snapshot: MUST NOT overwrite "confirmed".
        apply_ui_poll_update(
            &mut c,
            slow_poll_id,
            UiPollUpdate::OwnerLive {
                owner: ":1.10".into(),
                control_reply: Ok(sample_control_json("unpaired", "recording")),
                obsidian_raw: None,
                offer: None,
            },
            false,
            t0 + Duration::from_secs(1),
        );
        assert_eq!(
            c.document.durable, "confirmed",
            "stale pre-dispatch poll must not overwrite fresher pairing reply"
        );

        // Pre-dispatch poll racing with Pause intake command must not overwrite state,
        // drop bus_owner/obsidian, or falsely confirm Pause.
        let slow_intake_poll_id = bridge.alloc_poll_id();
        let pause_id = c.start_intake_command(":1.10", IntakeCommand::Pause(15));
        c.apply_intake_reply(pause_id, ":1.10", Ok("paused".into()));
        assert!(c.intake_command.is_some());

        apply_ui_poll_update(
            &mut c,
            slow_intake_poll_id,
            UiPollUpdate::OwnerLive {
                owner: ":1.10".into(),
                control_reply: Ok(sample_control_json("unpaired", "paused")),
                obsidian_raw: None,
                offer: None,
            },
            false,
            t0 + Duration::from_secs(2),
        );
        assert!(
            c.intake_command.is_some(),
            "poll allocated before Pause reply must not falsely confirm Pause"
        );
        assert_eq!(
            c.document.durable, "confirmed",
            "stale poll after apply_intake_reply must not overwrite newer document"
        );
        apply_ui_poll_update(
            &mut c,
            slow_intake_poll_id,
            UiPollUpdate::OwnerAbsent {
                local_pairing_absent: true,
            },
            false,
            t0 + Duration::from_secs(2),
        );
        assert_eq!(
            c.bus_owner.as_deref(),
            Some(":1.10"),
            "stale OwnerAbsent after apply_intake_reply must not clear bus_owner"
        );
        assert!(
            c.intake_command.is_some(),
            "stale OwnerAbsent after apply_intake_reply must not unverify intake_command"
        );

        // Pre-dispatch poll racing with apply_open_journal_reply must not overwrite its document.
        let slow_open_poll_id = bridge.alloc_poll_id();
        let open_id = c.alloc_id();
        c.browser_request = Some(crate::controller::InFlight {
            id: open_id,
            bus_owner: ":1.10".into(),
            payload: (),
        });
        c.apply_open_journal_reply(
            open_id,
            ":1.10",
            None,
            Ok(sample_control_json("confirmed", "recording")),
        );
        apply_ui_poll_update(
            &mut c,
            slow_open_poll_id,
            UiPollUpdate::OwnerLive {
                owner: ":1.10".into(),
                control_reply: Ok(sample_control_json("unpaired", "idle")),
                obsidian_raw: None,
                offer: None,
            },
            false,
            t0 + Duration::from_secs(2),
        );
        assert_eq!(
            c.document.durable, "confirmed",
            "stale poll after apply_open_journal_reply must not overwrite newer document"
        );
        assert_eq!(c.bus_owner.as_deref(), Some(":1.10"));

        // A genuinely newer poll allocated after apply_intake_reply confirms Pause.
        let fresh_poll_id = bridge.alloc_poll_id();
        apply_ui_poll_update(
            &mut c,
            fresh_poll_id,
            UiPollUpdate::OwnerLive {
                owner: ":1.10".into(),
                control_reply: Ok(sample_control_json("confirmed", "paused")),
                obsidian_raw: None,
                offer: None,
            },
            false,
            t0 + Duration::from_secs(3),
        );
        assert!(c.intake_command.is_none());
    }

    #[test]
    fn shared_poll_preserves_owner_on_timeout_and_unknown_method_and_absent_expires_deadlines() {
        let mut c = Controller::new();
        let t0 = Instant::now();

        // UnknownMethod keeps bus_owner and marks older_daemon = true.
        let id1 = c.alloc_id();
        apply_ui_poll_update(
            &mut c,
            id1,
            UiPollUpdate::OwnerLive {
                owner: ":1.10".into(),
                control_reply: Err(ControlClientError::UnknownMethod),
                obsidian_raw: None,
                offer: None,
            },
            false,
            t0,
        );
        assert_eq!(c.bus_owner.as_deref(), Some(":1.10"));
        assert!(c.older_daemon);

        // Start in-flight pairing and intake, then deliver OwnerLive with Timeout:
        // bus_owner and in-flight commands MUST stay intact.
        assert!(!should_abort_daemon_rpc(&ControlClientError::Timeout));
        assert!(should_abort_daemon_rpc(&ControlClientError::Transport(
            "broken pipe".into()
        )));
        let _pair_id = c.start_pairing(":1.10", PairingCommand::Begin("solstone://pair".into()));
        let _pause_id = c.start_intake_command(":1.10", IntakeCommand::Pause(15));
        let id2 = c.alloc_id();
        apply_ui_poll_update(
            &mut c,
            id2,
            UiPollUpdate::OwnerLive {
                owner: ":1.10".into(),
                control_reply: Err(ControlClientError::Timeout),
                obsidian_raw: None,
                offer: None,
            },
            false,
            t0 + Duration::from_secs(1),
        );
        assert_eq!(c.bus_owner.as_deref(), Some(":1.10"));
        assert!(c.pairing.is_some());
        assert!(c.intake_command.is_some());

        // OwnerAbsent runs apply_absent_owner_state and expires deadlines.
        c.obsidian_scan_cache.was_off = true;
        c.obsidian_scan_cache.last_scanned = Some(t0);
        c.start_deadline = Some(t0 + Duration::from_secs(10));
        c.restart_expected = Some((":1.10".into(), 1234, None, t0 + Duration::from_secs(10)));
        let id3 = c.alloc_id();
        apply_ui_poll_update(
            &mut c,
            id3,
            UiPollUpdate::OwnerAbsent {
                local_pairing_absent: true,
            },
            false,
            t0 + Duration::from_secs(60),
        );
        assert!(c.bus_owner.is_none());
        assert!(c.local_pairing_absent);
        assert!(!c.obsidian_scan_cache.was_off);
        assert!(c.obsidian_scan_cache.last_scanned.is_none());
        assert_eq!(c.start_error.as_deref(), Some("unavailable"));
        assert_eq!(c.restart_error.as_deref(), Some("unavailable"));
        assert!(c.intake_command.is_none());

        // Direct absent-owner helper sanity.
        apply_absent_owner_state(&mut c, false);
        assert!(!c.local_pairing_absent);
    }

    #[test]
    fn poll_bridge_buffers_tick_one_and_replays_immediately_on_registration() {
        let mut bridge = UiPollBridge::default();
        let tick1_id = bridge.alloc_poll_id();
        assert_eq!(tick1_id, 1);

        // Tick 1 completes before deferred pages register.
        assert!(
            bridge
                .deliver_or_buffer(
                    tick1_id,
                    UiPollUpdate::OwnerLive {
                        owner: ":1.42".into(),
                        control_reply: Ok(sample_control_json("confirmed", "recording")),
                        obsidian_raw: None,
                        offer: None,
                    },
                )
                .is_none()
        );
        assert!(bridge.pending.is_some());

        // An out-of-order older poll must not replace a newer buffered poll.
        let tick2_id = bridge.alloc_poll_id();
        assert_eq!(tick2_id, 2);
        assert!(
            bridge
                .deliver_or_buffer(
                    tick2_id,
                    UiPollUpdate::OwnerLive {
                        owner: ":1.43".into(),
                        control_reply: Ok(sample_control_json("confirmed", "recording")),
                        obsidian_raw: None,
                        offer: None,
                    },
                )
                .is_none()
        );
        assert!(
            bridge
                .deliver_or_buffer(
                    tick1_id,
                    UiPollUpdate::OwnerAbsent {
                        local_pairing_absent: true,
                    },
                )
                .is_none()
        );

        // Deferred pages build Controller sharing bridge.seq and register handler.
        let ctrl = Rc::new(RefCell::new(Controller::with_shared_seq(Rc::clone(
            &bridge.seq,
        ))));
        let delivered_ids = Rc::new(RefCell::new(Vec::new()));
        let ctrl_cb = Rc::clone(&ctrl);
        let ids_cb = Rc::clone(&delivered_ids);
        let handler: super::UiPollHandler = Rc::new(move |poll_id, update| {
            ids_cb.borrow_mut().push(poll_id);
            apply_ui_poll_update(
                &mut ctrl_cb.borrow_mut(),
                poll_id,
                update,
                false,
                Instant::now(),
            );
        });
        let replayed = bridge.register_and_take_pending(Rc::clone(&handler));
        let (replayed_id, replayed_update) = replayed.expect("buffered poll must replay");
        handler(replayed_id, replayed_update);

        assert!(bridge.pending.is_none());
        assert_eq!(*delivered_ids.borrow(), vec![2]);
        assert_eq!(ctrl.borrow().bus_owner.as_deref(), Some(":1.43"));
        assert_eq!(ctrl.borrow().document.durable, "confirmed");
        assert_eq!(ctrl.borrow_mut().alloc_id(), 3);
    }

    #[test]
    fn stale_absent_prior_owner_and_same_owner_polls_cannot_overwrite_newer_observations() {
        let bridge = UiPollBridge::default();
        let mut c = Controller::with_shared_seq(Rc::clone(&bridge.seq));
        let t0 = Instant::now();

        // 1. Stale OwnerAbsent finishing after a fresher OwnerLive (e.g. on-demand refresh_state)
        //    must NOT wipe bus_owner, document, or in-flight pairing/intake.
        let slow_absent_id = bridge.alloc_poll_id();
        let live_id = bridge.alloc_poll_id();
        let off_obsidian_raw = serde_json::to_string(&solstone_linux::obsidian::ObsidianDocument {
            v: 1,
            status: solstone_linux::obsidian::Status {
                state: solstone_linux::obsidian::State::Off,
                vault: None,
                warning: None,
                last_checked_ms: None,
                waiting: 0,
                sealed_waiting: 0,
                first_sync: None,
                not_on_device: 0,
                too_large: 0,
                aside_count: 0,
                attention: None,
            },
            refusal: None,
            has_chosen_vault: None,
            choice_unsaved: false,
            save_retrying: false,
        })
        .unwrap();
        let live_action = apply_ui_poll_update(
            &mut c,
            live_id,
            UiPollUpdate::OwnerLive {
                owner: ":1.20".into(),
                control_reply: Ok(sample_control_json("confirmed", "recording")),
                obsidian_raw: Some(off_obsidian_raw),
                offer: None,
            },
            true,
            t0,
        );
        assert_eq!(live_action, ObsidianVaultAction::Scan);
        c.obsidian_found = vec![solstone_linux::obsidian::FoundVault {
            name: "Notes".into(),
            path: "/tmp/notes".into(),
        }];
        let _pair_id = c.start_pairing(":1.20", PairingCommand::Begin("solstone://pair".into()));
        let _pause_id = c.start_intake_command(":1.20", IntakeCommand::Pause(15));

        let stale_absent_action = apply_ui_poll_update(
            &mut c,
            slow_absent_id,
            UiPollUpdate::OwnerAbsent {
                local_pairing_absent: true,
            },
            true,
            t0 + Duration::from_secs(1),
        );
        assert_eq!(stale_absent_action, ObsidianVaultAction::Keep);
        assert_eq!(c.bus_owner.as_deref(), Some(":1.20"));
        assert_eq!(c.document.durable, "confirmed");
        assert!(!c.local_pairing_absent);
        assert!(c.pairing.is_some());
        assert!(c.intake_command.is_some());
        assert_eq!(c.obsidian_found.len(), 1);

        // 2. Stale OwnerLive from an OLDER bus_owner must NOT revert bus_owner back to the dead
        //    owner or reset last_status_id.
        let stale_owner_action = apply_ui_poll_update(
            &mut c,
            slow_absent_id,
            UiPollUpdate::OwnerLive {
                owner: ":1.10".into(),
                control_reply: Ok(sample_control_json("unpaired", "idle")),
                obsidian_raw: None,
                offer: None,
            },
            true,
            t0 + Duration::from_secs(2),
        );
        assert_eq!(stale_owner_action, ObsidianVaultAction::Keep);
        assert_eq!(c.bus_owner.as_deref(), Some(":1.20"));
        assert_eq!(c.document.durable, "confirmed");

        // 3. Stale same-owner OwnerLive allocated before apply_pairing_reply must NOT overwrite
        //    obsidian, obsidian_found, obsidian_scan_cache, local_journal_offer, or trigger Scan.
        let slow_same_owner_id = bridge.alloc_poll_id();
        let fresher_pair_id =
            c.start_pairing(":1.20", PairingCommand::Begin("solstone://pair".into()));
        c.apply_pairing_reply(
            fresher_pair_id,
            ":1.20",
            Ok(sample_control_json("confirmed", "recording")),
        );
        let stale_same_action = apply_ui_poll_update(
            &mut c,
            slow_same_owner_id,
            UiPollUpdate::OwnerLive {
                owner: ":1.20".into(),
                control_reply: Ok(sample_control_json("unpaired", "idle")),
                obsidian_raw: None,
                offer: Some(Box::new(solstone_linux::local_journal::LocalJournalOffer {
                    instance_id: "stale-inst".into(),
                    mark: solstone_linux::window_control::MarkRenderDocument {
                        icon1: serde_json::from_value(serde_json::json!({
                            "name": "a", "svg": "", "color": {"name": "b", "hex": "#000000"}, "rot": 0
                        }))
                        .unwrap(),
                        icon2: serde_json::from_value(serde_json::json!({
                            "name": "c", "svg": "", "color": {"name": "d", "hex": "#000000"}, "rot": 0
                        }))
                        .unwrap(),
                        words: ["one".into(), "two".into()],
                    },
                })),
            },
            true,
            t0 + Duration::from_secs(20),
        );
        assert_eq!(stale_same_action, ObsidianVaultAction::Keep);
        assert!(
            c.obsidian.is_some(),
            "stale same-owner poll must not wipe obsidian"
        );
        assert_eq!(
            c.obsidian_found.len(),
            1,
            "stale same-owner poll must not clear obsidian_found"
        );
        assert!(
            c.local_journal_offer.is_none(),
            "stale same-owner poll must not overwrite local_journal_offer"
        );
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
