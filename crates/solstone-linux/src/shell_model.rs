// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Tile words, widths, one attention row per source, and counter phrases. No toolkit.
//! The window calls [`deck_columns`]. A phrase here is a locked word.

use jiff::ZonedDateTime;
use jiff::civil::Date;
use num_format::{Locale, ToFormattedString};
use solstone_i18n::{message, text};

use crate::browser::status::RUNNING_STALE_MS;
use crate::desktop_session::SessionPresence;
use crate::obsidian::State as VaultState;
use crate::source_intake::{Counter, IntakeFile, IntakeRows};
use crate::terminal::state::EngineState;
use crate::tray_model::{ScreenStartFault, TrayStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TileId {
    Screen,
    Audio,
    Terminal,
    Browsers,
    Obsidian,
    Screenshots,
    Folders,
    ClaudeCode,
    Codex,
    Import,
}

impl TileId {
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Screen => "screen",
            Self::Audio => "audio",
            Self::Terminal => "terminal",
            Self::Browsers => "browsers",
            Self::Obsidian => "obsidian",
            Self::Screenshots => "screenshots",
            Self::Folders => "folders",
            Self::ClaudeCode => "claude_code",
            Self::Codex => "codex",
            Self::Import => "import",
        }
    }

    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug {
            "screen" => Some(Self::Screen),
            "audio" => Some(Self::Audio),
            "terminal" => Some(Self::Terminal),
            "browsers" => Some(Self::Browsers),
            "obsidian" => Some(Self::Obsidian),
            "screenshots" => Some(Self::Screenshots),
            "folders" => Some(Self::Folders),
            "claude_code" => Some(Self::ClaudeCode),
            "codex" => Some(Self::Codex),
            "import" => Some(Self::Import),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AgentSessionId {
    ClaudeCode,
    Codex,
}

impl AgentSessionId {
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude_code",
            Self::Codex => "codex",
        }
    }

    #[must_use]
    pub const fn tile_id(self) -> TileId {
        match self {
            Self::ClaudeCode => TileId::ClaudeCode,
            Self::Codex => TileId::Codex,
        }
    }

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
        }
    }

    #[must_use]
    pub const fn from_tile(tile: TileId) -> Option<Self> {
        match tile {
            TileId::ClaudeCode => Some(Self::ClaudeCode),
            TileId::Codex => Some(Self::Codex),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct AgentSessionSourceStatus {
    #[serde(default)]
    pub detected: bool,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub pending: u64,
    #[serde(default)]
    pub busy: bool,
    #[serde(default)]
    pub error: bool,
}

impl AgentSessionSourceStatus {
    #[must_use]
    pub const fn is_visible(self, local_error: bool) -> bool {
        self.detected || self.enabled || self.busy || self.pending > 0 || self.error || local_error
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct AgentSessionsStatus {
    #[serde(default)]
    pub terminal_available: bool,
    #[serde(default)]
    pub claude_code: AgentSessionSourceStatus,
    #[serde(default)]
    pub codex: AgentSessionSourceStatus,
}

impl AgentSessionsStatus {
    #[must_use]
    pub const fn source(self, id: AgentSessionId) -> AgentSessionSourceStatus {
        match id {
            AgentSessionId::ClaudeCode => self.claude_code,
            AgentSessionId::Codex => self.codex,
        }
    }
}

#[must_use]
pub const fn terminal_source_visible(
    terminal_available: bool,
    terminal_on: bool,
    terminal_word: StateWord,
) -> bool {
    terminal_available
        || terminal_on
        || !matches!(
            terminal_word,
            StateWord::Off | StateWord::NotRunning | StateWord::Unavailable
        )
}

#[must_use]
pub fn agent_session_waiting_label(pending: u64) -> String {
    let display = grouped(pending);
    solstone_i18n::cardinal(
        "linux.agents.waiting",
        clamp_cardinal(pending),
        &[("display", solstone_i18n::Value::String(&display))],
    )
}

#[must_use]
pub const fn agent_session_tile_word(
    status: AgentSessionSourceStatus,
    app_paused: bool,
    local_busy: bool,
    local_error: bool,
) -> StateWord {
    if status.error || local_error {
        StateWord::NeedsAttention
    } else if status.enabled && app_paused {
        StateWord::Paused
    } else if status.enabled {
        StateWord::On
    } else if status.busy || local_busy || status.pending > 0 {
        StateWord::SettingUp
    } else if status.detected {
        StateWord::ReadyToSetUp
    } else {
        StateWord::Off
    }
}

const TILE_ORDER: [TileId; 6] = [
    TileId::Screen,
    TileId::Terminal,
    TileId::Browsers,
    TileId::Obsidian,
    TileId::Screenshots,
    TileId::Folders,
];

/// A source tile's state word. Import is an action destination and has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateWord {
    NotRunning,
    Unavailable,
    Off,
    NeedsAttention,
    Paused,
    On,
    SettingUp,
    ReadyToSetUp,
    Checking,
}

/// Which screen sub-line applies. The sentences live in the copy file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenSub {
    None,
    WithAudioAndActivity,
    WithAudio,
    WithActivityOnly,
    ActivityStillOn,
    ActivityFailed,
    MissingPlugin,
    SharingNotAllowed,
    StartFailed,
    DesktopUnreachable,
    LoginUnavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenTile {
    pub word: StateWord,
    /// Bound to `desktop_capture`. It can be on while [`Self::word`] is off.
    pub switch_on: bool,
    pub sub: ScreenSub,
}

/// What a press of the screen switch writes. It does not write `activity_only`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenSwitchWrite {
    pub desktop_capture: bool,
    pub writes_activity_only: bool,
}

#[must_use]
pub fn screen_switch_write(turn_on: bool) -> ScreenSwitchWrite {
    ScreenSwitchWrite {
        desktop_capture: turn_on,
        writes_activity_only: false,
    }
}

/// Whether desktop activity is running now. It runs with or without screen and
/// sound (`activity only` keeps it running alone). A pause holds it unless the
/// owner chose to keep it on through the pause.
#[must_use]
pub fn activity_running(activity_source: bool, paused: bool, through_pause: bool) -> bool {
    activity_source && (!paused || through_pause)
}

#[must_use]
pub fn screen_tile(
    desktop_capture: bool,
    activity_only: bool,
    activity_running: bool,
    audio_available: bool,
    activity_fault: bool,
    status: TrayStatus,
) -> ScreenTile {
    let switch_on = desktop_capture;
    if activity_fault && (desktop_capture || activity_only || activity_running) {
        return ScreenTile {
            word: StateWord::NeedsAttention,
            switch_on,
            sub: ScreenSub::ActivityFailed,
        };
    }
    let word = if activity_only || !desktop_capture {
        StateWord::Off
    } else if status.needs_attention() {
        StateWord::NeedsAttention
    } else if matches!(
        status,
        TrayStatus::ScreenStarting
            | TrayStatus::ScreenRetrying
            | TrayStatus::Waiting(SessionPresence::NoDesktop | SessionPresence::NotActive)
    ) {
        StateWord::Checking
    } else if matches!(status, TrayStatus::Paused) {
        StateWord::Paused
    } else if matches!(status, TrayStatus::Recording | TrayStatus::Idle) {
        StateWord::On
    } else {
        StateWord::Off
    };
    let sub = if activity_only || matches!(word, StateWord::Off | StateWord::Paused) {
        if activity_running {
            ScreenSub::ActivityStillOn
        } else {
            ScreenSub::None
        }
    } else if word == StateWord::NeedsAttention {
        match status {
            TrayStatus::ScreenAttention(ScreenStartFault::MissingElements) => {
                ScreenSub::MissingPlugin
            }
            TrayStatus::ScreenAttention(ScreenStartFault::PortalDeclined) => {
                ScreenSub::SharingNotAllowed
            }
            TrayStatus::ScreenAttention(ScreenStartFault::StartFailed) => ScreenSub::StartFailed,
            TrayStatus::Waiting(SessionPresence::Unreachable) => ScreenSub::DesktopUnreachable,
            TrayStatus::Waiting(SessionPresence::LoginUnavailable) => ScreenSub::LoginUnavailable,
            _ => ScreenSub::StartFailed,
        }
    } else if matches!(
        status,
        TrayStatus::Waiting(SessionPresence::NoDesktop | SessionPresence::NotActive)
    ) {
        ScreenSub::None
    } else {
        match (audio_available, activity_running) {
            (true, true) => ScreenSub::WithAudioAndActivity,
            (true, false) => ScreenSub::WithAudio,
            (false, true) => ScreenSub::WithActivityOnly,
            (false, false) => ScreenSub::None,
        }
    };
    ScreenTile {
        word,
        switch_on,
        sub,
    }
}

/// Home tile subline for terminal faults and the legacy tmux app transition.
#[must_use]
pub fn terminal_reason(state: EngineState, escalated_restart: bool) -> Option<&'static str> {
    match state {
        EngineState::TmuxNotFound => Some(text!("linux.shell.terminaltmuxmissing")),
        EngineState::Restarting if escalated_restart => {
            Some(text!("linux.shell.terminalrestarting"))
        }
        EngineState::WaitingForTmuxApp => Some(text!("linux.shell.terminalwaitinglegacy")),
        EngineState::Off | EngineState::Paused | EngineState::Running | EngineState::Restarting => {
            None
        }
    }
}

/// Detail pane explanation for terminal faults and the legacy tmux app transition.
#[must_use]
pub fn terminal_detail_reason(state: EngineState, escalated_restart: bool) -> Option<&'static str> {
    match state {
        EngineState::TmuxNotFound => Some(text!("linux.window.terminaltmuxmissing")),
        EngineState::Restarting if escalated_restart => {
            Some(text!("linux.window.terminalrestarting"))
        }
        EngineState::WaitingForTmuxApp => Some(text!("linux.window.terminalwaitinglegacy")),
        EngineState::Off | EngineState::Paused | EngineState::Running | EngineState::Restarting => {
            None
        }
    }
}

#[must_use]
pub fn terminal_tile(
    switch_on: bool,
    daemon_up: bool,
    state: EngineState,
    restart_error: bool,
    app_paused: bool,
) -> StateWord {
    if !switch_on {
        return StateWord::Off;
    }
    if !daemon_up {
        return StateWord::NeedsAttention;
    }
    let word = match state {
        EngineState::Off => StateWord::Off,
        EngineState::Paused => StateWord::Paused,
        EngineState::Running => StateWord::On,
        EngineState::TmuxNotFound => StateWord::NeedsAttention,
        EngineState::WaitingForTmuxApp => StateWord::ReadyToSetUp,
        EngineState::Restarting if restart_error => StateWord::NeedsAttention,
        EngineState::Restarting => StateWord::Checking,
    };
    if app_paused && word == StateWord::On {
        StateWord::Paused
    } else {
        word
    }
}

/// `updated_at_ms` is `None` when `status.json` is missing. Older than
/// [`RUNNING_STALE_MS`] is down.
#[must_use]
pub fn browser_host_up(updated_at_ms: Option<i64>, now_ms: i64) -> bool {
    updated_at_ms.is_some_and(|at| now_ms - at < RUNNING_STALE_MS)
}

/// Connected browser names, in the order given. None when none are connected.
#[must_use]
pub fn browsers_subline(names: &[&str]) -> Option<String> {
    if names.is_empty() {
        None
    } else {
        Some(names.join(", "))
    }
}

/// Awake monotonic grace before a stale browser-host heartbeat escalates to
/// `needs attention`, preventing suspend/resume wake false alarms.
pub const BROWSER_STALE_AWAKE_GRACE: std::time::Duration = std::time::Duration::from_secs(15);

/// Tracks monotonic awake duration of a stale browser host heartbeat so both the
/// window and system tray wait [`BROWSER_STALE_AWAKE_GRACE`] after wake before
/// escalating `browsers` to `needs attention`.
#[derive(Clone, Debug, Default)]
pub struct BrowserStaleGrace {
    stale_since: Option<(std::time::Instant, Option<i64>)>,
}

impl BrowserStaleGrace {
    pub fn evaluate(
        &mut self,
        configured: bool,
        daemon_answering: bool,
        updated_at_ms: Option<i64>,
        now_ms: i64,
        seen_report: bool,
        mono_now: std::time::Instant,
    ) -> bool {
        let reported = seen_report || updated_at_ms.is_some();
        if !configured || !daemon_answering || !reported || browser_host_up(updated_at_ms, now_ms) {
            self.stale_since = None;
            return false;
        }
        match self.stale_since {
            Some((since, recorded_ts)) if recorded_ts == updated_at_ms => {
                mono_now.saturating_duration_since(since) >= BROWSER_STALE_AWAKE_GRACE
            }
            _ => {
                self.stale_since = Some((mono_now, updated_at_ms));
                false
            }
        }
    }
}

/// A browser host reading. `updated_at_ms` is `None` when `status.json` is missing.
/// `seen_report` stays true after a file has been read, including one that later disappears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrowserHost {
    pub updated_at_ms: Option<i64>,
    pub now_ms: i64,
    pub seen_report: bool,
    pub room_full: bool,
    pub capture_paused: bool,
    pub configured: bool,
    pub daemon_answering: bool,
    pub stale_grace_elapsed: bool,
}

/// Unconfigured browsers stay calmly in `ready to set up` unless custody is full.
/// While configured, a stale heartbeat waits for monotonic awake grace before
/// escalating to `needs attention`, and never manufactures `needs attention`
/// when the daemon is not answering.
#[must_use]
pub fn browsers_tile(host: BrowserHost) -> StateWord {
    if !host.configured && !host.room_full {
        return StateWord::ReadyToSetUp;
    }
    if browser_host_up(host.updated_at_ms, host.now_ms) {
        if host.room_full {
            StateWord::NeedsAttention
        } else if host.capture_paused {
            StateWord::Paused
        } else {
            StateWord::On
        }
    } else if host.room_full && host.daemon_answering {
        StateWord::NeedsAttention
    } else if !host.daemon_answering {
        StateWord::Checking
    } else {
        let reported = host.seen_report || host.updated_at_ms.is_some();
        if reported && host.stale_grace_elapsed {
            StateWord::NeedsAttention
        } else {
            StateWord::Checking
        }
    }
}

/// Home tile subline for browser faults (room full or host down after awake grace).
#[must_use]
pub fn browser_host_reason(host: BrowserHost) -> Option<&'static str> {
    if browsers_tile(host) != StateWord::NeedsAttention {
        return None;
    }
    if host.room_full {
        return Some(text!("linux.shell.browserroomfull"));
    }
    let down = !browser_host_up(host.updated_at_ms, host.now_ms);
    down.then_some(text!("linux.shell.browserunavailable"))
}

/// Detail pane diagnosis for browser faults.
#[must_use]
pub fn browser_detail_reason(host: BrowserHost) -> Option<&'static str> {
    if browsers_tile(host) != StateWord::NeedsAttention {
        return None;
    }
    if host.room_full {
        return Some(text!("linux.window.browserroomfull"));
    }
    let down = !browser_host_up(host.updated_at_ms, host.now_ms);
    down.then_some(text!("linux.shell.browserunavailable"))
}

/// The terminal line when the switch is on and the daemon is down.
#[must_use]
pub fn terminal_daemon_reason(switch_on: bool, daemon_up: bool) -> Option<&'static str> {
    (switch_on && !daemon_up).then_some(text!("linux.shell.terminalunavailable"))
}

/// Shown under technical details when `source-intake.json` is present and will not parse.
pub fn intake_unreadable() -> &'static str {
    text!("linux.shell.intakeunreadable")
}

/// The locked state word, including the ellipsis on `checking…`.
#[must_use]
pub fn state_label(word: StateWord) -> &'static str {
    match word {
        StateWord::NotRunning => text!("linux.tray.notrunning"),
        StateWord::Unavailable => text!("linux.copy.unavailable"),
        StateWord::Off => text!("linux.copy.off"),
        StateWord::NeedsAttention => text!("linux.shell.attention"),
        StateWord::Paused => text!("linux.copy.paused"),
        StateWord::On => text!("linux.copy.on"),
        StateWord::SettingUp => text!("linux.shell.settingup"),
        StateWord::ReadyToSetUp => text!("linux.shell.readytosetup"),
        StateWord::Checking => text!("linux.shell.checking"),
    }
}

