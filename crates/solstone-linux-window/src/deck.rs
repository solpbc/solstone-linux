// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The deck, the shelf, and the status pane on the sun-arc chrome.

use crate::welcome;
use solstone_i18n::{message, text};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use solstone_linux::config::{self, OwnerSwitch};
use solstone_linux::dbus_client::ControlClientError;
use solstone_linux::desktop_session::SessionPresence;
use solstone_linux::pause_hold::{self, HeldPause};
use solstone_linux::service::ServicePresence;
use solstone_linux::shell_model::{
    self, AgentSessionId, AgentSessionsStatus, BackgroundSourceFact, BrowserHost, ImportPillMark,
    ImportTileModel, ImportTileState, ObsidianDiscoveryInput, ObsidianFacts, PauseFor, PauseLeft,
    ScreenSub, StateWord, TileId, WidthClass,
};
use solstone_linux::source_intake::{self, IntakeFile};
use solstone_linux::sources_catalog::{
    CatalogStagedReview, SourcesCatalogDocument, SourcesCatalogStatus,
};
use solstone_linux::terminal::state::{EngineState, TerminalState};
use solstone_linux::tray_model::{ScreenStartFault, TrayStatus};
use solstone_linux::window_control::{MarkRenderDocument, ScreenStartDocument};

use crate::add_more_page::{
    self, AddMoreCallbacks, AddMoreInput, AddMorePage, LocalSourceCandidate,
};
use crate::sun_bg::{self, Chrome};

mod card;
mod home_tiles;
mod journal_pane;

pub(crate) use card::Card;

const PANE_WIDTH: i32 = 360;
/// Space between the deck and the pane's hairline. The shelf inset stays 8 px.
const PANE_GUTTER: i32 = 24;
const GLYPH_IMPORT: &str = r#"<path d="M12 3v11m-4-4 4 4 4-4M4 14v6h16v-6"/>"#;
fn screen_waiting() -> &'static str {
    text!("linux.window.screenwaiting")
}
fn screen_breath() -> &'static str {
    text!("linux.window.screenbreath")
}
fn screen_sound() -> &'static str {
    text!("linux.window.screensound")
}
fn terminal_breath() -> &'static str {
    text!("linux.window.terminalbreath")
}
fn browsers_breath() -> &'static str {
    text!("linux.window.browsersbreath")
}
fn browsers_gap() -> &'static str {
    text!("linux.window.browsersgap")
}
const GLYPH_SIDE: &str =
    r#"<rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M9 5v14"/>"#;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShelfRow {
    #[cfg(feature = "glow")]
    Glow,
    Home,
    Journal,
    Computer,
    Updates,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectedPane {
    Tile(TileId),
    AddMore,
}

#[derive(Default)]
struct CatalogState {
    doc: Option<SourcesCatalogDocument>,
    in_flight: bool,
    fetched_at: Option<Instant>,
    dirty_on_focus: bool,
    generation: u64,
    last_mark: Option<MarkRenderDocument>,
    was_confirmed: bool,
    was_offline: bool,
    fixture_locked: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct QuietRenderKey {
    expanded: bool,
    selected: Option<TileId>,
    rows: Vec<(TileId, StateWord, Option<String>)>,
}

#[derive(Clone, Default)]
struct DeckFixture {
    paired: Option<bool>,
    offline: Option<bool>,
    offline_waiting: Option<i64>,
    health: Option<String>,
    connected_waiting: Option<u64>,
    delivered: Option<bool>,
    waiting_sources: Option<Vec<String>>,
    held_segments: Option<Vec<solstone_linux::sync::HeldSegmentDocument>>,
    technical_expanded: Option<bool>,
    screen_on: Option<bool>,
    screen: Option<StateWord>,
    terminal_on: Option<bool>,
    terminal: Option<StateWord>,
    browsers_active: Option<bool>,
    browsers: Option<StateWord>,
    browsers_sub: Option<String>,
    obsidian_configured: Option<bool>,
    obsidian_vault_chosen: Option<bool>,
    obsidian: Option<StateWord>,
    obsidian_state: Option<solstone_linux::obsidian::State>,
    screenshots_configured: Option<bool>,
    screenshots: Option<StateWord>,
    screenshots_sub: Option<String>,
    folders_configured: Option<bool>,
    folders: Option<StateWord>,
    folders_sub: Option<String>,
    agent_sessions: Option<AgentSessionsStatus>,
    quiet_expanded: Option<bool>,
    add_more_search: Option<String>,
    discovery_vaults: Option<Vec<String>>,
    imports: Option<solstone_linux::import::ImportDocument>,
    import_discovery: Option<shell_model::discovery_model::ImportDiscoveryState>,
    mark: Option<MarkRenderDocument>,
    others: Option<Vec<solstone_linux::shared_sources::OtherVault>>,
    catalog: Option<SourcesCatalogDocument>,
    /// A synthetic tiles document, icons by content address, and an order.
    tiles: Option<solstone_linux::tiles::TilesDocument>,
    tile_icons: Option<std::collections::HashMap<String, Vec<u8>>>,
    home_order: Option<Vec<String>>,
    /// Frame hooks: open this card's menu, or draw a drag in progress.
    card_menu: Option<String>,
    lifted: Option<String>,
    drop_slot: Option<String>,
    screen_lock_unseen: Option<String>,
    screen_lock_details_expanded: Option<bool>,
}

use crate::takeout_photos::JournalSetup;
type TakeoutPhotosObserver = Rc<dyn Fn(Option<&str>, Option<JournalSetup>)>;
#[allow(dead_code)]
type TakeoutPhotosDispatcher = Rc<dyn Fn(&str, &str)>;

#[derive(Clone, Debug, PartialEq, Eq)]
struct DiscoveryPairingFingerprint {
    mark_words: Option<[String; 2]>,
    icon_names: Option<(String, String)>,
}

struct DeckRuntime {
    last_active_bg: BTreeSet<TileId>,
    agent_sessions_busy: BTreeSet<AgentSessionId>,
    agent_sessions_rpc_error: BTreeSet<AgentSessionId>,
    found_vaults: Vec<solstone_linux::obsidian::FoundVault>,
    vaults_scan_inflight: bool,
    browsers_held_custody: bool,
    browsers_custody_scan_inflight: bool,
    browsers_stale_grace: shell_model::BrowserStaleGrace,
    discovery_dismissed: bool,
    quiet_expanded: bool,
    placed_key: Option<(Vec<String>, i32)>,
    placed_visible: Vec<TileId>,
    quiet_render_key: Option<QuietRenderKey>,
    quiet_rows_by_id: BTreeMap<TileId, gtk::Button>,
    last_quiet_ids: Vec<TileId>,
    last_discovery_seen_key: Option<String>,
    discovery_seen_inflight_key: Option<String>,
    discovery_import_visible_cycle: bool,
    discovery_pairing_fingerprint: Option<DiscoveryPairingFingerprint>,
    discovery_pairing_gen: u64,
    discovery_unlocked_active: bool,
    discovery_busy: bool,
    discovery_in_flight: u32,
    discovery_cancelling: bool,
    discovery_action_seq: u64,
    discovery_transport_error: Option<String>,
    discovery_cancelled_notice: bool,
    discovery_stopped_folder: Option<String>,
    takeout_photos_observer: Option<TakeoutPhotosObserver>,
    deck_fixture: Option<DeckFixture>,
    rendered_waiting_rows: Vec<WaitingSourceTarget>,
    technical_details: TechnicalDetailsModel,
    technical_render_key: Option<TechnicalRenderKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaitingSourceTarget {
    Tile(TileId),
    #[cfg(feature = "glow")]
    Glow,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct TechnicalDetailsModel {
    items: Vec<solstone_linux::sync::HeldSegmentDocument>,
    confirming_key: Option<String>,
    removing_key: Option<String>,
    error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TechnicalRenderKey {
    items: Vec<solstone_linux::sync::HeldSegmentDocument>,
    confirming_key: Option<String>,
    removing_key: Option<String>,
    error: Option<String>,
    daemon_version: Option<String>,
    config_path: Option<String>,
}

impl TechnicalDetailsModel {
    fn sync_items(&mut self, items: Vec<solstone_linux::sync::HeldSegmentDocument>) {
        self.items = items;
        if let Some(ref key) = self.confirming_key
            && !self.items.iter().any(|item| item.segment_key == *key)
        {
            self.confirming_key = None;
        }
        if let Some(ref key) = self.removing_key
            && !self.items.iter().any(|item| item.segment_key == *key)
        {
            self.removing_key = None;
        }
    }

    fn begin_confirm(&mut self, key: String) {
        if self.removing_key.is_some() {
            return;
        }
        self.error = None;
        self.confirming_key = Some(key);
    }

    fn cancel_confirm(&mut self) {
        self.confirming_key = None;
        self.error = None;
    }

    fn begin_remove(&mut self, key: String) -> bool {
        if self.removing_key.is_some() || self.confirming_key.as_deref() != Some(key.as_str()) {
            return false;
        }
        self.error = None;
        self.removing_key = Some(key);
        true
    }

    fn finish_remove(&mut self, key: &str, ok: bool, error: Option<String>) {
        if self.removing_key.as_deref() == Some(key) {
            self.removing_key = None;
        }
        if ok {
            self.items.retain(|item| item.segment_key != key);
            if self.confirming_key.as_deref() == Some(key) {
                self.confirming_key = None;
            }
            self.error = None;
        } else {
            self.error = error;
        }
    }
}

fn visible_waiting_rows(waiting_sources: &[String]) -> Vec<WaitingSourceTarget> {
    let mut rows = Vec::new();
    let mut push_unique = |target: WaitingSourceTarget| {
        if !rows.contains(&target) {
            rows.push(target);
        }
    };
    for slug in waiting_sources {
        match slug.as_str() {
            "audio" => push_unique(WaitingSourceTarget::Tile(TileId::Audio)),
            "screen" | "activity" => push_unique(WaitingSourceTarget::Tile(TileId::Screen)),
            "terminal" => push_unique(WaitingSourceTarget::Tile(TileId::Terminal)),
            "browsers" => push_unique(WaitingSourceTarget::Tile(TileId::Browsers)),
            "obsidian" => push_unique(WaitingSourceTarget::Tile(TileId::Obsidian)),
            "screenshots" => push_unique(WaitingSourceTarget::Tile(TileId::Screenshots)),
            "folders" => push_unique(WaitingSourceTarget::Tile(TileId::Folders)),
            "claude_code" => push_unique(WaitingSourceTarget::Tile(TileId::ClaudeCode)),
            "codex" => push_unique(WaitingSourceTarget::Tile(TileId::Codex)),
            "import" => push_unique(WaitingSourceTarget::Tile(TileId::Import)),
            #[cfg(feature = "glow")]
            "glow" => push_unique(WaitingSourceTarget::Glow),
            _ => {}
        }
    }
    rows.sort_by_key(|target| match target {
        WaitingSourceTarget::Tile(TileId::Audio) => 0_u8,
        WaitingSourceTarget::Tile(TileId::Screen) => 1,
        WaitingSourceTarget::Tile(TileId::Terminal) => 2,
        WaitingSourceTarget::Tile(TileId::Browsers) => 3,
        WaitingSourceTarget::Tile(TileId::Obsidian) => 4,
        WaitingSourceTarget::Tile(TileId::Screenshots) => 5,
        WaitingSourceTarget::Tile(TileId::Folders) => 6,
        WaitingSourceTarget::Tile(TileId::ClaudeCode) => 7,
        WaitingSourceTarget::Tile(TileId::Codex) => 8,
        WaitingSourceTarget::Tile(TileId::Import) => 9,
        #[cfg(feature = "glow")]
        WaitingSourceTarget::Glow => 10,
    });
    rows
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ConnectedStatusPresentation {
    pill_label: String,
    pill_mark: MarkKind,
    lead_count: Option<String>,
    lead_text: String,
    lead_syncing: bool,
    soft: Option<String>,
}

fn connected_status_presentation(
    health: &str,
    connected_waiting: Option<u64>,
    import_surface: &shell_model::ImportStatusSurface,
) -> ConnectedStatusPresentation {
    if health == "journal-mark-held" {
        return ConnectedStatusPresentation {
            pill_label: text!("linux.copy.confirmyourjournalsmark").to_owned(),
            pill_mark: MarkKind::Ring,
            lead_count: None,
            lead_text: solstone_linux::copy::pairing_held().to_owned(),
            lead_syncing: false,
            soft: None,
        };
    }
    if let Some(word) = crate::copy_map::journal_word(health) {
        let pill_label = if crate::copy_map::let_go(health) {
            match connected_waiting {
                Some(count) if count > 0 => {
                    shell_model::count_line("linux.pill.refusedwaitingcount", count)
                }
                _ => word.as_str().to_owned(),
            }
        } else {
            word.as_str().to_owned()
        };
        return ConnectedStatusPresentation {
            pill_label,
            pill_mark: MarkKind::Ring,
            lead_count: None,
            lead_text: word.as_str().to_owned(),
            lead_syncing: false,
            soft: crate::copy_map::let_go(health).then(|| {
                solstone_linux::copy::CopyKey::PairingEndedBody
                    .as_str()
                    .to_owned()
            }),
        };
    }
    if health == "syncing" {
        return match connected_waiting {
            Some(count) if count > 0 => ConnectedStatusPresentation {
                pill_label: shell_model::count_line("linux.pill.syncingcount", count),
                pill_mark: MarkKind::Syncing,
                lead_count: Some(shell_model::grouped(count)),
                lead_text: text!("linux.copy.syncingjournal").to_owned(),
                lead_syncing: true,
                soft: None,
            },
            _ => ConnectedStatusPresentation {
                pill_label: text!("linux.pill.syncinglinger").to_owned(),
                pill_mark: MarkKind::Syncing,
                lead_count: None,
                lead_text: text!("linux.copy.syncingjournal").to_owned(),
                lead_syncing: true,
                soft: None,
            },
        };
    }
    if health == "waiting" {
        return match connected_waiting {
            Some(count) if count > 0 => ConnectedStatusPresentation {
                pill_label: shell_model::count_line("linux.pill.waitingcount", count),
                pill_mark: MarkKind::Ring,
                lead_count: Some(shell_model::grouped(count)),
                lead_text: text!("linux.copy.waitingtosync").to_owned(),
                lead_syncing: false,
                soft: Some(text!("linux.window.connected").to_owned()),
            },
            _ => ConnectedStatusPresentation {
                pill_label: text!("linux.pill.waitingunconfirmed").to_owned(),
                pill_mark: MarkKind::Ring,
                lead_count: None,
                lead_text: text!("linux.copy.waitingtosync").to_owned(),
                lead_syncing: false,
                soft: Some(text!("linux.window.connected").to_owned()),
            },
        };
    }
    ConnectedStatusPresentation {
        pill_label: import_surface.pill_label.clone(),
        pill_mark: pill_mark_kind(import_surface.pill_mark),
        lead_count: None,
        lead_text: import_surface.lead.clone(),
        lead_syncing: false,
        soft: import_surface.soft.clone(),
    }
}

fn should_suppress_import_status_row(doc: Option<&solstone_linux::import::ImportDocument>) -> bool {
    doc.is_some_and(|d| d.sending || d.waiting > 0)
}

struct DeckState {
    ui: Rc<Ui>,
    view: Rc<RefCell<View>>,
    seen_report: Rc<Cell<bool>>,
    daemon_up: Rc<Cell<Option<bool>>>,
    /// When the owner last turned audio on here.
    audio_asked: Cell<Option<Instant>>,
    selected: Rc<Cell<Option<SelectedPane>>>,
    row: Rc<Cell<ShelfRow>>,
    shelf_open: Rc<Cell<bool>>,
    page_open: Rc<Cell<bool>>,
    unpaired_status_requested: Rc<Cell<bool>>,
    /// Set when the first journal connects with memories waiting, until they've had their turn.
    first_fill: Cell<Option<journal_pane::FirstFill>>,
    /// How many were waiting when there was last no journal here.
    waited_for_journal: Cell<i64>,
    welcome_connect: Rc<Cell<bool>>,
    persisted_pairing_present: Rc<Cell<bool>>,
    service_wake: Rc<tokio::sync::Notify>,
    cached_config: Rc<RefCell<config::Config>>,
    offline_disk_facts: Rc<RefCell<OfflineDiskFacts>>,
    presence_probe: Rc<RefCell<PresenceProbeThrottle>>,
    catalog: Rc<RefCell<CatalogState>>,
    runtime: Rc<RefCell<DeckRuntime>>,
    tiles: Rc<RefCell<home_tiles::TilesState>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct OfflineDiskFacts {
    obsidian_configured: bool,
    obsidian_has_chosen_vault: bool,
    screenshots_configured: bool,
    folders_configured: bool,
}

fn refresh_offline_disk_facts(
    facts: &mut OfflineDiskFacts,
    snap: &ServiceSnap,
    config: &config::Config,
) {
    if snap.obsidian.is_none() {
        facts.obsidian_configured = solstone_linux::obsidian::configured_on_disk(&config.base_dir);
    }
    if snap.obsidian_vault_chosen.is_none() {
        facts.obsidian_has_chosen_vault =
            solstone_linux::obsidian::has_chosen_vault_on_disk(&config.base_dir);
    }
    if snap.screenshots.is_none() {
        facts.screenshots_configured =
            solstone_linux::screenshots::configured_on_disk(&config.state_dir());
    }
    if snap.folders.is_none() {
        facts.folders_configured = solstone_linux::folders::configured_on_disk(&config.state_dir());
    }
}

fn resolve_obsidian_configured(snap: &ServiceSnap, offline: &OfflineDiskFacts) -> bool {
    match snap.obsidian {
        Some(state) => !matches!(state, solstone_linux::obsidian::State::Off),
        None => offline.obsidian_configured,
    }
}

fn resolve_screenshots_configured(snap: &ServiceSnap, offline: &OfflineDiskFacts) -> bool {
    match snap.screenshots.as_ref() {
        Some(doc) => matches!(
            doc.mode,
            solstone_linux::screenshots::Mode::On | solstone_linux::screenshots::Mode::Choosing
        ),
        None => offline.screenshots_configured,
    }
}

fn resolve_folders_configured(snap: &ServiceSnap, offline: &OfflineDiskFacts) -> bool {
    match snap.folders.as_ref() {
        Some(doc) => doc
            .folders
            .iter()
            .any(|f| f.mode != solstone_linux::folders::FolderMode::Off),
        None => offline.folders_configured,
    }
}

fn resolve_obsidian_vault_chosen(snap: &ServiceSnap, offline: &OfflineDiskFacts) -> bool {
    snap.obsidian_vault
        || snap
            .obsidian_vault_chosen
            .unwrap_or(offline.obsidian_has_chosen_vault)
}

const PRESENCE_PROBE_STARTING_INTERVAL: Duration = Duration::from_secs(2);
/// How long audio that was just turned on may take before it reads as
/// unavailable: the sound server has to answer, and then the next poll.
const AUDIO_STARTS_WITHIN: Duration = Duration::from_secs(10);
const PRESENCE_PROBE_IDLE_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Default)]
struct PresenceProbeThrottle {
    cached: Option<(ServicePresence, Instant)>,
    generation: u64,
}

impl PresenceProbeThrottle {
    fn invalidate(&mut self) {
        self.cached = None;
        self.generation = self.generation.wrapping_add(1);
    }

    fn generation(&self) -> u64 {
        self.generation
    }

    fn cached_if_fresh(&self, starting_or_armed: bool, now: Instant) -> Option<ServicePresence> {
        let (presence, at) = self.cached?;
        let ttl = if starting_or_armed {
            PRESENCE_PROBE_STARTING_INTERVAL
        } else {
            PRESENCE_PROBE_IDLE_INTERVAL
        };
        (now.saturating_duration_since(at) < ttl).then_some(presence)
    }

    fn record_if_current(&mut self, generation: u64, presence: ServicePresence, now: Instant) {
        if self.generation == generation {
            self.cached = Some((presence, now));
        }
    }
}

struct View {
    service: ServiceReading,
    screen_on: bool,
    audio_on: bool,
    audio: StateWord,
    terminal_on: bool,
    screen: StateWord,
    screen_sub: ScreenSub,
    screen_start: Option<ScreenStartDocument>,
    screen_retry_seq: u64,
    audio_available: bool,
    activity_running: bool,
    terminal: StateWord,
    terminal_visible: bool,
    terminal_reason: Option<&'static str>,
    terminal_detail_reason: Option<&'static str>,
    terminal_can_retry: bool,
    browsers: StateWord,
    browsers_reason: Option<&'static str>,
    browsers_detail_reason: Option<&'static str>,
    browsers_room_full: bool,
    browsers_sub: Option<String>,
    obsidian: StateWord,
    obsidian_attention: Option<solstone_linux::obsidian::Attention>,
    screenshots: StateWord,
    screenshots_sub: Option<String>,
    folders: StateWord,
    folders_sub: Option<String>,
    agent_sessions: AgentSessionsStatus,
    claude_code: StateWord,
    codex: StateWord,
    claude_code_busy: bool,
    codex_busy: bool,
    claude_code_error: bool,
    codex_error: bool,
    intake: IntakeFile,
    pause: Option<PauseLeft>,
    paired: bool,
    /// The frame fixture names a journal. A live reading does not.
    fixture_mark: bool,
    /// The paired journal's mark, as the running app reports it.
    mark: Option<MarkRenderDocument>,
    /// Paired, and the service health is offline. A waiting count is separate.
    offline: bool,
    offline_waiting: Option<i64>,
    connected_health: String,
    connected_waiting: Option<u64>,
    waiting_sources: Vec<String>,
    held_segments: Vec<solstone_linux::sync::HeldSegmentDocument>,
    daemon_version: Option<String>,
    config_path: Option<String>,
    connection: Option<String>,
    last_reached: Option<String>,
    kept: KeptSize,
    activity_source: bool,
    activity_titles: bool,
    activity_urls: bool,
    activity_through_pause: bool,
    activity_only: bool,
    live_activity_only: bool,
    exclude_apps: usize,
    exclude_titles: usize,
    draw_cursor: bool,
    start_paused: bool,
    segment_interval: i64,
    journal_notice_alerts: Option<bool>,
    screen_lock_unseen: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ServiceReading {
    Checking,
    Answering,
    Stopped,
    Unavailable,
}

impl ServiceReading {
    fn unanswered(presence: Option<ServicePresence>) -> Self {
        match presence {
            Some(ServicePresence::Absent | ServicePresence::Inactive) => Self::Stopped,
            _ => Self::Unavailable,
        }
    }

    fn source_word(self) -> Option<StateWord> {
        match self {
            Self::Checking => Some(StateWord::Checking),
            Self::Answering => None,
            Self::Stopped => Some(StateWord::NotRunning),
            Self::Unavailable => Some(StateWord::Unavailable),
        }
    }

    fn status_line(self) -> Option<&'static str> {
        match self {
            Self::Checking => Some(shell_model::state_label(StateWord::Checking)),
            Self::Answering => None,
            Self::Stopped => Some(shell_model::state_label(StateWord::NotRunning)),
            Self::Unavailable => Some(text!("linux.copy.statusunavailable")),
        }
    }
}

#[derive(Clone)]
struct ServiceSnap {
    reading: ServiceReading,
    bus_owner: Option<String>,
    capture: String,
    capture_attention: bool,
    screen_start: Option<ScreenStartDocument>,
    screen_retry_seq: u64,
    audio_available: bool,
    effective_activity_only: Option<bool>,
    saved_switches: Option<(bool, bool, bool)>,
    activity_fault: bool,
    activity_source: bool,
    activity_through_pause: bool,
    durable: String,
    pending: bool,
    health: String,
    last_sync: Option<f64>,
    delivery_confirmed: bool,
    holds_uncounted: bool,
    has_refused: bool,
    queue: Option<i64>,
    waiting_sources: Vec<String>,
    held_segments: Vec<solstone_linux::sync::HeldSegmentDocument>,
    daemon_version: Option<String>,
    config_path: Option<String>,
    obsidian: Option<solstone_linux::obsidian::State>,
    obsidian_attention: Option<solstone_linux::obsidian::Attention>,
    obsidian_vault: bool,
    obsidian_vault_chosen: Option<bool>,
    others: Vec<solstone_linux::shared_sources::OtherVault>,
    screenshots: Option<solstone_linux::screenshots::ScreenshotsDocument>,
    folders: Option<solstone_linux::folders::FoldersDocument>,
    agent_sessions: AgentSessionsStatus,
    imports: Option<solstone_linux::import::ImportDocument>,
    import_discovery: Option<shell_model::discovery_model::ImportDiscoveryState>,
    takeout_photos_raw: Option<String>,
    kept: KeptSize,
    /// The running app's own pause: `Some(bounded)` while it is paused.
    pause_bounded: Option<bool>,
    mark: Option<MarkRenderDocument>,
    journal_notice_alerts: Option<bool>,
    screen_lock_unseen: Option<String>,
}

impl ServiceSnap {
    // A manual launch can override the manager's config path. Use the
    // answering app's settings without opening a path received over D-Bus.
    fn apply_remote_switches(&self, config: &mut config::Config) {
        if self.reading == ServiceReading::Answering
            && let Some(path) = &self.config_path
            && config.config_path() != std::path::Path::new(path)
            && let Some(values) = self.saved_switches
        {
            (
                config.desktop_capture,
                config.audio_capture,
                config.terminal,
            ) = values;
        }
    }

    fn activity_only(&self, saved: bool) -> bool {
        if self.reading == ServiceReading::Answering {
            self.effective_activity_only.unwrap_or(saved)
        } else {
            saved
        }
    }

    fn unread() -> Self {
        Self {
            reading: ServiceReading::Checking,
            bus_owner: None,
            capture: String::new(),
            capture_attention: false,
            screen_start: None,
            screen_retry_seq: 0,
            audio_available: false,
            effective_activity_only: None,
            saved_switches: None,
            activity_fault: false,
            activity_source: true,
            activity_through_pause: false,
            durable: String::new(),
            pending: false,
            health: String::new(),
            last_sync: None,
            delivery_confirmed: false,
            holds_uncounted: false,
            has_refused: false,
            queue: None,
            waiting_sources: Vec::new(),
            held_segments: Vec::new(),
            daemon_version: None,
            config_path: None,
            obsidian: None,
            obsidian_attention: None,
            obsidian_vault: false,
            obsidian_vault_chosen: None,
            others: Vec::new(),
            screenshots: None,
            folders: None,
            agent_sessions: AgentSessionsStatus::default(),
            imports: None,
            import_discovery: None,
            takeout_photos_raw: None,
            kept: KeptSize::default(),
            pause_bounded: None,
            mark: None,
            journal_notice_alerts: None,
            screen_lock_unseen: None,
        }
    }

    fn confirm_alerts(&mut self, owner: &str, confirmed: bool) {
        if self.bus_owner.as_deref() == Some(owner) && self.journal_notice_alerts.is_some() {
            self.journal_notice_alerts = Some(confirmed);
        }
    }

    fn withdraw(&mut self, presence: Option<ServicePresence>) {
        *self = Self {
            reading: ServiceReading::unanswered(presence),
            mark: self.mark.take(),
            ..Self::unread()
        };
    }
}

const HOME_TILES: [TileId; 10] = [
    TileId::Screen,
    TileId::Terminal,
    TileId::Browsers,
    TileId::Obsidian,
    TileId::Screenshots,
    TileId::Folders,
    TileId::ClaudeCode,
    TileId::Codex,
    TileId::Audio,
    TileId::Import,
];

const STATUS_SOURCES: [TileId; 7] = [
    TileId::Audio,
    TileId::Screen,
    TileId::Terminal,
    TileId::Browsers,
    TileId::Obsidian,
    TileId::Screenshots,
    TileId::Folders,
];

struct TileWidgets {
    root: Card,
    word: gtk::Label,
    sub: gtk::Label,
    mark: gtk::DrawingArea,
    switch: Option<gtk::Switch>,
    a11y: Option<gtk::Label>,
    /// The card's spoken description, where a move is announced.
    hint: gtk::Label,
    id: TileId,
}

struct FactWidgets {
    id: TileId,
    row: gtk::Button,
    /// The row's spoken name: the source, then its facts.
    a11y: gtk::Label,
    so_far: gtk::Label,
    last: gtk::Label,
}

pub fn mount(window: &gtk::ApplicationWindow, chrome: &Chrome) {
    install_deck_css(window);
    let seen_report = Rc::new(Cell::new(false));
    let daemon_up = Rc::new(Cell::new(None));
    let snap = Rc::new(RefCell::new(ServiceSnap::unread()));
    SERVICE.with(|slot| *slot.borrow_mut() = Some(Rc::clone(&snap)));
    HOST_UP.with(|cell| cell.set(None));

    let deck_fixture = load_deck_fixture();
    let catalog_fixture =
        load_catalog_fixture().or_else(|| deck_fixture.as_ref().and_then(|fx| fx.catalog.clone()));
    let initial_catalog = CatalogState {
        doc: catalog_fixture.clone(),
        fixture_locked: catalog_fixture.is_some(),
        ..CatalogState::default()
    };
    let initial_tiles = deck_fixture
        .as_ref()
        .and_then(|fx| {
            let doc = fx.tiles.clone()?;
            Some(home_tiles::TilesState::fixture(
                doc,
                fx.tile_icons.clone().unwrap_or_default(),
                fx.home_order.clone(),
            ))
        })
        .unwrap_or_default();
    let config_now = load_cached_config();
    let initial_dismissed = if deck_fixture
        .as_ref()
        .is_some_and(|fx| fx.discovery_vaults.is_some())
    {
        false
    } else {
        solstone_linux::obsidian::discovery_dismissed(&config_now.state_dir())
    };
    let initial_quiet_expanded = deck_fixture
        .as_ref()
        .and_then(|fx| fx.quiet_expanded)
        .unwrap_or(false);
    let initial_found_vaults = deck_fixture
        .as_ref()
        .and_then(|fx| fx.discovery_vaults.as_ref())
        .map(|names| {
            names
                .iter()
                .map(|name| solstone_linux::obsidian::FoundVault {
                    name: name.clone(),
                    path: format!("/tmp/{name}"),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let mut initial_browser_grace = shell_model::BrowserStaleGrace::default();
    let empty_busy = BTreeSet::new();
    let empty_errors = BTreeSet::new();
    let view = Rc::new(RefCell::new(read_view(
        &config_now,
        &seen_report,
        daemon_up.get(),
        deck_fixture.as_ref(),
        ReadViewRuntime {
            browsers_held_custody: false,
            browsers_was_active: false,
            browsers_stale_grace: &mut initial_browser_grace,
            agent_busy: &empty_busy,
            agent_errors: &empty_errors,
            audio_starting: false,
        },
    )));
    let welcome = (deck_fixture.is_none() && welcome::eligible(&config_now, &view.borrow().intake))
        .then(|| welcome::Welcome::new(config_now.state_dir()));
    if let Some(first) = &welcome {
        chrome.body.append(&first.scroll);
    }
    let selected: Rc<Cell<Option<SelectedPane>>> = Rc::new(Cell::new(None));
    let row = Rc::new(Cell::new(ShelfRow::Home));
    let shelf_open = Rc::new(Cell::new(false));
    let page_open = Rc::new(Cell::new(false));

    let greet = gtk::Label::new(Some(shell_model::greeting_now()));
    greet.add_css_class("sol-greet");
    greet.add_css_class("sol-display");
    greet.add_css_class("sol-ink");
    greet.set_halign(gtk::Align::Start);
    greet.set_xalign(0.0);
    let pause_line = gtk::Label::new(None);
    pause_line.add_css_class("sol-faint");
    pause_line.set_halign(gtk::Align::Start);
    pause_line.set_visible(false);
    // An app the window finds not running gets its start control here, with what
    // starting it does. Opening the window alone never starts intake.
    let start_note = gtk::Label::new(None);
    start_note.add_css_class("sol-faint");
    start_note.set_halign(gtk::Align::Start);
    start_note.set_xalign(0.0);
    crate::format::wrap_label(&start_note);
    start_note.set_visible(false);
    let greet_text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    greet_text.add_css_class("sol-sky");
    greet_text.append(&greet);
    greet_text.append(&pause_line);
    greet_text.append(&start_note);

    let (pill, pill_mark, pill_label) = status_pill();
    let greet_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    greet_row.append(&greet_text);
    greet_text.set_hexpand(true);
    let greet_actions = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    greet_actions.set_halign(gtk::Align::End);
    greet_row.append(&greet_actions);
    let (pause_button, resume_button) = pause_controls();
    let start_button = gtk::Button::with_label(solstone_linux::copy::CopyKey::ActionStart.as_str());
    start_button.add_css_class("sol-pill");
    start_button.set_halign(gtk::Align::Start);
    start_button.set_visible(false);
    // The paused greeting is two lines. The pills keep their own height beside it.
    for widget in [
        start_button.upcast_ref::<gtk::Widget>(),
        pause_button.upcast_ref(),
        resume_button.upcast_ref(),
        pill.upcast_ref(),
    ] {
        widget.set_valign(gtk::Align::Center);
    }
    greet_actions.append(&start_button);
    greet_actions.append(&pause_button);
    greet_actions.append(&resume_button);
    greet_actions.append(&pill);

    let grid = gtk::Grid::new();
    grid.set_column_spacing(12);
    grid.set_row_spacing(12);
    grid.set_column_homogeneous(true);
    grid.set_hexpand(true);
    grid.set_valign(gtk::Align::Start);

    let tiles = HOME_TILES.map(|id| make_source_tile(id, &view.borrow()));
    let (add_more, ..) = make_tile(text!("linux.window.addmore"), GLYPH_PLUS, None, true);

    // Gentle, dismissible local Obsidian discovery card (Home deck only).
    let discovery_card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    discovery_card.add_css_class("sol-discovery-card");
    discovery_card.set_visible(false);
    let discovery_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    discovery_head.append(&glyph_widget_px(GLYPH_OBSIDIAN, 20));
    let discovery_title = gtk::Label::new(Some(text!("linux.home.discoveryobsidianheading")));
    discovery_title.add_css_class("sol-ink");
    discovery_title.add_css_class("sol-import-name");
    discovery_title.set_halign(gtk::Align::Start);
    discovery_title.set_xalign(0.0);
    crate::format::wrap_label(&discovery_title);
    discovery_head.append(&discovery_title);
    let discovery_body = note_label(None);
    discovery_body.add_css_class("sol-quiet");
    discovery_body.set_max_width_chars(60);
    discovery_body.set_visible(true);
    let discovery_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let discovery_turn_on = gtk::Button::with_label(text!("linux.home.discoveryturnon"));
    discovery_turn_on.add_css_class("sol-action");
    discovery_turn_on.add_css_class("sol-primary");
    let discovery_not_now = gtk::Button::with_label(text!("linux.home.discoverynotnow"));
    discovery_not_now.add_css_class("sol-action");
    discovery_actions.append(&discovery_turn_on);
    discovery_actions.append(&discovery_not_now);
    discovery_card.append(&discovery_head);
    discovery_card.append(&discovery_body);
    discovery_card.append(&discovery_actions);

    // Collapsible quiet fold for settled healthy background feeders (`settled > 2 || active >= 5`).
    let quiet_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    quiet_box.add_css_class("sol-quiet-fold");
    quiet_box.set_visible(false);
    let quiet_toggle = gtk::Button::new();
    quiet_toggle.add_css_class("sol-quiet-toggle");
    quiet_toggle.set_has_frame(false);
    quiet_toggle.set_halign(gtk::Align::Fill);
    let quiet_toggle_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let quiet_chevron_closed =
        glyph_widget_px(add_more_page::catalog_icon_paths("chevron-right"), 16);
    let quiet_chevron_open = glyph_widget_px(add_more_page::catalog_icon_paths("chevron-down"), 16);
    quiet_chevron_open.set_visible(false);
    let quiet_label = gtk::Label::new(None);
    quiet_label.add_css_class("sol-state");
    quiet_label.add_css_class("sol-faint");
    quiet_label.set_halign(gtk::Align::Start);
    quiet_label.set_hexpand(true);
    quiet_label.set_xalign(0.0);
    quiet_toggle_row.append(&quiet_chevron_closed);
    quiet_toggle_row.append(&quiet_chevron_open);
    quiet_toggle_row.append(&quiet_label);
    quiet_toggle.set_child(Some(&quiet_toggle_row));
    let quiet_rows = gtk::Box::new(gtk::Orientation::Vertical, 2);
    quiet_rows.set_visible(false);
    quiet_box.append(&quiet_toggle);
    quiet_box.append(&quiet_rows);

    let screen_lock_notice = make_screen_lock_notice();

    let deck_content = gtk::Box::new(gtk::Orientation::Vertical, 14);
    deck_content.add_css_class("sol-deck-content");
    deck_content.set_hexpand(true);
    deck_content.set_valign(gtk::Align::Start);
    deck_content.append(&screen_lock_notice.card);
    let journal_waiting = journal_pane::JournalWaitingRow::new();
    deck_content.append(&journal_waiting.root);
    deck_content.append(&grid);
    deck_content.append(&discovery_card);
    deck_content.append(&quiet_box);

    let built = make_pane();
    place_pane(&chrome.body, &built.root);
    let (journal, journal_row, journal_label, journal_mark) = journal_pill();
    journal.connect_clicked(|_| show_journal());
    journal.set_visible(false);

    let column = gtk::Box::new(gtk::Orientation::Vertical, 12);
    column.add_css_class("sol-deck-column");
    column.set_hexpand(true);
    column.set_vexpand(true);
    let deck_scroll = gtk::ScrolledWindow::new();
    deck_scroll.add_css_class("sol-deck-scroll");
    deck_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    deck_scroll.set_propagate_natural_height(false);
    deck_scroll.set_vexpand(true);
    deck_scroll.set_child(Some(&deck_content));
    column.append(&greet_row);
    column.append(&deck_scroll);
    let status_home = gtk::Button::with_label(text!("linux.window.home"));
    status_home.set_halign(gtk::Align::Start);
    status_home.add_css_class("flat");
    built.page.status.prepend(&status_home);
    let home_setup = welcome::primary_journal_actions();
    home_setup.add_css_class("sol-sky");
    home_setup.set_margin_top(6);
    home_setup.set_margin_bottom(8);
    home_setup.set_visible(false);
    deck_content.append(&home_setup);
    column.append(&journal);

    let other = gtk::Label::new(None);
    other.add_css_class("sol-sky");
    other.add_css_class("sol-name");
    other.add_css_class("sol-display");
    other.add_css_class("sol-ink");
    other.set_halign(gtk::Align::Start);
    other.set_valign(gtk::Align::Start);
    // The journal and help pages are built later, with the rest of the window.
    // The journal lands under the row's name. Help lands on its own card, which
    // carries its title.
    let journal_slot = page_slot();
    journal_slot.add_css_class("sol-pane");
    journal_slot.add_css_class("sol-flush");
    let help_slot = page_slot();
    help_slot.add_css_class("sol-pane");
    help_slot.add_css_class("sol-flush");
    let other_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    other_box.set_hexpand(true);
    other_box.set_vexpand(true);
    other_box.append(&other);
    other_box.append(&journal_slot);
    other_box.set_visible(false);
    SLOTS.with(|slot| *slot.borrow_mut() = Some((journal_slot.clone(), help_slot.clone())));
    OBSIDIAN_SLOT.with(|slot| *slot.borrow_mut() = Some(built.page.obsidian_extra.clone()));

    let shelf_button = named_icon_button(text!("linux.window.sidebar"));
    shelf_button.add_css_class("sol-glyph");
    shelf_button.set_has_frame(false);
    shelf_button.set_child(Some(&glyph_widget(GLYPH_SIDE)));
    shelf_button.set_visible(false);
    let (
        computer,
        notices_ui,
        cursor_switch,
        paused_switch,
        login_switch,
        login_note,
        segment_value,
        computer_note,
    ) = computer_page();
    let (updates, updates_journal_row, updates_journal) = updates_page();

    chrome.body.append(&column);
    chrome.body.append(&other_box);
    chrome.body.append(&computer);
    chrome.body.append(&updates);
    chrome.body.append(&help_slot);
    // The shelf glyph sits on the window, not in this slot.
    #[cfg(not(feature = "glow"))]
    chrome.header_extra.set_visible(false);
    place_shelf_button(&chrome.body, &shelf_button);

    let shelf_rows = fill_shelf(&chrome.shelf);

    #[cfg(feature = "glow")]
    let glow = glow::Panel::mount(window, chrome);
    let ui = Rc::new(Ui {
        #[cfg(feature = "glow")]
        glow,
        welcome,
        home_setup,
        status_home,
        ground: chrome.ground.clone(),
        window: window.clone(),
        shelf: chrome.shelf.clone(),
        body: chrome.body.clone(),
        deck_column: column,
        screen_lock_notice,
        grid: grid.clone(),
        discovery_card,
        discovery_body,
        quiet_box,
        quiet_toggle: quiet_toggle.clone(),
        quiet_chevron_closed,
        quiet_chevron_open,
        quiet_label,
        quiet_rows,
        other: other.clone(),
        other_box,
        journal_slot,
        help_slot,
        computer: computer.clone(),
        notices: notices_ui,
        updates,
        updates_journal_row,
        updates_journal,
        cursor: cursor_switch,
        start_paused: paused_switch,
        login: login_switch,
        login_note,
        login_saving: Cell::new(false),
        computer_note,
        computer_painting: Cell::new(false),
        tile_painting: Cell::new(false),
        segment: segment_value,
        pane: built.root.clone(),
        greet_row,
        greet_text,
        greet_actions,
        greet,
        pause_line,
        status_button: pill.clone(),
        pill_mark,
        pill_label,
        pause_button,
        resume_button,
        start_button,
        start_note,
        start: RefCell::new(StartUi::new()),
        switch_turns: SwitchTurns::default(),
        shelf_button: shelf_button.clone(),
        tiles,
        add_more,
        journal_pane: built.journal_pane,
        journal_waiting,
        sources_head: built.sources_head,
        facts: built.facts,
        journal_head: built.journal_head,
        lead_count: built.lead_count,
        lead_mark: built.lead_mark,
        lead: built.lead,
        connect: built.connect,
        soft: built.soft,
        waiting_section: built.waiting_section,
        waiting_list: built.waiting_list,
        kept_row: built.kept_row,
        kept: built.kept,
        connection_row: built.connection_row,
        connection: built.connection,
        reached_row: built.reached_row,
        reached: built.reached,
        technical_expander: built.technical_expander,
        technical_body: built.technical_body,
        unread: built.unread,
        page: built.page,
        import_attention: built.import_attention,
        import_attention_sub: built.import_attention_sub,
        import_attention_mark: built.import_attention_mark,
        import_attention_a11y: built.import_attention_a11y,
        shelf_rows,
        journal,
        journal_row,
        journal_label,
        journal_mark,
        journal_mark_shown: RefCell::new(None),
    });

    let initial_persisted_pairing = match deck_fixture.as_ref().and_then(|fx| fx.paired) {
        Some(paired) => paired,
        None => !solstone_linux::local_journal::app_pairing_is_absent(),
    };

    let initial_snap = effective_snap(deck_fixture.as_ref());
    let mut initial_offline_facts = OfflineDiskFacts::default();
    refresh_offline_disk_facts(&mut initial_offline_facts, &initial_snap, &config_now);

    let state = Rc::new(DeckState {
        ui: Rc::clone(&ui),
        view: Rc::clone(&view),
        seen_report: Rc::clone(&seen_report),
        daemon_up: Rc::clone(&daemon_up),
        audio_asked: Cell::new(None),
        selected: Rc::clone(&selected),
        row: Rc::clone(&row),
        shelf_open: Rc::clone(&shelf_open),
        page_open: Rc::clone(&page_open),
        unpaired_status_requested: Rc::new(Cell::new(false)),
        first_fill: Cell::new(None),
        waited_for_journal: Cell::new(0),
        welcome_connect: Rc::new(Cell::new(false)),
        persisted_pairing_present: Rc::new(Cell::new(initial_persisted_pairing)),
        service_wake: Rc::new(tokio::sync::Notify::new()),
        cached_config: Rc::new(RefCell::new(config_now)),
        offline_disk_facts: Rc::new(RefCell::new(initial_offline_facts)),
        presence_probe: Rc::new(RefCell::new(PresenceProbeThrottle::default())),
        catalog: Rc::new(RefCell::new(initial_catalog)),
        runtime: Rc::new(RefCell::new(DeckRuntime {
            last_active_bg: BTreeSet::new(),
            agent_sessions_busy: BTreeSet::new(),
            agent_sessions_rpc_error: BTreeSet::new(),
            found_vaults: initial_found_vaults,
            vaults_scan_inflight: false,
            browsers_held_custody: false,
            browsers_custody_scan_inflight: false,
            browsers_stale_grace: initial_browser_grace,
            discovery_dismissed: initial_dismissed,
            quiet_expanded: initial_quiet_expanded,
            placed_key: None,
            placed_visible: Vec::new(),
            quiet_render_key: None,
            quiet_rows_by_id: BTreeMap::new(),
            last_quiet_ids: Vec::new(),
            last_discovery_seen_key: None,
            discovery_seen_inflight_key: None,
            discovery_import_visible_cycle: false,
            discovery_pairing_fingerprint: None,
            discovery_pairing_gen: 0,
            discovery_unlocked_active: false,
            discovery_busy: false,
            discovery_in_flight: 0,
            discovery_cancelling: false,
            discovery_action_seq: 0,
            discovery_transport_error: None,
            discovery_cancelled_notice: false,
            discovery_stopped_folder: None,
            takeout_photos_observer: None,
            deck_fixture,
            rendered_waiting_rows: Vec::new(),
            technical_details: TechnicalDetailsModel::default(),
            technical_render_key: None,
        })),
        tiles: Rc::new(RefCell::new(initial_tiles)),
    });
    home_tiles::wire_source_cards(&state);

    // Notify catalog refresh-on-focus whenever the owner jumps to their journal from Import.
    {
        let catalog = Rc::clone(&state.catalog);
        ui.page.imports.set_on_journal_opened(Rc::new(move || {
            catalog.borrow_mut().dirty_on_focus = true;
        }));
    }

    // Wire import discovery UI actions directly onto ControlClient::import_discovery_action.
    {
        let state_disc = Rc::clone(&state);
        ui.page
            .imports
            .set_on_discovery_action(Rc::new(move |action, id| {
                dispatch_import_discovery_action(&state_disc, action, id);
            }));
    }

    // Mount the one-time in-place Google Takeout photos active-run and idle cards.
    {
        let dispatcher_slot: Rc<RefCell<Option<TakeoutPhotosDispatcher>>> =
            Rc::new(RefCell::new(None));
        let dispatch_ref = Rc::clone(&dispatcher_slot);
        let state_open_import = Rc::clone(&state);
        let state_open_updates = Rc::clone(&state);
        let tp_widget = crate::takeout_photos::TakeoutPhotosWidget::new(
            crate::takeout_photos::TakeoutPhotosStrings::live(),
            Rc::new(move |action, id| {
                if let Some(dispatch) = dispatch_ref.borrow().as_ref() {
                    dispatch(action, id);
                }
            }),
            Rc::new(move |import_id| {
                let state = Rc::clone(&state_open_import);
                glib::MainContext::default().spawn_local(async move {
                    if let Ok(client) = crate::dbus_session::session_client().await
                        && let Ok(reply) = crate::dbus_session::note_result(
                            &client,
                            client
                                .open_journal_at_path(&format!("/app/import/{import_id}"))
                                .await,
                        )
                        && crate::copy_map::map_open_journal_outcome(&reply).is_none()
                    {
                        state.catalog.borrow_mut().dirty_on_focus = true;
                    }
                });
            }),
            Rc::new(move || {
                show_shelf_row(&state_open_updates, ShelfRow::Updates);
            }),
        );
        state
            .ui
            .page
            .imports
            .takeout_photos_idle_slot
            .append(tp_widget.idle_widget());
        state
            .ui
            .page
            .imports
            .takeout_photos_idle_slot
            .set_visible(true);
        let widget_for_observer = tp_widget.clone();
        let state_for_observer = Rc::clone(&state);
        let dispatcher = attach_takeout_photos_slot(
            &state,
            tp_widget.active_widget(),
            Rc::new(move |raw, setup| {
                widget_for_observer.update(raw, setup);
                // Effective visibility includes the very slots we need to reveal.
                let active_vis = widget_for_observer.active_widget().get_visible();
                let idle_vis = widget_for_observer.idle_widget().get_visible();
                state_for_observer
                    .ui
                    .page
                    .imports
                    .takeout_photos_slot
                    .set_visible(active_vis);
                state_for_observer
                    .ui
                    .page
                    .imports
                    .takeout_photos_idle_slot
                    .set_visible(idle_vis);
            }),
        );
        *dispatcher_slot.borrow_mut() = Some(dispatcher);
    }

    // Tile click & keyboard activation (Enter, Space, or assistive tech).
    for tile in &ui.tiles {
        let id = tile.id;
        if let Some(switch) = &tile.switch {
            if let Some(which) = owner_switch(id) {
                wire_switch(switch, which, Rc::clone(&state));
            } else if let Some(agent) = AgentSessionId::from_tile(id) {
                wire_agent_tile_switch(switch, agent, Rc::clone(&state));
            }
        }
        let state_open = Rc::clone(&state);
        tile.root
            .connect_activated(move |_| open_tile(&state_open, id));
        let click = gtk::GestureClick::new();
        click.connect_released(|gesture, _, _, _| {
            if let Some(card) = gesture.widget().and_downcast::<Card>() {
                card.activate_card();
            }
        });
        tile.root.add_controller(click);
    }

    // Clickable `+ add more` tile.
    {
        let state_open = Rc::clone(&state);
        ui.add_more
            .connect_activated(move |_| open_add_more(&state_open));
        let click = gtk::GestureClick::new();
        click.connect_released(|gesture, _, _, _| {
            if let Some(card) = gesture.widget().and_downcast::<Card>() {
                card.activate_card();
            }
        });
        ui.add_more.add_controller(click);
    }

    // Gentle Obsidian discovery card actions.
    {
        let state_on = Rc::clone(&state);
        discovery_turn_on.connect_clicked(move |_| open_tile(&state_on, TileId::Obsidian));
        let state_dismiss = Rc::clone(&state);
        discovery_not_now.connect_clicked(move |_| {
            state_dismiss.runtime.borrow_mut().discovery_dismissed = true;
            let dir = state_dir();
            glib::MainContext::default().spawn_local(async move {
                let _ = gio::spawn_blocking(move || {
                    let _ = solstone_linux::obsidian::dismiss_discovery(&dir);
                })
                .await;
            });
            apply_layout(&state_dismiss);
        });
    }

    // Quiet fold toggle.
    {
        let state_toggle = Rc::clone(&state);
        quiet_toggle.connect_clicked(move |_| {
            {
                let mut rt = state_toggle.runtime.borrow_mut();
                rt.quiet_expanded = !rt.quiet_expanded;
            }
            apply_layout(&state_toggle);
        });
    }

    // Universal `+ add more` pane callbacks.
    {
        let state_open_local = Rc::clone(&state);
        let state_toggle_local = Rc::clone(&state);
        let state_choose_files = Rc::clone(&state);
        let state_open_journal = Rc::clone(&state);
        let state_retry = Rc::clone(&state);
        let state_journal_shelf = Rc::clone(&state);
        let state_close = Rc::clone(&state);
        ui.page.add_more.set_callbacks(AddMoreCallbacks {
            on_open_local: Rc::new(move |id| open_tile(&state_open_local, id)),
            on_toggle_local: Rc::new(move |which, on, switch| {
                switch.set_sensitive(false);
                let state = Rc::clone(&state_toggle_local);
                glib::MainContext::default().spawn_local(async move {
                    let done = toggle_owner_switch(&state, which, on).await;
                    switch.set_sensitive(true);
                    let terminal_on = done && which == OwnerSwitch::Terminal && on;
                    if terminal_on {
                        state.daemon_up.set(None);
                    }
                    refresh(&state);
                    if !done {
                        let saved = owner_switch_value(&state.view.borrow(), which);
                        state.ui.page.add_more.set_switch_silent(&switch, saved);
                    }
                    if terminal_on {
                        probe_daemon(Rc::clone(&state));
                    }
                });
            }),
            on_choose_files: Rc::new(move || {
                open_tile(&state_choose_files, TileId::Import);
                let imports = state_choose_files.ui.page.imports.clone();
                glib::idle_add_local_once(move || imports.open_file_picker());
            }),
            on_open_journal_path: Rc::new(move |path| {
                let state = Rc::clone(&state_open_journal);
                glib::MainContext::default().spawn_local(async move {
                    let opened = match crate::dbus_session::session_client().await {
                        Ok(client) => crate::dbus_session::note_result(
                            &client,
                            client.open_journal_at_path(&path).await,
                        )
                        .ok()
                        .is_some_and(|reply| {
                            crate::copy_map::map_open_journal_outcome(&reply).is_none()
                        }),
                        Err(_) => false,
                    };
                    if opened {
                        state.catalog.borrow_mut().dirty_on_focus = true;
                    } else {
                        state.ui.page.add_more.show_open_error();
                    }
                });
            }),
            on_retry_catalog: Rc::new(move || fetch_catalog(&state_retry, true)),
            on_create_journal: Rc::new(|| {
                crate::ui::open_setup(welcome::Destination::Create);
            }),
            on_connect_journal: Rc::new(|| {
                crate::ui::open_setup(welcome::Destination::Connect);
            }),
            on_open_journal_shelf: Rc::new(move || {
                show_shelf_row(&state_journal_shelf, ShelfRow::Journal)
            }),
            on_close: Rc::new(move || close_pane(&state_close, true)),
        });
        let state_add_more_home = Rc::clone(&state);
        ui.page
            .add_more
            .home
            .connect_clicked(move |_| close_pane(&state_add_more_home, true));
    }

    {
        let state_back = Rc::clone(&state);
        let back: Rc<dyn Fn()> = Rc::new(move || close_pane(&state_back, false));
        let state_pill = Rc::clone(&state);
        pill.connect_clicked(move |_| {
            let narrow =
                shell_model::width_class(state_pill.ui.window.width()) == WidthClass::Phone;
            if narrow && !state_pill.page_open.get() {
                state_pill.unpaired_status_requested.set(true);
                state_pill.page_open.set(true);
                state_pill.ui.journal_pane.root.set_visible(false);
                state_pill.ui.page.show_status();
                apply_layout(&state_pill);
            } else if !narrow && !state_pill.page_open.get() {
                state_pill.unpaired_status_requested.set(true);
                state_pill.ui.journal_pane.root.set_visible(false);
                state_pill.ui.page.show_status();
                apply_layout(&state_pill);
            } else {
                close_pane(&state_pill, false);
                if !narrow {
                    state_pill.unpaired_status_requested.set(true);
                    apply_layout(&state_pill);
                }
            }
        });
        let state_status = Rc::clone(&state);
        ui.status_home
            .connect_clicked(move |_| close_pane(&state_status, true));
        let state_close_btn = Rc::clone(&state);
        ui.page
            .close
            .connect_clicked(move |_| close_pane(&state_close_btn, true));
        let state_home_btn = Rc::clone(&state);
        ui.page
            .home
            .connect_clicked(move |_| close_pane(&state_home_btn, true));

        let escape = gtk::EventControllerKey::new();
        let state_escape = Rc::clone(&state);
        escape.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape
                && state_escape.page_open.get()
                && state_escape.row.get() == ShelfRow::Home
            {
                close_pane(&state_escape, true);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        window.add_controller(escape);
        wire_page_switch(&state);
        SHOW_HOME.with(|slot| *slot.borrow_mut() = Some(back));
    }

    {
        let state_tile = Rc::clone(&state);
        SHOW_TILE.with(|slot| {
            *slot.borrow_mut() = Some(Rc::new(move |tile| open_tile(&state_tile, tile)));
        });
        let weak_state = Rc::downgrade(&state);
        ACTIVE_STATE.with(|slot| *slot.borrow_mut() = Some(weak_state));
    }

    wire_screen_retry(&state);
    wire_browsers_discard(&state);

    {
        let state_open = Rc::clone(&state);
        ui.import_attention
            .connect_clicked(move |_| open_tile(&state_open, TileId::Import));
        let target = gtk::DropTarget::new(
            gtk::gdk::FileList::static_type(),
            gtk::gdk::DragAction::COPY,
        );
        target.set_types(&[gtk::gdk::FileList::static_type(), gio::File::static_type()]);
        let state_drop = Rc::clone(&state);
        target.connect_drop(move |_, value, _, _| {
            if effective_snap(state_drop.runtime.borrow().deck_fixture.as_ref())
                .imports
                .is_none()
            {
                return false;
            }
            let Some(paths) = crate::import_page::drop_paths(value) else {
                return false;
            };
            open_tile(&state_drop, TileId::Import);
            state_drop.ui.page.imports.add(paths);
            true
        });
        window.add_controller(target);
    }

    for shelf in &ui.shelf_rows {
        let which = shelf.which;
        let state_row = Rc::clone(&state);
        shelf
            .button
            .connect_clicked(move |_| show_shelf_row(&state_row, which));
    }
    {
        let state_journal = Rc::clone(&state);
        SHOW_JOURNAL.with(|slot| {
            *slot.borrow_mut() = Some(Rc::new(move || {
                show_shelf_row(&state_journal, ShelfRow::Journal);
            }));
        });
        let state_page = Rc::clone(&state);
        SHOWN_PAGE.set(Some(Rc::new(move || state_page.row.get())));
    }
    #[cfg(feature = "glow")]
    {
        let state_glow = Rc::clone(&state);
        ui.glow
            .fix
            .connect_clicked(move |_| show_shelf_row(&state_glow, ShelfRow::Glow));
    }

    {
        let state_shelf = Rc::clone(&state);
        shelf_button.connect_clicked(move |_| {
            state_shelf.shelf_open.set(!state_shelf.shelf_open.get());
            apply_layout(&state_shelf);
        });
    }

    {
        let weak = Rc::downgrade(&state);
        ui.journal_pane.open.connect_clicked(move |_| {
            let weak = weak.clone();
            let page = shown_page();
            crate::ui::open_journal(move |opened| {
                if !opened {
                    // It can take seconds. Someone who went on is not pulled back.
                    if shown_page() == page {
                        show_journal();
                    }
                } else if let Some(state) = weak.upgrade()
                    && state.first_fill.get().is_some_and(|fill| fill.emptied)
                {
                    state.first_fill.set(None);
                    apply_layout(&state);
                }
            });
        });
    }

    wire_pause(&state);
    wire_activity_save(&state);
    wire_computer(&state);

    apply_view(&state, &state.view.borrow());
    apply_shot_hooks(&state);
    apply_layout(&state);
    home_tiles::apply_frame_hooks(&state);

    let focus_window = window.clone();
    let state_focus = Rc::clone(&state);
    focus_window.connect_is_active_notify(move |window| {
        if window.is_active() {
            request_source_refresh(false);
            request_import_reconcile();
            let should_fetch = {
                let cat = state_focus.catalog.borrow();
                cat.dirty_on_focus
                    || cat
                        .fetched_at
                        .is_none_or(|at| at.elapsed() >= Duration::from_secs(3))
            };
            if should_fetch {
                fetch_catalog(&state_focus, true);
            }
            home_tiles::on_focus(&state_focus);
            maybe_scan_obsidian_vaults(&state_focus);
            maybe_scan_browser_custody(&state_focus);
            let snap = effective_snap(state_focus.runtime.borrow().deck_fixture.as_ref());
            maybe_record_discovery_seen(&state_focus, &snap);
        }
    });
    // Wire live window resize hooks so Welcome (400x480 compact adaptation) and Dedicated
    // Connect reflow immediately without waiting on the 2-second service poll.
    {
        let last_size = Rc::new(Cell::new((0i32, 0i32)));
        let resize_pending = Rc::new(Cell::new(false));
        let surface_hooked = Rc::new(Cell::new(false));
        let schedule_resize = {
            let state = Rc::clone(&state);
            let last_size = Rc::clone(&last_size);
            let resize_pending = Rc::clone(&resize_pending);
            Rc::new(move |w: i32, h: i32| {
                if w <= 1 || h <= 1 || last_size.get() == (w, h) {
                    return;
                }
                last_size.set((w, h));
                if resize_pending.replace(true) {
                    return;
                }
                let state = Rc::clone(&state);
                let resize_pending = Rc::clone(&resize_pending);
                glib::idle_add_local_once(move || {
                    resize_pending.set(false);
                    apply_layout(&state);
                    notify_ui_start_or_layout();
                });
            })
        };
        let sched_w = Rc::clone(&schedule_resize);
        focus_window.connect_default_width_notify(move |win| {
            sched_w(win.default_width(), win.default_height());
        });
        let sched_h = Rc::clone(&schedule_resize);
        focus_window.connect_default_height_notify(move |win| {
            sched_h(win.default_width(), win.default_height());
        });
        let sched_map = Rc::clone(&schedule_resize);
        focus_window.connect_map(move |window| {
            window.set_focus_visible(false);
            let none: Option<&gtk::Widget> = None;
            gtk::prelude::GtkWindowExt::set_focus(window, none);
            if !surface_hooked.replace(true)
                && let Some(surface) = window.surface()
            {
                let sched_surf = Rc::clone(&sched_map);
                surface.connect_layout(move |_, w, h| {
                    sched_surf(w, h);
                });
            }
            sched_map(window.width(), window.height());
        });
    }

    {
        let state_start = Rc::clone(&state);
        ui.start_button
            .connect_clicked(move |_| retry_service_start_for_state(&state_start));
    }

    {
        let state_refresh = Rc::clone(&state);
        REFRESH.with(|slot| {
            *slot.borrow_mut() = Some(Rc::new(move || {
                refresh(&state_refresh);
            }));
        });
    }

    maybe_scan_obsidian_vaults(&state);
    maybe_scan_browser_custody(&state);
    probe_daemon(Rc::clone(&state));
    watch_service(snap, state);
}

static CONFIG_CACHE: std::sync::OnceLock<config::ConfigCache> = std::sync::OnceLock::new();
static INTAKE_CACHE: std::sync::OnceLock<source_intake::IntakeCache> = std::sync::OnceLock::new();

fn load_cached_config() -> config::Config {
    CONFIG_CACHE
        .get_or_init(config::ConfigCache::new)
        .load(crate::window_paths())
}

fn read_cached_intake(path: &std::path::Path) -> IntakeFile {
    INTAKE_CACHE
        .get_or_init(source_intake::IntakeCache::new)
        .read_rows(path)
}

thread_local! {
    static SERVICE: RefCell<Option<Rc<RefCell<ServiceSnap>>>> = const { RefCell::new(None) };
    static HOST_UP: Cell<Option<bool>> = const { Cell::new(None) };
    static KEPT_LAST_MEASURED: Cell<Option<Instant>> = const { Cell::new(None) };
}

type ShowTileCallback = Rc<dyn Fn(TileId)>;

thread_local! {
    static SHOW_HOME: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    static SHOW_TILE: RefCell<Option<ShowTileCallback>> = const { RefCell::new(None) };
    static SHOW_JOURNAL: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    static SHOWN_PAGE: RefCell<Option<Rc<dyn Fn() -> ShelfRow>>> = const { RefCell::new(None) };
    static SLOTS: RefCell<Option<(gtk::Box, gtk::Box)>> = const { RefCell::new(None) };
    /// The Obsidian page's vault section, where the working flow lands.
    static OBSIDIAN_SLOT: RefCell<Option<gtk::Box>> = const { RefCell::new(None) };
    /// Repaint from the service snapshot, after a source answered the window.
    static REFRESH: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    /// `quit solstone` on help, shown while no panel menu carries it.
    static QUIT_ROW: RefCell<Option<gtk::Widget>> = const { RefCell::new(None) };
    static ACTIVE_STATE: RefCell<Option<std::rc::Weak<DeckState>>> = const { RefCell::new(None) };
    static UI_START_OR_LAYOUT_CB: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

pub(crate) fn register_ui_callbacks(on_start_or_layout: Rc<dyn Fn()>) {
    UI_START_OR_LAYOUT_CB.with(|slot| *slot.borrow_mut() = Some(on_start_or_layout));
}

fn notify_ui_start_or_layout() {
    let cb = UI_START_OR_LAYOUT_CB.with(|slot| slot.borrow().clone());
    if let Some(cb) = cb {
        cb();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ServiceStartPhase {
    Idle,
    Starting,
    Failed,
    Answering,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ServiceStartSnapshot {
    pub phase: ServiceStartPhase,
    pub detail: String,
}

pub(crate) fn start_snapshot() -> ServiceStartSnapshot {
    let mut snap = ServiceStartSnapshot {
        phase: ServiceStartPhase::Idle,
        detail: String::new(),
    };
    with_active_state(|state| {
        let reading = current_snap().reading;
        snap = state.ui.start.borrow().snapshot(reading);
    });
    snap
}

/// The line beside the start button, true to the owner's start at login choice.
pub(crate) fn start_disclosure() -> solstone_linux::copy::CopyKey {
    let mut at_login = true;
    with_active_state(|state| at_login = state.ui.start.borrow().at_login);
    disclosure_key(at_login)
}

pub(crate) fn retry_service_start() {
    with_active_state(retry_service_start_for_state);
}

pub(crate) fn window_width() -> i32 {
    let mut width = 1180;
    with_active_state(|state| {
        let measured = state.ui.window.width();
        width = if measured > 1 {
            measured
        } else {
            state.ui.window.default_width()
        };
    });
    width
}

pub(crate) fn is_welcome_connect() -> bool {
    let mut active = false;
    with_active_state(|state| active = state.welcome_connect.get());
    active
}

pub(crate) fn return_to_welcome() {
    with_active_state(|state| {
        state.welcome_connect.set(false);
        if let Some(first) = &state.ui.welcome {
            first.restore();
        }
        state.row.set(ShelfRow::Home);
        apply_layout(state);
        notify_ui_start_or_layout();
    });
}

pub(crate) fn begin_from_welcome_home() {
    with_active_state(|state| {
        state.welcome_connect.set(false);
        if let Some(first) = &state.ui.welcome {
            first.leave();
        }
        ensure_service_started_for_state(state);
        close_pane(state, false);
        notify_ui_start_or_layout();
    });
}

pub(crate) fn show_journal_setup(goal: welcome::Destination) {
    with_active_state(|state| match goal {
        welcome::Destination::Connect => {
            let from_welcome = state
                .ui
                .welcome
                .as_ref()
                .is_some_and(|w| w.scroll.get_visible());
            if from_welcome {
                if let Some(first) = &state.ui.welcome {
                    first.hide_temporarily();
                }
                state.welcome_connect.set(true);
            } else {
                state.welcome_connect.set(false);
                if let Some(first) = &state.ui.welcome {
                    first.leave();
                }
            }
            clear_browsers_discard_feedback(&state.ui.page);
            state.row.set(ShelfRow::Journal);
            if shelf_button_mode(state.ui.window.width()) {
                state.shelf_open.set(false);
            }
            ensure_service_started_for_state(state);
            apply_layout(state);
            notify_ui_start_or_layout();
        }
        welcome::Destination::Create => {
            state.welcome_connect.set(false);
            show_shelf_row(state, ShelfRow::Journal);
            notify_ui_start_or_layout();
        }
        welcome::Destination::Home => {
            begin_from_welcome_home();
        }
    });
}

fn with_active_state(f: impl FnOnce(&Rc<DeckState>)) {
    let state = ACTIVE_STATE.with(|slot| slot.borrow().as_ref().and_then(std::rc::Weak::upgrade));
    if let Some(state) = state {
        f(&state);
    }
}

pub(crate) fn obsidian_page_open() -> bool {
    ACTIVE_STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(std::rc::Weak::upgrade)
            .is_some_and(|state| {
                state.row.get() == ShelfRow::Home
                    && state.selected.get() == Some(SelectedPane::Tile(TileId::Obsidian))
            })
    })
}

fn open_waiting_tile(tile: TileId) {
    with_active_state(|state| open_tile(state, tile));
}

#[cfg(feature = "glow")]
fn open_waiting_glow() {
    with_active_state(|state| show_shelf_row(state, ShelfRow::Glow));
}

fn begin_confirm_held_segment(segment_key: String) {
    with_active_state(|state| {
        {
            let mut rt = state.runtime.borrow_mut();
            rt.technical_details.begin_confirm(segment_key);
        }
        paint_technical_details(state, &state.view.borrow());
    });
}

fn cancel_confirm_held_segment() {
    with_active_state(|state| {
        {
            let mut rt = state.runtime.borrow_mut();
            rt.technical_details.cancel_confirm();
        }
        paint_technical_details(state, &state.view.borrow());
    });
}

fn confirm_remove_held_segment(segment_key: String) {
    with_active_state(|state| {
        let started = {
            let mut rt = state.runtime.borrow_mut();
            rt.technical_details.begin_remove(segment_key.clone())
        };
        if !started {
            return;
        }
        paint_technical_details(state, &state.view.borrow());

        let key_for_task = segment_key;
        glib::MainContext::default().spawn_local(async move {
            let ok = match crate::dbus_session::session_client().await {
                Ok(client) => crate::dbus_session::note_result(
                    &client,
                    client.remove_held_segment(&key_for_task).await,
                )
                .ok()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .is_some_and(|val| {
                    val.get("ok").and_then(serde_json::Value::as_bool) == Some(true)
                }),
                Err(_) => false,
            };
            with_active_state(|state| {
                let err = (!ok).then(|| held_segment_delete_failed_label().to_owned());
                {
                    let mut rt = state.runtime.borrow_mut();
                    rt.technical_details.finish_remove(&key_for_task, ok, err);
                }
                if ok {
                    SERVICE.with(|slot| {
                        if let Some(snap_cell) = slot.borrow().as_ref() {
                            snap_cell
                                .borrow_mut()
                                .held_segments
                                .retain(|item| item.segment_key != key_for_task);
                        }
                    });
                    state
                        .view
                        .borrow_mut()
                        .held_segments
                        .retain(|item| item.segment_key != key_for_task);
                }
                paint_technical_details(state, &state.view.borrow());
            });
            if ok {
                REFRESH.with(|slot| {
                    if let Some(refresh) = slot.borrow().as_ref() {
                        refresh();
                    }
                });
            }
        });
    });
}

/// The shelf row whose page is showing.
pub(crate) fn shown_page() -> Option<ShelfRow> {
    SHOWN_PAGE.with_borrow(|page| page.as_ref().map(|page| page()))
}

/// Open the journal row, where pairing lives.
pub fn show_journal() {
    SHOW_JOURNAL.with(|slot| {
        if let Some(show) = slot.borrow().as_ref() {
            show();
        }
    });
}

/// Put the journal and help pages under their shelf rows. `quit` is help's quit
/// row: it shows only while no panel menu carries `quit solstone`.
pub fn adopt_pages(
    journal: &impl IsA<gtk::Widget>,
    help: &impl IsA<gtk::Widget>,
    quit: &impl IsA<gtk::Widget>,
) {
    SLOTS.with(|slot| {
        if let Some((journal_slot, help_slot)) = slot.borrow().as_ref() {
            journal.set_vexpand(true);
            help.set_vexpand(true);
            journal_slot.append(journal);
            help_slot.append(help);
        }
    });
    quit.set_visible(quit_on_help());
    QUIT_ROW.with(|slot| *slot.borrow_mut() = Some(quit.as_ref().clone().upcast()));
    #[cfg(feature = "pseudo-locale")]
    apply_pseudo_page();
}

#[cfg(feature = "pseudo-locale")]
fn apply_pseudo_page() {
    let Ok(page) = std::env::var("SOLSTONE_PSEUDO_PAGE") else {
        return;
    };
    if page.is_empty() {
        return;
    }
    glib::timeout_add_local_once(Duration::from_millis(200), move || {
        with_active_state(|state| match page.as_str() {
            "welcome" | "home" | "home_tiles" => {}
            "connect" => show_journal_setup(welcome::Destination::Connect),
            "create_journal" => show_journal_setup(welcome::Destination::Create),
            "screen" => open_tile(state, TileId::Screen),
            "audio" => open_tile(state, TileId::Audio),
            "terminal" => open_tile(state, TileId::Terminal),
            "browsers" => open_tile(state, TileId::Browsers),
            "obsidian" => open_tile(state, TileId::Obsidian),
            "screenshots" => open_tile(state, TileId::Screenshots),
            "folders" => open_tile(state, TileId::Folders),
            "claude_code" => open_tile(state, TileId::ClaudeCode),
            "codex" => open_tile(state, TileId::Codex),
            "import" => open_tile(state, TileId::Import),
            "add_more" => open_add_more(state),
            "journal" => show_shelf_row(state, ShelfRow::Journal),
            "help" => show_shelf_row(state, ShelfRow::Help),
            #[cfg(feature = "glow")]
            "glow" => show_shelf_row(state, ShelfRow::Glow),
            #[cfg(feature = "glow")]
            "glow_guide" => glow_guide::present_replay(&state.ui.window),
            other => {
                eprintln!("unknown SOLSTONE_PSEUDO_PAGE: {other}");
                std::process::exit(2);
            }
        });
    });
}

/// Put the Obsidian flow (vaults found, choose a folder, the warning before the
/// first send, turn off) on the Obsidian page.
pub fn adopt_obsidian(section: &impl IsA<gtk::Widget>) {
    OBSIDIAN_SLOT.with(|slot| {
        if let Some(slot) = slot.borrow().as_ref() {
            slot.append(section);
        }
    });
}

/// The screenshots source answered: keep what it said and repaint.
pub fn take_screenshots(doc: solstone_linux::screenshots::ScreenshotsDocument) {
    SERVICE.with(|slot| {
        if let Some(snap) = slot.borrow().as_ref() {
            let mut snap = snap.borrow_mut();
            if snap.reading == ServiceReading::Answering {
                snap.screenshots = Some(doc);
            }
        }
    });
    refresh_now();
}

/// The folders source answered: keep what it said and repaint.
pub fn take_folders(doc: solstone_linux::folders::FoldersDocument) {
    SERVICE.with(|slot| {
        if let Some(snap) = slot.borrow().as_ref() {
            let mut snap = snap.borrow_mut();
            if snap.reading == ServiceReading::Answering {
                snap.folders = Some(doc);
            }
        }
    });
    refresh_now();
}

pub(crate) fn begin_agent_session_action(id: AgentSessionId) -> bool {
    let started = ACTIVE_STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(std::rc::Weak::upgrade)
            .is_some_and(|state| {
                let mut rt = state.runtime.borrow_mut();
                if rt.agent_sessions_busy.contains(&id) {
                    return false;
                }
                rt.agent_sessions_busy.insert(id);
                rt.agent_sessions_rpc_error.remove(&id);
                true
            })
    });
    if started {
        refresh_now();
    }
    started
}

pub(crate) fn finish_agent_session_action(id: AgentSessionId, status: AgentSessionsStatus) {
    SERVICE.with(|slot| {
        if let Some(snap) = slot.borrow().as_ref() {
            let mut snap = snap.borrow_mut();
            if snap.reading == ServiceReading::Answering {
                snap.agent_sessions = status;
            }
        }
    });
    with_active_state(|state| {
        let mut rt = state.runtime.borrow_mut();
        rt.agent_sessions_busy.remove(&id);
        rt.agent_sessions_rpc_error.remove(&id);
    });
    refresh_now();
}

pub(crate) fn fail_agent_session_action(id: AgentSessionId) {
    with_active_state(|state| {
        let mut rt = state.runtime.borrow_mut();
        rt.agent_sessions_busy.remove(&id);
        rt.agent_sessions_rpc_error.insert(id);
    });
    refresh_now();
}

pub(crate) fn refresh_now() {
    let refresh = REFRESH.with(|slot| slot.borrow().clone());
    if let Some(refresh) = refresh {
        refresh();
    }
}

/// The window carries quit while the panel menu is not up, the rule the header's
/// `pause` follows.
fn quit_on_help() -> bool {
    let host = HOST_UP.with(|cell| cell.get());
    shell_model::header_shows_pause(host == Some(true), host.is_none())
}

fn page_slot() -> gtk::Box {
    let slot = gtk::Box::new(gtk::Orientation::Vertical, 0);
    slot.add_css_class("sol-ink");
    slot.set_hexpand(true);
    slot.set_vexpand(true);
    slot.set_visible(false);
    slot
}

pub fn show_home() {
    SHOW_HOME.with(|slot| {
        if let Some(show) = slot.borrow().as_ref() {
            show();
        }
    });
}

pub fn show_tile(tile: TileId) {
    SHOW_TILE.with(|slot| {
        if let Some(show) = slot.borrow().as_ref() {
            show(tile);
        }
    });
}

#[allow(dead_code)]
pub fn show_screen() {
    show_tile(TileId::Screen);
}

#[cfg(feature = "glow")]
mod glow;
#[cfg(feature = "glow")]
mod glow_guide;
struct ScreenLockNoticeUi {
    card: gtk::Box,
    help_error: gtk::Label,
    details_expander: gtk::Expander,
    details_label: gtk::Label,
    visible_gen: Rc<Cell<u64>>,
    was_visible: Cell<bool>,
}

fn make_screen_lock_notice() -> ScreenLockNoticeUi {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    card.add_css_class("sol-lock-notice");
    card.set_visible(false);

    let body = gtk::Label::new(Some(text!("linux.home.screenlockunseen")));
    body.add_css_class("sol-ink");
    body.set_halign(gtk::Align::Fill);
    body.set_hexpand(true);
    body.set_xalign(0.0);
    crate::format::wrap_label(&body);
    body.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    body.set_width_chars(1);

    let help_button = gtk::Button::with_label(text!("linux.copy.gethelp"));
    help_button.set_has_frame(false);
    help_button.add_css_class("sol-link-btn");
    help_button.set_halign(gtk::Align::Start);

    let help_error = gtk::Label::builder()
        .accessible_role(gtk::AccessibleRole::Alert)
        .halign(gtk::Align::Fill)
        .hexpand(true)
        .xalign(0.0)
        .selectable(true)
        .visible(false)
        .build();
    help_error.add_css_class("sol-attn");
    crate::format::wrap_label(&help_error);
    help_error.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    help_error.set_width_chars(1);

    let visible_gen = Rc::new(Cell::new(0u64));
    {
        let card = card.clone();
        let help_error = help_error.clone();
        let visible_gen = Rc::clone(&visible_gen);
        help_button.connect_clicked(move |button| {
            let click_gen = visible_gen.get();
            let button = button.clone();
            let card = card.clone();
            let help_error = help_error.clone();
            let visible_gen = Rc::clone(&visible_gen);
            help_error.set_text("");
            help_error.set_visible(false);
            button.set_sensitive(false);
            glib::MainContext::default().spawn_local(async move {
                let opened =
                    crate::ui::open_link(solstone_linux::support::HELP_URL.to_owned()).await;
                button.set_sensitive(true);
                if !opened && card.is_visible() && visible_gen.get() == click_gen {
                    help_error.set_text(solstone_linux::copy::CopyKey::HelpLinkFailed.as_str());
                    help_error.set_visible(true);
                }
            });
        });
    }

    let details_expander = gtk::Expander::new(None);
    let details_title = gtk::Label::new(Some(text!("linux.window.technicaldetails")));
    details_title.add_css_class("sol-faint");
    details_expander.set_label_widget(Some(&details_title));
    details_expander.add_css_class("sol-faint");
    details_expander.add_css_class("sol-lock-technical");
    details_expander.set_expanded(false);

    let details_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    details_box.add_css_class("sol-lock-details-box");
    let details_label = gtk::Label::new(None);
    details_label.add_css_class("sol-ink");
    details_label.add_css_class("sol-lock-details-text");
    details_label.set_selectable(true);
    details_label.set_halign(gtk::Align::Fill);
    details_label.set_hexpand(true);
    details_label.set_xalign(0.0);
    crate::format::wrap_label(&details_label);
    details_label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    details_label.set_width_chars(1);
    details_box.append(&details_label);

    // GTK tries to focus a collapsed expander's selectable child when tabbing
    // past it. Attach the diagnostic inset only while expanded.
    let details_child = details_box.clone();
    details_expander.connect_expanded_notify(move |expander| {
        expander.set_child(expander.is_expanded().then_some(&details_child));
    });

    card.append(&body);
    card.append(&help_button);
    card.append(&help_error);
    card.append(&details_expander);

    ScreenLockNoticeUi {
        card,
        help_error,
        details_expander,
        details_label,
        visible_gen,
        was_visible: Cell::new(false),
    }
}

fn screen_lock_notice_report(service: ServiceReading, report: Option<&str>) -> Option<&str> {
    (service == ServiceReading::Answering)
        .then_some(report)
        .flatten()
        .filter(|text| !text.is_empty())
}

fn paint_screen_lock_notice(state: &DeckState, view: &View) {
    let notice = &state.ui.screen_lock_notice;
    let Some(report) = view.screen_lock_unseen.as_deref() else {
        if notice.was_visible.replace(false) {
            notice
                .visible_gen
                .set(notice.visible_gen.get().wrapping_add(1));
            notice.details_expander.set_expanded(false);
            notice.help_error.set_text("");
            notice.help_error.set_visible(false);
        }
        notice.card.set_visible(false);
        return;
    };
    notice.was_visible.set(true);
    if notice.details_label.text().as_str() != report {
        notice.details_label.set_text(report);
    }
    if let Some(expanded) = state
        .runtime
        .borrow()
        .deck_fixture
        .as_ref()
        .and_then(|fx| fx.screen_lock_details_expanded)
        && notice.details_expander.is_expanded() != expanded
    {
        notice.details_expander.set_expanded(expanded);
    }
    notice.card.set_visible(true);
}

struct Ui {
    welcome: Option<welcome::Welcome>,
    home_setup: gtk::Box,
    status_home: gtk::Button,
    ground: sun_bg::GroundControl,
    #[cfg(feature = "glow")]
    glow: glow::Panel,
    window: gtk::ApplicationWindow,
    shelf: gtk::Box,
    body: gtk::Box,
    deck_column: gtk::Box,
    screen_lock_notice: ScreenLockNoticeUi,
    grid: gtk::Grid,
    discovery_card: gtk::Box,
    discovery_body: gtk::Label,
    quiet_box: gtk::Box,
    quiet_toggle: gtk::Button,
    quiet_chevron_closed: gtk::Widget,
    quiet_chevron_open: gtk::Widget,
    quiet_label: gtk::Label,
    quiet_rows: gtk::Box,
    other: gtk::Label,
    other_box: gtk::Box,
    journal_slot: gtk::Box,
    help_slot: gtk::Box,
    computer: gtk::Box,
    notices: NoticeCardUi,
    updates: gtk::Box,
    updates_journal_row: gtk::Box,
    updates_journal: gtk::Label,
    cursor: gtk::Switch,
    start_paused: gtk::Switch,
    login: gtk::Switch,
    login_note: gtk::Label,
    login_saving: Cell<bool>,
    computer_note: gtk::Label,
    computer_painting: Cell<bool>,
    tile_painting: Cell<bool>,
    segment: gtk::Label,
    pane: gtk::Box,
    greet_row: gtk::Box,
    greet_text: gtk::Box,
    greet_actions: gtk::Box,
    greet: gtk::Label,
    pause_line: gtk::Label,
    status_button: gtk::Button,
    pill_mark: gtk::DrawingArea,
    pill_label: gtk::Label,
    pause_button: gtk::MenuButton,
    resume_button: gtk::Button,
    start_button: gtk::Button,
    start_note: gtk::Label,
    start: RefCell<StartUi>,
    switch_turns: SwitchTurns,
    connect: gtk::Box,
    shelf_button: gtk::Button,
    tiles: [TileWidgets; HOME_TILES.len()],
    add_more: Card,
    journal_pane: Rc<journal_pane::JournalPane>,
    journal_waiting: journal_pane::JournalWaitingRow,
    sources_head: gtk::Box,
    facts: [FactWidgets; STATUS_SOURCES.len()],
    journal_head: gtk::Label,
    lead_count: gtk::Label,
    lead_mark: gtk::DrawingArea,
    lead: gtk::Label,
    soft: gtk::Label,
    waiting_section: gtk::Box,
    waiting_list: gtk::Box,
    kept_row: gtk::Box,
    kept: gtk::Label,
    connection_row: gtk::Box,
    connection: gtk::Label,
    reached_row: gtk::Box,
    reached: gtk::Label,
    technical_expander: gtk::Expander,
    technical_body: gtk::Box,
    unread: gtk::Label,
    page: Page,
    import_attention: gtk::Button,
    import_attention_sub: gtk::Label,
    import_attention_mark: gtk::DrawingArea,
    import_attention_a11y: gtk::Label,
    shelf_rows: Vec<ShelfWidgets>,
    journal: gtk::Button,
    journal_row: gtk::Box,
    journal_label: gtk::Label,
    journal_mark: gtk::DrawingArea,
    /// The mark the pill is drawing now, so a repaint redraws only a new one.
    journal_mark_shown: RefCell<Option<MarkRenderDocument>>,
}

struct ShelfWidgets {
    button: gtk::Button,
    which: ShelfRow,
    badge: gtk::Widget,
}

struct Page {
    status: gtk::Box,
    box_: gtk::ScrolledWindow,
    add_more: AddMorePage,
    home: gtk::Button,
    glyphs: [(TileId, gtk::Widget); HOME_TILES.len()],
    verdict: gtk::Box,
    imports: crate::import_page::ImportPage,
    title: gtk::Label,
    mark: gtk::DrawingArea,
    word: gtk::Label,
    switch: gtk::Switch,
    reason: gtk::Label,
    next: gtk::Label,
    retry: gtk::Button,
    screen_retry_inflight: Rc<Cell<Option<u64>>>,
    terminal_retry_inflight: Rc<Cell<bool>>,
    breath: gtk::Label,
    sound: gtk::Label,
    so_far_row: gtk::Box,
    so_far: gtk::Label,
    last_row: gtk::Box,
    last: gtk::Label,
    screen_extra: gtk::Box,
    browsers_extra: gtk::Box,
    obsidian_extra: gtk::Box,
    known_vaults: gtk::Box,
    also_on: gtk::Box,
    vault_content: RefCell<Vec<String>>,
    screenshots: Rc<crate::screenshots_page::ScreenshotsSection>,
    folders: Rc<crate::folders_page::FoldersSection>,
    agent_sessions: Rc<crate::agent_sessions_page::AgentSessionsSection>,
    browsers_names: gtk::Label,
    browsers_discard_box: gtk::Box,
    browsers_discard_button: gtk::Button,
    browsers_discard_confirm: gtk::Box,
    browsers_discard_commit: gtk::Button,
    browsers_discard_cancel: gtk::Button,
    browsers_discard_feedback: gtk::Label,
    browsers_links_box: gtk::Box,
    activity: gtk::Switch,
    titles: gtk::Switch,
    urls: gtk::Switch,
    through_pause: gtk::Switch,
    activity_only: gtk::Switch,
    exclude_apps: gtk::Label,
    exclude_titles: gtk::Label,
    save: gtk::Button,
    save_note: gtk::Label,
    /// The owner changed a "goes along with it" switch that is not saved yet.
    edited: Rc<Cell<bool>>,
    close: gtk::Button,
    painting: Rc<Cell<bool>>,
}

impl Page {
    fn show_status(&self) {
        self.box_.set_visible(false);
        self.add_more.root.set_visible(false);
        self.status.set_visible(true);
    }

    fn show_add_more(&self, input: AddMoreInput) {
        self.add_more.update(input);
        self.status.set_visible(false);
        self.box_.set_visible(false);
        self.add_more.root.set_visible(true);
    }

    fn show_remote_vaults(&self, id: TileId, snap: &ServiceSnap) {
        use solstone_linux::{obsidian::State, shared_sources};
        let allowed = id == TileId::Obsidian
            && snap.reading == ServiceReading::Answering
            && snap.durable == "confirmed"
            && !snap.others.is_empty();
        let card = allowed && snap.obsidian == Some(State::Off);
        let facts = allowed
            && matches!(
                snap.obsidian,
                Some(
                    State::On
                        | State::Paused
                        | State::NeedsAttention
                        | State::WaitingForJournalUpdate
                )
            );
        self.known_vaults.set_visible(card);
        self.also_on.set_visible(facts);
        if !card && !facts {
            return;
        }
        let groups = shared_sources::by_device(&snap.others);
        let heading = shared_sources::heading(&snap.others);
        let mut content = vec![card.to_string(), heading.clone()];
        for group in &groups {
            content.push(group[0].cid.clone());
            content.push(group[0].device_type.clone().unwrap_or_default());
            content.extend(group.iter().map(|r| r.line(true)));
        }
        if *self.vault_content.borrow() == content {
            return;
        }
        *self.vault_content.borrow_mut() = content;
        let container = if card {
            &self.known_vaults
        } else {
            &self.also_on
        };
        while let Some(child) = container.first_child() {
            container.remove(&child);
        }
        if card {
            // The card's first line reads like the tile's state line: the same
            // marker, the same weight.
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let marker = mark_widget();
            apply_mark_kind(&marker, MarkKind::OtherDevice);
            row.append(&marker);
            let line = note_label(Some(&heading));
            line.add_css_class("sol-state");
            row.append(&line);
            container.append(&row);
        }
        for (index, vaults) in groups.iter().enumerate() {
            let device = vaults[0];
            if facts {
                let label = if index == 0 {
                    text!("linux.sharedsources.also")
                } else {
                    ""
                };
                // The label stays on one line beside a long value.
                let (row, value) = fact_row(&label.replace(' ', "\u{a0}"));
                value.set_text(&drawn_line(device, Some(&device.device), false));
                container.append(&row);
                continue;
            }
            if index > 0 {
                container.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            }
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            // The app's own glyphs: an icon theme may not carry a laptop or a
            // tablet, and a missing icon draws as a broken image.
            let glyph = glyph_widget_px(remote_device_glyph(device), 18);
            glyph.set_valign(gtk::Align::Start);
            glyph.set_margin_top(1);
            glyph.set_opacity(0.62);
            row.append(&glyph);
            let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
            let name = note_label(Some(&device.device));
            name.remove_css_class("sol-faint");
            name.add_css_class("sol-ink");
            name.add_css_class("sol-remote-device");
            lines.append(&name);
            for vault in vaults {
                let line = drawn_line(vault, None, true);
                if !line.is_empty() {
                    let label = note_label(Some(&line));
                    label.add_css_class("sol-quiet");
                    lines.append(&label);
                }
            }
            row.append(&lines);
            container.append(&row);
        }
    }

    fn show_tile(
        &self,
        id: TileId,
        view: &View,
        snap: &ServiceSnap,
        extra_staged: &[CatalogStagedReview],
        discovery_runtime: Option<&DeckRuntime>,
    ) {
        let word = if id == TileId::Import {
            view.service.source_word().unwrap_or(StateWord::Checking)
        } else {
            view.source_word(id)
        };
        for (source, glyph) in &self.glyphs {
            glyph.set_visible(*source == id);
        }
        self.title.set_text(shell_model::tile_name(id));
        self.verdict.set_visible(id != TileId::Import);
        let imports_shown = id == TileId::Import && snap.imports.is_some();
        self.imports.widget.set_visible(imports_shown);
        if imports_shown && let Some(imports) = &snap.imports {
            self.imports
                .refresh(imports, extra_staged, view.offline, &view.intake);
            self.imports
                .refresh_discovery(discovery_input_from_snap(snap, discovery_runtime));
        }
        self.word.set_text(shell_model::state_label(word));
        paint_word(&self.word, word);
        paint_mark(&self.mark, word);
        let (reason, next) = if id == TileId::Import && snap.imports.is_none() {
            (
                Some(
                    view.service
                        .status_line()
                        .unwrap_or(text!("linux.copy.statusunavailable"))
                        .to_owned(),
                ),
                None,
            )
        } else {
            page_reason(id, word, view)
        };
        set_fact(&self.reason, reason.as_deref());
        set_fact(&self.next, next.as_deref());
        let show_screen_retry = id == TileId::Screen && screen_retry_visible(word, view);
        let show_terminal_retry = id == TileId::Terminal
            && word == StateWord::NeedsAttention
            && view.service == ServiceReading::Answering
            && view.terminal_can_retry;
        if let Some(before) = self.screen_retry_inflight.get()
            && (view.screen_retry_seq != before || (id == TileId::Screen && !show_screen_retry))
        {
            self.screen_retry_inflight.set(None);
        }
        if id == TileId::Terminal && !show_terminal_retry {
            self.terminal_retry_inflight.set(false);
        }
        let show_retry = show_screen_retry || show_terminal_retry;
        let trying = (show_screen_retry && self.screen_retry_inflight.get().is_some())
            || (show_terminal_retry && self.terminal_retry_inflight.get());
        self.retry.set_visible(show_retry);
        self.retry.set_sensitive(!trying);
        self.retry.set_label(if trying {
            text!("linux.window.trying")
        } else {
            text!("linux.copy.tryagain")
        });
        self.breath.set_text(page_breath(id));
        let screen = id == TileId::Screen;
        self.sound.set_visible(id == TileId::Audio);
        self.screen_extra
            .set_visible(screen && view.service == ServiceReading::Answering);
        self.browsers_extra.set_visible(id == TileId::Browsers);
        let show_browsers_discard = id == TileId::Browsers
            && view.browsers_room_full
            && view.service == ServiceReading::Answering;
        self.browsers_discard_box.set_visible(show_browsers_discard);
        if !show_browsers_discard {
            self.browsers_discard_confirm.set_visible(false);
            if self.browsers_discard_feedback.has_css_class("sol-attn") {
                self.browsers_discard_feedback.remove_css_class("sol-attn");
                self.browsers_discard_feedback.set_visible(false);
            }
        }
        self.browsers_links_box
            .set_visible(id == TileId::Browsers && word == StateWord::ReadyToSetUp);
        self.show_remote_vaults(id, snap);
        self.obsidian_extra
            .set_visible(id == TileId::Obsidian && view.service == ServiceReading::Answering);
        // The screenshots and folders pages lay out their own reason, sentence and facts.
        // When they have no live document, show the common disk-backed history.
        let screenshots = id == TileId::Screenshots && snap.screenshots.is_some();
        self.screenshots.root.set_visible(screenshots);
        self.screenshots.set_shown(screenshots);
        let folders = id == TileId::Folders && snap.folders.is_some();
        self.folders.root.set_visible(folders);
        self.folders.set_shown(folders);
        let agent_id = AgentSessionId::from_tile(id);
        self.agent_sessions.root.set_visible(agent_id.is_some());
        if let Some(agent_id) = agent_id {
            let status = view.agent_sessions.source(agent_id);
            let (local_busy, local_error) = match agent_id {
                AgentSessionId::ClaudeCode => (view.claude_code_busy, view.claude_code_error),
                AgentSessionId::Codex => (view.codex_busy, view.codex_error),
            };
            self.agent_sessions.update(
                agent_id,
                status,
                view.pause.is_some(),
                view.service == ServiceReading::Answering,
                local_busy,
                local_error,
            );
        }
        self.breath.set_visible(true);
        if screenshots || folders || agent_id.is_some() {
            for label in [&self.reason, &self.next, &self.breath] {
                label.set_visible(false);
            }
        }
        let browser_names = view
            .browsers_sub
            .as_deref()
            .filter(|_| view.service == ServiceReading::Answering);
        if let Some(names) = browser_names {
            self.browsers_names.set_text(names);
            self.browsers_names.set_visible(true);
        } else {
            self.browsers_names.set_visible(false);
        }
        if let Some(row) = self.browsers_names.parent() {
            row.set_visible(browser_names.is_some());
        }
        let (so_far, last) = page_facts(id, &view.intake);
        let hide_facts = screenshots || folders || imports_shown || agent_id.is_some();
        set_fact(&self.so_far, so_far.as_deref());
        self.so_far_row.set_visible(so_far.is_some() && !hide_facts);
        set_fact(&self.last, last.as_deref());
        self.last_row.set_visible(last.is_some() && !hide_facts);
        // Browsers has no switch here, and Obsidian is turned on by choosing a vault
        // below, so neither shows one. Screenshots shows one once it has been on:
        // while it's set up, the confirm is what turns it on. Coding-agent sources
        // show an ON switch only once enabled so setup always passes through the
        // guidance warning and keep-on / import-once choice.
        let screenshots_switch = if screenshots {
            self.screenshots.switch()
        } else {
            None
        };
        let agent_switch = agent_id.and_then(|aid| {
            let status = view.agent_sessions.source(aid);
            status.enabled.then_some(true)
        });
        let switch_on = view.switch_on(id).or(screenshots_switch).or(agent_switch);
        self.switch.set_visible(switch_on.is_some());
        if let Some(on) = switch_on {
            if let Some(aid) = agent_id {
                let status = view.agent_sessions.source(aid);
                let local_busy = match aid {
                    AgentSessionId::ClaudeCode => view.claude_code_busy,
                    AgentSessionId::Codex => view.codex_busy,
                };
                self.switch.set_sensitive(
                    view.service == ServiceReading::Answering && !(status.busy || local_busy),
                );
            } else {
                self.switch
                    .set_sensitive(id != TileId::Screenshots || on || self.screenshots.can_start());
            }
            self.painting.set(true);
            paint_switch(&self.switch, on);
            self.painting.set(false);
        }
        // An unsaved change stays as the owner set it until they save.
        if !self.edited.get() {
            self.painting.set(true);
            paint_switch(&self.activity, view.activity_source);
            paint_switch(&self.titles, view.activity_titles);
            paint_switch(&self.urls, view.activity_urls);
            paint_switch(&self.through_pause, view.activity_through_pause);
            paint_switch(&self.activity_only, view.activity_only);
            self.painting.set(false);
        }
        self.exclude_apps.set_text(&count_label(view.exclude_apps));
        self.exclude_titles
            .set_text(&count_label(view.exclude_titles));
        self.status.set_visible(false);
        self.add_more.root.set_visible(false);
        self.box_.set_visible(true);
    }
}

/// A line on the page for another device, as drawn: the state and the time
/// never split, and a separator ends a line rather than starting one. The
/// device and vault names keep their own spaces, so a long name may wrap.
fn drawn_line(
    device: &solstone_linux::shared_sources::OtherVault,
    name: Option<&str>,
    include_detail: bool,
) -> String {
    let mut parts = device.detail_parts(include_detail);
    let named =
        usize::from(include_detail && device.vault.as_deref().is_some_and(|v| !v.is_empty()));
    for part in parts.iter_mut().skip(named) {
        *part = part.replace(' ', "\u{a0}");
    }
    name.map(str::to_owned)
        .into_iter()
        .chain(parts)
        .reduce(|line, part| solstone_linux::shared_sources::pair(&line, &part))
        .unwrap_or_default()
        .replace(" \u{b7}", "\u{a0}\u{b7}")
}

/// The tile's line for the most recent other device. A narrow tile wraps it at
/// a separator, never inside the name, the state or the time, and a very long
/// name gives way first, so the state and the time always show whole.
fn elsewhere_sub(device: &solstone_linux::shared_sources::OtherVault) -> String {
    const NAME_CHARS: usize = 20;
    let name = if device.device.chars().count() > NAME_CHARS {
        let kept: String = device.device.chars().take(NAME_CHARS - 1).collect();
        format!("{}\u{2026}", kept.trim_end())
    } else {
        device.device.clone()
    };
    std::iter::once(name)
        .chain(device.detail_parts(false))
        .map(|part| part.replace(' ', "\u{a0}"))
        .reduce(|line, part| solstone_linux::shared_sources::pair(&line, &part))
        .unwrap_or_default()
        // A separator stays with the part before it, so no line starts with one.
        .replace(" \u{b7}", "\u{a0}\u{b7}")
}

fn paint_switch(switch: &gtk::Switch, active: bool) {
    // Even setting the current value cancels GTK's pending toggle animation,
    // before it can emit state-set and mark the owner's edit. Leave it running.
    if switch.is_active() != active {
        switch.set_active(active);
    }
}

type BuiltTile = (
    Card,
    gtk::Label,
    gtk::Label,
    gtk::DrawingArea,
    Option<gtk::Switch>,
    Option<gtk::Label>,
    gtk::Label,
);

fn home_tile_name(id: TileId) -> &'static str {
    match id {
        TileId::Obsidian => text!("linux.window.obsidian"),
        _ => shell_model::tile_name(id),
    }
}

fn owner_switch(id: TileId) -> Option<OwnerSwitch> {
    match id {
        TileId::Screen => Some(OwnerSwitch::Screen),
        TileId::Audio => Some(OwnerSwitch::Audio),
        TileId::Terminal => Some(OwnerSwitch::Terminal),
        _ => None,
    }
}

fn make_source_tile(id: TileId, view: &View) -> TileWidgets {
    let on = view
        .switch_on(id)
        .or_else(|| AgentSessionId::from_tile(id).map(|_| false));
    let (root, word, sub, mark, switch, a11y, hint) =
        make_tile(home_tile_name(id), tile_glyph(id), on, false);
    if id == TileId::Import {
        word.set_visible(false);
        mark.set_visible(false);
        sub.set_text(text!("linux.window.files"));
        sub.set_visible(true);
    }
    TileWidgets {
        root,
        word,
        sub,
        mark,
        switch,
        a11y,
        hint,
        id,
    }
}

fn make_tile(name: &str, glyph: &str, switch_on: Option<bool>, dashed: bool) -> BuiltTile {
    // Every source tile and `+ add more` opens a pane, so keyboard and
    // assistive tech reach each one as a button.
    // A tile with a switch is named explicitly (see `name_switch_tile`), so
    // its name does not also take in the switch's.
    let (root, a11y, hint) =
        described_box_button(name == text!("linux.window.import") || switch_on.is_some());
    let (title, switch) = match switch_on {
        Some(_) => {
            let (title, switch) = title_and_switch(name);
            (title, Some(switch))
        }
        None => (gtk::Label::new(Some(name)), None),
    };
    let word = gtk::Label::new(Some(shell_model::state_label(StateWord::Checking)));
    if switch.is_some()
        && let Some(a11y) = &a11y
    {
        a11y.set_text(&switch_tile_name(name, &word));
    }
    root.add_css_class("sol-tile");
    if dashed {
        root.add_css_class("sol-dash");
    }
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    top.append(&glyph_widget(glyph));
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    top.append(&spacer);
    let switch = switch.zip(switch_on).map(|(switch, on)| {
        switch.set_active(on);
        switch.set_valign(gtk::Align::Center);
        switch.add_css_class("sol-switch");
        let eat = gtk::GestureClick::new();
        eat.connect_pressed(|gesture, _, _, _| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
        });
        switch.add_controller(eat);
        top.append(&switch);
        switch
    });
    title.add_css_class("sol-name");
    title.add_css_class("sol-display");
    title.add_css_class("sol-ink");
    title.set_halign(gtk::Align::Fill);
    title.set_xalign(0.0);
    crate::format::wrap_label(&title);
    title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    let state = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    state.set_hexpand(true);
    let mark = mark_widget();
    mark.set_valign(gtk::Align::Center);
    word.add_css_class("sol-state");
    word.add_css_class("sol-faint");
    word.set_halign(gtk::Align::Fill);
    word.set_hexpand(true);
    word.set_xalign(0.0);
    crate::format::wrap_label(&word);
    word.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    state.append(&mark);
    state.append(&word);
    if dashed {
        state.set_visible(false);
    }
    let sub = gtk::Label::new(if dashed {
        Some(text!("linux.home.addmoresub"))
    } else {
        None
    });
    sub.add_css_class("sol-faint");
    sub.set_xalign(0.0);
    // Fill the tile's width, so a wrapping line uses all of it.
    sub.set_halign(gtk::Align::Fill);
    crate::format::wrap_label(&sub);
    sub.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    sub.set_visible(dashed);
    root.append(&top);
    root.append(&title);
    root.append(&state);
    root.append(&sub);
    (root, word, sub, mark, switch, a11y, hint)
}

struct BuiltPane {
    root: gtk::Box,
    journal_pane: Rc<journal_pane::JournalPane>,
    sources_head: gtk::Box,
    facts: [FactWidgets; STATUS_SOURCES.len()],
    journal_head: gtk::Label,
    lead_count: gtk::Label,
    lead_mark: gtk::DrawingArea,
    lead: gtk::Label,
    connect: gtk::Box,
    soft: gtk::Label,
    waiting_section: gtk::Box,
    waiting_list: gtk::Box,
    kept_row: gtk::Box,
    kept: gtk::Label,
    connection_row: gtk::Box,
    connection: gtk::Label,
    reached_row: gtk::Box,
    reached: gtk::Label,
    technical_expander: gtk::Expander,
    technical_body: gtk::Box,
    unread: gtk::Label,
    page: Page,
    import_attention: gtk::Button,
    import_attention_sub: gtk::Label,
    import_attention_mark: gtk::DrawingArea,
    import_attention_a11y: gtk::Label,
}

fn make_pane() -> BuiltPane {
    let pane = gtk::Box::new(gtk::Orientation::Vertical, 0);
    pane.add_css_class("sol-pane");
    pane.set_overflow(gtk::Overflow::Hidden);
    pane.set_size_request(PANE_WIDTH, -1);

    let status_container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    status_container.set_vexpand(true);
    let status_scroll = gtk::ScrolledWindow::new();
    status_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    status_scroll.set_propagate_natural_width(false);
    status_scroll.set_vexpand(true);
    status_scroll.set_hexpand(true);
    let status = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let title = gtk::Label::new(Some(text!("linux.window.status")));
    title.add_css_class("sol-display");
    title.add_css_class("sol-pane-title");
    title.add_css_class("sol-ink");
    title.set_halign(gtk::Align::Start);
    let lead_count = gtk::Label::new(None);
    lead_count.add_css_class("sol-display");
    lead_count.add_css_class("sol-lead-count");
    lead_count.add_css_class("sol-ink");
    lead_count.set_halign(gtk::Align::Start);
    lead_count.set_visible(false);

    let lead_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    lead_row.set_halign(gtk::Align::Start);
    let lead_mark = mark_widget();
    lead_mark.set_visible(false);
    let lead = gtk::Label::new(Some(text!("linux.window.notpaired")));
    lead.add_css_class("sol-display");
    lead.add_css_class("sol-lead");
    lead.add_css_class("sol-ink");
    lead.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&lead);
    lead.set_max_width_chars(24);
    lead.set_xalign(0.0);
    lead_row.append(&lead_mark);
    lead_row.append(&lead);
    // Pairing stays on the journal page. This button does not open another flow.
    let connect = welcome::primary_journal_actions();
    let soft = gtk::Label::new(None);
    soft.add_css_class("sol-faint");
    soft.set_halign(gtk::Align::Start);
    soft.set_xalign(0.0);
    crate::format::wrap_label(&soft);
    soft.set_max_width_chars(32);
    soft.set_visible(false);
    status.append(&title);
    status.append(&lead_count);
    status.append(&lead_row);
    status.append(&connect);
    status.append(&soft);

    let waiting_section = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let waiting_head = section_label(text!("linux.window.whatiswaiting"));
    waiting_head.add_css_class("sol-rule");
    let waiting_list = gtk::Box::new(gtk::Orientation::Vertical, 2);
    waiting_section.append(&waiting_head);
    waiting_section.append(&waiting_list);
    waiting_section.set_visible(false);
    status.append(&waiting_section);

    let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    head.add_css_class("sol-rule");
    let sources = section_label(text!("linux.window.sources"));
    sources.set_hexpand(true);
    let so_far_head = gtk::Label::new(Some(text!("linux.window.sofar")));
    so_far_head.add_css_class("sol-section");
    so_far_head.add_css_class("sol-faint");
    so_far_head.set_halign(gtk::Align::End);
    so_far_head.set_xalign(1.0);
    let last_head = gtk::Label::new(Some(text!("linux.window.lasttakenin")));
    last_head.add_css_class("sol-section");
    last_head.add_css_class("sol-faint");
    last_head.set_halign(gtk::Align::End);
    last_head.set_xalign(1.0);
    last_head.set_justify(gtk::Justification::Right);
    crate::format::wrap_label(&last_head);
    last_head.set_max_width_chars(10);
    // One width for the column, however long the language's "2 min ago" is, so the
    // totals beside it line up.
    let last_column = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
    last_column.add_widget(&last_head);
    head.append(&sources);
    head.append(&so_far_head);
    head.append(&last_head);
    status.append(&head);

    let facts = STATUS_SOURCES.map(|id| {
        let fact = source_row(id);
        last_column.add_widget(&fact.last);
        status.append(&fact.row);
        fact
    });

    let (import_attention, import_attention_a11y) = labelled_button_dynamic();
    import_attention.add_css_class("sol-status-import");
    import_attention.set_has_frame(false);
    import_attention.set_halign(gtk::Align::Fill);
    let import_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    import_row.append(&import_attention_a11y);
    import_row.append(&glyph_widget(GLYPH_IMPORT));
    let import_lines = gtk::Box::new(gtk::Orientation::Vertical, 1);
    import_lines.set_hexpand(true);
    let import_title = gtk::Label::new(Some(text!("linux.window.import")));
    import_title.add_css_class("sol-ink");
    import_title.set_halign(gtk::Align::Start);
    import_title.set_xalign(0.0);
    let import_attention_sub = gtk::Label::new(None);
    import_attention_sub.add_css_class("sol-faint");
    import_attention_sub.add_css_class("sol-quiet");
    import_attention_sub.set_halign(gtk::Align::Start);
    import_attention_sub.set_xalign(0.0);
    crate::format::wrap_label(&import_attention_sub);
    import_lines.append(&import_title);
    import_lines.append(&import_attention_sub);
    let import_attention_mark = mark_widget();
    let import_chevron = gtk::Label::new(Some("›"));
    import_chevron.add_css_class("sol-faint");
    import_row.append(&import_lines);
    import_row.append(&import_attention_mark);
    import_row.append(&import_chevron);
    import_attention.set_child(Some(&import_row));
    import_attention.set_visible(false);
    status.append(&import_attention);

    let journal_head = section_label(text!("linux.window.yourjournal"));
    journal_head.add_css_class("sol-rule");
    status.append(&journal_head);
    let (kept_row, kept) = fact_row(text!("linux.window.keptonthiscomputer"));
    kept_row.set_visible(false);
    status.append(&kept_row);
    let (connection_row, connection) = fact_row(text!("linux.window.connection"));
    connection_row.set_visible(false);
    status.append(&connection_row);
    let (reached_row, reached) = fact_row(text!("linux.window.lastreached"));
    reached_row.set_visible(false);
    status.append(&reached_row);

    let technical_expander = gtk::Expander::new(Some(text!("linux.window.technicaldetails")));
    technical_expander.add_css_class("sol-row");
    technical_expander.add_css_class("sol-technical");
    technical_expander.set_expanded(false);
    let technical_body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    technical_body.set_margin_top(6);
    technical_body.set_margin_bottom(4);
    technical_expander.set_child(Some(&technical_body));
    status.append(&technical_expander);

    let unread = gtk::Label::new(None);
    unread.add_css_class("sol-faint");
    unread.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&unread);
    unread.set_visible(false);
    status.append(&unread);
    status_scroll.set_child(Some(&status));
    status_container.append(&status_scroll);
    pane.append(&status_container);

    let journal_pane = journal_pane::JournalPane::new();
    pane.append(&journal_pane.root);

    let page = make_source_page(status_container);
    pane.append(&page.box_);
    pane.append(&page.add_more.root);

    BuiltPane {
        root: pane,
        journal_pane,
        sources_head: head,
        facts,
        journal_head,
        lead_count,
        lead_mark,
        lead,
        connect,
        soft,
        waiting_section,
        waiting_list,
        kept_row,
        kept,
        connection_row,
        connection,
        reached_row,
        reached,
        technical_expander,
        technical_body,
        unread,
        page,
        import_attention,
        import_attention_sub,
        import_attention_mark,
        import_attention_a11y,
    }
}

/// A focusable box read as a button. GTK 4.6 has no call that changes an
/// accessible name or description later, so both come from hidden labels it
/// is `labelled-by` (when `labelled`) and `described-by`. The labels are the
/// box's first children and are never drawn.
fn described_box_button(labelled: bool) -> (Card, Option<gtk::Label>, gtk::Label) {
    let labelled_by = if labelled {
        r#"<relation name="labelled-by">sr</relation>"#
    } else {
        ""
    };
    let interface = format!(
        r#"<interface>
      <object class="GtkLabel" id="sr"><property name="visible">false</property></object>
      <object class="GtkLabel" id="hint"><property name="visible">false</property></object>
      <object class="SolCard" id="box">
        <accessibility>{labelled_by}<relation name="described-by">hint</relation></accessibility>
      </object>
    </interface>"#
    );
    // The builder finds the card's class by name.
    Card::static_type();
    let builder = gtk::Builder::from_string(&interface);
    let box_: Card = builder
        .object("box")
        .expect("described box interface names its box");
    let sr: gtk::Label = builder
        .object("sr")
        .expect("described box interface names its sr label");
    let hint: gtk::Label = builder
        .object("hint")
        .expect("described box interface names its hint label");
    if labelled {
        box_.append(&sr);
    }
    box_.append(&hint);
    (box_, labelled.then_some(sr), hint)
}

/// A tile's title and its switch, the switch labelled by the title. GTK 4.6
/// sets the relation only through GtkBuilder.
fn title_and_switch(name: &str) -> (gtk::Label, gtk::Switch) {
    let interface = r#"<interface>
      <object class="GtkLabel" id="title"/>
      <object class="GtkSwitch" id="switch">
        <accessibility><relation name="labelled-by">title</relation></accessibility>
      </object>
    </interface>"#;
    let builder = gtk::Builder::from_string(interface);
    let title: gtk::Label = builder
        .object("title")
        .expect("the tile interface names its title");
    let switch: gtk::Switch = builder
        .object("switch")
        .expect("the tile interface names its switch");
    title.set_label(name);
    (title, switch)
}

/// The name of a tile with a switch: its title and state word, as GTK would
/// read them from the tile without the switch.
fn switch_tile_name(name: &str, word: &gtk::Label) -> String {
    format!("{name} {}", word.text())
}

/// Keep a switch tile's name in step with its state word.
fn name_switch_tile(tile: &TileWidgets) {
    if tile.switch.is_some()
        && let Some(a11y) = &tile.a11y
    {
        a11y.set_text(&switch_tile_name(
            shell_model::tile_name(tile.id),
            &tile.word,
        ));
    }
}

/// GTK 4.6 dynamic accessible label for a button whose accessible name updates in place.
fn labelled_button_dynamic() -> (gtk::Button, gtk::Label) {
    let interface = r#"<interface>
      <object class="GtkLabel" id="sr"><property name="visible">false</property></object>
      <object class="GtkButton" id="button">
        <accessibility><relation name="labelled-by">sr</relation></accessibility>
      </object>
    </interface>"#;
    let builder = gtk::Builder::from_string(interface);
    let button: gtk::Button = builder
        .object("button")
        .expect("labelled button interface names its button");
    let sr: gtk::Label = builder
        .object("sr")
        .expect("labelled button interface names its sr label");
    (button, sr)
}

/// GTK 4.6 can set an explicit accessible name through GtkBuilder.
fn named_icon_button(name: &str) -> gtk::Button {
    let label = gtk::glib::markup_escape_text(name);
    let interface = format!(
        r#"<interface><object class="GtkButton" id="button">
          <accessibility><property name="label">{label}</property></accessibility>
        </object></interface>"#
    );
    let button: gtk::Button = gtk::Builder::from_string(&interface)
        .object("button")
        .expect("the icon button interface names its only object");
    button.set_tooltip_text(Some(name));
    button
}

/// A button whose visible caption and explicit accessible name differ (e.g. per-file
/// `review in your journal` -> `review export.zip in your journal`).
///
/// Sets the caption via an explicit child `GtkLabel` rather than `Button::set_label`,
/// because GTK4's `gtk_button_set_label` attaches a `labelled-by` relation to the
/// internal label that overrides the explicit accessible `label` property in AT-SPI.
pub(crate) fn labeled_button(visible_label: &str, accessible_label: &str) -> gtk::Button {
    let a11y = gtk::glib::markup_escape_text(accessible_label);
    let interface = format!(
        r#"<interface><object class="GtkButton" id="button">
          <accessibility><property name="label">{a11y}</property></accessibility>
        </object></interface>"#
    );
    let button: gtk::Button = gtk::Builder::from_string(&interface)
        .object("button")
        .expect("the labeled button interface names its only object");
    if !visible_label.is_empty() {
        set_button_caption(&button, visible_label);
    }
    button
}

/// A non-interactive container box with accessible role `group` and an explicit
/// accessible name set through GtkBuilder (for GTK 4.6 compatibility).
pub(crate) fn labeled_group_box(
    orientation: gtk::Orientation,
    spacing: i32,
    accessible_label: &str,
) -> gtk::Box {
    let a11y = gtk::glib::markup_escape_text(accessible_label);
    let interface = format!(
        r#"<interface><object class="GtkBox" id="box">
          <property name="accessible-role">group</property>
          <accessibility><property name="label">{a11y}</property></accessibility>
        </object></interface>"#
    );
    let box_: gtk::Box = gtk::Builder::from_string(&interface)
        .object("box")
        .expect("the labeled box interface names its only object");
    box_.set_orientation(orientation);
    box_.set_spacing(spacing);
    box_
}

/// Display a text caption inside a button without overwriting its accessible name.
fn set_button_caption(button: &gtk::Button, caption: &str) {
    let label = gtk::Label::new(Some(caption));
    button.set_child(Some(&label));
    button.add_css_class("text-button");
}

fn make_source_page(status: gtk::Box) -> Page {
    let page_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    page_box.add_css_class("sol-page");
    let home = gtk::Button::with_label(text!("linux.window.home"));
    home.add_css_class("sol-back");
    home.set_has_frame(false);
    home.set_halign(gtk::Align::Start);
    home.set_visible(false);
    page_box.append(&home);

    let page_top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let glyphs = HOME_TILES.map(|id| {
        let glyph = glyph_widget(tile_glyph(id));
        glyph.set_visible(false);
        page_top.append(&glyph);
        (id, glyph)
    });
    let title = gtk::Label::new(None);
    title.add_css_class("sol-name");
    title.add_css_class("sol-display");
    title.add_css_class("sol-ink");
    title.set_halign(gtk::Align::Start);
    title.set_hexpand(true);
    title.set_xalign(0.0);
    let close = named_icon_button(text!("linux.window.close"));
    set_button_caption(&close, "×");
    close.add_css_class("sol-glyph");
    close.set_has_frame(false);
    close.set_visible(false);
    page_top.append(&title);
    page_top.append(&close);
    page_box.append(&page_top);

    let known_vaults = gtk::Box::new(gtk::Orientation::Vertical, 8);
    known_vaults.add_css_class("sol-remote-card");
    known_vaults.set_visible(false);
    page_box.append(&known_vaults);

    let verdict = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let mark = mark_widget();
    let word = gtk::Label::new(None);
    word.add_css_class("sol-state");
    word.set_halign(gtk::Align::Start);
    let verdict_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    verdict_spacer.set_hexpand(true);
    let switch = gtk::Switch::new();
    switch.add_css_class("sol-switch");
    switch.set_valign(gtk::Align::Center);
    verdict.append(&mark);
    verdict.append(&word);
    verdict.append(&verdict_spacer);
    verdict.append(&switch);
    page_box.append(&verdict);

    let reason = note_label(None);
    let next = note_label(None);
    let retry = gtk::Button::with_label(text!("linux.copy.tryagain"));
    retry.add_css_class("sol-action");
    retry.set_halign(gtk::Align::Start);
    retry.set_visible(false);
    let breath = note_label(None);
    breath.set_visible(true);
    let sound = note_label(Some(screen_sound()));
    sound.add_css_class("sol-quiet");
    page_box.append(&reason);
    page_box.append(&next);
    page_box.append(&retry);
    page_box.append(&breath);
    page_box.append(&sound);

    let (so_far_row, so_far) = fact_row(text!("linux.window.sofar"));
    let (last_row, last) = fact_row(text!("linux.window.lasttakenin"));
    page_box.append(&so_far_row);
    page_box.append(&last_row);

    let (
        screen_extra,
        activity,
        titles,
        urls,
        through_pause,
        activity_only,
        exclude_apps,
        exclude_titles,
        save,
        save_note,
    ) = screen_settings();
    let (
        browsers_extra,
        browsers_names,
        browsers_discard_box,
        browsers_discard_button,
        browsers_discard_confirm,
        browsers_discard_commit,
        browsers_discard_cancel,
        browsers_discard_feedback,
        browsers_links_box,
    ) = browsers_settings();
    let obsidian_extra = obsidian_settings();
    page_box.append(&screen_extra);
    page_box.append(&browsers_extra);
    let also_on = gtk::Box::new(gtk::Orientation::Vertical, 3);
    also_on.set_visible(false);
    page_box.append(&also_on);
    page_box.append(&obsidian_extra);
    let screenshots = crate::screenshots_page::ScreenshotsSection::new();
    page_box.append(&screenshots.root);
    let folders = crate::folders_page::FoldersSection::new();
    page_box.append(&folders.root);
    let agent_sessions = crate::agent_sessions_page::AgentSessionsSection::new();
    page_box.append(&agent_sessions.root);
    let imports = crate::import_page::ImportPage::new();
    imports.widget.set_visible(false);
    page_box.append(&imports.widget);

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.add_css_class("sol-page");
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    // The page's own height must not become the window's height.
    scrolled.set_propagate_natural_height(false);
    scrolled.set_propagate_natural_width(false);
    scrolled.set_vexpand(true);
    scrolled.set_visible(false);
    scrolled.set_child(Some(&page_box));

    let add_more = AddMorePage::new();

    Page {
        status,
        box_: scrolled,
        add_more,
        home,
        glyphs,
        verdict,
        imports,
        title,
        mark,
        word,
        switch,
        reason,
        next,
        retry,
        screen_retry_inflight: Rc::new(Cell::new(None)),
        terminal_retry_inflight: Rc::new(Cell::new(false)),
        breath,
        sound,
        so_far_row,
        so_far,
        last_row,
        last,
        screen_extra,
        browsers_extra,
        obsidian_extra,
        known_vaults,
        also_on,
        vault_content: RefCell::new(Vec::new()),
        screenshots,
        folders,
        agent_sessions,
        browsers_names,
        browsers_discard_box,
        browsers_discard_button,
        browsers_discard_confirm,
        browsers_discard_commit,
        browsers_discard_cancel,
        browsers_discard_feedback,
        browsers_links_box,
        activity,
        titles,
        urls,
        through_pause,
        activity_only,
        exclude_apps,
        exclude_titles,
        save,
        save_note,
        edited: Rc::new(Cell::new(false)),
        close,
        painting: Rc::new(Cell::new(false)),
    }
}

fn screen_settings() -> (
    gtk::Box,
    gtk::Switch,
    gtk::Switch,
    gtk::Switch,
    gtk::Switch,
    gtk::Switch,
    gtk::Label,
    gtk::Label,
    gtk::Button,
    gtk::Label,
) {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let head = section_label(text!("linux.window.goesalongwithit"));
    head.add_css_class("sol-rule");
    box_.append(&head);
    let (activity_row, activity) = setting_row(solstone_linux::copy::settings_activity_source());
    let (titles_row, titles) = setting_row(solstone_linux::copy::settings_activity_titles());
    let (urls_row, urls) = setting_row(solstone_linux::copy::settings_activity_urls());
    let (pause_row, through_pause) =
        setting_row(solstone_linux::copy::settings_activity_through_pause());
    let (only_row, activity_only) = setting_row(solstone_linux::copy::settings_activity_only());
    box_.append(&activity_row);
    box_.append(&titles_row);
    box_.append(&urls_row);
    box_.append(&pause_row);
    box_.append(&note_label(Some(
        solstone_linux::copy::settings_activity_through_pause_help(),
    )));
    box_.append(&only_row);
    box_.append(&note_label(Some(
        solstone_linux::copy::settings_activity_only_help(),
    )));
    box_.append(&note_label(Some(
        solstone_linux::copy::settings_restart_help(),
    )));
    let save = gtk::Button::with_label(solstone_linux::copy::settings_save());
    save.add_css_class("sol-action");
    save.set_halign(gtk::Align::Start);
    box_.append(&save);
    let save_note = note_label(None);
    box_.append(&save_note);
    let left = section_label(text!("linux.window.leftout"));
    left.add_css_class("sol-rule");
    box_.append(&left);
    let (apps_row, exclude_apps) = fact_row(solstone_linux::copy::settings_activity_exclude_apps());
    let (titles_left, exclude_titles) =
        fact_row(solstone_linux::copy::settings_activity_exclude_titles());
    box_.append(&apps_row);
    box_.append(&titles_left);
    box_.append(&note_label(Some(
        solstone_linux::copy::settings_activity_private_windows_note(),
    )));
    (
        box_,
        activity,
        titles,
        urls,
        through_pause,
        activity_only,
        exclude_apps,
        exclude_titles,
        save,
        save_note,
    )
}

fn browsers_settings() -> (
    gtk::Box,
    gtk::Label,
    gtk::Box,
    gtk::Button,
    gtk::Box,
    gtk::Button,
    gtk::Button,
    gtk::Label,
    gtk::Box,
) {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let discard_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let discard_button = gtk::Button::with_label(text!("linux.window.browserdiscard"));
    discard_button.add_css_class("sol-action");
    discard_button.set_halign(gtk::Align::Start);
    discard_box.append(&discard_button);

    let discard_confirm = gtk::Box::new(gtk::Orientation::Vertical, 6);
    discard_confirm.append(&note_label(Some(browser_discard_confirm_label())));
    let confirm_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let discard_commit = gtk::Button::with_label(text!("linux.window.browserdiscardcommit"));
    discard_commit.add_css_class("sol-action");
    let discard_cancel = gtk::Button::with_label(solstone_linux::copy::obsidian_cancel());
    discard_cancel.add_css_class("sol-action");
    confirm_actions.append(&discard_commit);
    confirm_actions.append(&discard_cancel);
    discard_confirm.append(&confirm_actions);
    discard_confirm.set_visible(false);
    discard_box.append(&discard_confirm);
    discard_box.set_visible(false);
    box_.append(&discard_box);

    let discard_feedback = note_label(None);
    discard_feedback.set_visible(false);
    box_.append(&discard_feedback);

    let links_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    for (served, url) in solstone_linux::browser::status::store_links() {
        let link = gtk::LinkButton::with_label(url, served);
        link.set_halign(gtk::Align::Start);
        links_box.append(&link);
    }
    links_box.set_visible(false);
    box_.append(&links_box);

    let head = section_label(text!("linux.window.browsers"));
    head.add_css_class("sol-rule");
    box_.append(&head);
    box_.append(&note_label(Some(browsers_gap())));
    let (row, names) = fact_row(text!("linux.window.connected"));
    box_.append(&row);
    box_.set_visible(false);
    (
        box_,
        names,
        discard_box,
        discard_button,
        discard_confirm,
        discard_commit,
        discard_cancel,
        discard_feedback,
        links_box,
    )
}

/// The Obsidian page's vault section. It holds the working flow from the window's
/// pages, adopted here once they are built, which carries its own heading.
fn obsidian_settings() -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    box_.set_visible(false);
    box_
}

fn page_breath(id: TileId) -> &'static str {
    match id {
        TileId::Screen => screen_breath(),
        TileId::Audio => text!("linux.window.audiobreath"),
        TileId::Terminal => terminal_breath(),
        TileId::Browsers => browsers_breath(),
        TileId::Obsidian => solstone_linux::copy::obsidian_explain(),
        TileId::Screenshots => solstone_linux::copy::screenshots::d1(),
        TileId::Folders => solstone_linux::copy::folders::intro(),
        TileId::ClaudeCode => text!("linux.agents.claudecodebreath"),
        TileId::Codex => text!("linux.agents.codexbreath"),
        TileId::Import => solstone_linux::import::explanation(),
    }
}

fn screen_still_on_note(audio_available: bool, activity_running: bool) -> Option<String> {
    match (audio_available, activity_running) {
        (true, true) => Some(text!("linux.window.screenaudioandactivitystillon").to_owned()),
        (true, false) => Some(text!("linux.window.screenaudiostillon").to_owned()),
        (false, true) => Some(text!("linux.shell.activitystillon").to_owned()),
        (false, false) => None,
    }
}

fn screen_retry_visible(word: StateWord, view: &View) -> bool {
    if word != StateWord::NeedsAttention || view.service != ServiceReading::Answering {
        return false;
    }
    matches!(
        view.screen_start.as_ref().map(|doc| doc.state.as_str()),
        Some(
            "missing_elements"
                | "portal_declined"
                | "start_failed"
                | "desktop_unreachable"
                | "login_unavailable"
        )
    ) || matches!(
        view.screen_sub,
        ScreenSub::MissingPlugin
            | ScreenSub::SharingNotAllowed
            | ScreenSub::StartFailed
            | ScreenSub::DesktopUnreachable
            | ScreenSub::LoginUnavailable
            | ScreenSub::ActivityFailed
    )
}

fn page_reason(id: TileId, word: StateWord, view: &View) -> (Option<String>, Option<String>) {
    if id == TileId::Terminal
        && view.service == ServiceReading::Answering
        && matches!(word, StateWord::NeedsAttention | StateWord::ReadyToSetUp)
    {
        return (
            view.terminal_detail_reason
                .or(view.terminal_reason)
                .map(str::to_owned),
            None,
        );
    }
    if id == TileId::Screen
        && word == StateWord::Checking
        && view.service == ServiceReading::Answering
    {
        if view
            .screen_start
            .as_ref()
            .is_some_and(|doc| doc.state == "retrying")
        {
            return (
                Some(text!("linux.window.screenretrying").to_owned()),
                screen_still_on_note(view.audio_available, view.activity_running),
            );
        }
        return (None, None);
    }
    if id == TileId::Audio
        && word == StateWord::Unavailable
        && view.service == ServiceReading::Answering
    {
        return (
            Some(text!("linux.window.audiounavailable").to_owned()),
            None,
        );
    }
    if id == TileId::Audio && view.live_activity_only {
        return (
            Some(text!("linux.window.audioactivityonly").to_owned()),
            None,
        );
    }
    if word != StateWord::NeedsAttention {
        return (None, None);
    }
    match id {
        TileId::Screen => {
            if view.screen_sub == ScreenSub::ActivityFailed {
                return (
                    Some(text!("linux.window.screenactivityfailed").to_owned()),
                    None,
                );
            }
            let Some(doc) = view.screen_start.as_ref() else {
                let reason = match view.screen_sub {
                    ScreenSub::DesktopUnreachable => text!("linux.window.screenunreachabledetail"),
                    ScreenSub::LoginUnavailable => {
                        text!("linux.window.screenloginunavailabledetail")
                    }
                    ScreenSub::StartFailed => text!("linux.window.screenstartfailed"),
                    _ => screen_waiting(),
                };
                let next = if matches!(view.screen_sub, ScreenSub::StartFailed) {
                    screen_still_on_note(view.audio_available, view.activity_running)
                } else {
                    None
                };
                return (Some(reason.to_owned()), next);
            };
            match doc.state.as_str() {
                "missing_elements" => {
                    let elements = doc.missing_elements.join(", ");
                    let reason = if elements.is_empty() {
                        text!("linux.window.screenstartfailed").to_owned()
                    } else if doc.pipewire {
                        message!(
                            "linux.window.screenmissingelements",
                            "elements" => elements.as_str()
                        )
                    } else {
                        message!(
                            "linux.window.screenmissingelementsx11",
                            "elements" => elements.as_str()
                        )
                    };
                    (
                        Some(reason),
                        screen_still_on_note(view.audio_available, view.activity_running),
                    )
                }
                "portal_declined" => (
                    Some(text!("linux.window.screensharingnotallowed").to_owned()),
                    screen_still_on_note(view.audio_available, view.activity_running),
                ),
                "start_failed" => (
                    Some(text!("linux.window.screenstartfailed").to_owned()),
                    screen_still_on_note(view.audio_available, view.activity_running),
                ),
                "desktop_unreachable" => (
                    Some(text!("linux.window.screenunreachabledetail").to_owned()),
                    None,
                ),
                "login_unavailable" => (
                    Some(text!("linux.window.screenloginunavailabledetail").to_owned()),
                    None,
                ),
                _ => (Some(screen_waiting().to_owned()), None),
            }
        }
        TileId::Terminal => (
            view.terminal_detail_reason
                .or(view.terminal_reason)
                .map(str::to_owned),
            None,
        ),
        TileId::Browsers => (
            view.browsers_detail_reason
                .or(view.browsers_reason)
                .map(str::to_owned),
            None,
        ),
        TileId::Obsidian
        | TileId::Screenshots
        | TileId::Folders
        | TileId::ClaudeCode
        | TileId::Codex
        | TileId::Audio
        | TileId::Import => (None, None),
    }
}

fn page_facts(id: TileId, file: &IntakeFile) -> (Option<String>, Option<String>) {
    let Some(total) = source_total(id, file) else {
        return (None, None);
    };
    let counter = source_counter(id, file);
    let started = counter.and_then(|c| c.started.as_deref());
    let last = shell_model::source_last_now(file, counter.and_then(|c| c.last.as_deref()));
    (
        shell_model::page_total_now(&total, started),
        shell_model::last_text(&last).map(str::to_owned),
    )
}

fn count_label(count: usize) -> String {
    if count == 0 {
        String::new()
    } else {
        count.to_string()
    }
}

pub(crate) fn note_label(text: Option<&str>) -> gtk::Label {
    let label = gtk::Label::new(text);
    label.add_css_class("sol-faint");
    label.set_halign(gtk::Align::Start);
    label.set_xalign(0.0);
    crate::format::wrap_label(&label);
    label.set_max_width_chars(36);
    label.set_visible(text.is_some());
    label
}

pub(crate) fn fact_row(name: &str) -> (gtk::Box, gtk::Label) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.add_css_class("sol-row");
    let label = gtk::Label::new(Some(name));
    label.add_css_class("sol-ink");
    label.set_halign(gtk::Align::Start);
    label.set_hexpand(true);
    crate::format::wrap_label(&label);
    label.set_width_chars(14);
    label.set_xalign(0.0);
    let value = gtk::Label::new(None);
    value.add_css_class("sol-faint");
    value.set_halign(gtk::Align::End);
    value.set_xalign(1.0);
    value.set_justify(gtk::Justification::Right);
    crate::format::wrap_label(&value);
    row.append(&label);
    row.append(&value);
    (row, value)
}

fn setting_row(name: &str) -> (gtk::Box, gtk::Switch) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.add_css_class("sol-row");
    let label = gtk::Label::new(Some(name));
    label.add_css_class("sol-ink");
    label.set_halign(gtk::Align::Start);
    label.set_hexpand(true);
    crate::format::wrap_label(&label);
    label.set_xalign(0.0);
    let switch = gtk::Switch::new();
    switch.add_css_class("sol-switch");
    switch.set_valign(gtk::Align::Center);
    switch.set_halign(gtk::Align::End);
    label.set_mnemonic_widget(Some(&switch));
    row.append(&label);
    row.append(&switch);
    (row, switch)
}

pub(crate) fn section_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("sol-section");
    label.add_css_class("sol-faint");
    label.set_halign(gtk::Align::Start);
    label.set_xalign(0.0);
    label
}

/// One source in the status pane. It opens the source's page, as its tile does.
fn source_row(id: TileId) -> FactWidgets {
    let (row, a11y) = labelled_button_dynamic();
    row.add_css_class("sol-status-import");
    row.set_has_frame(false);
    row.set_halign(gtk::Align::Fill);
    row.connect_clicked(move |_| open_waiting_tile(id));
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    line.append(&a11y);
    line.append(&glyph_widget(tile_glyph(id)));
    let title = gtk::Label::new(Some(home_tile_name(id)));
    title.add_css_class("sol-ink");
    title.set_halign(gtk::Align::Start);
    title.set_hexpand(true);
    title.set_xalign(0.0);
    crate::format::wrap_label(&title);
    title.set_width_chars(12);
    // The pane never widens for a value: a long one wraps (`10` over `screenshots`).
    let so_far = gtk::Label::new(Some(text!("linux.window.nothingyet")));
    so_far.add_css_class("sol-ink");
    so_far.set_halign(gtk::Align::End);
    so_far.set_xalign(1.0);
    so_far.set_justify(gtk::Justification::Right);
    crate::format::wrap_label(&so_far);
    so_far.set_max_width_chars(14);
    let last = gtk::Label::new(None);
    last.add_css_class("sol-faint");
    last.set_halign(gtk::Align::End);
    last.set_xalign(1.0);
    line.append(&title);
    line.append(&so_far);
    line.append(&last);
    row.set_child(Some(&line));
    FactWidgets {
        id,
        row,
        a11y,
        so_far,
        last,
    }
}

fn fill_shelf(shelf: &gtk::Box) -> Vec<ShelfWidgets> {
    let rows = [
        (
            text!("linux.window.home.vcb176487"),
            ShelfRow::Home,
            GLYPH_HOME,
        ),
        (
            text!("linux.window.yourjournal"),
            ShelfRow::Journal,
            GLYPH_JOURNAL,
        ),
        #[cfg(feature = "glow")]
        (
            text!("linux.glow.name"),
            ShelfRow::Glow,
            add_more_page::catalog_icon_paths("sparkles"),
        ),
        (
            text!("linux.window.thiscomputer"),
            ShelfRow::Computer,
            GLYPH_DEVICE,
        ),
        (
            text!("linux.window.updates"),
            ShelfRow::Updates,
            GLYPH_UPDATES,
        ),
        (text!("linux.window.help"), ShelfRow::Help, GLYPH_HELP),
    ];
    rows.into_iter()
        .map(|(label, which, glyph)| {
            let button = gtk::Button::new();
            button.add_css_class("sol-shelf-row");
            button.add_css_class("sol-ink");
            button.set_halign(gtk::Align::Fill);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 9);
            row.set_hexpand(true);
            row.append(&glyph_widget(glyph));
            let text = gtk::Label::new(Some(label));
            text.add_css_class("sol-ink");
            text.set_halign(gtk::Align::Start);
            text.set_hexpand(true);
            text.set_xalign(0.0);
            let badge = mark_widget();
            badge.set_size_request(8, 8);
            badge.add_css_class("sol-on");
            badge.set_visible(false);
            badge.set_halign(gtk::Align::End);
            row.append(&text);
            row.append(&badge);
            button.set_child(Some(&row));
            shelf.append(&button);
            ShelfWidgets {
                button,
                which,
                badge: badge.upcast(),
            }
        })
        .collect()
}

fn pause_controls() -> (gtk::MenuButton, gtk::Button) {
    let pause = gtk::MenuButton::new();
    pause.set_label(text!("linux.window.pause"));
    pause.set_always_show_arrow(false);
    pause.add_css_class("sol-pill");
    let popover = gtk::Popover::new();
    let menu = gtk::Box::new(gtk::Orientation::Vertical, 0);
    for (label, _) in shell_model::pause_menu() {
        menu.append(&gtk::Button::with_label(label));
    }
    popover.set_child(Some(&menu));
    pause.set_popover(Some(&popover));
    let resume = gtk::Button::with_label(text!("linux.window.resume"));
    resume.add_css_class("sol-pill");
    resume.set_visible(false);
    (pause, resume)
}

fn status_pill() -> (gtk::Button, gtk::DrawingArea, gtk::Label) {
    let pill = gtk::Button::new();
    pill.add_css_class("sol-pill");
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let mark = mark_widget();
    let label = gtk::Label::new(Some(text!("linux.window.notpaired")));
    label.add_css_class("sol-ink");
    row.append(&mark);
    row.append(&label);
    pill.set_child(Some(&row));
    (pill, mark, label)
}

fn journal_pill() -> (gtk::Button, gtk::Box, gtk::Label, gtk::DrawingArea) {
    let button = gtk::Button::new();
    button.set_halign(gtk::Align::Center);
    button.set_has_frame(false);
    button.add_css_class("sol-journal");
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 9);
    row.set_halign(gtk::Align::Center);
    let left = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    left.add_css_class("sol-chip");
    left.add_css_class("sol-chip-a");
    left.set_size_request(11, 11);
    let right = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    right.add_css_class("sol-chip");
    right.add_css_class("sol-chip-b");
    right.set_size_request(11, 11);
    let label = gtk::Label::new(Some(text!("linux.window.yourjournal.vc43fd4d5")));
    label.add_css_class("sol-display");
    label.add_css_class("sol-ink");
    // A paired journal shows its own mark in place of the two placeholder chips.
    let mark = crate::mark_card::mark_chips_area();
    mark.set_visible(false);
    row.append(&left);
    row.append(&right);
    row.append(&mark);
    row.append(&label);
    button.set_child(Some(&row));
    (button, row, label, mark)
}

fn wire_pause(state: &Rc<DeckState>) {
    let Some(popover) = state.ui.pause_button.popover() else {
        return;
    };
    let Some(menu) = popover
        .child()
        .and_then(|child| child.downcast::<gtk::Box>().ok())
    else {
        return;
    };
    let mut child = menu.first_child();
    for (label, duration) in shell_model::pause_menu() {
        let Some(widget) = child.take() else {
            break;
        };
        child = widget.next_sibling();
        let Some(button) = widget.downcast::<gtk::Button>().ok() else {
            continue;
        };
        if button.label().as_deref() != Some(label) {
            continue;
        }
        let state = Rc::clone(state);
        let popover = popover.clone();
        button.connect_clicked(move |_| {
            hold_pause(duration);
            tell_service_pause(duration);
            popover.popdown();
            refresh(&state);
        });
    }
    let state_resume = Rc::clone(state);
    state.ui.resume_button.connect_clicked(move |_| {
        let _ = pause_hold::clear(&state_dir());
        glib::MainContext::default().spawn_local(async {
            if let Ok(client) = crate::dbus_session::session_client().await {
                let _ = crate::dbus_session::note_result(&client, client.resume().await);
            }
        });
        refresh(&state_resume);
    });
}

fn hold_pause(duration: PauseFor) {
    let wall = unix_secs();
    let held = match duration {
        PauseFor::UntilResume => HeldPause::UntilResumed,
        PauseFor::Seconds(seconds) => HeldPause::Until(wall + f64::from(seconds)),
    };
    let _ = pause_hold::save(&state_dir(), held);
}

fn tell_service_pause(duration: PauseFor) {
    let seconds = match duration {
        PauseFor::UntilResume => 0,
        PauseFor::Seconds(seconds) => i32::try_from(seconds).unwrap_or(i32::MAX),
    };
    glib::MainContext::default().spawn_local(async move {
        if let Ok(client) = crate::dbus_session::session_client().await {
            let _ = crate::dbus_session::note_result(&client, client.pause(seconds).await);
        }
    });
}

fn wire_page_switch(state: &Rc<DeckState>) {
    let painting = Rc::clone(&state.ui.page.painting);
    let state_cb = Rc::clone(state);
    let switch = state.ui.page.switch.clone();
    switch.connect_state_set(move |switch, on| {
        if painting.get() {
            return glib::Propagation::Proceed;
        }
        let which = match state_cb.selected.get() {
            Some(SelectedPane::Tile(TileId::Screenshots)) => {
                if on && !state_cb.ui.page.screenshots.can_start() {
                    return glib::Propagation::Stop;
                }
                state_cb.ui.page.screenshots.set_on(on);
                return glib::Propagation::Proceed;
            }
            Some(SelectedPane::Tile(id)) => {
                if let Some(agent) = AgentSessionId::from_tile(id) {
                    if !switch.is_sensitive() {
                        return glib::Propagation::Proceed;
                    }
                    if !on {
                        crate::agent_sessions_page::dispatch_action(agent, "off");
                        return glib::Propagation::Proceed;
                    }
                    painting.set(true);
                    switch.set_active(false);
                    painting.set(false);
                    return glib::Propagation::Stop;
                }
                owner_switch(id)
            }
            _ => None,
        };
        let Some(which) = which else {
            painting.set(true);
            switch.set_active(!on);
            painting.set(false);
            return glib::Propagation::Stop;
        };
        if !switch.is_sensitive() {
            return glib::Propagation::Proceed;
        }
        switch.set_sensitive(false);
        let switch = switch.clone();
        let painting = Rc::clone(&painting);
        let state = Rc::clone(&state_cb);
        glib::MainContext::default().spawn_local(async move {
            let done = toggle_owner_switch(&state, which, on).await;
            switch.set_sensitive(true);
            let terminal_on = done && which == OwnerSwitch::Terminal && on;
            if terminal_on {
                state.daemon_up.set(None);
            }
            refresh(&state);
            if !done {
                let saved = owner_switch_value(&state.view.borrow(), which);
                painting.set(true);
                switch.set_active(saved);
                painting.set(false);
            }
            if terminal_on {
                probe_daemon(Rc::clone(&state));
            }
        });
        glib::Propagation::Proceed
    });
}

/// The screen page's activity switches are a draft until "save settings", which
/// sends the changed ones to the running app the way the settings form did.
fn wire_activity_save(state: &Rc<DeckState>) {
    let page = &state.ui.page;
    for switch in [
        &page.activity,
        &page.titles,
        &page.urls,
        &page.through_pause,
        &page.activity_only,
    ] {
        let painting = Rc::clone(&page.painting);
        let edited = Rc::clone(&page.edited);
        let note = page.save_note.clone();
        switch.connect_state_set(move |_, _| {
            if !painting.get() {
                edited.set(true);
                note.set_visible(false);
            }
            glib::Propagation::Proceed
        });
    }
    let state_save = Rc::clone(state);
    page.save.clone().connect_clicked(move |button| {
        let page = &state_save.ui.page;
        let saved = state_save.view.borrow();
        let mut policy = serde_json::Map::new();
        for (key, switch, was) in [
            ("activity_source", &page.activity, saved.activity_source),
            ("activity_titles", &page.titles, saved.activity_titles),
            ("activity_urls", &page.urls, saved.activity_urls),
            (
                "activity_through_pause",
                &page.through_pause,
                saved.activity_through_pause,
            ),
        ] {
            if switch.is_active() != was {
                policy.insert(key.into(), switch.is_active().into());
            }
        }
        let mut writes = Vec::new();
        if !policy.is_empty() {
            writes.push((
                "activity_policy",
                serde_json::Value::Object(policy).to_string(),
            ));
        }
        if page.activity_only.is_active() != saved.activity_only {
            writes.push(("activity_only", page.activity_only.is_active().to_string()));
        }
        drop(saved);
        if writes.is_empty() {
            page.edited.set(false);
            return;
        }
        button.set_sensitive(false);
        button.set_label(solstone_linux::copy::settings_saving());
        let button = button.clone();
        let state = Rc::clone(&state_save);
        glib::MainContext::default().spawn_local(async move {
            let done = write_settings(&writes).await;
            button.set_label(solstone_linux::copy::settings_save());
            button.set_sensitive(true);
            let note = &state.ui.page.save_note;
            if done {
                state.ui.page.edited.set(false);
                note.set_text(solstone_linux::copy::settings_saved());
            } else {
                note.set_text(solstone_linux::copy::settings_save_unavailable());
            }
            note.set_visible(true);
            refresh(&state);
        });
    });
}

/// The this-computer switches save as they flip, through the running app the way
/// the settings form did. A write the app does not take repaints the saved value.
fn wire_computer(state: &Rc<DeckState>) {
    for (switch, field) in [
        (&state.ui.cursor, "draw_cursor"),
        (&state.ui.start_paused, "start_paused"),
    ] {
        let state_cb = Rc::clone(state);
        switch.connect_state_set(move |switch, on| {
            // A repaint is not an edit, and a switch already saving waits.
            if state_cb.ui.computer_painting.get() || !switch.is_sensitive() {
                return glib::Propagation::Proceed;
            }
            state_cb.ui.computer_note.set_visible(false);
            switch.set_sensitive(false);
            let switch = switch.clone();
            let state = Rc::clone(&state_cb);
            glib::MainContext::default().spawn_local(async move {
                let done = write_settings(&[(field, on.to_string())]).await;
                switch.set_sensitive(true);
                refresh(&state);
                if !done || saved_value(&state.view.borrow(), field) != on {
                    state
                        .ui
                        .computer_note
                        .set_text(solstone_linux::copy::settings_save_unavailable());
                    state.ui.computer_note.set_visible(true);
                }
            });
            glib::Propagation::Proceed
        });
    }
    {
        // Unlike the switches above, this one is the window's own to make: it works
        // whether or not the app is running.
        let state_cb = Rc::clone(state);
        state.ui.login.connect_state_set(move |switch, on| {
            if state_cb.ui.computer_painting.get() || !switch.is_sensitive() {
                return glib::Propagation::Proceed;
            }
            state_cb.ui.login_saving.set(true);
            state_cb.ui.login_note.set_visible(false);
            switch.set_sensitive(false);
            let state = Rc::clone(&state_cb);
            glib::MainContext::default().spawn_local(async move {
                let (at_login, error_detail) = gio::spawn_blocking(move || {
                    let mut detail = None;
                    match solstone_linux::service::ServicePaths::for_window() {
                        Ok(paths) => {
                            let mut output = Vec::new();
                            if let Err(error) = solstone_linux::service::set_start_at_login(
                                &paths,
                                &solstone_linux::cli::SystemRunner,
                                on,
                                &mut output,
                            ) {
                                let extra = String::from_utf8_lossy(&output);
                                eprintln!(
                                    "solstone-linux-window: start at login: {error}\n{extra}"
                                );
                                let combined = if extra.trim().is_empty() {
                                    error.to_string()
                                } else {
                                    format!("{error}; {}", extra.trim())
                                };
                                detail =
                                    Some(solstone_linux::copy::bound_error_text(&combined, 240));
                            }
                        }
                        Err(error) => {
                            eprintln!("solstone-linux-window: start at login: {error}");
                            detail = Some(solstone_linux::copy::bound_error_text(
                                &error.to_string(),
                                240,
                            ));
                        }
                    }
                    (read_start_at_login(), detail)
                })
                .await
                .unwrap_or((None, None));
                state.ui.login_saving.set(false);
                show_start_at_login(&state, at_login);
                if at_login != Some(on) {
                    let note = match error_detail.as_deref().filter(|text| !text.is_empty()) {
                        Some(detail) => {
                            solstone_linux::copy::start_at_login_unchanged_detail(detail)
                        }
                        None => solstone_linux::copy::start_at_login_unchanged().to_owned(),
                    };
                    state.ui.login_note.set_text(&note);
                    state.ui.login_note.set_visible(true);
                }
            });
            glib::Propagation::Proceed
        });
    }
    {
        let state_cb = Rc::clone(state);
        state
            .ui
            .notices
            .alerts_switch
            .connect_state_set(move |switch, on| {
                if state_cb.ui.computer_painting.get()
                    || !switch.is_sensitive()
                    || state_cb.ui.notices.saving.get()
                {
                    return glib::Propagation::Proceed;
                }
                let Some(saved) = state_cb.view.borrow().journal_notice_alerts else {
                    return glib::Propagation::Stop;
                };
                let Some(owner) = current_snap().bus_owner else {
                    return glib::Propagation::Stop;
                };
                state_cb.ui.notices.saving.set(true);
                state_cb.ui.notices.save_note.set_visible(false);
                switch.set_sensitive(false);
                let state = Rc::clone(&state_cb);
                glib::MainContext::default().spawn_local(async move {
                    let result = write_notice_alerts(owner.clone(), on).await;
                    let wrote = result == Some(on);
                    let shown = solstone_linux::notices::alert_switch_after_write(saved, on, wrote);
                    if let Some(confirmed) = result {
                        SERVICE.with(|slot| {
                            if let Some(snap) = slot.borrow().as_ref() {
                                snap.borrow_mut().confirm_alerts(&owner, confirmed);
                            }
                        });
                    }
                    state.ui.notices.saving.set(false);
                    if shown.save_failed {
                        state
                            .ui
                            .notices
                            .save_note
                            .set_text(solstone_linux::copy::settings_save_unavailable());
                        state.ui.notices.save_note.set_visible(true);
                    } else {
                        state.ui.notices.save_note.set_visible(false);
                    }
                    refresh(&state);
                });
                glib::Propagation::Proceed
            });
    }
}

async fn write_notice_alerts(owner: String, on: bool) -> Option<bool> {
    let reply = crate::dbus_session::run_with_client(|client| async move {
        client
            .expect_owner(owner)
            .write_setting("journal_notice_alerts", &on.to_string())
            .await
    })
    .await
    .ok()?;
    confirmed_notice_save(&reply)
}

fn confirmed_notice_save(reply: &str) -> Option<bool> {
    if !setting_taken(reply) {
        return None;
    }
    explicit_notice_setting(reply)
}

// Older replies omit this setting. The shared decoder supplies false for them.
fn explicit_notice_setting(reply: &str) -> Option<bool> {
    let raw: serde_json::Value = serde_json::from_str(reply).ok()?;
    raw["settings"]["journal_notice_alerts"].as_bool()
}

fn saved_value(view: &View, field: &str) -> bool {
    if field == "draw_cursor" {
        view.draw_cursor
    } else {
        view.start_paused
    }
}

/// True only when the app took every write without refusing it.
async fn write_settings(writes: &[(&str, String)]) -> bool {
    let Ok(client) = crate::dbus_session::session_client().await else {
        return false;
    };
    for (field, value) in writes {
        let Ok(reply) =
            crate::dbus_session::note_result(&client, client.write_setting(field, value).await)
        else {
            return false;
        };
        if !setting_taken(&reply) {
            return false;
        }
    }
    true
}

/// The app saved the write and did not refuse it.
fn setting_taken(reply: &str) -> bool {
    matches!(
        solstone_linux::window_control::decode_control_str(reply),
        Ok(model) if model.saved_available
            && !matches!(
                model.fault.as_deref(),
                Some("invalid-setting" | "invalid-config")
            )
    )
}

fn desktop_display_present() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some()
}

async fn notification_service_responded() -> bool {
    let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else {
        return false;
    };
    let has_owner = bus
        .call_future(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            Some(&glib::Variant::from((
                "org.freedesktop.Notifications".to_owned(),
            ))),
            None,
            gio::DBusCallFlags::NONE,
            800,
        )
        .await
        .ok()
        .and_then(|reply| reply.child_value(0).get::<bool>())
        .unwrap_or(false);
    if has_owner {
        return true;
    }
    let activatable = bus
        .call_future(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "ListActivatableNames",
            None,
            None,
            gio::DBusCallFlags::NONE,
            800,
        )
        .await
        .ok()
        .and_then(|reply| reply.child_value(0).get::<Vec<String>>())
        .is_some_and(|names| {
            names
                .iter()
                .any(|name| name == "org.freedesktop.Notifications")
        });
    solstone_linux::notices::notification_service_present(has_owner, activatable)
}

struct NoticeCardUi {
    connection_note: gtk::Label,
    alerts_switch: gtk::Switch,
    unknown: gtk::Label,
    alerts_off: gtk::Label,
    alerts_on: gtk::Label,
    portal: gtk::Label,
    unavailable: gtk::Label,
    headless: gtk::Label,
    save_note: gtk::Label,
    display: bool,
    service: Rc<Cell<Option<bool>>>,
    saving: Rc<Cell<bool>>,
}

/// Notifications on this computer. History is first. The switch reads and writes
/// through the running app so it honors resolved config paths and wakes live
/// alert delivery immediately.
fn notice_card() -> (gtk::Box, NoticeCardUi) {
    use solstone_linux::notices::{NOTICE_ALERTS_ROW, NOTICE_HISTORY_ROW, NOTICE_HISTORY_STATUS};
    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("sol-remote-card");
    card.set_widget_name("notice-card");
    let section = section_label(solstone_linux::copy::notice_section());
    let history_title = gtk::Label::new(Some(solstone_linux::copy::notice_history()));
    history_title.add_css_class("sol-ink");
    history_title.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&history_title);
    let history_body = note_label(Some(solstone_linux::copy::notice_history_body()));
    let history_button = gtk::Button::with_label(solstone_linux::copy::notice_history_open());
    history_button.add_css_class("sol-action");
    history_button.set_halign(gtk::Align::Start);
    history_button.set_widget_name(NOTICE_HISTORY_ROW);
    history_title.set_mnemonic_widget(Some(&history_button));
    let history_status = gtk::Label::new(None);
    history_status.set_halign(gtk::Align::Start);
    crate::format::wrap_label(&history_status);
    history_status.set_visible(false);
    history_status.set_widget_name(NOTICE_HISTORY_STATUS);
    let (toggle_row, alerts_switch) = setting_row(solstone_linux::copy::notice_alerts());
    alerts_switch.set_widget_name(NOTICE_ALERTS_ROW);
    let alerts_off = note_label(Some(solstone_linux::copy::notice_alerts_off()));
    let alerts_on = note_label(Some(solstone_linux::copy::notice_alerts_on()));
    let portal = note_label(Some(solstone_linux::copy::notice_portal()));
    let unavailable = note_label(Some(solstone_linux::copy::notice_unavailable()));
    let headless = note_label(Some(solstone_linux::copy::notice_headless()));
    let save_note = note_label(None);
    let display = desktop_display_present();
    let service = Rc::new(Cell::new((!display).then_some(false)));
    let saving = Rc::new(Cell::new(false));
    let unknown = note_label(Some(text!("linux.copy.unavailable")));
    toggle_row.append(&unknown);
    alerts_switch.set_sensitive(false);
    alerts_switch.set_visible(false);
    for line in [&alerts_off, &alerts_on, &portal, &unavailable, &headless] {
        line.set_visible(false);
    }
    card.append(&section);
    card.append(&history_title);
    card.append(&history_body);
    card.append(&history_button);
    card.append(&history_status);
    card.append(&toggle_row);
    let connection_note = note_label(Some(text!("linux.welcome.alert")));
    connection_note.set_visible(false);
    card.append(&connection_note);
    card.append(&alerts_off);
    card.append(&alerts_on);
    card.append(&portal);
    card.append(&unavailable);
    card.append(&headless);
    card.append(&save_note);
    {
        let history_status = history_status.clone();
        let in_flight = Rc::new(Cell::new(false));
        history_button.connect_clicked(move |button| {
            if in_flight.replace(true) {
                return;
            }
            button.set_sensitive(false);
            let button = button.clone();
            let history_status = history_status.clone();
            let in_flight = Rc::clone(&in_flight);
            glib::MainContext::default().spawn_local(async move {
                let line = match crate::dbus_session::run_with_client(|client| async move {
                    let owner = client.get_owner().await?;
                    client.expect_owner(owner).notice_history().await
                })
                .await
                {
                    Ok(body) => solstone_linux::copy::notice_click_line(&body),
                    Err(_) => solstone_linux::copy::journal_offline(),
                };
                if line.is_empty() {
                    history_status.set_visible(false);
                } else {
                    history_status.set_text(line);
                    history_status.set_visible(true);
                }
                button.set_sensitive(true);
                in_flight.set(false);
            });
        });
    }
    if display {
        let service_cb = Rc::clone(&service);
        glib::MainContext::default().spawn_local(async move {
            let present = notification_service_responded().await;
            service_cb.set(Some(present));
            refresh_now();
        });
    }
    (
        card,
        NoticeCardUi {
            connection_note,
            alerts_switch,
            unknown,
            alerts_off,
            alerts_on,
            portal,
            unavailable,
            headless,
            save_note,
            display,
            service,
            saving,
        },
    )
}

fn computer_page() -> (
    gtk::Box,
    NoticeCardUi,
    gtk::Switch,
    gtk::Switch,
    gtk::Switch,
    gtk::Label,
    gtk::Label,
    gtk::Label,
) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.add_css_class("sol-pane");
    page.add_css_class("sol-flush");
    page.set_visible(false);
    page.set_hexpand(true);
    page.set_vexpand(true);
    page.set_valign(gtk::Align::Fill);
    let scroll = gtk::ScrolledWindow::new();
    scroll.add_css_class("sol-deck-scroll");
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_propagate_natural_height(false);
    scroll.set_hexpand(true);
    scroll.set_vexpand(true);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_hexpand(true);
    let title = gtk::Label::new(Some(text!("linux.window.thiscomputer")));
    title.add_css_class("sol-name");
    title.add_css_class("sol-display");
    title.add_css_class("sol-ink");
    title.set_halign(gtk::Align::Start);
    content.append(&title);
    let (notice_box, notices_ui) = notice_card();
    content.append(&notice_box);
    let (cursor_row, cursor) = setting_row(solstone_linux::copy::settings_cursor());
    let (paused_row, start_paused) = setting_row(solstone_linux::copy::settings_start_paused());
    let (segment_row, segment) = fact_row(solstone_linux::copy::settings_segment());
    let (login_row, login) = setting_row(solstone_linux::copy::start_at_login());
    // Waits for the first answer about what the next login does.
    login.set_sensitive(false);
    let login_note = note_label(None);
    content.append(&login_row);
    content.append(&login_note);
    content.append(&cursor_row);
    content.append(&paused_row);
    let note = note_label(None);
    content.append(&note);
    content.append(&segment_row);
    let (file_row, file_value) = fact_row(solstone_linux::copy::settings_file());
    let loaded_config = load_cached_config();
    file_value.set_text(&loaded_config.config_path().display().to_string());
    file_value.set_visible(true);
    content.append(&file_row);
    scroll.set_child(Some(&content));
    page.append(&scroll);
    (
        page,
        notices_ui,
        cursor,
        start_paused,
        login,
        login_note,
        segment,
        note,
    )
}

/// The app's version, the paired journal's version when it is known, and how to
/// update. Read this computer’s update status when the pane opens.
fn updates_page() -> (gtk::Box, gtk::Box, gtk::Label) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    page.add_css_class("sol-pane");
    page.add_css_class("sol-flush");
    page.set_visible(false);
    page.set_hexpand(true);
    page.set_vexpand(true);
    page.set_valign(gtk::Align::Fill);
    let title = gtk::Label::new(Some(text!("linux.window.updates")));
    title.add_css_class("sol-name");
    title.add_css_class("sol-display");
    title.add_css_class("sol-ink");
    title.set_halign(gtk::Align::Start);
    page.append(&title);
    let (app_row, app_version) = fact_row(solstone_linux::copy::status_version());
    app_version.set_text(env!("CARGO_PKG_VERSION"));
    page.append(&app_row);
    let (journal_row, journal_version) = fact_row(solstone_linux::copy::updates_journal_version());
    journal_row.set_visible(false);
    page.append(&journal_row);
    let how = note_label(Some(solstone_linux::copy::updates_how()));
    page.append(&how);
    page.connect_map(move |_| {
        let how = how.clone();
        glib::MainContext::default().spawn_local(async move {
            let status = gio::spawn_blocking(solstone_linux::automatic::desktop_status)
                .await
                .ok()
                .flatten();
            how.set_text(status.unwrap_or_else(solstone_linux::copy::updates_how));
        });
    });
    (page, journal_row, journal_version)
}

/// The journal's version is the one the about lines read: only a version saved
/// for the journal this computer is paired with now.
fn paint_updates(ui: &Ui, config: &config::Config) {
    let about = solstone_linux::about::AboutBlock::snapshot(
        config,
        &solstone_linux::about::host_facts(),
        solstone_linux::about::now(),
    );
    match about.journal_version {
        Some(version) => {
            ui.updates_journal.set_text(&version);
            ui.updates_journal_row.set_visible(true);
        }
        None => ui.updates_journal_row.set_visible(false),
    }
}

fn place_shelf_button(body: &gtk::Box, button: &gtk::Button) {
    let Some(parent) = body.parent() else {
        return;
    };
    let Ok(overlay) = parent.downcast::<gtk::Overlay>() else {
        return;
    };
    button.set_halign(gtk::Align::Start);
    button.set_valign(gtk::Align::Start);
    button.set_margin_start(sun_bg::INSET + 4);
    button.set_margin_top(10);
    overlay.add_overlay(button);
}

fn wire_screen_retry(state: &Rc<DeckState>) {
    let state_click = Rc::clone(state);
    state.ui.page.retry.connect_clicked(move |_| {
        let is_terminal = state_click.selected.get() == Some(SelectedPane::Tile(TileId::Terminal));
        if is_terminal {
            if state_click.ui.page.terminal_retry_inflight.get() {
                return;
            }
            state_click.ui.page.terminal_retry_inflight.set(true);
        } else {
            if state_click.ui.page.screen_retry_inflight.get().is_some() {
                return;
            }
            let before = current_snap().screen_retry_seq;
            state_click.ui.page.screen_retry_inflight.set(Some(before));
        }
        state_click.ui.page.retry.set_sensitive(false);
        state_click
            .ui
            .page
            .retry
            .set_label(text!("linux.window.trying"));
        let state = Rc::clone(&state_click);
        glib::MainContext::default().spawn_local(async move {
            let sent = match crate::dbus_session::session_client().await {
                Ok(client) => {
                    if is_terminal {
                        crate::dbus_session::note_result(&client, client.terminal_recheck().await)
                            .is_ok()
                    } else {
                        crate::dbus_session::note_result(&client, client.retry_screen().await)
                            .is_ok()
                    }
                }
                Err(_) => false,
            };
            if is_terminal {
                state.ui.page.terminal_retry_inflight.set(false);
            } else if !sent {
                state.ui.page.screen_retry_inflight.set(None);
            }
            if !sent {
                refresh(&state);
                return;
            }
            let poll_id = crate::ui::alloc_poll_id();
            match fetch_service().await {
                ServicePollOutcome::OwnerLive {
                    owner,
                    control_reply,
                    obsidian_raw,
                    offer,
                    snap: Ok(mut next),
                } => {
                    crate::ui::deliver_poll_update(
                        poll_id,
                        crate::ui::UiPollUpdate::OwnerLive {
                            owner,
                            control_reply,
                            obsidian_raw,
                            offer,
                        },
                    );
                    let prev = current_snap();
                    resolve_kept_for_snap(&mut next, &prev).await;
                    SERVICE.with(|slot| {
                        if let Some(snap) = slot.borrow().as_ref() {
                            *snap.borrow_mut() = *next;
                        }
                    });
                    refresh(&state);
                }
                ServicePollOutcome::OwnerLive {
                    owner,
                    control_reply,
                    obsidian_raw,
                    offer,
                    snap: Err(_),
                } => {
                    crate::ui::deliver_poll_update(
                        poll_id,
                        crate::ui::UiPollUpdate::OwnerLive {
                            owner,
                            control_reply,
                            obsidian_raw,
                            offer,
                        },
                    );
                    if is_terminal {
                        refresh(&state);
                    }
                }
                ServicePollOutcome::OwnerAbsent { .. } => {
                    if is_terminal {
                        refresh(&state);
                    }
                }
            }
        });
    });
}

fn wire_browsers_discard(state: &Rc<DeckState>) {
    {
        let page_confirm = state.ui.page.browsers_discard_confirm.clone();
        let feedback = state.ui.page.browsers_discard_feedback.clone();
        state
            .ui
            .page
            .browsers_discard_button
            .connect_clicked(move |_| {
                feedback.set_visible(false);
                page_confirm.set_visible(true);
            });
    }
    {
        let page_confirm = state.ui.page.browsers_discard_confirm.clone();
        state
            .ui
            .page
            .browsers_discard_cancel
            .connect_clicked(move |_| {
                page_confirm.set_visible(false);
            });
    }
    {
        let state_commit = Rc::clone(state);
        state
            .ui
            .page
            .browsers_discard_commit
            .connect_clicked(move |_| {
                let commit_btn = state_commit.ui.page.browsers_discard_commit.clone();
                let cancel_btn = state_commit.ui.page.browsers_discard_cancel.clone();
                let confirm_box = state_commit.ui.page.browsers_discard_confirm.clone();
                let feedback = state_commit.ui.page.browsers_discard_feedback.clone();
                commit_btn.set_sensitive(false);
                cancel_btn.set_sensitive(false);
                let state = Rc::clone(&state_commit);
                glib::MainContext::default().spawn_local(async move {
                    let base_dir = load_cached_config().base_dir;
                    let result = gio::spawn_blocking(move || {
                        solstone_linux::browser::discard_waiting(&base_dir)
                    })
                    .await
                    .unwrap_or_else(|_| Err(std::io::Error::other("discard task interrupted")));
                    commit_btn.set_sensitive(true);
                    cancel_btn.set_sensitive(true);
                    match result {
                        Ok(()) => {
                            confirm_box.set_visible(false);
                            if state.selected.get() == Some(SelectedPane::Tile(TileId::Browsers)) {
                                feedback.set_text(text!("linux.window.browserdiscarded"));
                                feedback.remove_css_class("sol-attn");
                                feedback.add_css_class("sol-faint");
                                feedback.set_visible(true);
                            }
                            refresh(&state);
                        }
                        Err(_) => {
                            if state.selected.get() == Some(SelectedPane::Tile(TileId::Browsers)) {
                                feedback.set_text(text!("linux.window.browserdiscardfailed"));
                                feedback.remove_css_class("sol-faint");
                                feedback.add_css_class("sol-attn");
                                feedback.set_visible(true);
                            }
                        }
                    }
                });
            });
    }
}

fn wire_agent_tile_switch(switch: &gtk::Switch, agent: AgentSessionId, state: Rc<DeckState>) {
    switch.connect_state_set(move |switch, on| {
        if state.ui.tile_painting.get() || !switch.is_sensitive() {
            return glib::Propagation::Proceed;
        }
        if !on {
            crate::agent_sessions_page::dispatch_action(agent, "off");
            return glib::Propagation::Proceed;
        }
        state.ui.tile_painting.set(true);
        switch.set_active(false);
        state.ui.tile_painting.set(false);
        open_tile(&state, agent.tile_id());
        glib::Propagation::Stop
    });
}

fn wire_switch(switch: &gtk::Switch, which: OwnerSwitch, state: Rc<DeckState>) {
    switch.connect_state_set(move |switch, on| {
        // A repaint is not an edit, and a switch already saving waits.
        if state.ui.tile_painting.get() || !switch.is_sensitive() {
            return glib::Propagation::Proceed;
        }
        switch.set_sensitive(false);
        let switch = switch.clone();
        let state = Rc::clone(&state);
        glib::MainContext::default().spawn_local(async move {
            let done = toggle_owner_switch(&state, which, on).await;
            switch.set_sensitive(true);
            let terminal_on = done && which == OwnerSwitch::Terminal && on;
            if terminal_on {
                state.daemon_up.set(None);
            }
            refresh(&state);
            if !done {
                let saved = owner_switch_value(&state.view.borrow(), which);
                state.ui.tile_painting.set(true);
                switch.set_active(saved);
                state.ui.tile_painting.set(false);
            }
            if terminal_on {
                probe_daemon(Rc::clone(&state));
            }
        });
        glib::Propagation::Proceed
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SwitchSaveOutcome {
    AppliedViaDbus,
    SavedForStart,
    Failed,
}

fn owner_switch_field(which: OwnerSwitch) -> &'static str {
    match which {
        OwnerSwitch::Screen => "screen_capture",
        OwnerSwitch::Audio => "audio_capture",
        OwnerSwitch::Terminal => "terminal",
    }
}

/// Screen, audio and terminal go to the running app, which saves the switch and applies it
/// at once. With no app running there is nothing to apply it to, so the switch is
/// saved for its next start, the way the command line does it.
async fn save_owner_switch(which: OwnerSwitch, on: bool) -> SwitchSaveOutcome {
    let field = owner_switch_field(which);
    use solstone_linux::dbus_client::ControlClientError;
    let Ok(client) = crate::dbus_session::session_client().await else {
        return SwitchSaveOutcome::Failed;
    };
    let deadline = Instant::now() + START_TIMEOUT;
    loop {
        // NoOwner after a write could be a lost reply. Only an owner
        // lookup before dispatch can admit a local save.
        match crate::dbus_session::note_result(&client, client.get_owner().await) {
            Err(ControlClientError::NoOwner) => {
                match gio::spawn_blocking(move || {
                    solstone_linux::terminal::control::save_window_switch(which, on)
                })
                .await
                {
                    Ok(Ok(Some(paths))) => {
                        *crate::WINDOW_PATHS.write().unwrap() = paths;
                        return SwitchSaveOutcome::SavedForStart;
                    }
                    Ok(Ok(None)) => {}
                    _ => return SwitchSaveOutcome::Failed,
                }
            }
            Ok(_) => match crate::dbus_session::note_result(
                &client,
                client.write_setting(field, &on.to_string()).await,
            ) {
                Ok(reply) if setting_taken(&reply) => return SwitchSaveOutcome::AppliedViaDbus,
                Err(ControlClientError::UnknownMethod) => {}
                _ => return SwitchSaveOutcome::Failed,
            },
            Err(_) => return SwitchSaveOutcome::Failed,
        }
        if Instant::now() >= deadline {
            return SwitchSaveOutcome::Failed;
        }
        glib::timeout_future(Duration::from_millis(100)).await;
    }
}

fn leave_welcome_connect(state: &DeckState) {
    if state.welcome_connect.replace(false) {
        notify_ui_start_or_layout();
    }
}

/// Persist a local `OwnerSwitch` toggle, and transparently auto-start the stopped local
/// service when toggled on.
async fn toggle_owner_switch(state: &Rc<DeckState>, which: OwnerSwitch, on: bool) -> bool {
    // A write can wait its turn, so closing the window doesn't end the process before it lands.
    let _hold = state.ui.window.application().map(|app| app.hold());
    let (outcome, should_start) = save_switch_in_turn(&state.ui.switch_turns, which, on, || {
        save_owner_switch(which, on)
    })
    .await;
    if should_start {
        ensure_service_started_for_state(state);
    }
    if which == OwnerSwitch::Audio && outcome != SwitchSaveOutcome::Failed {
        state.audio_asked.set(on.then(Instant::now));
    }
    outcome != SwitchSaveOutcome::Failed
}

fn owner_switch_value(view: &View, which: OwnerSwitch) -> bool {
    match which {
        OwnerSwitch::Screen => view.screen_on,
        OwnerSwitch::Audio => view.audio_on,
        OwnerSwitch::Terminal => view.terminal_on,
    }
}

fn probe_daemon(state: Rc<DeckState>) {
    if !state.view.borrow().terminal_on {
        return;
    }
    let window = state.ui.window.clone();
    glib::MainContext::default().spawn_local(async move {
        let probed = gio::spawn_blocking(|| {
            solstone_linux::service::user_service_pid(&solstone_linux::cli::SystemRunner)
                .ok()
                .is_some_and(|pid| pid > 0)
        })
        .await
        .unwrap_or(false);
        state.daemon_up.set(Some(probed));
        if window.is_mapped() {
            refresh(&state);
        }
    });
}

fn clear_browsers_discard_feedback(page: &Page) {
    page.browsers_discard_feedback.remove_css_class("sol-attn");
    page.browsers_discard_feedback.remove_css_class("sol-faint");
    page.browsers_discard_feedback.set_visible(false);
}

fn open_tile(state: &Rc<DeckState>, id: TileId) {
    leave_welcome_connect(state);
    if let Some(first) = &state.ui.welcome {
        first.leave();
    }
    state.ui.journal_pane.root.set_visible(false);
    let snap = effective_snap(state.runtime.borrow().deck_fixture.as_ref());
    if id != TileId::Browsers || state.selected.get() != Some(SelectedPane::Tile(TileId::Browsers))
    {
        clear_browsers_discard_feedback(&state.ui.page);
    }
    if id == TileId::Obsidian && snap.obsidian == Some(solstone_linux::obsidian::State::Off) {
        request_source_refresh(true);
    }
    if id == TileId::Import {
        request_import_reconcile();
        fetch_catalog(state, false);
    }
    state.row.set(ShelfRow::Home);
    state.selected.set(Some(SelectedPane::Tile(id)));
    state.page_open.set(true);
    let view = state.view.borrow();
    let extra_staged = current_extra_staged(state, &view, &snap);
    let rt = state.runtime.borrow();
    state
        .ui
        .page
        .show_tile(id, &view, &snap, &extra_staged, Some(&rt));
    drop(rt);
    drop(view);
    apply_layout(state);
    if id == TileId::Import {
        focus_import_pane(&state.ui);
    } else {
        state.ui.page.home.grab_focus();
    }
}

fn open_add_more(state: &Rc<DeckState>) {
    leave_welcome_connect(state);
    clear_browsers_discard_feedback(&state.ui.page);
    state.row.set(ShelfRow::Home);
    state.selected.set(Some(SelectedPane::AddMore));
    state.page_open.set(true);
    state.ui.journal_pane.root.set_visible(false);
    state.ui.page.add_more.clear_open_error();
    let config = load_cached_config();
    *state.cached_config.borrow_mut() = config.clone();
    let snap = effective_snap(state.runtime.borrow().deck_fixture.as_ref());
    refresh_offline_disk_facts(&mut state.offline_disk_facts.borrow_mut(), &snap, &config);
    let view = state.view.borrow();
    let input = build_add_more_input(state, &view, &snap, &config);
    state.ui.page.show_add_more(input);
    drop(view);
    apply_layout_with_config(state, &config);
    fetch_catalog(state, false);
    state.ui.page.add_more.focus_search();
}

fn close_pane(state: &Rc<DeckState>, restore_focus: bool) {
    leave_welcome_connect(state);
    if let Some(first) = &state.ui.welcome {
        first.leave();
    }
    let prev = state.selected.get();
    clear_browsers_discard_feedback(&state.ui.page);
    state.row.set(ShelfRow::Home);
    state.selected.set(None);
    state.page_open.set(false);
    let phone = shell_model::width_class(state.ui.window.width()) == WidthClass::Phone;
    if phone {
        state.unpaired_status_requested.set(false);
    }
    state.ui.page.show_status();
    apply_layout(state);
    if !restore_focus {
        return;
    }
    match prev {
        Some(SelectedPane::AddMore) => {
            if state.ui.add_more.is_visible() {
                state.ui.add_more.grab_focus();
            }
        }
        Some(SelectedPane::Tile(id)) => {
            let rt = state.runtime.borrow();
            if rt.placed_visible.contains(&id)
                && let Some(tile) = state.ui.tiles.iter().find(|t| t.id == id)
                && tile.root.parent().is_some()
                && tile.root.is_visible()
            {
                tile.root.grab_focus();
                return;
            }
            if rt.quiet_expanded
                && let Some(row_btn) = rt.quiet_rows_by_id.get(&id)
                && row_btn.is_visible()
            {
                row_btn.grab_focus();
                return;
            }
            if rt.last_quiet_ids.contains(&id) && state.ui.quiet_toggle.is_visible() {
                state.ui.quiet_toggle.grab_focus();
                return;
            }
            if state.ui.add_more.is_visible() {
                state.ui.add_more.grab_focus();
            }
        }
        None => {
            state.ui.status_button.grab_focus();
        }
    }
}

/// Read what the next login does and show it on the switch.
fn paint_start_at_login(state: &Rc<DeckState>) {
    let state = Rc::clone(state);
    glib::MainContext::default().spawn_local(async move {
        let at_login = gio::spawn_blocking(read_start_at_login)
            .await
            .unwrap_or(None);
        // A change still saving paints its own result.
        if !state.ui.login_saving.get() {
            show_start_at_login(&state, at_login);
        }
    });
}

fn read_start_at_login() -> Option<bool> {
    let paths = solstone_linux::service::ServicePaths::for_window().ok()?;
    Some(solstone_linux::service::starts_at_login(
        &paths,
        &solstone_linux::cli::SystemRunner,
    ))
}

/// With no answer the switch stays out of reach rather than guess.
fn show_start_at_login(state: &Rc<DeckState>, at_login: Option<bool>) {
    let ui = &state.ui;
    ui.login.set_sensitive(at_login.is_some());
    let Some(on) = at_login else {
        ui.login_note.set_visible(false);
        return;
    };
    let painting = ui.computer_painting.replace(true);
    paint_switch(&ui.login, on);
    ui.computer_painting.set(painting);
    ui.login_note
        .set_text(solstone_linux::copy::start_at_login_state(false));
    ui.login_note.set_visible(!on);
    ui.start.borrow_mut().at_login = on;
    // The start button's line follows the choice on the next reading.
    state.service_wake.notify_one();
}

fn show_shelf_row(state: &Rc<DeckState>, which: ShelfRow) {
    leave_welcome_connect(state);
    if let Some(first) = &state.ui.welcome {
        first.leave();
    }
    clear_browsers_discard_feedback(&state.ui.page);
    state.row.set(which);
    #[cfg(feature = "glow")]
    if which == ShelfRow::Glow {
        glow::settings(state);
    }
    if which == ShelfRow::Home {
        state.selected.set(None);
        state.page_open.set(false);
        state.unpaired_status_requested.set(false);
        state.ui.page.show_status();
    }
    if which == ShelfRow::Journal && current_snap().bus_owner.is_none() {
        ensure_service_started_for_state(state);
    }
    if which == ShelfRow::Computer {
        paint_start_at_login(state);
    }
    if shelf_button_mode(state.ui.window.width()) {
        state.shelf_open.set(false);
    }
    apply_layout(state);
    if which == ShelfRow::Journal {
        notify_ui_start_or_layout();
    }
}

fn reconcile_catalog_lifecycle(state: &Rc<DeckState>, view: &View, snap: &ServiceSnap) {
    if state.catalog.borrow().fixture_locked {
        return;
    }
    let is_confirmed = snap.reading == ServiceReading::Answering && snap.durable == "confirmed";
    let is_offline = view.offline;
    let mut trigger_fetch = false;
    {
        let mut cat = state.catalog.borrow_mut();
        let mark_changed = snap.reading == ServiceReading::Answering
            && snap.mark != cat.last_mark
            && (cat.last_mark.is_some() || snap.mark.is_some());
        if (snap.reading == ServiceReading::Answering && !is_confirmed) || mark_changed {
            cat.doc = None;
            cat.fetched_at = None;
            cat.dirty_on_focus = false;
            cat.generation = cat.generation.wrapping_add(1);
            if snap.reading == ServiceReading::Answering {
                cat.last_mark = snap.mark.clone();
            }
        }
        let became_confirmed = !cat.was_confirmed && is_confirmed;
        let became_online = cat.was_offline && !is_offline && is_confirmed;
        let periodic_due = is_confirmed
            && !is_offline
            && !cat.in_flight
            && (cat.doc.is_none()
                || cat
                    .fetched_at
                    .is_none_or(|at| at.elapsed() >= Duration::from_secs(60)));
        if became_confirmed || became_online || periodic_due {
            trigger_fetch = true;
        }
        cat.was_confirmed = is_confirmed;
        cat.was_offline = is_offline;
    }
    if trigger_fetch {
        fetch_catalog(state, false);
    }
}

fn fetch_catalog(state: &Rc<DeckState>, force: bool) {
    if state.catalog.borrow().fixture_locked {
        return;
    }
    let snap = effective_snap(state.runtime.borrow().deck_fixture.as_ref());
    if snap.reading != ServiceReading::Answering || snap.durable != "confirmed" {
        return;
    }
    let generation = {
        let mut cat = state.catalog.borrow_mut();
        if cat.in_flight {
            return;
        }
        let recently_ok = matches!(
            &cat.doc,
            Some(SourcesCatalogDocument {
                status: SourcesCatalogStatus::Ok { .. },
                ..
            })
        ) && cat
            .fetched_at
            .is_some_and(|at| at.elapsed() < Duration::from_secs(3));
        if !force && recently_ok {
            return;
        }
        cat.in_flight = true;
        cat.dirty_on_focus = false;
        cat.generation
    };
    let state = Rc::clone(state);
    let locale = solstone_i18n::locale().to_owned();
    glib::MainContext::default().spawn_local(async move {
        let decoded = match crate::dbus_session::session_client().await {
            Ok(client) => match crate::dbus_session::note_result(
                &client,
                client.sources_catalog(&locale).await,
            ) {
                Ok(raw) => solstone_linux::sources_catalog::decode_document(&raw),
                Err(_) => None,
            },
            Err(_) => None,
        }
        .unwrap_or_else(|| SourcesCatalogDocument::new(SourcesCatalogStatus::Offline, None));
        let (applied, follow_up) = {
            let mut cat = state.catalog.borrow_mut();
            cat.in_flight = false;
            let live_snap = effective_snap(state.runtime.borrow().deck_fixture.as_ref());
            let still_confirmed =
                live_snap.reading == ServiceReading::Answering && live_snap.durable == "confirmed";
            let follow_up = cat.dirty_on_focus && still_confirmed;
            if cat.generation == generation && still_confirmed {
                cat.doc = Some(decoded);
                cat.fetched_at = Some(Instant::now());
                (true, follow_up)
            } else {
                (false, follow_up)
            }
        };
        if applied && state.ui.window.is_mapped() {
            refresh(&state);
        }
        if follow_up {
            fetch_catalog(&state, true);
        }
    });
}

fn maybe_scan_browser_custody(state: &Rc<DeckState>) {
    {
        let mut rt = state.runtime.borrow_mut();
        if rt.browsers_custody_scan_inflight
            || rt.browsers_held_custody
            || rt
                .deck_fixture
                .as_ref()
                .is_some_and(|fx| fx.browsers_active.is_some())
        {
            return;
        }
        rt.browsers_custody_scan_inflight = true;
    }
    let base_dir = load_cached_config().base_dir;
    let state = Rc::clone(state);
    glib::MainContext::default().spawn_local(async move {
        let has_held = gio::spawn_blocking(move || {
            solstone_linux::browser::custody::held_bytes(
                &solstone_linux::browser::custody::Layout::new(&base_dir),
            ) > 0
        })
        .await
        .unwrap_or(false);
        {
            let mut rt = state.runtime.borrow_mut();
            rt.browsers_custody_scan_inflight = false;
            if has_held {
                rt.browsers_held_custody = true;
            }
        }
        if has_held && state.ui.window.is_mapped() {
            apply_layout(&state);
        }
    });
}

fn maybe_scan_obsidian_vaults(state: &Rc<DeckState>) {
    {
        let mut rt = state.runtime.borrow_mut();
        if rt.vaults_scan_inflight
            || rt.discovery_dismissed
            || rt
                .deck_fixture
                .as_ref()
                .is_some_and(|fx| fx.discovery_vaults.is_some())
        {
            return;
        }
        rt.vaults_scan_inflight = true;
    }
    let state = Rc::clone(state);
    glib::MainContext::default().spawn_local(async move {
        let vaults = gio::spawn_blocking(solstone_linux::obsidian::found_vaults)
            .await
            .unwrap_or_default();
        {
            let mut rt = state.runtime.borrow_mut();
            rt.vaults_scan_inflight = false;
            rt.found_vaults = vaults;
        }
        if state.ui.window.is_mapped() {
            apply_layout(&state);
        }
    });
}

fn current_extra_staged(
    state: &DeckState,
    view: &View,
    snap: &ServiceSnap,
) -> Vec<CatalogStagedReview> {
    if view.service != ServiceReading::Answering || snap.durable != "confirmed" {
        return Vec::new();
    }
    let cat = state.catalog.borrow();
    match &cat.doc {
        Some(SourcesCatalogDocument {
            status: SourcesCatalogStatus::Ok { catalog },
            ..
        }) => catalog.waiting.staged_reviews.clone(),
        _ => Vec::new(),
    }
}

fn refresh(state: &Rc<DeckState>) {
    let mut config = load_cached_config();
    SERVICE.with(|slot| {
        if let Some(snap) = slot.borrow().as_ref() {
            snap.borrow().apply_remote_switches(&mut config);
        }
    });
    *state.cached_config.borrow_mut() = config.clone();
    let (fixture, held_custody, was_active_browsers) = {
        let rt = state.runtime.borrow();
        (
            rt.deck_fixture.clone(),
            rt.browsers_held_custody,
            rt.last_active_bg.contains(&TileId::Browsers),
        )
    };
    let next = {
        let mut rt = state.runtime.borrow_mut();
        let busy = rt.agent_sessions_busy.clone();
        let errors = rt.agent_sessions_rpc_error.clone();
        read_view(
            &config,
            &state.seen_report,
            state.daemon_up.get(),
            fixture.as_ref(),
            ReadViewRuntime {
                browsers_held_custody: held_custody,
                browsers_was_active: was_active_browsers,
                browsers_stale_grace: &mut rt.browsers_stale_grace,
                agent_busy: &busy,
                agent_errors: &errors,
                audio_starting: audio_starting(state.audio_asked.get(), Instant::now()),
            },
        )
    };
    let snap = effective_snap(fixture.as_ref());
    refresh_offline_disk_facts(&mut state.offline_disk_facts.borrow_mut(), &snap, &config);
    reconcile_catalog_lifecycle(state, &next, &snap);
    home_tiles::reconcile(state, &next, &snap);
    #[cfg(feature = "glow")]
    glow::refresh(state, &next, &snap);
    track_first_fill(state, &next, &snap);
    apply_view(state, &next);
    if next.service == ServiceReading::Answering
        && let Some(SelectedPane::Tile(id)) = state.selected.get()
    {
        let vanished = match id {
            TileId::Terminal => !next.terminal_visible,
            TileId::ClaudeCode => !next
                .agent_sessions
                .claude_code
                .is_visible(next.claude_code_error),
            TileId::Codex => !next.agent_sessions.codex.is_visible(next.codex_error),
            _ => false,
        };
        if vanished {
            close_pane(state, false);
        }
    }
    let extra_staged = current_extra_staged(state, &next, &snap);
    match state.selected.get() {
        Some(SelectedPane::Tile(id)) => {
            let rt = state.runtime.borrow();
            state
                .ui
                .page
                .show_tile(id, &next, &snap, &extra_staged, Some(&rt));
        }
        Some(SelectedPane::AddMore) => {
            let input = build_add_more_input(state, &next, &snap, &config);
            state.ui.page.show_add_more(input);
        }
        None => {}
    }
    *state.view.borrow_mut() = next;
    apply_layout_with_config(state, &config);
}

fn any_local_source_active(view: &View) -> bool {
    let active_word = |w: StateWord| matches!(w, StateWord::On | StateWord::SettingUp);
    view.screen_on
        || view.activity_running
        || active_word(view.screen)
        || view.audio_on
        || active_word(view.audio)
        || view.terminal_on
        || active_word(view.terminal)
        || active_word(view.browsers)
        || active_word(view.obsidian)
        || active_word(view.screenshots)
        || active_word(view.folders)
        || view.agent_sessions.claude_code.enabled
        || active_word(view.claude_code)
        || view.agent_sessions.codex.enabled
        || active_word(view.codex)
}

fn source_has_intake(id: TileId, file: &IntakeFile) -> bool {
    source_counter(id, file).is_some_and(|c| c.total > 0 || c.last.is_some())
}

fn intake_has_any_rows(file: &IntakeFile) -> bool {
    match file {
        IntakeFile::Missing => false,
        IntakeFile::Refused => true,
        IntakeFile::Rows(rows) => [
            &rows.audio,
            &rows.screen,
            &rows.terminal,
            &rows.browsers,
            &rows.obsidian,
            &rows.screenshots,
            &rows.folders,
            &rows.imports,
        ]
        .iter()
        .any(|c| c.total > 0 || c.last.is_some()),
    }
}

fn is_authoritatively_unpaired(
    snap: &ServiceSnap,
    start_snap: &ServiceStartSnapshot,
    has_persisted_pairing: bool,
) -> bool {
    if snap.pending {
        return false;
    }
    match snap.reading {
        ServiceReading::Answering => snap.durable == "unpaired",
        ServiceReading::Stopped => snap.bus_owner.is_none() && !has_persisted_pairing,
        ServiceReading::Checking | ServiceReading::Unavailable => {
            start_snap.phase == ServiceStartPhase::Starting
                && snap.bus_owner.is_none()
                && !has_persisted_pairing
        }
    }
}

fn waiting_for_journal(view: &View, snap: &ServiceSnap) -> welcome::Waiting {
    welcome::Waiting::from_snapshot(snap.queue, &view.waiting_sources)
        .with_imports(import_subtotal(snap, &view.waiting_sources))
}

fn journal_stage(
    view: &View,
    snap: &ServiceSnap,
    authoritatively_unpaired: bool,
    first_fill: bool,
    extra_staged: &[CatalogStagedReview],
) -> Option<journal_pane::Stage> {
    if authoritatively_unpaired {
        return journal_pane::before_a_journal(
            &waiting_for_journal(view, snap),
            has_waiting_or_intake(view, snap),
        );
    }
    if !first_fill || !view.paired || snap.durable != "confirmed" || snap.pending {
        return None;
    }
    // The pane asks only about imports. What a source keeps back changes what
    // status says, not whether the journal is connected.
    let imports = shell_model::import_status_surface_with_staged(
        snap.imports.as_ref(),
        extra_staged,
        shell_model::Calm::CaughtUp,
    );
    journal_pane::with_first_journal(&view.connected_health, snap.queue, imports.pill_mark)
}

/// Follows the first journal from the memories that waited for it to the first ordinary one.
fn track_first_fill(state: &DeckState, view: &View, snap: &ServiceSnap) {
    if snap.reading != ServiceReading::Answering || snap.pending {
        return;
    }
    match snap.durable.as_str() {
        "unpaired" => {
            state.first_fill.set(None);
            match waiting_for_journal(view, snap) {
                welcome::Waiting::Count(count) | welcome::Waiting::ImportsOnly(count) => {
                    state.waited_for_journal.set(count);
                }
                welcome::Waiting::Uncounted => {
                    let known = state.waited_for_journal.get();
                    state.waited_for_journal.set(known.max(1));
                }
                welcome::Waiting::Unknown => {}
            }
        }
        "confirmed" => {
            let waited = state.waited_for_journal.take();
            if waited > 0 {
                state.first_fill.set(Some(journal_pane::FirstFill {
                    most: waited,
                    emptied: false,
                }));
                state.unpaired_status_requested.set(false);
            }
            if let Some(fill) = state.first_fill.get() {
                state
                    .first_fill
                    .set(fill.advanced(&view.connected_health, snap.queue));
            }
        }
        _ => {}
    }
}

fn has_waiting_or_intake(view: &View, snap: &ServiceSnap) -> bool {
    snap.queue.is_some_and(|n| n > 0)
        || !view.waiting_sources.is_empty()
        || snap
            .imports
            .as_ref()
            .is_some_and(|d| d.waiting > 0 || d.sending)
        || view.kept.bytes > 0
        || intake_has_any_rows(&view.intake)
}

fn apply_view(state: &DeckState, view: &View) {
    let ui = &state.ui;
    ui.greet.set_text(shell_model::greeting_now());
    let host = HOST_UP.with(|cell| cell.get());
    let show_pause = view.service == ServiceReading::Answering
        && view.pause.is_none()
        && any_local_source_active(view)
        && shell_model::header_shows_pause(host == Some(true), host.is_none());
    match &view.pause {
        Some(left) => {
            ui.pause_line.set_text(&shell_model::pause_line(*left));
            ui.pause_line.set_visible(true);
            ui.pause_button.set_visible(false);
            ui.resume_button.set_visible(true);
        }
        None => {
            ui.pause_line.set_visible(false);
            ui.pause_button.set_visible(show_pause);
            ui.resume_button.set_visible(false);
        }
    }
    QUIT_ROW.with(|slot| {
        if let Some(row) = slot.borrow().as_ref() {
            row.set_visible(quit_on_help());
        }
    });
    let snap = effective_snap(state.runtime.borrow().deck_fixture.as_ref());
    reconcile_discovery_transient_state(&mut state.runtime.borrow_mut(), &snap);
    let extra_staged = current_extra_staged(state, view, &snap);
    paint_pairing(state, view, &snap, &extra_staged);
    if let Some(imports) = &snap.imports {
        ui.page
            .imports
            .refresh(imports, &extra_staged, view.offline, &view.intake);
    }
    {
        let rt = state.runtime.borrow();
        let discovery = discovery_input_from_snap(&snap, Some(&rt));
        let unpaired = snap.reading == ServiceReading::Answering
            && discovery.pairing_status
                == Some(shell_model::discovery_model::DiscoveryPairingStatus::Unpaired);
        let setup = unpaired.then_some(if discovery.state.is_some() {
            JournalSetup::Above
        } else {
            JournalSetup::Here
        });
        ui.page.imports.refresh_discovery(discovery);
        if let Some(observer) = rt.takeout_photos_observer.as_ref() {
            observer(snap.takeout_photos_raw.as_deref(), setup);
        }
    }
    maybe_record_discovery_seen(state, &snap);
    let import_doc = (view.service == ServiceReading::Answering)
        .then_some(snap.imports.as_ref())
        .flatten();
    let import_surface = shell_model::import_status_surface_with_staged(
        import_doc,
        &extra_staged,
        shell_model::Calm::of(
            snap.delivery_confirmed,
            snap.holds_uncounted,
            snap.has_refused,
        ),
    );
    if !should_suppress_import_status_row(import_doc)
        && let Some(sub) = &import_surface.row_sub
    {
        ui.import_attention_sub.set_text(sub);
        apply_mark_kind(
            &ui.import_attention_mark,
            status_row_mark_kind(import_doc, import_surface.pill_mark),
        );
        if let Some(a11y) = &import_surface.row_accessible {
            ui.import_attention_a11y.set_text(a11y);
        }
        ui.import_attention.set_visible(true);
    } else {
        ui.import_attention.set_visible(false);
    }
    paint_waiting_section(state, view);
    paint_technical_details(state, view);
    paint_screen_lock_notice(state, view);
    let confirmed = snap.reading == ServiceReading::Answering && snap.durable == "confirmed";
    ui.page
        .screenshots
        .update(snap.screenshots.as_ref(), &view.intake, confirmed);
    ui.page
        .folders
        .update(snap.folders.as_ref(), &view.intake, confirmed);
    let starting_service = ui.start.borrow().is_starting(view.service);
    for tile in ui.tiles.iter().filter(|tile| tile.id != TileId::Import) {
        let switch_on = view.switch_on(tile.id);
        let word = if starting_service {
            StateWord::Off
        } else {
            view.source_word(tile.id)
        };
        let sub = view.tile_sub(tile.id, starting_service);
        let elsewhere = tile.id == TileId::Obsidian
            && snap.reading == ServiceReading::Answering
            && snap.durable == "confirmed"
            && snap.obsidian == Some(solstone_linux::obsidian::State::Off)
            && !snap.others.is_empty();
        let sub = if elsewhere {
            tile.word
                .set_text(&solstone_linux::shared_sources::heading(&snap.others));
            Some(elsewhere_sub(&snap.others[0]))
        } else if starting_service && switch_on == Some(true) {
            tile.word.set_text(text!("linux.copy.starting"));
            sub
        } else {
            tile.word.set_text(shell_model::state_label(word));
            sub
        };
        paint_word(&tile.word, word);
        name_switch_tile(tile);
        if elsewhere {
            apply_mark_kind(&tile.mark, MarkKind::OtherDevice);
        } else {
            paint_mark(&tile.mark, word);
        }
        match sub {
            Some(text) => {
                tile.sub.set_text(&text);
                tile.sub.set_visible(true);
            }
            None => tile.sub.set_visible(false),
        }
        if let Some(switch) = &tile.switch {
            if let Some(aid) = AgentSessionId::from_tile(tile.id) {
                let status = view.agent_sessions.source(aid);
                let local_busy = match aid {
                    AgentSessionId::ClaudeCode => view.claude_code_busy,
                    AgentSessionId::Codex => view.codex_busy,
                };
                switch.set_visible(status.enabled);
                switch.set_sensitive(
                    view.service == ServiceReading::Answering && !(status.busy || local_busy),
                );
                ui.tile_painting.set(true);
                paint_switch(switch, status.enabled);
                ui.tile_painting.set(false);
            } else if let Some(on) = switch_on
                && !switch.has_focus()
                && switch.is_sensitive()
            {
                ui.tile_painting.set(true);
                paint_switch(switch, on);
                ui.tile_painting.set(false);
            }
        }
    }
    if let Some(import_tile) = ui.tiles.iter().find(|tile| tile.id == TileId::Import) {
        let discovery_unseen =
            if view.service == ServiceReading::Answering && snap.durable == "confirmed" {
                snap.import_discovery
                    .as_ref()
                    .map(|d| d.unseen)
                    .unwrap_or(0)
            } else {
                0
            };
        let takeout_photos_raw =
            if view.service == ServiceReading::Answering && snap.durable == "confirmed" {
                snap.takeout_photos_raw.as_deref()
            } else {
                None
            };
        let model = shell_model::import_tile_model_with_photos(
            import_doc,
            &extra_staged,
            view.offline,
            discovery_unseen,
            takeout_photos_raw,
        );
        paint_import_tile(import_tile, &model);
    }
    let mut hidden = false;
    let mut any_fact_visible = false;
    for fact in &ui.facts {
        let id = fact.id;
        let (so_far, last) = facts_for(id, &view.intake);
        if so_far.is_none() && (id != TileId::Terminal || view.terminal_visible) {
            hidden = true;
        }
        let show_row = if id == TileId::Terminal && !view.terminal_visible {
            false
        } else if !view.paired {
            source_has_intake(id, &view.intake)
        } else {
            true
        };
        fact.row.set_visible(show_row);
        if !show_row {
            continue;
        }
        any_fact_visible = true;
        let so_far = so_far.as_deref().unwrap_or_default();
        let last = last.as_deref().unwrap_or_default();
        fact.so_far.set_text(so_far);
        fact.last.set_text(last);
        fact.a11y.set_text(
            &[home_tile_name(id), so_far, last]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    ui.sources_head.set_visible(any_fact_visible);
    // A switch waiting on its save keeps the owner's flip until the app answers.
    ui.computer_painting.set(true);
    if ui.cursor.is_sensitive() {
        paint_switch(&ui.cursor, view.draw_cursor);
    }
    if ui.start_paused.is_sensitive() {
        paint_switch(&ui.start_paused, view.start_paused);
    }
    {
        let notices = &ui.notices;
        let choice = view.journal_notice_alerts;
        let service = notices.service.get();
        let lines = choice.zip(service).map(|(active, present)| {
            let desk = solstone_linux::notices::notice_desk(notices.display, present);
            solstone_linux::notices::notice_card_lines(active, desk)
        });
        notices
            .connection_note
            .set_visible(view.service == ServiceReading::Answering && snap.durable == "unpaired");
        notices.alerts_switch.set_sensitive(
            !notices.saving.get() && lines.is_some_and(|line| line.switch_sensitive),
        );
        if !notices.saving.get()
            && let Some(active) = choice
        {
            paint_switch(&notices.alerts_switch, active);
        }
        notices.alerts_switch.set_visible(choice.is_some());
        notices.unknown.set_visible(choice.is_none());
        notices
            .alerts_off
            .set_visible(lines.is_some_and(|line| line.show_off));
        notices
            .alerts_on
            .set_visible(lines.is_some_and(|line| line.show_on));
        notices
            .portal
            .set_visible(lines.is_some_and(|line| line.show_portal));
        notices
            .unavailable
            .set_visible(lines.is_some_and(|line| line.show_unavailable));
        notices
            .headless
            .set_visible(lines.is_some_and(|line| line.show_headless));
    }
    ui.computer_painting.set(false);
    ui.segment.set_text(&format!(
        "{} {}",
        view.segment_interval,
        solstone_linux::copy::settings_segment_help()
    ));
    if hidden {
        ui.unread.set_text(shell_model::intake_unreadable());
        ui.unread.set_visible(true);
    } else {
        ui.unread.set_visible(false);
    }
    for shelf in &ui.shelf_rows {
        let show = shelf.which == ShelfRow::Journal && view.offline_waiting.is_some();
        shelf.badge.set_visible(show);
    }
}

pub(crate) fn paint_word(label: &gtk::Label, word: StateWord) {
    label.remove_css_class("sol-review-word");
    if word == StateWord::NeedsAttention {
        label.add_css_class("sol-attn");
        label.remove_css_class("sol-faint");
    } else {
        label.add_css_class("sol-faint");
        label.remove_css_class("sol-attn");
    }
}

fn import_mark_kind(state: ImportTileState) -> MarkKind {
    match state {
        ImportTileState::NeedsAttention => MarkKind::Diamond,
        ImportTileState::ReadyToReview => MarkKind::Review,
        ImportTileState::Sending => MarkKind::Dot,
        ImportTileState::Paused | ImportTileState::Waiting | ImportTileState::Idle => {
            MarkKind::Ring
        }
    }
}

fn pill_mark_kind(mark: ImportPillMark) -> MarkKind {
    match mark {
        ImportPillMark::Good => MarkKind::Good,
        ImportPillMark::Ring => MarkKind::Ring,
        ImportPillMark::Review => MarkKind::Review,
        ImportPillMark::Sending => MarkKind::Dot,
    }
}

fn status_row_mark_kind(
    _doc: Option<&solstone_linux::import::ImportDocument>,
    pill_mark: ImportPillMark,
) -> MarkKind {
    pill_mark_kind(pill_mark)
}

fn paint_import_tile(tile: &TileWidgets, model: &ImportTileModel) {
    if let Some(a11y) = &tile.a11y {
        a11y.set_text(&model.accessible_label);
    }
    tile.sub.set_text(&model.sub_line);
    tile.sub.set_visible(true);
    tile.word.remove_css_class("sol-attn");
    tile.word.remove_css_class("sol-faint");
    tile.word.remove_css_class("sol-review-word");
    match model.state_label {
        Some(word) => {
            tile.word.set_text(word);
            tile.word.set_visible(true);
            tile.mark.set_visible(true);
            apply_mark_kind(&tile.mark, import_mark_kind(model.state));
            match model.state {
                ImportTileState::NeedsAttention => tile.word.add_css_class("sol-attn"),
                ImportTileState::ReadyToReview => tile.word.add_css_class("sol-review-word"),
                ImportTileState::Sending
                | ImportTileState::Paused
                | ImportTileState::Waiting
                | ImportTileState::Idle => {
                    tile.word.add_css_class("sol-faint");
                }
            }
        }
        None => {
            tile.word.set_visible(false);
            tile.mark.set_visible(false);
        }
    }
}

fn focus_import_pane(ui: &Rc<Ui>) {
    let imports = ui.page.imports.clone();
    let home = ui.page.home.clone();
    glib::idle_add_local_once(move || {
        if !imports.focus_entry() {
            home.grab_focus();
        }
    });
}

fn facts_for(id: TileId, file: &IntakeFile) -> (Option<String>, Option<String>) {
    if id == TileId::Import {
        return (None, None);
    }
    let Some(total) = source_total(id, file) else {
        return (None, None);
    };
    let last_raw = source_counter(id, file).and_then(|c| c.last.as_deref());
    let last = shell_model::source_last_now(file, last_raw);
    (
        shell_model::total_text(&total).map(str::to_owned),
        shell_model::last_text(&last).map(str::to_owned),
    )
}

fn source_total(id: TileId, file: &IntakeFile) -> Option<shell_model::ShownTotal> {
    Some(match id {
        TileId::Screen => shell_model::screen_so_far(file),
        TileId::Audio => shell_model::audio_so_far(file),
        TileId::Terminal => shell_model::terminal_so_far(file),
        TileId::Browsers => shell_model::browsers_so_far(file),
        TileId::Obsidian => shell_model::obsidian_so_far(file),
        TileId::Screenshots => shell_model::screenshots_so_far(file),
        TileId::Folders => shell_model::folders_so_far(file),
        TileId::ClaudeCode | TileId::Codex => return None,
        TileId::Import => shell_model::imports_so_far(file),
    })
}

fn source_counter(id: TileId, file: &IntakeFile) -> Option<&source_intake::Counter> {
    let IntakeFile::Rows(rows) = file else {
        return None;
    };
    Some(match id {
        TileId::Screen => &rows.screen,
        TileId::Audio => &rows.audio,
        TileId::Terminal => &rows.terminal,
        TileId::Browsers => &rows.browsers,
        TileId::Obsidian => &rows.obsidian,
        TileId::Screenshots => &rows.screenshots,
        TileId::Folders => &rows.folders,
        TileId::ClaudeCode | TileId::Codex => return None,
        TileId::Import => &rows.imports,
    })
}

fn set_fact(label: &gtk::Label, text: Option<&str>) {
    match text {
        Some(text) => {
            label.set_text(text);
            label.set_visible(true);
        }
        None => label.set_visible(false),
    }
}

fn tile_glyph(id: TileId) -> &'static str {
    match id {
        TileId::Screen => GLYPH_SCREEN,
        TileId::Audio => add_more_page::catalog_icon_paths("mic"),
        TileId::Terminal => GLYPH_TERMINAL,
        TileId::Browsers => GLYPH_BROWSERS,
        TileId::Obsidian => GLYPH_OBSIDIAN,
        TileId::Screenshots => GLYPH_SCREENSHOTS,
        TileId::Folders => GLYPH_FOLDERS,
        TileId::ClaudeCode | TileId::Codex => GLYPH_CODING_AGENT,
        TileId::Import => GLYPH_IMPORT,
    }
}

fn screen_active(view: &View) -> bool {
    view.screen_on
        || view.activity_running
        || !matches!(view.screen, StateWord::Off | StateWord::ReadyToSetUp)
}

fn browsers_ever_used(view: &View, held_custody: bool) -> bool {
    let historical = match &view.intake {
        IntakeFile::Rows(rows) => rows.browsers.total > 0,
        IntakeFile::Missing | IntakeFile::Refused => false,
    };
    historical || view.browsers_sub.is_some() || held_custody
}

fn compute_home_partition(
    state: &DeckState,
    view: &View,
    snap: &ServiceSnap,
    config: &config::Config,
) -> shell_model::HomeDeckPartition {
    let service_answering = view.service == ServiceReading::Answering;
    let (fixture, mut last_active, held_custody) = {
        let rt = state.runtime.borrow();
        (
            rt.deck_fixture.clone(),
            rt.last_active_bg.clone(),
            rt.browsers_held_custody,
        )
    };

    let terminal_configured = fixture
        .as_ref()
        .and_then(|fx| fx.terminal_on)
        .unwrap_or(config.terminal);
    let browsers_active_now = fixture
        .as_ref()
        .and_then(|fx| fx.browsers_active)
        .unwrap_or_else(|| {
            browsers_ever_used(view, held_custody) || last_active.contains(&TileId::Browsers)
        });
    let offline = *state.offline_disk_facts.borrow();
    let obsidian_configured = fixture
        .as_ref()
        .and_then(|fx| fx.obsidian_configured)
        .unwrap_or_else(|| resolve_obsidian_configured(snap, &offline));
    let screenshots_configured = fixture
        .as_ref()
        .and_then(|fx| fx.screenshots_configured)
        .unwrap_or_else(|| resolve_screenshots_configured(snap, &offline));
    let folders_configured = fixture
        .as_ref()
        .and_then(|fx| fx.folders_configured)
        .unwrap_or_else(|| resolve_folders_configured(snap, &offline));

    let mut bg = Vec::with_capacity(7);
    if view.terminal_visible || (!service_answering && last_active.contains(&TileId::Terminal)) {
        bg.push(BackgroundSourceFact {
            id: TileId::Terminal,
            word: view.terminal,
            mid_setup: terminal_configured && view.terminal == StateWord::ReadyToSetUp,
            browsers_active: false,
            configured_or_was_active: terminal_configured
                || last_active.contains(&TileId::Terminal),
        });
    }
    bg.push(BackgroundSourceFact {
        id: TileId::Browsers,
        word: view.browsers,
        mid_setup: false,
        browsers_active: browsers_active_now,
        configured_or_was_active: browsers_active_now || last_active.contains(&TileId::Browsers),
    });
    bg.push(BackgroundSourceFact {
        id: TileId::Obsidian,
        word: view.obsidian,
        mid_setup: snap.obsidian == Some(solstone_linux::obsidian::State::Confirm),
        browsers_active: false,
        configured_or_was_active: obsidian_configured || last_active.contains(&TileId::Obsidian),
    });
    bg.push(BackgroundSourceFact {
        id: TileId::Screenshots,
        word: view.screenshots,
        mid_setup: snap
            .screenshots
            .as_ref()
            .is_some_and(|doc| doc.mode == solstone_linux::screenshots::Mode::Choosing),
        browsers_active: false,
        configured_or_was_active: screenshots_configured
            || last_active.contains(&TileId::Screenshots),
    });
    bg.push(BackgroundSourceFact {
        id: TileId::Folders,
        word: view.folders,
        mid_setup: false,
        browsers_active: false,
        configured_or_was_active: folders_configured || last_active.contains(&TileId::Folders),
    });
    for (aid, word, local_busy, local_error) in [
        (
            AgentSessionId::ClaudeCode,
            view.claude_code,
            view.claude_code_busy,
            view.claude_code_error,
        ),
        (
            AgentSessionId::Codex,
            view.codex,
            view.codex_busy,
            view.codex_error,
        ),
    ] {
        let status = view.agent_sessions.source(aid);
        let tile = aid.tile_id();
        if status.is_visible(local_error) || (!service_answering && last_active.contains(&tile)) {
            let mid_setup = !status.enabled && (status.busy || local_busy || status.pending > 0);
            let configured_or_was_active = status.enabled
                || status.busy
                || local_busy
                || status.pending > 0
                || status.error
                || local_error
                || last_active.contains(&tile);
            bg.push(BackgroundSourceFact {
                id: tile,
                word,
                mid_setup,
                browsers_active: false,
                configured_or_was_active,
            });
        }
    }

    let partition = shell_model::partition_home_deck(
        service_answering,
        screen_active(view),
        view.audio_on,
        &bg,
    );
    if service_answering {
        last_active.clear();
        for fact in &bg {
            if !partition.inactive_background.contains(&fact.id) {
                last_active.insert(fact.id);
            }
        }
        state.runtime.borrow_mut().last_active_bg = last_active;
    }
    partition
}

fn build_add_more_input(
    state: &DeckState,
    view: &View,
    snap: &ServiceSnap,
    config: &config::Config,
) -> AddMoreInput {
    let partition = compute_home_partition(state, view, snap, config);
    let starting = state.ui.start.borrow().is_starting(view.service);
    let ids = [
        TileId::Audio,
        TileId::Screen,
        TileId::Terminal,
        TileId::Browsers,
        TileId::Obsidian,
        TileId::Screenshots,
        TileId::Folders,
        TileId::ClaudeCode,
        TileId::Codex,
    ]
    .into_iter()
    .filter(|id| match id {
        TileId::Terminal => view.terminal_visible,
        TileId::ClaudeCode => view
            .agent_sessions
            .claude_code
            .is_visible(view.claude_code_error),
        TileId::Codex => view.agent_sessions.codex.is_visible(view.codex_error),
        _ => true,
    });

    let paired_confirmed = snap.reading == ServiceReading::Answering && snap.durable == "confirmed";
    let catalog_doc = state.catalog.borrow().doc.clone();
    let catalog_status = add_more_page::project_catalog_status(
        view.service == ServiceReading::Answering,
        view.service == ServiceReading::Checking,
        paired_confirmed,
        catalog_doc.as_ref(),
    );
    let catalog = match &catalog_doc {
        Some(SourcesCatalogDocument {
            status: SourcesCatalogStatus::Ok { catalog },
            ..
        }) if catalog_status == add_more_page::AddMoreCatalogStatus::Ok => Some(catalog.clone()),
        _ => None,
    };
    let self_cid = catalog_doc.as_ref().and_then(|doc| doc.self_cid.clone());

    let local_sources = ids
        .map(|id| {
            let word = view.source_word(id);
            let sub = view.tile_sub(id, starting);
            let switch_on = view.switch_on(id);
            let active = if id == TileId::Screen {
                screen_active(view)
            } else if id == TileId::Audio {
                view.audio_on
            } else {
                !partition.inactive_background.contains(&id)
            };
            let (remote_heading, remote_sub, remote_labels) =
                if id == TileId::Obsidian && paired_confirmed {
                    if !snap.others.is_empty() {
                        (
                            Some(solstone_linux::shared_sources::heading(&snap.others)),
                            Some(elsewhere_sub(&snap.others[0])),
                            snap.others.iter().map(|o| o.device.clone()).collect(),
                        )
                    } else if let Some(cat) = &catalog
                        && shell_model::catalog_has_other_obsidian_device(cat, self_cid.as_deref())
                    {
                        let mine = self_cid
                            .as_deref()
                            .map(str::trim)
                            .filter(|cid| !cid.is_empty());
                        let mut labels = Vec::new();
                        if let (Some(mine), Some(obs)) = (
                            mine,
                            cat.device_sources.iter().find(|s| s.slug == "obsidian"),
                        ) {
                            for cid in &obs.active_on {
                                if cid == mine {
                                    continue;
                                }
                                if let Some(dev) = cat
                                    .devices
                                    .iter()
                                    .find(|d| d.client_id == *cid && !d.label.trim().is_empty())
                                    && !labels.contains(&dev.label)
                                {
                                    labels.push(dev.label.clone());
                                }
                            }
                        }
                        let heading = if labels.len() > 1 {
                            message!("linux.sharedsources.many", "count" => labels.len())
                        } else {
                            text!("linux.sharedsources.one").to_owned()
                        };
                        let sub = (!labels.is_empty()).then(|| labels.join(", "));
                        (Some(heading), sub, labels)
                    } else {
                        (None, None, Vec::new())
                    }
                } else {
                    (None, None, Vec::new())
                };
            LocalSourceCandidate {
                id,
                name: shell_model::tile_name(id).to_owned(),
                word,
                sub,
                active,
                switch_on,
                remote_heading,
                remote_sub,
                remote_labels,
            }
        })
        .collect();

    AddMoreInput {
        query: state.ui.page.add_more.query(),
        local_sources,
        catalog_status,
        catalog,
        self_cid,
        paired_confirmed,
        service_answering: view.service == ServiceReading::Answering,
    }
}

fn paint_obsidian_discovery(state: &DeckState, view: &View, snap: &ServiceSnap) {
    let (vaults, dismissed, fixture_vault_chosen) = {
        let rt = state.runtime.borrow();
        (
            rt.found_vaults.clone(),
            rt.discovery_dismissed,
            rt.deck_fixture
                .as_ref()
                .and_then(|fx| fx.obsidian_vault_chosen),
        )
    };
    let paired_confirmed = snap.reading == ServiceReading::Answering && snap.durable == "confirmed";
    let (remotes_verified, catalog_remote_obsidian) = {
        let cat = state.catalog.borrow();
        match &cat.doc {
            Some(SourcesCatalogDocument {
                status: SourcesCatalogStatus::Ok { catalog },
                self_cid,
                ..
            }) => (
                !catalog.devices_unavailable,
                shell_model::catalog_has_other_obsidian_device(catalog, self_cid.as_deref()),
            ),
            _ => (false, false),
        }
    };
    let offline = *state.offline_disk_facts.borrow();
    let obsidian_vault_ever_chosen =
        fixture_vault_chosen.unwrap_or_else(|| resolve_obsidian_vault_chosen(snap, &offline));
    let show = shell_model::should_show_obsidian_discovery(ObsidianDiscoveryInput {
        service_answering: view.service == ServiceReading::Answering,
        obsidian_off: snap.obsidian == Some(solstone_linux::obsidian::State::Off)
            || (view.obsidian == StateWord::Off && snap.obsidian.is_none()),
        obsidian_vault_ever_chosen,
        found_vault_count: vaults.len(),
        paired_confirmed,
        remotes_verified,
        remote_obsidian_present: !snap.others.is_empty() || catalog_remote_obsidian,
        dismissed,
    });
    state.ui.discovery_card.set_visible(show);
    if !show {
        return;
    }
    let vault_names: Vec<&str> = vaults.iter().map(|v| v.name.as_str()).collect();
    let body = shell_model::obsidian_discovery_body(&vault_names);
    state.ui.discovery_body.set_text(&body);
}

fn paint_quiet_fold(
    state: &Rc<DeckState>,
    view: &View,
    partition: &shell_model::HomeDeckPartition,
) {
    let ui = &state.ui;
    let Some(header) = partition.quiet_header else {
        ui.quiet_box.set_visible(false);
        let mut rt = state.runtime.borrow_mut();
        rt.last_quiet_ids.clear();
        rt.quiet_render_key = None;
        rt.quiet_rows_by_id.clear();
        return;
    };
    ui.quiet_box.set_visible(true);
    ui.quiet_label
        .set_text(&shell_model::quiet_fold_label(header));
    let expanded = state.runtime.borrow().quiet_expanded;
    ui.quiet_chevron_closed.set_visible(!expanded);
    ui.quiet_chevron_open.set_visible(expanded);
    ui.quiet_rows.set_visible(expanded);

    let starting = ui.start.borrow().is_starting(view.service);
    let selected_tile = match state.selected.get() {
        Some(SelectedPane::Tile(id)) if partition.quiet.contains(&id) => Some(id),
        _ => None,
    };
    let rows_meta: Vec<(TileId, StateWord, Option<String>)> = partition
        .quiet
        .iter()
        .copied()
        .map(|id| {
            let word = view.source_word(id);
            (id, word, view.tile_sub(id, starting))
        })
        .collect();
    let key = QuietRenderKey {
        expanded,
        selected: selected_tile,
        rows: rows_meta.clone(),
    };
    {
        let mut rt = state.runtime.borrow_mut();
        rt.last_quiet_ids = partition.quiet.clone();
        if rt.quiet_render_key.as_ref() == Some(&key) {
            return;
        }
        rt.quiet_render_key = Some(key);
        rt.quiet_rows_by_id.clear();
    }

    while let Some(child) = ui.quiet_rows.first_child() {
        ui.quiet_rows.remove(&child);
    }
    if !expanded {
        return;
    }
    let mut new_buttons = BTreeMap::new();
    for (id, word, sub) in rows_meta {
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        content.set_hexpand(true);
        let glyph = glyph_widget_px(tile_glyph(id), 18);
        glyph.set_valign(gtk::Align::Center);
        content.append(&glyph);

        let lines = gtk::Box::new(gtk::Orientation::Vertical, 1);
        lines.set_hexpand(true);
        let title = gtk::Label::new(Some(shell_model::tile_name(id)));
        title.add_css_class("sol-ink");
        title.add_css_class("sol-import-name");
        title.set_halign(gtk::Align::Start);
        title.set_xalign(0.0);
        lines.append(&title);
        if let Some(sub_text) = sub {
            let sub_label = gtk::Label::new(Some(&sub_text));
            sub_label.add_css_class("sol-faint");
            sub_label.add_css_class("sol-quiet");
            sub_label.set_halign(gtk::Align::Start);
            sub_label.set_xalign(0.0);
            crate::format::wrap_label(&sub_label);
            lines.append(&sub_label);
        }
        content.append(&lines);

        let status = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        status.set_valign(gtk::Align::Center);
        let mark = mark_widget();
        paint_mark(&mark, word);
        let state_word = gtk::Label::new(Some(shell_model::state_label(word)));
        state_word.add_css_class("sol-state");
        paint_word(&state_word, word);
        status.append(&mark);
        status.append(&state_word);
        content.append(&status);

        let chevron = gtk::Label::new(Some("›"));
        chevron.add_css_class("sol-faint");
        chevron.set_valign(gtk::Align::Center);
        content.append(&chevron);

        let button = gtk::Button::new();
        button.add_css_class("sol-quiet-row");
        if selected_tile == Some(id) {
            button.add_css_class("sol-selected");
        }
        button.set_has_frame(false);
        button.set_halign(gtk::Align::Fill);
        button.set_child(Some(&content));
        let state_click = Rc::clone(state);
        button.connect_clicked(move |_| open_tile(&state_click, id));
        ui.quiet_rows.append(&button);
        new_buttons.insert(id, button);
    }
    state.runtime.borrow_mut().quiet_rows_by_id = new_buttons;
}

fn apply_layout(state: &Rc<DeckState>) {
    let config = state.cached_config.borrow().clone();
    apply_layout_with_config(state, &config);
}

fn apply_layout_with_config(state: &Rc<DeckState>, config: &config::Config) {
    let ui = &state.ui;
    let measured = ui.window.width();
    let width = if measured > 1 {
        measured
    } else {
        ui.window.default_width()
    };
    let measured_h = ui.window.height();
    let height = if measured_h > 1 {
        measured_h
    } else {
        ui.window.default_height()
    };
    if let Some(first) = &ui.welcome
        && first.scroll.get_visible()
    {
        ui.ground.set_plain(true);
        first.layout(width, height);
        ui.body.set_margin_start(sun_bg::INSET);
        ui.body.set_margin_end(sun_bg::INSET);
        ui.shelf.set_visible(false);
        ui.shelf_button.set_visible(false);
        ui.deck_column.set_visible(false);
        ui.pane.set_visible(false);
        ui.other_box.set_visible(false);
        ui.help_slot.set_visible(false);
        ui.computer.set_visible(false);
        ui.updates.set_visible(false);
        return;
    }
    if state.welcome_connect.get() {
        ui.ground.set_plain(true);
        ui.body.set_margin_start(sun_bg::INSET);
        ui.body.set_margin_end(sun_bg::INSET);
        ui.shelf.set_visible(false);
        ui.shelf_button.set_visible(false);
        ui.deck_column.set_visible(false);
        ui.pane.set_visible(false);
        ui.other.set_visible(false);
        ui.journal_slot.remove_css_class("sol-pane");
        ui.other_box.set_visible(true);
        ui.journal_slot.set_visible(true);
        ui.help_slot.set_visible(false);
        ui.computer.set_visible(false);
        ui.updates.set_visible(false);
        return;
    }
    ui.ground.set_plain(false);
    ui.journal_slot.add_css_class("sol-pane");
    ui.other.set_visible(true);
    let class = shell_model::width_class(width);
    let phone = class == WidthClass::Phone;
    let tuck = shell_model::shelf_button(width);
    // At narrower widths, keep Start below its disclosure so it cannot push
    // the status pill under the adjacent pane.
    let start_below = ui.start_button.parent().as_ref() == Some(ui.greet_text.upcast_ref());
    if tuck && !start_below {
        ui.greet_actions.remove(&ui.start_button);
        ui.greet_text.append(&ui.start_button);
    } else if !tuck && start_below {
        ui.greet_text.remove(&ui.start_button);
        ui.greet_actions.prepend(&ui.start_button);
    }
    if tuck {
        ui.shelf_button.set_visible(true);
        ui.shelf.set_visible(state.shelf_open.get());
        // The open shelf floats over the deck. Reserving its width pushes the
        // second column under the pane.
        ui.body.set_margin_start(sun_bg::INSET);
        if state.shelf_open.get() {
            ui.shelf.add_css_class("sol-shelf-over");
        } else {
            ui.shelf.remove_css_class("sol-shelf-over");
        }
    } else {
        ui.shelf.remove_css_class("sol-shelf-over");
        ui.shelf_button.set_visible(false);
        ui.shelf.set_visible(true);
        ui.body
            .set_margin_start(sun_bg::INSET + sun_bg::SHELF_WIDTH + sun_bg::INSET);
    }

    let snap = effective_snap(state.runtime.borrow().deck_fixture.as_ref());
    let view = state.view.borrow();
    let partition = compute_home_partition(state, &view, &snap, config);
    let cols = i32::from(shell_model::deck_columns(width));
    place_tiles(state, &partition.visible, cols);
    paint_obsidian_discovery(state, &view, &snap);
    paint_quiet_fold(state, &view, &partition);
    drop(view);

    let row = state.row.get();
    let home = row == ShelfRow::Home;
    let computer = row == ShelfRow::Computer;
    // At phone width the open page covers the whole column, including the
    // status button and journal link. Keep those out of the Tab order too.
    ui.deck_column
        .set_visible(home && !(phone && state.page_open.get()));
    let journal = row == ShelfRow::Journal;
    ui.other_box.set_visible(journal);
    ui.journal_slot.set_visible(journal);
    ui.help_slot.set_visible(row == ShelfRow::Help);
    ui.computer.set_visible(computer);
    #[cfg(feature = "glow")]
    ui.glow.layout(row, &ui.shelf_rows);
    let updates = row == ShelfRow::Updates;
    if updates {
        paint_updates(ui, config);
    }
    ui.updates.set_visible(updates);
    if !home {
        ui.other.set_text(shelf_label(row));
    }
    for shelf in &ui.shelf_rows {
        if shelf.which == row {
            shelf.button.add_css_class("sol-selected");
        } else {
            shelf.button.remove_css_class("sol-selected");
        }
    }
    let selected = state.selected.get();
    for tile in &ui.tiles {
        if selected == Some(SelectedPane::Tile(tile.id)) {
            tile.root.add_css_class("sol-selected");
        } else {
            tile.root.remove_css_class("sol-selected");
        }
    }
    if selected == Some(SelectedPane::AddMore) {
        ui.add_more.add_css_class("sol-selected");
    } else {
        ui.add_more.remove_css_class("sol-selected");
    }

    let page_open = state.page_open.get();
    let pane_open = home && (!phone || page_open);
    let view_ref = state.view.borrow();
    let start_snap = ui.start.borrow().snapshot(snap.reading);
    let authoritatively_unpaired = !view_ref.paired
        && is_authoritatively_unpaired(&snap, &start_snap, state.persisted_pairing_present.get());
    let first_fill = state.first_fill.get();
    let extra_staged = current_extra_staged(state, &view_ref, &snap);
    let stage = journal_stage(
        &view_ref,
        &snap,
        authoritatively_unpaired,
        first_fill.is_some(),
        &extra_staged,
    );
    if let Some(stage) = stage {
        ui.journal_pane.paint(
            stage,
            first_fill.map_or(0, |fill| fill.most),
            &view_ref.waiting_sources,
            view_ref.mark.as_ref(),
        );
    }
    let journal_behind = stage.is_some() && !state.unpaired_status_requested.get();
    let journal_open = home && !page_open && journal_behind;
    let show_compact_setup = phone && !pane_open && authoritatively_unpaired;
    let compact_waiting =
        show_compact_setup && matches!(stage, Some(journal_pane::Stage::Waiting(_)));
    ui.journal_waiting.paint(stage);
    ui.journal_waiting.root.set_visible(compact_waiting);
    // The row above the tiles has the create button while memories wait.
    if let Some(create) = ui.home_setup.first_child() {
        create.set_visible(!compact_waiting);
    }
    drop(view_ref);
    if home && !page_open {
        ui.journal_pane.root.set_visible(journal_open);
        ui.page.status.set_visible(!journal_open);
        ui.page.box_.set_visible(false);
        ui.page.add_more.root.set_visible(false);
    } else {
        ui.journal_pane.root.set_visible(false);
    }
    ui.status_home.set_visible(phone);
    ui.home_setup.set_visible(show_compact_setup);
    ui.pane.set_visible(pane_open && home);
    if pane_open && !phone {
        ui.pane.set_halign(gtk::Align::End);
        ui.pane.set_size_request(PANE_WIDTH, -1);
        ui.pane.set_margin_start(0);
        ui.pane.set_margin_top(0);
        ui.pane.set_margin_end(0);
        ui.pane.set_margin_bottom(0);
        ui.body.set_margin_end(PANE_WIDTH + PANE_GUTTER);
    } else if pane_open && phone {
        ui.pane.set_halign(gtk::Align::Fill);
        ui.pane.set_size_request(-1, -1);
        ui.pane.set_margin_start(ui.body.margin_start());
        ui.pane.set_margin_top(sun_bg::HEADER_HEIGHT);
        ui.pane.set_margin_end(ui.body.margin_start());
        ui.pane.set_margin_bottom(0);
        ui.body.set_margin_end(sun_bg::INSET);
    } else {
        ui.body.set_margin_end(sun_bg::INSET);
    }
    // Keep Pause and the complete waiting count together. A clipped header
    // would also push the right-hand source switches out of reach.
    let horizontal = gtk::Orientation::Horizontal;
    let room = width - ui.body.margin_start() - ui.body.margin_end() - 2 * sun_bg::INSET;
    let need = ui.greet_text.measure(horizontal, -1).0
        + ui.greet_row.spacing()
        + ui.greet_actions.measure(horizontal, -1).0;
    ui.greet_row.set_orientation(if need > room {
        gtk::Orientation::Vertical
    } else {
        horizontal
    });
    let phone_page = phone && page_open;
    // The desktop close sits on this corner. The page's way back is a link.
    ui.page.close.set_visible(false);
    let back_label = if phone_page || journal_behind {
        text!("linux.window.home")
    } else {
        text!("linux.window.status.vaff1290e")
    };
    if page_open {
        ui.page.home.set_label(back_label);
        ui.page.home.set_visible(true);
        ui.page.add_more.home.set_label(back_label);
        ui.page.add_more.home.set_visible(true);
    } else {
        ui.page.home.set_visible(false);
        ui.page.add_more.home.set_visible(false);
    }
    if phone && pane_open {
        ui.pane.add_css_class("sol-flush");
    } else {
        ui.pane.remove_css_class("sol-flush");
    }
    let snap = effective_snap(state.runtime.borrow().deck_fixture.as_ref());
    maybe_record_discovery_seen(state, &snap);
}

fn place_tiles(state: &Rc<DeckState>, visible_ids: &[TileId], cols: i32) {
    let cols = cols.max(1);
    let offline = {
        let view = state.view.borrow();
        view.offline || view.service != ServiceReading::Answering
    };
    let fixture_offline = state
        .runtime
        .borrow()
        .deck_fixture
        .as_ref()
        .and_then(|fx| fx.offline)
        .unwrap_or(false);
    let cards = home_tiles::sync_cards(state, offline || fixture_offline);
    let sources: Vec<String> = visible_ids
        .iter()
        .filter_map(|id| home_tiles::source_card_key(*id))
        .collect();
    let pins: Vec<String> = cards.iter().map(|(key, _)| key.clone()).collect();
    let arranged = home_tiles::arrange(state, &sources, &pins);
    let mut placed: Vec<String> = arranged.clone();
    let has_import = visible_ids.contains(&TileId::Import);
    if has_import {
        placed.push("import".to_owned());
    }
    let next_key = (placed, cols);
    {
        let mut rt = state.runtime.borrow_mut();
        if rt.placed_key.as_ref() == Some(&next_key) {
            return;
        }
        rt.placed_key = Some(next_key);
        rt.placed_visible = visible_ids.to_vec();
    }
    let grid = &state.ui.grid;
    while let Some(child) = grid.first_child() {
        grid.remove(&child);
    }
    let mut index = 0i32;
    let mut attach = |widget: &gtk::Widget| {
        grid.attach(widget, index % cols, index / cols, 1, 1);
        index += 1;
    };
    for key in &arranged {
        if let Some((_, root)) = cards.iter().find(|(k, _)| k == key) {
            attach(root.upcast_ref());
        } else if let Some(tile) = state
            .ui
            .tiles
            .iter()
            .find(|t| home_tiles::source_card_key(t.id).as_deref() == Some(key.as_str()))
        {
            attach(tile.root.upcast_ref());
        }
    }
    // Import and add more stay last, and they are not drop targets.
    if has_import && let Some(tile) = state.ui.tiles.iter().find(|t| t.id == TileId::Import) {
        attach(tile.root.upcast_ref());
    }
    attach(state.ui.add_more.upcast_ref());
}

fn shelf_label(row: ShelfRow) -> &'static str {
    match row {
        ShelfRow::Home => text!("linux.window.home.vcb176487"),
        ShelfRow::Journal => text!("linux.window.yourjournal"),
        ShelfRow::Computer => text!("linux.window.thiscomputer"),
        #[cfg(feature = "glow")]
        ShelfRow::Glow => text!("linux.glow.name"),
        ShelfRow::Updates => text!("linux.window.updates"),
        ShelfRow::Help => text!("linux.window.help"),
    }
}

fn shelf_button_mode(width: i32) -> bool {
    shell_model::shelf_button(width.max(1))
}

/// Frame captures set a width, an open shelf, or a source page. Unset does nothing.
fn apply_shot_hooks(state: &Rc<DeckState>) {
    if let Ok(raw) = std::env::var("SOLSTONE_WINDOW_WIDTH")
        && let Ok(width) = raw.parse::<i32>()
        && (400..4000).contains(&width)
    {
        state.ui.window.set_default_width(width);
    }
    if let Ok(raw) = std::env::var("SOLSTONE_WINDOW_HEIGHT")
        && let Ok(height) = raw.parse::<i32>()
        && (480..2000).contains(&height)
    {
        state.ui.window.set_default_height(height);
    }
    if std::env::var("SOLSTONE_SHELF_OPEN").ok().as_deref() == Some("1") {
        state.shelf_open.set(true);
    }
    if let Some(query) = state
        .runtime
        .borrow()
        .deck_fixture
        .as_ref()
        .and_then(|fx| fx.add_more_search.clone())
    {
        state.ui.page.add_more.set_query(&query);
    }
    let Ok(which) = std::env::var("SOLSTONE_OPEN_PAGE") else {
        return;
    };
    if which == "computer" {
        state.row.set(ShelfRow::Computer);
        paint_start_at_login(state);
        return;
    }
    if which == "add_more" {
        state.selected.set(Some(SelectedPane::AddMore));
        state.page_open.set(true);
        let config = load_cached_config();
        let snap = effective_snap(state.runtime.borrow().deck_fixture.as_ref());
        let view = state.view.borrow();
        let input = build_add_more_input(state, &view, &snap, &config);
        state.ui.page.show_add_more(input);
        return;
    }
    let id = match which.as_str() {
        "screen" => Some(TileId::Screen),
        "audio" => Some(TileId::Audio),
        "terminal" => Some(TileId::Terminal),
        "browsers" => Some(TileId::Browsers),
        "obsidian" => Some(TileId::Obsidian),
        "screenshots" => Some(TileId::Screenshots),
        "folders" => Some(TileId::Folders),
        "claude_code" => Some(TileId::ClaudeCode),
        "codex" => Some(TileId::Codex),
        "import" => Some(TileId::Import),
        _ => None,
    };
    if let Some(id) = id {
        state.selected.set(Some(SelectedPane::Tile(id)));
        state.page_open.set(true);
        let snap = effective_snap(state.runtime.borrow().deck_fixture.as_ref());
        let view = state.view.borrow();
        let extra = current_extra_staged(state, &view, &snap);
        let rt = state.runtime.borrow();
        state.ui.page.show_tile(id, &view, &snap, &extra, Some(&rt));
    }
}

struct ReadViewRuntime<'a> {
    browsers_held_custody: bool,
    browsers_was_active: bool,
    browsers_stale_grace: &'a mut shell_model::BrowserStaleGrace,
    agent_busy: &'a BTreeSet<AgentSessionId>,
    agent_errors: &'a BTreeSet<AgentSessionId>,
    audio_starting: bool,
}

/// Audio's word while it is on and the app is running.
fn live_audio_word(available: bool, starting: bool) -> StateWord {
    match (available, starting) {
        (true, _) => StateWord::On,
        (false, true) => StateWord::Checking,
        (false, false) => StateWord::Unavailable,
    }
}

fn audio_starting(asked: Option<Instant>, now: Instant) -> bool {
    asked.is_some_and(|at| now.saturating_duration_since(at) < AUDIO_STARTS_WITHIN)
}

fn read_view(
    config: &config::Config,
    seen_report: &Cell<bool>,
    daemon_up: Option<bool>,
    deck_fixture: Option<&DeckFixture>,
    rt: ReadViewRuntime<'_>,
) -> View {
    let intake = read_cached_intake(&config.state_dir().join(source_intake::FILENAME));
    let snap = effective_snap(deck_fixture);
    let paused = pause_left(config, &snap);
    let app_paused = paused.is_some();
    let answering = snap.reading == ServiceReading::Answering;
    let live = answering && snap.capture != "waiting";
    let activity_running = live
        && config.desktop_capture
        && !snap.activity_fault
        && shell_model::activity_running(
            snap.activity_source,
            app_paused,
            snap.activity_through_pause,
        );
    let live_activity_only = snap.activity_only(config.activity_only);
    let audio = if !config.audio_capture || live_activity_only {
        StateWord::Off
    } else if app_paused {
        StateWord::Paused
    } else if !live {
        StateWord::Checking
    } else {
        live_audio_word(snap.audio_available, rt.audio_starting)
    };
    let screen = screen_now(config, app_paused, activity_running, &snap);
    let daemon_up = if snap.reading == ServiceReading::Answering {
        Some(true)
    } else {
        daemon_up
    };
    let (terminal, terminal_reason, terminal_detail_reason, terminal_can_retry) =
        terminal_word(config, daemon_up, app_paused);
    let historical_browsers = match &intake {
        IntakeFile::Rows(rows) => rows.browsers.total > 0,
        IntakeFile::Missing | IntakeFile::Refused => false,
    };
    let (browsers, browsers_reason, browsers_detail_reason, browsers_room_full, browsers_sub) =
        browsers_word(
            config,
            seen_report,
            snap.reading == ServiceReading::Answering,
            historical_browsers || rt.browsers_held_custody || rt.browsers_was_active,
            rt.browsers_stale_grace,
        );
    let obsidian = obsidian_word(&snap);
    let (screenshots, screenshots_sub) =
        snap.screenshots
            .as_ref()
            .map_or((StateWord::Checking, None), |doc| {
                (
                    solstone_linux::screenshots::word(doc),
                    solstone_linux::screenshots::tile_line(doc),
                )
            });
    let (folders, folders_sub) = snap
        .folders
        .as_ref()
        .map_or((StateWord::Checking, None), |doc| {
            (
                solstone_linux::folders::word(doc),
                solstone_linux::folders::tile_line(doc),
            )
        });
    let (mut paired, mut offline, mut offline_waiting) = journal_face(&snap);
    let connected_health = snap.health.clone();
    let connected_waiting = if paired && !offline {
        snap.queue
            .and_then(|count| (count > 0).then_some(count as u64))
    } else {
        None
    };
    let waiting_sources = snap.waiting_sources.clone();
    let held_segments = snap.held_segments.clone();
    let mut connection = paired.then(|| connection_words(&connected_health).to_owned());
    let mut last_reached = if paired {
        snap.last_sync.and_then(shell_model::relative_unix_now)
    } else {
        None
    };
    let mut fixture_mark = false;
    apply_journal_fixture(
        &mut paired,
        &mut offline,
        &mut offline_waiting,
        &mut connection,
        &mut last_reached,
        &mut fixture_mark,
    );
    let agent_sessions = snap.agent_sessions;
    let claude_code_busy = rt.agent_busy.contains(&AgentSessionId::ClaudeCode);
    let codex_busy = rt.agent_busy.contains(&AgentSessionId::Codex);
    let claude_code_error = rt.agent_errors.contains(&AgentSessionId::ClaudeCode);
    let codex_error = rt.agent_errors.contains(&AgentSessionId::Codex);
    let claude_code = shell_model::agent_session_tile_word(
        agent_sessions.claude_code,
        app_paused,
        claude_code_busy,
        claude_code_error,
    );
    let codex = shell_model::agent_session_tile_word(
        agent_sessions.codex,
        app_paused,
        codex_busy,
        codex_error,
    );
    let terminal_word_held = hold_pause_word(terminal, app_paused);
    let terminal_visible = shell_model::terminal_source_visible(
        agent_sessions.terminal_available,
        config.terminal,
        terminal_word_held,
    );
    let mut view = View {
        service: snap.reading,
        screen_on: config.desktop_capture,
        audio_on: config.audio_capture,
        audio,
        terminal_on: config.terminal,
        screen: hold_pause_word(screen.word, app_paused),
        screen_sub: screen.sub,
        screen_start: snap.screen_start,
        screen_retry_seq: snap.screen_retry_seq,
        audio_available: audio == StateWord::On,
        activity_running,
        terminal: terminal_word_held,
        terminal_visible,
        terminal_reason,
        terminal_detail_reason,
        terminal_can_retry,
        browsers: hold_pause_word(browsers, app_paused),
        browsers_reason,
        browsers_detail_reason,
        browsers_room_full,
        browsers_sub,
        obsidian: hold_pause_word(obsidian, app_paused),
        obsidian_attention: snap.obsidian_attention,
        screenshots,
        screenshots_sub,
        folders,
        folders_sub,
        agent_sessions,
        claude_code,
        codex,
        claude_code_busy,
        codex_busy,
        claude_code_error,
        codex_error,
        intake,
        pause: paused,
        paired,
        fixture_mark,
        mark: snap.mark.clone(),
        offline,
        offline_waiting,
        connected_health,
        connected_waiting,
        waiting_sources,
        held_segments,
        daemon_version: snap.daemon_version.clone(),
        config_path: snap.config_path.clone(),
        connection,
        last_reached,
        kept: snap.kept,
        activity_source: config.activity_source,
        activity_titles: config.activity_titles,
        activity_urls: config.activity_urls,
        activity_through_pause: config.activity_through_pause,
        activity_only: config.activity_only,
        live_activity_only,
        exclude_apps: config.activity_exclude_apps.len(),
        exclude_titles: config.activity_exclude_titles.len(),
        draw_cursor: config.draw_cursor,
        start_paused: config.start_paused,
        segment_interval: config.segment_interval,
        journal_notice_alerts: snap.journal_notice_alerts,
        screen_lock_unseen: screen_lock_notice_report(
            snap.reading,
            snap.screen_lock_unseen.as_deref(),
        )
        .map(str::to_owned),
    };
    if let Some(fx) = deck_fixture {
        if let Some(on) = fx.screen_on {
            view.screen_on = on;
        }
        if let Some(word) = fx.screen {
            view.screen = word;
        }
        if let Some(on) = fx.terminal_on {
            view.terminal_on = on;
        }
        if let Some(word) = fx.terminal {
            view.terminal = word;
        }
        view.terminal_visible = shell_model::terminal_source_visible(
            view.agent_sessions.terminal_available,
            view.terminal_on,
            view.terminal,
        );
        if let Some(word) = fx.browsers {
            view.browsers = word;
        }
        if let Some(sub) = &fx.browsers_sub {
            view.browsers_sub = Some(sub.clone());
        }
        if let Some(word) = fx.obsidian {
            view.obsidian = word;
        }
        if let Some(word) = fx.screenshots {
            view.screenshots = word;
        }
        if let Some(sub) = &fx.screenshots_sub {
            view.screenshots_sub = Some(sub.clone());
        }
        if let Some(word) = fx.folders {
            view.folders = word;
        }
        if let Some(sub) = &fx.folders_sub {
            view.folders_sub = Some(sub.clone());
        }
        if let Some(p) = fx.paired {
            view.paired = p;
            if p {
                view.fixture_mark = true;
                view.connection = Some(
                    if fx.offline == Some(true) {
                        solstone_linux::copy::journal_offline()
                    } else {
                        solstone_linux::copy::journal_connected()
                    }
                    .to_owned(),
                );
                view.last_reached = fixture_reached(0);
            }
        }
        if let Some(off) = fx.offline {
            view.offline = off;
        }
        if let Some(waiting) = fx.offline_waiting {
            view.offline_waiting = Some(waiting);
        }
        if let Some(ref health) = fx.health {
            view.connected_health = health.clone();
            if view.paired {
                view.connection = Some(connection_words(health).to_owned());
            }
        }
        if let Some(cw) = fx.connected_waiting {
            view.connected_waiting = Some(cw);
        }
        if let Some(ref ws) = fx.waiting_sources {
            view.waiting_sources = ws.clone();
        }
        if let Some(ref hs) = fx.held_segments {
            view.held_segments = hs.clone();
        }
    }
    view
}

fn current_snap() -> ServiceSnap {
    SERVICE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|snap| snap.borrow().clone())
            .unwrap_or_else(ServiceSnap::unread)
    })
}

fn import_subtotal(snap: &ServiceSnap, sources: &[String]) -> Option<u64> {
    let imports = snap.imports.as_ref()?;
    (!imports.store_error && sources.iter().any(|s| s == "import")).then_some(imports.waiting)
}

/// Pairing and the deck poll separately. A partial total can only borrow
/// import detail from the same daemon and association state.
pub(crate) fn pairing_waiting(
    owner: Option<&str>,
    doc: &solstone_linux::window_control::ControlModel,
) -> welcome::Waiting {
    let sample = welcome::Waiting::from_snapshot(doc.queue_count, &doc.waiting_sources);
    if owner.is_none() || sample != welcome::Waiting::Uncounted {
        return sample;
    }
    let snap = current_snap();
    if snap.reading == ServiceReading::Answering
        && snap.bus_owner.as_deref() == owner
        && snap.durable == doc.durable
    {
        sample.with_imports(import_subtotal(&snap, &doc.waiting_sources))
    } else {
        sample
    }
}

fn discovery_pairing_fingerprint(snap: &ServiceSnap) -> Option<DiscoveryPairingFingerprint> {
    if snap.reading != ServiceReading::Answering || snap.durable != "confirmed" || snap.pending {
        return None;
    }
    let imports = snap.imports.as_ref()?;
    if !imports.paired_confirmed || imports.store_error {
        return None;
    }
    Some(DiscoveryPairingFingerprint {
        mark_words: snap.mark.as_ref().map(|m| m.words.clone()),
        icon_names: snap
            .mark
            .as_ref()
            .map(|m| (m.icon1.name.clone(), m.icon2.name.clone())),
    })
}

fn clear_discovery_transient_state(rt: &mut DeckRuntime) {
    rt.discovery_stopped_folder = None;
    rt.discovery_cancelled_notice = false;
    rt.discovery_transport_error = None;
    rt.last_discovery_seen_key = None;
    rt.discovery_seen_inflight_key = None;
    rt.discovery_import_visible_cycle = false;
}

fn reconcile_discovery_transient_state(rt: &mut DeckRuntime, snap: &ServiceSnap) {
    let next_fp = discovery_pairing_fingerprint(snap);
    let locked_or_missing = snap
        .import_discovery
        .as_ref()
        .is_none_or(shell_model::discovery_model::is_state_locked_or_cleared);
    let next_unlocked = next_fp.is_some() && !locked_or_missing;
    let pairing_changed = rt.discovery_pairing_fingerprint != next_fp;
    let lock_transition = rt.discovery_unlocked_active != next_unlocked;
    if pairing_changed || lock_transition {
        rt.discovery_pairing_gen = rt.discovery_pairing_gen.wrapping_add(1);
    }
    if !next_unlocked || pairing_changed {
        clear_discovery_transient_state(rt);
    }
    rt.discovery_pairing_fingerprint = next_fp;
    rt.discovery_unlocked_active = next_unlocked;
}

fn discovery_input_from_snap(
    snap: &ServiceSnap,
    rt: Option<&DeckRuntime>,
) -> crate::import_page::DiscoveryViewInput {
    use shell_model::discovery_model::DiscoveryPairingStatus;
    let pairing_status = match snap.durable.as_str() {
        "held" | "awaiting_confirmation" => Some(DiscoveryPairingStatus::MarkUnconfirmed),
        "confirmed" | "unpaired" if snap.pending => Some(DiscoveryPairingStatus::MarkUnconfirmed),
        "confirmed" => Some(DiscoveryPairingStatus::Ready),
        "unpaired" => Some(DiscoveryPairingStatus::Unpaired),
        _ => None,
    };
    let imports_valid = snap.reading == ServiceReading::Answering
        && snap.imports.as_ref().is_some_and(|d| !d.store_error);
    let ready = imports_valid
        && discovery_pairing_fingerprint(snap).is_some()
        && pairing_status == Some(DiscoveryPairingStatus::Ready);
    crate::import_page::DiscoveryViewInput {
        state: if imports_valid {
            snap.import_discovery.clone()
        } else {
            None
        },
        pairing_status,
        local_mark: if ready { snap.mark.clone() } else { None },
        busy: imports_valid && rt.is_some_and(|r| r.discovery_busy),
        transport_error: if ready {
            rt.and_then(|r| r.discovery_transport_error.clone())
        } else {
            None
        },
        cancelled_notice: ready && rt.is_some_and(|r| r.discovery_cancelled_notice),
        stopped_folder: if ready {
            rt.and_then(|r| r.discovery_stopped_folder.clone())
        } else {
            None
        },
    }
}

fn discovery_passive_surface_ready(
    window_visible: bool,
    minimized: bool,
    is_import_pane: bool,
    card_visible: bool,
    snap: &ServiceSnap,
) -> bool {
    window_visible
        && !minimized
        && is_import_pane
        && card_visible
        && discovery_pairing_fingerprint(snap).is_some()
        && snap
            .import_discovery
            .as_ref()
            .is_some_and(|d| !shell_model::discovery_model::is_state_locked_or_cleared(d))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PassiveReplyDisposition {
    IgnoreStale,
    ApplyLockedRedaction,
    ApplyUnlocked,
}

fn apply_passive_discovery_reply(
    rt: &mut DeckRuntime,
    pre_gen: u64,
    pre_pairing: Option<&DiscoveryPairingFingerprint>,
    live_snap: &ServiceSnap,
    reply: &shell_model::discovery_model::ImportDiscoveryState,
) -> PassiveReplyDisposition {
    if rt.discovery_pairing_gen != pre_gen || pre_pairing.is_none() {
        return PassiveReplyDisposition::IgnoreStale;
    }
    if discovery_pairing_fingerprint(live_snap).as_ref() != pre_pairing {
        return PassiveReplyDisposition::IgnoreStale;
    }
    if reply.locked || shell_model::discovery_model::is_state_locked_or_cleared(reply) {
        clear_discovery_transient_state(rt);
        rt.discovery_unlocked_active = false;
        rt.discovery_pairing_gen = rt.discovery_pairing_gen.wrapping_add(1);
        return PassiveReplyDisposition::ApplyLockedRedaction;
    }
    PassiveReplyDisposition::ApplyUnlocked
}

fn should_send_discovery_enter(
    window_visible: bool,
    minimized: bool,
    is_import_pane: bool,
    already_entered: bool,
) -> bool {
    window_visible && !minimized && is_import_pane && !already_entered
}

fn should_mark_discovery_seen(
    surface_ready: bool,
    state: Option<&shell_model::discovery_model::ImportDiscoveryState>,
    last_seen_id: Option<&str>,
    inflight_seen_id: Option<&str>,
) -> Option<(String, String)> {
    if !surface_ready {
        return None;
    }
    let state = state?;
    let repeat_id = shell_model::discovery_model::seen_check_id(state)?;
    let dedup_key = shell_model::discovery_model::seen_key(state)?;
    if last_seen_id == Some(dedup_key.as_str()) || inflight_seen_id == Some(dedup_key.as_str()) {
        return None;
    }
    Some((repeat_id, dedup_key))
}

fn finish_discovery_seen_ack(
    rt: &mut DeckRuntime,
    dedup_key: &str,
    reply: Option<&shell_model::discovery_model::ImportDiscoveryState>,
) {
    if rt.discovery_seen_inflight_key.as_deref() == Some(dedup_key) {
        rt.discovery_seen_inflight_key = None;
    }
    if let Some(parsed) = reply
        && (parsed.unseen == 0
            || shell_model::discovery_model::seen_key(parsed).as_deref() != Some(dedup_key))
    {
        rt.last_discovery_seen_key = Some(dedup_key.to_owned());
    }
}

struct DiscoveryActionOutcome<'a> {
    action: &'a str,
    stop_id: Option<&'a str>,
    prev_repeat_folder: Option<String>,
    pre_gen: u64,
    pre_pairing: Option<&'a DiscoveryPairingFingerprint>,
    live_snap: &'a ServiceSnap,
    parsed: &'a shell_model::discovery_model::ImportDiscoveryState,
}

/// Evaluates an explicit action reply against pairing/lock generation and explicit `stopped`/`locked`
/// flags. Returns `true` only when the reply belongs to the current live generation and may be
/// stored via `take_import_discovery`; returns `false` for stale/rejected replies from a prior lock
/// or pairing generation so late replies never overwrite current state.
fn apply_discovery_action_reply(rt: &mut DeckRuntime, outcome: DiscoveryActionOutcome<'_>) -> bool {
    let live_pairing = discovery_pairing_fingerprint(outcome.live_snap);
    let same_generation_and_pairing = rt.discovery_pairing_gen == outcome.pre_gen
        && outcome.pre_pairing.is_some()
        && live_pairing.as_ref() == outcome.pre_pairing;
    if !same_generation_and_pairing {
        clear_discovery_transient_state(rt);
        return false;
    }
    if shell_model::discovery_model::is_state_locked_or_cleared(outcome.parsed) {
        clear_discovery_transient_state(rt);
        if rt.discovery_unlocked_active {
            rt.discovery_unlocked_active = false;
            rt.discovery_pairing_gen = rt.discovery_pairing_gen.wrapping_add(1);
        }
        // Only apply a locked redaction on the current live generation so pre-lock rows
        // clear immediately; never emit stopped/cancelled notices.
        return outcome.parsed.locked;
    }
    let still_checking = outcome
        .parsed
        .one_time
        .as_ref()
        .is_some_and(|c| c.phase == shell_model::discovery_model::DiscoveryPhase::Checking)
        || outcome
            .parsed
            .repeat_check
            .as_ref()
            .is_some_and(|c| c.phase == shell_model::discovery_model::DiscoveryPhase::Checking);
    if outcome.action == "cancel" && outcome.parsed.issue.is_none() && !still_checking {
        rt.discovery_cancelled_notice = true;
    }
    if outcome.action == "stop"
        && outcome.parsed.stopped
        && !outcome.parsed.locked
        && outcome.stop_id.is_some_and(|id| !id.is_empty())
        && outcome.parsed.repeat_check.is_none()
        && outcome.parsed.issue.is_none()
        && let Some(prev) = outcome.prev_repeat_folder
    {
        rt.discovery_cancelled_notice = false;
        rt.discovery_stopped_folder = Some(prev);
    }
    true
}

fn maybe_record_discovery_seen(state: &DeckState, snap: &ServiceSnap) {
    let window_shown = crate::sun_bg::shown(&state.ui.window);
    let is_import_pane = state.row.get() == ShelfRow::Home
        && state.selected.get() == Some(SelectedPane::Tile(TileId::Import));
    let card_visible = state.ui.page.imports.is_discovery_card_visible();
    let surface_ready =
        discovery_passive_surface_ready(window_shown, false, is_import_pane, card_visible, snap);
    let pre_pairing = discovery_pairing_fingerprint(snap);
    if !surface_ready {
        state.runtime.borrow_mut().discovery_import_visible_cycle = false;
    } else {
        let (already, pre_gen) = {
            let rt = state.runtime.borrow();
            (rt.discovery_import_visible_cycle, rt.discovery_pairing_gen)
        };
        if should_send_discovery_enter(window_shown, false, is_import_pane, already) {
            state.runtime.borrow_mut().discovery_import_visible_cycle = true;
            request_import_discovery_enter(Rc::clone(&state.runtime), pre_gen, pre_pairing.clone());
        }
    }
    let next_seen = {
        let rt = state.runtime.borrow();
        should_mark_discovery_seen(
            surface_ready,
            snap.import_discovery.as_ref(),
            rt.last_discovery_seen_key.as_deref(),
            rt.discovery_seen_inflight_key.as_deref(),
        )
        .map(|(rid, key)| (rid, key, rt.discovery_pairing_gen))
    };
    if let Some((repeat_id, dedup_key, pre_gen)) = next_seen {
        state.runtime.borrow_mut().discovery_seen_inflight_key = Some(dedup_key.clone());
        request_import_discovery_seen(
            Rc::clone(&state.runtime),
            repeat_id,
            dedup_key,
            pre_gen,
            pre_pairing,
        );
    } else if snap.import_discovery.as_ref().is_none_or(|d| d.unseen == 0) {
        let mut rt = state.runtime.borrow_mut();
        rt.last_discovery_seen_key = None;
        rt.discovery_seen_inflight_key = None;
    }
}

fn take_import_discovery(doc: shell_model::discovery_model::ImportDiscoveryState) {
    SERVICE.with(|slot| {
        if let Some(snap) = slot.borrow().as_ref() {
            let mut snap = snap.borrow_mut();
            if snap.reading == ServiceReading::Answering {
                snap.import_discovery = Some(doc);
            }
        }
    });
    refresh_now();
}

fn request_import_discovery_enter(
    runtime: Rc<RefCell<DeckRuntime>>,
    pre_gen: u64,
    pre_pairing: Option<DiscoveryPairingFingerprint>,
) {
    glib::MainContext::default().spawn_local(async move {
        let parsed = crate::dbus_session::run_with_client(|client| async move {
            let owner = client.get_owner().await?;
            client
                .expect_owner(owner)
                .import_discovery_action("enter", "")
                .await
        })
        .await
        .ok()
        .and_then(|raw| shell_model::discovery_model::parse_state(&raw));
        let live_snap = effective_snap(runtime.borrow().deck_fixture.as_ref());
        if let Some(doc) = parsed {
            let disposition = apply_passive_discovery_reply(
                &mut runtime.borrow_mut(),
                pre_gen,
                pre_pairing.as_ref(),
                &live_snap,
                &doc,
            );
            match disposition {
                PassiveReplyDisposition::ApplyUnlocked
                | PassiveReplyDisposition::ApplyLockedRedaction => {
                    take_import_discovery(doc);
                }
                PassiveReplyDisposition::IgnoreStale => {}
            }
        } else {
            let mut rt = runtime.borrow_mut();
            if rt.discovery_pairing_gen == pre_gen {
                rt.discovery_import_visible_cycle = false;
            }
        }
    });
}

fn request_import_discovery_seen(
    runtime: Rc<RefCell<DeckRuntime>>,
    repeat_id: String,
    dedup_key: String,
    pre_gen: u64,
    pre_pairing: Option<DiscoveryPairingFingerprint>,
) {
    glib::MainContext::default().spawn_local(async move {
        let parsed = crate::dbus_session::run_with_client(|client| async move {
            let owner = client.get_owner().await?;
            client
                .expect_owner(owner)
                .import_discovery_action("seen", &repeat_id)
                .await
        })
        .await
        .ok()
        .and_then(|raw| shell_model::discovery_model::parse_state(&raw));
        let live_snap = effective_snap(runtime.borrow().deck_fixture.as_ref());
        let install_doc = {
            let mut rt = runtime.borrow_mut();
            if let Some(doc) = parsed.as_ref() {
                match apply_passive_discovery_reply(
                    &mut rt,
                    pre_gen,
                    pre_pairing.as_ref(),
                    &live_snap,
                    doc,
                ) {
                    PassiveReplyDisposition::ApplyUnlocked => {
                        finish_discovery_seen_ack(&mut rt, &dedup_key, Some(doc));
                        true
                    }
                    PassiveReplyDisposition::ApplyLockedRedaction => true,
                    PassiveReplyDisposition::IgnoreStale => false,
                }
            } else {
                if rt.discovery_pairing_gen == pre_gen {
                    finish_discovery_seen_ack(&mut rt, &dedup_key, None);
                }
                false
            }
        };
        if install_doc && let Some(doc) = parsed {
            take_import_discovery(doc);
        }
    });
}

fn dispatch_import_discovery_action(state: &Rc<DeckState>, action: &str, id: Option<String>) {
    let is_cancel = action == "cancel";
    let (pre_pairing, pre_gen, prev_repeat_id, prev_repeat_folder) = {
        let rt = state.runtime.borrow();
        let snap = effective_snap(rt.deck_fixture.as_ref());
        let pairing = discovery_pairing_fingerprint(&snap);
        let pairing_gen = rt.discovery_pairing_gen;
        let repeat = snap
            .import_discovery
            .as_ref()
            .and_then(|d| d.repeat_check.as_ref())
            .map(|c| {
                let d = shell_model::discovery_model::folder_display_name(&c.location);
                (
                    c.id.clone(),
                    if d.is_empty() { c.location.clone() } else { d },
                )
            });
        match repeat {
            Some((rid, folder)) => (pairing, pairing_gen, Some(rid), Some(folder)),
            None => (pairing, pairing_gen, None, None),
        }
    };
    let effective_id = if action == "stop" {
        id.filter(|s| !s.is_empty()).or(prev_repeat_id)
    } else {
        id
    };

    let my_seq = {
        let mut rt = state.runtime.borrow_mut();
        if is_cancel {
            if rt.discovery_cancelling {
                return;
            }
            rt.discovery_cancelling = true;
        } else {
            if rt.discovery_busy {
                return;
            }
            rt.discovery_in_flight = rt.discovery_in_flight.saturating_add(1);
            rt.discovery_busy = true;
        }
        rt.discovery_action_seq = rt.discovery_action_seq.wrapping_add(1);
        rt.discovery_transport_error = None;
        if matches!(
            action,
            "check_downloads" | "check_folder" | "check_now" | "retry" | "close"
        ) {
            rt.discovery_cancelled_notice = false;
            rt.discovery_stopped_folder = None;
        }
        rt.discovery_action_seq
    };
    refresh(state);

    let state = Rc::clone(state);
    let action_owned = action.to_owned();
    let id_owned = effective_id.clone().unwrap_or_default();
    glib::MainContext::default().spawn_local(async move {
        let result = crate::dbus_session::run_with_client(|client| {
            let action_owned = action_owned.clone();
            let id_owned = id_owned.clone();
            async move {
                let owner = client.get_owner().await?;
                client
                    .expect_owner(owner)
                    .import_discovery_action(&action_owned, &id_owned)
                    .await
            }
        })
        .await;

        let is_latest = state.runtime.borrow().discovery_action_seq == my_seq;
        match result {
            Ok(raw) => {
                if is_latest {
                    if let Some(parsed) = shell_model::discovery_model::parse_state(&raw) {
                        let live_snap =
                            effective_snap(state.runtime.borrow().deck_fixture.as_ref());
                        let should_apply = {
                            let mut rt = state.runtime.borrow_mut();
                            apply_discovery_action_reply(
                                &mut rt,
                                DiscoveryActionOutcome {
                                    action: &action_owned,
                                    stop_id: effective_id.as_deref(),
                                    prev_repeat_folder,
                                    pre_gen,
                                    pre_pairing: pre_pairing.as_ref(),
                                    live_snap: &live_snap,
                                    parsed: &parsed,
                                },
                            )
                        };
                        if should_apply {
                            take_import_discovery(parsed);
                            if action_owned == "confirm" {
                                request_import_reconcile();
                            }
                            if action_owned == "prepare_photos"
                                && let Ok(tp_raw) =
                                    crate::dbus_session::run_with_client(|client| async move {
                                        let owner = client.get_owner().await?;
                                        client.expect_owner(owner).takeout_photos_state().await
                                    })
                                    .await
                            {
                                SERVICE.with(|slot| {
                                    if let Some(snap) = slot.borrow().as_ref() {
                                        let mut snap = snap.borrow_mut();
                                        if snap.reading == ServiceReading::Answering {
                                            snap.takeout_photos_raw = Some(tp_raw);
                                        }
                                    }
                                });
                            }
                        }
                    }
                } else {
                    let (recheck_gen, recheck_pairing) = {
                        let rt = state.runtime.borrow();
                        let snap = effective_snap(rt.deck_fixture.as_ref());
                        (
                            rt.discovery_pairing_gen,
                            discovery_pairing_fingerprint(&snap),
                        )
                    };
                    if let Ok(fresh) = crate::dbus_session::run_with_client(|client| async move {
                        let owner = client.get_owner().await?;
                        client.expect_owner(owner).import_discovery_state().await
                    })
                    .await
                        && let Some(parsed) = shell_model::discovery_model::parse_state(&fresh)
                    {
                        let live_snap =
                            effective_snap(state.runtime.borrow().deck_fixture.as_ref());
                        let disposition = apply_passive_discovery_reply(
                            &mut state.runtime.borrow_mut(),
                            recheck_gen,
                            recheck_pairing.as_ref(),
                            &live_snap,
                            &parsed,
                        );
                        if matches!(
                            disposition,
                            PassiveReplyDisposition::ApplyUnlocked
                                | PassiveReplyDisposition::ApplyLockedRedaction
                        ) {
                            take_import_discovery(parsed);
                        }
                    }
                }
            }
            Err(_) => {
                if is_latest {
                    let mut rt = state.runtime.borrow_mut();
                    if rt.discovery_pairing_gen == pre_gen {
                        rt.discovery_transport_error =
                            Some(solstone_linux::import::step_error().to_owned());
                    }
                }
            }
        }

        {
            let mut rt = state.runtime.borrow_mut();
            if is_cancel {
                rt.discovery_cancelling = false;
            } else {
                rt.discovery_in_flight = rt.discovery_in_flight.saturating_sub(1);
                rt.discovery_busy = rt.discovery_in_flight > 0;
            }
        }
        refresh(&state);
    });
}

/// Isolated Takeout Photos slot attach point: mounts a caller-provided widget inside
/// `import_page.takeout_photos_slot`, feeds it live polled `TakeoutPhotosState` JSON,
/// and returns a dispatcher wired directly to `ControlClient::takeout_photos_action`.
fn attach_takeout_photos_slot(
    state: &Rc<DeckState>,
    widget: &impl IsA<gtk::Widget>,
    observer: TakeoutPhotosObserver,
) -> TakeoutPhotosDispatcher {
    while let Some(child) = state.ui.page.imports.takeout_photos_slot.first_child() {
        state.ui.page.imports.takeout_photos_slot.remove(&child);
    }
    state.ui.page.imports.takeout_photos_slot.append(widget);
    state.ui.page.imports.takeout_photos_slot.set_visible(true);
    state.runtime.borrow_mut().takeout_photos_observer = Some(observer);

    let state_action = Rc::clone(state);
    Rc::new(move |action: &str, id: &str| {
        let action_owned = action.to_owned();
        let id_owned = id.to_owned();
        let state_inner = Rc::clone(&state_action);
        glib::MainContext::default().spawn_local(async move {
            if let Ok(raw) = crate::dbus_session::run_with_client(|client| async move {
                let owner = client.get_owner().await?;
                client
                    .expect_owner(owner)
                    .takeout_photos_action(&action_owned, &id_owned)
                    .await
            })
            .await
            {
                SERVICE.with(|slot| {
                    if let Some(snap) = slot.borrow().as_ref() {
                        let mut snap = snap.borrow_mut();
                        if snap.reading == ServiceReading::Answering {
                            snap.takeout_photos_raw = Some(raw);
                        }
                    }
                });
                refresh(&state_inner);
            }
        });
    })
}

fn effective_snap(deck_fixture: Option<&DeckFixture>) -> ServiceSnap {
    let mut snap = current_snap();
    apply_screen_fixture(&mut snap);
    if let Some(fx) = deck_fixture {
        snap.reading = ServiceReading::Answering;
        if let Some(paired) = fx.paired {
            snap.durable = if paired { "confirmed" } else { "unpaired" }.into();
        }
        if let Some(count) = fx.connected_waiting {
            snap.queue = i64::try_from(count).ok();
        }
        if let Some(delivered) = fx.delivered {
            snap.delivery_confirmed = delivered;
        }
        if let Some(offline) = fx.offline {
            snap.health = if offline { "offline" } else { "connected" }.into();
        }
        if let Some(state) = fx.obsidian_state {
            snap.obsidian = Some(state);
        } else if let Some(word) = fx.obsidian {
            snap.obsidian = Some(match word {
                StateWord::On => solstone_linux::obsidian::State::On,
                StateWord::Paused => solstone_linux::obsidian::State::Paused,
                StateWord::NeedsAttention => solstone_linux::obsidian::State::NeedsAttention,
                _ => solstone_linux::obsidian::State::Off,
            });
        }
        if let Some(imports) = &fx.imports {
            snap.imports = Some(imports.clone());
        } else if snap.imports.is_none() {
            snap.imports = Some(solstone_linux::import::ImportDocument {
                paired_confirmed: snap.durable == "confirmed",
                ..solstone_linux::import::ImportDocument::default()
            });
        }
        if let Some(disc) = &fx.import_discovery {
            snap.import_discovery = Some(disc.clone());
        }
        if let Some(mark) = &fx.mark {
            snap.mark = Some(mark.clone());
        }
        if let Some(others) = &fx.others {
            snap.others = others.clone();
        }
        if let Some(agent_sessions) = fx.agent_sessions {
            snap.agent_sessions = agent_sessions;
        }
        if let Some(report) = &fx.screen_lock_unseen {
            snap.screen_lock_unseen = Some(report.clone());
        }
    }
    snap
}

fn frame_capture_active() -> bool {
    #[cfg(feature = "pseudo-locale")]
    if crate::pseudo_dump::dump_active() {
        return true;
    }
    std::env::var("SOLSTONE_FRAME_PNG")
        .ok()
        .is_some_and(|value| !value.is_empty())
}

fn load_catalog_fixture() -> Option<SourcesCatalogDocument> {
    if !frame_capture_active() {
        return None;
    }
    let path = std::env::var("SOLSTONE_CATALOG_FIXTURE").ok()?;
    let raw = std::fs::read_to_string(path).ok()?;
    solstone_linux::sources_catalog::decode_document(&raw)
}

fn parse_state_word(raw: &str) -> Option<StateWord> {
    match raw {
        "on" => Some(StateWord::On),
        "off" => Some(StateWord::Off),
        "paused" => Some(StateWord::Paused),
        "checking" => Some(StateWord::Checking),
        "setting_up" => Some(StateWord::SettingUp),
        "ready_to_set_up" => Some(StateWord::ReadyToSetUp),
        "needs_attention" => Some(StateWord::NeedsAttention),
        "not_running" => Some(StateWord::NotRunning),
        "unavailable" => Some(StateWord::Unavailable),
        _ => None,
    }
}

fn load_deck_fixture() -> Option<DeckFixture> {
    if !frame_capture_active() {
        return None;
    }
    let path = std::env::var("SOLSTONE_DECK_FIXTURE").ok()?;
    let raw = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let obj = value.as_object()?;
    let word = |key: &str| {
        obj.get(key)
            .and_then(|v| v.as_str())
            .and_then(parse_state_word)
    };
    let flag = |key: &str| obj.get(key).and_then(|v| v.as_bool());
    let text_field = |key: &str| obj.get(key).and_then(|v| v.as_str()).map(str::to_owned);
    let discovery_vaults = obj
        .get("discovery_vaults")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        });
    let imports = obj
        .get("imports")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok());
    let import_discovery = obj
        .get("import_discovery")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .map(shell_model::discovery_model::normalize_state);
    let mark = obj
        .get("mark")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok());
    let others = obj
        .get("others")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok());
    let catalog = obj
        .get("catalog")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok());
    let tiles = obj
        .get("tiles")
        .map(serde_json::Value::to_string)
        .and_then(|raw| solstone_linux::tiles::decode_document(&raw));
    // Icons are read from files named in the fixture, never from a journal.
    let tile_icons = obj
        .get("tile_icons")
        .and_then(|v| v.as_object())
        .map(|map| {
            map.iter()
                .filter_map(|(cid, path)| {
                    let bytes = std::fs::read(path.as_str()?).ok()?;
                    Some((cid.clone(), bytes))
                })
                .collect()
        });
    let home_order = obj.get("home_order").and_then(|v| v.as_array()).map(|arr| {
        arr.iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    });
    let waiting_sources = obj
        .get("waiting_sources")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        });
    let held_segments = obj.get("held_segments").and_then(|v| {
        serde_json::from_value::<Vec<solstone_linux::sync::HeldSegmentDocument>>(v.clone()).ok()
    });
    let agent_sessions = obj
        .get("agent_sessions")
        .cloned()
        .and_then(|v| serde_json::from_value::<AgentSessionsStatus>(v).ok());
    Some(DeckFixture {
        paired: flag("paired"),
        offline: flag("offline"),
        offline_waiting: obj.get("offline_waiting").and_then(|v| v.as_i64()),
        health: text_field("health"),
        connected_waiting: obj.get("connected_waiting").and_then(|v| v.as_u64()),
        delivered: flag("delivered"),
        waiting_sources,
        held_segments,
        technical_expanded: flag("technical_expanded"),
        screen_on: flag("screen_on"),
        screen: word("screen"),
        terminal_on: flag("terminal_on"),
        terminal: word("terminal"),
        browsers_active: flag("browsers_active"),
        browsers: word("browsers"),
        browsers_sub: text_field("browsers_sub"),
        obsidian_configured: flag("obsidian_configured"),
        obsidian_vault_chosen: flag("obsidian_vault_chosen"),
        obsidian: word("obsidian"),
        obsidian_state: None,
        screenshots_configured: flag("screenshots_configured"),
        screenshots: word("screenshots"),
        screenshots_sub: text_field("screenshots_sub"),
        folders_configured: flag("folders_configured"),
        folders: word("folders"),
        folders_sub: text_field("folders_sub"),
        agent_sessions,
        quiet_expanded: flag("quiet_expanded"),
        add_more_search: text_field("add_more_search"),
        discovery_vaults,
        imports,
        import_discovery,
        mark,
        others,
        catalog,
        tiles,
        tile_icons,
        home_order,
        card_menu: text_field("card_menu"),
        lifted: text_field("lifted"),
        drop_slot: text_field("drop_slot"),
        screen_lock_unseen: text_field("screen_lock_unseen"),
        screen_lock_details_expanded: flag("screen_lock_details_expanded"),
    })
}

fn screen_now(
    config: &solstone_linux::config::Config,
    app_paused: bool,
    activity_running: bool,
    snap: &ServiceSnap,
) -> shell_model::ScreenTile {
    let activity_fault = snap.reading == ServiceReading::Answering && snap.activity_fault;
    if snap.activity_only(config.activity_only) || !config.desktop_capture {
        return shell_model::screen_tile(
            config.desktop_capture,
            snap.activity_only(config.activity_only),
            activity_running,
            snap.audio_available,
            activity_fault,
            TrayStatus::Idle,
        );
    }
    let status = if app_paused {
        Some(TrayStatus::Paused)
    } else if snap.reading == ServiceReading::Answering {
        tray_from_capture(
            &snap.capture,
            snap.capture_attention,
            snap.screen_start.as_ref(),
        )
    } else {
        None
    };
    let Some(status) = status else {
        return shell_model::ScreenTile {
            word: StateWord::Checking,
            switch_on: true,
            sub: ScreenSub::None,
        };
    };
    shell_model::screen_tile(
        config.desktop_capture,
        snap.activity_only(config.activity_only),
        activity_running,
        false,
        activity_fault,
        status,
    )
}

fn tray_from_capture(
    capture: &str,
    attention: bool,
    screen_start: Option<&ScreenStartDocument>,
) -> Option<TrayStatus> {
    match capture {
        "recording" => Some(TrayStatus::Recording),
        "idle" => match screen_start.map(|doc| doc.state.as_str()) {
            Some("starting") => Some(TrayStatus::ScreenStarting),
            Some("retrying") => Some(TrayStatus::ScreenRetrying),
            Some("missing_elements") => Some(TrayStatus::ScreenAttention(
                ScreenStartFault::MissingElements,
            )),
            Some("portal_declined") => Some(TrayStatus::ScreenAttention(
                ScreenStartFault::PortalDeclined,
            )),
            Some("start_failed") => {
                Some(TrayStatus::ScreenAttention(ScreenStartFault::StartFailed))
            }
            _ if attention => Some(TrayStatus::ScreenAttention(ScreenStartFault::StartFailed)),
            _ => Some(TrayStatus::Idle),
        },
        "paused" => Some(TrayStatus::Paused),
        "stopped" => Some(TrayStatus::Stopped),
        "waiting" if attention => match screen_start.map(|doc| doc.state.as_str()) {
            Some("login_unavailable") => {
                Some(TrayStatus::Waiting(SessionPresence::LoginUnavailable))
            }
            _ => Some(TrayStatus::Waiting(SessionPresence::Unreachable)),
        },
        "waiting" => Some(TrayStatus::Waiting(SessionPresence::NoDesktop)),
        _ => None,
    }
}

/// A frame capture can show a screen start-failure state without a failing live
/// backend. A normal launch leaves the live reading alone.
fn apply_screen_fixture(snap: &mut ServiceSnap) {
    let framed = std::env::var("SOLSTONE_FRAME_PNG")
        .ok()
        .is_some_and(|value| !value.is_empty());
    if !framed {
        return;
    }
    let Ok(raw) = std::env::var("SOLSTONE_SCREEN_STATE") else {
        return;
    };
    let (capture, attention, screen_start) = match raw.as_str() {
        "on" => ("recording", false, None),
        "retrying" => (
            "idle",
            false,
            Some(ScreenStartDocument {
                state: "retrying".into(),
                missing_elements: Vec::new(),
                pipewire: false,
            }),
        ),
        "missing_wayland" => (
            "idle",
            true,
            Some(ScreenStartDocument {
                state: "missing_elements".into(),
                missing_elements: vec!["pipewiresrc".into()],
                pipewire: true,
            }),
        ),
        "missing_x11" => (
            "idle",
            true,
            Some(ScreenStartDocument {
                state: "missing_elements".into(),
                missing_elements: vec!["ximagesrc".into()],
                pipewire: false,
            }),
        ),
        "portal_declined" => (
            "idle",
            true,
            Some(ScreenStartDocument {
                state: "portal_declined".into(),
                missing_elements: Vec::new(),
                pipewire: false,
            }),
        ),
        "start_failed" => (
            "idle",
            true,
            Some(ScreenStartDocument {
                state: "start_failed".into(),
                missing_elements: Vec::new(),
                pipewire: false,
            }),
        ),
        "desktop_unreachable" => (
            "waiting",
            true,
            Some(ScreenStartDocument {
                state: "desktop_unreachable".into(),
                missing_elements: Vec::new(),
                pipewire: false,
            }),
        ),
        _ => return,
    };
    snap.reading = ServiceReading::Answering;
    snap.capture = capture.into();
    snap.audio_available = std::env::var("SOLSTONE_AUDIO_STATE").as_deref() == Ok("on");
    snap.capture_attention = attention;
    snap.screen_start = screen_start;
    snap.obsidian = Some(solstone_linux::obsidian::State::Off);
}

fn obsidian_word(snap: &ServiceSnap) -> StateWord {
    let Some(state) = snap.obsidian else {
        return StateWord::Checking;
    };
    shell_model::obsidian_tile(ObsidianFacts {
        state,
        vaults_found: snap.obsidian_vault,
        vault_chosen: snap.obsidian_vault,
    })
}

/// A frame can show a paired journal this desktop has not reached. A normal
/// launch leaves the live reading alone.
fn apply_journal_fixture(
    paired: &mut bool,
    offline: &mut bool,
    waiting: &mut Option<i64>,
    connection: &mut Option<String>,
    last_reached: &mut Option<String>,
    named: &mut bool,
) {
    *named = false;
    let framed = std::env::var("SOLSTONE_FRAME_PNG")
        .ok()
        .is_some_and(|value| !value.is_empty());
    if !framed {
        return;
    }
    let Ok(raw) = std::env::var("SOLSTONE_JOURNAL") else {
        return;
    };
    match raw.as_str() {
        "connected" => {
            *paired = true;
            *offline = false;
            *waiting = None;
            *connection = Some(solstone_linux::copy::journal_connected().to_owned());
            *last_reached = fixture_reached(0);
            *named = true;
        }
        "offline" => {
            *paired = true;
            *offline = true;
            *waiting = None;
            *connection = Some(solstone_linux::copy::journal_offline().to_owned());
            *last_reached = fixture_reached(40 * 60);
            *named = true;
        }
        _ => {
            let Some(count) = raw.strip_prefix("offline:") else {
                return;
            };
            let Ok(count) = count.parse::<i64>() else {
                return;
            };
            if count <= 0 {
                return;
            }
            *paired = true;
            *offline = true;
            *waiting = Some(count);
            *connection = Some(solstone_linux::copy::journal_offline().to_owned());
            *last_reached = fixture_reached(40 * 60);
            *named = true;
        }
    }
}

/// The fixture's reached line, on the same scale as a real sync. `0` is just now.
fn fixture_reached(seconds_ago: u32) -> Option<String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs_f64();
    shell_model::relative_unix_now(now - f64::from(seconds_ago))
}

fn journal_face(snap: &ServiceSnap) -> (bool, bool, Option<i64>) {
    if snap.reading != ServiceReading::Answering {
        return (false, false, None);
    }
    let paired = snap.durable == "confirmed" || snap.durable == "held";
    if !paired {
        return (false, false, None);
    }
    let offline = matches!(snap.health.as_str(), "offline" | "transport-unavailable");
    let waiting = if offline {
        snap.queue.filter(|count| *count > 0)
    } else {
        None
    };
    (true, offline, waiting)
}

fn hold_pause_word(word: StateWord, app_paused: bool) -> StateWord {
    if app_paused && word == StateWord::On {
        StateWord::Paused
    } else {
        word
    }
}

fn terminal_word(
    config: &solstone_linux::config::Config,
    daemon_up: Option<bool>,
    app_paused: bool,
) -> (StateWord, Option<&'static str>, Option<&'static str>, bool) {
    if !config.terminal {
        return (
            shell_model::terminal_tile(false, true, EngineState::Off, false, app_paused),
            None,
            None,
            false,
        );
    }
    let Some(up) = daemon_up else {
        return (StateWord::Checking, None, None, false);
    };
    if !up {
        let reason = shell_model::terminal_daemon_reason(true, false);
        return (StateWord::NeedsAttention, reason, reason, false);
    }
    let Some(saved) = TerminalState::read(&config.state_dir()) else {
        return (StateWord::Checking, None, None, false);
    };
    let escalated = saved.escalated_restart();
    let word = shell_model::terminal_tile(true, true, saved.state, escalated, app_paused);
    let home_reason = shell_model::terminal_reason(saved.state, escalated);
    let detail_reason = shell_model::terminal_detail_reason(saved.state, escalated);
    let can_retry = matches!(saved.state, EngineState::TmuxNotFound) || escalated;
    (word, home_reason, detail_reason, can_retry)
}

fn browsers_word(
    config: &solstone_linux::config::Config,
    seen_report: &Cell<bool>,
    daemon_answering: bool,
    prior_configured: bool,
    stale_grace: &mut shell_model::BrowserStaleGrace,
) -> (
    StateWord,
    Option<&'static str>,
    Option<&'static str>,
    bool,
    Option<String>,
) {
    let path = solstone_linux::browser::status::running_path(
        &solstone_linux::browser::custody_root(&config.base_dir),
    );
    let running = solstone_linux::browser::status::load_running(&path);
    if running.is_some() {
        seen_report.set(true);
    }
    let updated_at_ms = running.as_ref().map(|status| status.updated_at_ms);
    let now_ms = unix_ms();
    let room_full = running.as_ref().is_some_and(|status| status.full);
    let capture_paused = running
        .as_ref()
        .is_some_and(|status| status.capture == "paused");
    let configured = prior_configured
        || running
            .as_ref()
            .is_some_and(|status| !status.browsers.is_empty() || status.held_bytes > 0);
    let stale_grace_elapsed = stale_grace.evaluate(
        configured,
        daemon_answering,
        updated_at_ms,
        now_ms,
        seen_report.get(),
        std::time::Instant::now(),
    );
    let host = BrowserHost {
        updated_at_ms,
        now_ms,
        seen_report: seen_report.get(),
        room_full,
        capture_paused,
        configured,
        daemon_answering,
        stale_grace_elapsed,
    };
    let names = running
        .as_ref()
        .map(|status| {
            status
                .browsers
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    (
        shell_model::browsers_tile(host),
        shell_model::browser_host_reason(host),
        shell_model::browser_detail_reason(host),
        room_full,
        shell_model::browsers_subline(&names),
    )
}

/// The app must report a live pause. Startup settings only describe its next run.
fn pause_left(config: &solstone_linux::config::Config, snap: &ServiceSnap) -> Option<PauseLeft> {
    let wall = unix_secs();
    snap.pause_bounded?;
    let until_wall = match pause_hold::load(&config.state_dir()) {
        Some(HeldPause::Until(deadline)) if deadline > wall => Some(deadline),
        _ => None,
    };
    match until_wall {
        Some(deadline) => {
            let left = (deadline - wall).ceil().max(0.0);
            Some(PauseLeft::Seconds(left as u32))
        }
        None => Some(PauseLeft::UntilResume),
    }
}

fn state_dir() -> std::path::PathBuf {
    load_cached_config().state_dir()
}

fn unix_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0)
}

fn unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(0)
}

const GLYPH_SCREEN: &str =
    r#"<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>"#;
const GLYPH_TERMINAL: &str = r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M7 9.5l3 2.5-3 2.5M12.5 15H17"/>"#;
const GLYPH_BROWSERS: &str = r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.6 2.4 4 5.6 4 9s-1.4 6.6-4 9c-2.6-2.4-4-5.6-4-9s1.4-6.6 4-9z"/>"#;
const GLYPH_OBSIDIAN: &str =
    r#"<path d="M12 3l7 6-2.5 11h-9L5 9z"/><path d="M12 3v9l4.5 8M12 12l-7-3"/>"#;
const GLYPH_SCREENSHOTS: &str = r#"<path d="M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16"/><rect x="8" y="9" width="8" height="6" rx="1"/>"#;
const GLYPH_FOLDERS: &str = r#"<path d="M3.5 7A1.5 1.5 0 0 1 5 5.5h4.2l2 2H19A1.5 1.5 0 0 1 20.5 9v8.5A1.5 1.5 0 0 1 19 19H5a1.5 1.5 0 0 1-1.5-1.5z"/>"#;
const GLYPH_CODING_AGENT: &str =
    r#"<path d="M8 7l-5 5 5 5"/><path d="M16 7l5 5-5 5"/><path d="M14 4l-4 16"/>"#;
const GLYPH_PLUS: &str = r#"<path d="M12 5v14M5 12h14"/>"#;
const GLYPH_HOME: &str = r#"<path d="M4 11l8-7 8 7v8a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 19z"/><path d="M10 20.5V14h4v6.5"/>"#;
const GLYPH_JOURNAL: &str = r#"<path d="M5 4.5A1.5 1.5 0 0 1 6.5 3H19v15H6.5A1.5 1.5 0 0 0 5 19.5z"/><path d="M5 19.5A1.5 1.5 0 0 0 6.5 21H19v-3"/>"#;
const GLYPH_DEVICE: &str =
    r#"<rect x="4" y="5" width="16" height="11" rx="1.5"/><path d="M2.5 19.5h19"/>"#;
const GLYPH_PHONE: &str =
    r#"<rect x="7" y="2.5" width="10" height="19" rx="2.5"/><path d="M11 18.5h2"/>"#;
const GLYPH_TABLET: &str =
    r#"<rect x="4.5" y="3" width="15" height="18" rx="2.5"/><path d="M11 18h2"/>"#;
const GLYPH_UPDATES: &str =
    r#"<path d="M12 4v10M8 10.5l4 4 4-4"/><path d="M4 12a8 8 0 1 0 16 0"/>"#;
const GLYPH_HELP: &str = r#"<circle cx="12" cy="12" r="9"/><path d="M9.5 9.5a2.5 2.5 0 1 1 3.6 2.3c-.8.4-1.1 1-1.1 1.7M12 17h.01"/>"#;

const ORANGE: (f64, f64, f64) = (232.0 / 255.0, 145.0 / 255.0, 58.0 / 255.0);
const KEPT_WALK_CAP: u32 = 10_000;
const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";

const DECK_CSS: &str = "\
.sol-display { font-family: \"Comfortaa\", sans-serif; font-weight: 700; }\
.sol-greet.sol-display { font-size: 22px; }\
.sol-name.sol-display { font-size: 17px; }\
.sol-welcome { background: transparent; padding: 24px 20px; }\
.sol-welcome.sol-welcome-compact { padding: 8px 12px; }\
.sol-welcome.sol-welcome-compact .sol-greet.sol-display { font-size: 19px; }\
.sol-wordmark.sol-display { font-size: 18px; }\
button.link, button.link:visited, button.link > label, button.link:visited > label,\
button.sol-link-btn, button.sol-link-btn > label,\
button.sol-back, button.sol-back > label,\
button.sol-welcome-link, button.sol-welcome-link > label {\
  color: #A15F17;\
  font-weight: 600;\
  text-decoration: none;\
}\
button.link:hover, button.link:hover > label,\
button.sol-link-btn:hover, button.sol-link-btn:hover > label,\
button.sol-back:hover, button.sol-back:hover > label,\
button.sol-welcome-link:hover, button.sol-welcome-link:hover > label {\
  color: #824A0E;\
  text-decoration: underline;\
}\
window.sol-dark button.link, window.sol-dark button.link:visited,\
window.sol-dark button.link > label, window.sol-dark button.link:visited > label,\
window.sol-dark button.sol-link-btn, window.sol-dark button.sol-link-btn > label,\
window.sol-dark button.sol-back, window.sol-dark button.sol-back > label,\
window.sol-dark button.sol-welcome-link, window.sol-dark button.sol-welcome-link > label {\
  color: #F2A754;\
  font-weight: 600;\
}\
window.sol-dark button.link:hover, window.sol-dark button.link:hover > label,\
window.sol-dark button.sol-link-btn:hover, window.sol-dark button.sol-link-btn:hover > label,\
window.sol-dark button.sol-back:hover, window.sol-dark button.sol-back:hover > label,\
window.sol-dark button.sol-welcome-link:hover, window.sol-dark button.sol-welcome-link:hover > label {\
  color: #F7BC78;\
}\
.sol-connect-card {\
  background-color: #FEFCF8;\
  border: 1px solid rgba(58, 46, 36, 0.14);\
  border-radius: 18px;\
  padding: 20px;\
}\
window.sol-dark .sol-connect-card {\
  background-color: #2A221C;\
  border-color: rgba(255, 244, 230, 0.16);\
}\
.sol-journal-waiting {\
  background-color: #FEFCF8;\
  border: 1px solid rgba(58, 46, 36, 0.14);\
  border-radius: 18px;\
  padding: 14px;\
}\
window.sol-dark .sol-journal-waiting {\
  background-color: #2A221C;\
  border-color: rgba(255, 244, 230, 0.16);\
}\
.sol-pane-title.sol-display { font-size: 19px; }\
.sol-lead.sol-display { font-size: 22px; }\
.sol-lead-count.sol-display { font-size: 32px; line-height: 1.05; }\
@keyframes sol-pulse { 0% { opacity: 1.0; } 50% { opacity: 0.35; } 100% { opacity: 1.0; } }\
.sol-mark-pulse { animation: sol-pulse 1.4s ease-in-out infinite; }\
.sol-held-row { padding-top: 6px; padding-bottom: 6px; border-top: 1px solid rgba(58, 46, 36, 0.10); }\
window.sol-dark .sol-held-row { border-top-color: rgba(255, 244, 230, 0.12); }\
.sol-held-error { color: #9F2D2D; font-size: 12px; }\
window.sol-dark .sol-held-error { color: #F0B4A8; }\
.sol-journal .sol-display { font-size: 13.5px; }\
.sol-state { font-size: 13.5px; font-weight: 600; }\
.sol-section { font-size: 12px; font-weight: 600; }\
.sol-rule {\
  border-bottom: 1px solid rgba(58, 46, 36, 0.14);\
  padding-bottom: 4px;\
  margin-top: 16px;\
}\
window.sol-dark .sol-rule {\
  border-bottom-color: rgba(255, 244, 230, 0.16);\
}\
.sol-row {\
  border-bottom: 1px solid rgba(58, 46, 36, 0.14);\
  padding-top: 7px;\
  padding-bottom: 7px;\
}\
window.sol-dark .sol-row {\
  border-bottom-color: rgba(255, 244, 230, 0.16);\
}\
button.sol-action {\
  background-color: #FEFCF8;\
  background-image: none;\
  border: 1px solid rgba(58, 46, 36, 0.16);\
  border-radius: 999px;\
  box-shadow: none;\
  padding: 6px 14px;\
  font-size: 13.5px;\
  font-weight: 600;\
  min-height: 0;\
  min-width: 0;\
  color: #3A2E24;\
}\
button.sol-action:hover, button.sol-action:active, button.sol-action:checked {\
  background-color: #FEFCF8;\
  background-image: none;\
  box-shadow: none;\
  color: #3A2E24;\
}\
window.sol-dark button.sol-action,\
window.sol-dark button.sol-action:hover,\
window.sol-dark button.sol-action:active {\
  background-color: #2A221C;\
  color: #F6EDE3;\
  border-color: rgba(255, 244, 230, 0.22);\
}\
button.sol-action:disabled { opacity: 0.5; }\
scrolledwindow.sol-log {\
  background-color: #FCF3E4;\
  border: 1px solid rgba(58, 46, 36, 0.14);\
  border-radius: 12px;\
}\
textview.sol-log, textview.sol-log text {\
  background-color: #FCF3E4;\
  color: #3A2E24;\
  font-family: monospace;\
  font-size: 12px;\
}\
window.sol-dark scrolledwindow.sol-log {\
  background-color: #221C19;\
  border-color: rgba(255, 244, 230, 0.16);\
}\
window.sol-dark textview.sol-log, window.sol-dark textview.sol-log text {\
  background-color: #221C19;\
  color: #F6EDE3;\
}\
.sol-tile {\
  background-color: #FEFCF8;\
  border-radius: 18px;\
  border: 1px solid rgba(58, 46, 36, 0.14);\
  padding: 12px 14px;\
  min-height: 112px;\
}\
window.sol-dark .sol-tile {\
  background-color: #2A221C;\
  border-color: rgba(255, 244, 230, 0.16);\
}\
.sol-tile.sol-selected, window.sol-dark .sol-tile.sol-selected {\
  border-color: #E8913A;\
  border-width: 2px;\
}\
.sol-tile.sol-dash {\
  background-color: rgba(254, 252, 248, 0.66);\
  background-image: none;\
  border: 1px dashed rgba(58, 46, 36, 0.28);\
}\
window.sol-dark .sol-tile.sol-dash {\
  background-color: rgba(42, 34, 28, 0.14);\
  border-color: rgba(255, 244, 230, 0.22);\
}\
.sol-sky button.sol-welcome-link, .sol-sky button.sol-welcome-link > label,\
.sol-sky button.sol-welcome-link:hover, .sol-sky button.sol-welcome-link:hover > label {\
  color: #1A1A1A;\
}\
.sol-sky button.sol-welcome-link > label { text-decoration: underline; }\
.sol-tile.sol-dash.sol-selected, window.sol-dark .sol-tile.sol-dash.sol-selected {\
  border: 2px dashed #E8913A;\
}\
.sol-pane {\
  background-color: #FEFCF8;\
  background-image: none;\
  border-radius: 0;\
  border-style: solid;\
  border-width: 0 0 0 1px;\
  border-color: rgba(58, 46, 36, 0.14);\
  box-shadow: none;\
  padding: 40px 20px 16px;\
}\
/* The 360 width is the widget's size request. A CSS min-width is the content box, so it would add this padding and cover the deck. */\
window.sol-dark .sol-pane {\
  background-color: #2A221C;\
  border-color: rgba(255, 244, 230, 0.16);\
}\
.sol-page {\
  background: none;\
  background-color: transparent;\
  border: none;\
  border-radius: 0;\
  box-shadow: none;\
  padding: 0;\
}\
window.sol-dark .sol-page {\
  background-color: transparent;\
  border-color: transparent;\
}\
button.sol-pill {\
  background-color: #FEFCF8;\
  background-image: none;\
  border: 1px solid rgba(58, 46, 36, 0.16);\
  border-radius: 999px;\
  box-shadow: none;\
  padding: 6px 13px;\
  min-height: 0;\
  min-width: 0;\
  color: #3A2E24;\
}\
menubutton.sol-pill {\
  background: none;\
  background-image: none;\
  border: none;\
  box-shadow: none;\
  padding: 0;\
  min-height: 0;\
  min-width: 0;\
}\
menubutton.sol-pill > button {\
  background-color: #FEFCF8;\
  background-image: none;\
  border: 1px solid rgba(58, 46, 36, 0.16);\
  border-radius: 999px;\
  box-shadow: none;\
  padding: 6px 13px;\
  min-height: 0;\
  min-width: 0;\
  color: #3A2E24;\
}\
menubutton.sol-pill arrow {\
  opacity: 0;\
  min-width: 0;\
  min-height: 0;\
  margin: 0;\
  padding: 0;\
}\
button.sol-pill:hover, button.sol-pill:active, button.sol-pill:checked,\
menubutton.sol-pill > button:hover, menubutton.sol-pill > button:active,\
menubutton.sol-pill > button:checked {\
  background-color: #FEFCF8;\
  background-image: none;\
  box-shadow: none;\
  color: #3A2E24;\
}\
window.sol-dark button.sol-pill,\
window.sol-dark button.sol-pill:hover,\
window.sol-dark menubutton.sol-pill > button,\
window.sol-dark menubutton.sol-pill > button:hover {\
  background-color: #2A221C;\
  color: #F6EDE3;\
  border-color: rgba(255, 244, 230, 0.22);\
}\
switch.sol-switch:checked {\
  background-color: #E8913A;\
  background-image: none;\
  border-color: #E8913A;\
}\
switch.sol-switch:checked slider {\
  background-color: #FEFCF8;\
  border: none;\
}\
checkbutton.sol-choice radio:checked, checkbutton.sol-choice check:checked {\
  background-color: #E8913A;\
  background-image: none;\
  border-color: #E8913A;\
  color: #FEFCF8;\
}\
checkbutton.sol-choice:focus-visible radio, checkbutton.sol-choice:focus-visible check {\
  outline: 2px solid #E8913A;\
  outline-offset: 2px;\
}\
.sol-tile:focus, button.sol-pill:focus, .sol-shelf-row:focus, switch.sol-switch:focus,\
menubutton.sol-pill:focus, menubutton.sol-pill > button:focus, button.sol-action:focus,\
button.sol-glyph:focus, button.sol-back:focus {\
  outline: none;\
  box-shadow: none;\
}\
.sol-tile:focus-visible, button.sol-pill:focus-visible, .sol-shelf-row:focus-visible,\
switch.sol-switch:focus-visible, menubutton.sol-pill > button:focus-visible,\
button.sol-action:focus-visible, button.sol-glyph:focus-visible, button.sol-back:focus-visible {\
  outline: 2px solid #E8913A;\
  outline-offset: 2px;\
}\
button.sol-back:focus-visible { outline-color: currentColor; }\
.sol-remote-card { border: 1px solid alpha(currentColor,0.18); border-radius: 10px; padding: 12px 14px; }\
.sol-remote-card separator { margin: 2px 0 2px 28px; background-color: alpha(currentColor,0.12); }\
.sol-remote-device { font-weight: 600; }\
.sol-quiet { font-size: 12.5px; }\
.sol-shelf.sol-shelf-over {\
  background-color: #FEFCF8;\
  background-image: none;\
  padding: 44px 8px 10px;\
  box-shadow: 0 14px 40px rgba(60, 40, 10, 0.30);\
}\
window.sol-dark .sol-shelf.sol-shelf-over {\
  background-color: #2A221C;\
  box-shadow: 0 14px 40px rgba(0, 0, 0, 0.45);\
}\
.sol-shelf-row { padding: 7px 9px; }\
button.sol-journal, .sol-journal {\
  background-color: #FEFCF8;\
  background-image: none;\
  border: 1px solid rgba(58, 46, 36, 0.16);\
  border-radius: 999px;\
  box-shadow: none;\
  padding: 7px 16px;\
  min-height: 0;\
  min-width: 0;\
}\
button.sol-journal:hover {\
  background-color: #F7EFE2;\
  background-image: none;\
}\
window.sol-dark button.sol-journal, window.sol-dark .sol-journal {\
  background-color: #2A221C;\
  border-color: rgba(255, 244, 230, 0.22);\
}\
window.sol-dark button.sol-journal:hover {\
  background-color: #352B23;\
}\
button.sol-journal:focus { outline: none; box-shadow: none; }\
button.sol-journal:focus-visible { outline: 2px solid #E8913A; outline-offset: 2px; }\
.sol-chip {\
  border-radius: 2px;\
  border: 1.5px dashed #A99C86;\
  min-width: 11px;\
  min-height: 11px;\
  background: none;\
}\
.sol-journal.sol-paired .sol-chip {\
  border-style: solid;\
  background-color: #E8913A;\
  border-color: #E8913A;\
}\
.sol-journal.sol-named .sol-chip {\
  border-style: solid;\
  border-width: 1.5px;\
  min-width: 18px;\
  min-height: 18px;\
  border-radius: 5px;\
}\
.sol-journal.sol-named .sol-chip-a {\
  background-color: #ECE9FB;\
  border-color: #6D5BD0;\
}\
.sol-journal.sol-named .sol-chip-b {\
  background-color: #DFF5F0;\
  border-color: #1F9E89;\
  transform: rotate(45deg) scale(0.82);\
}\
.sol-pane.sol-flush { border-width: 0; }\
scrolledwindow.sol-page, scrolledwindow.sol-deck-scroll {\
  background: none;\
  background-color: transparent;\
  border: none;\
}\
button.sol-glyph, button.sol-glyph:hover, button.sol-glyph:active, button.sol-glyph:checked {\
  background: none;\
  background-image: none;\
  border: none;\
  box-shadow: none;\
  padding: 0;\
  min-height: 0;\
  min-width: 0;\
  color: #3A2E24;\
}\
window.sol-dark button.sol-glyph,\
window.sol-dark button.sol-glyph:hover {\
  color: #F6EDE3;\
}\
.sol-button-row > flowboxchild {\
  padding: 0;\
}\
button.sol-back, button.sol-back:hover, button.sol-back:active, button.sol-back:checked {\
  background: none;\
  background-image: none;\
  border: none;\
  box-shadow: none;\
  padding: 0;\
  min-height: 0;\
  min-width: 0;\
}\
.sol-review-card {\
  background-color: rgba(232, 145, 58, 0.11);\
  border: 1px solid rgba(232, 145, 58, 0.42);\
  border-radius: 14px;\
  padding: 12px 14px;\
}\
window.sol-dark .sol-review-card {\
  background-color: rgba(232, 145, 58, 0.14);\
  border-color: rgba(232, 145, 58, 0.45);\
}\
.sol-review-card separator {\
  background-color: rgba(232, 145, 58, 0.24);\
  margin: 2px 0;\
}\
.sol-review-word {\
  color: #B45B0A;\
}\
window.sol-dark .sol-review-word {\
  color: #F4A95B;\
}\
button.sol-action.sol-primary,\
button.sol-action.sol-primary:hover,\
button.sol-action.sol-primary:active,\
window.sol-dark button.sol-action.sol-primary,\
window.sol-dark button.sol-action.sol-primary:hover,\
window.sol-dark button.sol-action.sol-primary:active {\
  background-color: #E8913A;\
  background-image: none;\
  border-color: #D17B24;\
  color: #24180F;\
}\
button.sol-action.sol-primary:hover,\
window.sol-dark button.sol-action.sol-primary:hover {\
  background-color: #DF8328;\
}\
.sol-import-name { font-weight: 600; }\
.sol-more-sub { font-size: 12px; }\
.sol-import-row {\
  padding-bottom: 6px;\
  border-bottom: 1px solid rgba(58, 46, 36, 0.10);\
}\
window.sol-dark .sol-import-row {\
  border-bottom-color: rgba(255, 244, 230, 0.12);\
}\
.sol-import-discovery-card {\
  background-color: rgba(58, 46, 36, 0.03);\
  border: 1px solid rgba(58, 46, 36, 0.14);\
  border-radius: 14px;\
  padding: 12px 14px;\
}\
window.sol-dark .sol-import-discovery-card {\
  background-color: rgba(255, 244, 230, 0.04);\
  border-color: rgba(255, 244, 230, 0.14);\
}\
.sol-discovery-other,\
.sol-discovery-split,\
.sol-discovery-optin {\
  background-color: rgba(58, 46, 36, 0.035);\
  border: 1px solid rgba(58, 46, 36, 0.12);\
  border-radius: 10px;\
  padding: 10px 12px;\
}\
window.sol-dark .sol-discovery-other,\
window.sol-dark .sol-discovery-split,\
window.sol-dark .sol-discovery-optin {\
  background-color: rgba(255, 244, 230, 0.045);\
  border-color: rgba(255, 244, 230, 0.13);\
}\
.sol-discovery-row {\
  padding-top: 8px;\
  border-top: 1px solid rgba(58, 46, 36, 0.10);\
}\
window.sol-dark .sol-discovery-row {\
  border-top-color: rgba(255, 244, 230, 0.12);\
}\
.sol-discovery-confirm {\
  background-color: rgba(232, 145, 58, 0.11);\
  border: 1px solid rgba(232, 145, 58, 0.42);\
  border-radius: 10px;\
  padding: 10px 12px;\
}\
window.sol-dark .sol-discovery-confirm {\
  background-color: rgba(232, 145, 58, 0.14);\
  border-color: rgba(232, 145, 58, 0.45);\
}\
.sol-discovery-banner {\
  background-color: rgba(58, 46, 36, 0.05);\
  border: 1px solid rgba(58, 46, 36, 0.14);\
  border-radius: 8px;\
  padding: 8px 10px;\
}\
window.sol-dark .sol-discovery-banner {\
  background-color: rgba(255, 244, 230, 0.06);\
  border-color: rgba(255, 244, 230, 0.15);\
}\
.sol-discovery-path {\
  font-family: monospace;\
  font-size: 12px;\
}\
.sol-discovery-chip {\
  border: 1px solid rgba(58, 46, 36, 0.2);\
  border-radius: 999px;\
  padding: 2px 8px;\
  font-size: 11px;\
  font-weight: 600;\
}\
window.sol-dark .sol-discovery-chip {\
  border-color: rgba(255, 244, 230, 0.22);\
}\
progressbar.sol-import-progress {\
  margin: 2px 0;\
}\
progressbar.sol-import-progress trough {\
  min-height: 6px;\
  border-radius: 3px;\
  background-color: rgba(58, 46, 36, 0.12);\
}\
window.sol-dark progressbar.sol-import-progress trough {\
  background-color: rgba(255, 244, 230, 0.14);\
}\
progressbar.sol-import-progress progress {\
  min-height: 6px;\
  border: none;\
  border-radius: 3px;\
  background-color: #E8913A;\
  background-image: none;\
}\
progressbar.sol-import-progress.sol-import-progress-paused progress {\
  background-color: rgba(232, 145, 58, 0.45);\
}\
button.sol-recent-row {\
  background: none;\
  background-image: none;\
  border: none;\
  border-bottom: 1px solid rgba(58, 46, 36, 0.10);\
  border-radius: 0;\
  box-shadow: none;\
  padding: 7px 0;\
  min-height: 0;\
  min-width: 0;\
}\
button.sol-recent-row:hover {\
  background-color: rgba(58, 46, 36, 0.05);\
}\
window.sol-dark button.sol-recent-row {\
  border-bottom-color: rgba(255, 244, 230, 0.12);\
}\
window.sol-dark button.sol-recent-row:hover {\
  background-color: rgba(255, 244, 230, 0.07);\
}\
button.sol-recent-row:focus, button.sol-status-import:focus {\
  outline: none;\
  box-shadow: none;\
}\
button.sol-recent-row:focus-visible, button.sol-status-import:focus-visible {\
  outline: 2px solid #E8913A;\
  outline-offset: 2px;\
}\
.sol-recent-row-static {\
  border-bottom: 1px solid rgba(58, 46, 36, 0.10);\
  padding: 7px 0;\
}\
window.sol-dark .sol-recent-row-static {\
  border-bottom-color: rgba(255, 244, 230, 0.12);\
}\
button.sol-status-import {\
  background: none;\
  background-image: none;\
  border: none;\
  border-bottom: 1px solid rgba(58, 46, 36, 0.14);\
  border-radius: 0;\
  box-shadow: none;\
  padding: 7px 0;\
  min-height: 0;\
  min-width: 0;\
}\
button.sol-status-import:hover {\
  background-color: rgba(58, 46, 36, 0.05);\
}\
window.sol-dark button.sol-status-import {\
  border-bottom-color: rgba(255, 244, 230, 0.16);\
}\
window.sol-dark button.sol-status-import:hover {\
  background-color: rgba(255, 244, 230, 0.07);\
}\
.sol-discovery-card {\
  background-color: #FEFCF8;\
  border: 1px solid rgba(232, 145, 58, 0.36);\
  border-radius: 16px;\
  padding: 12px 14px;\
}\
window.sol-dark .sol-discovery-card {\
  background-color: #2A221C;\
  border-color: rgba(232, 145, 58, 0.40);\
}\
.sol-lock-notice {\
  background-color: #FEFCF8;\
  border: 1px solid rgba(201, 154, 46, 0.42);\
  border-radius: 16px;\
  padding: 12px 14px;\
}\
window.sol-dark .sol-lock-notice {\
  background-color: #2A221C;\
  border-color: rgba(206, 162, 69, 0.40);\
}\
.sol-lock-notice button.sol-link-btn {\
  background: none;\
  background-image: none;\
  border: none;\
  box-shadow: none;\
  padding: 4px 0;\
  min-height: 28px;\
  min-width: 0;\
}\
.sol-lock-notice button.sol-link-btn,\
.sol-lock-notice button.sol-link-btn > label {\
  text-decoration: underline;\
}\
.sol-lock-notice button.sol-link-btn:focus,\
.sol-lock-technical title:focus {\
  outline: none;\
  box-shadow: none;\
}\
.sol-lock-notice button.sol-link-btn:focus-visible,\
.sol-lock-technical title:focus-visible {\
  outline: 2px solid #B06A1A;\
  outline-offset: 2px;\
  border-radius: 4px;\
}\
window.sol-dark .sol-lock-notice button.sol-link-btn:focus-visible,\
window.sol-dark .sol-lock-technical title:focus-visible {\
  outline-color: #F2A451;\
}\
.sol-lock-technical title {\
  padding: 4px 0;\
}\
.sol-lock-technical title,\
.sol-lock-technical title:backdrop,\
.sol-lock-technical title label,\
.sol-lock-technical title label:backdrop,\
.sol-lock-technical title expander,\
.sol-lock-technical title expander:backdrop {\
  color: rgba(58, 46, 36, 0.72);\
}\
.sol-lock-technical title:hover,\
.sol-lock-technical title:hover label,\
.sol-lock-technical title:hover expander {\
  color: #3A2E24;\
}\
window.sol-dark .sol-lock-technical title,\
window.sol-dark .sol-lock-technical title:backdrop,\
window.sol-dark .sol-lock-technical title label,\
window.sol-dark .sol-lock-technical title label:backdrop,\
window.sol-dark .sol-lock-technical title expander,\
window.sol-dark .sol-lock-technical title expander:backdrop {\
  color: rgba(246, 237, 227, 0.72);\
}\
window.sol-dark .sol-lock-technical title:hover,\
window.sol-dark .sol-lock-technical title:hover label,\
window.sol-dark .sol-lock-technical title:hover expander {\
  color: #F6EDE3;\
}\
.sol-lock-details-box {\
  background-color: #FCF3E4;\
  border: 1px solid rgba(58, 46, 36, 0.14);\
  border-radius: 10px;\
  padding: 8px 10px;\
  margin-top: 6px;\
}\
window.sol-dark .sol-lock-details-box {\
  background-color: #221C19;\
  border-color: rgba(255, 244, 230, 0.16);\
}\
.sol-lock-details-text {\
  font-family: monospace;\
  font-size: 12px;\
}\
.sol-quiet-fold {\
  background-color: rgba(254, 252, 248, 0.72);\
  border: 1px solid rgba(58, 46, 36, 0.12);\
  border-radius: 14px;\
  padding: 4px 10px;\
}\
window.sol-dark .sol-quiet-fold {\
  background-color: rgba(42, 34, 28, 0.78);\
  border-color: rgba(255, 244, 230, 0.14);\
}\
button.sol-quiet-toggle {\
  background: none;\
  background-image: none;\
  border: none;\
  box-shadow: none;\
  padding: 6px 2px;\
  min-height: 0;\
  min-width: 0;\
}\
button.sol-quiet-toggle:hover {\
  background-color: rgba(58, 46, 36, 0.04);\
  border-radius: 8px;\
}\
window.sol-dark button.sol-quiet-toggle:hover {\
  background-color: rgba(255, 244, 230, 0.06);\
}\
button.sol-quiet-row {\
  background: none;\
  background-image: none;\
  border: none;\
  border-top: 1px solid rgba(58, 46, 36, 0.10);\
  border-radius: 8px;\
  box-shadow: none;\
  padding: 7px 6px;\
  min-height: 0;\
  min-width: 0;\
}\
button.sol-quiet-row:hover {\
  background-color: rgba(58, 46, 36, 0.05);\
}\
window.sol-dark button.sol-quiet-row {\
  border-top-color: rgba(255, 244, 230, 0.12);\
}\
window.sol-dark button.sol-quiet-row:hover {\
  background-color: rgba(255, 244, 230, 0.07);\
}\
button.sol-quiet-row.sol-selected, window.sol-dark button.sol-quiet-row.sol-selected {\
  border: 1.5px solid #E8913A;\
  background-color: rgba(232, 145, 58, 0.10);\
}\
searchentry.sol-addmore-search {\
  background-color: rgba(58, 46, 36, 0.05);\
  background-image: none;\
  border: 1px solid rgba(58, 46, 36, 0.18);\
  border-radius: 10px;\
  padding: 4px 8px;\
  color: #3A2E24;\
  box-shadow: none;\
}\
searchentry.sol-addmore-search:focus-within {\
  border-color: #E8913A;\
  outline: 2px solid rgba(232, 145, 58, 0.35);\
  outline-offset: 1px;\
}\
window.sol-dark searchentry.sol-addmore-search {\
  background-color: rgba(255, 244, 230, 0.08);\
  border-color: rgba(255, 244, 230, 0.20);\
  color: #F6EDE3;\
}\
.sol-addmore-row {\
  padding: 8px 6px;\
  border-bottom: 1px solid rgba(58, 46, 36, 0.10);\
  border-radius: 8px;\
}\
.sol-addmore-row:hover {\
  background-color: rgba(58, 46, 36, 0.05);\
}\
window.sol-dark .sol-addmore-row {\
  border-bottom-color: rgba(255, 244, 230, 0.12);\
}\
window.sol-dark .sol-addmore-row:hover {\
  background-color: rgba(255, 244, 230, 0.07);\
}\
button.sol-addmore-btn {\
  background: none;\
  background-image: none;\
  border: none;\
  border-bottom: 1px solid rgba(58, 46, 36, 0.10);\
  border-radius: 8px;\
  box-shadow: none;\
  padding: 8px 6px;\
  min-height: 0;\
  min-width: 0;\
}\
button.sol-addmore-btn:hover {\
  background-color: rgba(58, 46, 36, 0.05);\
}\
window.sol-dark button.sol-addmore-btn {\
  border-bottom-color: rgba(255, 244, 230, 0.12);\
}\
window.sol-dark button.sol-addmore-btn:hover {\
  background-color: rgba(255, 244, 230, 0.07);\
}\
.sol-addmore-readonly {\
  padding: 8px 4px;\
  border-bottom: 1px solid rgba(58, 46, 36, 0.08);\
}\
window.sol-dark .sol-addmore-readonly {\
  border-bottom-color: rgba(255, 244, 230, 0.10);\
}\
.sol-addmore-badge {\
  font-size: 11.5px;\
  font-weight: 600;\
  padding: 2px 8px;\
  border-radius: 999px;\
  background-color: rgba(58, 46, 36, 0.08);\
  color: #3A2E24;\
}\
window.sol-dark .sol-addmore-badge {\
  background-color: rgba(255, 244, 230, 0.12);\
  color: #F6EDE3;\
}\
.sol-addmore-badge.sol-addmore-badge-good {\
  background-color: rgba(63, 157, 106, 0.14);\
  color: #1F6B45;\
}\
window.sol-dark .sol-addmore-badge.sol-addmore-badge-good {\
  background-color: rgba(63, 157, 106, 0.22);\
  color: #8BE0B2;\
}\
.sol-addmore-badge.sol-addmore-badge-attn {\
  background-color: rgba(159, 45, 45, 0.12);\
  color: #9F2D2D;\
}\
window.sol-dark .sol-addmore-badge.sol-addmore-badge-attn {\
  background-color: rgba(240, 180, 168, 0.16);\
  color: #F0B4A8;\
}\
.sol-addmore-fallback {\
  background-color: rgba(58, 46, 36, 0.04);\
  border: 1px solid rgba(58, 46, 36, 0.12);\
  border-radius: 12px;\
  padding: 12px;\
}\
window.sol-dark .sol-addmore-fallback {\
  background-color: rgba(255, 244, 230, 0.06);\
  border-color: rgba(255, 244, 230, 0.14);\
}\
button.sol-quiet-toggle:focus, button.sol-quiet-row:focus,\
.sol-addmore-row:focus, button.sol-addmore-btn:focus {\
  outline: none;\
  box-shadow: none;\
}\
button.sol-quiet-toggle:focus-visible, button.sol-quiet-row:focus-visible,\
.sol-addmore-row:focus-visible, button.sol-addmore-btn:focus-visible {\
  outline: 2px solid #E8913A;\
  outline-offset: 2px;\
}\
";

/// Vietnamese stacks two marks on a letter, taller than Comfortaa's own lines allow for, so the
/// lines of a wrapped name would touch.
const VIETNAMESE_CSS: &str = ".sol-display { line-height: 1.3; }";

fn install_deck_css(window: &gtk::ApplicationWindow) {
    let provider = gtk::CssProvider::new();
    let vietnamese = if solstone_i18n::locale() == "vi" {
        VIETNAMESE_CSS
    } else {
        ""
    };
    provider.load_from_data(&format!(
        "{DECK_CSS}{}{}{}{vietnamese}",
        home_tiles::TILE_CSS,
        crate::takeout_photos::TAKEOUT_PHOTOS_CSS,
        crate::mark_card::MARK_CARD_CSS
    ));
    gtk::style_context_add_provider_for_display(
        &gtk::prelude::WidgetExt::display(window),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
    );
}

fn place_pane(body: &gtk::Box, pane: &gtk::Box) {
    let Some(parent) = body.parent() else {
        return;
    };
    let Ok(overlay) = parent.downcast::<gtk::Overlay>() else {
        return;
    };
    let mut header = None;
    let mut shelf = None;
    let mut child = overlay.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if widget.has_css_class("sol-chrome-header") {
            header = Some(widget);
        } else if widget.has_css_class("sol-shelf") {
            shelf = Some(widget);
        }
    }
    if let Some(header) = &header {
        overlay.remove_overlay(header);
    }
    if let Some(shelf) = &shelf {
        overlay.remove_overlay(shelf);
    }
    pane.set_hexpand(false);
    pane.set_vexpand(true);
    pane.set_halign(gtk::Align::End);
    pane.set_valign(gtk::Align::Fill);
    overlay.add_overlay(pane);
    if let Some(header) = &header {
        overlay.add_overlay(header);
    }
    if let Some(shelf) = &shelf {
        overlay.add_overlay(shelf);
    }
}

/// The glyph for another paired device: phone, tablet, or a computer, drawn
/// with the same laptop as "this computer".
fn remote_device_glyph(device: &solstone_linux::shared_sources::OtherVault) -> &'static str {
    let kinds = [device.device_type.as_deref(), device.platform.as_deref()];
    let is = |names: &[&str]| {
        kinds
            .iter()
            .flatten()
            .any(|kind| names.iter().any(|name| kind.eq_ignore_ascii_case(name)))
    };
    if is(&["tablet", "ipad", "ipados"]) {
        GLYPH_TABLET
    } else if is(&["phone", "iphone", "android", "ios"]) {
        GLYPH_PHONE
    } else {
        GLYPH_DEVICE
    }
}

fn glyph_widget(paths: &str) -> gtk::Widget {
    glyph_widget_px(paths, 24)
}

struct GlyphSurfaceCache {
    cached: Option<(bool, i32, gtk::cairo::ImageSurface)>,
}

impl GlyphSurfaceCache {
    fn new() -> Self {
        Self { cached: None }
    }

    fn get_or_rasterize(
        &mut self,
        dark: bool,
        px: i32,
        raster: impl FnOnce(bool, i32) -> Option<gtk::cairo::ImageSurface>,
    ) -> Option<gtk::cairo::ImageSurface> {
        if let Some((cached_dark, cached_px, surface)) = &self.cached
            && *cached_dark == dark
            && *cached_px == px
        {
            return Some(surface.clone());
        }
        match raster(dark, px) {
            Some(surface) => {
                self.cached = Some((dark, px, surface.clone()));
                Some(surface)
            }
            None => {
                self.cached = None;
                None
            }
        }
    }
}

pub(crate) fn glyph_widget_px(paths: &str, size: i32) -> gtk::Widget {
    let area = gtk::DrawingArea::new();
    area.set_size_request(size, size);
    area.set_content_width(size);
    area.set_content_height(size);
    area.set_halign(gtk::Align::Start);
    area.set_valign(gtk::Align::Center);
    area.set_can_focus(false);
    let paths = paths.to_owned();
    let cache = RefCell::new(GlyphSurfaceCache::new());
    area.set_draw_func(move |area, cr, width, height| {
        let px = width.min(height);
        if px < 2 {
            return;
        }
        let dark = widget_dark(area.upcast_ref::<gtk::Widget>());
        let Some(surface) = cache
            .borrow_mut()
            .get_or_rasterize(dark, px, |dark, px| raster_glyph(&paths, dark, px))
        else {
            return;
        };
        let left = f64::from(width - px) / 2.0;
        let top = f64::from(height - px) / 2.0;
        if cr.set_source_surface(&surface, left, top).is_err() {
            return;
        }
        let _ = cr.paint();
    });
    area.upcast()
}

fn raster_glyph(paths: &str, dark: bool, px: i32) -> Option<gtk::cairo::ImageSurface> {
    let ink = if dark { "#F6EDE3" } else { "#3A2E24" };
    let document = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{px}\" height=\"{px}\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{paths}</svg>"
    );
    let tree = resvg::usvg::Tree::from_str(&document, &resvg::usvg::Options::default()).ok()?;
    let side = u32::try_from(px).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(side, side)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    let mut data = pixmap.data().to_vec();
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let stride = px * 4;
    gtk::cairo::ImageSurface::create_for_data(data, gtk::cairo::Format::ARgb32, px, px, stride).ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkKind {
    Dot,
    /// Pulsing brand-orange dot while payload transfers are actively in flight or lingering.
    Syncing,
    /// The status pill when the journal is caught up, and confirmed completed imports.
    Good,
    /// Calm neutral rounded-square outline for imports that reached the journal before
    /// the journal confirms complete or failed.
    Arrived,
    OtherDevice,
    /// Brand-orange bullseye for `ready to review` (distinct shape + color).
    Review,
    /// Brand-orange dashed ring for `review expired`.
    Expired,
    Ring,
    Diamond,
    Bars,
}

pub(crate) fn mark_widget() -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(12, 12);
    area.set_content_width(12);
    area.set_content_height(12);
    area.set_halign(gtk::Align::Start);
    area.set_valign(gtk::Align::Center);
    area.set_can_focus(false);
    area.set_draw_func(draw_mark);
    area
}

pub(crate) fn paint_mark(area: &gtk::DrawingArea, word: StateWord) {
    let kind = match word {
        StateWord::On => MarkKind::Dot,
        StateWord::NeedsAttention => MarkKind::Diamond,
        StateWord::Paused => MarkKind::Bars,
        StateWord::Off
        | StateWord::Checking
        | StateWord::SettingUp
        | StateWord::ReadyToSetUp
        | StateWord::NotRunning
        | StateWord::Unavailable => MarkKind::Ring,
    };
    apply_mark_kind(area, kind);
}

const ALL_MARK_CLASSES: [&str; 10] = [
    "sol-mark-on",
    "sol-mark-pulse",
    "sol-mark-good",
    "sol-mark-arrived",
    "sol-mark-ring",
    "sol-mark-other",
    "sol-mark-review",
    "sol-mark-expired",
    "sol-mark-attn",
    "sol-mark-paused",
];

fn mark_kind_classes(kind: MarkKind) -> &'static [&'static str] {
    match kind {
        MarkKind::Dot => &["sol-mark-on"],
        MarkKind::Syncing => &["sol-mark-on", "sol-mark-pulse"],
        MarkKind::Good => &["sol-mark-good"],
        MarkKind::Arrived => &["sol-mark-arrived"],
        MarkKind::Ring => &["sol-mark-ring"],
        MarkKind::OtherDevice => &["sol-mark-other"],
        MarkKind::Review => &["sol-mark-review"],
        MarkKind::Expired => &["sol-mark-expired"],
        MarkKind::Diamond => &["sol-mark-attn"],
        MarkKind::Bars => &["sol-mark-paused"],
    }
}

fn mark_classes_match(has_class: impl Fn(&str) -> bool, kind: MarkKind) -> bool {
    let expected = mark_kind_classes(kind);
    ALL_MARK_CLASSES
        .iter()
        .all(|class| has_class(class) == expected.contains(class))
}

pub(crate) fn apply_mark_kind(area: &gtk::DrawingArea, kind: MarkKind) {
    if mark_classes_match(|class| area.has_css_class(class), kind) {
        return;
    }
    for class in ALL_MARK_CLASSES {
        area.remove_css_class(class);
    }
    for class in mark_kind_classes(kind) {
        area.add_css_class(class);
    }
    area.queue_draw();
}

fn draw_mark(area: &gtk::DrawingArea, cr: &gtk::cairo::Context, width: i32, height: i32) {
    let kind = if area.has_css_class("sol-mark-other") {
        MarkKind::OtherDevice
    } else if area.has_css_class("sol-mark-review") {
        MarkKind::Review
    } else if area.has_css_class("sol-mark-expired") {
        MarkKind::Expired
    } else if area.has_css_class("sol-mark-attn") {
        MarkKind::Diamond
    } else if area.has_css_class("sol-mark-paused") {
        MarkKind::Bars
    } else if area.has_css_class("sol-mark-good") {
        MarkKind::Good
    } else if area.has_css_class("sol-mark-arrived") {
        MarkKind::Arrived
    } else if area.has_css_class("sol-mark-on") || area.has_css_class("sol-on") {
        MarkKind::Dot
    } else {
        MarkKind::Ring
    };
    let dark = widget_dark(area.upcast_ref::<gtk::Widget>());
    let side = f64::from(width.min(height));
    if side < 2.0 {
        return;
    }
    let cx = f64::from(width) / 2.0;
    let cy = f64::from(height) / 2.0;
    let radius = side * 0.32;
    match kind {
        MarkKind::Dot | MarkKind::Syncing => {
            cr.set_source_rgb(ORANGE.0, ORANGE.1, ORANGE.2);
            cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
        MarkKind::Good => {
            // tokens.md `--success`
            cr.set_source_rgb(63.0 / 255.0, 157.0 / 255.0, 106.0 / 255.0);
            cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
        MarkKind::Arrived => {
            let (red, green, blue) = ink_rgb(dark);
            cr.set_source_rgba(red, green, blue, 0.72);
            cr.set_line_width(1.4);
            let half = radius * 0.92;
            let corner = (half * 0.42).min(1.6);
            let left = cx - half;
            let right = cx + half;
            let top = cy - half;
            let bottom = cy + half;
            let quarter = std::f64::consts::FRAC_PI_2;
            cr.new_sub_path();
            cr.arc(right - corner, top + corner, corner, -quarter, 0.0);
            cr.arc(right - corner, bottom - corner, corner, 0.0, quarter);
            cr.arc(
                left + corner,
                bottom - corner,
                corner,
                quarter,
                std::f64::consts::PI,
            );
            cr.arc(
                left + corner,
                top + corner,
                corner,
                std::f64::consts::PI,
                3.0 * quarter,
            );
            cr.close_path();
            let _ = cr.stroke();
        }
        MarkKind::OtherDevice => {
            let (r, g, b) = ink_rgb(dark);
            cr.set_source_rgba(r, g, b, 0.70);
            cr.set_line_width(1.4);
            cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.arc(cx, cy, radius * 0.38, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
        MarkKind::Review => {
            let outer = side * 0.36;
            cr.set_source_rgb(ORANGE.0, ORANGE.1, ORANGE.2);
            cr.set_line_width(1.5);
            cr.arc(cx, cy, outer, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.arc(cx, cy, outer * 0.42, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
        MarkKind::Expired => {
            let outer = side * 0.36;
            cr.set_source_rgb(ORANGE.0, ORANGE.1, ORANGE.2);
            cr.set_line_width(1.5);
            cr.set_dash(&[2.4, 2.0], 0.0);
            cr.arc(cx, cy, outer, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
        }
        MarkKind::Ring => {
            let (red, green, blue) = ink_rgb(dark);
            cr.set_source_rgb(red, green, blue);
            cr.set_line_width(1.4);
            cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
        }
        MarkKind::Diamond => {
            let (red, green, blue) = if dark {
                (240.0 / 255.0, 180.0 / 255.0, 168.0 / 255.0)
            } else {
                (159.0 / 255.0, 45.0 / 255.0, 45.0 / 255.0)
            };
            cr.set_source_rgb(red, green, blue);
            cr.move_to(cx, cy - radius);
            cr.line_to(cx + radius, cy);
            cr.line_to(cx, cy + radius);
            cr.line_to(cx - radius, cy);
            cr.close_path();
            let _ = cr.fill();
        }
        MarkKind::Bars => {
            let (red, green, blue) = ink_rgb(dark);
            cr.set_source_rgb(red, green, blue);
            let bar = side * 0.14;
            let gap = side * 0.10;
            let tall = radius * 1.7;
            let span = bar * 3.0 + gap * 2.0;
            let left = cx - span / 2.0;
            let top = cy - tall / 2.0;
            for index in 0..3 {
                let x = left + f64::from(index) * (bar + gap);
                cr.rectangle(x, top, bar, tall);
            }
            let _ = cr.fill();
        }
    }
}

fn ink_rgb(dark: bool) -> (f64, f64, f64) {
    if dark {
        (246.0 / 255.0, 237.0 / 255.0, 227.0 / 255.0)
    } else {
        (58.0 / 255.0, 46.0 / 255.0, 36.0 / 255.0)
    }
}

pub(crate) fn widget_dark(widget: &gtk::Widget) -> bool {
    widget
        .ancestor(gtk::Window::static_type())
        .is_some_and(|window| window.has_css_class("sol-dark"))
}

fn connection_words(health: &str) -> &'static str {
    match health {
        "connected" | "syncing" | "waiting" => solstone_linux::copy::journal_connected(),
        "connecting" | "listener-ready" => solstone_linux::copy::local_journal_connecting(),
        "journal-mark-held" => solstone_linux::copy::pairing_held(),
        _ => crate::copy_map::journal_word(health)
            .map_or_else(solstone_linux::copy::journal_offline, |word| word.as_str()),
    }
}

fn place_fact_value(row: &gtk::Box, value: &gtk::Label, text: &str) {
    value.set_text(text);
    // A long value drops under its label. A short one stays on the row.
    // Either way the pane stays 360 wide.
    if text.chars().count() > 22 {
        row.set_orientation(gtk::Orientation::Vertical);
        value.set_halign(gtk::Align::Start);
        value.set_xalign(0.0);
        value.set_justify(gtk::Justification::Left);
        value.set_max_width_chars(28);
    } else {
        row.set_orientation(gtk::Orientation::Horizontal);
        value.set_halign(gtk::Align::End);
        value.set_xalign(1.0);
        value.set_justify(gtk::Justification::Right);
        value.set_max_width_chars(22);
    }
}

fn paint_journal_facts(ui: &Ui, view: &View) {
    if !view.paired {
        let show_kept = view.service == ServiceReading::Answering && view.kept.visible();
        if show_kept {
            place_fact_value(&ui.kept_row, &ui.kept, &view.kept.label());
        }
        ui.kept_row.set_visible(show_kept);
        ui.connection_row.set_visible(false);
        ui.reached_row.set_visible(false);
        ui.journal_head.set_visible(show_kept);
        return;
    }
    ui.kept_row.set_visible(false);
    let mut any_row = false;
    if let Some(text) = &view.connection {
        place_fact_value(&ui.connection_row, &ui.connection, text);
        ui.connection.set_visible(true);
        ui.connection_row.set_visible(true);
        any_row = true;
    } else {
        ui.connection_row.set_visible(false);
    }
    if let Some(text) = &view.last_reached {
        place_fact_value(&ui.reached_row, &ui.reached, text);
        ui.reached.set_visible(true);
        ui.reached_row.set_visible(true);
        any_row = true;
    } else {
        ui.reached_row.set_visible(false);
    }
    ui.journal_head.set_visible(any_row);
}

fn paint_journal_name(ui: &Ui, view: &View) {
    // Hide the bottom journal pill on all unpaired views (split and compact).
    ui.journal.set_visible(view.paired);
    let mark = view.mark.as_ref().filter(|_| {
        !view.fixture_mark && (view.paired || view.service != ServiceReading::Answering)
    });
    ui.journal_mark.set_visible(mark.is_some());
    let mut chip = ui.journal_row.first_child();
    while let Some(widget) = chip {
        if widget.has_css_class("sol-chip") {
            widget.set_visible(mark.is_none());
        }
        chip = widget.next_sibling();
    }
    if let Some(mark) = mark {
        if ui.journal_mark_shown.borrow().as_ref() != Some(mark) {
            crate::mark_card::show_mark_chips(&ui.journal_mark, mark);
            ui.journal_mark.queue_draw();
            *ui.journal_mark_shown.borrow_mut() = Some(mark.clone());
        }
        ui.journal.remove_css_class("sol-named");
        ui.journal.remove_css_class("sol-paired");
        ui.journal_label.set_text(&format!(
            "{} · {}",
            mark.words[0].to_lowercase(),
            mark.words[1].to_lowercase()
        ));
        return;
    }
    if view.fixture_mark {
        ui.journal.add_css_class("sol-named");
        ui.journal.remove_css_class("sol-paired");
        ui.journal_label
            .set_text(text!("linux.window.brightharbor"));
        return;
    }
    ui.journal.remove_css_class("sol-named");
    ui.journal_label
        .set_text(text!("linux.window.yourjournal.vc43fd4d5"));
    if view.paired {
        ui.journal.add_css_class("sol-paired");
    } else {
        ui.journal.remove_css_class("sol-paired");
    }
}

fn unpaired_lead_label(local: bool, pending: bool, waiting: &welcome::Waiting) -> String {
    if pending {
        return text!("linux.copy.confirmyourjournalsmark").to_owned();
    }
    if !local {
        return text!("linux.window.notpaired").to_owned();
    }
    match waiting {
        welcome::Waiting::Count(n) if *n > 0 => waiting.label(),
        welcome::Waiting::Count(_) => text!("linux.welcome.here").to_owned(),
        welcome::Waiting::Uncounted | welcome::Waiting::ImportsOnly(_) => waiting.label(),
        welcome::Waiting::Unknown => text!("linux.welcome.local").to_owned(),
    }
}

fn paint_pairing(
    state: &DeckState,
    view: &View,
    snap: &ServiceSnap,
    extra_staged: &[CatalogStagedReview],
) {
    let ui = &state.ui;
    paint_journal_facts(ui, view);
    paint_journal_name(ui, view);
    if snap.reading == ServiceReading::Answering && (snap.durable != "unpaired" || snap.pending) {
        leave_welcome_connect(state);
        if let Some(first) = &ui.welcome {
            first.leave();
        }
    }
    if !view.fixture_mark
        && let Some(line) = view.service.status_line()
    {
        let starting = ui.start.borrow().is_starting(view.service);
        let display_line = if starting {
            text!("linux.copy.starting")
        } else {
            line
        };
        ui.pill_label.set_text(display_line);
        ui.lead_count.set_visible(false);
        ui.lead_mark.set_visible(false);
        apply_mark_kind(&ui.lead_mark, MarkKind::Ring);
        ui.lead.set_text(display_line);
        show_connect(
            ui,
            !starting
                && view.service == ServiceReading::Stopped
                && snap.bus_owner.is_none()
                && !state.persisted_pairing_present.get(),
            None,
        );
        apply_mark_kind(&ui.pill_mark, MarkKind::Ring);
        return;
    }
    if !view.paired {
        let local = snap.durable == "unpaired" && !snap.pending;
        let waiting = waiting_for_journal(view, snap);
        let label = match (&waiting, local) {
            (_, false) if snap.pending => text!("linux.copy.confirmyourjournalsmark").to_owned(),
            (_, false) => text!("linux.window.notpaired").to_owned(),
            (_, true) if crate::copy_map::let_go(&snap.health) => {
                text!("linux.copy.pairagain").to_owned()
            }
            (welcome::Waiting::Count(n), true) if *n > 0 => waiting.label(),
            (welcome::Waiting::Uncounted | welcome::Waiting::ImportsOnly(_), true) => {
                text!("linux.copy.waitingtosync").to_owned()
            }
            _ => text!("linux.welcome.here").to_owned(),
        };
        ui.pill_label.set_text(&label);
        ui.lead_count.set_visible(false);
        ui.lead_mark.set_visible(false);
        apply_mark_kind(&ui.lead_mark, MarkKind::Ring);
        ui.lead
            .set_text(&unpaired_lead_label(local, snap.pending, &waiting));
        show_connect(ui, local, None);
        apply_mark_kind(&ui.pill_mark, MarkKind::Ring);
        return;
    }
    if view.offline {
        // With nothing waiting the pill still says offline, as the panel menu does.
        let line = shell_model::offline_line(
            view.offline_waiting
                .and_then(|count| u64::try_from(count).ok()),
        );
        ui.pill_label.set_text(&line);
        ui.lead_count.set_visible(false);
        ui.lead_mark.set_visible(false);
        apply_mark_kind(&ui.lead_mark, MarkKind::Ring);
        ui.lead.set_text(&line);
        show_connect(
            ui,
            false,
            view.offline_waiting
                .map(|_| text!("linux.window.onthisdevice")),
        );
        apply_mark_kind(&ui.pill_mark, MarkKind::Ring);
        return;
    }
    let surface = shell_model::import_status_surface_with_staged(
        snap.imports.as_ref(),
        extra_staged,
        shell_model::Calm::of(
            snap.delivery_confirmed,
            snap.holds_uncounted,
            snap.has_refused,
        ),
    );
    let pres =
        connected_status_presentation(&view.connected_health, view.connected_waiting, &surface);
    ui.pill_label.set_text(&pres.pill_label);
    if let Some(count_text) = &pres.lead_count {
        ui.lead_count.set_text(count_text);
        ui.lead_count.set_visible(true);
    } else {
        ui.lead_count.set_visible(false);
    }
    if pres.lead_syncing {
        apply_mark_kind(&ui.lead_mark, MarkKind::Syncing);
        ui.lead_mark.set_visible(true);
    } else {
        apply_mark_kind(&ui.lead_mark, MarkKind::Ring);
        ui.lead_mark.set_visible(false);
    }
    ui.lead.set_text(&pres.lead_text);
    show_connect(ui, false, pres.soft.as_deref());
    apply_mark_kind(&ui.pill_mark, pres.pill_mark);
}

fn waiting_target_label_and_glyph(target: WaitingSourceTarget) -> (&'static str, &'static str) {
    match target {
        WaitingSourceTarget::Tile(id) => (home_tile_name(id), tile_glyph(id)),
        #[cfg(feature = "glow")]
        WaitingSourceTarget::Glow => (
            text!("linux.glow.name"),
            add_more_page::catalog_icon_paths("sparkles"),
        ),
    }
}

/// A source with memories waiting. It opens that source's page.
fn waiting_row(target: WaitingSourceTarget) -> gtk::Button {
    let (label, glyph) = waiting_target_label_and_glyph(target);
    let btn = gtk::Button::new();
    btn.add_css_class("sol-status-import");
    btn.set_has_frame(false);
    btn.set_halign(gtk::Align::Fill);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.append(&glyph_widget(glyph));
    let title = gtk::Label::new(Some(label));
    title.add_css_class("sol-ink");
    title.set_halign(gtk::Align::Start);
    title.set_hexpand(true);
    let chevron = gtk::Label::new(Some("›"));
    chevron.add_css_class("sol-faint");
    row.append(&title);
    row.append(&chevron);
    btn.set_child(Some(&row));
    // Look up the current DeckState through the active window state closure.
    btn.connect_clicked(move |_| match target {
        WaitingSourceTarget::Tile(tile) => open_waiting_tile(tile),
        #[cfg(feature = "glow")]
        WaitingSourceTarget::Glow => open_waiting_glow(),
    });
    btn
}

fn paint_waiting_section(state: &DeckState, view: &View) {
    let rows = if view.service == ServiceReading::Answering {
        visible_waiting_rows(&view.waiting_sources)
    } else {
        Vec::new()
    };
    state.ui.waiting_section.set_visible(!rows.is_empty());
    {
        let mut rt = state.runtime.borrow_mut();
        if rt.rendered_waiting_rows == rows {
            return;
        }
        rt.rendered_waiting_rows = rows.clone();
    }
    while let Some(child) = state.ui.waiting_list.first_child() {
        state.ui.waiting_list.remove(&child);
    }
    for target in rows {
        state.ui.waiting_list.append(&waiting_row(target));
    }
}

fn held_source_label(slug: &str) -> &'static str {
    match slug {
        "audio" => text!("linux.copy.audio"),
        "terminal" => text!("linux.window.terminal"),
        "browsers" => text!("linux.window.browsers"),
        // Desktop activity is part of screen.
        _ => text!("linux.window.screen"),
    }
}

fn format_held_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} KB", (bytes as f64 / 1024.0).ceil())
    } else {
        format!(
            "{} MB",
            shell_model::decimal(bytes as f64 / (1024.0 * 1024.0), 1)
        )
    }
}

fn held_segment_button_label(is_removing: bool) -> &'static str {
    if is_removing {
        text!("linux.technical.removing")
    } else {
        text!("linux.technical.delete")
    }
}

fn held_segment_note_label() -> &'static str {
    text!("linux.technical.heldnote")
}

fn held_segment_confirm_label() -> &'static str {
    text!("linux.technical.removeconfirm")
}

fn held_segment_delete_failed_label() -> &'static str {
    text!("linux.technical.removefailed")
}

fn browser_discard_confirm_label() -> &'static str {
    text!("linux.window.browserdiscardconfirm")
}

fn paint_technical_details(state: &DeckState, view: &View) {
    let fixture_expand = state
        .runtime
        .borrow()
        .deck_fixture
        .as_ref()
        .and_then(|fx| fx.technical_expanded);
    if let Some(expanded) = fixture_expand {
        state.ui.technical_expander.set_expanded(expanded);
        if expanded {
            let expander = state.ui.technical_expander.clone();
            glib::idle_add_local_once(move || {
                let mut cur = expander.parent();
                while let Some(w) = cur {
                    if let Ok(scroll) = w.clone().downcast::<gtk::ScrolledWindow>() {
                        let adj = scroll.vadjustment();
                        adj.set_value(adj.upper());
                        break;
                    }
                    cur = w.parent();
                }
            });
        }
    }
    let key = {
        let mut rt = state.runtime.borrow_mut();
        rt.technical_details.sync_items(view.held_segments.clone());
        let next_key = TechnicalRenderKey {
            items: rt.technical_details.items.clone(),
            confirming_key: rt.technical_details.confirming_key.clone(),
            removing_key: rt.technical_details.removing_key.clone(),
            error: rt.technical_details.error.clone(),
            daemon_version: view.daemon_version.clone(),
            config_path: view.config_path.clone(),
        };
        let has_tech = next_key.daemon_version.is_some()
            || next_key.config_path.is_some()
            || !next_key.items.is_empty()
            || next_key.error.is_some();
        let show_tech =
            has_tech && (view.paired || view.kept.bytes > 0 || !next_key.items.is_empty());
        state.ui.technical_expander.set_visible(show_tech);
        if rt.technical_render_key.as_ref() == Some(&next_key) {
            return;
        }
        rt.technical_render_key = Some(next_key.clone());
        next_key
    };
    while let Some(child) = state.ui.technical_body.first_child() {
        state.ui.technical_body.remove(&child);
    }
    if let Some(version) = &key.daemon_version {
        let label = gtk::Label::new(Some(&solstone_linux::copy::value_copy(
            solstone_linux::copy::ValueKey::Version,
            version,
        )));
        label.add_css_class("sol-faint");
        label.set_halign(gtk::Align::Start);
        label.set_xalign(0.0);
        crate::format::wrap_label(&label);
        label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        label.set_max_width_chars(32);
        state.ui.technical_body.append(&label);
    }
    if let Some(path) = &key.config_path {
        let label = gtk::Label::new(Some(path));
        label.add_css_class("sol-faint");
        label.set_halign(gtk::Align::Start);
        label.set_xalign(0.0);
        crate::format::wrap_label(&label);
        label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        label.set_max_width_chars(32);
        state.ui.technical_body.append(&label);
    }
    if !key.items.is_empty() {
        let heading = section_label(text!("linux.window.onthisdevice"));
        heading.set_margin_top(6);
        state.ui.technical_body.append(&heading);
        let note = gtk::Label::new(Some(held_segment_note_label()));
        note.add_css_class("sol-faint");
        note.set_halign(gtk::Align::Start);
        note.set_xalign(0.0);
        crate::format::wrap_label(&note);
        note.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        note.set_max_width_chars(32);
        state.ui.technical_body.append(&note);
    }
    if let Some(err) = &key.error {
        let err_label = gtk::Label::new(Some(err));
        err_label.add_css_class("sol-held-error");
        err_label.set_halign(gtk::Align::Start);
        err_label.set_xalign(0.0);
        crate::format::wrap_label(&err_label);
        err_label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        err_label.set_max_width_chars(32);
        state.ui.technical_body.append(&err_label);
    }
    for item in &key.items {
        let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
        row.add_css_class("sol-held-row");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = gtk::Label::new(Some(&format!(
            "{} · {} · {}",
            held_source_label(&item.source),
            item.day,
            format_held_bytes(item.bytes),
        )));
        title.add_css_class("sol-ink");
        title.set_halign(gtk::Align::Start);
        title.set_xalign(0.0);
        title.set_hexpand(true);
        crate::format::wrap_label(&title);
        title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        title.set_max_width_chars(22);
        top.append(&title);

        let is_confirming = key.confirming_key.as_deref() == Some(item.segment_key.as_str());
        let is_removing = key.removing_key.as_deref() == Some(item.segment_key.as_str());
        if !is_confirming {
            let remove_btn = gtk::Button::with_label(held_segment_button_label(is_removing));
            remove_btn.add_css_class("sol-action");
            remove_btn.set_sensitive(key.removing_key.is_none());
            let seg_key = item.segment_key.clone();
            remove_btn.connect_clicked(move |_| {
                begin_confirm_held_segment(seg_key.clone());
            });
            top.append(&remove_btn);
        }
        row.append(&top);

        if is_confirming {
            let confirm_note = gtk::Label::new(Some(held_segment_confirm_label()));
            confirm_note.add_css_class("sol-faint");
            confirm_note.set_halign(gtk::Align::Start);
            confirm_note.set_xalign(0.0);
            crate::format::wrap_label(&confirm_note);
            confirm_note.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            confirm_note.set_max_width_chars(32);
            row.append(&confirm_note);

            let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let cancel_btn = gtk::Button::with_label(text!("linux.window.cancel"));
            cancel_btn.add_css_class("sol-action");
            cancel_btn.set_sensitive(!is_removing);
            cancel_btn.connect_clicked(|_| cancel_confirm_held_segment());

            let confirm_btn = gtk::Button::with_label(held_segment_button_label(is_removing));
            confirm_btn.add_css_class("sol-action");
            confirm_btn.set_sensitive(!is_removing);
            let seg_key = item.segment_key.clone();
            confirm_btn.connect_clicked(move |_| {
                confirm_remove_held_segment(seg_key.clone());
            });
            actions.append(&cancel_btn);
            actions.append(&confirm_btn);
            row.append(&actions);
        }

        state.ui.technical_body.append(&row);
    }
}

fn show_connect(ui: &Ui, show_button: bool, text: Option<&str>) {
    if show_button {
        ui.connect.set_visible(true);
        ui.soft.set_visible(false);
        return;
    }
    match text {
        Some(text) => {
            ui.connect.set_visible(false);
            ui.soft.set_text(text);
            ui.soft.set_visible(true);
        }
        None => {
            ui.connect.set_visible(false);
            ui.soft.set_text("");
            ui.soft.set_visible(false);
        }
    }
}

fn agent_session_tile_sub(
    status: solstone_linux::shell_model::AgentSessionSourceStatus,
    word: StateWord,
    local_busy: bool,
) -> Option<String> {
    if word == StateWord::NeedsAttention {
        return Some(text!("linux.agents.troublesub").to_owned());
    }
    let busy = status.busy || local_busy;
    if word == StateWord::SettingUp {
        if busy {
            return Some(text!("linux.agents.importing").to_owned());
        }
        if status.pending > 0 {
            return Some(shell_model::agent_session_waiting_label(status.pending));
        }
        return None;
    }
    if word == StateWord::On {
        if busy {
            return Some(text!("linux.agents.checking").to_owned());
        }
        if status.pending > 0 {
            return Some(shell_model::agent_session_waiting_label(status.pending));
        }
    }
    None
}

impl View {
    fn switch_on(&self, id: TileId) -> Option<bool> {
        owner_switch(id).map(|which| owner_switch_value(self, which))
    }

    fn source_word(&self, id: TileId) -> StateWord {
        self.service.source_word().unwrap_or(match id {
            TileId::Screen => self.screen,
            TileId::Audio => self.audio,
            TileId::Terminal => self.terminal,
            TileId::Browsers => self.browsers,
            TileId::Obsidian => self.obsidian,
            TileId::Screenshots => self.screenshots,
            TileId::Folders => self.folders,
            TileId::ClaudeCode => self.claude_code,
            TileId::Codex => self.codex,
            TileId::Import => StateWord::Off,
        })
    }

    fn tile_sub(&self, id: TileId, starting: bool) -> Option<String> {
        let answering = self.service == ServiceReading::Answering;
        match id {
            _ if !answering && !starting => None,
            TileId::Audio => Some(
                if self.live_activity_only {
                    text!("linux.window.audioactivityonly")
                } else {
                    text!("linux.window.audioinputs")
                }
                .to_owned(),
            ),
            TileId::Screen if !answering => Some(text!("linux.addmore.localscreendesc").to_owned()),
            _ if !answering => None,
            TileId::Screen => {
                let mut sub = shell_model::screen_sub_label(self.screen_sub)
                    .map(str::to_owned)
                    .or_else(|| {
                        (self.screen == StateWord::Off)
                            .then(|| text!("linux.addmore.localscreendesc").to_owned())
                    });
                if self.screen_sub == ScreenSub::SharingNotAllowed
                    && let Some(note) =
                        screen_still_on_note(self.audio_available, self.activity_running)
                {
                    sub = Some(format!("{} {note}", sub.unwrap_or_default()));
                }
                sub
            }
            TileId::Terminal => self.terminal_reason.map(str::to_owned),
            TileId::Browsers => self
                .browsers_reason
                .map(str::to_owned)
                .or_else(|| self.browsers_sub.clone()),
            TileId::Obsidian if self.obsidian == StateWord::NeedsAttention => {
                obsidian_attention_sub(self.obsidian_attention).map(str::to_owned)
            }
            TileId::Screenshots => self.screenshots_sub.clone(),
            TileId::Folders => self.folders_sub.clone(),
            TileId::ClaudeCode => agent_session_tile_sub(
                self.agent_sessions.claude_code,
                self.claude_code,
                self.claude_code_busy,
            ),
            TileId::Codex => {
                agent_session_tile_sub(self.agent_sessions.codex, self.codex, self.codex_busy)
            }
            TileId::Obsidian | TileId::Import => None,
        }
    }
}

fn obsidian_attention_sub(
    attention: Option<solstone_linux::obsidian::Attention>,
) -> Option<&'static str> {
    use solstone_linux::obsidian::Attention;
    match attention {
        Some(Attention::VaultUnreadable) => Some(solstone_linux::copy::obsidian_attention_vault()),
        Some(Attention::PartUnreadable) => Some(solstone_linux::copy::obsidian_attention_part()),
        Some(Attention::FileRefused) => Some(solstone_linux::copy::obsidian_attention_file()),
        Some(Attention::Storage) => Some(solstone_linux::copy::obsidian_attention_storage()),
        None => None,
    }
}

const KEPT_POLL_INTERVAL: Duration = Duration::from_secs(10);

#[cfg(test)]
use crate::poll_park::{should_emit_visibility_wake, should_poll_now};

fn should_measure_kept(
    durable: &str,
    prev_durable: Option<&str>,
    prev_answering: bool,
    last_measured: Option<Instant>,
    now: Instant,
) -> bool {
    if durable == "confirmed" || durable == "held" {
        return false;
    }
    if !prev_answering || prev_durable != Some(durable) {
        return true;
    }
    last_measured.is_none_or(|at| now.saturating_duration_since(at) >= KEPT_POLL_INTERVAL)
}

async fn resolve_kept_for_snap(next: &mut ServiceSnap, prev: &ServiceSnap) {
    let now = Instant::now();
    let prev_answering = prev.reading == ServiceReading::Answering;
    let prev_durable = prev_answering.then_some(prev.durable.as_str());
    let last_measured = KEPT_LAST_MEASURED.with(Cell::get);
    if should_measure_kept(
        &next.durable,
        prev_durable,
        prev_answering,
        last_measured,
        now,
    ) {
        next.kept = gio::spawn_blocking(measure_kept).await.unwrap_or(KeptSize {
            bytes: 0,
            partial: true,
        });
        KEPT_LAST_MEASURED.with(|cell| cell.set(Some(Instant::now())));
    } else {
        next.kept = prev.kept;
    }
}

fn watch_service(snap: Rc<RefCell<ServiceSnap>>, state: Rc<DeckState>) {
    let frame = std::env::var("SOLSTONE_FRAME_PNG").is_ok_and(|path| !path.is_empty());
    // A frame of a page built after the first paint (the Obsidian flow, help) can
    // ask to be taken at a set time instead of at the service's first answer.
    let frame_after = std::env::var("SOLSTONE_FRAME_AFTER_MS")
        .ok()
        .and_then(|raw| raw.parse::<u64>().ok())
        .filter(|ms| (1..=60_000).contains(ms));
    let released = Rc::new(Cell::new(frame_after.is_some()));
    if frame {
        sun_bg::set_frame_hold(true);
        let released = Rc::clone(&released);
        let window = state.ui.window.clone();
        let wait = frame_after.map_or(Duration::from_secs(8), Duration::from_millis);
        glib::timeout_add_local_once(wait, move || {
            if frame_after.is_some() {
                sun_bg::set_frame_hold(false);
                sun_bg::try_frame_file(&window);
                return;
            }
            if released.get() {
                return;
            }
            released.set(true);
            sun_bg::set_frame_hold(false);
            sun_bg::try_frame_file(&window);
        });
    }

    let presence_remap = Rc::clone(&state.presence_probe);
    let ui_destroy = Rc::clone(&state.ui);
    let watcher_tracker = Rc::new(StatusNotifierTracker::new());
    let tracker_destroy = Rc::clone(&watcher_tracker);
    let driver = crate::poll_park::PollParkDriver::attach(
        &state.ui.window,
        Rc::clone(&state.service_wake),
        move || {
            presence_remap.borrow_mut().invalidate();
        },
        move || {
            ui_destroy.start.borrow_mut().cancel_timeout();
            tracker_destroy.teardown();
        },
    );

    glib::MainContext::default().spawn_local(async move {
        let has_deck_fixture = state.runtime.borrow().deck_fixture.is_some();
        let mut first_poll = true;
        let mut watcher_initialized = false;
        loop {
            if !driver.wait_until_pollable(first_poll).await {
                return;
            }
            first_poll = false;

            if !watcher_initialized {
                watcher_initialized = true;
                watcher_tracker.init_once(&driver, &state).await;
                if driver.is_destroyed() {
                    return;
                }
            }

            let poll_id = crate::ui::alloc_poll_id();
            match fetch_service().await {
                ServicePollOutcome::OwnerLive {
                    owner,
                    control_reply,
                    obsidian_raw,
                    offer,
                    snap: Ok(mut next),
                } => {
                    if driver.is_destroyed() {
                        return;
                    }
                    state.presence_probe.borrow_mut().invalidate();
                    if !has_deck_fixture {
                        state
                            .persisted_pairing_present
                            .set(next.durable != "unpaired");
                    }
                    state.ui.start.borrow_mut().on_reading(
                        ServiceReading::Answering,
                        Some(solstone_linux::service::ServicePresence::Active),
                    );
                    paint_start(&state.ui, true);
                    let prev = snap.borrow().clone();
                    resolve_kept_for_snap(&mut next, &prev).await;
                    if driver.is_destroyed() {
                        return;
                    }
                    *snap.borrow_mut() = *next;
                    refresh(&state);
                    crate::ui::deliver_poll_update(
                        poll_id,
                        crate::ui::UiPollUpdate::OwnerLive {
                            owner,
                            control_reply,
                            obsidian_raw,
                            offer,
                        },
                    );
                    if frame && !released.get() {
                        released.set(true);
                        let window = state.ui.window.clone();
                        glib::idle_add_local_once(move || {
                            sun_bg::set_frame_hold(false);
                            sun_bg::try_frame_file(&window);
                        });
                    }
                }
                ServicePollOutcome::OwnerLive {
                    owner,
                    control_reply,
                    obsidian_raw,
                    offer,
                    snap: Err(error),
                } => {
                    if driver.is_destroyed() {
                        return;
                    }
                    crate::ui::deliver_poll_update(
                        poll_id,
                        crate::ui::UiPollUpdate::OwnerLive {
                            owner,
                            control_reply,
                            obsidian_raw,
                            offer,
                        },
                    );
                    handle_unanswered_poll(&snap, &state, &driver, has_deck_fixture, error, false)
                        .await;
                }
                ServicePollOutcome::OwnerAbsent { error } => {
                    if driver.is_destroyed() {
                        return;
                    }
                    let pairing_absent = handle_unanswered_poll(
                        &snap,
                        &state,
                        &driver,
                        has_deck_fixture,
                        error,
                        true,
                    )
                    .await;
                    if driver.is_destroyed() {
                        return;
                    }
                    crate::ui::deliver_poll_update(
                        poll_id,
                        crate::ui::UiPollUpdate::OwnerAbsent {
                            local_pairing_absent: pairing_absent,
                        },
                    );
                }
            }
            if driver.is_destroyed() {
                return;
            }
            let poll_wait = {
                let start = state.ui.start.borrow();
                if start.flight == StartFlight::Starting || start.auto_start_armed {
                    Duration::from_millis(250)
                } else {
                    Duration::from_secs(2)
                }
            };
            if !driver.wait_next(poll_wait).await {
                return;
            }
        }
    });
}

async fn handle_unanswered_poll(
    snap: &Rc<RefCell<ServiceSnap>>,
    state: &Rc<DeckState>,
    driver: &crate::poll_park::PollParkDriver,
    has_deck_fixture: bool,
    error: ControlClientError,
    owner_absent: bool,
) -> bool {
    // A timeout or a malformed reply can come from a live foreground
    // app even when the unit is stopped. Only a missing bus owner
    // lets the unit's inactive state earn a stopped verdict.
    let (presence, pairing_absent, at_login) = if owner_absent
        && error == ControlClientError::NoOwner
    {
        let starting_or_armed = {
            let start = state.ui.start.borrow();
            start.flight == StartFlight::Starting || start.auto_start_armed
        };
        let cached = state
            .presence_probe
            .borrow()
            .cached_if_fresh(starting_or_armed, Instant::now());
        if let Some(cached_presence) = cached {
            let absent = gio::spawn_blocking(solstone_linux::local_journal::app_pairing_is_absent)
                .await
                .unwrap_or(false);
            (Some(cached_presence), absent, None)
        } else {
            let probe_gen = state.presence_probe.borrow().generation();
            let probed = gio::spawn_blocking(|| {
                (
                    Some(solstone_linux::service::classify_user_service(
                        &solstone_linux::cli::SystemRunner,
                    )),
                    solstone_linux::local_journal::app_pairing_is_absent(),
                    read_start_at_login(),
                )
            })
            .await
            .unwrap_or((None, false, None));
            if let Some(presence) = probed.0 {
                state.presence_probe.borrow_mut().record_if_current(
                    probe_gen,
                    presence,
                    Instant::now(),
                );
            }
            probed
        }
    } else {
        state.presence_probe.borrow_mut().invalidate();
        let absent = gio::spawn_blocking(solstone_linux::local_journal::app_pairing_is_absent)
            .await
            .unwrap_or(false);
        (None, absent, None)
    };
    if driver.is_destroyed() {
        return pairing_absent;
    }
    if let Some(at_login) = at_login {
        state.ui.start.borrow_mut().at_login = at_login;
    }
    if !has_deck_fixture {
        state.persisted_pairing_present.set(!pairing_absent);
    }
    let reading = ServiceReading::unanswered(presence);
    snap.borrow_mut().withdraw(presence);
    if !has_deck_fixture {
        let trigger = state.ui.start.borrow_mut().on_reading(reading, presence);
        if let StartTrigger::SpawnStart { generation } = trigger {
            spawn_start_attempt(state, generation);
        }
        paint_start(&state.ui, false);
        notify_ui_start_or_layout();
    }
    if state.ui.window.is_mapped() {
        refresh(state);
    }
    pairing_absent
}

const START_TIMEOUT: Duration = Duration::from_secs(35);

/// One write at a time for each switch, so the last one sent is the last one the owner made.
/// Writes for different switches don't wait for each other.
#[derive(Default)]
struct SwitchTurns([tokio::sync::Mutex<()>; 3]);

impl SwitchTurns {
    async fn take(&self, which: OwnerSwitch) -> tokio::sync::MutexGuard<'_, ()> {
        self.0[owner_switch_index(which)].lock().await
    }
}

fn owner_switch_index(which: OwnerSwitch) -> usize {
    match which {
        OwnerSwitch::Screen => 0,
        OwnerSwitch::Audio => 1,
        OwnerSwitch::Terminal => 2,
    }
}

/// Where the unified service start controller stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartFlight {
    Idle,
    Starting,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartTrigger {
    None,
    SpawnStart { generation: u64 },
}

struct StartUi {
    /// The user service as systemd last reported it while the app wasn't answering.
    presence: Option<solstone_linux::service::ServicePresence>,
    flight: StartFlight,
    /// Whether the app starts at login, for the line beside the start button.
    at_login: bool,
    /// What the failed start printed, shown under its sentence.
    detail: String,
    /// Captured output from `start_for_window` while waiting on D-Bus, surfaced if the
    /// 35-second startup deadline expires without an answer.
    pending_detail: String,
    generation: u64,
    auto_start_armed: bool,
    timeout_source: Option<glib::SourceId>,
}

impl StartUi {
    fn new() -> Self {
        Self {
            presence: None,
            flight: StartFlight::Idle,
            at_login: true,
            detail: String::new(),
            pending_detail: String::new(),
            generation: 0,
            auto_start_armed: false,
            timeout_source: None,
        }
    }

    fn cancel_timeout(&mut self) {
        if let Some(id) = self.timeout_source.take() {
            id.remove();
        }
    }

    fn begin_attempt(&mut self) -> StartTrigger {
        self.cancel_timeout();
        self.generation = self.generation.wrapping_add(1);
        self.flight = StartFlight::Starting;
        self.detail.clear();
        self.pending_detail.clear();
        StartTrigger::SpawnStart {
            generation: self.generation,
        }
    }

    /// Idempotent transparent auto-start trigger. Starts ONLY when `Stopped` and `Idle`
    /// (or arms while `Checking`, firing as soon as `Stopped` is observed). Never masks
    /// `Unavailable` or auto-starts on `Unavailable`.
    fn request_auto_start(&mut self, reading: ServiceReading) -> StartTrigger {
        match reading {
            ServiceReading::Answering | ServiceReading::Unavailable => {
                self.auto_start_armed = false;
                StartTrigger::None
            }
            ServiceReading::Checking => {
                if self.flight == StartFlight::Idle {
                    self.auto_start_armed = true;
                }
                StartTrigger::None
            }
            ServiceReading::Stopped => {
                self.auto_start_armed = false;
                if self.flight == StartFlight::Idle {
                    self.begin_attempt()
                } else {
                    StartTrigger::None
                }
            }
        }
    }

    /// Explicit start / `try again` request from the owner.
    fn request_retry(&mut self, reading: ServiceReading) -> StartTrigger {
        match reading {
            ServiceReading::Answering => {
                self.auto_start_armed = false;
                StartTrigger::None
            }
            ServiceReading::Checking => {
                if self.flight != StartFlight::Starting {
                    self.auto_start_armed = true;
                }
                StartTrigger::None
            }
            ServiceReading::Stopped | ServiceReading::Unavailable => {
                if self.flight == StartFlight::Starting {
                    return StartTrigger::None;
                }
                if reading == ServiceReading::Stopped || self.flight == StartFlight::Failed {
                    self.auto_start_armed = false;
                    self.begin_attempt()
                } else {
                    StartTrigger::None
                }
            }
        }
    }

    fn on_reading(
        &mut self,
        reading: ServiceReading,
        presence: Option<solstone_linux::service::ServicePresence>,
    ) -> StartTrigger {
        self.presence = presence;
        match reading {
            ServiceReading::Answering => {
                self.cancel_timeout();
                self.flight = StartFlight::Idle;
                self.detail.clear();
                self.pending_detail.clear();
                self.auto_start_armed = false;
                StartTrigger::None
            }
            ServiceReading::Stopped => {
                if self.auto_start_armed && self.flight == StartFlight::Idle {
                    self.auto_start_armed = false;
                    self.begin_attempt()
                } else {
                    StartTrigger::None
                }
            }
            ServiceReading::Unavailable => {
                self.auto_start_armed = false;
                StartTrigger::None
            }
            ServiceReading::Checking => StartTrigger::None,
        }
    }

    fn on_start_command_finished(
        &mut self,
        generation: u64,
        result: solstone_linux::service::WindowStart,
        output: &str,
    ) -> bool {
        if self.generation != generation || self.flight != StartFlight::Starting {
            return false;
        }
        let trimmed = output.trim().to_owned();
        match result {
            solstone_linux::service::WindowStart::Started
            | solstone_linux::service::WindowStart::AlreadyActive => {
                self.pending_detail = trimmed;
                false
            }
            solstone_linux::service::WindowStart::Failed
            | solstone_linux::service::WindowStart::Uncertain => {
                self.cancel_timeout();
                self.flight = StartFlight::Failed;
                self.detail = trimmed;
                self.pending_detail.clear();
                true
            }
        }
    }

    fn on_timeout(&mut self, generation: u64) -> bool {
        self.timeout_source = None;
        if self.generation != generation || self.flight != StartFlight::Starting {
            return false;
        }
        self.flight = StartFlight::Failed;
        if self.detail.is_empty() && !self.pending_detail.is_empty() {
            self.detail = std::mem::take(&mut self.pending_detail);
        }
        true
    }

    fn is_starting(&self, reading: ServiceReading) -> bool {
        reading != ServiceReading::Answering
            && (self.flight == StartFlight::Starting
                || (self.auto_start_armed && reading == ServiceReading::Checking))
    }

    fn snapshot(&self, reading: ServiceReading) -> ServiceStartSnapshot {
        if reading == ServiceReading::Answering {
            return ServiceStartSnapshot {
                phase: ServiceStartPhase::Answering,
                detail: String::new(),
            };
        }
        if self.is_starting(reading) {
            return ServiceStartSnapshot {
                phase: ServiceStartPhase::Starting,
                detail: String::new(),
            };
        }
        if self.flight == StartFlight::Failed {
            return ServiceStartSnapshot {
                phase: ServiceStartPhase::Failed,
                detail: self.detail.clone(),
            };
        }
        if reading == ServiceReading::Unavailable {
            return ServiceStartSnapshot {
                phase: ServiceStartPhase::Unavailable,
                detail: String::new(),
            };
        }
        ServiceStartSnapshot {
            phase: ServiceStartPhase::Idle,
            detail: String::new(),
        }
    }
}

/// The header start control's words and whether it shows: hidden while `Starting`
/// (the status pill carries calm `starting…`), shows `try again` + error on `Failed`,
/// and shows `start` when stopped and idle.
fn start_keys(
    presence: Option<solstone_linux::service::ServicePresence>,
    flight: StartFlight,
    at_login: bool,
) -> Option<(
    solstone_linux::copy::CopyKey,
    solstone_linux::copy::CopyKey,
    bool,
)> {
    use solstone_linux::copy::CopyKey;
    let down = matches!(
        presence,
        Some(ServicePresence::Absent | ServicePresence::Inactive)
    );
    match flight {
        StartFlight::Starting => None,
        StartFlight::Failed => Some((CopyKey::ActionRetry, CopyKey::StatusStartFailed, true)),
        StartFlight::Idle if down => Some((CopyKey::ActionStart, disclosure_key(at_login), true)),
        StartFlight::Idle => None,
    }
}

fn disclosure_key(at_login: bool) -> solstone_linux::copy::CopyKey {
    use solstone_linux::copy::CopyKey;
    if at_login {
        CopyKey::StatusStartDisclosure
    } else {
        CopyKey::StatusStartNowDisclosure
    }
}

/// Paint the header start control. `answering` means the app answered just now.
fn paint_start(ui: &Ui, answering: bool) {
    let mut start = ui.start.borrow_mut();
    if answering {
        start.cancel_timeout();
        start.flight = StartFlight::Idle;
        start.detail.clear();
    }
    let keys = if answering {
        None
    } else {
        start_keys(start.presence, start.flight, start.at_login)
    };
    ui.start_button.set_visible(keys.is_some());
    ui.start_note.set_visible(keys.is_some());
    let Some((action, note, sensitive)) = keys else {
        return;
    };
    ui.start_button.set_label(action.as_str());
    ui.start_button.set_sensitive(sensitive);
    if start.flight == StartFlight::Failed && !start.detail.is_empty() {
        ui.start_note
            .set_text(&format!("{}\n{}", note.as_str(), start.detail));
    } else {
        ui.start_note.set_text(note.as_str());
    }
}

/// Save one switch the owner just changed, after any write already in flight for it.
/// Returns the outcome, and whether the stopped app should be started.
async fn save_switch_in_turn<F, Fut>(
    turns: &SwitchTurns,
    which: OwnerSwitch,
    on: bool,
    save: F,
) -> (SwitchSaveOutcome, bool)
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = SwitchSaveOutcome>,
{
    let _turn = turns.take(which).await;
    let outcome = save().await;
    (outcome, on && outcome == SwitchSaveOutcome::SavedForStart)
}

fn ensure_service_started_for_state(state: &Rc<DeckState>) {
    if state.runtime.borrow().deck_fixture.is_some() {
        return;
    }
    let reading = current_snap().reading;
    let trigger = state.ui.start.borrow_mut().request_auto_start(reading);
    if let StartTrigger::SpawnStart { generation } = trigger {
        spawn_start_attempt(state, generation);
    } else if reading == ServiceReading::Checking {
        state.presence_probe.borrow_mut().invalidate();
        state.service_wake.notify_one();
        refresh(state);
        notify_ui_start_or_layout();
    }
}

fn retry_service_start_for_state(state: &Rc<DeckState>) {
    if state.runtime.borrow().deck_fixture.is_some() {
        return;
    }
    state.presence_probe.borrow_mut().invalidate();
    let reading = current_snap().reading;
    let trigger = state.ui.start.borrow_mut().request_retry(reading);
    if let StartTrigger::SpawnStart { generation } = trigger {
        spawn_start_attempt(state, generation);
    } else if reading == ServiceReading::Checking {
        state.service_wake.notify_one();
        refresh(state);
        notify_ui_start_or_layout();
    }
}

/// Start the app via `start_for_window` with a bounded 35-second startup deadline,
/// waking `watch_service` immediately on completion and refreshing both Home and Connect.
fn spawn_start_attempt(state: &Rc<DeckState>, generation: u64) {
    state.presence_probe.borrow_mut().invalidate();
    {
        let state_timeout = Rc::clone(state);
        let id = glib::timeout_add_local_once(START_TIMEOUT, move || {
            let timed_out = state_timeout.ui.start.borrow_mut().on_timeout(generation);
            if timed_out {
                state_timeout.presence_probe.borrow_mut().invalidate();
            }
            if timed_out && current_snap().reading != ServiceReading::Answering {
                paint_start(&state_timeout.ui, false);
                refresh(&state_timeout);
                notify_ui_start_or_layout();
            }
        });
        state.ui.start.borrow_mut().timeout_source = Some(id);
    }
    paint_start(&state.ui, false);
    refresh(state);
    notify_ui_start_or_layout();
    state.service_wake.notify_one();

    let state = Rc::clone(state);
    glib::MainContext::default().spawn_local(async move {
        use solstone_linux::service::{ServicePaths, WindowStart, start_for_window};
        let (result, detail) = gio::spawn_blocking(|| {
            let mut output = Vec::new();
            let result = match ServicePaths::for_window() {
                Ok(paths) => {
                    start_for_window(&paths, &solstone_linux::cli::SystemRunner, &mut output)
                }
                Err(error) => return (WindowStart::Failed, error.to_string()),
            };
            (result, String::from_utf8_lossy(&output).into_owned())
        })
        .await
        .unwrap_or((WindowStart::Uncertain, String::new()));

        let failed = state
            .ui
            .start
            .borrow_mut()
            .on_start_command_finished(generation, result, &detail);
        state.presence_probe.borrow_mut().invalidate();
        let answering = current_snap().reading == ServiceReading::Answering;
        if failed && !answering {
            paint_start(&state.ui, false);
            refresh(&state);
            notify_ui_start_or_layout();
        } else {
            state.service_wake.notify_one();
        }
    });
}

fn apply_document(
    text: &str,
    obsidian_text: Option<&str>,
    screenshots_text: Option<&str>,
    folders_text: Option<&str>,
) -> Option<ServiceSnap> {
    let doc: solstone_linux::window_control::ControlDocument = serde_json::from_str(text).ok()?;
    let decoded = obsidian_text.and_then(solstone_linux::obsidian::decode_document);
    Some(ServiceSnap {
        reading: ServiceReading::Answering,
        bus_owner: None,
        capture: doc.capture,
        capture_attention: doc.capture_attention,
        screen_start: doc.screen_start,
        screen_retry_seq: doc.screen_retry_seq,
        audio_available: doc.audio_available.unwrap_or(false),
        saved_switches: Some((
            doc.settings.desktop_capture,
            doc.settings.audio_capture,
            doc.settings.terminal,
        )),
        effective_activity_only: doc
            .effective
            .as_ref()
            .map(|settings| settings.activity_only),
        activity_fault: doc.fault.as_deref()
            == Some(solstone_linux::activity_source::ACTIVITY_FAULT),
        activity_source: doc.settings.activity_source,
        activity_through_pause: doc.settings.activity_through_pause,
        durable: doc.durable,
        pending: doc
            .attempt
            .as_ref()
            .is_some_and(|attempt| attempt.state == "pending"),
        health: doc.health,
        last_sync: doc.last_delivery.as_ref().and_then(|item| item.at),
        delivery_confirmed: doc.delivery_confirmed,
        holds_uncounted: doc.holds_uncounted,
        has_refused: doc.has_refused,
        queue: doc.queue_count,
        waiting_sources: doc.waiting_sources,
        held_segments: doc.held_segments,
        daemon_version: doc.daemon_version,
        config_path: doc.config_path,
        imports: None,
        agent_sessions: AgentSessionsStatus::default(),
        import_discovery: None,
        takeout_photos_raw: None,
        others: Vec::new(),
        obsidian: decoded.as_ref().map(|document| document.status.state),
        obsidian_attention: decoded
            .as_ref()
            .and_then(|document| document.status.attention),
        obsidian_vault: decoded
            .as_ref()
            .is_some_and(|document| document.status.vault.is_some()),
        obsidian_vault_chosen: decoded
            .as_ref()
            .and_then(|document| document.has_chosen_vault),
        screenshots: screenshots_text.and_then(solstone_linux::screenshots::decode_document),
        folders: folders_text.and_then(solstone_linux::folders::decode_document),
        kept: KeptSize::default(),
        pause_bounded: doc.pause_bounded,
        mark: doc.confirmed_mark,
        journal_notice_alerts: if doc.v == 1 && doc.saved_available {
            explicit_notice_setting(text)
        } else {
            None
        },
        screen_lock_unseen: doc.screen_lock_unseen,
    })
}

fn request_source_refresh(detail: bool) {
    glib::MainContext::default().spawn_local(async move {
        let _ = crate::dbus_session::run_with_client(|client| async move {
            let owner = client.get_owner().await?;
            client
                .expect_owner(owner)
                .refresh_known_sources(detail)
                .await
        })
        .await;
    });
}

fn request_import_reconcile() {
    glib::MainContext::default().spawn_local(async move {
        let _ = crate::dbus_session::run_with_client(|client| async move {
            let owner = client.get_owner().await?;
            client.expect_owner(owner).import_reconcile().await
        })
        .await;
    });
}

#[derive(Debug, PartialEq, Eq)]
enum OptionalBatchStep {
    Value(Option<String>),
    TimedOut,
    Abort(ControlClientError),
}

fn is_batch_abort_error(err: &ControlClientError) -> bool {
    matches!(
        err,
        ControlClientError::NoOwner
            | ControlClientError::LostOwner
            | ControlClientError::Transport(_)
    )
}

fn classify_optional_batch_reply(result: Result<String, ControlClientError>) -> OptionalBatchStep {
    match result {
        Ok(value) => OptionalBatchStep::Value(Some(value)),
        Err(ControlClientError::Timeout) => OptionalBatchStep::TimedOut,
        Err(err) if is_batch_abort_error(&err) => OptionalBatchStep::Abort(err),
        Err(_) => OptionalBatchStep::Value(None),
    }
}

enum ServicePollOutcome {
    OwnerLive {
        owner: String,
        control_reply: Result<String, ControlClientError>,
        obsidian_raw: Option<String>,
        offer: Option<Box<solstone_linux::local_journal::LocalJournalOffer>>,
        snap: Result<Box<ServiceSnap>, ControlClientError>,
    },
    OwnerAbsent {
        error: ControlClientError,
    },
}

struct VerifiedBatchReply {
    control_reply: Result<String, ControlClientError>,
    obsidian_raw: Option<String>,
    offer: Option<Box<solstone_linux::local_journal::LocalJournalOffer>>,
    snap: Result<Box<ServiceSnap>, ControlClientError>,
    sessions: Option<AgentSessionsStatus>,
}

trait ServiceBatchRpc {
    async fn get_control_state(&self) -> Result<String, ControlClientError>;
    async fn obsidian_state(&self) -> Result<String, ControlClientError>;
    async fn local_journal_offer(&self) -> Result<String, ControlClientError>;
    async fn screenshots_state(&self) -> Result<String, ControlClientError>;
    async fn folders_state(&self) -> Result<String, ControlClientError>;
    async fn known_vaults(&self) -> Result<String, ControlClientError>;
    async fn import_state(&self) -> Result<String, ControlClientError>;
    async fn import_discovery_state(&self) -> Result<String, ControlClientError>;
    async fn takeout_photos_state(&self) -> Result<String, ControlClientError>;
    async fn agent_sessions_status(&self) -> Result<String, ControlClientError>;
}

impl ServiceBatchRpc for solstone_linux::dbus_client::OwnerPinnedClient {
    async fn get_control_state(&self) -> Result<String, ControlClientError> {
        Self::get_control_state(self).await
    }
    async fn obsidian_state(&self) -> Result<String, ControlClientError> {
        Self::obsidian_state(self).await
    }
    async fn local_journal_offer(&self) -> Result<String, ControlClientError> {
        Self::local_journal_offer(self).await
    }
    async fn screenshots_state(&self) -> Result<String, ControlClientError> {
        Self::screenshots_state(self).await
    }
    async fn folders_state(&self) -> Result<String, ControlClientError> {
        Self::folders_state(self).await
    }
    async fn known_vaults(&self) -> Result<String, ControlClientError> {
        Self::known_vaults(self).await
    }
    async fn import_state(&self) -> Result<String, ControlClientError> {
        Self::import_state(self).await
    }
    async fn import_discovery_state(&self) -> Result<String, ControlClientError> {
        Self::import_discovery_state(self).await
    }
    async fn takeout_photos_state(&self) -> Result<String, ControlClientError> {
        Self::takeout_photos_state(self).await
    }
    async fn agent_sessions_status(&self) -> Result<String, ControlClientError> {
        Self::agent_sessions_status(self).await
    }
}

async fn collect_verified_batch<R: ServiceBatchRpc>(
    pinned: &R,
) -> Result<VerifiedBatchReply, ControlClientError> {
    let control_reply = pinned.get_control_state().await;
    if let Err(ref err) = control_reply {
        if is_batch_abort_error(err) {
            return Err(err.clone());
        }
        if matches!(err, ControlClientError::Timeout) {
            // Do not stack extra 5 s timeouts on optional methods while the
            // daemon is hung; let the closing get_owner() verify liveness.
            return Ok(VerifiedBatchReply {
                control_reply: Err(err.clone()),
                obsidian_raw: None,
                offer: None,
                snap: Err(err.clone()),
                sessions: None,
            });
        }
    }

    let mut obsidian_raw: Option<String> = None;
    let mut offer: Option<Box<solstone_linux::local_journal::LocalJournalOffer>> = None;

    macro_rules! optional_step {
        ($fut:expr) => {
            match classify_optional_batch_reply($fut.await) {
                OptionalBatchStep::Value(val) => val,
                OptionalBatchStep::TimedOut => {
                    return Ok(VerifiedBatchReply {
                        control_reply,
                        obsidian_raw,
                        offer,
                        snap: Err(ControlClientError::Timeout),
                        sessions: None,
                    });
                }
                OptionalBatchStep::Abort(err) => return Err(err),
            }
        };
    }

    obsidian_raw = optional_step!(pinned.obsidian_state());
    offer = match control_reply
        .as_deref()
        .map(solstone_linux::window_control::decode_control_str)
    {
        Ok(Ok(model)) if crate::controller::offer_applies(&model) => {
            optional_step!(pinned.local_journal_offer())
                .and_then(|raw| solstone_linux::local_journal::decode_offer(&raw))
                .map(Box::new)
        }
        _ => None,
    };
    let state = match &control_reply {
        Ok(state) => state,
        Err(err) => {
            return Ok(VerifiedBatchReply {
                control_reply: Err(err.clone()),
                obsidian_raw,
                offer,
                snap: Err(err.clone()),
                sessions: None,
            });
        }
    };
    let screenshots = optional_step!(pinned.screenshots_state());
    let folders = optional_step!(pinned.folders_state());
    let Some(mut snap) = apply_document(
        state,
        obsidian_raw.as_deref(),
        screenshots.as_deref(),
        folders.as_deref(),
    ) else {
        return Ok(VerifiedBatchReply {
            control_reply,
            obsidian_raw,
            offer,
            snap: Err(ControlClientError::Call("invalid control state".into())),
            sessions: None,
        });
    };
    if snap.durable == "confirmed" {
        snap.others = optional_step!(pinned.known_vaults())
            .and_then(|s| {
                serde_json::from_str::<solstone_linux::shared_sources::VaultView>(&s).ok()
            })
            .map(|v| v.rows)
            .unwrap_or_default();
    }
    snap.imports =
        optional_step!(pinned.import_state()).and_then(|raw| serde_json::from_str(&raw).ok());
    snap.import_discovery = optional_step!(pinned.import_discovery_state())
        .and_then(|raw| shell_model::discovery_model::parse_state(&raw));
    snap.takeout_photos_raw = optional_step!(pinned.takeout_photos_state());
    let sessions = optional_step!(pinned.agent_sessions_status())
        .and_then(|raw| serde_json::from_str::<AgentSessionsStatus>(&raw).ok());
    Ok(VerifiedBatchReply {
        control_reply,
        obsidian_raw,
        offer,
        snap: Ok(Box::new(snap)),
        sessions,
    })
}

async fn fetch_service() -> ServicePollOutcome {
    let batch = crate::dbus_session::run_with_client(|client| async move {
        client
            .with_verified_owner(|pinned| async move { collect_verified_batch(&pinned).await })
            .await
    })
    .await;

    let (owner, mut verified) = match batch {
        Ok(pair) => pair,
        Err(error) => return ServicePollOutcome::OwnerAbsent { error },
    };
    if let Ok(ref mut snap) = verified.snap {
        if let Some(status) = verified.sessions {
            snap.agent_sessions = status;
        } else {
            let previous = current_snap();
            if previous.bus_owner.as_ref() == Some(&owner) {
                snap.agent_sessions = previous.agent_sessions;
                for source in [
                    &mut snap.agent_sessions.claude_code,
                    &mut snap.agent_sessions.codex,
                ] {
                    source.error = source.is_visible(false);
                    source.busy = false;
                }
            }
        }
        snap.bus_owner = Some(owner.clone());
    }
    ServicePollOutcome::OwnerLive {
        owner,
        control_reply: verified.control_reply,
        obsidian_raw: verified.obsidian_raw,
        offer: verified.offer,
        snap: verified.snap,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct StatusNotifierState {
    host_up: Option<bool>,
    signal_epoch: u64,
    subscribed: bool,
    closed: bool,
}

impl StatusNotifierState {
    fn begin_subscribe(&mut self, destroyed: bool) -> bool {
        if destroyed {
            return false;
        }
        self.subscribed = true;
        true
    }

    fn on_name_owner_changed(&mut self, name: &str, new_owner: &str) -> bool {
        if self.closed || name != WATCHER_NAME {
            return false;
        }
        self.signal_epoch = self.signal_epoch.saturating_add(1);
        let next = Some(!new_owner.is_empty());
        let changed = self.host_up != next;
        self.host_up = next;
        changed
    }

    fn on_initial_probe(&mut self, present: Option<bool>) -> bool {
        if self.signal_epoch != 0 || self.closed {
            return false;
        }
        let changed = self.host_up != present;
        self.host_up = present;
        changed
    }

    fn on_bus_closed(&mut self) -> bool {
        self.closed = true;
        self.signal_epoch = self.signal_epoch.saturating_add(1);
        let changed = self.host_up.is_some();
        self.host_up = None;
        changed
    }
}

struct StatusNotifierHandles {
    _subscription: gio::SignalSubscription,
    bus: gio::DBusConnection,
    closed_handler: Option<glib::SignalHandlerId>,
}

impl Drop for StatusNotifierHandles {
    fn drop(&mut self) {
        if let Some(id) = self.closed_handler.take() {
            self.bus.disconnect(id);
        }
    }
}

struct StatusNotifierTracker {
    state: std::sync::Arc<std::sync::Mutex<StatusNotifierState>>,
    handles: RefCell<Option<StatusNotifierHandles>>,
    destroyed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl StatusNotifierTracker {
    fn new() -> Self {
        Self {
            state: std::sync::Arc::new(std::sync::Mutex::new(StatusNotifierState::default())),
            handles: RefCell::new(None),
            destroyed: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    fn teardown(&self) {
        self.destroyed
            .store(true, std::sync::atomic::Ordering::Release);
        *self.handles.borrow_mut() = None;
    }

    /// Subscribe to `NameOwnerChanged` for `org.kde.StatusNotifierWatcher` first,
    /// then run one initial `NameHasOwner` query so `HOST_UP` is populated before
    /// the first paint and updated purely by D-Bus signals thereafter.
    async fn init_once(
        &self,
        driver: &crate::poll_park::PollParkDriver,
        deck_state: &Rc<DeckState>,
    ) {
        let Ok(bus) = gio::bus_get_future(gio::BusType::Session).await else {
            HOST_UP.with(|cell| cell.set(None));
            return;
        };
        if !self
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .begin_subscribe(driver.is_destroyed())
        {
            return;
        }

        // Fail open (HOST_UP = None) if the session bus disconnects.
        let closed_destroyed = std::sync::Arc::clone(&self.destroyed);
        let closed_tracker_state = std::sync::Arc::clone(&self.state);
        let closed_window = glib::SendWeakRef::from(deck_state.ui.window.downgrade());
        let closed_handler = bus.connect_closed(move |_, _, _| {
            if closed_destroyed.load(std::sync::atomic::Ordering::Acquire) {
                return;
            }
            closed_tracker_state
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .on_bus_closed();
            let win_ref = closed_window.clone();
            let destroyed_main = std::sync::Arc::clone(&closed_destroyed);
            glib::MainContext::default().invoke(move || {
                if destroyed_main.load(std::sync::atomic::Ordering::Acquire) {
                    return;
                }
                HOST_UP.with(|cell| cell.set(None));
                if let Some(window) = win_ref.upgrade()
                    && window.is_mapped()
                {
                    ACTIVE_STATE.with(|slot| {
                        if let Some(weak) = slot.borrow().as_ref()
                            && let Some(active) = weak.upgrade()
                        {
                            refresh(&active);
                        }
                    });
                }
            });
        });

        let sig_state = std::sync::Arc::clone(&self.state);
        let sig_deck = Rc::downgrade(deck_state);
        let sig_destroyed = std::sync::Arc::clone(&self.destroyed);
        let subscription = bus.subscribe_to_signal(
            Some("org.freedesktop.DBus"),
            Some("org.freedesktop.DBus"),
            Some("NameOwnerChanged"),
            Some("/org/freedesktop/DBus"),
            Some(WATCHER_NAME),
            gio::DBusSignalFlags::NONE,
            move |signal| {
                if sig_destroyed.load(std::sync::atomic::Ordering::Acquire) {
                    return;
                }
                let Some((name, _old_owner, new_owner)) =
                    signal.parameters.get::<(String, String, String)>()
                else {
                    return;
                };
                let (changed, host_up) = {
                    let mut st = sig_state.lock().unwrap_or_else(|p| p.into_inner());
                    let changed = st.on_name_owner_changed(&name, &new_owner);
                    (changed, st.host_up)
                };
                HOST_UP.with(|cell| cell.set(host_up));
                if changed
                    && let Some(active) = sig_deck.upgrade()
                    && active.ui.window.is_mapped()
                {
                    refresh(&active);
                }
            },
        );

        *self.handles.borrow_mut() = Some(StatusNotifierHandles {
            _subscription: subscription,
            bus: bus.clone(),
            closed_handler: Some(closed_handler),
        });

        let initial = bus
            .call_future(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "NameHasOwner",
                Some(&glib::Variant::from((WATCHER_NAME.to_owned(),))),
                None,
                gio::DBusCallFlags::NONE,
                800,
            )
            .await
            .ok()
            .and_then(|reply| reply.child_value(0).get::<bool>());
        if driver.is_destroyed() {
            return;
        }
        let host_up = {
            let mut st = self.state.lock().unwrap_or_else(|p| p.into_inner());
            st.on_initial_probe(initial);
            st.host_up
        };
        HOST_UP.with(|cell| cell.set(host_up));
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct KeptSize {
    bytes: u64,
    partial: bool,
}

impl KeptSize {
    fn visible(self) -> bool {
        self.bytes > 0 || self.partial
    }

    fn label(self) -> String {
        if self.partial {
            if self.bytes == 0 {
                return text!("linux.copy.unavailable").to_owned();
            }
            return message!("linux.window.keptpartial", "size" => format_kept(self.bytes));
        }
        format_kept(self.bytes)
    }
}

fn measure_kept() -> KeptSize {
    let config = load_cached_config();
    measure_kept_for_config(&config)
}

/// Count ONLY owner captures under `config.captures_dir()` — never internal state files
/// in `config.state_dir()`.
fn measure_kept_for_config(config: &config::Config) -> KeptSize {
    measure_kept_in(&config.captures_dir())
}

fn measure_kept_in(captures_dir: &std::path::Path) -> KeptSize {
    let mut size = KeptSize::default();
    let mut seen = 0;
    let mut stack = vec![captures_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if dir == captures_dir && e.kind() == std::io::ErrorKind::NotFound => {
                return size;
            }
            Err(_) => {
                size.partial = true;
                continue;
            }
        };
        for entry in entries {
            if seen == KEPT_WALK_CAP {
                size.partial = true;
                return size;
            }
            seen += 1;
            let Ok(entry) = entry else {
                size.partial = true;
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                size.partial = true;
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                match entry.metadata() {
                    Ok(meta) => size.bytes = size.bytes.saturating_add(meta.len()),
                    Err(_) => size.partial = true,
                }
            }
        }
    }
    size
}

fn format_kept(bytes: u64) -> String {
    if bytes == 0 {
        return text!("linux.window.nothingyet").to_owned();
    }
    const MB: u64 = 1_000_000;
    const KB: u64 = 1_000;
    if bytes < MB {
        return message!("linux.window.kilobytes", "size" => (bytes / KB).max(1));
    }
    message!("linux.window.megabytes", "size" => bytes / MB)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstone_linux::copy::CopyKey;
    use solstone_linux::service::ServicePresence;
    use solstone_linux::source_intake::IntakeRows;

    #[test]
    fn audio_just_turned_on_reads_checking_until_it_is_ready_or_out_of_time() {
        let asked = Instant::now();
        let word = |available, after| {
            live_audio_word(available, audio_starting(Some(asked), asked + after))
        };
        assert_eq!(word(false, Duration::ZERO), StateWord::Checking);
        assert_eq!(word(true, Duration::ZERO), StateWord::On);
        // Sound that never comes is said, not hidden.
        assert_eq!(word(false, AUDIO_STARTS_WITHIN), StateWord::Unavailable);
        // On since before this window opened, or turned on somewhere else.
        assert!(!audio_starting(None, asked));
    }

    #[test]
    fn a_page_line_for_another_device_breaks_only_after_a_separator() {
        let device = solstone_linux::shared_sources::OtherVault {
            cid: "c".into(),
            device: "work laptop in the downstairs office".into(),
            device_type: Some("laptop".into()),
            platform: None,
            vault: Some("field notes".into()),
            state: Some("needs_attention".into()),
            observed: false,
            at: None,
        };
        let card = drawn_line(&device, None, true);
        let also = drawn_line(&device, Some(&device.device), false);
        // Names keep their own spaces, so a long one may wrap. After the name,
        // the only place left to break is right after a separator.
        for (line, name) in [(&card, "field notes"), (&also, device.device.as_str())] {
            let rest = line.strip_prefix(name).expect("the name leads, whole");
            let chars: Vec<char> = rest.chars().collect();
            for (i, c) in chars.iter().enumerate() {
                if *c == ' ' {
                    assert_eq!(chars[i - 1], '\u{b7}', "{line:?} breaks inside a part");
                }
            }
        }
        // The words are the same as the undrawn line.
        assert_eq!(also.replace('\u{a0}', " "), device.line(false));
        assert_eq!(card.replace('\u{a0}', " "), device.detail_line(true));
    }

    #[test]
    fn a_different_service_config_takes_precedence_only_while_answering() {
        let mut config = config::Config::default();
        let mut snap = ServiceSnap {
            reading: ServiceReading::Answering,
            config_path: Some("/other/config.json".into()),
            saved_switches: Some((true, true, true)),
            ..ServiceSnap::unread()
        };
        snap.apply_remote_switches(&mut config);
        assert!(config.desktop_capture && config.audio_capture && config.terminal);
        snap.saved_switches = Some((false, false, false));
        snap.config_path = Some(config.config_path().display().to_string());
        snap.apply_remote_switches(&mut config);
        assert!(config.audio_capture);
        snap.config_path = Some("/other/config.json".into());
        snap.reading = ServiceReading::Checking;
        snap.apply_remote_switches(&mut config);
        assert!(config.audio_capture);
    }

    #[test]
    fn a_missed_poll_withdraws_a_live_snapshot_until_the_app_answers_again() {
        let live = ServiceSnap {
            reading: ServiceReading::Answering,
            capture: "running".into(),
            durable: "confirmed".into(),
            health: "connected".into(),
            last_sync: Some(60.0),
            queue: Some(4),
            pause_bounded: Some(true),
            ..ServiceSnap::unread()
        };
        let mut snap = live.clone();
        assert_eq!(journal_face(&snap), (true, false, None));
        assert_eq!(snap.reading.source_word(), None);
        for (presence, word) in [
            (None, StateWord::Unavailable),
            (Some(ServicePresence::Active), StateWord::Unavailable),
            (Some(ServicePresence::Inactive), StateWord::NotRunning),
            (Some(ServicePresence::Absent), StateWord::NotRunning),
        ] {
            snap.withdraw(presence);
            assert_eq!(snap.reading.source_word(), Some(word));
            assert_eq!(journal_face(&snap), (false, false, None));
            assert_eq!(snap.last_sync, None);
            assert_eq!(snap.pause_bounded, None);
            assert!(snap.capture.is_empty());
            snap = live.clone();
        }
        snap.health = "offline".into();
        assert_eq!(journal_face(&snap), (true, true, Some(4)));
        assert_eq!(snap.reading.source_word(), None);
    }

    #[test]
    fn start_control_shows_only_for_an_app_that_is_not_running() {
        for presence in [ServicePresence::Absent, ServicePresence::Inactive] {
            for (at_login, disclosure) in [
                (true, CopyKey::StatusStartDisclosure),
                (false, CopyKey::StatusStartNowDisclosure),
            ] {
                assert_eq!(
                    start_keys(Some(presence), StartFlight::Idle, at_login),
                    Some((CopyKey::ActionStart, disclosure, true))
                );
            }
        }
        for presence in [
            None,
            Some(ServicePresence::Active),
            Some(ServicePresence::Uncertain),
        ] {
            assert_eq!(start_keys(presence, StartFlight::Idle, true), None);
        }
        assert_eq!(
            start_keys(Some(ServicePresence::Active), StartFlight::Starting, true),
            None
        );
        assert_eq!(
            start_keys(Some(ServicePresence::Inactive), StartFlight::Failed, true),
            Some((CopyKey::ActionRetry, CopyKey::StatusStartFailed, true))
        );
    }

    #[test]
    fn import_tile_and_status_marks_are_distinct_and_non_green_when_review_or_attention() {
        assert_eq!(
            import_mark_kind(ImportTileState::NeedsAttention),
            MarkKind::Diamond
        );
        assert_eq!(
            import_mark_kind(ImportTileState::ReadyToReview),
            MarkKind::Review
        );
        assert_eq!(import_mark_kind(ImportTileState::Sending), MarkKind::Dot);
        assert_eq!(import_mark_kind(ImportTileState::Waiting), MarkKind::Ring);

        assert_eq!(pill_mark_kind(ImportPillMark::Good), MarkKind::Good);
        assert_eq!(pill_mark_kind(ImportPillMark::Review), MarkKind::Review);
        assert_eq!(pill_mark_kind(ImportPillMark::Ring), MarkKind::Ring);
        assert_eq!(pill_mark_kind(ImportPillMark::Sending), MarkKind::Dot);

        let attention_doc = solstone_linux::import::ImportDocument {
            needs_attention: 1,
            ..Default::default()
        };
        assert_eq!(
            status_row_mark_kind(Some(&attention_doc), ImportPillMark::Good),
            MarkKind::Good
        );
    }

    #[test]
    fn page_facts_includes_imports_so_far_and_last_taken_in() {
        let empty = solstone_linux::source_intake::Counter {
            total: 0,
            started: None,
            last: None,
        };
        let rows = IntakeFile::Rows(Box::new(IntakeRows {
            audio: empty.clone(),
            screen: empty.clone(),
            terminal: empty.clone(),
            browsers: empty.clone(),
            obsidian: empty.clone(),
            screenshots: empty.clone(),
            folders: empty,
            imports: solstone_linux::source_intake::Counter {
                total: 3,
                started: Some("2026-11-01".into()),
                last: Some("2026-11-22T12:00:00Z".into()),
            },
        }));
        let (so_far, last) = page_facts(TileId::Import, &rows);
        assert!(so_far.as_deref().is_some_and(|s| s.starts_with("3 items")));
        assert!(last.is_some());
    }

    #[test]
    fn activity_only_follows_the_running_app_until_restart_in_both_directions() {
        let mut snap = ServiceSnap::unread();
        snap.reading = ServiceReading::Answering;
        for saved in [true, false] {
            snap.effective_activity_only = Some(!saved);
            assert_eq!(snap.activity_only(saved), !saved);
            snap.effective_activity_only = Some(saved);
            assert_eq!(snap.activity_only(saved), saved);
        }
    }

    #[test]
    fn screen_capture_decoding_maps_retrying_and_attention_states() {
        assert_eq!(
            tray_from_capture("idle", false, None),
            Some(TrayStatus::Idle)
        );
        assert_eq!(
            tray_from_capture("idle", true, None),
            Some(TrayStatus::ScreenAttention(ScreenStartFault::StartFailed))
        );
        let starting = ScreenStartDocument {
            state: "starting".into(),
            missing_elements: Vec::new(),
            pipewire: false,
        };
        assert_eq!(
            tray_from_capture("idle", false, Some(&starting)),
            Some(TrayStatus::ScreenStarting)
        );
        let retrying = ScreenStartDocument {
            state: "retrying".into(),
            missing_elements: Vec::new(),
            pipewire: false,
        };
        assert_eq!(
            tray_from_capture("idle", false, Some(&retrying)),
            Some(TrayStatus::ScreenRetrying)
        );
        let missing = ScreenStartDocument {
            state: "missing_elements".into(),
            missing_elements: vec!["pipewiresrc".into()],
            pipewire: true,
        };
        assert_eq!(
            tray_from_capture("idle", true, Some(&missing)),
            Some(TrayStatus::ScreenAttention(
                ScreenStartFault::MissingElements
            ))
        );
        let declined = ScreenStartDocument {
            state: "portal_declined".into(),
            missing_elements: Vec::new(),
            pipewire: false,
        };
        assert_eq!(
            tray_from_capture("idle", true, Some(&declined)),
            Some(TrayStatus::ScreenAttention(
                ScreenStartFault::PortalDeclined
            ))
        );
        let login = ScreenStartDocument {
            state: "login_unavailable".into(),
            missing_elements: Vec::new(),
            pipewire: false,
        };
        assert_eq!(
            tray_from_capture("waiting", true, Some(&login)),
            Some(TrayStatus::Waiting(SessionPresence::LoginUnavailable))
        );
    }

    fn empty_test_runtime() -> DeckRuntime {
        DeckRuntime {
            last_active_bg: BTreeSet::new(),
            agent_sessions_busy: BTreeSet::new(),
            agent_sessions_rpc_error: BTreeSet::new(),
            found_vaults: Vec::new(),
            vaults_scan_inflight: false,
            browsers_held_custody: false,
            browsers_custody_scan_inflight: false,
            browsers_stale_grace: shell_model::BrowserStaleGrace::default(),
            discovery_dismissed: false,
            quiet_expanded: false,
            placed_key: None,
            placed_visible: Vec::new(),
            quiet_render_key: None,
            quiet_rows_by_id: BTreeMap::new(),
            last_quiet_ids: Vec::new(),
            last_discovery_seen_key: None,
            discovery_seen_inflight_key: None,
            discovery_import_visible_cycle: false,
            discovery_pairing_fingerprint: None,
            discovery_pairing_gen: 0,
            discovery_unlocked_active: false,
            discovery_busy: false,
            discovery_in_flight: 0,
            discovery_cancelling: false,
            discovery_action_seq: 0,
            discovery_transport_error: None,
            discovery_cancelled_notice: false,
            discovery_stopped_folder: None,
            takeout_photos_observer: None,
            deck_fixture: None,
            rendered_waiting_rows: Vec::new(),
            technical_details: TechnicalDetailsModel::default(),
            technical_render_key: None,
        }
    }

    fn healthy_discovery_snap(
        state: Option<shell_model::discovery_model::ImportDiscoveryState>,
        mark_word: &str,
    ) -> ServiceSnap {
        let mut snap = ServiceSnap::unread();
        snap.reading = ServiceReading::Answering;
        snap.durable = "confirmed".into();
        snap.imports = Some(solstone_linux::import::ImportDocument {
            v: 1,
            paired_confirmed: true,
            store_error: false,
            ..Default::default()
        });
        snap.import_discovery = state;
        snap.mark = Some(solstone_linux::window_control::MarkRenderDocument {
            icon1: solstone_linux::window_control::MarkIconDocument {
                name: "sun".into(),
                svg: "<svg/>".into(),
                color: solstone_linux::window_control::MarkColorDocument {
                    name: "amber".into(),
                    hex: "#d97706".into(),
                },
                rot: 0,
            },
            icon2: solstone_linux::window_control::MarkIconDocument {
                name: "pine".into(),
                svg: "<svg/>".into(),
                color: solstone_linux::window_control::MarkColorDocument {
                    name: "pine".into(),
                    hex: "#15803d".into(),
                },
                rot: 0,
            },
            words: [mark_word.into(), "pine".into()],
        });
        snap
    }

    #[test]
    fn discovery_seen_gate_checks_card_visibility_import_doc_and_retries_failed_ack() {
        let state = shell_model::discovery_model::ImportDiscoveryState {
            unseen: 2,
            repeat_check: Some(shell_model::discovery_model::ImportDiscoveryCheck {
                id: "rep-1".into(),
                location: "/home/alex/Downloads".into(),
                phase: shell_model::discovery_model::DiscoveryPhase::Complete,
                last_success: Some(1_765_400_000),
                skipped: 0,
                reasons: vec![],
                can_repeat: false,
                overlaps_folders: false,
                rows: vec![],
            }),
            ..Default::default()
        };
        let snap = healthy_discovery_snap(Some(state.clone()), "amber");
        assert!(discovery_passive_surface_ready(
            true, false, true, true, &snap
        ));
        // Hidden window, minimized, wrong pane, or hidden card all fail closed.
        assert!(!discovery_passive_surface_ready(
            false, false, true, true, &snap
        ));
        assert!(!discovery_passive_surface_ready(
            true, true, true, true, &snap
        ));
        assert!(!discovery_passive_surface_ready(
            true, false, false, true, &snap
        ));
        assert!(!discovery_passive_surface_ready(
            true, false, true, false, &snap
        ));
        // Missing import doc, store_error, or non-answering daemon all fail closed.
        let mut bad_doc = snap.clone();
        bad_doc.imports = None;
        assert!(!discovery_passive_surface_ready(
            true, false, true, true, &bad_doc
        ));
        let mut store_err = snap.clone();
        store_err.imports.as_mut().unwrap().store_error = true;
        assert!(!discovery_passive_surface_ready(
            true, false, true, true, &store_err
        ));
        let mut offline = snap.clone();
        offline.reading = ServiceReading::Checking;
        assert!(!discovery_passive_surface_ready(
            true, false, true, true, &offline
        ));
        // Unpaired, unconfirmed pairing, or locked discovery state all fail closed (no enter loop or seen).
        let mut unpaired = snap.clone();
        unpaired.durable = "unpaired".into();
        assert!(!discovery_passive_surface_ready(
            true, false, true, true, &unpaired
        ));
        let mut unconfirmed_doc = snap.clone();
        unconfirmed_doc.imports.as_mut().unwrap().paired_confirmed = false;
        assert!(!discovery_passive_surface_ready(
            true,
            false,
            true,
            true,
            &unconfirmed_doc
        ));
        let locked_offline_state = shell_model::discovery_model::ImportDiscoveryState {
            capability_issue: Some(shell_model::discovery_model::DiscoveryCapabilityIssue::Offline),
            locked: true,
            ..Default::default()
        };
        let locked_snap = healthy_discovery_snap(Some(locked_offline_state.clone()), "amber");
        assert!(!discovery_passive_surface_ready(
            true,
            false,
            true,
            true,
            &locked_snap
        ));

        // Passive reply guard: current-gen unlocked reply installs; current-gen locked enter installs
        // locked redaction & invalidates generation; late pre-lock unlocked seen reply is then rejected
        // without installing stale rows or latching last_discovery_seen_key.
        let mut passive_rt = empty_test_runtime();
        reconcile_discovery_transient_state(&mut passive_rt, &snap);
        let pre_gen = passive_rt.discovery_pairing_gen;
        let fp_a = discovery_pairing_fingerprint(&snap);
        passive_rt.discovery_seen_inflight_key = Some("rep-1:1765400000:2".into());
        passive_rt.discovery_stopped_folder = Some("Downloads".into());

        // Unlocked reply on current gen applies normally.
        assert_eq!(
            apply_passive_discovery_reply(&mut passive_rt, pre_gen, fp_a.as_ref(), &snap, &state),
            PassiveReplyDisposition::ApplyUnlocked
        );

        // Locked `enter` reply on current gen applies locked redaction, clears transient state,
        // and bumps discovery_pairing_gen so prior rows & confirmation are immediately wiped.
        assert_eq!(
            apply_passive_discovery_reply(
                &mut passive_rt,
                pre_gen,
                fp_a.as_ref(),
                &snap,
                &locked_offline_state,
            ),
            PassiveReplyDisposition::ApplyLockedRedaction
        );
        let post_lock_gen = passive_rt.discovery_pairing_gen;
        assert_ne!(post_lock_gen, pre_gen);
        assert!(!passive_rt.discovery_unlocked_active);
        assert_eq!(passive_rt.discovery_stopped_folder, None);
        assert_eq!(passive_rt.discovery_seen_inflight_key, None);
        assert_eq!(passive_rt.last_discovery_seen_key, None);

        // Late unlocked `seen` reply from pre_gen arrives after locked `enter`: MUST be ignored
        // without changing generation, latching seen, or overwriting the locked state.
        assert_eq!(
            apply_passive_discovery_reply(&mut passive_rt, pre_gen, fp_a.as_ref(), &snap, &state),
            PassiveReplyDisposition::IgnoreStale
        );
        assert_eq!(passive_rt.discovery_pairing_gen, post_lock_gen);
        assert_eq!(passive_rt.last_discovery_seen_key, None);

        // Even after unlocking again, a delayed reply from pre_gen stays rejected.
        reconcile_discovery_transient_state(&mut passive_rt, &locked_snap);
        reconcile_discovery_transient_state(&mut passive_rt, &snap);
        assert_ne!(passive_rt.discovery_pairing_gen, pre_gen);
        assert_eq!(
            apply_passive_discovery_reply(&mut passive_rt, pre_gen, fp_a.as_ref(), &snap, &state),
            PassiveReplyDisposition::IgnoreStale
        );

        let zero_unseen = shell_model::discovery_model::ImportDiscoveryState {
            unseen: 0,
            ..state.clone()
        };
        assert_eq!(
            should_mark_discovery_seen(true, Some(&zero_unseen), None, None),
            None
        );

        let mut rt = empty_test_runtime();
        let (repeat_id, dedup_key) = should_mark_discovery_seen(true, Some(&state), None, None)
            .expect("visible discovery card dispatches seen with repeat_check.id");
        assert_eq!(repeat_id, "rep-1");

        // While in flight, duplicate polls are suppressed without latching last_discovery_seen_key.
        rt.discovery_seen_inflight_key = Some(dedup_key.clone());
        assert_eq!(
            should_mark_discovery_seen(
                true,
                Some(&state),
                rt.last_discovery_seen_key.as_deref(),
                rt.discovery_seen_inflight_key.as_deref(),
            ),
            None
        );

        // Failed D-Bus ack clears inflight without latching so the next refresh retries.
        finish_discovery_seen_ack(&mut rt, &dedup_key, None);
        assert_eq!(rt.discovery_seen_inflight_key, None);
        assert_eq!(rt.last_discovery_seen_key, None);
        assert_eq!(
            should_mark_discovery_seen(
                true,
                Some(&state),
                rt.last_discovery_seen_key.as_deref(),
                rt.discovery_seen_inflight_key.as_deref(),
            ),
            Some(("rep-1".into(), dedup_key.clone()))
        );

        // Successful ack returning unseen == 0 latches dedup_key until unseen/last_success advances.
        finish_discovery_seen_ack(&mut rt, &dedup_key, Some(&zero_unseen));
        assert_eq!(
            rt.last_discovery_seen_key.as_deref(),
            Some(dedup_key.as_str())
        );
        assert_eq!(
            should_mark_discovery_seen(
                true,
                Some(&state),
                rt.last_discovery_seen_key.as_deref(),
                rt.discovery_seen_inflight_key.as_deref(),
            ),
            None
        );

        let advanced = shell_model::discovery_model::ImportDiscoveryState {
            unseen: 3,
            repeat_check: Some(shell_model::discovery_model::ImportDiscoveryCheck {
                last_success: Some(1_765_400_900),
                ..state.repeat_check.clone().unwrap()
            }),
            ..state
        };
        let (repeat_id2, dedup_key2) = should_mark_discovery_seen(
            true,
            Some(&advanced),
            rt.last_discovery_seen_key.as_deref(),
            rt.discovery_seen_inflight_key.as_deref(),
        )
        .expect("advanced last_success/unseen re-dispatches seen");
        assert_eq!(repeat_id2, "rep-1");
        assert_ne!(dedup_key2, dedup_key);

        assert!(should_send_discovery_enter(true, false, true, false));
        assert!(!should_send_discovery_enter(true, false, true, true));
        assert!(!should_send_discovery_enter(false, false, true, false));
        assert!(!should_send_discovery_enter(true, true, true, false));
        assert!(!should_send_discovery_enter(true, false, false, false));
    }

    #[test]
    fn discovery_stop_requires_explicit_ack_and_clears_transient_state_on_lock_or_pair_change() {
        let idle = shell_model::discovery_model::ImportDiscoveryState {
            default_location: Some("/home/alex/Downloads".into()),
            ..Default::default()
        };
        let snap_a = healthy_discovery_snap(Some(idle.clone()), "amber");
        let fp_a = discovery_pairing_fingerprint(&snap_a).expect("paired snap has fingerprint");
        let mut rt = empty_test_runtime();
        reconcile_discovery_transient_state(&mut rt, &snap_a);
        let gen_a = rt.discovery_pairing_gen;

        // False stop: locked-offline redacted reply (locked=true, capability_issue=offline) rejects notice
        // and bumps generation so pre-lock state cannot linger.
        let locked_offline = shell_model::discovery_model::ImportDiscoveryState {
            capability_issue: Some(shell_model::discovery_model::DiscoveryCapabilityIssue::Offline),
            locked: true,
            ..Default::default()
        };
        assert!(apply_discovery_action_reply(
            &mut rt,
            DiscoveryActionOutcome {
                action: "stop",
                stop_id: Some("rep-1"),
                prev_repeat_folder: Some("Downloads".into()),
                pre_gen: gen_a,
                pre_pairing: Some(&fp_a),
                live_snap: &snap_a,
                parsed: &locked_offline,
            },
        ));
        assert_eq!(rt.discovery_stopped_folder, None);
        assert_ne!(rt.discovery_pairing_gen, gen_a);

        // Late explicit reply arriving from the pre-lock generation MUST be rejected (should_apply == false)
        // so take_import_discovery is never called with stale data.
        reconcile_discovery_transient_state(&mut rt, &snap_a);
        let gen_a2 = rt.discovery_pairing_gen;
        assert!(!apply_discovery_action_reply(
            &mut rt,
            DiscoveryActionOutcome {
                action: "check_downloads",
                stop_id: None,
                prev_repeat_folder: None,
                pre_gen: gen_a,
                pre_pairing: Some(&fp_a),
                live_snap: &snap_a,
                parsed: &idle,
            },
        ));

        // False stop: locked/empty reply (stopped=false, locked=false) must NOT show receipt or apply stale state.
        let locked_reply = shell_model::discovery_model::ImportDiscoveryState::default();
        assert!(!apply_discovery_action_reply(
            &mut rt,
            DiscoveryActionOutcome {
                action: "stop",
                stop_id: Some("rep-1"),
                prev_repeat_folder: Some("Downloads".into()),
                pre_gen: gen_a2,
                pre_pairing: Some(&fp_a),
                live_snap: &snap_a,
                parsed: &locked_reply,
            },
        ));
        assert_eq!(rt.discovery_stopped_folder, None);

        // Re-enter unlocked state for remaining checks.
        reconcile_discovery_transient_state(&mut rt, &snap_a);
        let gen_a3 = rt.discovery_pairing_gen;

        // False stop: non-empty unlocked reply without stopped=true (e.g. stale/wrong grant id) must NOT show receipt.
        assert!(apply_discovery_action_reply(
            &mut rt,
            DiscoveryActionOutcome {
                action: "stop",
                stop_id: Some("rep-1"),
                prev_repeat_folder: Some("Downloads".into()),
                pre_gen: gen_a3,
                pre_pairing: Some(&fp_a),
                live_snap: &snap_a,
                parsed: &idle,
            },
        ));
        assert_eq!(rt.discovery_stopped_folder, None);

        // False stop: pairing changed mid-flight rejects even stopped=true and returns false (never applies stale reply).
        let snap_b = healthy_discovery_snap(Some(idle.clone()), "cedar");
        let explicit_stopped = shell_model::discovery_model::ImportDiscoveryState {
            stopped: true,
            ..idle.clone()
        };
        assert!(!apply_discovery_action_reply(
            &mut rt,
            DiscoveryActionOutcome {
                action: "stop",
                stop_id: Some("rep-1"),
                prev_repeat_folder: Some("Downloads".into()),
                pre_gen: gen_a3,
                pre_pairing: Some(&fp_a),
                live_snap: &snap_b,
                parsed: &explicit_stopped,
            },
        ));
        assert_eq!(rt.discovery_stopped_folder, None);

        // Real unlocked offline stop (capability_issue=offline, stopped=true, locked=false) succeeds under same pairing & gen!
        let unlocked_offline_stopped = shell_model::discovery_model::ImportDiscoveryState {
            capability_issue: Some(shell_model::discovery_model::DiscoveryCapabilityIssue::Offline),
            stopped: true,
            locked: false,
            ..Default::default()
        };
        assert!(apply_discovery_action_reply(
            &mut rt,
            DiscoveryActionOutcome {
                action: "stop",
                stop_id: Some("rep-1"),
                prev_repeat_folder: Some("Downloads".into()),
                pre_gen: gen_a3,
                pre_pairing: Some(&fp_a),
                live_snap: &snap_a,
                parsed: &unlocked_offline_stopped,
            },
        ));
        assert_eq!(rt.discovery_stopped_folder.as_deref(), Some("Downloads"));

        // Preserved in discovery_input_from_snap when runtime is supplied (as show_tile now does).
        rt.discovery_busy = true;
        rt.discovery_transport_error = Some("err".into());
        rt.discovery_cancelled_notice = true;
        let view_input = discovery_input_from_snap(&snap_a, Some(&rt));
        assert!(view_input.busy);
        assert_eq!(view_input.transport_error.as_deref(), Some("err"));
        assert!(view_input.cancelled_notice);
        assert_eq!(view_input.stopped_folder.as_deref(), Some("Downloads"));

        // Locked-offline redacted state clears stopped_folder, cancelled_notice, and transport_error.
        let locked_snap = healthy_discovery_snap(Some(locked_offline), "amber");
        reconcile_discovery_transient_state(&mut rt, &locked_snap);
        assert_eq!(rt.discovery_stopped_folder, None);
        assert!(!rt.discovery_cancelled_notice);
        assert_eq!(rt.discovery_transport_error, None);

        // Pairing switch also clears transient notices.
        reconcile_discovery_transient_state(&mut rt, &snap_a);
        rt.discovery_stopped_folder = Some("Downloads".into());
        rt.discovery_cancelled_notice = true;
        reconcile_discovery_transient_state(&mut rt, &snap_b);
        assert_eq!(rt.discovery_stopped_folder, None);
        assert!(!rt.discovery_cancelled_notice);

        // Offline / store_error fails closed in discovery_input_from_snap.
        let mut offline_snap = snap_a.clone();
        offline_snap.reading = ServiceReading::Checking;
        let offline_input = discovery_input_from_snap(&offline_snap, Some(&rt));
        assert!(offline_input.state.is_none());
        assert!(!offline_input.busy);
    }

    #[test]
    fn screen_still_on_note_and_terminal_ready_to_setup_page_reason() {
        assert_eq!(
            screen_still_on_note(true, true).as_deref(),
            Some(text!("linux.window.screenaudioandactivitystillon"))
        );
        assert_eq!(
            screen_still_on_note(true, false).as_deref(),
            Some(text!("linux.window.screenaudiostillon"))
        );
        assert_eq!(
            screen_still_on_note(false, true).as_deref(),
            Some(text!("linux.shell.activitystillon"))
        );
        assert_eq!(screen_still_on_note(false, false), None);

        let mut view = View {
            service: ServiceReading::Answering,
            screen_on: true,
            audio_on: false,
            audio: StateWord::Off,
            terminal_on: true,
            screen: StateWord::NeedsAttention,
            screen_sub: ScreenSub::SharingNotAllowed,
            screen_start: Some(ScreenStartDocument {
                state: "portal_declined".into(),
                missing_elements: Vec::new(),
                pipewire: true,
            }),
            screen_retry_seq: 0,
            audio_available: false,
            activity_running: true,
            terminal: StateWord::ReadyToSetUp,
            terminal_visible: true,
            terminal_reason: Some(text!("linux.shell.terminalwaitinglegacy")),
            terminal_detail_reason: Some(text!("linux.window.terminalwaitinglegacy")),
            terminal_can_retry: false,
            browsers: StateWord::Off,
            browsers_reason: None,
            browsers_detail_reason: None,
            browsers_room_full: false,
            browsers_sub: None,
            obsidian: StateWord::Off,
            obsidian_attention: None,
            screenshots: StateWord::Off,
            screenshots_sub: None,
            folders: StateWord::Off,
            folders_sub: None,
            agent_sessions: AgentSessionsStatus::default(),
            claude_code: StateWord::Off,
            codex: StateWord::Off,
            claude_code_busy: false,
            codex_busy: false,
            claude_code_error: false,
            codex_error: false,
            intake: IntakeFile::Missing,
            pause: None,
            paired: true,
            fixture_mark: false,
            mark: None,
            offline: false,
            offline_waiting: None,
            connected_health: String::new(),
            connected_waiting: None,
            waiting_sources: Vec::new(),
            held_segments: Vec::new(),
            daemon_version: None,
            config_path: None,
            connection: None,
            last_reached: None,
            kept: KeptSize::default(),
            activity_source: true,
            activity_titles: true,
            activity_urls: true,
            activity_through_pause: false,
            activity_only: false,
            live_activity_only: false,
            exclude_apps: 0,
            exclude_titles: 0,
            draw_cursor: false,
            start_paused: false,
            segment_interval: 300,
            journal_notice_alerts: None,
            screen_lock_unseen: None,
        };

        // Terminal ReadyToSetUp surfaces detail reason (falling back to tile reason when absent).
        assert_eq!(
            page_reason(TileId::Terminal, StateWord::ReadyToSetUp, &view),
            (
                Some(text!("linux.window.terminalwaitinglegacy").to_owned()),
                None
            )
        );
        view.terminal_detail_reason = None;
        assert_eq!(
            page_reason(TileId::Terminal, StateWord::ReadyToSetUp, &view),
            (
                Some(text!("linux.shell.terminalwaitinglegacy").to_owned()),
                None
            )
        );

        // Screen NeedsAttention with audio unavailable + activity running shows activity-only note.
        let (screen_reason, screen_next) =
            page_reason(TileId::Screen, StateWord::NeedsAttention, &view);
        assert!(screen_reason.is_some());
        assert_eq!(
            screen_next.as_deref(),
            Some(text!("linux.shell.activitystillon"))
        );
    }

    #[test]
    fn discovery_offers_setup_only_without_a_pairing_or_pending_question() {
        use shell_model::discovery_model::DiscoveryPairingStatus::*;
        for (durable, pending, expected) in [
            ("confirmed", false, Some(Ready)),
            ("unpaired", false, Some(Unpaired)),
            ("unpaired", true, Some(MarkUnconfirmed)),
            ("confirmed", true, Some(MarkUnconfirmed)),
            ("held", false, Some(MarkUnconfirmed)),
            ("awaiting_confirmation", false, Some(MarkUnconfirmed)),
            ("unavailable", false, None),
            ("", false, None),
        ] {
            let snap = ServiceSnap {
                reading: ServiceReading::Answering,
                durable: durable.into(),
                pending,
                ..ServiceSnap::unread()
            };
            assert_eq!(
                discovery_input_from_snap(&snap, None).pairing_status,
                expected
            );
        }
    }

    #[test]
    fn visible_waiting_rows_use_only_reported_sources_and_deduplicate_them() {
        assert!(visible_waiting_rows(&[]).is_empty());

        // Activity stays with screen, but audio has its own destination.
        let rows = visible_waiting_rows(&[
            "screen".into(),
            "audio".into(),
            "activity".into(),
            "import".into(),
            "browsers".into(),
        ]);
        assert_eq!(
            rows,
            vec![
                WaitingSourceTarget::Tile(TileId::Audio),
                WaitingSourceTarget::Tile(TileId::Screen),
                WaitingSourceTarget::Tile(TileId::Browsers),
                WaitingSourceTarget::Tile(TileId::Import),
            ]
        );

        assert!(visible_waiting_rows(&["unknown-future-source".into()]).is_empty());
    }

    #[test]
    fn the_window_says_caught_up_only_when_the_service_has_seen_a_delivery() {
        for (field, delivered) in [
            ("", false),
            (r#","delivery_confirmed":false"#, false),
            (r#","delivery_confirmed":true"#, true),
        ] {
            let held = format!(
                r#"{{"v":1,"durable":"confirmed","owner":"running","health":"connected","capture":"idle","settings":{{"draw_cursor":true,"start_paused":false,"segment_interval":300}},"holds_uncounted":true{field}}}"#
            );
            assert!(
                apply_document(&held, None, None, None)
                    .unwrap()
                    .holds_uncounted
            );
            let document = format!(
                r#"{{"v":1,"durable":"confirmed","owner":"running","health":"connected","capture":"idle","settings":{{"draw_cursor":true,"start_paused":false,"segment_interval":300}}{field}}}"#
            );
            let snap = apply_document(&document, None, None, None).unwrap();
            assert_eq!(snap.delivery_confirmed, delivered, "{field}");
            assert_eq!(
                solstone_linux::window_control::decode_control_str(&document)
                    .unwrap()
                    .delivery_confirmed,
                delivered,
                "{field}"
            );
        }

        // Full ControlDocument -> ControlModel -> ServiceSnap -> Calm::of ->
        // import_status_surface_with_staged -> connected_status_presentation chain.
        let check = |holds_uncounted: bool,
                     has_refused: bool,
                     expected_mark: MarkKind,
                     expected_lead: &str,
                     expected_soft: Option<&str>| {
            let raw = format!(
                r#"{{"v":1,"durable":"confirmed","owner":"running","health":"connected","capture":"idle","settings":{{"draw_cursor":true,"start_paused":false,"segment_interval":300}},"delivery_confirmed":true,"holds_uncounted":{holds_uncounted},"has_refused":{has_refused}}}"#
            );
            let model = solstone_linux::window_control::decode_control_str(&raw).unwrap();
            assert_eq!(model.holds_uncounted, holds_uncounted);
            assert_eq!(model.has_refused, has_refused);
            let snap = apply_document(&raw, None, None, None).unwrap();
            assert_eq!(snap.holds_uncounted, holds_uncounted);
            assert_eq!(snap.has_refused, has_refused);
            let surface = shell_model::import_status_surface_with_staged(
                None,
                &[],
                shell_model::Calm::of(
                    snap.delivery_confirmed,
                    snap.holds_uncounted,
                    snap.has_refused,
                ),
            );
            let pres = connected_status_presentation(&snap.health, Some(0), &surface);
            assert_eq!(pres.pill_mark, expected_mark);
            assert_eq!(pres.lead_text, expected_lead);
            assert_eq!(pres.soft.as_deref(), expected_soft);
        };

        check(
            false,
            false,
            MarkKind::Good,
            text!("linux.window.allcaughtup"),
            Some(text!("linux.window.everythinginyourjournal")),
        );
        check(
            false,
            true,
            MarkKind::Good,
            text!("linux.window.connected"),
            Some(text!("linux.window.nothingwaitingtosync")),
        );
        check(
            true,
            true,
            MarkKind::Ring,
            text!("linux.window.connected"),
            None,
        );
    }

    #[test]
    fn the_pill_and_the_page_read_the_journal_the_same_way() {
        let calm =
            shell_model::import_status_surface_with_staged(None, &[], shell_model::Calm::CaughtUp);
        for health in [
            "re-pair-required",
            "unsafe-link-state",
            "token-persistence-failed",
            "pairing-required",
            "update-required",
            "connecting",
            "listener-ready",
            "not-reported",
        ] {
            let page = crate::copy_map::map_journal_health(
                &solstone_linux::window_control::decode_control_str(&format!(
                    r#"{{"v":1,"durable":"confirmed","owner":"running","health":"{health}","capture":"idle","settings":{{"draw_cursor":true,"start_paused":false,"segment_interval":300}}}}"#
                ))
                .unwrap(),
            );
            let pill = connected_status_presentation(health, Some(2), &calm);
            if crate::copy_map::let_go(health) {
                assert_eq!(
                    pill.pill_label,
                    shell_model::count_line("linux.pill.refusedwaitingcount", 2)
                );
                assert_eq!(
                    Some(pill.lead_text.as_str()),
                    page.status.map(|key| key.as_str())
                );
                let none_waiting = connected_status_presentation(health, Some(0), &calm);
                assert_eq!(
                    Some(none_waiting.pill_label.as_str()),
                    page.status.map(|key| key.as_str())
                );
            } else {
                assert_eq!(
                    Some(pill.pill_label.as_str()),
                    page.status.map(|key| key.as_str())
                );
            }
            assert_eq!(pill.pill_mark, MarkKind::Ring, "{health} is never green");
            assert_ne!(pill.lead_text, calm.lead, "{health}");
        }
    }

    #[test]
    fn connected_status_presentation_distinguishes_syncing_linger_waiting_and_unconfirmed() {
        let calm_import =
            shell_model::import_status_surface_with_staged(None, &[], shell_model::Calm::CaughtUp);
        let held = connected_status_presentation("journal-mark-held", Some(3), &calm_import);
        assert_eq!(held.lead_text, solstone_linux::copy::pairing_held());
        assert_eq!(held.lead_text, connection_words("journal-mark-held"));
        assert_eq!(held.pill_label, text!("linux.copy.confirmyourjournalsmark"));
        let syncing = connected_status_presentation("syncing", Some(3), &calm_import);
        assert_eq!(syncing.pill_mark, MarkKind::Syncing);
        assert!(syncing.pill_label.contains('3'));
        assert_eq!(syncing.lead_count.as_deref(), Some("3"));
        assert!(syncing.lead_syncing);

        let linger = connected_status_presentation("syncing", Some(0), &calm_import);
        assert_eq!(linger.pill_mark, MarkKind::Syncing);
        assert!(!linger.pill_label.contains('0'));
        assert_eq!(linger.lead_count, None);
        assert!(linger.lead_syncing);

        let waiting = connected_status_presentation("waiting", Some(4), &calm_import);
        assert_eq!(waiting.pill_mark, MarkKind::Ring);
        assert!(waiting.pill_label.contains('4'));
        assert_eq!(waiting.lead_count.as_deref(), Some("4"));
        assert!(!waiting.lead_syncing);

        let unconfirmed = connected_status_presentation("waiting", None, &calm_import);
        assert_eq!(unconfirmed.pill_mark, MarkKind::Ring);
        assert!(!unconfirmed.pill_label.contains('0'));
        assert_eq!(unconfirmed.lead_count, None);
        assert!(!unconfirmed.lead_syncing);
    }

    #[test]
    fn import_attention_row_suppresses_while_sending_or_waiting() {
        assert!(!should_suppress_import_status_row(None));
        let mut doc = solstone_linux::import::ImportDocument::default();
        assert!(!should_suppress_import_status_row(Some(&doc)));
        doc.sending = true;
        assert!(should_suppress_import_status_row(Some(&doc)));
        doc.sending = false;
        doc.waiting = 1;
        assert!(should_suppress_import_status_row(Some(&doc)));
    }

    #[test]
    fn technical_details_model_guards_confirmation_removal_and_errors() {
        let mut model = TechnicalDetailsModel::default();
        let item = solstone_linux::sync::HeldSegmentDocument {
            segment_key: "20261214/archon/120000_300".into(),
            day: "20261214".into(),
            source: "screen".into(),
            kind: "refused".into(),
            reason_code: Some("payload_too_large".into()),
            bytes: 4096,
        };
        model.sync_items(vec![item.clone()]);
        // Cannot begin remove without explicit confirmation first.
        assert!(!model.begin_remove(item.segment_key.clone()));
        model.begin_confirm(item.segment_key.clone());
        assert_eq!(
            model.confirming_key.as_deref(),
            Some(item.segment_key.as_str())
        );
        assert!(model.begin_remove(item.segment_key.clone()));
        // Failure surfaces error while retaining item for retry/cancel.
        model.finish_remove(&item.segment_key, false, Some("busy".into()));
        assert_eq!(model.error.as_deref(), Some("busy"));
        assert_eq!(model.items.len(), 1);
        // Confirmed removal succeeding removes item and clears confirmation/error.
        assert!(model.begin_remove(item.segment_key.clone()));
        model.finish_remove(&item.segment_key, true, None);
        assert!(model.items.is_empty());
        assert!(model.confirming_key.is_none());
        assert!(model.error.is_none());
    }

    #[test]
    fn held_segment_and_browser_discard_labels_distinguish_deletion_from_import_remove() {
        let locale = solstone_i18n::locale();
        assert_eq!(
            held_segment_button_label(false),
            solstone_i18n::render(locale, "linux.technical.delete", &[])
        );
        assert_eq!(
            held_segment_button_label(true),
            solstone_i18n::render(locale, "linux.technical.removing", &[])
        );
        assert_eq!(
            held_segment_note_label(),
            solstone_i18n::render(locale, "linux.technical.heldnote", &[])
        );
        assert_eq!(
            held_segment_confirm_label(),
            solstone_i18n::render(locale, "linux.technical.removeconfirm", &[])
        );
        assert_eq!(
            held_segment_delete_failed_label(),
            solstone_i18n::render(locale, "linux.technical.removefailed", &[])
        );
        assert_eq!(
            browser_discard_confirm_label(),
            solstone_i18n::render(locale, "linux.window.browserdiscardconfirm", &[])
        );
        assert_eq!(
            crate::import_page::import_remove_action_label(),
            solstone_i18n::render(locale, "linux.window.remove", &[])
        );
        assert_ne!(
            held_segment_button_label(false),
            crate::import_page::import_remove_action_label()
        );

        for loc in ["en-US", "id", "de"] {
            let del = solstone_i18n::render(loc, "linux.technical.delete", &[]);
            let rem = solstone_i18n::render(loc, "linux.window.remove", &[]);
            assert!(
                !del.is_empty() && !rem.is_empty() && del != rem,
                "{loc}: {del} vs {rem}"
            );
        }
    }

    #[test]
    fn mark_classes_match_enforces_exact_class_set_for_every_kind() {
        let all_kinds = [
            MarkKind::Dot,
            MarkKind::Syncing,
            MarkKind::Good,
            MarkKind::Arrived,
            MarkKind::OtherDevice,
            MarkKind::Review,
            MarkKind::Expired,
            MarkKind::Ring,
            MarkKind::Diamond,
            MarkKind::Bars,
        ];
        for current in all_kinds {
            let current_classes = mark_kind_classes(current);
            for target in all_kinds {
                assert_eq!(
                    mark_classes_match(|c| current_classes.contains(&c), target),
                    current == target,
                    "current={current:?} target={target:?}"
                );
            }
        }
        // Fresh classless mark_widget() must NOT match Ring (or any kind).
        for target in all_kinds {
            assert!(!mark_classes_match(|_| false, target));
        }
        // Stray extra class alongside target class must NOT match.
        let stray = ["sol-mark-good", "sol-mark-pulse"];
        assert!(!mark_classes_match(|c| stray.contains(&c), MarkKind::Good));
    }

    #[test]
    fn glyph_surface_cache_reuses_and_invalidates_without_stale_fallback() {
        let mut cache = GlyphSurfaceCache::new();
        let mut calls = 0usize;
        let first = cache
            .get_or_rasterize(false, 24, |dark, px| {
                calls += 1;
                raster_glyph(GLYPH_DEVICE, dark, px)
            })
            .expect("initial raster");
        assert_eq!(calls, 1);
        assert_eq!(first.width(), 24);
        assert_eq!(first.height(), 24);

        // Cache hit: same (dark, px) skips raster closure.
        let hit = cache
            .get_or_rasterize(false, 24, |_, _| {
                calls += 1;
                None
            })
            .expect("cached surface");
        assert_eq!(calls, 1);
        assert_eq!(hit.width(), 24);

        // Theme flip invalidates and re-rasters.
        let dark_surface = cache
            .get_or_rasterize(true, 24, |dark, px| {
                calls += 1;
                raster_glyph(GLYPH_DEVICE, dark, px)
            })
            .expect("dark raster");
        assert_eq!(calls, 2);
        assert_eq!(dark_surface.width(), 24);

        // Size change invalidates and re-rasters.
        let resized = cache
            .get_or_rasterize(true, 18, |dark, px| {
                calls += 1;
                raster_glyph(GLYPH_DEVICE, dark, px)
            })
            .expect("resized raster");
        assert_eq!(calls, 3);
        assert_eq!(resized.width(), 18);

        // Failed raster on miss must return None and clear stale surface.
        let failed = cache.get_or_rasterize(false, 18, |_, _| {
            calls += 1;
            None
        });
        assert!(failed.is_none());
        assert_eq!(calls, 4);

        // Subsequent request for old (true, 18) must NOT serve the cleared stale surface.
        let repopulated = cache
            .get_or_rasterize(true, 18, |dark, px| {
                calls += 1;
                raster_glyph(GLYPH_DEVICE, dark, px)
            })
            .expect("repopulated raster");
        assert_eq!(calls, 5);
        assert_eq!(repopulated.width(), 18);
    }

    #[test]
    fn should_measure_kept_skips_paired_and_throttles_unpaired() {
        let t0 = Instant::now();
        // Paired ("confirmed") and "held" hide ui.kept_row and never walk captures/.
        assert!(!should_measure_kept("confirmed", None, false, None, t0));
        assert!(!should_measure_kept("held", None, false, None, t0));

        // Initial unpaired poll measures immediately.
        assert!(should_measure_kept("unpaired", None, false, None, t0));
        // Unpaired within 10 s skips measurement.
        assert!(!should_measure_kept(
            "unpaired",
            Some("unpaired"),
            true,
            Some(t0),
            t0 + Duration::from_secs(9),
        ));
        // At 10 s elapsed, unpaired re-measures.
        assert!(should_measure_kept(
            "unpaired",
            Some("unpaired"),
            true,
            Some(t0),
            t0 + Duration::from_secs(10),
        ));
        // Reconnect (!prev_answering) re-measures immediately.
        assert!(should_measure_kept(
            "unpaired",
            None,
            false,
            Some(t0),
            t0 + Duration::from_secs(2),
        ));
        // Durable transition ("confirmed" -> "unpaired") re-measures immediately.
        assert!(should_measure_kept(
            "unpaired",
            Some("confirmed"),
            true,
            Some(t0),
            t0 + Duration::from_secs(2),
        ));
    }

    #[test]
    fn visibility_gate_wakes_only_on_rising_edge_and_allows_startup_poll() {
        assert!(!should_emit_visibility_wake(false, false));
        assert!(should_emit_visibility_wake(false, true));
        assert!(!should_emit_visibility_wake(true, true));
        assert!(!should_emit_visibility_wake(true, false));

        assert!(should_poll_now(true, false));
        assert!(should_poll_now(true, true));
        assert!(!should_poll_now(false, false));
        assert!(should_poll_now(false, true));
    }

    #[test]
    fn optional_batch_reply_short_circuits_on_broken_transport_and_tolerates_unknown_method() {
        assert_eq!(
            classify_optional_batch_reply(Ok("ok".into())),
            OptionalBatchStep::Value(Some("ok".into()))
        );
        assert_eq!(
            classify_optional_batch_reply(Err(ControlClientError::UnknownMethod)),
            OptionalBatchStep::Value(None)
        );
        assert_eq!(
            classify_optional_batch_reply(Err(ControlClientError::Timeout)),
            OptionalBatchStep::TimedOut
        );
        assert_eq!(
            classify_optional_batch_reply(Err(ControlClientError::Transport("closed".into()))),
            OptionalBatchStep::Abort(ControlClientError::Transport("closed".into()))
        );
        assert_eq!(
            classify_optional_batch_reply(Err(ControlClientError::NoOwner)),
            OptionalBatchStep::Abort(ControlClientError::NoOwner)
        );
    }

    #[test]
    fn collect_verified_batch_preserves_live_owner_on_timeout_unknown_method_and_invalid_json() {
        struct FakeBatch {
            calls: RefCell<Vec<&'static str>>,
            control: Result<String, ControlClientError>,
            obsidian: Result<String, ControlClientError>,
            offer: Result<String, ControlClientError>,
            screenshots: Result<String, ControlClientError>,
            folders: Result<String, ControlClientError>,
            known_vaults: Result<String, ControlClientError>,
            imports: Result<String, ControlClientError>,
            discovery: Result<String, ControlClientError>,
            takeout: Result<String, ControlClientError>,
            sessions: Result<String, ControlClientError>,
        }

        impl FakeBatch {
            fn ok_control(durable: &str) -> Self {
                Self {
                    calls: RefCell::new(Vec::new()),
                    control: Ok(format!(
                        r#"{{"v":1,"durable":"{durable}","owner":"running","health":"connected","capture":"recording","settings":{{"draw_cursor":true,"start_paused":false,"segment_interval":300}},"saved_available":true}}"#
                    )),
                    obsidian: Err(ControlClientError::UnknownMethod),
                    offer: Err(ControlClientError::UnknownMethod),
                    screenshots: Err(ControlClientError::UnknownMethod),
                    folders: Err(ControlClientError::UnknownMethod),
                    known_vaults: Err(ControlClientError::UnknownMethod),
                    imports: Err(ControlClientError::UnknownMethod),
                    discovery: Err(ControlClientError::UnknownMethod),
                    takeout: Err(ControlClientError::UnknownMethod),
                    sessions: Err(ControlClientError::UnknownMethod),
                }
            }
        }

        impl ServiceBatchRpc for FakeBatch {
            async fn get_control_state(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("control");
                self.control.clone()
            }
            async fn obsidian_state(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("obsidian");
                self.obsidian.clone()
            }
            async fn local_journal_offer(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("offer");
                self.offer.clone()
            }
            async fn screenshots_state(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("screenshots");
                self.screenshots.clone()
            }
            async fn folders_state(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("folders");
                self.folders.clone()
            }
            async fn known_vaults(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("known_vaults");
                self.known_vaults.clone()
            }
            async fn import_state(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("imports");
                self.imports.clone()
            }
            async fn import_discovery_state(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("discovery");
                self.discovery.clone()
            }
            async fn takeout_photos_state(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("takeout");
                self.takeout.clone()
            }
            async fn agent_sessions_status(&self) -> Result<String, ControlClientError> {
                self.calls.borrow_mut().push("sessions");
                self.sessions.clone()
            }
        }

        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();

        // 1. GetControlState Timeout stays Ok(VerifiedBatchReply) so with_verified_owner runs
        //    closing get_owner() and returns OwnerLive; zero optional RPCs invoked.
        let mut timeout_control = FakeBatch::ok_control("confirmed");
        timeout_control.control = Err(ControlClientError::Timeout);
        let res = rt
            .block_on(collect_verified_batch(&timeout_control))
            .expect("GetControlState Timeout must not abort verified-owner batch");
        assert_eq!(res.control_reply, Err(ControlClientError::Timeout));
        assert!(matches!(res.snap, Err(ControlClientError::Timeout)));
        assert_eq!(*timeout_control.calls.borrow(), vec!["control"]);

        // 2. Optional RPC Timeout (folders_state) short-circuits remaining optional calls and
        //    stays Ok(VerifiedBatchReply) preserving live control_reply.
        let mut timeout_folders = FakeBatch::ok_control("confirmed");
        timeout_folders.folders = Err(ControlClientError::Timeout);
        let res = rt
            .block_on(collect_verified_batch(&timeout_folders))
            .expect("optional RPC Timeout must not turn a live daemon into OwnerAbsent");
        assert!(res.control_reply.is_ok());
        assert!(matches!(res.snap, Err(ControlClientError::Timeout)));
        assert_eq!(
            *timeout_folders.calls.borrow(),
            vec!["control", "obsidian", "screenshots", "folders"]
        );

        // 3. UnknownMethod stays Ok(VerifiedBatchReply) with UnknownMethod for older_daemon.
        let mut unknown = FakeBatch::ok_control("confirmed");
        unknown.control = Err(ControlClientError::UnknownMethod);
        let res = rt
            .block_on(collect_verified_batch(&unknown))
            .expect("UnknownMethod must preserve live owner");
        assert_eq!(res.control_reply, Err(ControlClientError::UnknownMethod));
        assert!(matches!(res.snap, Err(ControlClientError::UnknownMethod)));

        // 4. Invalid JSON stays Ok(VerifiedBatchReply) preserving live owner.
        let mut bad_json = FakeBatch::ok_control("confirmed");
        bad_json.control = Ok("{not valid json".into());
        let res = rt
            .block_on(collect_verified_batch(&bad_json))
            .expect("invalid JSON must preserve live owner");
        assert_eq!(res.control_reply.as_deref(), Ok("{not valid json"));
        assert!(matches!(res.snap, Err(ControlClientError::Call(_))));

        // 5. Transport error aborts with_verified_owner so fetch_service returns OwnerAbsent.
        let mut broken = FakeBatch::ok_control("confirmed");
        broken.control = Err(ControlClientError::Transport("broken pipe".into()));
        assert_eq!(
            rt.block_on(collect_verified_batch(&broken)).err(),
            Some(ControlClientError::Transport("broken pipe".into()))
        );
        let mut broken_opt = FakeBatch::ok_control("confirmed");
        broken_opt.folders = Err(ControlClientError::LostOwner);
        assert_eq!(
            rt.block_on(collect_verified_batch(&broken_opt)).err(),
            Some(ControlClientError::LostOwner)
        );
    }

    #[test]
    fn waiting_sources_map_claude_code_and_codex_and_facts_do_not_fabricate_rows() {
        let targets = visible_waiting_rows(&["codex".into(), "claude_code".into(), "codex".into()]);
        assert_eq!(
            targets,
            vec![
                WaitingSourceTarget::Tile(TileId::ClaudeCode),
                WaitingSourceTarget::Tile(TileId::Codex),
            ]
        );
        assert_eq!(
            facts_for(TileId::ClaudeCode, &IntakeFile::Missing),
            (None, None)
        );
        assert_eq!(facts_for(TileId::Codex, &IntakeFile::Missing), (None, None));
        assert_eq!(
            page_facts(TileId::ClaudeCode, &IntakeFile::Missing),
            (None, None)
        );
        assert_eq!(
            page_facts(TileId::Codex, &IntakeFile::Missing),
            (None, None)
        );
    }

    #[test]
    fn start_controller_handles_autostart_timeout_reentry_and_unavailable() {
        use solstone_linux::service::WindowStart;

        let mut ctl = StartUi::new();
        // Unavailable never masks as starting and never silently auto-starts.
        assert_eq!(
            ctl.request_auto_start(ServiceReading::Unavailable),
            StartTrigger::None
        );
        assert_eq!(
            ctl.snapshot(ServiceReading::Unavailable).phase,
            ServiceStartPhase::Unavailable
        );

        // Requesting auto-start during Checking arms; observing Unavailable disarms cleanly.
        assert_eq!(
            ctl.request_auto_start(ServiceReading::Checking),
            StartTrigger::None
        );
        assert_eq!(
            ctl.snapshot(ServiceReading::Checking).phase,
            ServiceStartPhase::Starting
        );
        assert_eq!(
            ctl.on_reading(ServiceReading::Unavailable, None),
            StartTrigger::None
        );
        assert!(!ctl.auto_start_armed);
        assert_eq!(
            ctl.snapshot(ServiceReading::Unavailable).phase,
            ServiceStartPhase::Unavailable
        );

        // Requesting auto-start during Checking then observing Stopped triggers start once.
        assert_eq!(
            ctl.request_auto_start(ServiceReading::Checking),
            StartTrigger::None
        );
        let trigger = ctl.on_reading(ServiceReading::Stopped, Some(ServicePresence::Inactive));
        let StartTrigger::SpawnStart { generation: gen1 } = trigger else {
            panic!("expected SpawnStart on Stopped after armed Checking");
        };
        assert_eq!(
            ctl.snapshot(ServiceReading::Stopped).phase,
            ServiceStartPhase::Starting
        );
        // Re-entry while Starting is idempotent.
        assert_eq!(
            ctl.request_auto_start(ServiceReading::Stopped),
            StartTrigger::None
        );
        assert_eq!(
            ctl.request_retry(ServiceReading::Stopped),
            StartTrigger::None
        );

        // Command returns Started with diagnostic output, then 35s timeout fires -> Failed with detail.
        assert!(!ctl.on_start_command_finished(gen1, WindowStart::Started, "unit starting"));
        assert!(ctl.on_timeout(gen1));
        assert_eq!(
            ctl.snapshot(ServiceReading::Stopped),
            ServiceStartSnapshot {
                phase: ServiceStartPhase::Failed,
                detail: "unit starting".into(),
            }
        );

        // Explicit retry starts gen2; stale gen1 timeout is ignored.
        let StartTrigger::SpawnStart { generation: gen2 } =
            ctl.request_retry(ServiceReading::Stopped)
        else {
            panic!("expected SpawnStart on retry from Failed");
        };
        assert_ne!(gen1, gen2);
        assert!(!ctl.on_timeout(gen1));
        assert_eq!(ctl.flight, StartFlight::Starting);

        let post = ctl.on_reading(ServiceReading::Answering, Some(ServicePresence::Active));
        assert_eq!(post, StartTrigger::None);
        assert_eq!(ctl.flight, StartFlight::Idle);
    }

    fn run<T>(future: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(async { tokio::time::timeout(Duration::from_secs(5), future).await })
            .expect("a switch write never got its turn")
    }

    #[test]
    fn an_off_waits_for_an_on_already_sent_for_the_same_switch() {
        let turns = SwitchTurns::default();
        let (events, sent) = (RefCell::new(Vec::new()), tokio::sync::Notify::new());
        run(async {
            tokio::join!(
                save_switch_in_turn(&turns, OwnerSwitch::Audio, true, || async {
                    events.borrow_mut().push("on sent");
                    sent.notify_one();
                    tokio::task::yield_now().await;
                    events.borrow_mut().push("on answered");
                    SwitchSaveOutcome::SavedForStart
                }),
                async {
                    sent.notified().await;
                    save_switch_in_turn(&turns, OwnerSwitch::Audio, false, || async {
                        events.borrow_mut().push("off sent");
                        SwitchSaveOutcome::AppliedViaDbus
                    })
                    .await;
                }
            );
        });
        assert_eq!(events.take(), ["on sent", "on answered", "off sent"]);
    }

    #[test]
    fn only_a_saved_on_starts_the_app() {
        let turns = SwitchTurns::default();
        for on in [true, false] {
            for outcome in [
                SwitchSaveOutcome::SavedForStart,
                SwitchSaveOutcome::AppliedViaDbus,
                SwitchSaveOutcome::Failed,
            ] {
                let (_, start) = run(save_switch_in_turn(
                    &turns,
                    OwnerSwitch::Screen,
                    on,
                    || async { outcome },
                ));
                assert_eq!(start, on && outcome == SwitchSaveOutcome::SavedForStart);
            }
        }
    }

    #[test]
    fn held_items_are_named_for_their_source() {
        for (slug, label) in [
            ("screen", text!("linux.window.screen")),
            ("audio", text!("linux.copy.audio")),
            ("activity", text!("linux.window.screen")),
            ("terminal", text!("linux.window.terminal")),
            ("browsers", text!("linux.window.browsers")),
        ] {
            assert_eq!(held_source_label(slug), label);
        }
    }

    #[test]
    fn only_an_explicit_saved_alert_choice_confirms_a_read_or_write() {
        let mut raw = serde_json::json!({
            "v": 1, "durable": "unpaired", "owner": "live", "health": "connected",
            "capture": "idle", "saved_available": true,
            "settings": {"draw_cursor": true, "start_paused": false, "segment_interval": 300}
        });
        let check = |raw: &serde_json::Value, expected| {
            let reply = raw.to_string();
            let snap = apply_document(&reply, None, None, None).unwrap();
            assert_eq!(snap.reading, ServiceReading::Answering);
            assert_eq!(snap.journal_notice_alerts, expected);
            assert_eq!(confirmed_notice_save(&reply), expected);
        };
        // An older service has no alert field, even when the other settings are available.
        check(&raw, None);
        for enabled in [true, false] {
            raw["settings"]["journal_notice_alerts"] = enabled.into();
            check(&raw, Some(enabled));
            raw["saved_available"] = false.into();
            check(&raw, None);
            raw["saved_available"] = true.into();
        }
        raw["v"] = 2.into();
        check(&raw, None);
        raw["v"] = 1.into();
        raw["fault"] = "invalid-setting".into();
        assert_eq!(confirmed_notice_save(&raw.to_string()), None);
        assert_eq!(confirmed_notice_save("{}"), None);
    }

    #[test]
    fn late_alert_saves_cannot_replace_another_or_withdrawn_reading() {
        let mut snap = ServiceSnap::unread();
        snap.reading = ServiceReading::Answering;
        snap.bus_owner = Some(":1.2".into());
        snap.journal_notice_alerts = Some(true);
        snap.confirm_alerts(":1.1", false);
        assert_eq!(snap.journal_notice_alerts, Some(true));
        snap.confirm_alerts(":1.2", false);
        assert_eq!(snap.journal_notice_alerts, Some(false));
        snap.journal_notice_alerts = None;
        snap.confirm_alerts(":1.2", true);
        assert_eq!(snap.journal_notice_alerts, None);
        snap.withdraw(None);
        snap.confirm_alerts(":1.2", true);
        assert_eq!(snap.journal_notice_alerts, None);
    }

    #[test]
    fn throttled_kept_measurements_retain_partial_sizes_even_with_no_bytes() {
        let mut prev = ServiceSnap::unread();
        prev.reading = ServiceReading::Answering;
        prev.durable = "unpaired".into();
        for bytes in [0, 1, 4096] {
            prev.kept = KeptSize {
                bytes,
                partial: true,
            };
            let mut next = prev.clone();
            next.kept = KeptSize::default();
            KEPT_LAST_MEASURED.with(|cell| cell.set(Some(Instant::now())));
            run(resolve_kept_for_snap(&mut next, &prev));
            KEPT_LAST_MEASURED.with(|cell| cell.set(None));
            assert_eq!(next.kept, prev.kept);
            assert!(next.kept.visible());
            assert_ne!(next.kept.label(), format_kept(bytes));
        }
        assert!(!KeptSize::default().visible());
    }

    #[test]
    #[ignore = "needs an unprivileged filesystem and 10,001 directory entries"]
    fn kept_walk_distinguishes_missing_denied_and_capped_directories() {
        use std::fs;
        use std::os::unix::fs::{PermissionsExt, symlink};
        let base = std::env::temp_dir().join(format!("kept-walk-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let root = base.join("captures");
        assert_eq!(measure_kept_in(&root), KeptSize::default());
        fs::create_dir(&root).unwrap();
        let locked = root.join("locked");
        fs::create_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(
            fs::read_dir(&locked).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert_eq!(
            measure_kept_in(&locked),
            KeptSize {
                bytes: 0,
                partial: true
            }
        );
        assert_eq!(
            measure_kept_in(&root),
            KeptSize {
                bytes: 0,
                partial: true
            }
        );
        let byte = root.join("byte");
        fs::write(&byte, b"x").unwrap();
        assert_eq!(
            measure_kept_in(&root),
            KeptSize {
                bytes: 1,
                partial: true
            }
        );
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
        symlink(&byte, root.join("link")).unwrap();
        symlink(&root, root.join("loop")).unwrap();
        assert_eq!(
            measure_kept_in(&root),
            KeptSize {
                bytes: 1,
                partial: false
            }
        );
        for i in 4..KEPT_WALK_CAP {
            fs::hard_link(&byte, root.join(i.to_string())).unwrap();
        }
        let bytes = u64::from(KEPT_WALK_CAP) - 3;
        assert_eq!(
            measure_kept_in(&root),
            KeptSize {
                bytes,
                partial: false
            }
        );
        fs::hard_link(&byte, root.join("extra")).unwrap();
        let capped = measure_kept_in(&root);
        assert!(capped.partial);
        assert!((bytes..=bytes + 1).contains(&capped.bytes));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn measure_kept_counts_only_captures_dir_not_state_dir() {
        let base = std::env::temp_dir().join(format!(
            "solstone-kept-only-captures-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let config = config::Config {
            base_dir: base.clone(),
            config_dir: base.join("config"),
            ..config::Config::default()
        };
        config.ensure_dirs().unwrap();
        // Metadata in state_dir must never count as kept captures.
        std::fs::write(config.state_dir().join("welcome-dismissed"), b"").unwrap();
        std::fs::write(
            config.state_dir().join("source-intake.json"),
            vec![b'x'; 2048],
        )
        .unwrap();
        assert_eq!(measure_kept_for_config(&config), KeptSize::default());

        std::fs::write(config.captures_dir().join("seg.bin"), vec![b'a'; 4096]).unwrap();
        assert_eq!(
            measure_kept_for_config(&config),
            KeptSize {
                bytes: 4096,
                partial: false
            }
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn authoritative_unpaired_gate_rejects_paired_stopped_and_unavailable() {
        let idle = ServiceStartSnapshot {
            phase: ServiceStartPhase::Idle,
            detail: String::new(),
        };
        let starting = ServiceStartSnapshot {
            phase: ServiceStartPhase::Starting,
            detail: String::new(),
        };
        let unavailable_start = ServiceStartSnapshot {
            phase: ServiceStartPhase::Unavailable,
            detail: String::new(),
        };

        // Answering + unpaired + !pending -> authoritatively unpaired.
        let mut snap = ServiceSnap::unread();
        snap.reading = ServiceReading::Answering;
        snap.durable = "unpaired".into();
        assert!(is_authoritatively_unpaired(&snap, &idle, true));
        assert!(is_authoritatively_unpaired(&snap, &idle, false));

        // Answering + durable == "unavailable" -> NEVER treated as unpaired.
        snap.durable = "unavailable".into();
        assert!(!is_authoritatively_unpaired(&snap, &idle, false));

        // Answering + confirmed -> NOT unpaired.
        snap.durable = "confirmed".into();
        assert!(!is_authoritatively_unpaired(&snap, &idle, false));

        // Pending mark confirmation -> NOT unpaired.
        snap.durable = "unpaired".into();
        snap.pending = true;
        assert!(!is_authoritatively_unpaired(&snap, &idle, false));

        // Stopped with no persisted pairing -> authoritatively unpaired; with persisted
        // pairing (paired-but-stopped install) -> NEVER leaks unpaired setup!
        let mut stopped = ServiceSnap::unread();
        stopped.reading = ServiceReading::Stopped;
        assert!(is_authoritatively_unpaired(&stopped, &idle, false));
        assert!(!is_authoritatively_unpaired(&stopped, &idle, true));

        // Checking while Starting with no persisted pairing -> unpaired; Idle or paired -> false.
        let mut checking = ServiceSnap::unread();
        checking.reading = ServiceReading::Checking;
        assert!(is_authoritatively_unpaired(&checking, &starting, false));
        assert!(!is_authoritatively_unpaired(&checking, &starting, true));
        assert!(!is_authoritatively_unpaired(&checking, &idle, false));

        // ServiceReading::Unavailable -> NEVER masked as unpaired when Idle/Unavailable/Failed,
        // and only stays unpaired during an active Starting boot when no pairing is persisted.
        let mut unavailable = ServiceSnap::unread();
        unavailable.reading = ServiceReading::Unavailable;
        assert!(!is_authoritatively_unpaired(
            &unavailable,
            &unavailable_start,
            false
        ));
        assert!(!is_authoritatively_unpaired(&unavailable, &idle, false));
        let failed = ServiceStartSnapshot {
            phase: ServiceStartPhase::Failed,
            detail: "unit failed".into(),
        };
        assert!(!is_authoritatively_unpaired(&unavailable, &failed, false));
        assert!(is_authoritatively_unpaired(&unavailable, &starting, false));
        assert!(!is_authoritatively_unpaired(&unavailable, &starting, true));
    }

    fn blank_view() -> View {
        View {
            service: ServiceReading::Answering,
            screen_on: false,
            audio_on: false,
            audio: StateWord::Off,
            terminal_on: false,
            screen: StateWord::Off,
            screen_sub: ScreenSub::None,
            screen_start: None,
            screen_retry_seq: 0,
            audio_available: false,
            activity_running: false,
            terminal: StateWord::Off,
            terminal_visible: false,
            terminal_reason: None,
            terminal_detail_reason: None,
            terminal_can_retry: false,
            browsers: StateWord::ReadyToSetUp,
            browsers_reason: None,
            browsers_detail_reason: None,
            browsers_room_full: false,
            browsers_sub: None,
            obsidian: StateWord::Off,
            obsidian_attention: None,
            screenshots: StateWord::ReadyToSetUp,
            screenshots_sub: None,
            folders: StateWord::ReadyToSetUp,
            folders_sub: None,
            agent_sessions: AgentSessionsStatus::default(),
            claude_code: StateWord::Off,
            codex: StateWord::Off,
            claude_code_busy: false,
            codex_busy: false,
            claude_code_error: false,
            codex_error: false,
            intake: IntakeFile::Missing,
            pause: None,
            paired: false,
            fixture_mark: false,
            mark: None,
            offline: false,
            offline_waiting: None,
            connected_health: String::new(),
            connected_waiting: None,
            waiting_sources: Vec::new(),
            held_segments: Vec::new(),
            daemon_version: None,
            config_path: None,
            connection: None,
            last_reached: None,
            kept: KeptSize::default(),
            activity_source: true,
            activity_titles: true,
            activity_urls: true,
            activity_through_pause: false,
            activity_only: false,
            live_activity_only: false,
            exclude_apps: 0,
            exclude_titles: 0,
            draw_cursor: false,
            start_paused: false,
            segment_interval: 300,
            journal_notice_alerts: None,
            screen_lock_unseen: None,
        }
    }

    #[test]
    fn source_controls_and_status_follow_identity_in_any_order() {
        use StateWord::*;
        use TileId::*;
        let mut v = blank_view();
        v.audio_on = true;
        v.screen = Off;
        v.audio = Checking;
        v.terminal = Paused;
        v.terminal_reason = Some("term");
        v.browsers = ReadyToSetUp;
        v.browsers_reason = Some("browser");
        v.obsidian = NeedsAttention;
        v.obsidian_attention = Some(solstone_linux::obsidian::Attention::Storage);
        v.screenshots = On;
        v.screenshots_sub = Some("shots".into());
        v.folders = SettingUp;
        v.folders_sub = Some("files".into());
        v.claude_code = On;
        v.claude_code_busy = true;
        v.codex = SettingUp;
        v.agent_sessions.codex.pending = 3;
        let pending = shell_model::agent_session_waiting_label(3);
        for (id, word, sub, target) in [
            (Codex, SettingUp, pending.as_str(), None),
            (Folders, SettingUp, "files", None),
            (
                Audio,
                Checking,
                text!("linux.window.audioinputs"),
                Some(OwnerSwitch::Audio),
            ),
            (
                Obsidian,
                NeedsAttention,
                solstone_linux::copy::obsidian_attention_storage(),
                None,
            ),
            (Terminal, Paused, "term", Some(OwnerSwitch::Terminal)),
            (Screenshots, On, "shots", None),
            (ClaudeCode, On, text!("linux.agents.checking"), None),
            (
                Screen,
                Off,
                text!("linux.addmore.localscreendesc"),
                Some(OwnerSwitch::Screen),
            ),
            (Browsers, ReadyToSetUp, "browser", None),
        ] {
            assert_eq!(owner_switch(id), target, "{id:?}");
            assert_eq!(v.switch_on(id), target.map(|_| id == Audio));
            assert_eq!(v.source_word(id), word, "{id:?}");
            assert_eq!(v.tile_sub(id, false).as_deref(), Some(sub), "{id:?}");
        }
        assert_eq!(owner_switch(Import), None);
        assert_eq!(v.tile_sub(Import, false), None);
        v.service = ServiceReading::Unavailable;
        for id in HOME_TILES {
            assert_eq!(v.source_word(id), Unavailable);
            assert_eq!(v.tile_sub(id, false), None);
            assert_eq!(v.tile_sub(id, true).is_some(), matches!(id, Screen | Audio));
        }
    }

    #[test]
    fn source_counters_keep_each_rows_own_history() {
        use TileId::*;
        let counter = |total| source_intake::Counter {
            total,
            started: None,
            last: None,
        };
        let file = IntakeFile::Rows(Box::new(IntakeRows {
            screen: counter(1),
            audio: counter(2),
            terminal: counter(3),
            browsers: counter(4),
            obsidian: counter(5),
            screenshots: counter(6),
            folders: counter(7),
            imports: counter(8),
        }));
        for (id, total) in [
            (Import, 8),
            (Folders, 7),
            (Terminal, 3),
            (Obsidian, 5),
            (Screen, 1),
            (Screenshots, 6),
            (Audio, 2),
            (Browsers, 4),
        ] {
            assert_eq!(source_counter(id, &file).unwrap().total, total);
        }
        assert_eq!(facts_for(Import, &file), (None, None));
        for agent in [ClaudeCode, Codex] {
            assert!(source_counter(agent, &file).is_none());
        }
        assert_ne!(
            facts_for(Audio, &IntakeFile::Missing),
            facts_for(Audio, &IntakeFile::Refused)
        );
    }

    #[test]
    fn unpaired_pane_lead_and_pause_and_tile_subs_follow_normalization_rules() {
        // 0 memories waiting falls back to "on this device", never "0 memories waiting".
        assert_eq!(
            unpaired_lead_label(true, false, &welcome::Waiting::Count(0)),
            text!("linux.welcome.here")
        );
        assert!(unpaired_lead_label(true, false, &welcome::Waiting::Count(2)).contains('2'));
        assert_eq!(
            unpaired_lead_label(true, false, &welcome::Waiting::Unknown),
            text!("linux.welcome.local")
        );

        // Pause stays hidden when all 9 local sources are off, and shows if ANY single source is on.
        let view = blank_view();
        assert!(!any_local_source_active(&view));

        // Tile subs never use "turn it on any time.", and Screen/Audio show descriptions.
        assert_eq!(
            view.tile_sub(TileId::Screen, false).as_deref(),
            Some(text!("linux.addmore.localscreendesc"))
        );
        assert_eq!(
            view.tile_sub(TileId::Audio, false).as_deref(),
            Some(text!("linux.window.audioinputs"))
        );
        for sub in HOME_TILES
            .into_iter()
            .filter_map(|id| view.tile_sub(id, false))
        {
            assert_ne!(sub, text!("linux.window.offsub"));
        }

        // Turning on any single one of the 9 local sources activates pause eligibility.
        for toggle in 0..9 {
            let mut v = blank_view();
            match toggle {
                0 => v.screen_on = true,
                1 => v.audio_on = true,
                2 => v.terminal_on = true,
                3 => v.browsers = StateWord::On,
                4 => v.obsidian = StateWord::On,
                5 => v.screenshots = StateWord::On,
                6 => v.folders = StateWord::On,
                7 => v.agent_sessions.claude_code.enabled = true,
                8 => v.agent_sessions.codex.enabled = true,
                _ => unreachable!(),
            }
            assert!(any_local_source_active(&v), "source index {toggle}");
        }

        // Source intake includes Folders.
        let empty = solstone_linux::source_intake::Counter {
            total: 0,
            started: None,
            last: None,
        };
        let folder_intake = IntakeFile::Rows(Box::new(IntakeRows {
            audio: empty.clone(),
            screen: empty.clone(),
            terminal: empty.clone(),
            browsers: empty.clone(),
            obsidian: empty.clone(),
            screenshots: empty.clone(),
            folders: solstone_linux::source_intake::Counter {
                total: 2,
                started: None,
                last: None,
            },
            imports: empty,
        }));
        assert!(source_has_intake(TileId::Folders, &folder_intake));
        assert!(!source_has_intake(TileId::Audio, &folder_intake));
        assert!(intake_has_any_rows(&folder_intake));
        assert!(!intake_has_any_rows(&view.intake));
    }

    #[test]
    fn no_owner_presence_probe_throttle_reuses_and_invalidates_across_all_transitions() {
        let mut throttle = PresenceProbeThrottle::default();
        let t0 = Instant::now();

        // Entering NoOwner probes immediately.
        assert_eq!(throttle.cached_if_fresh(true, t0), None);
        assert_eq!(throttle.cached_if_fresh(false, t0), None);

        // Starting / auto_start_armed caches all 4 ServicePresence variants (including Uncertain) for 2 s.
        for presence in [
            ServicePresence::Absent,
            ServicePresence::Inactive,
            ServicePresence::Active,
            ServicePresence::Uncertain,
        ] {
            let probe_gen = throttle.generation();
            throttle.record_if_current(probe_gen, presence, t0);
            assert_eq!(
                throttle.cached_if_fresh(true, t0 + Duration::from_millis(250)),
                Some(presence)
            );
            assert_eq!(
                throttle.cached_if_fresh(true, t0 + Duration::from_millis(1999)),
                Some(presence)
            );
            assert_eq!(
                throttle.cached_if_fresh(true, t0 + Duration::from_secs(2)),
                None
            );
        }

        // Idle / Failed reuses cached presence across 10 s intervals.
        let probe_gen = throttle.generation();
        throttle.record_if_current(probe_gen, ServicePresence::Inactive, t0);
        assert_eq!(
            throttle.cached_if_fresh(false, t0 + Duration::from_millis(9999)),
            Some(ServicePresence::Inactive)
        );
        assert_eq!(
            throttle.cached_if_fresh(false, t0 + Duration::from_secs(10)),
            None
        );

        // Invalidation clears cache immediately AND rejects a stale mid-await completion.
        let mid_await_gen = throttle.generation();
        throttle.invalidate();
        assert_eq!(throttle.cached_if_fresh(false, t0), None);
        throttle.record_if_current(mid_await_gen, ServicePresence::Inactive, t0);
        assert_eq!(
            throttle.cached_if_fresh(false, t0),
            None,
            "mid-await probe must not overwrite an intervening invalidation (remap/SpawnStart/timeout/non-NoOwner)"
        );

        // systemd `activating` (ServicePresence::Active -> ServiceReading::Unavailable) during
        // StartFlight::Starting still preserves the unpaired gate.
        let mut ctl = StartUi::new();
        let _ = ctl.request_auto_start(ServiceReading::Stopped);
        assert_eq!(ctl.flight, StartFlight::Starting);
        let activating = ServiceReading::unanswered(Some(ServicePresence::Active));
        assert_eq!(activating, ServiceReading::Unavailable);
        let trigger = ctl.on_reading(activating, Some(ServicePresence::Active));
        assert_eq!(trigger, StartTrigger::None);
        assert_eq!(ctl.flight, StartFlight::Starting);
        let mut snap = ServiceSnap::unread();
        snap.withdraw(Some(ServicePresence::Active));
        assert!(is_authoritatively_unpaired(
            &snap,
            &ctl.snapshot(snap.reading),
            false
        ));
        assert!(!is_authoritatively_unpaired(
            &snap,
            &ctl.snapshot(snap.reading),
            true
        ));
    }

    #[test]
    fn home_partition_resolvers_match_disk_parity_and_prefer_live_snap_over_disk() {
        use solstone_linux::folders::{FolderMode, FolderSummary, FoldersDocument};
        use solstone_linux::obsidian::{ObsidianDocument, State as ObsidianState, Status};
        use solstone_linux::screenshots::{Mode as ShotMode, ScreenshotsDocument};

        let base = std::env::temp_dir().join(format!(
            "solstone-home-partition-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        struct RemoveDir(std::path::PathBuf);
        impl Drop for RemoveDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = RemoveDir(base.clone());
        let config = config::Config {
            base_dir: base.join("data"),
            config_dir: base.join("config"),
            ..config::Config::default()
        };
        std::fs::create_dir_all(config.base_dir.join("obsidian")).unwrap();
        std::fs::create_dir_all(config.state_dir().join("screenshots")).unwrap();
        std::fs::create_dir_all(config.state_dir().join("folders")).unwrap();

        // Seed disk with EVERY source configured = true AND vault chosen = true.
        std::fs::write(
            config.base_dir.join("obsidian").join("source.json"),
            r#"{"enabled":true,"vault_root":"/tmp/Notes","phase":"active"}"#,
        )
        .unwrap();
        std::fs::write(
            config.state_dir().join("screenshots").join("ledger.json"),
            r#"{"mode":"on"}"#,
        )
        .unwrap();
        std::fs::write(
            config.state_dir().join("folders").join("ledger.json"),
            r#"{"folders":[{"mode":"on"}]}"#,
        )
        .unwrap();

        let mut offline = OfflineDiskFacts::default();
        refresh_offline_disk_facts(&mut offline, &ServiceSnap::unread(), &config);
        assert!(offline.obsidian_configured);
        assert!(offline.obsidian_has_chosen_vault);
        assert!(offline.screenshots_configured);
        assert!(offline.folders_configured);

        // When snap.* is None, OfflineDiskFacts wins.
        let unread = ServiceSnap::unread();
        assert!(resolve_obsidian_configured(&unread, &offline));
        assert!(resolve_obsidian_vault_chosen(&unread, &offline));
        assert!(resolve_screenshots_configured(&unread, &offline));
        assert!(resolve_folders_configured(&unread, &offline));

        // Negative twin: when snap.* is Some(Off / empty / false) and DISAGREES with disk, snap wins.
        let mut live_off = ServiceSnap::unread();
        live_off.obsidian = Some(ObsidianState::Off);
        live_off.obsidian_vault_chosen = Some(false);
        live_off.screenshots = Some(ScreenshotsDocument {
            mode: ShotMode::Off,
            ..Default::default()
        });
        live_off.folders = Some(FoldersDocument {
            folders: vec![FolderSummary {
                id: "f1".into(),
                name: "Docs".into(),
                path: "/tmp/docs".into(),
                label: "Docs".into(),
                mode: FolderMode::Off,
                returning: false,
                kinds: Default::default(),
                facet: None,
                overlap: None,
                attention: None,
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
                photo_interpretation: Default::default(),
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
        });
        assert!(!resolve_obsidian_configured(&live_off, &offline));
        assert!(!resolve_obsidian_vault_chosen(&live_off, &offline));
        assert!(!resolve_screenshots_configured(&live_off, &offline));
        assert!(!resolve_folders_configured(&live_off, &offline));

        // All non-Off Obsidian states (including NeedsAttention) resolve true; Off resolves false.
        let empty_offline = OfflineDiskFacts::default();
        for (state, expected) in [
            (ObsidianState::Off, false),
            (ObsidianState::Checking, true),
            (ObsidianState::Confirm, true),
            (ObsidianState::On, true),
            (ObsidianState::Paused, true),
            (ObsidianState::WaitingForJournalUpdate, true),
            (ObsidianState::NeedsAttention, true),
        ] {
            let mut s = ServiceSnap::unread();
            s.obsidian = Some(state);
            assert_eq!(resolve_obsidian_configured(&s, &empty_offline), expected);
        }

        // All Screenshots Mode variants (including default NotSetUp) match configured_on_disk parity.
        for (mode, expected) in [
            (ShotMode::NotSetUp, false),
            (ShotMode::Off, false),
            (ShotMode::Choosing, true),
            (ShotMode::On, true),
        ] {
            let mut s = ServiceSnap::unread();
            s.screenshots = Some(ScreenshotsDocument {
                mode,
                ..Default::default()
            });
            std::fs::write(
                config.state_dir().join("screenshots").join("ledger.json"),
                serde_json::json!({ "mode": mode }).to_string(),
            )
            .unwrap();
            let disk = solstone_linux::screenshots::configured_on_disk(&config.state_dir());
            assert_eq!(disk, expected);
            assert_eq!(resolve_screenshots_configured(&s, &empty_offline), disk);
        }

        // All FolderMode variants match configured_on_disk parity.
        for (mode, expected) in [
            (FolderMode::Off, false),
            (FolderMode::SettingUp, true),
            (FolderMode::On, true),
            (FolderMode::Paused, true),
        ] {
            let mut s = live_off.clone();
            s.folders.as_mut().unwrap().folders[0].mode = mode;
            std::fs::write(
                config.state_dir().join("folders").join("ledger.json"),
                serde_json::json!({ "folders": [{ "mode": mode }] }).to_string(),
            )
            .unwrap();
            let disk = solstone_linux::folders::configured_on_disk(&config.state_dir());
            assert_eq!(disk, expected);
            assert_eq!(resolve_folders_configured(&s, &empty_offline), disk);
        }

        // apply_document carries has_chosen_vault from ObsidianDocument without touching disk.
        let ctrl_json = r#"{"v":1,"durable":"confirmed","owner":"live","health":"connected","capture":"idle","settings":{"draw_cursor":true,"start_paused":false,"segment_interval":300},"saved_available":true}"#;
        let obs_doc = ObsidianDocument {
            v: 1,
            status: Status {
                state: ObsidianState::Off,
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
            has_chosen_vault: Some(true),
            choice_unsaved: false,
            save_retrying: false,
        };
        let obs_json = serde_json::to_string(&obs_doc).unwrap();
        let snap = apply_document(ctrl_json, Some(&obs_json), None, None).unwrap();
        assert_eq!(snap.obsidian_vault_chosen, Some(true));
        assert!(resolve_obsidian_vault_chosen(&snap, &empty_offline));

        // When live snap has all fields populated, refresh_offline_disk_facts skips disk reads
        // (preserving existing offline facts even if disk was deleted).
        std::fs::remove_file(config.base_dir.join("obsidian").join("source.json")).unwrap();
        std::fs::remove_file(config.state_dir().join("screenshots").join("ledger.json")).unwrap();
        std::fs::remove_file(config.state_dir().join("folders").join("ledger.json")).unwrap();
        refresh_offline_disk_facts(&mut offline, &live_off, &config);
        assert!(offline.obsidian_configured);
        assert!(offline.obsidian_has_chosen_vault);
        assert!(offline.screenshots_configured);
        assert!(offline.folders_configured);
    }

    #[test]
    fn screen_lock_notice_gating_withdraw_and_wire_decode() {
        let report = "desktop: lxqt\nasked: org.freedesktop.ScreenSaver";

        // Single gating boundary: only Answering with a non-empty report displays the notice.
        assert_eq!(
            screen_lock_notice_report(ServiceReading::Answering, Some(report)),
            Some(report)
        );
        assert_eq!(
            screen_lock_notice_report(ServiceReading::Answering, Some("")),
            None
        );
        assert_eq!(
            screen_lock_notice_report(ServiceReading::Answering, None),
            None
        );
        for reading in [
            ServiceReading::Checking,
            ServiceReading::Stopped,
            ServiceReading::Unavailable,
        ] {
            assert_eq!(screen_lock_notice_report(reading, Some(report)), None);
        }

        // Independently authored legacy daemon JSON omitting screen_lock_unseen decodes as None.
        let legacy_json = r#"{"v":1,"durable":"confirmed","owner":"running","health":"connected","capture":"recording","settings":{"draw_cursor":true,"start_paused":false,"segment_interval":300},"saved_available":true}"#;
        let legacy_snap = apply_document(legacy_json, None, None, None).unwrap();
        assert_eq!(legacy_snap.screen_lock_unseen, None);

        // Populated ControlDocument JSON propagates screen_lock_unseen and withdraw clears it.
        let unseen_json = r#"{"v":1,"durable":"confirmed","owner":"running","health":"connected","capture":"recording","settings":{"draw_cursor":true,"start_paused":false,"segment_interval":300},"saved_available":true,"screen_lock_unseen":"desktop: lxqt\nasked: org.freedesktop.ScreenSaver"}"#;
        let mut live_snap = apply_document(unseen_json, None, None, None).unwrap();
        assert_eq!(live_snap.screen_lock_unseen.as_deref(), Some(report));
        live_snap.withdraw(Some(ServicePresence::Inactive));
        assert_eq!(live_snap.reading, ServiceReading::Stopped);
        assert_eq!(live_snap.screen_lock_unseen, None);

        // read_view propagates live snap and fixture overrides only while Answering.
        let base = std::env::temp_dir().join(format!(
            "solstone-lock-notice-view-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let cfg = config::Config {
            base_dir: base.join("data"),
            config_dir: base.join("config"),
            ..config::Config::default()
        };
        let seen = Cell::new(false);
        let empty_busy = BTreeSet::new();
        let empty_errors = BTreeSet::new();
        let mut grace = shell_model::BrowserStaleGrace::default();
        let snap_cell = Rc::new(RefCell::new(ServiceSnap::unread()));
        let previous = SERVICE.with(|slot| slot.borrow_mut().replace(Rc::clone(&snap_cell)));
        struct RestoreService(Option<Rc<RefCell<ServiceSnap>>>);
        impl Drop for RestoreService {
            fn drop(&mut self) {
                SERVICE.with(|slot| *slot.borrow_mut() = self.0.take());
            }
        }
        let _restore = RestoreService(previous);

        // Stopped/Checking reading suppresses even a populated field on snap.
        snap_cell.borrow_mut().screen_lock_unseen = Some(report.to_owned());
        let checking = read_view(
            &cfg,
            &seen,
            None,
            None,
            ReadViewRuntime {
                browsers_held_custody: false,
                browsers_was_active: false,
                browsers_stale_grace: &mut grace,
                agent_busy: &empty_busy,
                agent_errors: &empty_errors,
                audio_starting: false,
            },
        );
        assert_eq!(checking.screen_lock_unseen, None);

        // Answering reading propagates the report into View.
        snap_cell.borrow_mut().reading = ServiceReading::Answering;
        let answering = read_view(
            &cfg,
            &seen,
            Some(true),
            None,
            ReadViewRuntime {
                browsers_held_custody: false,
                browsers_was_active: false,
                browsers_stale_grace: &mut grace,
                agent_busy: &empty_busy,
                agent_errors: &empty_errors,
                audio_starting: false,
            },
        );
        assert_eq!(answering.screen_lock_unseen.as_deref(), Some(report));

        // Fixture override surfaces the report for frame captures.
        snap_cell.borrow_mut().screen_lock_unseen = None;
        let fx = DeckFixture {
            screen_lock_unseen: Some(report.to_owned()),
            ..DeckFixture::default()
        };
        let from_fixture = read_view(
            &cfg,
            &seen,
            Some(true),
            Some(&fx),
            ReadViewRuntime {
                browsers_held_custody: false,
                browsers_was_active: false,
                browsers_stale_grace: &mut grace,
                agent_busy: &empty_busy,
                agent_errors: &empty_errors,
                audio_starting: false,
            },
        );
        assert_eq!(from_fixture.screen_lock_unseen.as_deref(), Some(report));
    }

    #[test]
    fn status_notifier_state_subscribe_before_query_transitions_and_disconnect() {
        // Destroyed before subscribe skips subscription cleanly.
        let mut destroyed_state = StatusNotifierState::default();
        assert!(!destroyed_state.begin_subscribe(true));
        assert!(!destroyed_state.subscribed);

        // NameOwnerChanged arriving while initial NameHasOwner is in flight
        // prevents the stale initial reply from clobbering HOST_UP.
        let mut racing = StatusNotifierState::default();
        assert!(racing.begin_subscribe(false));
        assert!(racing.on_name_owner_changed(WATCHER_NAME, ":1.42"));
        assert_eq!(racing.host_up, Some(true));
        assert!(!racing.on_initial_probe(Some(false)));
        assert_eq!(
            racing.host_up,
            Some(true),
            "stale initial NameHasOwner must not clobber newer NameOwnerChanged"
        );

        // Unrelated bus names are ignored and do not bump signal_epoch.
        let mut normal = StatusNotifierState::default();
        assert!(normal.begin_subscribe(false));
        assert!(!normal.on_name_owner_changed("org.example.Unrelated", ":1.99"));
        assert_eq!(normal.signal_epoch, 0);
        assert!(normal.on_initial_probe(Some(false)));
        assert_eq!(normal.host_up, Some(false));

        // Transitions: "" -> ":1.42" => Some(true), ":1.10" -> ":1.42" => Some(true),
        // ":1.42" -> "" => Some(false), bus closed => None.
        assert!(normal.on_name_owner_changed(WATCHER_NAME, ":1.10"));
        assert_eq!(normal.host_up, Some(true));
        assert!(!normal.on_name_owner_changed(WATCHER_NAME, ":1.42"));
        assert_eq!(normal.host_up, Some(true));
        assert!(normal.on_name_owner_changed(WATCHER_NAME, ""));
        assert_eq!(normal.host_up, Some(false));
        assert!(normal.on_bus_closed());
        assert_eq!(normal.host_up, None);
        assert!(!normal.on_initial_probe(Some(true)));
        assert_eq!(normal.host_up, None);
        // Late queued NameOwnerChanged after closed must not flip fail-open None back to Some.
        assert!(!normal.on_name_owner_changed(WATCHER_NAME, ":1.55"));
        assert_eq!(normal.host_up, None);
    }

    #[test]
    fn deck_config_cache_serves_refresh_clone_and_measure_kept_without_mutation() {
        struct TempDir(std::path::PathBuf);
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let root =
            std::env::temp_dir().join(format!("solstone-window-deck-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = TempDir(root);
        let base_dir = dir.0.join("data");
        let config_dir = dir.0.join("config");
        let paths = config::ConfigPaths {
            base_dir: Some(base_dir.clone()),
            config_dir: Some(config_dir.clone()),
        };
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(base_dir.join("captures/20261229")).unwrap();
        std::fs::write(base_dir.join("captures/20261229/a.bin"), b"12345").unwrap();
        std::fs::write(
            config_dir.join("config.json"),
            r#"{"terminal": false, "screen_capture": true, "audio_capture": false}"#,
        )
        .unwrap();

        let cache = config::ConfigCache::new();
        let mut for_refresh = cache.load(paths.clone());
        assert!(!for_refresh.terminal);
        let mut snap = ServiceSnap::unread();
        snap.reading = ServiceReading::Answering;
        snap.config_path = Some("/remote/override/config.json".into());
        snap.saved_switches = Some((false, true, true));
        snap.apply_remote_switches(&mut for_refresh);
        assert!(for_refresh.terminal);
        assert!(!for_refresh.desktop_capture);
        assert!(for_refresh.audio_capture);

        // Second load for measure_kept sees unmodified cached values and exact kept bytes.
        let for_kept = cache.load(paths);
        assert!(
            !for_kept.terminal && for_kept.desktop_capture && !for_kept.audio_capture,
            "apply_remote_switches must mutate only the owned clone"
        );
        let kept = measure_kept_for_config(&for_kept);
        assert_eq!(kept.bytes, 5);
        assert!(!kept.partial);
    }
}