#[must_use]
pub fn screen_sub_label(sub: ScreenSub) -> Option<&'static str> {
    match sub {
        ScreenSub::None => None,
        ScreenSub::WithAudioAndActivity => Some(text!("linux.shell.withaudioactivity")),
        ScreenSub::WithAudio => Some(text!("linux.shell.withaudio")),
        ScreenSub::WithActivityOnly => Some(text!("linux.shell.withactivity")),
        ScreenSub::ActivityStillOn => Some(text!("linux.shell.activitystillon")),
        ScreenSub::ActivityFailed => Some(text!("linux.shell.screenactivityfailed")),
        ScreenSub::MissingPlugin => Some(text!("linux.shell.screenmissingplugin")),
        ScreenSub::SharingNotAllowed => Some(text!("linux.shell.screensharingnotallowed")),
        ScreenSub::StartFailed => Some(text!("linux.shell.screenstartfailed")),
        ScreenSub::DesktopUnreachable => Some(text!("linux.window.screenunreachable")),
        ScreenSub::LoginUnavailable => Some(text!("linux.window.screenloginunavailable")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObsidianFacts {
    pub state: VaultState,
    pub vaults_found: bool,
    pub vault_chosen: bool,
}

#[must_use]
pub fn obsidian_tile(facts: ObsidianFacts) -> StateWord {
    match facts.state {
        VaultState::Off if facts.vaults_found && !facts.vault_chosen => StateWord::ReadyToSetUp,
        VaultState::Off => StateWord::Off,
        VaultState::Checking => StateWord::Checking,
        VaultState::Confirm => StateWord::ReadyToSetUp,
        VaultState::On => StateWord::On,
        VaultState::Paused => StateWord::Paused,
        VaultState::WaitingForJournalUpdate => StateWord::SettingUp,
        VaultState::NeedsAttention => StateWord::NeedsAttention,
    }
}

/// Every tile in deck order whose word is `needs attention`.
#[must_use]
pub fn attention_tiles(words: &[StateWord; 6]) -> Vec<TileId> {
    TILE_ORDER
        .into_iter()
        .zip(words)
        .filter(|(_, word)| **word == StateWord::NeedsAttention)
        .map(|(tile, _)| tile)
        .collect()
}

/// The first tile in deck order whose word is `needs attention`.
#[must_use]
pub fn attention_tile(words: &[StateWord; 6]) -> Option<TileId> {
    attention_tiles(words).into_iter().next()
}

/// The header keeps `pause` until this item's own menu is up. A probe error keeps it.
/// Watcher-name ownership is not an input.
#[must_use]
pub fn header_shows_pause(menu_up: bool, probe_error: bool) -> bool {
    probe_error || !menu_up
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuId {
    Attention(TileId),
    Status,
    Pause,
    Resume,
    OpenSettings,
    OpenJournal,
    About,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuRow {
    pub id: MenuId,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuInput {
    pub words: [StateWord; 6],
    pub paused: bool,
    pub journal_paired: bool,
    pub journal_reachable: bool,
}

/// What activating a row does. The status row does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTarget {
    Page(TileId),
    Deck,
    Resume,
    Journal,
    Help,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseFor {
    Seconds(u32),
    UntilResume,
}

#[must_use]
pub fn tile_name(tile: TileId) -> &'static str {
    match tile {
        TileId::Screen => text!("linux.window.screen"),
        TileId::Audio => crate::copy::status_audio_label(),
        TileId::Terminal => text!("linux.window.terminal"),
        TileId::Browsers => text!("linux.window.browsers"),
        TileId::Obsidian => text!("linux.copy.obsidian"),
        TileId::Screenshots => crate::copy::screenshots::s1(),
        TileId::Folders => crate::copy::folders::label(),
        TileId::ClaudeCode => AgentSessionId::ClaudeCode.display_name(),
        TileId::Codex => AgentSessionId::Codex.display_name(),
        TileId::Import => text!("linux.window.import"),
    }
}

#[must_use]
pub fn attention_label(tile: TileId) -> String {
    message!("linux.shell.tileneedsattention", "source" => tile_name(tile))
}

/// The panel menu. One attention row per source that needs it, in deck order.
/// Pause or resume, and `open journal` only while paired.
/// There is no source row and no switch row.
#[must_use]
pub fn menu_rows(input: MenuInput) -> Vec<MenuRow> {
    let mut rows = Vec::new();
    for tile in attention_tiles(&input.words) {
        rows.push(MenuRow {
            id: MenuId::Attention(tile),
            enabled: true,
        });
    }
    rows.push(MenuRow {
        id: MenuId::Status,
        enabled: false,
    });
    rows.push(if input.paused {
        MenuRow {
            id: MenuId::Resume,
            enabled: true,
        }
    } else {
        MenuRow {
            id: MenuId::Pause,
            enabled: true,
        }
    });
    rows.push(MenuRow {
        id: MenuId::OpenSettings,
        enabled: true,
    });
    if input.journal_paired {
        rows.push(MenuRow {
            id: MenuId::OpenJournal,
            enabled: input.journal_reachable,
        });
    }
    rows.push(MenuRow {
        id: MenuId::About,
        enabled: true,
    });
    rows.push(MenuRow {
        id: MenuId::Quit,
        enabled: true,
    });
    rows
}

#[must_use]
pub fn menu_target(id: MenuId) -> Option<MenuTarget> {
    match id {
        MenuId::Attention(tile) => Some(MenuTarget::Page(tile)),
        MenuId::Status | MenuId::Pause => None,
        MenuId::Resume => Some(MenuTarget::Resume),
        MenuId::OpenSettings => Some(MenuTarget::Deck),
        MenuId::OpenJournal => Some(MenuTarget::Journal),
        MenuId::About => Some(MenuTarget::Help),
        MenuId::Quit => Some(MenuTarget::Quit),
    }
}

/// Today's pause commands: 15 minutes, 30 minutes, 1 hour, until I resume.
#[must_use]
pub fn pause_menu() -> [(&'static str, PauseFor); 4] {
    [
        (text!("linux.tray.n15minutes"), PauseFor::Seconds(900)),
        (text!("linux.tray.n30minutes"), PauseFor::Seconds(1800)),
        (text!("linux.tray.n1hour"), PauseFor::Seconds(3600)),
        (text!("linux.tray.untiliresume"), PauseFor::UntilResume),
    ]
}

fn is_indonesian_locale(locale: &str) -> bool {
    let primary = locale.trim().split(['-', '_']).next().unwrap_or_default();
    primary.eq_ignore_ascii_case("id") || primary.eq_ignore_ascii_case("in")
}

fn is_vietnamese_locale(locale: &str) -> bool {
    let primary = locale.trim().split(['-', '_']).next().unwrap_or_default();
    primary.eq_ignore_ascii_case("vi")
}

/// Greeting catalog message id for `hour` in `locale`.
///
/// Most locales keep the three bands morning 5–11, afternoon 12–16, evening otherwise.
/// Indonesian splits afternoon into siang (12–14) and sore (15–17), with malam from 18–4.
/// Vietnamese afternoon (chiều) lasts until 18:00.
#[must_use]
pub fn greeting_message_id_in(hour: u32, locale: &str) -> &'static str {
    match hour {
        5..=11 => "linux.shell.morning",
        _ if is_indonesian_locale(locale) => match hour {
            12..=14 => "linux.shell.afternoon",
            15..=17 => "linux.shell.lateafternoon",
            _ => "linux.shell.evening",
        },
        12..=16 => "linux.shell.afternoon",
        17 if is_vietnamese_locale(locale) => "linux.shell.afternoon",
        _ => "linux.shell.evening",
    }
}

/// Device-local hour in the active catalog locale.
#[must_use]
pub fn greeting(hour: u32) -> &'static str {
    match greeting_message_id_in(hour, solstone_i18n::locale()) {
        "linux.shell.morning" => text!("linux.shell.morning"),
        "linux.shell.afternoon" => text!("linux.shell.afternoon"),
        "linux.shell.lateafternoon" => text!("linux.shell.lateafternoon"),
        _ => text!("linux.shell.evening"),
    }
}

#[must_use]
pub fn greeting_now() -> &'static str {
    let now = crate::local_time::now();
    let minutes = crate::sun_arc::pinned_sun_minutes(f64::from(
        i32::from(now.hour()) * 60 + i32::from(now.minute()),
    ));
    let hour = minutes.div_euclid(60.0);
    if (0.0..24.0).contains(&hour) {
        greeting(hour as u32)
    } else {
        greeting(u32::from(now.hour().unsigned_abs()))
    }
}

#[must_use]
pub fn source_last_now(file: &IntakeFile, last: Option<&str>) -> LastTaken {
    source_last(file, last, crate::local_time::now())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseLeft {
    Seconds(u32),
    UntilResume,
}

/// The offline words, for the window's status pill and lead and the panel menu alike:
/// the waiting count when something is waiting, and the plain word when nothing is.
#[must_use]
pub fn offline_line(waiting: Option<u64>) -> String {
    match waiting {
        Some(count) if count > 0 => count_line("linux.tray.offlinewaitingcount", count),
        _ => text!("linux.shared.tray.offline").to_string(),
    }
}

/// The paused line. A timed pause rounds whole minutes up. Under a minute stays the short line.
#[must_use]
pub fn pause_line(left: PauseLeft) -> String {
    match left {
        PauseLeft::UntilResume => text!("linux.shell.untilresume").to_string(),
        PauseLeft::Seconds(seconds) if seconds < 60 => {
            text!("linux.shell.lessthanminuteleft").to_string()
        }
        PauseLeft::Seconds(seconds) => {
            let minutes = seconds.div_ceil(60);
            count_line("linux.shell.pauseminutesleft", u64::from(minutes))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidthClass {
    Full,
    Narrower,
    Phone,
}

#[must_use]
pub fn width_class(width: i32) -> WidthClass {
    if width >= 1100 {
        WidthClass::Full
    } else if width >= 720 {
        WidthClass::Narrower
    } else {
        WidthClass::Phone
    }
}

/// Deck columns from the width alone. Opening a page does not change this.
/// Phone width is two compact columns. The page replaces the deck there.
#[must_use]
pub fn deck_columns(width: i32) -> u8 {
    match width_class(width) {
        WidthClass::Full => 3,
        WidthClass::Narrower | WidthClass::Phone => 2,
    }
}

/// Narrower and phone keep the button that opens the shelf.
#[must_use]
pub fn shelf_button(width: i32) -> bool {
    width_class(width) != WidthClass::Full
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShownTotal {
    NothingYet,
    Amount(String),
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LastTaken {
    Absent,
    When(String),
    Hidden,
}

#[must_use]
pub fn screen_so_far(file: &IntakeFile) -> ShownTotal {
    so_far(file, |rows| &rows.screen, TotalUnit::Seconds)
}

#[must_use]
pub fn audio_so_far(file: &IntakeFile) -> ShownTotal {
    so_far(file, |rows| &rows.audio, TotalUnit::Seconds)
}

#[must_use]
pub fn terminal_so_far(file: &IntakeFile) -> ShownTotal {
    so_far(file, |rows| &rows.terminal, TotalUnit::Seconds)
}

#[must_use]
pub fn browsers_so_far(file: &IntakeFile) -> ShownTotal {
    so_far(file, |rows| &rows.browsers, TotalUnit::Pages)
}

#[must_use]
pub fn obsidian_so_far(file: &IntakeFile) -> ShownTotal {
    so_far(file, |rows| &rows.obsidian, TotalUnit::Notes)
}

#[must_use]
pub fn screenshots_so_far(file: &IntakeFile) -> ShownTotal {
    so_far(file, |rows| &rows.screenshots, TotalUnit::Screenshots)
}

#[must_use]
pub fn imports_so_far(file: &IntakeFile) -> ShownTotal {
    so_far(file, |rows| &rows.imports, TotalUnit::Items)
}

#[must_use]
pub fn folders_so_far(file: &IntakeFile) -> ShownTotal {
    so_far(file, |rows| &rows.folders, TotalUnit::Items)
}

#[must_use]
pub fn format_items(total: u64) -> String {
    format_total(total, TotalUnit::Items)
}

fn so_far(
    file: &IntakeFile,
    pick: impl Fn(&IntakeRows) -> &Counter,
    unit: TotalUnit,
) -> ShownTotal {
    match file {
        IntakeFile::Missing => ShownTotal::NothingYet,
        IntakeFile::Refused => ShownTotal::Hidden,
        IntakeFile::Rows(rows) => {
            let counter = pick(rows);
            if counter.total == 0 {
                ShownTotal::NothingYet
            } else {
                ShownTotal::Amount(format_total(counter.total, unit))
            }
        }
    }
}

#[must_use]
pub fn screen_last(file: &IntakeFile, now: ZonedDateTime) -> LastTaken {
    let last = match file {
        IntakeFile::Rows(rows) => rows.screen.last.as_deref(),
        IntakeFile::Missing | IntakeFile::Refused => None,
    };
    source_last(file, last, now)
}

/// `last taken in` for one counter. Absent and a refused file have no phrase.
#[must_use]
pub fn source_last(file: &IntakeFile, last: Option<&str>, now: ZonedDateTime) -> LastTaken {
    match file {
        IntakeFile::Missing => LastTaken::Absent,
        IntakeFile::Refused => LastTaken::Hidden,
        IntakeFile::Rows(_) => match last {
            Some(last) if !last.is_empty() => LastTaken::When(format_relative(last, &now)),
            _ => LastTaken::Absent,
        },
    }
}

#[must_use]
pub fn total_text(total: &ShownTotal) -> Option<&str> {
    match total {
        ShownTotal::NothingYet => Some(text!("linux.window.nothingyet")),
        ShownTotal::Amount(text) => Some(text),
        ShownTotal::Hidden => None,
    }
}

/// The source page's `so far`, dated from today.
#[must_use]
pub fn page_total_now(total: &ShownTotal, started: Option<&str>) -> Option<String> {
    page_total_text(total, started, crate::local_time::now().date())
}

/// The source page's `so far`. A real total names the day it started.
#[must_use]
pub fn page_total_text(total: &ShownTotal, started: Option<&str>, today: Date) -> Option<String> {
    match total {
        ShownTotal::Hidden => None,
        ShownTotal::NothingYet => Some(text!("linux.window.nothingyet").to_owned()),
        ShownTotal::Amount(text) => match started.and_then(|day| format_started(day, today)) {
            Some(day) => Some(message!("linux.shell.amountsince", "total" => text, "date" => day)),
            None => Some(text.clone()),
        },
    }
}

#[must_use]
pub fn last_text(last: &LastTaken) -> Option<&str> {
    match last {
        LastTaken::When(text) => Some(text),
        LastTaken::Absent | LastTaken::Hidden => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TotalUnit {
    Seconds,
    Pages,
    Notes,
    Screenshots,
    Items,
}

fn format_total(total: u64, unit: TotalUnit) -> String {
    match unit {
        TotalUnit::Seconds => format_seconds(total),
        TotalUnit::Pages => format_count(total, "linux.shell.pagecount"),
        TotalUnit::Notes => format_count(total, "linux.shell.notecount"),
        TotalUnit::Screenshots => format_count(total, "linux.shell.screenshotcount"),
        TotalUnit::Items => format_count(total, "linux.shell.itemcount"),
    }
}

fn format_seconds(total: u64) -> String {
    if total < 60 {
        text!("linux.shell.lessthanminute").to_owned()
    } else if total < 3600 {
        format_count(total / 60, "linux.shell.minutecount")
    } else {
        format_count(total / 3600, "linux.shell.hourcount")
    }
}

fn format_count(total: u64, id: &str) -> String {
    solstone_i18n::cardinal(
        id,
        total.min(i64::MAX as u64) as i64,
        &[("display", solstone_i18n::Value::String(&grouped(total)))],
    )
}

/// Separators follow the language of the words around the number, which is not always
/// the process locale: "1,843" is under two in the languages that write 1.843.
fn number_locale(tag: &str) -> Locale {
    let language = tag.split('-').next().unwrap_or(tag);
    Locale::from_name(tag)
        .or_else(|_| Locale::from_name(language))
        .unwrap_or(Locale::en)
}

pub fn grouped(n: u64) -> String {
    n.to_formatted_string(&number_locale(solstone_i18n::locale()))
}

pub fn decimal_mark() -> &'static str {
    number_locale(solstone_i18n::locale()).decimal()
}

pub fn decimal(value: f64, places: usize) -> String {
    format!("{value:.places$}").replace('.', decimal_mark())
}

#[must_use]
pub fn format_started(started: &str, today: Date) -> Option<String> {
    let date = Date::strptime("%Y-%m-%d", started).ok()?;
    Some(format_date(date, today))
}

fn format_date(date: Date, today: Date) -> String {
    let month = u32::from(date.month().unsigned_abs());
    let day = u32::from(date.day().unsigned_abs());
    if date.year() == today.year() {
        message!("linux.shell.monthday", "month" => month_name(solstone_i18n::locale(), month), "day" => day)
    } else {
        full_date(i32::from(date.year()), month, day)
    }
}

/// A date with its year, in the order the app's language uses.
#[must_use]
pub fn full_date(year: i32, month: u32, day: u32) -> String {
    full_date_in(solstone_i18n::locale(), year, month, day)
}

fn full_date_in(locale: &str, year: i32, month: u32, day: u32) -> String {
    solstone_i18n::render(
        locale,
        "linux.shell.monthdayyear",
        &[
            (
                "month",
                solstone_i18n::Value::String(&month_name(locale, month)),
            ),
            ("day", solstone_i18n::Value::String(&day.to_string())),
            ("year", solstone_i18n::Value::String(&year.to_string())),
        ],
    )
}

fn month_name(locale: &str, month: u32) -> String {
    let id = match month {
        1 => "linux.shell.month.january",
        2 => "linux.shell.month.february",
        3 => "linux.shell.month.march",
        4 => "linux.shell.month.april",
        5 => "linux.shell.month.may",
        6 => "linux.shell.month.june",
        7 => "linux.shell.month.july",
        8 => "linux.shell.month.august",
        9 => "linux.shell.month.september",
        10 => "linux.shell.month.october",
        11 => "linux.shell.month.november",
        _ => "linux.shell.month.december",
    };
    solstone_i18n::render(locale, id, &[])
}

/// `format_relative` for a Unix time in milliseconds, against now.
#[must_use]
pub fn format_relative_millis(ms: i64) -> String {
    crate::local_time::at_millis(ms).map_or_else(String::new, |at| {
        format_relative(
            &crate::local_time::rfc3339(&at, crate::local_time::Precision::Secs, true),
            &crate::local_time::now(),
        )
    })
}

#[must_use]
pub fn format_relative(last: &str, now: &ZonedDateTime) -> String {
    let Some(parsed) = crate::local_time::parse_rfc3339(last) else {
        return String::new();
    };
    let age = now.timestamp().duration_since(parsed.timestamp()).as_secs();
    if age < 60 {
        return text!("linux.about.now").to_owned();
    }
    if age < 3600 {
        return message!("linux.shell.minutesago", "minutes" => age / 60);
    }
    if age < 86_400 {
        let hours = age / 3600;
        // The age report keeps its ungrouped numeric presentation.
        return solstone_i18n::cardinal(
            "linux.shell.hoursago",
            hours,
            &[("display", solstone_i18n::Value::String(&hours.to_string()))],
        );
    }
    // Both days are read at the offset in effect now.
    let today = now.date();
    let last_day = crate::local_time::fixed(parsed.timestamp(), now.offset()).date();
    if today.yesterday().ok() == Some(last_day) {
        text!("linux.shell.yesterday").to_owned()
    } else {
        format_date(last_day, today)
    }
}

/// A unix instant, as the same relative words `last taken in` uses. Absent when the
/// instant is not a real time.
#[must_use]
pub fn relative_unix(at: f64, now: &ZonedDateTime) -> Option<String> {
    if !at.is_finite() {
        return None;
    }
    let whole = at.trunc() as i64;
    let when = jiff::Timestamp::from_second(whole).ok()?;
    let when = crate::local_time::rfc3339(
        &crate::local_time::fixed(when, jiff::tz::Offset::UTC),
        crate::local_time::Precision::AutoSi,
        false,
    );
    let text = format_relative(&when, now);
    if text.is_empty() { None } else { Some(text) }
}

#[must_use]
pub fn relative_unix_now(at: f64) -> Option<String> {
    relative_unix(at, &crate::local_time::now())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportTileState {
    Idle,
    Waiting,
    Paused,
    Sending,
    ReadyToReview,
    NeedsAttention,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportTileModel {
    pub state: ImportTileState,
    pub state_label: Option<&'static str>,
    pub sub_line: String,
    pub accessible_label: String,
}

/// Format transfer byte counts consistently with the journal transfer strip.
#[must_use]
pub fn format_transfer_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    if bytes < 1024 {
        message!("linux.import.sizebytes", "size" => bytes.to_string())
    } else if bytes < 1024 * 1024 {
        message!("linux.import.sizekb", "size" => format!("{:.0}", bytes as f64 / KIB))
    } else if bytes < 1024 * 1024 * 1024 {
        message!("linux.import.sizemb", "size" => decimal(bytes as f64 / MIB, 1))
    } else {
        message!("linux.import.sizegb", "size" => decimal(bytes as f64 / GIB, 1))
    }
}

/// Worst-signal-wins status for the home `import` tile:
/// `needs attention` > `ready to review` > `sending` > `paused` > `waiting` > idle (quiet).
/// When `doc` is `None` (daemon not running / unavailable), stays quiet without a live state word.
#[must_use]
pub fn import_tile_model(
    doc: Option<&crate::import::ImportDocument>,
    offline: bool,
) -> ImportTileModel {
    import_tile_model_with_staged(doc, &[], offline)
}

#[must_use]
pub fn is_local_review_row(row: &crate::import::ImportRow) -> bool {
    row.review_expired || matches!(row.state.as_str(), "ready to review" | "review expired")
}

/// Return journal-side staged reviews not already represented in this computer's
/// local review rows, keeping only valid ASCII import IDs and deduplicating by ID.
#[must_use]
pub fn merge_staged_reviews(
    local_rows: &[crate::import::ImportRow],
    catalog_reviews: &[crate::sources_catalog::CatalogStagedReview],
) -> Vec<crate::sources_catalog::CatalogStagedReview> {
    let mut seen_local = std::collections::BTreeSet::new();
    for row in local_rows {
        if is_local_review_row(row)
            && let Some(id) = row.import_id.as_deref()
            && crate::import::valid_import_id(id)
        {
            seen_local.insert(id.to_owned());
        }
    }
    let mut seen_journal = std::collections::BTreeSet::new();
    let mut extra = Vec::new();
    for review in catalog_reviews {
        if !crate::import::valid_import_id(&review.id) {
            continue;
        }
        if seen_local.contains(&review.id) || !seen_journal.insert(review.id.clone()) {
            continue;
        }
        extra.push(review.clone());
    }
    extra
}

#[must_use]
pub fn staged_review_title(review: &crate::sources_catalog::CatalogStagedReview) -> &str {
    let display = review.display_name.trim();
    if !display.is_empty() {
        return display;
    }
    let file = review.file_name.trim();
    if !file.is_empty() {
        return file;
    }
    review.id.as_str()
}

#[must_use]
pub fn staged_review_detail(review: &crate::sources_catalog::CatalogStagedReview) -> String {
    let thoughts = review.thoughts.filter(|n| *n > 0);
    let days = review.days.filter(|n| *n > 0);
    match (thoughts, days) {
        (Some(t), Some(d)) => {
            let t_clamped = clamp_cardinal(t);
            let d_clamped = clamp_cardinal(d);
            let t_disp = grouped(t);
            let d_disp = grouped(d);
            solstone_i18n::render(
                solstone_i18n::locale(),
                "linux.import.stagedthoughtsdays",
                &[
                    ("thoughts", solstone_i18n::Value::Cardinal(t_clamped)),
                    ("thoughtsDisplay", solstone_i18n::Value::String(&t_disp)),
                    ("days", solstone_i18n::Value::Cardinal(d_clamped)),
                    ("daysDisplay", solstone_i18n::Value::String(&d_disp)),
                ],
            )
        }
        (Some(t), None) => {
            let t_disp = grouped(t);
            solstone_i18n::cardinal(
                "linux.import.stagedthoughts",
                clamp_cardinal(t),
                &[("display", solstone_i18n::Value::String(&t_disp))],
            )
        }
        (None, Some(d)) => {
            let d_disp = grouped(d);
            solstone_i18n::cardinal(
                "linux.import.stageddays",
                clamp_cardinal(d),
                &[("display", solstone_i18n::Value::String(&d_disp))],
            )
        }
        (None, None) => {
            let file = review.file_name.trim();
            if !file.is_empty() {
                message!("linux.import.stagedfile", "file" => file)
            } else {
                text!("linux.import.stagedfallback").to_owned()
            }
        }
    }
}

/// A message about one count, shown as plain digits.
#[must_use]
pub fn count_line(id: &str, count: u64) -> String {
    solstone_i18n::cardinal(id, count.min(i64::MAX as u64) as i64, &[])
}

/// One file's bytes sent so far, and how many files wait behind it.
fn progress_queued(sent: &str, total: &str, queued: u64) -> String {
    solstone_i18n::cardinal(
        "linux.import.progressqueued",
        clamp_cardinal(queued),
        &[
            ("sent", solstone_i18n::Value::String(sent)),
            ("total", solstone_i18n::Value::String(total)),
        ],
    )
}

fn clamp_cardinal(count: u64) -> i64 {
    if count > i32::MAX as u64 {
        1_000_000 + (count % 1_000_000) as i64
    } else {
        count as i64
    }
}

/// Same worst-signal-wins rules as [`import_tile_model`], incorporating deduplicated
/// journal-staged reviews whenever `doc` is available and healthy (`!doc.store_error`).
#[must_use]
pub fn import_tile_model_with_staged(
    doc: Option<&crate::import::ImportDocument>,
    catalog_reviews: &[crate::sources_catalog::CatalogStagedReview],
    offline: bool,
) -> ImportTileModel {
    import_tile_model_with_discovery(doc, catalog_reviews, offline, 0)
}

/// Same worst-signal-wins rules as [`import_tile_model_with_staged`], plus the quiet idle
/// discovery count sub-line strictly below active statuses.
#[must_use]
pub fn import_tile_model_with_discovery(
    doc: Option<&crate::import::ImportDocument>,
    catalog_reviews: &[crate::sources_catalog::CatalogStagedReview],
    offline: bool,
    discovery_unseen: u64,
) -> ImportTileModel {
    import_tile_model_with_photos(doc, catalog_reviews, offline, discovery_unseen, None)
}

/// Same worst-signal-wins rules as [`import_tile_model_with_discovery`], incorporating an
/// active one-time in-place Google Takeout photos run when present (`needs attention` >
/// `ready to review` > `sending` > `scanning` > `paused` > `waiting` > idle).
#[must_use]
pub fn import_tile_model_with_photos(
    doc: Option<&crate::import::ImportDocument>,
    catalog_reviews: &[crate::sources_catalog::CatalogStagedReview],
    offline: bool,
    discovery_unseen: u64,
    takeout_photos_raw: Option<&str>,
) -> ImportTileModel {
    use crate::takeout_photos_model::{TakeoutTilePriority, parse_state, tile_signal};
    let tp_signal = takeout_photos_raw.and_then(|raw| tile_signal(&parse_state(raw)));
    let tp_subline = |sig: &crate::takeout_photos_model::TakeoutPhotosTileSignal| -> String {
        if let (Some(done), Some(total)) = (sig.done_count, sig.total_count) {
            let done_s = done.to_string();
            let total_s = total.to_string();
            solstone_i18n::cardinal(
                sig.subline_key,
                total as i64,
                &[
                    ("doneDisplay", solstone_i18n::Value::String(&done_s)),
                    ("totalDisplay", solstone_i18n::Value::String(&total_s)),
                ],
            )
        } else {
            solstone_i18n::render(solstone_i18n::locale(), sig.subline_key, &[])
        }
    };
    let files = text!("linux.window.files").to_owned();
    let Some(doc) = doc else {
        if let Some(sig) = tp_signal.as_ref() {
            let sub_line = tp_subline(sig);
            let (state, state_label) = match sig.priority {
                TakeoutTilePriority::NeedsAttention => (
                    ImportTileState::NeedsAttention,
                    text!("linux.import.attention"),
                ),
                TakeoutTilePriority::ReadyToReview => (
                    ImportTileState::ReadyToReview,
                    text!("linux.import.readytoreview"),
                ),
                TakeoutTilePriority::Sending => {
                    (ImportTileState::Sending, text!("linux.import.sending"))
                }
                TakeoutTilePriority::Scanning => (
                    ImportTileState::Waiting,
                    text!("linux.window.takeoutphotos.tile.scanningword"),
                ),
                TakeoutTilePriority::Paused => {
                    (ImportTileState::Paused, text!("linux.import.paused"))
                }
            };
            return ImportTileModel {
                state,
                state_label: Some(state_label),
                accessible_label: message!(
                    "linux.import.tile.a11y",
                    "state" => state_label,
                    "detail" => sub_line
                ),
                sub_line,
            };
        }
        return ImportTileModel {
            state: ImportTileState::Idle,
            state_label: None,
            sub_line: files.clone(),
            accessible_label: format!("{}, {files}", text!("linux.window.import")),
        };
    };
    let attention_rows: Vec<&crate::import::ImportRow> = doc
        .rows
        .iter()
        .filter(|r| r.state == "needs attention")
        .collect();
    if doc.store_error || doc.needs_attention > 0 || !attention_rows.is_empty() {
        let count = doc.needs_attention.max(attention_rows.len() as u64);
        let sub_line = if attention_rows.len() == 1 && !doc.store_error {
            attention_rows[0].name.clone()
        } else if count > 1 {
            format_count(count, "linux.shell.itemcount")
        } else if let Some(first) = attention_rows.first() {
            first.name.clone()
        } else {
            files
        };
        let state_label = text!("linux.import.attention");
        return ImportTileModel {
            state: ImportTileState::NeedsAttention,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    if let Some(sig) = tp_signal
        .as_ref()
        .filter(|s| s.priority == TakeoutTilePriority::NeedsAttention)
    {
        let sub_line = tp_subline(sig);
        let state_label = text!("linux.import.attention");
        return ImportTileModel {
            state: ImportTileState::NeedsAttention,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    let review_rows: Vec<&crate::import::ImportRow> =
        doc.rows.iter().filter(|r| is_local_review_row(r)).collect();
    let extra_staged = merge_staged_reviews(&doc.rows, catalog_reviews);
    let local_review_count = doc.ready_to_review.max(review_rows.len() as u64);
    let total_review_count = local_review_count.saturating_add(extra_staged.len() as u64);
    if total_review_count > 0 {
        let sub_line = if total_review_count == 1 {
            if let Some(first) = review_rows.first() {
                first.name.clone()
            } else if let Some(first) = extra_staged.first() {
                staged_review_title(first).to_owned()
            } else {
                count_line("linux.import.readyinjournalcount", total_review_count)
            }
        } else {
            count_line("linux.import.readyinjournalcount", total_review_count)
        };
        let state_label = text!("linux.import.readytoreview");
        return ImportTileModel {
            state: ImportTileState::ReadyToReview,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    if let Some(sig) = tp_signal
        .as_ref()
        .filter(|s| s.priority == TakeoutTilePriority::ReadyToReview)
    {
        let sub_line = tp_subline(sig);
        let state_label = text!("linux.import.readytoreview");
        return ImportTileModel {
            state: ImportTileState::ReadyToReview,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    let active_rows: Vec<&crate::import::ImportRow> = doc
        .rows
        .iter()
        .filter(|r| matches!(r.state.as_str(), "sending" | "waiting"))
        .collect();
    if doc.sending || active_rows.iter().any(|r| r.state == "sending") {
        let sending_rows: Vec<&crate::import::ImportRow> = active_rows
            .iter()
            .copied()
            .filter(|r| r.state == "sending")
            .collect();
        let total = active_rows.len() as u64;
        if let Some(resumable_row) = sending_rows
            .iter()
            .copied()
            .find(|r| r.resumable && r.bytes_total > 0)
        {
            if resumable_row.transfer_phase.as_deref() == Some("checking") {
                let state_label = text!("linux.import.checkingfile");
                let sub_line = if total <= 1 {
                    resumable_row.name.clone()
                } else {
                    count_line("linux.import.filecount", total.max(1))
                };
                return ImportTileModel {
                    state: ImportTileState::Sending,
                    state_label: Some(state_label),
                    accessible_label: message!(
                        "linux.import.tile.a11y",
                        "state" => state_label,
                        "detail" => sub_line
                    ),
                    sub_line,
                };
            }
            let sent =
                format_transfer_bytes(resumable_row.bytes_sent.min(resumable_row.bytes_total));
            let total_size = format_transfer_bytes(resumable_row.bytes_total);
            let queued = total.saturating_sub(1);
            let sub_line = if queued > 0 {
                progress_queued(&sent, &total_size, queued)
            } else {
                message!(
                    "linux.import.progressof",
                    "sent" => sent,
                    "total" => total_size
                )
            };
            let state_label = text!("linux.import.sending");
            return ImportTileModel {
                state: ImportTileState::Sending,
                state_label: Some(state_label),
                accessible_label: message!(
                    "linux.import.tile.a11y",
                    "state" => state_label,
                    "detail" => sub_line
                ),
                sub_line,
            };
        }
        let sub_line = if total <= 1
            && let Some(first) = sending_rows.first().or_else(|| active_rows.first())
        {
            first.name.clone()
        } else {
            count_line("linux.import.filecount", total.max(1))
        };
        let state_label = text!("linux.import.sending");
        return ImportTileModel {
            state: ImportTileState::Sending,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    if let Some(sig) = tp_signal
        .as_ref()
        .filter(|s| s.priority == TakeoutTilePriority::Sending)
    {
        let sub_line = tp_subline(sig);
        let state_label = text!("linux.import.sending");
        return ImportTileModel {
            state: ImportTileState::Sending,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    if let Some(sig) = tp_signal
        .as_ref()
        .filter(|s| s.priority == TakeoutTilePriority::Scanning)
    {
        let sub_line = tp_subline(sig);
        let state_label = text!("linux.window.takeoutphotos.tile.scanningword");
        return ImportTileModel {
            state: ImportTileState::Waiting,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    if let Some(paused_row) = active_rows
        .iter()
        .copied()
        .find(|r| r.resumable && r.bytes_total > 0 && r.transfer_phase.as_deref() == Some("paused"))
    {
        let sent = format_transfer_bytes(paused_row.bytes_sent.min(paused_row.bytes_total));
        let total_size = format_transfer_bytes(paused_row.bytes_total);
        let queued = (active_rows.len() as u64).saturating_sub(1);
        let sub_line = if queued > 0 {
            progress_queued(&sent, &total_size, queued)
        } else {
            message!(
                "linux.import.progressof",
                "sent" => sent,
                "total" => total_size
            )
        };
        let state_label = text!("linux.import.paused");
        return ImportTileModel {
            state: ImportTileState::Paused,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    if let Some(sig) = tp_signal
        .as_ref()
        .filter(|s| s.priority == TakeoutTilePriority::Paused)
    {
        let sub_line = tp_subline(sig);
        let state_label = text!("linux.import.paused");
        return ImportTileModel {
            state: ImportTileState::Paused,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    if !active_rows.is_empty() || doc.waiting > 0 || doc.adding {
        let count = doc.waiting.max(active_rows.len() as u64).max(1);
        let sub_line = if offline || !doc.paired_confirmed {
            text!("linux.import.waitingforjournalshort").to_owned()
        } else {
            count_line("linux.import.waitingcount", count)
        };
        let state_label = text!("linux.import.waiting");
        return ImportTileModel {
            state: ImportTileState::Waiting,
            state_label: Some(state_label),
            accessible_label: message!(
                "linux.import.tile.a11y",
                "state" => state_label,
                "detail" => sub_line
            ),
            sub_line,
        };
    }

    if discovery_unseen > 0 {
        let count = clamp_cardinal(discovery_unseen);
        return ImportTileModel {
            state: ImportTileState::Idle,
            state_label: None,
            sub_line: solstone_i18n::cardinal("linux.import.tilediscovery", count, &[]),
            accessible_label: solstone_i18n::cardinal("linux.import.tilediscoverya11y", count, &[]),
        };
    }

    ImportTileModel {
        state: ImportTileState::Idle,
        state_label: None,
        sub_line: files.clone(),
        accessible_label: format!("{}, {files}", text!("linux.window.import")),
    }
}

pub mod discovery_model {
    use serde::{Deserialize, Serialize};
    use solstone_i18n::{message, text};
    use std::collections::{BTreeSet, HashMap, HashSet};

    pub const DEFAULT_TRANSFER_LIMIT_BYTES: u64 = 4 * 1024 * 1024 * 1024;
    pub const MAX_SPLIT_PART_NUMBER: u32 = 999;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum DiscoveryIssue {
        Changed,
        Gone,
        Unavailable,
        Access,
        Failed,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum DiscoveryCapabilityIssue {
        Unsupported,
        Offline,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum DiscoveryDefaultUnavailableReason {
        Access,
        Cloud,
        Home,
        Unavailable,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum DiscoveryPhase {
        Checking,
        Complete,
        Partial,
        Paused,
        Unavailable,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum DiscoveryRowKind {
        Keep,
        Blogger,
        KeepBlogger,
        Gemini,
        Health,
        Journal,
        JournalFolder,
        Enex,
        Chat,
        TakeoutPhotos,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum DiscoveryWholeZipNotesKind {
        Keep,
        Blogger,
        KeepBlogger,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum DiscoveryConfirmationScope {
        WholeFile,
        WholeFileWithPhotos,
        JournalPackage,
        #[serde(other)]
        Unknown,
    }

    fn deserialize_whole_zip_notes_kind<'de, D>(
        deserializer: D,
    ) -> Result<Option<DiscoveryWholeZipNotesKind>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = Option::<String>::deserialize(deserializer)?;
        Ok(match raw.as_deref() {
            Some("keep") => Some(DiscoveryWholeZipNotesKind::Keep),
            Some("blogger") => Some(DiscoveryWholeZipNotesKind::Blogger),
            Some("keep_blogger") => Some(DiscoveryWholeZipNotesKind::KeepBlogger),
            _ => None,
        })
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub struct ImportDiscoveryRow {
        pub id: String,
        pub name: String,
        #[serde(default)]
        pub size: Option<u64>,
        #[serde(default)]
        pub modified: Option<u64>,
        pub kind: DiscoveryRowKind,
        #[serde(default)]
        pub mixed: bool,
        #[serde(default)]
        pub oversize: bool,
        #[serde(default)]
        pub size_limit: Option<u64>,
        #[serde(default)]
        pub dismissed: bool,
        #[serde(default)]
        pub can_choose: bool,
        #[serde(default)]
        pub part: Option<u32>,
        #[serde(default)]
        pub gap: bool,
        #[serde(default)]
        pub group_id: Option<String>,
        #[serde(default)]
        pub includes_photos: bool,
        #[serde(default, deserialize_with = "deserialize_whole_zip_notes_kind")]
        pub whole_zip_notes_kind: Option<DiscoveryWholeZipNotesKind>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub struct ImportDiscoveryCheck {
        pub id: String,
        pub location: String,
        pub phase: DiscoveryPhase,
        #[serde(default)]
        pub last_success: Option<u64>,
        #[serde(default)]
        pub skipped: u64,
        #[serde(default)]
        pub reasons: Vec<String>,
        #[serde(default)]
        pub can_repeat: bool,
        #[serde(default)]
        pub overlaps_folders: bool,
        #[serde(default)]
        pub rows: Vec<ImportDiscoveryRow>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub struct ImportDiscoveryConfirmation {
        pub id: String,
        pub row_id: String,
        pub destination: String,
        #[serde(default = "default_scope")]
        pub scope: DiscoveryConfirmationScope,
    }

    fn default_scope() -> DiscoveryConfirmationScope {
        DiscoveryConfirmationScope::WholeFile
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub struct ImportDiscoveryState {
        #[serde(default)]
        pub one_time: Option<ImportDiscoveryCheck>,
        #[serde(default)]
        pub repeat_check: Option<ImportDiscoveryCheck>,
        #[serde(default)]
        pub unseen: u64,
        #[serde(default)]
        pub issue: Option<DiscoveryIssue>,
        #[serde(default)]
        pub confirmation: Option<ImportDiscoveryConfirmation>,
        #[serde(default)]
        pub capability_issue: Option<DiscoveryCapabilityIssue>,
        #[serde(default)]
        pub default_location: Option<String>,
        #[serde(default)]
        pub default_unavailable_reason: Option<DiscoveryDefaultUnavailableReason>,
        #[serde(default)]
        pub stopped: bool,
        #[serde(default)]
        pub locked: bool,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum DiscoveryRowActionMode {
        WholeFileConfirm {
            mixed: bool,
            health_preview: bool,
        },
        OversizeManual,
        TakeoutPhotosInPlace {
            candidate_id: String,
            is_mixed_takeout: bool,
        },
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum DiscoveryPairingStatus {
        Ready,
        Unpaired,
        MarkUnconfirmed,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum DiscoveryEmptyKind {
        HasRows,
        AllDismissed,
        EmptyPartial,
        EmptyClean,
        Other,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SkippedSummaryKind {
        Limit,
        Counted(u64),
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct SplitRowGroup<'a> {
        pub key: String,
        pub rows: Vec<&'a ImportDiscoveryRow>,
        pub present_parts: Vec<u32>,
        pub missing_parts: Vec<u32>,
        pub has_gap: bool,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum GroupedActiveItem<'a> {
        Single(&'a ImportDiscoveryRow),
        Split(SplitRowGroup<'a>),
    }

    #[must_use]
    pub fn normalize_state(mut state: ImportDiscoveryState) -> ImportDiscoveryState {
        for check in [state.one_time.as_mut(), state.repeat_check.as_mut()]
            .into_iter()
            .flatten()
        {
            for row in &mut check.rows {
                if row.kind == DiscoveryRowKind::TakeoutPhotos {
                    row.oversize = false;
                }
                let part_eligible_for_single_zip = row.part.is_none_or(|p| p == 1);
                if let Some(p) = row.part
                    && (p == 0 || p > MAX_SPLIT_PART_NUMBER)
                {
                    row.part = None;
                }
                if row.kind != DiscoveryRowKind::TakeoutPhotos
                    || row.gap
                    || !part_eligible_for_single_zip
                {
                    row.whole_zip_notes_kind = None;
                }
                if row.includes_photos
                    && row.kind != DiscoveryRowKind::TakeoutPhotos
                    && !part_eligible_for_single_zip
                {
                    row.can_choose = false;
                }
            }
        }
        state
    }

    #[must_use]
    pub fn parse_state(raw: &str) -> Option<ImportDiscoveryState> {
        let state = serde_json::from_str::<ImportDiscoveryState>(raw).ok()?;
        Some(normalize_state(state))
    }

    #[must_use]
    pub fn is_state_locked_or_cleared(state: &ImportDiscoveryState) -> bool {
        if state.locked {
            return true;
        }
        state.one_time.is_none()
            && state.repeat_check.is_none()
            && state.default_location.is_none()
            && state.default_unavailable_reason.is_none()
            && state.issue.is_none()
            && state.capability_issue.is_none()
            && !state.stopped
    }

    #[must_use]
    pub fn folder_display_name(location: &str) -> String {
        let trimmed = location.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        let stripped = trimmed.trim_end_matches(['/', '\\']);
        if stripped.is_empty() {
            return trimmed.to_owned();
        }
        stripped
            .rsplit(['/', '\\'])
            .find(|seg| !seg.is_empty())
            .unwrap_or(trimmed)
            .to_owned()
    }

    #[must_use]
    pub fn format_binary_size(bytes: u64) -> String {
        const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
        const MIB: f64 = 1024.0 * 1024.0;
        const KIB: f64 = 1024.0;
        let b = bytes as f64;
        if b >= GIB {
            let v = b / GIB;
            if (v - v.round()).abs() < 0.005 {
                format!("{} GiB", v.round() as u64)
            } else {
                format!("{} GiB", super::decimal(v, 1))
            }
        } else if b >= MIB {
            let v = b / MIB;
            if v >= 10.0 || (v - v.round()).abs() < 0.05 {
                format!("{} MiB", v.round() as u64)
            } else {
                format!("{} MiB", super::decimal(v, 1))
            }
        } else if b >= KIB {
            format!("{} KiB", (b / KIB).round().max(1.0) as u64)
        } else {
            format!("{bytes} B")
        }
    }

    #[must_use]
    pub fn row_action_mode(row: &ImportDiscoveryRow) -> DiscoveryRowActionMode {
        if row.kind == DiscoveryRowKind::TakeoutPhotos {
            return DiscoveryRowActionMode::TakeoutPhotosInPlace {
                candidate_id: row.id.clone(),
                is_mixed_takeout: row.mixed,
            };
        }
        if row.oversize {
            DiscoveryRowActionMode::OversizeManual
        } else {
            DiscoveryRowActionMode::WholeFileConfirm {
                mixed: row.mixed,
                health_preview: row.kind == DiscoveryRowKind::Health,
            }
        }
    }

    #[must_use]
    pub fn row_can_choose(row: &ImportDiscoveryRow) -> bool {
        if row.kind == DiscoveryRowKind::TakeoutPhotos {
            return row.can_choose;
        }
        if row.includes_photos && effective_photos_notes_kind(row).is_none() {
            return false;
        }
        row.can_choose && !row.oversize
    }

    #[must_use]
    pub fn effective_photos_notes_kind(
        row: &ImportDiscoveryRow,
    ) -> Option<DiscoveryWholeZipNotesKind> {
        if !row.can_choose || row.oversize || row.gap || row.part.is_some_and(|p| p != 1) {
            return None;
        }
        if row.kind == DiscoveryRowKind::TakeoutPhotos {
            return row.whole_zip_notes_kind;
        }
        if row.includes_photos {
            return match row.kind {
                DiscoveryRowKind::Keep => Some(DiscoveryWholeZipNotesKind::Keep),
                DiscoveryRowKind::Blogger => Some(DiscoveryWholeZipNotesKind::Blogger),
                DiscoveryRowKind::KeepBlogger => Some(DiscoveryWholeZipNotesKind::KeepBlogger),
                _ => None,
            };
        }
        None
    }

    #[must_use]
    pub fn can_render_whole_file_confirmation(
        row: &ImportDiscoveryRow,
        confirmation: Option<&ImportDiscoveryConfirmation>,
    ) -> bool {
        let Some(confirm) = confirmation else {
            return false;
        };
        if confirm.row_id != row.id || row.dismissed || row.oversize || !row_can_choose(row) {
            return false;
        }
        let is_photos_bearing = row.includes_photos || row.kind == DiscoveryRowKind::TakeoutPhotos;
        if is_photos_bearing {
            return confirm.scope == DiscoveryConfirmationScope::WholeFileWithPhotos
                && effective_photos_notes_kind(row).is_some();
        }
        match confirm.scope {
            DiscoveryConfirmationScope::WholeFile => matches!(
                row_action_mode(row),
                DiscoveryRowActionMode::WholeFileConfirm { .. }
            ),
            DiscoveryConfirmationScope::JournalPackage => matches!(
                row.kind,
                DiscoveryRowKind::Journal | DiscoveryRowKind::JournalFolder
            ),
            DiscoveryConfirmationScope::WholeFileWithPhotos
            | DiscoveryConfirmationScope::Unknown => false,
        }
    }

    #[must_use]
    pub fn explicit_notes_action_label(kind: DiscoveryWholeZipNotesKind) -> &'static str {
        match kind {
            DiscoveryWholeZipNotesKind::Keep => text!("linux.import.discovery.actionimportkeep"),
            DiscoveryWholeZipNotesKind::Blogger => {
                text!("linux.import.discovery.actionimportblogger")
            }
            DiscoveryWholeZipNotesKind::KeepBlogger => {
                text!("linux.import.discovery.actionimportkeepblogger")
            }
        }
    }

    #[must_use]
    pub fn explicit_notes_a11y_label(kind: DiscoveryWholeZipNotesKind, name: &str) -> String {
        match kind {
            DiscoveryWholeZipNotesKind::Keep => {
                message!("linux.import.discovery.a11yimportkeep", "name" => name)
            }
            DiscoveryWholeZipNotesKind::Blogger => {
                message!("linux.import.discovery.a11yimportblogger", "name" => name)
            }
            DiscoveryWholeZipNotesKind::KeepBlogger => {
                message!("linux.import.discovery.a11yimportkeepblogger", "name" => name)
            }
        }
    }

    /// Returns the rotating `repeat_check.id` to acknowledge via `seen(id)` so
    /// late arrivals remain unseen when `repeat_check.id` rotates.
    #[must_use]
    pub fn seen_check_id(state: &ImportDiscoveryState) -> Option<String> {
        if state.unseen == 0 {
            return None;
        }
        let repeat_id = state.repeat_check.as_ref()?.id.as_str();
        if repeat_id.is_empty() {
            None
        } else {
            Some(repeat_id.to_owned())
        }
    }

    /// Deduplication key spanning `(repeat_check.id, last_success, unseen)` so repeat
    /// refreshes that advance `last_success` or `unseen` before `unseen` clears still
    /// re-dispatch `seen(repeat_check.id)`.
    #[must_use]
    pub fn seen_key(state: &ImportDiscoveryState) -> Option<String> {
        let repeat_id = seen_check_id(state)?;
        let last = state
            .repeat_check
            .as_ref()
            .and_then(|c| c.last_success)
            .map(|ts| ts.to_string())
            .unwrap_or_default();
        Some(format!("{repeat_id}|{last}|{}", state.unseen))
    }

    #[must_use]
    pub fn check_empty_kind(check: &ImportDiscoveryCheck) -> DiscoveryEmptyKind {
        let active = check.rows.iter().filter(|r| !r.dismissed).count();
        let dismissed = check.rows.len().saturating_sub(active);
        if active > 0 {
            DiscoveryEmptyKind::HasRows
        } else if dismissed > 0 {
            DiscoveryEmptyKind::AllDismissed
        } else if check.phase == DiscoveryPhase::Partial {
            DiscoveryEmptyKind::EmptyPartial
        } else if check.phase == DiscoveryPhase::Complete {
            DiscoveryEmptyKind::EmptyClean
        } else {
            DiscoveryEmptyKind::Other
        }
    }

    #[must_use]
    pub fn skipped_summary_kind(check: &ImportDiscoveryCheck) -> Option<SkippedSummaryKind> {
        if check.phase != DiscoveryPhase::Partial {
            return None;
        }
        if check.reasons.iter().any(|r| r == "limit") {
            return Some(SkippedSummaryKind::Limit);
        }
        if check.skipped > 0 {
            Some(SkippedSummaryKind::Counted(check.skipped))
        } else {
            Some(SkippedSummaryKind::Limit)
        }
    }

    #[must_use]
    pub fn group_check_rows(
        rows: &[ImportDiscoveryRow],
    ) -> (Vec<GroupedActiveItem<'_>>, Vec<&ImportDiscoveryRow>) {
        let mut dismissed = Vec::new();
        let mut active_rows = Vec::new();
        let mut all_by_group: HashMap<&str, Vec<&ImportDiscoveryRow>> = HashMap::new();

        for row in rows {
            if let (Some(gid), Some(_)) =
                (row.group_id.as_deref().filter(|s| !s.is_empty()), row.part)
            {
                all_by_group.entry(gid).or_default().push(row);
            }
            if row.dismissed {
                dismissed.push(row);
            } else {
                active_rows.push(row);
            }
        }

        let mut emitted = HashSet::new();
        let mut active = Vec::new();

        for row in &active_rows {
            if let Some(part) = row.part {
                if let Some(gid) = row.group_id.as_deref().filter(|s| !s.is_empty()) {
                    if !emitted.insert(gid) {
                        continue;
                    }
                    let mut active_group: Vec<&ImportDiscoveryRow> = active_rows
                        .iter()
                        .copied()
                        .filter(|r| r.group_id.as_deref() == Some(gid) && r.part.is_some())
                        .collect();
                    active_group.sort_by_key(|r| r.part.unwrap_or(0));
                    let all_group = all_by_group.get(gid).map(Vec::as_slice).unwrap_or(&[]);
                    let mut all_present = BTreeSet::new();
                    let mut max_part = 0u32;
                    let mut any_gap = false;
                    for r in all_group {
                        if let Some(p) = r.part
                            && (1..=MAX_SPLIT_PART_NUMBER).contains(&p)
                        {
                            all_present.insert(p);
                            if p > max_part {
                                max_part = p;
                            }
                        }
                        if r.gap {
                            any_gap = true;
                        }
                    }
                    let capped_max = max_part.min(MAX_SPLIT_PART_NUMBER);
                    let missing_parts: Vec<u32> = (1..=capped_max)
                        .filter(|p| !all_present.contains(p))
                        .collect();
                    let present_parts: Vec<u32> = all_present.into_iter().collect();
                    active.push(GroupedActiveItem::Split(SplitRowGroup {
                        key: format!("group:{gid}"),
                        rows: active_group,
                        present_parts,
                        has_gap: any_gap && !missing_parts.is_empty(),
                        missing_parts,
                    }));
                } else {
                    let capped_part = part.clamp(1, MAX_SPLIT_PART_NUMBER);
                    let missing_parts: Vec<u32> = (1..capped_part).collect();
                    active.push(GroupedActiveItem::Split(SplitRowGroup {
                        key: format!("row:{}", row.id),
                        rows: vec![row],
                        present_parts: vec![capped_part],
                        has_gap: row.gap && !missing_parts.is_empty(),
                        missing_parts,
                    }));
                }
            } else {
                active.push(GroupedActiveItem::Single(row));
            }
        }

        (active, dismissed)
    }

    #[must_use]
    pub fn format_part_numbers(parts: &[u32]) -> String {
        parts
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }

    #[must_use]
    pub fn row_kind_label(kind: DiscoveryRowKind) -> &'static str {
        match kind {
            DiscoveryRowKind::Keep => text!("linux.import.discovery.kindkeep"),
            DiscoveryRowKind::Blogger => text!("linux.import.discovery.kindblogger"),
            DiscoveryRowKind::KeepBlogger => text!("linux.import.discovery.kindkeepblogger"),
            DiscoveryRowKind::Gemini => text!("linux.import.discovery.kindgemini"),
            DiscoveryRowKind::Health => text!("linux.import.discovery.kindhealth"),
            DiscoveryRowKind::Journal | DiscoveryRowKind::JournalFolder => {
                text!("linux.import.discovery.kindjournal")
            }
            DiscoveryRowKind::Enex => text!("linux.import.discovery.kindenex"),
            DiscoveryRowKind::Chat => text!("linux.import.discovery.kindchat"),
            DiscoveryRowKind::TakeoutPhotos => {
                text!("linux.window.takeoutphotos.discovery.kindphotos")
            }
        }
    }

    #[must_use]
    pub fn row_kind_label_for_row(row: &ImportDiscoveryRow) -> &'static str {
        if row.kind != DiscoveryRowKind::TakeoutPhotos {
            return row_kind_label(row.kind);
        }
        if row.mixed {
            if row.group_id.is_some() || row.part.is_some() {
                return text!("linux.window.takeoutphotos.discovery.kindphotosmixedexport");
            }
            return text!("linux.window.takeoutphotos.discovery.kindphotosmixedzip");
        }
        text!("linux.window.takeoutphotos.discovery.kindphotos")
    }

    #[must_use]
    pub fn row_guarantee_text(row: &ImportDiscoveryRow) -> Option<&'static str> {
        if row.kind != DiscoveryRowKind::TakeoutPhotos || effective_photos_notes_kind(row).is_some()
        {
            return None;
        }
        Some(text!("linux.window.takeoutphotos.discovery.guarantee"))
    }

    #[must_use]
    pub fn row_reason_text(row: &ImportDiscoveryRow) -> &'static str {
        if row.kind == DiscoveryRowKind::TakeoutPhotos {
            return match effective_photos_notes_kind(row) {
                Some(DiscoveryWholeZipNotesKind::Keep) => {
                    text!("linux.import.discovery.reasonphotoskeep")
                }
                Some(DiscoveryWholeZipNotesKind::Blogger) => {
                    text!("linux.import.discovery.reasonphotosblogger")
                }
                Some(DiscoveryWholeZipNotesKind::KeepBlogger) => {
                    text!("linux.import.discovery.reasonphotoskeepblogger")
                }
                None => text!("linux.window.takeoutphotos.discovery.reasonphotos"),
            };
        }
        if row.mixed {
            match row.kind {
                DiscoveryRowKind::Keep => return text!("linux.import.discovery.reasonmixedkeep"),
                DiscoveryRowKind::Blogger => {
                    return text!("linux.import.discovery.reasonmixedblogger");
                }
                DiscoveryRowKind::KeepBlogger => {
                    return text!("linux.import.discovery.reasonmixedkeepblogger");
                }
                DiscoveryRowKind::Gemini => {
                    return text!("linux.import.discovery.reasonmixedgemini");
                }
                _ => {}
            }
        }
        match row.kind {
            DiscoveryRowKind::Keep => text!("linux.import.discovery.reasonkeep"),
            DiscoveryRowKind::Blogger => text!("linux.import.discovery.reasonblogger"),
            DiscoveryRowKind::KeepBlogger => text!("linux.import.discovery.reasonkeepblogger"),
            DiscoveryRowKind::Gemini => text!("linux.import.discovery.reasongemini"),
            DiscoveryRowKind::Health => text!("linux.import.discovery.reasonhealth"),
            DiscoveryRowKind::Journal => text!("linux.import.discovery.reasonjournalzip"),
            DiscoveryRowKind::JournalFolder => text!("linux.import.discovery.reasonjournalfolder"),
            DiscoveryRowKind::Enex => text!("linux.import.discovery.reasonenex"),
            DiscoveryRowKind::Chat => text!("linux.import.discovery.reasonchat"),
            DiscoveryRowKind::TakeoutPhotos => {
                text!("linux.window.takeoutphotos.discovery.reasonphotos")
            }
        }
    }

    #[must_use]
    pub fn row_mixed_caveat(row: &ImportDiscoveryRow) -> Option<&'static str> {
        if row.oversize {
            return None;
        }
        let photos_notes = effective_photos_notes_kind(row);
        if row.kind == DiscoveryRowKind::TakeoutPhotos {
            return match photos_notes {
                Some(DiscoveryWholeZipNotesKind::Keep) => {
                    Some(text!("linux.import.discovery.mixedcaveatphotosdualkeep"))
                }
                Some(DiscoveryWholeZipNotesKind::Blogger) => {
                    Some(text!("linux.import.discovery.mixedcaveatphotosdualblogger"))
                }
                Some(DiscoveryWholeZipNotesKind::KeepBlogger) => Some(text!(
                    "linux.import.discovery.mixedcaveatphotosdualkeepblogger"
                )),
                None => row
                    .mixed
                    .then(|| text!("linux.window.takeoutphotos.discovery.mixedcaveat")),
            };
        }
        if let Some(kind) = photos_notes {
            return Some(match kind {
                DiscoveryWholeZipNotesKind::Keep => {
                    text!("linux.import.discovery.mixedcaveatphotosnoteskeep")
                }
                DiscoveryWholeZipNotesKind::Blogger => {
                    text!("linux.import.discovery.mixedcaveatphotosnotesblogger")
                }
                DiscoveryWholeZipNotesKind::KeepBlogger => {
                    text!("linux.import.discovery.mixedcaveatphotosnoteskeepblogger")
                }
            });
        }
        if row.includes_photos || !row.mixed {
            return None;
        }
        match row.kind {
            DiscoveryRowKind::Gemini => Some(text!("linux.import.discovery.mixedcaveatgemini")),
            DiscoveryRowKind::Keep | DiscoveryRowKind::Blogger | DiscoveryRowKind::KeepBlogger => {
                Some(text!("linux.import.discovery.mixedcaveattakeout"))
            }
            _ => None,
        }
    }

    #[must_use]
    pub fn confirmation_body_text(row: &ImportDiscoveryRow) -> String {
        if let Some(photos_notes) = effective_photos_notes_kind(row) {
            return if let Some(size) = row.size {
                let formatted = format_binary_size(size);
                match photos_notes {
                    DiscoveryWholeZipNotesKind::Keep => {
                        message!("linux.import.discovery.confirmwithphotoskeepsized", "size" => formatted)
                    }
                    DiscoveryWholeZipNotesKind::Blogger => {
                        message!("linux.import.discovery.confirmwithphotosbloggersized", "size" => formatted)
                    }
                    DiscoveryWholeZipNotesKind::KeepBlogger => {
                        message!("linux.import.discovery.confirmwithphotoskeepbloggersized", "size" => formatted)
                    }
                }
            } else {
                match photos_notes {
                    DiscoveryWholeZipNotesKind::Keep => {
                        text!("linux.import.discovery.confirmwithphotoskeepunsized").to_owned()
                    }
                    DiscoveryWholeZipNotesKind::Blogger => {
                        text!("linux.import.discovery.confirmwithphotosbloggerunsized").to_owned()
                    }
                    DiscoveryWholeZipNotesKind::KeepBlogger => {
                        text!("linux.import.discovery.confirmwithphotoskeepbloggerunsized")
                            .to_owned()
                    }
                }
            };
        }
        if let Some(size) = row.size {
            let formatted = format_binary_size(size);
            if row.kind == DiscoveryRowKind::Health {
                return message!("linux.import.discovery.confirmhealthsized", "size" => formatted);
            }
            if row.mixed {
                return match row.kind {
                    DiscoveryRowKind::Keep => {
                        message!("linux.import.discovery.confirmmixedkeepsized", "size" => formatted)
                    }
                    DiscoveryRowKind::Blogger => {
                        message!("linux.import.discovery.confirmmixedbloggersized", "size" => formatted)
                    }
                    DiscoveryRowKind::KeepBlogger => {
                        message!("linux.import.discovery.confirmmixedkeepbloggersized", "size" => formatted)
                    }
                    DiscoveryRowKind::Gemini => {
                        message!("linux.import.discovery.confirmmixedgeminisized", "size" => formatted)
                    }
                    _ => {
                        message!("linux.import.discovery.confirmregularautoremovesized", "size" => formatted)
                    }
                };
            }
            if matches!(
                row.kind,
                DiscoveryRowKind::Enex | DiscoveryRowKind::Chat | DiscoveryRowKind::Gemini
            ) {
                return message!("linux.import.discovery.confirmregularkeepablesized", "size" => formatted);
            }
            return message!("linux.import.discovery.confirmregularautoremovesized", "size" => formatted);
        }

        if row.kind == DiscoveryRowKind::Health {
            return text!("linux.import.discovery.confirmhealthunsized").to_owned();
        }
        if row.mixed {
            return match row.kind {
                DiscoveryRowKind::Keep => {
                    text!("linux.import.discovery.confirmmixedkeepunsized").to_owned()
                }
                DiscoveryRowKind::Blogger => {
                    text!("linux.import.discovery.confirmmixedbloggerunsized").to_owned()
                }
                DiscoveryRowKind::KeepBlogger => {
                    text!("linux.import.discovery.confirmmixedkeepbloggerunsized").to_owned()
                }
                DiscoveryRowKind::Gemini => {
                    text!("linux.import.discovery.confirmmixedgeminiunsized").to_owned()
                }
                _ => text!("linux.import.discovery.confirmregularautoremoveunsized").to_owned(),
            };
        }
        if matches!(
            row.kind,
            DiscoveryRowKind::Enex | DiscoveryRowKind::Chat | DiscoveryRowKind::Gemini
        ) {
            text!("linux.import.discovery.confirmregularkeepableunsized").to_owned()
        } else {
            text!("linux.import.discovery.confirmregularautoremoveunsized").to_owned()
        }
    }

    #[must_use]
    pub fn confirmation_primary_label(row: &ImportDiscoveryRow) -> &'static str {
        if effective_photos_notes_kind(row).is_some() {
            return text!("linux.import.discovery.confirmbtnsendentire");
        }
        if row.mixed {
            text!("linux.import.discovery.confirmbtnentire")
        } else {
            text!("linux.import.discovery.confirmbtnfile")
        }
    }

    #[must_use]
    pub fn issue_message_text(issue: DiscoveryIssue, folder: &str) -> String {
        match issue {
            DiscoveryIssue::Changed => text!("linux.import.discovery.issuechanged").to_owned(),
            DiscoveryIssue::Gone => {
                message!("linux.import.discovery.issuegone", "folder" => folder)
            }
            DiscoveryIssue::Unavailable => {
                text!("linux.import.discovery.issueunavailable").to_owned()
            }
            DiscoveryIssue::Access => text!("linux.import.discovery.issueaccess").to_owned(),
            DiscoveryIssue::Failed => text!("linux.import.discovery.issuefailed").to_owned(),
        }
    }

    #[must_use]
    pub fn mark_matches_destination(mark_words: Option<&[String; 2]>, destination: &str) -> bool {
        let Some(words) = mark_words else {
            return false;
        };
        let norm = |s: &str| {
            s.replace('\u{00B7}', " \u{00B7} ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        let joined = format!("{} \u{00B7} {}", words[0], words[1]);
        norm(&joined) == norm(destination)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportStatusSurface {
    pub pill_label: String,
    pub pill_mark: ImportPillMark,
    pub lead: String,
    pub soft: Option<String>,
    pub row_sub: Option<String>,
    pub row_accessible: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportPillMark {
    Good,
    Ring,
    Review,
    Sending,
}

/// Precedence for the paired, online status pill and status pane:
/// `ready to review` (`{n} ready to review` with orange bullseye) >
/// `sending` > `waiting` (`waiting > 0 || adding`) > `connected` (green).
/// Import faults belong exclusively to the Import tile and system tray, never
/// duplicated onto Status.
#[must_use]
pub fn import_status_surface(
    doc: Option<&crate::import::ImportDocument>,
    calm: Calm,
) -> ImportStatusSurface {
    import_status_surface_with_staged(doc, &[], calm)
}

/// What a connected journal with nothing waiting can be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calm {
    /// Something has gone in and nothing is kept back or refused.
    CaughtUp,
    /// Nothing has gone into this journal yet, or a refused item remains.
    NothingYet,
    /// A source keeps something that can't be sent yet.
    Holding,
}

impl Calm {
    #[must_use]
    pub fn of(delivery_confirmed: bool, holds_uncounted: bool, has_refused: bool) -> Self {
        if holds_uncounted {
            Self::Holding
        } else if !delivery_confirmed || has_refused {
            Self::NothingYet
        } else {
            Self::CaughtUp
        }
    }
}

/// Same precedence as [`import_status_surface`], incorporating deduplicated
/// journal-staged reviews whenever `doc` is available and healthy (`!doc.store_error`).
#[must_use]
pub fn import_status_surface_with_staged(
    doc: Option<&crate::import::ImportDocument>,
    catalog_reviews: &[crate::sources_catalog::CatalogStagedReview],
    calm: Calm,
) -> ImportStatusSurface {
    let Some(doc) = doc else {
        return calm_surface(calm);
    };
    let effective_calm = if calm == Calm::CaughtUp && (doc.store_error || doc.needs_attention > 0) {
        Calm::NothingYet
    } else {
        calm
    };
    if doc.store_error {
        return calm_surface(effective_calm);
    }
    let extra_staged = merge_staged_reviews(&doc.rows, catalog_reviews);
    let local_review_count = doc
        .ready_to_review
        .max(doc.rows.iter().filter(|r| is_local_review_row(r)).count() as u64);
    let review_count = local_review_count.saturating_add(extra_staged.len() as u64);
    if review_count > 0 && doc.waiting == 0 && !doc.sending {
        let pill_label = count_line("linux.import.reviewcount", review_count);
        let lead = solstone_i18n::cardinal(
            "linux.import.statusreadytoreview",
            review_count.min(i64::MAX as u64) as i64,
            &[(
                "display",
                solstone_i18n::Value::String(&grouped(review_count)),
            )],
        );
        let row_accessible = message!("linux.import.statusrow.a11y", "detail" => pill_label);
        return ImportStatusSurface {
            pill_label: pill_label.clone(),
            pill_mark: ImportPillMark::Review,
            lead,
            soft: Some(text!("linux.import.statusreadytoreviewsub").to_owned()),
            row_sub: Some(pill_label),
            row_accessible: Some(row_accessible),
        };
    }
    if doc.sending {
        let row_sub = text!("linux.import.sendingellipsis").to_owned();
        let row_accessible = message!("linux.import.statusrow.a11y", "detail" => row_sub);
        return ImportStatusSurface {
            pill_label: text!("linux.window.connected").to_owned(),
            pill_mark: ImportPillMark::Sending,
            lead: row_sub.clone(),
            soft: None,
            row_sub: Some(row_sub),
            row_accessible: Some(row_accessible),
        };
    }
    if doc.waiting > 0 || doc.adding {
        let row_sub = text!("linux.import.waitingdetail").to_owned();
        let row_accessible = message!("linux.import.statusrow.a11y", "detail" => row_sub);
        return ImportStatusSurface {
            pill_label: text!("linux.window.connected").to_owned(),
            pill_mark: ImportPillMark::Ring,
            lead: doc.recent.clone(),
            soft: None,
            row_sub: Some(row_sub),
            row_accessible: Some(row_accessible),
        };
    }
    calm_surface(effective_calm)
}

/// Connected, with nothing counted as waiting and nothing to do. It says the
/// journal has everything only when that is true.
fn calm_surface(calm: Calm) -> ImportStatusSurface {
    let (lead, soft, pill_mark) = match calm {
        Calm::CaughtUp => (
            text!("linux.window.allcaughtup"),
            Some(text!("linux.window.everythinginyourjournal")),
            ImportPillMark::Good,
        ),
        Calm::NothingYet => (
            text!("linux.window.connected"),
            Some(text!("linux.window.nothingwaitingtosync")),
            ImportPillMark::Good,
        ),
        Calm::Holding => (text!("linux.window.connected"), None, ImportPillMark::Ring),
    };
    ImportStatusSurface {
        pill_label: text!("linux.window.connected").to_owned(),
        pill_mark,
        lead: lead.to_owned(),
        soft: soft.map(str::to_owned),
        row_sub: None,
        row_accessible: None,
    }
}

/// Per-file accessible button labels for the import pane (shared & unit-tested).
#[must_use]
pub fn import_review_a11y(name: &str) -> String {
    message!("linux.import.reviewinjournal.a11y", "name" => name)
}

#[must_use]
pub fn import_send_again_a11y(name: &str) -> String {
    message!("linux.import.sendagain.a11y", "name" => name)
}

#[must_use]
pub fn import_remove_a11y(name: &str) -> String {
    message!("linux.import.remove.a11y", "name" => name)
}

#[must_use]
pub fn import_try_now_a11y(name: &str) -> String {
    message!("linux.import.trynow.a11y", "name" => name)
}

#[must_use]
pub fn import_cancel_a11y(name: &str) -> String {
    message!("linux.import.cancel.a11y", "name" => name)
}

#[must_use]
pub fn import_recent_row_a11y(name: &str, when: &str) -> String {
    import_recent_row_outcome_a11y(
        name,
        when,
        crate::import::RecentReceiptOutcome::Arrived,
        true,
    )
}

#[must_use]
pub fn import_recent_row_outcome_a11y(
    name: &str,
    when: &str,
    outcome: crate::import::RecentReceiptOutcome,
    openable: bool,
) -> String {
    match (outcome, openable) {
        (crate::import::RecentReceiptOutcome::Arrived, true) => {
            message!("linux.import.recentrow.a11y", "name" => name, "when" => when)
        }
        (crate::import::RecentReceiptOutcome::Arrived, false) => {
            message!("linux.import.recent.arrived.plain.a11y", "name" => name, "when" => when)
        }
        (crate::import::RecentReceiptOutcome::Completed, true) => {
            message!("linux.import.recent.complete.a11y", "name" => name, "when" => when)
        }
        (crate::import::RecentReceiptOutcome::Completed, false) => {
            message!("linux.import.recent.complete.plain.a11y", "name" => name, "when" => when)
        }
        (crate::import::RecentReceiptOutcome::Failed, true) => {
            message!("linux.import.recent.failed.a11y", "name" => name, "when" => when)
        }
        (crate::import::RecentReceiptOutcome::Failed, false) => {
            message!("linux.import.recent.failed.plain.a11y", "name" => name, "when" => when)
        }
    }
}

/// One steady background feeder on this computer evaluated for Home deck placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackgroundSourceFact {
    pub id: TileId,
    pub word: StateWord,
    /// True when the owner started setup and must finish a step (e.g. tmux move-in,
    /// Obsidian vault confirmation, screenshots lookback chooser).
    pub mid_setup: bool,
    /// Only meaningful for `TileId::Browsers`: true when a browser extension is
    /// connected, historical browser pages exist, held custody bytes exist, or
    /// browsers were already active this session.
    pub browsers_active: bool,
    /// True when the source is configured on disk or was active before the daemon
    /// stopped / became unavailable (keeps its place on Home without vanishing).
    pub configured_or_was_active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuietFoldHeader {
    AllRunning(usize),
    AllPaused(usize),
    Mixed { running: usize, paused: usize },
}

#[must_use]
pub fn quiet_fold_label(header: QuietFoldHeader) -> String {
    match header {
        QuietFoldHeader::AllRunning(count) => {
            format_count(count as u64, "linux.home.allrunningcount")
        }
        QuietFoldHeader::AllPaused(count) => {
            format_count(count as u64, "linux.home.allpausedcount")
        }
        QuietFoldHeader::Mixed { running, paused } => message!(
            "linux.home.runningpausedpair",
            "running" => format_count(running as u64, "linux.home.runningcount"),
            "paused" => format_count(paused as u64, "linux.home.pausedcount"),
        ),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeDeckPartition {
    /// Source tiles (plus `TileId::Import`) shown directly on the visible Home grid.
    pub visible: Vec<TileId>,
    /// Settled healthy steady background feeders tucked under the collapsible quiet fold.
    pub quiet: Vec<TileId>,
    /// Inactive steady background feeders kept inside `+ add more`.
    pub inactive_background: Vec<TileId>,
    /// Total count of active local sources on this computer.
    pub active_count: usize,
    pub quiet_header: Option<QuietFoldHeader>,
}

/// Partition Linux's real source deck for Active-Only Home + Quiet Fold:
/// - `TileId::Audio`, `TileId::Screen` and `TileId::Import` always remain visible on Home.
/// - While `service_answering == false` (`Checking`/`Stopped`/`Unavailable`), every
///   configured background feeder stays visible in place (never folded under
///   "running quietly" and never vanished).
/// - While `service_answering == true`, unconfigured/`off` steady background feeders
///   stay inside `+ add more`; once settled healthy background feeders exceed 2 OR
///   total active sources reach 5+, settled (`on`/`paused`) background feeders tuck
///   into the collapsible quiet fold while any `needs attention` or mid-setup source
///   stays promoted on the visible deck.
#[must_use]
pub fn partition_home_deck(
    service_answering: bool,
    screen_active: bool,
    audio_active: bool,
    background: &[BackgroundSourceFact],
) -> HomeDeckPartition {
    if !service_answering {
        let mut visible = vec![TileId::Audio, TileId::Screen];
        let mut inactive_background = Vec::new();
        for fact in background {
            if fact.configured_or_was_active {
                visible.push(fact.id);
            } else {
                inactive_background.push(fact.id);
            }
        }
        visible.push(TileId::Import);
        let active_count = usize::from(screen_active)
            + usize::from(audio_active)
            + visible.len().saturating_sub(3);
        return HomeDeckPartition {
            visible,
            quiet: Vec::new(),
            inactive_background,
            active_count,
            quiet_header: None,
        };
    }

    let mut settled = Vec::new();
    let mut promoted = Vec::new();
    let mut inactive_background = Vec::new();

    for fact in background {
        let is_active = if fact.id == TileId::Browsers {
            fact.word == StateWord::NeedsAttention
                || (matches!(fact.word, StateWord::On | StateWord::Paused) && fact.browsers_active)
                || (fact.word == StateWord::Checking && fact.configured_or_was_active)
        } else {
            matches!(
                fact.word,
                StateWord::On
                    | StateWord::Paused
                    | StateWord::SettingUp
                    | StateWord::NeedsAttention
            ) || fact.mid_setup
                || (fact.word == StateWord::Checking && fact.configured_or_was_active)
        };
        if !is_active {
            inactive_background.push(fact.id);
        } else if matches!(fact.word, StateWord::On | StateWord::Paused) {
            settled.push(*fact);
        } else {
            promoted.push(*fact);
        }
    }

    let active_count =
        usize::from(screen_active) + usize::from(audio_active) + promoted.len() + settled.len();
    let should_fold = settled.len() > 2 || (active_count >= 5 && !settled.is_empty());

    let mut visible = vec![TileId::Audio, TileId::Screen];
    for fact in background {
        let in_inactive = inactive_background.contains(&fact.id);
        let in_quiet = should_fold && settled.iter().any(|s| s.id == fact.id);
        if !in_inactive && !in_quiet {
            visible.push(fact.id);
        }
    }
    visible.push(TileId::Import);

    let (quiet, quiet_header) = if should_fold {
        let running = settled.iter().filter(|f| f.word == StateWord::On).count();
        let paused = settled
            .iter()
            .filter(|f| f.word == StateWord::Paused)
            .count();
        let header = if paused == 0 {
            QuietFoldHeader::AllRunning(running)
        } else if running == 0 {
            QuietFoldHeader::AllPaused(paused)
        } else {
            QuietFoldHeader::Mixed { running, paused }
        };
        (settled.into_iter().map(|f| f.id).collect(), Some(header))
    } else {
        (Vec::new(), None)
    };

    HomeDeckPartition {
        visible,
        quiet,
        inactive_background,
        active_count,
        quiet_header,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObsidianDiscoveryInput {
    pub service_answering: bool,
    pub obsidian_off: bool,
    pub obsidian_vault_ever_chosen: bool,
    pub found_vault_count: usize,
    pub paired_confirmed: bool,
    /// True once remote Obsidian status is verified (catalog returned `Ok` with
    /// `devices_unavailable == false`). Ignored when unpaired.
    pub remotes_verified: bool,
    pub remote_obsidian_present: bool,
    pub dismissed: bool,
}

/// Whether `catalog` indicates another paired device feeds Obsidian.
/// Fails safe (returns `true`) when `obsidian` has any `active_on` entry and `self_cid` is unknown.
#[must_use]
pub fn catalog_has_other_obsidian_device(
    catalog: &crate::sources_catalog::SourcesCatalog,
    self_cid: Option<&str>,
) -> bool {
    let Some(entry) = catalog
        .device_sources
        .iter()
        .find(|source| source.slug == "obsidian")
    else {
        return false;
    };
    let self_cid = self_cid.map(str::trim).filter(|cid| !cid.is_empty());
    match self_cid {
        Some(mine) => entry.active_on.iter().any(|cid| cid != mine),
        None => !entry.active_on.is_empty(),
    }
}

/// Show one calm dismissible Obsidian discovery card on Home only when:
/// - daemon is answering,
/// - Obsidian is currently off locally and was never previously configured on this computer,
/// - at least one local vault was found,
/// - not dismissed locally, and
/// - if paired, remote state was verified and confirms no other paired device feeds Obsidian.
#[must_use]
pub fn should_show_obsidian_discovery(input: ObsidianDiscoveryInput) -> bool {
    let remotes_clear = if input.paired_confirmed {
        input.remotes_verified && !input.remote_obsidian_present
    } else {
        true
    };
    input.service_answering
        && input.obsidian_off
        && !input.obsidian_vault_ever_chosen
        && input.found_vault_count > 0
        && remotes_clear
        && !input.dismissed
}

/// Body text for the calm Home Obsidian discovery card (1 vault vs N vaults).
#[must_use]
pub fn obsidian_discovery_body(vault_names: &[&str]) -> String {
    if vault_names.len() == 1 {
        message!("linux.home.discoveryobsidianone", "vault" => vault_names[0])
    } else {
        let count = vault_names.len() as u64;
        let display = grouped(count);
        solstone_i18n::cardinal(
            "linux.home.discoveryobsidianmany",
            clamp_cardinal(count),
            &[("display", solstone_i18n::Value::String(&display))],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_take_the_separators_of_their_language() {
        for (tag, count, mark) in [
            ("en-US", "1,843", "."),
            ("es-419", "1,843", "."),
            ("id", "1.843", ","),
            ("pt-BR", "1.843", ","),
            ("vi", "1.843", ","),
        ] {
            let locale = number_locale(tag);
            assert_eq!(1843.to_formatted_string(&locale), count, "{tag}");
            assert_eq!(locale.decimal(), mark, "{tag}");
        }
    }

    #[test]
    fn offline_line_never_leaves_the_pill_blank() {
        let plain =
            solstone_i18n::render(solstone_i18n::locale(), "linux.shared.tray.offline", &[]);
        assert_eq!(offline_line(None), plain);
        assert_eq!(offline_line(Some(0)), plain);
        assert_eq!(
            offline_line(Some(3)),
            count_line("linux.tray.offlinewaitingcount", 3)
        );
        assert!(!offline_line(None).is_empty());
    }
    use crate::desktop_session::SessionPresence;
    use crate::source_intake::Counter;
    use jiff::SignedDuration;
    use jiff::tz::Offset;

    fn rows(screen: u64, audio: u64, screen_last: Option<&str>) -> IntakeFile {
        IntakeFile::Rows(Box::new(IntakeRows {
            audio: Counter {
                total: audio,
                started: Some("2026-01-01".to_owned()),
                last: None,
            },
            screen: Counter {
                total: screen,
                started: Some("2025-03-03".to_owned()),
                last: screen_last.map(str::to_owned),
            },
            terminal: Counter {
                total: 0,
                started: None,
                last: None,
            },
            browsers: Counter {
                total: 0,
                started: None,
                last: None,
            },
            obsidian: Counter {
                total: 0,
                started: None,
                last: None,
            },
            screenshots: Counter {
                total: 0,
                started: None,
                last: None,
            },
            imports: Counter {
                total: 0,
                started: None,
                last: None,
            },
            folders: Counter {
                total: 0,
                started: None,
                last: None,
            },
        }))
    }

    #[test]
    fn screen_status_reads_the_screen_key_and_a_null_last_is_absent() {
        let swapped = rows(0, 3600, None);
        assert_eq!(screen_so_far(&swapped), ShownTotal::NothingYet);
        assert_eq!(
            audio_so_far(&swapped),
            ShownTotal::Amount("1 hour".to_owned())
        );
        let screen = rows(3600, 0, None);
        assert_eq!(
            screen_so_far(&screen),
            ShownTotal::Amount("1 hour".to_owned())
        );
        let now = crate::local_time::fixed(
            Offset::UTC
                .to_timestamp(jiff::civil::date(2026, 11, 10).at(15, 0, 0, 0))
                .unwrap(),
            Offset::UTC,
        );
        assert_eq!(screen_last(&screen, now), LastTaken::Absent);
        assert_eq!(screen_so_far(&IntakeFile::Missing), ShownTotal::NothingYet);
        assert_eq!(screen_so_far(&IntakeFile::Refused), ShownTotal::Hidden);
    }

    #[test]
    fn minute_floors_and_the_started_date() {
        assert_eq!(format_seconds(1), "less than a minute");
        assert_eq!(format_seconds(59), "less than a minute");
        assert_eq!(format_seconds(60), "1 minute");
        assert_eq!(format_seconds(90), "1 minute");
        assert_eq!(format_seconds(3599), "59 minutes");
        assert_eq!(format_seconds(3600), "1 hour");
        assert_eq!(format_seconds(7200), "2 hours");
        assert_eq!(format_seconds(3_600_000), "1,000 hours");
        assert_eq!(format_seconds(9_424_800), "2,618 hours");
        let today = jiff::civil::date(2026, 11, 10);
        assert_eq!(
            format_started("2025-03-03", today).as_deref(),
            Some("march 3, 2025")
        );
        assert_eq!(
            format_started("2026-03-03", today).as_deref(),
            Some("march 3")
        );
    }

    #[test]
    fn pages_and_notes_are_singular_at_one() {
        let empty = || Counter {
            total: 0,
            started: None,
            last: None,
        };
        let one = IntakeFile::Rows(Box::new(IntakeRows {
            audio: empty(),
            screen: empty(),
            terminal: empty(),
            browsers: Counter {
                total: 1,
                started: None,
                last: None,
            },
            obsidian: Counter {
                total: 1,
                started: None,
                last: None,
            },
            screenshots: Counter {
                total: 0,
                started: None,
                last: None,
            },
            imports: Counter {
                total: 1,
                started: None,
                last: None,
            },
            folders: Counter {
                total: 1,
                started: None,
                last: None,
            },
        }));
        assert_eq!(
            browsers_so_far(&one),
            ShownTotal::Amount("1 page".to_owned())
        );
        assert_eq!(
            obsidian_so_far(&one),
            ShownTotal::Amount("1 note".to_owned())
        );
        assert_eq!(
            imports_so_far(&one),
            ShownTotal::Amount("1 item".to_owned())
        );
        let many = IntakeFile::Rows(Box::new(IntakeRows {
            audio: empty(),
            screen: empty(),
            terminal: Counter {
                total: 0,
                started: None,
                last: None,
            },
            browsers: Counter {
                total: 2618,
                started: None,
                last: None,
            },
            obsidian: Counter {
                total: 412,
                started: None,
                last: None,
            },
            screenshots: Counter {
                total: 0,
                started: None,
                last: None,
            },
            imports: Counter {
                total: 1204,
                started: None,
                last: None,
            },
            folders: Counter {
                total: 142,
                started: None,
                last: None,
            },
        }));
        assert_eq!(
            browsers_so_far(&many),
            ShownTotal::Amount("2,618 pages".to_owned())
        );
        assert_eq!(
            obsidian_so_far(&many),
            ShownTotal::Amount("412 notes".to_owned())
        );
        assert_eq!(
            imports_so_far(&many),
            ShownTotal::Amount("1,204 items".to_owned())
        );
        assert_eq!(terminal_so_far(&many), ShownTotal::NothingYet);
    }

    #[test]
    fn a_new_journal_or_something_kept_back_is_not_called_caught_up() {
        assert_eq!(Calm::of(true, false, false), Calm::CaughtUp);
        assert_eq!(Calm::of(false, false, false), Calm::NothingYet);
        assert_eq!(Calm::of(true, false, true), Calm::NothingYet);
        assert_eq!(Calm::of(false, false, true), Calm::NothingYet);
        assert_eq!(Calm::of(true, true, false), Calm::Holding);
        assert_eq!(Calm::of(false, true, false), Calm::Holding);
        assert_eq!(Calm::of(true, true, true), Calm::Holding);
        assert_eq!(Calm::of(false, true, true), Calm::Holding);
        let idle = crate::import::ImportDocument::default();
        for doc in [None, Some(&idle)] {
            let pending = import_status_surface(doc, Calm::NothingYet);
            assert_eq!(pending.lead, text!("linux.window.connected"));
            assert_eq!(
                pending.soft.as_deref(),
                Some(text!("linux.window.nothingwaitingtosync"))
            );
            assert_eq!(pending.pill_mark, ImportPillMark::Good);
            let held = import_status_surface(doc, Calm::Holding);
            assert_eq!(held.lead, text!("linux.window.connected"));
            assert_eq!(held.soft, None);
            assert_eq!(held.pill_mark, ImportPillMark::Ring);
            let delivered = import_status_surface(doc, Calm::CaughtUp);
            assert_eq!(delivered.lead, text!("linux.window.allcaughtup"));
            assert_eq!(
                delivered.soft.as_deref(),
                Some(text!("linux.window.everythinginyourjournal"))
            );
            assert_eq!(delivered.pill_mark, ImportPillMark::Good);
        }

        // Ordinary import faults (store_error or needs_attention with waiting == 0)
        // downgrade CaughtUp to NothingYet without clobbering Holding precedence.
        for doc in [
            crate::import::ImportDocument {
                store_error: true,
                held: true,
                ..Default::default()
            },
            crate::import::ImportDocument {
                needs_attention: 1,
                waiting: 0,
                held: true,
                ..Default::default()
            },
        ] {
            let surface = import_status_surface_with_staged(Some(&doc), &[], Calm::CaughtUp);
            assert_eq!(surface.pill_mark, ImportPillMark::Good);
            assert_eq!(surface.lead, text!("linux.window.connected"));
            assert_eq!(
                surface.soft.as_deref(),
                Some(text!("linux.window.nothingwaitingtosync"))
            );
            assert_eq!(surface.row_sub, None);

            let held_surface = import_status_surface_with_staged(Some(&doc), &[], Calm::Holding);
            assert_eq!(held_surface.pill_mark, ImportPillMark::Ring);
            assert_eq!(held_surface.lead, text!("linux.window.connected"));
            assert_eq!(held_surface.soft, None);
        }
    }

    #[test]
    fn import_tile_and_status_pill_follow_worst_signal_wins() {
        use crate::import::{ImportDocument, ImportRow};

        // Daemon unavailable or idle -> quiet, no state word.
        let unavailable = import_tile_model(None, false);
        assert_eq!(unavailable.state, ImportTileState::Idle);
        assert_eq!(unavailable.state_label, None);
        assert_eq!(unavailable.sub_line, "files");

        let idle_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            ..Default::default()
        };
        let idle = import_tile_model(Some(&idle_doc), false);
        assert_eq!(idle.state, ImportTileState::Idle);
        assert_eq!(idle.state_label, None);
        assert_eq!(idle.sub_line, "files");
        let idle_status = import_status_surface(Some(&idle_doc), Calm::CaughtUp);
        assert_eq!(idle_status.pill_label, "connected");
        assert_eq!(idle_status.pill_mark, ImportPillMark::Good);
        assert_eq!(idle_status.row_sub, None);

        // Waiting -> online shows count, offline/unpaired shows waiting for your journal.
        let waiting_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            waiting: 2,
            held: true,
            rows: vec![
                ImportRow {
                    id: "1".into(),
                    name: "a.pdf".into(),
                    state: "waiting".into(),
                    ..Default::default()
                },
                ImportRow {
                    id: "2".into(),
                    name: "b.pdf".into(),
                    state: "waiting".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            import_tile_model(Some(&waiting_doc), false).sub_line,
            "2 waiting"
        );
        assert_eq!(
            import_tile_model(Some(&waiting_doc), true).sub_line,
            "waiting for your journal"
        );

        // Sending beats waiting.
        let sending_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            sending: true,
            held: true,
            rows: vec![ImportRow {
                id: "1".into(),
                name: "chatgpt-export.zip".into(),
                state: "sending".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let sending_tile = import_tile_model(Some(&sending_doc), false);
        assert_eq!(sending_tile.state, ImportTileState::Sending);
        assert_eq!(sending_tile.state_label, Some("sending"));
        assert_eq!(sending_tile.sub_line, "chatgpt-export.zip");
        assert_eq!(
            sending_tile.accessible_label,
            "import, sending. chatgpt-export.zip."
        );

        // Ready to review beats sending, shows non-green orange bullseye pill.
        let review_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            ready_to_review: 1,
            held: true,
            rows: vec![ImportRow {
                id: "1".into(),
                name: "export.zip".into(),
                state: "ready to review".into(),
                import_id: Some("20261121_181500".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let review_tile = import_tile_model(Some(&review_doc), false);
        assert_eq!(review_tile.state, ImportTileState::ReadyToReview);
        assert_eq!(review_tile.state_label, Some("ready to review"));
        assert_eq!(review_tile.sub_line, "export.zip");
        assert_eq!(
            review_tile.accessible_label,
            "import, ready to review. export.zip."
        );
        let review_status = import_status_surface(Some(&review_doc), Calm::CaughtUp);
        assert_eq!(review_status.pill_label, "1 ready to review");
        assert_eq!(review_status.pill_mark, ImportPillMark::Review);
        assert_eq!(review_status.lead, "1 import ready to review");
        assert_eq!(
            review_status.soft.as_deref(),
            Some("open import to review and start.")
        );
        assert_eq!(review_status.row_sub.as_deref(), Some("1 ready to review"));

        // Needs attention beats ready to review; pill avoids green connected without rolling up fault text.
        let attn_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            ready_to_review: 1,
            needs_attention: 1,
            held: true,
            rows: vec![
                ImportRow {
                    id: "1".into(),
                    name: "export.zip".into(),
                    state: "ready to review".into(),
                    ..Default::default()
                },
                ImportRow {
                    id: "2".into(),
                    name: "holiday.mov".into(),
                    state: "needs attention".into(),
                    reason: Some("your journal couldn't accept this.".into()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let attn_tile = import_tile_model(Some(&attn_doc), false);
        assert_eq!(attn_tile.state, ImportTileState::NeedsAttention);
        assert_eq!(attn_tile.state_label, Some("needs attention"));
        assert_eq!(attn_tile.sub_line, "holiday.mov");
        assert_eq!(
            attn_tile.accessible_label,
            "import, needs attention. holiday.mov."
        );
        // Status stays about reaching the journal (never duplicating source faults),
        // so ready_to_review shows on Status while fault-only stays calm connected.
        let attn_status = import_status_surface(Some(&attn_doc), Calm::CaughtUp);
        let expected_pill = count_line("linux.import.reviewcount", 1);
        assert_eq!(attn_status.pill_mark, ImportPillMark::Review);
        assert_eq!(attn_status.pill_label, expected_pill);
        assert_eq!(
            attn_status.lead,
            solstone_i18n::cardinal(
                "linux.import.statusreadytoreview",
                1,
                &[("display", solstone_i18n::Value::String("1"))]
            )
        );
        assert_eq!(attn_status.row_sub.as_deref(), Some(expected_pill.as_str()));

        let fault_only_doc = ImportDocument {
            needs_attention: 1,
            held: true,
            ..Default::default()
        };
        let fault_only_status = import_status_surface(Some(&fault_only_doc), Calm::CaughtUp);
        assert_eq!(
            fault_only_status.pill_label,
            text!("linux.window.connected")
        );
        assert_eq!(fault_only_status.pill_mark, ImportPillMark::Good);
        assert_eq!(fault_only_status.row_sub, None);

        // Per-file accessible button labels
        assert_eq!(
            import_review_a11y("export.zip"),
            "review export.zip in your journal"
        );
        assert_eq!(
            import_send_again_a11y("export.zip"),
            "send export.zip again to review"
        );
        assert_eq!(import_remove_a11y("holiday.mov"), "remove holiday.mov");
        assert_eq!(import_try_now_a11y("holiday.mov"), "try holiday.mov now");
        assert_eq!(import_cancel_a11y("archive.zip"), "cancel archive.zip");
        let outcomes = [
            crate::import::RecentReceiptOutcome::Arrived,
            crate::import::RecentReceiptOutcome::Completed,
            crate::import::RecentReceiptOutcome::Failed,
        ];
        assert_eq!(
            import_recent_row_a11y("notes.pdf", "4 min ago"),
            import_recent_row_outcome_a11y(
                "notes.pdf",
                "4 min ago",
                crate::import::RecentReceiptOutcome::Arrived,
                true,
            )
        );
        let mut openable_labels = Vec::new();
        let mut plain_labels = Vec::new();
        for outcome in outcomes {
            let openable = import_recent_row_outcome_a11y("notes.pdf", "4 min ago", outcome, true);
            let plain = import_recent_row_outcome_a11y("notes.pdf", "4 min ago", outcome, false);
            assert!(openable.contains("notes.pdf") && openable.contains("4 min ago"));
            assert!(plain.contains("notes.pdf") && plain.contains("4 min ago"));
            assert!(!openable.contains("linux.import.") && !plain.contains("linux.import."));
            assert_ne!(openable, plain);
            openable_labels.push(openable);
            plain_labels.push(plain);
        }
        assert_ne!(openable_labels[0], openable_labels[1]);
        assert_ne!(openable_labels[0], openable_labels[2]);
        assert_ne!(openable_labels[1], openable_labels[2]);
        assert_ne!(plain_labels[0], plain_labels[1]);
        assert_ne!(plain_labels[0], plain_labels[2]);
        assert_ne!(plain_labels[1], plain_labels[2]);
    }

    #[test]
    fn resumable_import_tile_and_size_formatter_track_confirmed_progress() {
        use crate::import::{ImportDocument, ImportRow};

        assert_eq!(format_transfer_bytes(0), "0 B");
        assert_eq!(format_transfer_bytes(512), "512 B");
        assert_eq!(format_transfer_bytes(16 * 1024), "16 KB");
        assert_eq!(format_transfer_bytes(16 * 1024 * 1024), "16.0 MB");
        assert_eq!(format_transfer_bytes(4 * 1024 * 1024 * 1024), "4.0 GB");

        let one_gib = 1024 * 1024 * 1024u64;
        let sending_single = ImportDocument {
            v: 1,
            paired_confirmed: true,
            sending: true,
            waiting: 1,
            held: true,
            rows: vec![ImportRow {
                id: "a".into(),
                name: "archive.zip".into(),
                state: "sending".into(),
                size_bytes: 4 * one_gib,
                resumable: true,
                bytes_sent: one_gib,
                bytes_total: 4 * one_gib,
                transfer_phase: Some("sending".into()),
                can_cancel: true,
                ..Default::default()
            }],
            ..Default::default()
        };
        let tile = import_tile_model(Some(&sending_single), false);
        assert_eq!(tile.state, ImportTileState::Sending);
        assert_eq!(tile.state_label, Some(text!("linux.import.sending")));
        assert!(tile.sub_line.contains("1.0 GB") && tile.sub_line.contains("4.0 GB"));

        let mut sending_with_queue = sending_single.clone();
        sending_with_queue.waiting = 3;
        sending_with_queue.rows.push(ImportRow {
            id: "b".into(),
            name: "more1.zip".into(),
            state: "waiting".into(),
            ..Default::default()
        });
        sending_with_queue.rows.push(ImportRow {
            id: "c".into(),
            name: "more2.zip".into(),
            state: "waiting".into(),
            ..Default::default()
        });
        let queued_tile = import_tile_model(Some(&sending_with_queue), false);
        assert_eq!(queued_tile.state, ImportTileState::Sending);
        assert!(queued_tile.sub_line.contains('2'));

        let mut checking_doc = sending_single.clone();
        checking_doc.rows[0].transfer_phase = Some("checking".into());
        checking_doc.rows[0].bytes_sent = 4 * one_gib;
        let checking_tile = import_tile_model(Some(&checking_doc), false);
        assert_eq!(checking_tile.state, ImportTileState::Sending);
        assert_eq!(
            checking_tile.state_label,
            Some(text!("linux.import.checkingfile"))
        );

        let paused_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            sending: false,
            waiting: 1,
            held: true,
            rows: vec![ImportRow {
                id: "a".into(),
                name: "archive.zip".into(),
                state: "waiting".into(),
                size_bytes: 4 * one_gib,
                resumable: true,
                bytes_sent: one_gib,
                bytes_total: 4 * one_gib,
                transfer_phase: Some("paused".into()),
                can_cancel: true,
                ..Default::default()
            }],
            ..Default::default()
        };
        let paused_tile = import_tile_model(Some(&paused_doc), true);
        assert_eq!(paused_tile.state, ImportTileState::Paused);
        assert_eq!(paused_tile.state_label, Some(text!("linux.import.paused")));
        assert!(paused_tile.sub_line.contains("1.0 GB") && paused_tile.sub_line.contains("4.0 GB"));

        // Worst-signal-wins: ready to review still outranks paused/sending.
        let mut mixed = paused_doc.clone();
        mixed.ready_to_review = 1;
        mixed.rows.push(ImportRow {
            id: "r".into(),
            name: "health.zip".into(),
            state: "ready to review".into(),
            ..Default::default()
        });
        assert_eq!(
            import_tile_model(Some(&mixed), false).state,
            ImportTileState::ReadyToReview
        );
    }

    #[test]
    fn relative_phrases_follow_the_locked_order() {
        let zone = Offset::from_seconds(-7 * 3600).unwrap();
        let now = crate::local_time::fixed(
            zone.to_timestamp(jiff::civil::date(2026, 11, 10).at(15, 0, 0, 0))
                .unwrap(),
            zone,
        );
        let phrase = |seconds: i64| {
            let then = crate::local_time::fixed(
                now.timestamp() - SignedDuration::from_secs(seconds),
                zone,
            );
            format_relative(
                &crate::local_time::rfc3339(&then, crate::local_time::Precision::AutoSi, false),
                &now,
            )
        };
        assert_eq!(phrase(30), "just now");
        assert_eq!(phrase(90), "1 min ago");
        assert_eq!(phrase(3600), "1 hour ago");
        assert_eq!(phrase(86_400), "yesterday");
        let at = now.timestamp().as_second() as f64 - 30.0;
        assert_eq!(relative_unix(at, &now).as_deref(), Some("just now"));
        assert_eq!(relative_unix(f64::NAN, &now), None);
    }

    #[test]
    fn the_page_total_names_the_day_it_started() {
        let today = jiff::civil::date(2026, 11, 10);
        assert_eq!(
            page_total_text(
                &ShownTotal::Amount("212 hours".to_owned()),
                Some("2026-03-03"),
                today
            )
            .as_deref(),
            Some("212 hours, since march 3")
        );
        assert_eq!(
            page_total_text(
                &ShownTotal::Amount("1 hour".to_owned()),
                Some("2025-03-03"),
                today
            )
            .as_deref(),
            Some("1 hour, since march 3, 2025")
        );
        assert_eq!(
            page_total_text(&ShownTotal::NothingYet, None, today).as_deref(),
            Some("nothing yet")
        );
        assert!(page_total_text(&ShownTotal::Hidden, None, today).is_none());
    }

    #[test]
    fn the_screen_switch_writes_desktop_capture_only() {
        assert_eq!(
            screen_switch_write(true),
            ScreenSwitchWrite {
                desktop_capture: true,
                writes_activity_only: false,
            }
        );
        assert!(!screen_switch_write(false).desktop_capture);
    }

    #[test]
    fn a_pause_holds_activity_unless_it_is_kept_on() {
        assert!(activity_running(true, false, false));
        assert!(!activity_running(true, true, false));
        assert!(activity_running(true, true, true));
        assert!(!activity_running(false, true, true));
        // Kept off through the pause, the paused screen tile does not say activity is on.
        let held = screen_tile(
            true,
            false,
            activity_running(true, true, false),
            true,
            false,
            TrayStatus::Paused,
        );
        assert_eq!(held.word, StateWord::Paused);
        assert_eq!(held.sub, ScreenSub::None);
        let kept = screen_tile(
            true,
            false,
            activity_running(true, true, true),
            true,
            false,
            TrayStatus::Paused,
        );
        assert_eq!(kept.sub, ScreenSub::ActivityStillOn);
    }

    #[test]
    fn screen_words_follow_the_switch_and_the_fault() {
        let idle = screen_tile(true, false, true, true, false, TrayStatus::Idle);
        assert_eq!(idle.word, StateWord::On);
        assert_eq!(idle.sub, ScreenSub::WithAudioAndActivity);
        let quiet = screen_tile(true, false, false, true, false, TrayStatus::Idle);
        assert_eq!(quiet.sub, ScreenSub::WithAudio);
        // Without audio, screen never falsely claims `with audio`.
        let no_audio_activity = screen_tile(true, false, true, false, false, TrayStatus::Recording);
        assert_eq!(no_audio_activity.word, StateWord::On);
        assert_eq!(no_audio_activity.sub, ScreenSub::WithActivityOnly);
        let no_audio_quiet = screen_tile(true, false, false, false, false, TrayStatus::Recording);
        assert_eq!(no_audio_quiet.word, StateWord::On);
        assert_eq!(no_audio_quiet.sub, ScreenSub::None);
        // NoDesktop / NotActive stay calm checking with no contradictory subline.
        let away = screen_tile(
            true,
            false,
            false,
            true,
            false,
            TrayStatus::Waiting(SessionPresence::NoDesktop),
        );
        assert_eq!(away.word, StateWord::Checking);
        assert_eq!(away.sub, ScreenSub::None);
        let recording = screen_tile(true, false, false, true, false, TrayStatus::Recording);
        assert_eq!(recording.word, StateWord::On);
        assert_eq!(recording.sub, ScreenSub::WithAudio);
        let paused = screen_tile(true, false, false, true, false, TrayStatus::Paused);
        assert_eq!(paused.word, StateWord::Paused);
        assert_eq!(paused.sub, ScreenSub::None);
        let paused_activity = screen_tile(true, false, true, true, false, TrayStatus::Paused);
        assert_eq!(paused_activity.word, StateWord::Paused);
        assert_eq!(paused_activity.sub, ScreenSub::ActivityStillOn);
        let off_while_paused = screen_tile(false, false, true, true, false, TrayStatus::Paused);
        assert_eq!(off_while_paused.word, StateWord::Off);
        assert_eq!(off_while_paused.sub, ScreenSub::ActivityStillOn);
        let off_quiet = screen_tile(false, false, false, true, false, TrayStatus::Idle);
        assert_eq!(off_quiet.word, StateWord::Off);
        assert_eq!(off_quiet.sub, ScreenSub::None);
        let fault = screen_tile(
            true,
            false,
            false,
            true,
            false,
            TrayStatus::Waiting(SessionPresence::Unreachable),
        );
        assert_eq!(fault.word, StateWord::NeedsAttention);
        assert_eq!(fault.sub, ScreenSub::DesktopUnreachable);
        let login = screen_tile(
            true,
            false,
            false,
            true,
            false,
            TrayStatus::Waiting(SessionPresence::LoginUnavailable),
        );
        assert_eq!(login.word, StateWord::NeedsAttention);
        assert_eq!(login.sub, ScreenSub::LoginUnavailable);
        let starting = screen_tile(true, false, true, true, false, TrayStatus::ScreenStarting);
        assert_eq!(starting.word, StateWord::Checking);
        assert_eq!(starting.sub, ScreenSub::WithAudioAndActivity);
        let starting_audio =
            screen_tile(true, false, false, true, false, TrayStatus::ScreenStarting);
        assert_eq!(starting_audio.word, StateWord::Checking);
        assert_eq!(starting_audio.sub, ScreenSub::WithAudio);
        let retrying = screen_tile(true, false, true, true, false, TrayStatus::ScreenRetrying);
        assert_eq!(retrying.word, StateWord::Checking);
        assert_eq!(retrying.sub, ScreenSub::WithAudioAndActivity);
        let retrying_audio =
            screen_tile(true, false, false, true, false, TrayStatus::ScreenRetrying);
        assert_eq!(retrying_audio.word, StateWord::Checking);
        assert_eq!(retrying_audio.sub, ScreenSub::WithAudio);
        let missing = screen_tile(
            true,
            false,
            true,
            true,
            false,
            TrayStatus::ScreenAttention(ScreenStartFault::MissingElements),
        );
        assert_eq!(missing.word, StateWord::NeedsAttention);
        assert_eq!(missing.sub, ScreenSub::MissingPlugin);
        let declined = screen_tile(
            true,
            false,
            true,
            true,
            false,
            TrayStatus::ScreenAttention(ScreenStartFault::PortalDeclined),
        );
        assert_eq!(declined.word, StateWord::NeedsAttention);
        assert_eq!(declined.sub, ScreenSub::SharingNotAllowed);
        let failed = screen_tile(
            true,
            false,
            true,
            true,
            false,
            TrayStatus::ScreenAttention(ScreenStartFault::StartFailed),
        );
        assert_eq!(failed.word, StateWord::NeedsAttention);
        assert_eq!(failed.sub, ScreenSub::StartFailed);
        let held = screen_tile(
            false,
            false,
            false,
            true,
            false,
            TrayStatus::Waiting(SessionPresence::Unreachable),
        );
        assert_eq!(held.word, StateWord::Off);
        assert_eq!(held.sub, ScreenSub::None);
        // `activity only`: screen and sound are off while activity keeps running, so
        // the tile reads off and says activity is still on.
        let activity = screen_tile(
            true,
            true,
            activity_running(true, false, false),
            true,
            false,
            TrayStatus::Idle,
        );
        assert_eq!(activity.word, StateWord::Off);
        assert!(activity.switch_on);
        assert_eq!(activity.sub, ScreenSub::ActivityStillOn);
        assert_ne!(activity.sub, ScreenSub::WithAudioAndActivity);
        // With activity itself off, `activity only` leaves nothing running.
        let none = screen_tile(
            true,
            true,
            activity_running(false, false, false),
            true,
            false,
            TrayStatus::Idle,
        );
        assert_eq!(none.sub, ScreenSub::None);
        // Activity write failure surfaces NeedsAttention even in activity-only mode.
        let act_fault = screen_tile(false, true, true, true, true, TrayStatus::Idle);
        assert_eq!(act_fault.word, StateWord::NeedsAttention);
        assert_eq!(act_fault.sub, ScreenSub::ActivityFailed);
    }

    #[test]
    fn a_down_daemon_needs_attention_and_a_browser_host_starts_at_checking() {
        assert_eq!(
            terminal_tile(true, false, EngineState::Running, false, false),
            StateWord::NeedsAttention
        );
        assert_eq!(
            terminal_daemon_reason(true, false),
            Some("terminal sessions can't start right now.")
        );
        assert_eq!(terminal_daemon_reason(false, false), None);
        assert_eq!(terminal_daemon_reason(true, true), None);
        assert_eq!(
            terminal_tile(false, false, EngineState::Running, false, false),
            StateWord::Off
        );
        assert_eq!(
            terminal_tile(true, true, EngineState::Off, false, false),
            StateWord::Off
        );
        assert_eq!(
            terminal_tile(true, true, EngineState::Paused, false, false),
            StateWord::Paused
        );
        assert_eq!(
            terminal_tile(true, true, EngineState::Running, false, false),
            StateWord::On
        );
        assert_eq!(
            terminal_tile(true, true, EngineState::Running, false, true),
            StateWord::Paused
        );
        assert_eq!(
            terminal_tile(true, true, EngineState::TmuxNotFound, false, true),
            StateWord::NeedsAttention
        );
        assert_eq!(
            terminal_tile(true, true, EngineState::WaitingForTmuxApp, false, false),
            StateWord::ReadyToSetUp
        );
        assert_eq!(
            terminal_tile(true, true, EngineState::Restarting, false, false),
            StateWord::Checking
        );
        assert_eq!(
            terminal_tile(true, true, EngineState::Restarting, true, false),
            StateWord::NeedsAttention
        );
        assert!(!browser_host_up(None, 1_000));
        assert!(!browser_host_up(Some(1_000), 1_000 + RUNNING_STALE_MS));
        assert!(browser_host_up(Some(1_000), 1_000 + RUNNING_STALE_MS - 1));
        assert_eq!(browsers_subline(&[]), None);
        assert_eq!(browsers_subline(&["Chrome"]).as_deref(), Some("Chrome"));
        assert_eq!(
            browsers_subline(&["Chrome", "Firefox"]).as_deref(),
            Some("Chrome, Firefox")
        );
        let host = |updated_at_ms, seen_report, room_full, capture_paused| BrowserHost {
            updated_at_ms,
            now_ms: 1_000 + RUNNING_STALE_MS,
            seen_report,
            room_full,
            capture_paused,
            configured: true,
            daemon_answering: true,
            stale_grace_elapsed: true,
        };
        let unconfigured = BrowserHost {
            configured: false,
            ..host(Some(1_000), true, false, false)
        };
        assert_eq!(browsers_tile(unconfigured), StateWord::ReadyToSetUp);
        assert_eq!(browser_host_reason(unconfigured), None);
        let wake_grace = BrowserHost {
            stale_grace_elapsed: false,
            ..host(Some(1_000), true, false, false)
        };
        assert_eq!(browsers_tile(wake_grace), StateWord::Checking);
        assert_eq!(browser_host_reason(wake_grace), None);
        let daemon_down = BrowserHost {
            daemon_answering: false,
            ..host(Some(1_000), true, false, false)
        };
        assert_eq!(browsers_tile(daemon_down), StateWord::Checking);
        let not_yet = host(None, false, false, false);
        assert_eq!(browsers_tile(not_yet), StateWord::Checking);
        assert_eq!(browser_host_reason(not_yet), None);
        let stale = host(Some(1_000), false, false, false);
        assert_eq!(browsers_tile(stale), StateWord::NeedsAttention);
        assert_eq!(
            browser_host_reason(stale),
            Some("browser pages can't start right now.")
        );
        let gone = host(None, true, false, false);
        assert_eq!(browsers_tile(gone), StateWord::NeedsAttention);
        assert_eq!(
            browser_host_reason(gone),
            Some("browser pages can't start right now.")
        );
        let fresh = BrowserHost {
            updated_at_ms: Some(1_000 + RUNNING_STALE_MS),
            now_ms: 1_000 + RUNNING_STALE_MS,
            seen_report: true,
            room_full: false,
            capture_paused: false,
            configured: true,
            daemon_answering: true,
            stale_grace_elapsed: false,
        };
        assert_eq!(browsers_tile(fresh), StateWord::On);
        assert_eq!(browser_host_reason(fresh), None);
        assert_eq!(
            browsers_tile(BrowserHost {
                room_full: true,
                capture_paused: true,
                ..fresh
            }),
            StateWord::NeedsAttention
        );
        let room_full_reason = browser_host_reason(BrowserHost {
            room_full: true,
            ..fresh
        });
        assert!(room_full_reason.is_some());
        assert!(!room_full_reason.unwrap().starts_with(' '));
        assert!(
            browser_detail_reason(BrowserHost {
                room_full: true,
                ..fresh
            })
            .is_some()
        );
        // Awake monotonic grace suppresses immediate suspend/resume wake false alarms.
        let mut grace = BrowserStaleGrace::default();
        let t0 = std::time::Instant::now();
        assert!(!grace.evaluate(true, true, Some(1_000), 600_000, true, t0));
        assert!(!grace.evaluate(
            true,
            true,
            Some(1_000),
            605_000,
            true,
            t0 + std::time::Duration::from_secs(5),
        ));
        assert!(grace.evaluate(
            true,
            true,
            Some(1_000),
            620_000,
            true,
            t0 + BROWSER_STALE_AWAKE_GRACE,
        ));
        assert_eq!(
            browsers_tile(BrowserHost {
                capture_paused: true,
                ..fresh
            }),
            StateWord::Paused
        );
        assert_eq!(state_label(StateWord::Checking), "checking…");
        assert_eq!(state_label(StateWord::NeedsAttention), "needs attention");
        assert!(
            state_label(StateWord::Off)
                .chars()
                .any(|ch| !ch.is_whitespace())
        );
        assert_eq!(
            screen_sub_label(ScreenSub::WithAudioAndActivity),
            Some("with audio and activity")
        );
    }

    #[test]
    fn obsidian_off_splits_three_ways_and_attention_is_one_row() {
        assert_eq!(
            obsidian_tile(ObsidianFacts {
                state: VaultState::Off,
                vaults_found: true,
                vault_chosen: false,
            }),
            StateWord::ReadyToSetUp
        );
        assert_eq!(
            obsidian_tile(ObsidianFacts {
                state: VaultState::Off,
                vaults_found: false,
                vault_chosen: false,
            }),
            StateWord::Off
        );
        assert_eq!(
            obsidian_tile(ObsidianFacts {
                state: VaultState::Off,
                vaults_found: true,
                vault_chosen: true,
            }),
            StateWord::Off
        );
        assert_eq!(
            obsidian_tile(ObsidianFacts {
                state: VaultState::On,
                vaults_found: true,
                vault_chosen: true,
            }),
            StateWord::On
        );
        assert_eq!(
            obsidian_tile(ObsidianFacts {
                state: VaultState::Checking,
                vaults_found: true,
                vault_chosen: false,
            }),
            StateWord::Checking
        );
        assert_eq!(
            obsidian_tile(ObsidianFacts {
                state: VaultState::Confirm,
                vaults_found: true,
                vault_chosen: false,
            }),
            StateWord::ReadyToSetUp
        );
        assert_eq!(
            obsidian_tile(ObsidianFacts {
                state: VaultState::Paused,
                vaults_found: true,
                vault_chosen: true,
            }),
            StateWord::Paused
        );
        assert_eq!(
            obsidian_tile(ObsidianFacts {
                state: VaultState::WaitingForJournalUpdate,
                vaults_found: true,
                vault_chosen: true,
            }),
            StateWord::SettingUp
        );
        assert_eq!(
            obsidian_tile(ObsidianFacts {
                state: VaultState::NeedsAttention,
                vaults_found: true,
                vault_chosen: true,
            }),
            StateWord::NeedsAttention
        );
        let words = [
            StateWord::On,
            StateWord::NeedsAttention,
            StateWord::NeedsAttention,
            StateWord::Off,
            StateWord::Off,
            StateWord::Off,
        ];
        assert_eq!(attention_tile(&words), Some(TileId::Terminal));
        assert!(header_shows_pause(false, false));
        assert!(header_shows_pause(true, true));
        assert!(!header_shows_pause(true, false));
    }

    #[test]
    fn a_full_date_reads_in_the_order_of_its_language() {
        assert_eq!(full_date_in("en-US", 2026, 12, 22), "december 22, 2026");
        for month in 1..=12 {
            let date = full_date_in("de", 2026, month, 22);
            let name = month_name("de", month);
            assert!(
                date.find("22").unwrap() < date.find(&name).unwrap(),
                "{date}"
            );
            assert!(date.ends_with("2026"), "{date}");
        }
    }

    #[test]
    fn greeting_bands_and_the_pause_line() {
        assert_eq!(greeting(4), "good evening");
        assert_eq!(greeting(5), "good morning");
        assert_eq!(greeting(11), "good morning");
        assert_eq!(greeting(12), "good afternoon");
        assert_eq!(greeting(16), "good afternoon");
        assert_eq!(greeting(17), "good evening");
        for loc in ["en-US", "de"] {
            assert_eq!(greeting_message_id_in(4, loc), "linux.shell.evening");
            assert_eq!(greeting_message_id_in(5, loc), "linux.shell.morning");
            assert_eq!(greeting_message_id_in(11, loc), "linux.shell.morning");
            assert_eq!(greeting_message_id_in(12, loc), "linux.shell.afternoon");
            assert_eq!(greeting_message_id_in(14, loc), "linux.shell.afternoon");
            assert_eq!(greeting_message_id_in(15, loc), "linux.shell.afternoon");
            assert_eq!(greeting_message_id_in(16, loc), "linux.shell.afternoon");
            assert_eq!(greeting_message_id_in(17, loc), "linux.shell.evening");
            assert_eq!(greeting_message_id_in(18, loc), "linux.shell.evening");
            assert_eq!(greeting_message_id_in(23, loc), "linux.shell.evening");
        }
        for loc in ["id", "id-ID", "in-ID", "id_ID"] {
            assert_eq!(greeting_message_id_in(4, loc), "linux.shell.evening");
            assert_eq!(greeting_message_id_in(5, loc), "linux.shell.morning");
            assert_eq!(greeting_message_id_in(11, loc), "linux.shell.morning");
            assert_eq!(greeting_message_id_in(12, loc), "linux.shell.afternoon");
            assert_eq!(greeting_message_id_in(14, loc), "linux.shell.afternoon");
            assert_eq!(greeting_message_id_in(15, loc), "linux.shell.lateafternoon");
            assert_eq!(greeting_message_id_in(16, loc), "linux.shell.lateafternoon");
            assert_eq!(greeting_message_id_in(17, loc), "linux.shell.lateafternoon");
            assert_eq!(greeting_message_id_in(18, loc), "linux.shell.evening");
            assert_eq!(greeting_message_id_in(23, loc), "linux.shell.evening");
        }
        for loc in ["vi", "vi-VN", "vi_VN"] {
            assert_eq!(greeting_message_id_in(4, loc), "linux.shell.evening");
            assert_eq!(greeting_message_id_in(5, loc), "linux.shell.morning");
            assert_eq!(greeting_message_id_in(12, loc), "linux.shell.afternoon");
            assert_eq!(greeting_message_id_in(17, loc), "linux.shell.afternoon");
            assert_eq!(greeting_message_id_in(18, loc), "linux.shell.evening");
        }
        let id_siang = solstone_i18n::render("id", "linux.shell.afternoon", &[]);
        let id_sore = solstone_i18n::render("id", "linux.shell.lateafternoon", &[]);
        assert!(!id_siang.is_empty() && !id_sore.is_empty() && id_siang != id_sore);
        for loc in ["en-US", "id", "de", "ja", "ko"] {
            let del = solstone_i18n::render(loc, "linux.technical.delete", &[]);
            let rem = solstone_i18n::render(loc, "linux.window.remove", &[]);
            assert!(
                !del.is_empty() && !rem.is_empty() && del != rem,
                "{loc}: {del} vs {rem}"
            );
        }
        assert_eq!(pause_line(PauseLeft::Seconds(61)), "paused, 2 min left");
        assert_eq!(
            pause_line(PauseLeft::Seconds(59)),
            "paused, less than a minute left"
        );
        assert_eq!(pause_line(PauseLeft::Seconds(60)), "paused, 1 min left");
        assert_eq!(
            pause_line(PauseLeft::UntilResume),
            "paused until you resume"
        );
    }

    #[test]
    fn each_source_that_needs_attention_gets_its_own_row() {
        let rows = menu_rows(MenuInput {
            words: [
                StateWord::NeedsAttention,
                StateWord::NeedsAttention,
                StateWord::Off,
                StateWord::Off,
                StateWord::Off,
                StateWord::Off,
            ],
            paused: false,
            journal_paired: false,
            journal_reachable: true,
        });
        let attention: Vec<_> = rows
            .iter()
            .filter(|row| matches!(row.id, MenuId::Attention(_)))
            .collect();
        assert_eq!(attention.len(), 2);
        assert_eq!(attention[0].id, MenuId::Attention(TileId::Screen));
        assert_eq!(attention[1].id, MenuId::Attention(TileId::Terminal));
        assert_eq!(
            menu_target(attention[0].id),
            Some(MenuTarget::Page(TileId::Screen))
        );
        assert_eq!(
            menu_target(attention[1].id),
            Some(MenuTarget::Page(TileId::Terminal))
        );
        assert_eq!(attention_label(TileId::Screen), "screen needs attention");
        assert_eq!(
            attention_label(TileId::Terminal),
            "terminal needs attention"
        );
        assert!(rows.iter().any(|row| row.id == MenuId::Pause));
        assert!(rows.iter().all(|row| row.id != MenuId::Resume));
        assert!(rows.iter().all(|row| row.id != MenuId::OpenJournal));
        assert!(
            rows.iter()
                .any(|row| row.id == MenuId::Status && !row.enabled)
        );

        let later = menu_rows(MenuInput {
            words: [
                StateWord::On,
                StateWord::NeedsAttention,
                StateWord::NeedsAttention,
                StateWord::Off,
                StateWord::Off,
                StateWord::Off,
            ],
            paused: true,
            journal_paired: true,
            journal_reachable: false,
        });
        assert_eq!(
            later
                .iter()
                .filter_map(|row| match row.id {
                    MenuId::Attention(tile) => Some(tile),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            vec![TileId::Terminal, TileId::Browsers]
        );
        assert!(later.iter().any(|row| row.id == MenuId::Resume));
        assert!(later.iter().all(|row| row.id != MenuId::Pause));
        let journal = later
            .iter()
            .find(|row| row.id == MenuId::OpenJournal)
            .unwrap();
        assert!(!journal.enabled);
        let open = menu_rows(MenuInput {
            words: [
                StateWord::Off,
                StateWord::Off,
                StateWord::Off,
                StateWord::Off,
                StateWord::Off,
                StateWord::Off,
            ],
            paused: false,
            journal_paired: true,
            journal_reachable: true,
        });
        assert!(
            open.iter()
                .any(|row| row.id == MenuId::OpenJournal && row.enabled)
        );
        assert!(
            open.iter()
                .all(|row| !matches!(row.id, MenuId::Attention(_)))
        );
        assert_eq!(
            pause_menu().map(|(label, _)| label),
            ["15 minutes", "30 minutes", "1 hour", "until I resume"]
        );
    }

    #[test]
    fn columns_follow_the_width_and_the_phone_keeps_the_shelf_button() {
        assert_eq!(width_class(1100), WidthClass::Full);
        assert_eq!(width_class(1099), WidthClass::Narrower);
        assert_eq!(width_class(720), WidthClass::Narrower);
        assert_eq!(width_class(719), WidthClass::Phone);
        assert_eq!(deck_columns(1180), 3);
        assert_eq!(deck_columns(1100), 3);
        assert_eq!(deck_columns(1099), 2);
        assert_eq!(deck_columns(720), 2);
        assert_eq!(deck_columns(719), 2);
        assert_eq!(deck_columns(400), 2);
        assert!(shelf_button(400));
        assert!(!shelf_button(1180));
    }

    #[test]
    fn home_deck_partition_keeps_active_only_folds_healthy_bg_promotes_faults_and_holds_when_stopped()
     {
        let make = |id, word, mid_setup, browsers_active, configured| BackgroundSourceFact {
            id,
            word,
            mid_setup,
            browsers_active,
            configured_or_was_active: configured,
        };

        // 0-active install: Screen, Audio and Import stay visible; unused Browsers stays in + add more.
        let fresh = partition_home_deck(
            true,
            false,
            false,
            &[
                make(TileId::Terminal, StateWord::Off, false, false, false),
                make(TileId::Browsers, StateWord::On, false, false, false),
                make(
                    TileId::Obsidian,
                    StateWord::ReadyToSetUp,
                    false,
                    false,
                    false,
                ),
                make(
                    TileId::Screenshots,
                    StateWord::ReadyToSetUp,
                    false,
                    false,
                    false,
                ),
                make(
                    TileId::Folders,
                    StateWord::ReadyToSetUp,
                    false,
                    false,
                    false,
                ),
            ],
        );
        assert_eq!(
            fresh.visible,
            vec![TileId::Audio, TileId::Screen, TileId::Import]
        );
        assert!(fresh.quiet.is_empty());
        assert_eq!(fresh.inactive_background.len(), 5);
        assert_eq!(fresh.active_count, 0);

        // Missing D-Bus sub-doc (Checking) on an unconfigured source does NOT promote it.
        let missing_doc = partition_home_deck(
            true,
            true,
            false,
            &[
                make(TileId::Terminal, StateWord::Off, false, false, false),
                make(TileId::Browsers, StateWord::Checking, false, false, false),
                make(TileId::Obsidian, StateWord::Checking, false, false, false),
                make(
                    TileId::Screenshots,
                    StateWord::Checking,
                    false,
                    false,
                    false,
                ),
                make(TileId::Folders, StateWord::Checking, false, false, false),
            ],
        );
        assert_eq!(
            missing_doc.visible,
            vec![TileId::Audio, TileId::Screen, TileId::Import]
        );
        assert!(missing_doc.quiet.is_empty());

        // Small active set (Screen + 2 healthy bg = 3 total): flat, no fold.
        let small = partition_home_deck(
            true,
            true,
            false,
            &[
                make(TileId::Terminal, StateWord::On, false, false, true),
                make(TileId::Browsers, StateWord::On, false, true, true),
                make(TileId::Obsidian, StateWord::Off, false, false, false),
                make(TileId::Screenshots, StateWord::Off, false, false, false),
                make(
                    TileId::Folders,
                    StateWord::ReadyToSetUp,
                    false,
                    false,
                    false,
                ),
            ],
        );
        assert_eq!(
            small.visible,
            vec![
                TileId::Audio,
                TileId::Screen,
                TileId::Terminal,
                TileId::Browsers,
                TileId::Import
            ]
        );
        assert!(small.quiet.is_empty());
        assert_eq!(small.quiet_header, None);

        // >2 healthy bg feeders -> folds into quiet fold with exact 3-state header.
        let all_running = partition_home_deck(
            true,
            true,
            false,
            &[
                make(TileId::Terminal, StateWord::On, false, false, true),
                make(TileId::Browsers, StateWord::On, false, true, true),
                make(TileId::Obsidian, StateWord::On, false, false, true),
                make(TileId::Screenshots, StateWord::On, false, false, true),
                make(TileId::Folders, StateWord::Off, false, false, false),
            ],
        );
        assert_eq!(
            all_running.visible,
            vec![TileId::Audio, TileId::Screen, TileId::Import]
        );
        assert_eq!(
            all_running.quiet,
            vec![
                TileId::Terminal,
                TileId::Browsers,
                TileId::Obsidian,
                TileId::Screenshots
            ]
        );
        assert_eq!(
            all_running.quiet_header,
            Some(QuietFoldHeader::AllRunning(4))
        );

        let all_paused = partition_home_deck(
            true,
            true,
            false,
            &[
                make(TileId::Terminal, StateWord::Paused, false, false, true),
                make(TileId::Browsers, StateWord::Paused, false, true, true),
                make(TileId::Obsidian, StateWord::Paused, false, false, true),
                make(TileId::Screenshots, StateWord::Off, false, false, false),
                make(TileId::Folders, StateWord::Off, false, false, false),
            ],
        );
        assert_eq!(all_paused.quiet_header, Some(QuietFoldHeader::AllPaused(3)));

        let mixed = partition_home_deck(
            true,
            true,
            false,
            &[
                make(TileId::Terminal, StateWord::On, false, false, true),
                make(TileId::Browsers, StateWord::On, false, true, true),
                make(TileId::Obsidian, StateWord::Paused, false, false, true),
                make(
                    TileId::Screenshots,
                    StateWord::NeedsAttention,
                    false,
                    false,
                    true,
                ),
                make(TileId::Folders, StateWord::Off, false, false, false),
            ],
        );
        // NeedsAttention promotes OUT of the quiet fold onto Home.
        assert_eq!(
            mixed.visible,
            vec![
                TileId::Audio,
                TileId::Screen,
                TileId::Screenshots,
                TileId::Import
            ]
        );
        assert_eq!(
            mixed.quiet,
            vec![TileId::Terminal, TileId::Browsers, TileId::Obsidian]
        );
        assert_eq!(
            mixed.quiet_header,
            Some(QuietFoldHeader::Mixed {
                running: 2,
                paused: 1,
            })
        );

        // Mid-setup flows stay promoted on Home, never hidden or folded.
        let mid_setup = partition_home_deck(
            true,
            true,
            false,
            &[
                make(TileId::Terminal, StateWord::ReadyToSetUp, true, false, true),
                make(TileId::Browsers, StateWord::On, false, true, true),
                make(TileId::Obsidian, StateWord::ReadyToSetUp, true, false, true),
                make(
                    TileId::Screenshots,
                    StateWord::ReadyToSetUp,
                    true,
                    false,
                    true,
                ),
                make(TileId::Folders, StateWord::On, false, false, true),
            ],
        );
        // Active count = 1 (screen) + 3 (mid_setup) + 2 (settled) = 6 >= 5 -> settled fold, mid_setup stay visible.
        assert_eq!(
            mid_setup.visible,
            vec![
                TileId::Audio,
                TileId::Screen,
                TileId::Terminal,
                TileId::Obsidian,
                TileId::Screenshots,
                TileId::Import,
            ]
        );
        assert_eq!(mid_setup.quiet, vec![TileId::Browsers, TileId::Folders]);

        // Daemon Stopped/Checking/Unavailable keeps configured feeders visible without folding.
        let stopped = partition_home_deck(
            false,
            false,
            false,
            &[
                make(TileId::Terminal, StateWord::NotRunning, false, false, true),
                make(TileId::Browsers, StateWord::NotRunning, false, false, true),
                make(TileId::Obsidian, StateWord::NotRunning, false, false, true),
                make(
                    TileId::Screenshots,
                    StateWord::NotRunning,
                    false,
                    false,
                    false,
                ),
                make(TileId::Folders, StateWord::NotRunning, false, false, false),
            ],
        );
        assert_eq!(
            stopped.visible,
            vec![
                TileId::Audio,
                TileId::Screen,
                TileId::Terminal,
                TileId::Browsers,
                TileId::Obsidian,
                TileId::Import,
            ]
        );
        assert!(stopped.quiet.is_empty());
        assert_eq!(stopped.quiet_header, None);
    }

    #[test]
    fn obsidian_discovery_gates_suppress_previous_setup_dismissal_and_unverified_or_present_remotes()
     {
        let base = ObsidianDiscoveryInput {
            service_answering: true,
            obsidian_off: true,
            obsidian_vault_ever_chosen: false,
            found_vault_count: 1,
            paired_confirmed: true,
            remotes_verified: true,
            remote_obsidian_present: false,
            dismissed: false,
        };
        assert!(should_show_obsidian_discovery(base));
        assert!(!should_show_obsidian_discovery(ObsidianDiscoveryInput {
            service_answering: false,
            ..base
        }));
        assert!(!should_show_obsidian_discovery(ObsidianDiscoveryInput {
            obsidian_off: false,
            ..base
        }));
        assert!(!should_show_obsidian_discovery(ObsidianDiscoveryInput {
            obsidian_vault_ever_chosen: true,
            ..base
        }));
        assert!(!should_show_obsidian_discovery(ObsidianDiscoveryInput {
            found_vault_count: 0,
            ..base
        }));
        assert!(!should_show_obsidian_discovery(ObsidianDiscoveryInput {
            remotes_verified: false,
            ..base
        }));
        assert!(!should_show_obsidian_discovery(ObsidianDiscoveryInput {
            remote_obsidian_present: true,
            ..base
        }));
        assert!(!should_show_obsidian_discovery(ObsidianDiscoveryInput {
            dismissed: true,
            ..base
        }));
        // Unpaired computer needs no remote verification.
        assert!(should_show_obsidian_discovery(ObsidianDiscoveryInput {
            paired_confirmed: false,
            remotes_verified: false,
            remote_obsidian_present: false,
            ..base
        }));

        // Catalog helper fails safe when self_cid is unknown.
        let catalog = crate::sources_catalog::SourcesCatalog {
            device_sources: vec![crate::sources_catalog::CatalogDeviceSource {
                slug: "obsidian".into(),
                active_on: vec!["sha256:other".into()],
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(catalog_has_other_obsidian_device(&catalog, None));
        assert!(catalog_has_other_obsidian_device(
            &catalog,
            Some("sha256:self")
        ));
        assert!(!catalog_has_other_obsidian_device(
            &catalog,
            Some("sha256:other")
        ));
    }

    #[test]
    fn staged_review_deduplication_and_store_consistency() {
        use crate::import::{ImportDocument, ImportRow};
        use crate::sources_catalog::CatalogStagedReview;

        let local = vec![
            ImportRow {
                id: "l1".into(),
                name: "export.zip".into(),
                state: "ready to review".into(),
                import_id: Some("20261204_100000".into()),
                ..Default::default()
            },
            ImportRow {
                id: "l2".into(),
                name: "expired.zip".into(),
                state: "waiting".into(),
                review_expired: true,
                import_id: Some("20261204_100001".into()),
                ..Default::default()
            },
            ImportRow {
                id: "l3".into(),
                name: "sending.zip".into(),
                state: "sending".into(),
                import_id: Some("20261204_100002".into()),
                ..Default::default()
            },
        ];
        let catalog = vec![
            CatalogStagedReview {
                id: "20261204_100000".into(),
                display_name: "Dup local review".into(),
                ..Default::default()
            },
            CatalogStagedReview {
                id: "20261204_100001".into(),
                display_name: "Dup expired flag".into(),
                ..Default::default()
            },
            CatalogStagedReview {
                id: "20261204_100002".into(),
                display_name: "Journal review while sending".into(),
                file_name: "other.zip".into(),
                thoughts: Some(12),
                days: Some(3),
                ..Default::default()
            },
            CatalogStagedReview {
                id: "20261204_100002".into(),
                display_name: "Dup within catalog".into(),
                ..Default::default()
            },
            CatalogStagedReview {
                id: "../bad".into(),
                display_name: "Invalid id".into(),
                ..Default::default()
            },
        ];

        let merged = merge_staged_reviews(&local, &catalog);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].id, "20261204_100002");

        // Fallback title when display_name and file_name are empty.
        assert_eq!(
            staged_review_title(&CatalogStagedReview {
                id: "20261204_120000".into(),
                ..Default::default()
            }),
            "20261204_120000"
        );
        assert!(!staged_review_detail(&merged[0]).is_empty());
        assert!(
            !staged_review_detail(&CatalogStagedReview {
                id: "20261204_120000".into(),
                ..Default::default()
            })
            .is_empty()
        );

        // When doc is None or store_error is true, extra_staged never elevates tile or status pill.
        assert_eq!(
            import_tile_model_with_staged(None, &merged, false).state,
            ImportTileState::Idle
        );
        assert_eq!(
            import_status_surface_with_staged(None, &merged, Calm::CaughtUp).pill_mark,
            ImportPillMark::Good
        );
        let store_err = ImportDocument {
            store_error: true,
            held: true,
            ..Default::default()
        };
        assert_eq!(
            import_tile_model_with_staged(Some(&store_err), &merged, false).state,
            ImportTileState::NeedsAttention
        );
        // Status stays focused on journal reachability and never duplicates import faults
        // or falls through `doc.held` into "waiting to go to your journal.".
        let store_err_surface =
            import_status_surface_with_staged(Some(&store_err), &merged, Calm::CaughtUp);
        assert_eq!(store_err_surface.pill_mark, ImportPillMark::Good);
        assert_eq!(store_err_surface.row_sub, None);

        let fault_only = ImportDocument {
            needs_attention: 1,
            held: true,
            ..Default::default()
        };
        let fault_surface =
            import_status_surface_with_staged(Some(&fault_only), &[], Calm::CaughtUp);
        assert_eq!(fault_surface.pill_mark, ImportPillMark::Good);
        assert_eq!(fault_surface.row_sub, None);

        // Healthy idle local doc + journal-only staged review elevates both tile and status pill.
        let healthy = ImportDocument {
            v: 1,
            paired_confirmed: true,
            ..Default::default()
        };
        let tile = import_tile_model_with_staged(Some(&healthy), &merged, false);
        assert_eq!(tile.state, ImportTileState::ReadyToReview);
        assert_eq!(tile.sub_line, "Journal review while sending");
        let surface = import_status_surface_with_staged(Some(&healthy), &merged, Calm::CaughtUp);
        assert_eq!(surface.pill_mark, ImportPillMark::Review);
    }

    #[test]
    fn obsidian_discovery_body_renders_single_and_plural_without_key_leak() {
        let one = obsidian_discovery_body(&["Field Notes"]);
        assert!(one.contains("Field Notes"));
        assert!(!one.contains("linux.home.discoveryobsidianone"));

        let many = obsidian_discovery_body(&["Field Notes", "Work"]);
        assert!(many.contains('2'));
        assert!(!many.contains("linux.home.discoveryobsidianmany"));
    }

    #[test]
    fn discovery_wire_json_round_trip_and_unknown_fields() {
        use discovery_model::*;
        let raw = r#"{
            "one_time": {
                "id": "chk-1",
                "location": "/home/alex/Downloads/",
                "phase": "partial",
                "last_success": 1765400100,
                "skipped": 3,
                "reasons": ["cloud", "limit"],
                "can_repeat": true,
                "overlaps_folders": true,
                "unknown_check_field": 42,
                "rows": [
                    {
                        "id": "r1",
                        "name": "big.enex",
                        "size": 2684354560,
                        "modified": 1765390000,
                        "kind": "enex",
                        "mixed": false,
                        "oversize": true,
                        "size_limit": 2147483648,
                        "dismissed": false,
                        "can_choose": false,
                        "gap": false,
                        "unknown_row_field": "ok"
                    }
                ]
            },
            "unseen": 2,
            "issue": "gone",
            "capability_issue": "offline",
            "default_unavailable_reason": "home",
            "unknown_top_level": true
        }"#;
        let state = parse_state(raw).expect("valid discovery JSON parses");
        assert_eq!(state.unseen, 2);
        assert_eq!(state.issue, Some(DiscoveryIssue::Gone));
        assert_eq!(
            state.capability_issue,
            Some(DiscoveryCapabilityIssue::Offline)
        );
        assert_eq!(
            state.default_unavailable_reason,
            Some(DiscoveryDefaultUnavailableReason::Home)
        );
        let one = state.one_time.as_ref().expect("one_time parsed");
        assert!(one.overlaps_folders);
        assert_eq!(folder_display_name(&one.location), "Downloads");
        assert_eq!(folder_display_name("/"), "/");
        assert_eq!(one.rows[0].size_limit, Some(2_147_483_648));
        assert_eq!(skipped_summary_kind(one), Some(SkippedSummaryKind::Limit));
        assert_eq!(format_binary_size(DEFAULT_TRANSFER_LIMIT_BYTES), "4 GiB");
        assert_eq!(format_binary_size(2_147_483_648), "2 GiB");

        let issues: std::collections::HashSet<String> = [
            DiscoveryIssue::Changed,
            DiscoveryIssue::Gone,
            DiscoveryIssue::Unavailable,
            DiscoveryIssue::Access,
            DiscoveryIssue::Failed,
        ]
        .into_iter()
        .map(|i| issue_message_text(i, "Downloads"))
        .collect();
        assert_eq!(issues.len(), 5);
    }

    #[test]
    fn discovery_tile_precedence_and_empty_split_rules() {
        use crate::import::{ImportDocument, ImportRow};
        use discovery_model::*;

        // When queue state is unavailable (None), fail closed to plain idle ("files").
        let no_doc = import_tile_model_with_discovery(None, &[], false, 3);
        assert_eq!(no_doc.state, ImportTileState::Idle);
        assert_eq!(no_doc.sub_line, text!("linux.window.files"));

        let idle_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            ..Default::default()
        };
        let idle_one = import_tile_model_with_discovery(Some(&idle_doc), &[], false, 1);
        assert_eq!(idle_one.sub_line, "1 possible export");
        assert_eq!(idle_one.accessible_label, "import, 1 possible export");

        let idle_unseen = import_tile_model_with_discovery(Some(&idle_doc), &[], false, 2);
        assert_eq!(idle_unseen.state, ImportTileState::Idle);
        assert_eq!(idle_unseen.state_label, None);
        assert_eq!(idle_unseen.sub_line, "2 possible exports");
        assert_eq!(idle_unseen.accessible_label, "import, 2 possible exports");
        assert!(!idle_unseen.sub_line.contains("linux.import."));
        assert!(!idle_unseen.accessible_label.contains("linux.import."));

        let idle_zero = import_tile_model_with_discovery(Some(&idle_doc), &[], false, 0);
        assert_eq!(idle_zero.sub_line, text!("linux.window.files"));

        // Every active status beats unseen discovery count (worst-signal-wins).
        let mk_import_row = |state: &str| ImportRow {
            id: "r1".into(),
            name: "export.zip".into(),
            state: state.into(),
            ..Default::default()
        };
        let attention_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            needs_attention: 1,
            rows: vec![mk_import_row("needs attention")],
            ..Default::default()
        };
        assert_eq!(
            import_tile_model_with_discovery(Some(&attention_doc), &[], false, 5).state,
            ImportTileState::NeedsAttention
        );
        let review_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            ready_to_review: 1,
            rows: vec![mk_import_row("ready to review")],
            ..Default::default()
        };
        assert_eq!(
            import_tile_model_with_discovery(Some(&review_doc), &[], false, 5).state,
            ImportTileState::ReadyToReview
        );
        let sending_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            rows: vec![mk_import_row("sending")],
            ..Default::default()
        };
        assert_eq!(
            import_tile_model_with_discovery(Some(&sending_doc), &[], false, 5).state,
            ImportTileState::Sending
        );
        let paused_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            rows: vec![ImportRow {
                resumable: true,
                bytes_sent: 512,
                bytes_total: 1024,
                transfer_phase: Some("paused".into()),
                ..mk_import_row("waiting")
            }],
            ..Default::default()
        };
        assert_eq!(
            import_tile_model_with_discovery(Some(&paused_doc), &[], false, 5).state,
            ImportTileState::Paused
        );
        let waiting_doc = ImportDocument {
            v: 1,
            paired_confirmed: true,
            waiting: 1,
            ..Default::default()
        };
        assert_eq!(
            import_tile_model_with_discovery(Some(&waiting_doc), &[], false, 5).state,
            ImportTileState::Waiting
        );

        let mk_row =
            |id: &str, part: Option<u32>, group_id: Option<&str>, gap: bool, dismissed: bool| {
                ImportDiscoveryRow {
                    id: id.to_owned(),
                    name: format!("{id}.zip"),
                    size: None,
                    modified: None,
                    kind: DiscoveryRowKind::Keep,
                    mixed: false,
                    oversize: false,
                    size_limit: None,
                    dismissed,
                    can_choose: true,
                    part,
                    gap,
                    group_id: group_id.map(str::to_owned),
                    includes_photos: false,
                    whole_zip_notes_kind: None,
                }
            };

        let rows = vec![
            mk_row("a2", Some(2), Some("g1"), true, false),
            mk_row("a3", Some(3), Some("g1"), true, false),
            mk_row("b1", Some(1), Some("g2"), false, false),
            mk_row("b2", Some(2), Some("g2"), false, true),
            mk_row("b3", Some(3), Some("g2"), false, false),
        ];
        let (grouped, dismissed) = group_check_rows(&rows);
        assert_eq!(dismissed.len(), 1);
        assert_eq!(grouped.len(), 2);
        if let GroupedActiveItem::Split(g1) = &grouped[0] {
            assert_eq!(g1.missing_parts, vec![1]);
            assert!(g1.has_gap);
        } else {
            panic!("expected split group 1");
        }
        if let GroupedActiveItem::Split(g2) = &grouped[1] {
            assert!(g2.missing_parts.is_empty());
            assert_eq!(g2.present_parts, vec![1, 2, 3]);
            assert!(!g2.has_gap);
        } else {
            panic!("expected split group 2");
        }

        // Size-absent inline confirmation copy has no double spaces
        let no_size = mk_row("u1", None, None, false, false);
        assert!(!confirmation_body_text(&no_size).contains("  "));

        // row_can_choose, TakeoutPhotos isolation, and whole-file confirmation boundaries
        let not_choosable = ImportDiscoveryRow {
            can_choose: false,
            ..mk_row("nc", None, None, false, false)
        };
        assert!(!row_can_choose(&not_choosable));
        let oversize_choosable = ImportDiscoveryRow {
            oversize: true,
            can_choose: true,
            ..mk_row("ov", None, None, false, false)
        };
        assert!(!row_can_choose(&oversize_choosable));
        let photos_row = ImportDiscoveryRow {
            kind: DiscoveryRowKind::TakeoutPhotos,
            mixed: true,
            can_choose: true,
            ..mk_row("tp", None, None, false, false)
        };
        assert!(row_can_choose(&photos_row));
        assert!(!row_kind_label(DiscoveryRowKind::TakeoutPhotos).is_empty());
        assert!(!row_kind_label_for_row(&photos_row).is_empty());
        assert!(!row_reason_text(&photos_row).is_empty());
        assert!(row_guarantee_text(&photos_row).is_some());
        assert!(row_mixed_caveat(&photos_row).is_some());
        assert_ne!(
            row_mixed_caveat(&photos_row),
            Some(text!("linux.import.discovery.mixedcaveattakeout"))
        );
        let cfm_photos = ImportDiscoveryConfirmation {
            id: "c-tp".into(),
            row_id: "tp".into(),
            destination: "amber · pine".into(),
            scope: DiscoveryConfirmationScope::WholeFile,
        };
        assert!(!can_render_whole_file_confirmation(
            &photos_row,
            Some(&cfm_photos)
        ));
        let cfm_oversize = ImportDiscoveryConfirmation {
            id: "c-ov".into(),
            row_id: "ov".into(),
            destination: "amber · pine".into(),
            scope: DiscoveryConfirmationScope::WholeFile,
        };
        assert!(!can_render_whole_file_confirmation(
            &oversize_choosable,
            Some(&cfm_oversize)
        ));

        // Small mixed Takeout with Photos: wire decode, dual-action, Case-B, post-accepted_notes, and fail-closed gating.
        let parsed_small = parse_state(
            r#"{
                "unseen": 0,
                "one_time": {
                    "id": "chk-sm",
                    "location": "/home/alex/Downloads",
                    "phase": "complete",
                    "rows": [
                        {
                            "id": "dual-keep",
                            "name": "takeout-small.zip",
                            "size": 18874368,
                            "kind": "takeout_photos",
                            "mixed": true,
                            "can_choose": true,
                            "includes_photos": true,
                            "whole_zip_notes_kind": "keep"
                        },
                        {
                            "id": "bad-kind",
                            "name": "takeout-bad.zip",
                            "kind": "takeout_photos",
                            "mixed": true,
                            "can_choose": true,
                            "includes_photos": true,
                            "whole_zip_notes_kind": "gemini"
                        },
                        {
                            "id": "single-numbered-001",
                            "name": "takeout-20261212T000000Z-001.zip",
                            "kind": "takeout_photos",
                            "mixed": true,
                            "can_choose": true,
                            "part": 1,
                            "gap": false,
                            "group_id": "g-single",
                            "includes_photos": true,
                            "whole_zip_notes_kind": "keep"
                        },
                        {
                            "id": "split-part-2",
                            "name": "takeout-20261212T000000Z-002.zip",
                            "kind": "takeout_photos",
                            "mixed": true,
                            "can_choose": true,
                            "part": 2,
                            "gap": false,
                            "group_id": "g-split",
                            "includes_photos": true,
                            "whole_zip_notes_kind": "keep"
                        },
                        {
                            "id": "gap-part-1",
                            "name": "takeout-20261212T000000Z-001.zip",
                            "kind": "takeout_photos",
                            "mixed": true,
                            "can_choose": true,
                            "part": 1,
                            "gap": true,
                            "group_id": "g-gap",
                            "includes_photos": true,
                            "whole_zip_notes_kind": "keep"
                        },
                        {
                            "id": "part-zero",
                            "name": "takeout-000.zip",
                            "kind": "takeout_photos",
                            "mixed": true,
                            "can_choose": true,
                            "part": 0,
                            "gap": false,
                            "includes_photos": true,
                            "whole_zip_notes_kind": "keep"
                        },
                        {
                            "id": "part-overflow",
                            "name": "takeout-1000.zip",
                            "kind": "takeout_photos",
                            "mixed": true,
                            "can_choose": true,
                            "part": 1000,
                            "gap": false,
                            "includes_photos": true,
                            "whole_zip_notes_kind": "keep"
                        },
                        {
                            "id": "case-b-kb",
                            "name": "takeout-kb.zip",
                            "size": 22000000,
                            "kind": "keep_blogger",
                            "mixed": false,
                            "can_choose": true,
                            "includes_photos": true,
                            "whole_zip_notes_kind": "keep_blogger"
                        },
                        {
                            "id": "case-b-part-zero",
                            "name": "takeout-kb-000.zip",
                            "kind": "keep",
                            "mixed": true,
                            "can_choose": true,
                            "part": 0,
                            "gap": false,
                            "includes_photos": true
                        },
                        {
                            "id": "case-b-part-overflow",
                            "name": "takeout-kb-1000.zip",
                            "kind": "keep",
                            "mixed": true,
                            "can_choose": true,
                            "part": 1000,
                            "gap": false,
                            "includes_photos": true
                        }
                    ]
                },
                "confirmation": {
                    "id": "cfm-sm",
                    "row_id": "dual-keep",
                    "destination": "amber · pine",
                    "scope": "whole_file_with_photos"
                }
            }"#,
        )
        .expect("small mixed state parses");
        let sm_rows = &parsed_small.one_time.as_ref().unwrap().rows;
        assert!(sm_rows[0].includes_photos);
        assert_eq!(
            sm_rows[0].whole_zip_notes_kind,
            Some(DiscoveryWholeZipNotesKind::Keep)
        );
        assert_eq!(sm_rows[1].whole_zip_notes_kind, None);
        assert_eq!(
            sm_rows[2].whole_zip_notes_kind,
            Some(DiscoveryWholeZipNotesKind::Keep)
        );
        assert_eq!(
            effective_photos_notes_kind(&sm_rows[2]),
            Some(DiscoveryWholeZipNotesKind::Keep)
        );
        assert_eq!(sm_rows[3].whole_zip_notes_kind, None);
        assert_eq!(sm_rows[4].whole_zip_notes_kind, None);
        assert_eq!(sm_rows[5].whole_zip_notes_kind, None);
        assert_eq!(sm_rows[6].whole_zip_notes_kind, None);
        assert!(sm_rows[7].includes_photos);
        assert_eq!(sm_rows[7].whole_zip_notes_kind, None);
        assert!(!row_can_choose(&sm_rows[8]));
        assert_eq!(row_mixed_caveat(&sm_rows[8]), None);
        assert!(!row_can_choose(&sm_rows[9]));
        assert_eq!(row_mixed_caveat(&sm_rows[9]), None);
        assert_eq!(
            parsed_small.confirmation.as_ref().unwrap().scope,
            DiscoveryConfirmationScope::WholeFileWithPhotos
        );

        let dual_row = &sm_rows[0];
        let case_b_row = &sm_rows[7];
        let mut post_accepted = dual_row.clone();
        post_accepted.whole_zip_notes_kind = None;
        let plain_keep = mk_row("plain-keep", None, None, false, false);
        let gemini_photos = ImportDiscoveryRow {
            kind: DiscoveryRowKind::Gemini,
            mixed: true,
            includes_photos: true,
            ..mk_row("gem-p", None, None, false, false)
        };

        // Fail-closed confirmation gate across all scopes and row types.
        assert!(can_render_whole_file_confirmation(
            dual_row,
            parsed_small.confirmation.as_ref()
        ));
        let cfm_dual_plain = ImportDiscoveryConfirmation {
            id: "c-dp".into(),
            row_id: dual_row.id.clone(),
            destination: "amber · pine".into(),
            scope: DiscoveryConfirmationScope::WholeFile,
        };
        assert!(!can_render_whole_file_confirmation(
            dual_row,
            Some(&cfm_dual_plain)
        ));
        assert!(!can_render_whole_file_confirmation(
            &post_accepted,
            parsed_small.confirmation.as_ref()
        ));
        let cfm_case_b_photos = ImportDiscoveryConfirmation {
            id: "c-bp".into(),
            row_id: case_b_row.id.clone(),
            destination: "amber · pine".into(),
            scope: DiscoveryConfirmationScope::WholeFileWithPhotos,
        };
        let cfm_case_b_plain = ImportDiscoveryConfirmation {
            scope: DiscoveryConfirmationScope::WholeFile,
            ..cfm_case_b_photos.clone()
        };
        assert!(can_render_whole_file_confirmation(
            case_b_row,
            Some(&cfm_case_b_photos)
        ));
        assert!(!can_render_whole_file_confirmation(
            case_b_row,
            Some(&cfm_case_b_plain)
        ));
        let cfm_plain_with_photos = ImportDiscoveryConfirmation {
            id: "c-pp".into(),
            row_id: plain_keep.id.clone(),
            destination: "amber · pine".into(),
            scope: DiscoveryConfirmationScope::WholeFileWithPhotos,
        };
        assert!(!can_render_whole_file_confirmation(
            &plain_keep,
            Some(&cfm_plain_with_photos)
        ));
        assert!(!row_can_choose(&gemini_photos));
        assert_eq!(row_mixed_caveat(&gemini_photos), None);
        let case_b_gap = ImportDiscoveryRow {
            part: Some(1),
            gap: true,
            ..case_b_row.clone()
        };
        assert_eq!(effective_photos_notes_kind(&case_b_gap), None);
        assert!(!row_can_choose(&case_b_gap));
        assert_eq!(row_mixed_caveat(&case_b_gap), None);
        let cfm_gem = ImportDiscoveryConfirmation {
            id: "c-gp".into(),
            row_id: gemini_photos.id.clone(),
            destination: "amber · pine".into(),
            scope: DiscoveryConfirmationScope::WholeFileWithPhotos,
        };
        assert!(!can_render_whole_file_confirmation(
            &gemini_photos,
            Some(&cfm_gem)
        ));
        let cfm_unknown = ImportDiscoveryConfirmation {
            id: "c-unk".into(),
            row_id: plain_keep.id.clone(),
            destination: "amber · pine".into(),
            scope: DiscoveryConfirmationScope::Unknown,
        };
        assert!(!can_render_whole_file_confirmation(
            &plain_keep,
            Some(&cfm_unknown)
        ));

        // Copy routing: dual-action suppresses unqualified Photos guarantee and uses dedicated keys.
        assert_eq!(row_guarantee_text(dual_row), None);
        assert_eq!(
            row_reason_text(dual_row),
            text!("linux.import.discovery.reasonphotoskeep")
        );
        assert_eq!(
            row_mixed_caveat(dual_row),
            Some(text!("linux.import.discovery.mixedcaveatphotosdualkeep"))
        );
        assert_eq!(
            confirmation_primary_label(dual_row),
            text!("linux.import.discovery.confirmbtnsendentire")
        );
        assert_eq!(
            confirmation_body_text(dual_row),
            message!(
                "linux.import.discovery.confirmwithphotoskeepsized",
                "size" => format_binary_size(dual_row.size.unwrap())
            )
        );
        assert!(!confirmation_body_text(dual_row).contains("  "));
        let dual_unsized = ImportDiscoveryRow {
            size: None,
            ..dual_row.clone()
        };
        assert_eq!(
            confirmation_body_text(&dual_unsized),
            text!("linux.import.discovery.confirmwithphotoskeepunsized")
        );
        let dual_blogger_sized = ImportDiscoveryRow {
            whole_zip_notes_kind: Some(DiscoveryWholeZipNotesKind::Blogger),
            ..dual_row.clone()
        };
        assert_eq!(
            confirmation_body_text(&dual_blogger_sized),
            message!(
                "linux.import.discovery.confirmwithphotosbloggersized",
                "size" => format_binary_size(dual_blogger_sized.size.unwrap())
            )
        );
        let dual_blogger_unsized = ImportDiscoveryRow {
            size: None,
            ..dual_blogger_sized
        };
        assert_eq!(
            confirmation_body_text(&dual_blogger_unsized),
            text!("linux.import.discovery.confirmwithphotosbloggerunsized")
        );
        let dual_not_choosable = ImportDiscoveryRow {
            can_choose: false,
            ..dual_row.clone()
        };
        assert_eq!(effective_photos_notes_kind(&dual_not_choosable), None);
        assert_eq!(
            row_guarantee_text(&dual_not_choosable),
            Some(text!("linux.window.takeoutphotos.discovery.guarantee"))
        );
        assert_eq!(
            row_mixed_caveat(&dual_not_choosable),
            Some(text!("linux.window.takeoutphotos.discovery.mixedcaveat"))
        );

        // Post-accepted_notes restores Photos-only guarantee, reason, and separate-export caveat.
        assert_eq!(
            row_guarantee_text(&post_accepted),
            Some(text!("linux.window.takeoutphotos.discovery.guarantee"))
        );
        assert_eq!(
            row_reason_text(&post_accepted),
            text!("linux.window.takeoutphotos.discovery.reasonphotos")
        );
        assert_eq!(
            row_mixed_caveat(&post_accepted),
            Some(text!("linux.window.takeoutphotos.discovery.mixedcaveat"))
        );

        // Case-B notes row renders Photos-bearing caveat even with mixed == false, and routes
        // confirmation_body_text to the Photos-inclusive keys (while plain_keep does not).
        assert_eq!(
            row_mixed_caveat(case_b_row),
            Some(text!(
                "linux.import.discovery.mixedcaveatphotosnoteskeepblogger"
            ))
        );
        assert_eq!(
            confirmation_primary_label(case_b_row),
            text!("linux.import.discovery.confirmbtnsendentire")
        );
        assert_eq!(
            confirmation_body_text(case_b_row),
            message!(
                "linux.import.discovery.confirmwithphotoskeepbloggersized",
                "size" => format_binary_size(case_b_row.size.unwrap())
            )
        );
        let case_b_unsized = ImportDiscoveryRow {
            size: None,
            ..case_b_row.clone()
        };
        assert_eq!(
            confirmation_body_text(&case_b_unsized),
            text!("linux.import.discovery.confirmwithphotoskeepbloggerunsized")
        );
        assert_eq!(
            confirmation_body_text(&plain_keep),
            text!("linux.import.discovery.confirmregularautoremoveunsized")
        );
        assert!(!explicit_notes_action_label(DiscoveryWholeZipNotesKind::Keep).is_empty());
        assert!(
            !explicit_notes_a11y_label(DiscoveryWholeZipNotesKind::KeepBlogger, "takeout.zip")
                .is_empty()
        );

        // All four empty/partial shapes distinct
        let clean = ImportDiscoveryCheck {
            id: "c1".into(),
            location: "/home/alex/Downloads".into(),
            phase: DiscoveryPhase::Complete,
            last_success: None,
            skipped: 0,
            reasons: vec![],
            can_repeat: true,
            overlaps_folders: false,
            rows: vec![],
        };
        assert_eq!(check_empty_kind(&clean), DiscoveryEmptyKind::EmptyClean);
        let partial = ImportDiscoveryCheck {
            phase: DiscoveryPhase::Partial,
            skipped: 2,
            ..clean.clone()
        };
        assert_eq!(check_empty_kind(&partial), DiscoveryEmptyKind::EmptyPartial);
        let all_dis = ImportDiscoveryCheck {
            rows: vec![mk_row("d1", None, None, false, true)],
            ..clean
        };
        assert_eq!(check_empty_kind(&all_dis), DiscoveryEmptyKind::AllDismissed);

        // Mark destination match handles both spaced and compact middot
        assert!(mark_matches_destination(
            Some(&["amber".to_owned(), "pine".to_owned()]),
            "amber · pine"
        ));
        assert!(mark_matches_destination(
            Some(&["amber".to_owned(), "pine".to_owned()]),
            "amber·pine"
        ));
        assert!(!mark_matches_destination(
            Some(&["amber".to_owned(), "pine".to_owned()]),
            "other · mark"
        ));

        // Optional top-level stopped and locked flags parse cleanly and distinguish locked-offline from unlocked-offline stop.
        let stopped_ack = parse_state(r#"{"unseen":0,"stopped":true}"#).unwrap();
        assert!(stopped_ack.stopped);
        assert!(!stopped_ack.locked);
        assert!(!is_state_locked_or_cleared(&stopped_ack));
        let unlocked_offline_stop =
            parse_state(r#"{"unseen":0,"capability_issue":"offline","stopped":true}"#).unwrap();
        assert!(unlocked_offline_stop.stopped);
        assert!(!unlocked_offline_stop.locked);
        assert!(!is_state_locked_or_cleared(&unlocked_offline_stop));
        let locked_offline =
            parse_state(r#"{"unseen":0,"capability_issue":"offline","locked":true}"#).unwrap();
        assert!(locked_offline.locked);
        assert!(!locked_offline.stopped);
        assert!(is_state_locked_or_cleared(&locked_offline));
        let locked_empty = parse_state(r#"{"unseen":0}"#).unwrap();
        assert!(!locked_empty.stopped);
        assert!(!locked_empty.locked);
        assert!(is_state_locked_or_cleared(&locked_empty));
    }

    #[test]
    fn tile_id_from_slug_allows_all_seven_sources_and_rejects_unknown() {
        for (slug, expected) in [
            ("screen", Some(TileId::Screen)),
            ("audio", Some(TileId::Audio)),
            ("terminal", Some(TileId::Terminal)),
            ("browsers", Some(TileId::Browsers)),
            ("obsidian", Some(TileId::Obsidian)),
            ("screenshots", Some(TileId::Screenshots)),
            ("folders", Some(TileId::Folders)),
            ("import", Some(TileId::Import)),
            ("unknown", None),
            ("", None),
            ("../screen", None),
        ] {
            assert_eq!(TileId::from_slug(slug), expected, "slug={slug:?}");
        }
    }

    #[test]
    fn terminal_reason_covers_ready_to_setup_restarting_and_missing_tmux() {
        use crate::terminal::state::EngineState;
        assert_eq!(
            terminal_reason(EngineState::WaitingForTmuxApp, false),
            Some(text!("linux.shell.terminalwaitinglegacy"))
        );
        assert_eq!(
            terminal_detail_reason(EngineState::WaitingForTmuxApp, false),
            Some(text!("linux.window.terminalwaitinglegacy"))
        );
        assert_eq!(terminal_reason(EngineState::Restarting, false), None);
        assert_eq!(terminal_detail_reason(EngineState::Restarting, false), None);
        assert_eq!(
            terminal_reason(EngineState::Restarting, true),
            Some(text!("linux.shell.terminalrestarting"))
        );
        assert_eq!(
            terminal_detail_reason(EngineState::Restarting, true),
            Some(text!("linux.window.terminalrestarting"))
        );
        assert_eq!(
            terminal_reason(EngineState::TmuxNotFound, false),
            Some(text!("linux.shell.terminaltmuxmissing"))
        );
        assert_eq!(
            terminal_detail_reason(EngineState::TmuxNotFound, false),
            Some(text!("linux.window.terminaltmuxmissing"))
        );
        assert_eq!(terminal_reason(EngineState::Off, true), None);
        assert_eq!(terminal_reason(EngineState::Running, true), None);
    }

    #[test]
    fn agent_session_visibility_and_tile_words_cover_all_five_flags() {
        let empty = AgentSessionSourceStatus::default();
        assert!(!empty.is_visible(false));
        assert!(empty.is_visible(true));
        assert!(
            AgentSessionSourceStatus {
                detected: true,
                ..empty
            }
            .is_visible(false)
        );
        assert!(
            AgentSessionSourceStatus {
                enabled: true,
                ..empty
            }
            .is_visible(false)
        );
        assert!(
            AgentSessionSourceStatus {
                busy: true,
                ..empty
            }
            .is_visible(false)
        );
        assert!(
            AgentSessionSourceStatus {
                pending: 1,
                ..empty
            }
            .is_visible(false)
        );
        assert!(
            AgentSessionSourceStatus {
                error: true,
                ..empty
            }
            .is_visible(false)
        );

        assert_eq!(
            agent_session_tile_word(
                AgentSessionSourceStatus {
                    detected: true,
                    ..empty
                },
                false,
                false,
                false
            ),
            StateWord::ReadyToSetUp
        );
        assert_eq!(
            agent_session_tile_word(
                AgentSessionSourceStatus {
                    detected: true,
                    busy: true,
                    ..empty
                },
                false,
                false,
                false
            ),
            StateWord::SettingUp
        );
        assert_eq!(
            agent_session_tile_word(
                AgentSessionSourceStatus {
                    detected: true,
                    pending: 3,
                    ..empty
                },
                false,
                false,
                false
            ),
            StateWord::SettingUp
        );
        assert_eq!(
            agent_session_tile_word(
                AgentSessionSourceStatus {
                    detected: true,
                    enabled: true,
                    ..empty
                },
                false,
                false,
                false
            ),
            StateWord::On
        );
        assert_eq!(
            agent_session_tile_word(
                AgentSessionSourceStatus {
                    detected: true,
                    enabled: true,
                    ..empty
                },
                true,
                false,
                false
            ),
            StateWord::Paused
        );
        assert_eq!(
            agent_session_tile_word(
                AgentSessionSourceStatus {
                    detected: true,
                    enabled: true,
                    error: true,
                    ..empty
                },
                true,
                false,
                false
            ),
            StateWord::NeedsAttention
        );
        assert_eq!(
            agent_session_tile_word(
                AgentSessionSourceStatus {
                    detected: true,
                    enabled: true,
                    ..empty
                },
                false,
                false,
                true
            ),
            StateWord::NeedsAttention
        );
        assert_eq!(TileId::from_slug("claude_code"), Some(TileId::ClaudeCode));
        assert_eq!(TileId::from_slug("codex"), Some(TileId::Codex));
        assert_eq!(TileId::ClaudeCode.slug(), "claude_code");
        assert_eq!(TileId::Codex.slug(), "codex");
        let one = agent_session_waiting_label(1);
        let many = agent_session_waiting_label(4);
        assert_ne!(one, "linux.agents.waiting");
        assert_ne!(many, "linux.agents.waiting");
        assert!(one.contains('1'));
        assert!(many.contains('4'));
    }

    #[test]
    fn terminal_source_visibility_requires_socket_or_active_state() {
        assert!(!terminal_source_visible(false, false, StateWord::Off));
        assert!(!terminal_source_visible(
            false,
            false,
            StateWord::NotRunning
        ));
        assert!(!terminal_source_visible(
            false,
            false,
            StateWord::Unavailable
        ));
        assert!(terminal_source_visible(true, false, StateWord::Off));
        assert!(terminal_source_visible(false, true, StateWord::Off));
        assert!(terminal_source_visible(false, false, StateWord::On));
        assert!(terminal_source_visible(
            false,
            false,
            StateWord::NeedsAttention
        ));
    }
}
