// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::shell_model::{self, PauseLeft};
use crate::sync_health::HealthState;
use crate::tray_model::TrayModel;
use ksni::menu::{MenuItem, StandardItem, SubMenu};
use ksni::{Category, Icon, Status, ToolTip, Tray};
use solstone_i18n::text;
use std::sync::mpsc::Sender;

mod generated {
    include!(concat!(env!("OUT_DIR"), "/tray_icons.rs"));
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    #[cfg(feature = "glow")]
    Glow,
    Control(Control),
    Pause(u64),
    PauseIndefinite,
    Resume,
    OpenJournal,
    OpenUrl(&'static str),
    ReportProblem(crate::tray_model::TrayStatus, crate::about::AboutBlock),
    CopyAbout(crate::about::AboutBlock),
    OpenConfig,
    CopyInstructions,
    /// The owner's desktop-capture switch, already saved.
    SetDesktopCapture(bool, bool),
    /// Owner asked to retry starting screen intake right away.
    RetryScreen,
    Quit,
}

/// An acknowledged pause (seconds, zero for indefinite) or resume (None).
#[derive(Clone, Debug)]
pub struct Control {
    pub pause: Option<u64>,
    deadline: std::time::Instant,
    reply: std::sync::Arc<std::sync::mpsc::SyncSender<bool>>,
}

impl PartialEq for Control {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.reply, &other.reply)
    }
}
impl Eq for Control {}

impl Control {
    pub(crate) fn request(sender: &Sender<TrayCommand>, pause: Option<u64>) -> bool {
        let (reply, answer) = std::sync::mpsc::sync_channel(1);
        let bound = std::time::Duration::from_secs(4);
        let command = Self {
            pause,
            deadline: std::time::Instant::now() + bound,
            reply: std::sync::Arc::new(reply),
        };
        sender.send(TrayCommand::Control(command)).is_ok() && answer.recv_timeout(bound) == Ok(true)
    }

    pub(crate) fn apply(self, action: impl FnOnce(Option<u64>) -> bool) {
        // A late stop is still useful. A late start after a timeout is unsafe.
        let ok = (self.pause.is_some() || std::time::Instant::now() < self.deadline)
            && action(self.pause);
        let _ = self.reply.try_send(ok);
    }
}

pub struct KsniTray {
    pub model: TrayModel,
    pub commands: Sender<TrayCommand>,
    pub watcher: Option<tokio::sync::watch::Sender<bool>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RenderedJournalRow {
    Hidden,
    ConfirmMark,
    Open { enabled: bool },
    Create,
}

/// Projection of `TrayModel` containing every field `KsniTray` actually renders.
/// Comparing projections avoids waking `handle.update()` on unread fields such as
/// raw per-second pause countdowns or cache size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RenderedTray {
    needs_attention: bool,
    icon: String,
    tooltip: String,
    attention_sources: Vec<crate::shell_model::TileId>,
    status_line: String,
    #[cfg(feature = "glow")]
    glow_available: bool,
    pause_visible: bool,
    resume_visible: bool,
    journal_row: RenderedJournalRow,
}

pub(crate) fn rendered_projection(model: &TrayModel) -> RenderedTray {
    let journal_row = if model.health_state == HealthState::JournalMarkHeld {
        RenderedJournalRow::ConfirmMark
    } else if journal_paired(model.health_state) {
        RenderedJournalRow::Open {
            enabled: model.open_journal_enabled,
        }
    } else if model.health_state == HealthState::PairingRequired {
        RenderedJournalRow::Create
    } else {
        RenderedJournalRow::Hidden
    };
    RenderedTray {
        needs_attention: model.sni_status == "NeedsAttention",
        icon: model.icon.clone(),
        tooltip: model.tooltip.clone(),
        attention_sources: model.attention_sources.clone(),
        status_line: menu_status_line(model),
        #[cfg(feature = "glow")]
        glow_available: model.glow_available,
        pause_visible: model.pause_visible,
        resume_visible: model.resume_visible,
        journal_row,
    }
}
fn item<T: Tray>(label: impl Into<String>, enabled: bool) -> MenuItem<T> {
    StandardItem {
        label: label.into(),
        enabled,
        ..Default::default()
    }
    .into()
}
fn journal_paired(state: HealthState) -> bool {
    !matches!(
        state,
        HealthState::PairingRequired | HealthState::NotReported
    )
}

/// The disabled status row. A timed pause uses the time-left line. Offline is never
/// blank: the word alone, or the count when one is known.
pub(crate) fn menu_status_line(model: &TrayModel) -> String {
    if model.resume_visible {
        return if model.pause_seconds > 0 {
            shell_model::pause_line(PauseLeft::Seconds(model.pause_seconds as u32))
        } else {
            shell_model::pause_line(PauseLeft::UntilResume)
        };
    }
    match model.health_state {
        HealthState::PairingRequired | HealthState::NotReported => {
            text!("linux.tray.notpaired").to_string()
        }
        HealthState::Syncing => match model.waiting_count {
            Some(count) if count > 0 => shell_model::count_line("linux.pill.syncingcount", count),
            _ => text!("linux.copy.syncingjournal").to_string(),
        },
        HealthState::Waiting => match model.waiting_count {
            Some(count) if count > 0 => {
                shell_model::count_line("linux.tray.connectedwaitingcount", count)
            }
            _ => text!("linux.tray.connectedwaitingunconfirmed").to_string(),
        },
        HealthState::Connected if model.import_held => model.sync.clone(),
        HealthState::Connected
            if model.delivery_confirmed && !model.holds_uncounted && !model.has_refused =>
        {
            text!("linux.tray.connectedallcaughtup").to_string()
        }
        HealthState::Connected => text!("linux.shared.copy.connected").to_string(),
        HealthState::Offline => shell_model::offline_line(model.waiting_count),
        HealthState::Connecting | HealthState::ListenerReady => {
            text!("linux.tray.connecting").to_string()
        }
        _ => {
            if model.sync.is_empty() {
                text!("linux.tray.connecting").to_string()
            } else {
                model.sync.clone()
            }
        }
    }
}

fn action(label: &str, command: TrayCommand) -> StandardItem<KsniTray> {
    StandardItem {
        label: label.into(),
        activate: Box::new(move |tray| {
            let _ = tray.commands.send(command.clone());
        }),
        ..Default::default()
    }
}

impl Tray for KsniTray {
    /// A click opens this menu. The item does not handle activation itself.
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "solstone-observer".into()
    }
    fn category(&self) -> Category {
        Category::SystemServices
    }
    fn title(&self) -> String {
        text!("linux.metadata.name").into()
    }
    fn status(&self) -> Status {
        if self.model.sni_status == "NeedsAttention" {
            Status::NeedsAttention
        } else {
            Status::Active
        }
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        let data = match self.model.icon.as_str() {
            "healthy" => generated::HEALTHY,
            "attention" => generated::ATTENTION,
            "paused" => generated::PAUSED,
            "offline" => generated::OFFLINE,
            "error" => generated::ERROR,
            "connecting" => generated::CONNECTING,
            _ => generated::OFFLINE,
        };
        vec![Icon {
            width: 64,
            height: 64,
            data: data.to_vec(),
        }]
    }
    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: text!("linux.metadata.name").into(),
            description: self.model.tooltip.clone(),
            ..Default::default()
        }
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut rows: Vec<MenuItem<Self>> = Vec::new();
        for &tile in &self.model.attention_sources {
            let slug = tile.slug();
            rows.push(
                StandardItem {
                    label: shell_model::attention_label(tile),
                    activate: Box::new(move |_: &mut KsniTray| {
                        crate::cli::spawn_source_window_from_tray(slug);
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        rows.push(item(menu_status_line(&self.model), false));
        #[cfg(feature = "glow")]
        if crate::glow::action("available").is_some() {
            rows.push(
                StandardItem {
                    label: text!("linux.glow.menu.item").into(),
                    activate: Box::new(|_: &mut KsniTray| {
                        crate::glow::action("tray");
                    }),
                    ..Default::default()
                }
                .into(),
            )
        }
        if self.model.pause_visible {
            rows.push(
                SubMenu {
                    label: text!("linux.copy.pause").into(),
                    submenu: vec![
                        action(text!("linux.tray.n15minutes"), TrayCommand::Pause(900)).into(),
                        action(text!("linux.tray.n30minutes"), TrayCommand::Pause(1800)).into(),
                        action(text!("linux.tray.n1hour"), TrayCommand::Pause(3600)).into(),
                        action(
                            text!("linux.tray.untiliresume"),
                            TrayCommand::PauseIndefinite,
                        )
                        .into(),
                    ],
                    ..Default::default()
                }
                .into(),
            );
        }
        if self.model.resume_visible {
            rows.push(
                StandardItem {
                    label: text!("linux.tray.resume").into(),
                    activate: Box::new(|tray: &mut KsniTray| {
                        let _ = tray.commands.send(TrayCommand::Resume);
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        rows.push(
            StandardItem {
                label: text!("linux.tray.opensettings").into(),
                activate: Box::new(|_: &mut KsniTray| {
                    crate::cli::spawn_settings_window_from_tray();
                }),
                ..Default::default()
            }
            .into(),
        );
        if self.model.health_state == HealthState::JournalMarkHeld {
            rows.push(
                StandardItem {
                    label: text!("linux.copy.confirmyourjournalsmark").into(),
                    activate: Box::new(|_: &mut KsniTray| {
                        crate::cli::spawn_journal_window_from_tray();
                    }),
                    ..Default::default()
                }
                .into(),
            );
        } else if journal_paired(self.model.health_state) {
            rows.push(
                StandardItem {
                    label: text!("linux.tray.openjournal").into(),
                    enabled: self.model.open_journal_enabled,
                    activate: Box::new(|tray: &mut KsniTray| {
                        let _ = tray.commands.send(TrayCommand::OpenJournal);
                    }),
                    ..Default::default()
                }
                .into(),
            );
        } else if self.model.health_state == HealthState::PairingRequired {
            rows.push(
                StandardItem {
                    label: text!("linux.welcome.create").into(),
                    activate: Box::new(|_: &mut KsniTray| {
                        crate::cli::spawn_create_journal_window_from_tray();
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        rows.push(
            StandardItem {
                label: text!("linux.tray.aboutsolstone").into(),
                activate: Box::new(|_: &mut KsniTray| {
                    crate::cli::spawn_window_from_tray();
                }),
                ..Default::default()
            }
            .into(),
        );
        rows.push(
            StandardItem {
                label: text!("linux.tray.quitsolstone").into(),
                activate: Box::new(|tray: &mut KsniTray| {
                    let _ = tray.commands.send(TrayCommand::Quit);
                }),
                ..Default::default()
            }
            .into(),
        );
        rows
    }
    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        if let Some(watcher) = &self.watcher {
            watcher.send_if_modified(|online| {
                let was_online = *online;
                *online = false;
                was_online
            });
        }
        tracing::warn!(
            ?reason,
            "StatusNotifierWatcher offline; waiting for automatic re-registration"
        );
        true
    }
    fn watcher_online(&self) {
        if let Some(watcher) = &self.watcher {
            watcher.send_if_modified(|online| {
                let was_offline = !*online;
                *online = true;
                was_offline
            });
        }
        tracing::info!("StatusNotifierWatcher online");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        desktop_session::SessionPresence,
        observer::{Mode, StateSnapshot},
        private_link::LinkFactState,
        sync_health::{ErrorType, SyncFacts, SyncHealth, derive_health},
        tray_model::{self, TrayStatus},
    };
    fn test_snapshot() -> StateSnapshot {
        StateSnapshot {
            mode: Mode::Screencast,
            paused: false,
            segment_open: true,
            captures_today: 0,
            total_size_mb: 0,
            pause_until: None,
            segment_start_mono: Some(0.0),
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

    fn tray() -> KsniTray {
        let snapshot = test_snapshot();
        let health = derive_health(
            &SyncFacts {
                pending_confirmed: Some(0),
                ..Default::default()
            },
            0.0,
            600.0,
        );
        let (commands, _) = std::sync::mpsc::channel();
        KsniTray {
            model: tray_model::build(&snapshot, 0.0, &health),
            commands,
            watcher: None,
        }
    }
    #[test]
    fn title_and_tooltip_use_solstone_not_sol() {
        let tray = tray();
        assert_eq!(tray.title(), "solstone");
        assert_eq!(tray.tool_tip().title, "solstone");
        assert_ne!(tray.title(), "sol");
        assert_ne!(tray.tool_tip().title, "sol");
    }

    fn labels(menu: &[MenuItem<KsniTray>]) -> Vec<&str> {
        menu.iter()
            .map(|item| match item {
                MenuItem::Standard(value) => value.label.as_str(),
                MenuItem::SubMenu(value) => value.label.as_str(),
                MenuItem::Separator => "<separator>",
                _ => "<other>",
            })
            .collect()
    }

    #[test]
    fn the_status_row_claims_caught_up_only_after_a_delivery() {
        let mut tray = tray();
        tray.model.health_state = crate::sync_health::HealthState::Connected;
        assert_eq!(
            menu_status_line(&tray.model),
            text!("linux.shared.copy.connected")
        );
        tray.model.delivery_confirmed = true;
        assert_eq!(
            menu_status_line(&tray.model),
            text!("linux.tray.connectedallcaughtup")
        );
        tray.model.has_refused = true;
        assert_eq!(
            menu_status_line(&tray.model),
            text!("linux.shared.copy.connected")
        );
        tray.model.holds_uncounted = true;
        assert_eq!(
            menu_status_line(&tray.model),
            text!("linux.shared.copy.connected")
        );
        tray.model.import_held = true;
        tray.model.sync = crate::shell_model::count_line("linux.import.reviewcount", 2);
        assert_eq!(menu_status_line(&tray.model), tray.model.sync);

        // TrayModel::build_with_open_journal carries has_refused and holds_uncounted from SyncHealth.
        let facts = SyncFacts {
            last_successful_contact: Some(1_000.0),
            pending_confirmed: Some(0),
            link: Some(LinkFactState {
                carrier_proven: true,
                observer_registered: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut health = derive_health(&facts, 1_000.0, 600.0);
        health.delivery_confirmed = true;
        health.has_refused = true;
        let built = tray_model::build_with_open_journal(&test_snapshot(), 1_000.0, &health, false);
        assert!(built.has_refused);
        assert!(!built.holds_uncounted);
        assert_eq!(
            menu_status_line(&built),
            text!("linux.shared.copy.connected")
        );
    }

    #[test]
    fn menu_contains_reference_top_level_structure() {
        let mut tray = tray();
        tray.model.health_state = crate::sync_health::HealthState::Connected;
        tray.model.delivery_confirmed = true;
        tray.model.open_journal_enabled = true;
        let menu = tray.menu();
        assert_eq!(
            labels(&menu),
            [
                "connected · all caught up",
                "pause",
                "open settings",
                "open journal",
                "about solstone",
                "quit solstone",
            ]
        );
        let MenuItem::Standard(status) = &menu[0] else {
            panic!("status row missing");
        };
        assert!(!status.enabled);
        let MenuItem::SubMenu(pause) = &menu[1] else {
            panic!("pause submenu missing");
        };
        assert_eq!(pause.submenu.len(), 4);
        let (sender, receiver) = std::sync::mpsc::channel();
        tray.commands = sender;
        let mut actions = Vec::new();
        for item in &pause.submenu {
            if let MenuItem::Standard(value) = item {
                (value.activate)(&mut tray);
                if let Ok(command) = receiver.try_recv() {
                    actions.push(command);
                }
            }
        }
        assert_eq!(
            actions,
            [
                TrayCommand::Pause(900),
                TrayCommand::Pause(1800),
                TrayCommand::Pause(3600),
                TrayCommand::PauseIndefinite
            ]
        );
        let MenuItem::Standard(open_journal) = &menu[3] else {
            panic!("open journal row missing");
        };
        assert!(open_journal.enabled);
        (open_journal.activate)(&mut tray);
        assert_eq!(receiver.try_recv(), Ok(TrayCommand::OpenJournal));
        let MenuItem::Standard(quit) = &menu[5] else {
            panic!("quit row missing");
        };
        (quit.activate)(&mut tray);
        assert_eq!(receiver.try_recv(), Ok(TrayCommand::Quit));
    }

    #[test]
    fn offline_status_line_is_never_blank() {
        let mut tray = tray();
        tray.model.health_state = crate::sync_health::HealthState::Offline;
        tray.model.waiting_count = None;
        assert_eq!(labels(&tray.menu())[0], "offline");
        tray.model.waiting_count = Some(12);
        assert_eq!(labels(&tray.menu())[0], "offline · 12 waiting");
        tray.model.waiting_count = Some(0);
        assert_eq!(labels(&tray.menu())[0], "offline");
    }

    #[test]
    fn about_row_opens_window_without_rendering_journal_snapshot() {
        let tray = tray();
        let menu = tray.menu();
        let joined = labels(&menu).join("\n");
        assert!(joined.contains("about solstone"));
    }

    #[test]
    fn open_journal_menu_enablement_follows_model_epoch() {
        let mut tray = tray();
        tray.model.health_state = crate::sync_health::HealthState::Connected;
        for expected in [false, true, false] {
            tray.model.open_journal_enabled = expected;
            let menu = tray.menu();
            let Some(MenuItem::Standard(open_journal)) = menu.iter().find(
                |item| matches!(item, MenuItem::Standard(value) if value.label == "open journal"),
            ) else {
                panic!("open journal row missing");
            };
            assert_eq!(open_journal.enabled, expected);
        }
    }

    #[test]
    fn keyed_held_menu_offers_confirmation_before_opening_the_journal() {
        let mut tray = tray();
        tray.model.health_state = HealthState::JournalMarkHeld;
        let menu = tray.menu();
        let labels = labels(&menu);
        assert!(labels.contains(&text!("linux.copy.confirmyourjournalsmark")));
        assert!(!labels.contains(&text!("linux.tray.openjournal")));
    }

    #[test]
    fn unpaired_menu_names_attention_and_offers_a_journal() {
        let mut tray = tray();
        tray.model.status = TrayStatus::Waiting(SessionPresence::Unreachable);
        tray.model.attention_sources = vec![shell_model::TileId::Screen];
        tray.model.health_state = crate::sync_health::HealthState::PairingRequired;
        tray.model.open_journal_enabled = true;
        assert_eq!(
            labels(&tray.menu()),
            [
                "screen needs attention",
                "not paired",
                "pause",
                "open settings",
                "create your journal",
                "about solstone",
                "quit solstone",
            ]
        );
        tray.model.health_state = crate::sync_health::HealthState::NotReported;
        assert!(!labels(&tray.menu()).contains(&"create your journal"));
    }

    #[test]
    fn paused_menu_uses_the_time_left_line_and_resume() {
        let mut tray = tray();
        tray.model.health_state = crate::sync_health::HealthState::Connected;
        tray.model.status = TrayStatus::Paused;
        tray.model.pause_visible = false;
        tray.model.resume_visible = true;
        tray.model.pause_seconds = 12 * 60;
        assert_eq!(
            labels(&tray.menu()),
            [
                "paused, 12 min left",
                "resume",
                "open settings",
                "open journal",
                "about solstone",
                "quit solstone",
            ]
        );
    }

    fn pixmap_from_health(health: &SyncHealth, status: TrayStatus) -> Vec<u8> {
        let mut tray = tray();
        tray.model.icon = tray_model::icon_name(status, health);
        tray.icon_pixmap()
            .into_iter()
            .next()
            .expect("one pixmap")
            .data
    }

    fn pixmap_for(facts: &SyncFacts, status: TrayStatus) -> Vec<u8> {
        pixmap_from_health(&derive_health(facts, 1_000.0, 600.0), status)
    }

    #[test]
    fn recording_health_states_select_embedded_mark_pixmaps() {
        let cases = [
            (
                SyncFacts {
                    link: Some(LinkFactState {
                        private_state_invalid: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                generated::ATTENTION,
            ),
            (
                SyncFacts {
                    last_error_class: Some(ErrorType::Auth),
                    ..Default::default()
                },
                generated::ATTENTION,
            ),
            (
                SyncFacts {
                    link: Some(LinkFactState {
                        pairing_required: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                generated::ATTENTION,
            ),
            (
                SyncFacts {
                    last_error_class: Some(ErrorType::Incompatible),
                    ..Default::default()
                },
                generated::ATTENTION,
            ),
            (
                SyncFacts {
                    link: Some(LinkFactState {
                        token_persistence_failure: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                generated::ERROR,
            ),
            (
                SyncFacts {
                    link: Some(LinkFactState {
                        transport_unavailable: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                generated::OFFLINE,
            ),
            (
                SyncFacts {
                    last_error_class: Some(ErrorType::Transient),
                    last_successful_contact: Some(0.0),
                    ..Default::default()
                },
                generated::OFFLINE,
            ),
            (SyncFacts::default(), generated::OFFLINE),
            (
                SyncFacts {
                    link: Some(LinkFactState {
                        listener_ready: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                generated::CONNECTING,
            ),
            (
                SyncFacts {
                    link: Some(LinkFactState {
                        carrier_proven: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                generated::CONNECTING,
            ),
            (
                SyncFacts {
                    in_progress: true,
                    last_successful_contact: Some(1_000.0),
                    link: Some(LinkFactState {
                        carrier_proven: true,
                        observer_registered: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                generated::HEALTHY,
            ),
            (
                SyncFacts {
                    pending_confirmed: Some(0),
                    last_successful_contact: Some(1_000.0),
                    link: Some(LinkFactState {
                        carrier_proven: true,
                        observer_registered: true,
                        ..LinkFactState::default()
                    }),
                    ..SyncFacts::default()
                },
                generated::HEALTHY,
            ),
        ];
        for (facts, expected) in cases {
            assert_eq!(
                pixmap_for(&facts, TrayStatus::Recording).as_slice(),
                expected
            );
        }
    }

    #[test]
    fn capture_status_overlays_only_healthy_and_connecting() {
        let connected = SyncFacts {
            pending_confirmed: Some(0),
            last_successful_contact: Some(1_000.0),
            link: Some(LinkFactState {
                carrier_proven: true,
                observer_registered: true,
                ..LinkFactState::default()
            }),
            ..SyncFacts::default()
        };
        let syncing = SyncFacts {
            in_progress: true,
            last_successful_contact: Some(1_000.0),
            link: Some(LinkFactState {
                carrier_proven: true,
                observer_registered: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let connecting = SyncFacts {
            link: Some(LinkFactState {
                carrier_proven: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let update_required = SyncFacts {
            last_error_class: Some(ErrorType::Incompatible),
            ..Default::default()
        };
        let token_persistence_failed = SyncFacts {
            link: Some(LinkFactState {
                token_persistence_failure: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let offline = SyncFacts {
            last_error_class: Some(ErrorType::Transient),
            last_successful_contact: Some(0.0),
            ..Default::default()
        };
        let cases = [
            (TrayStatus::Idle, &connected, generated::HEALTHY),
            (TrayStatus::Idle, &syncing, generated::HEALTHY),
            (TrayStatus::Paused, &connected, generated::PAUSED),
            (TrayStatus::Paused, &connecting, generated::PAUSED),
            (TrayStatus::Paused, &update_required, generated::ATTENTION),
            (
                TrayStatus::Paused,
                &token_persistence_failed,
                generated::ERROR,
            ),
            (TrayStatus::Paused, &offline, generated::OFFLINE),
            (TrayStatus::Stopped, &connected, generated::PAUSED),
            (
                TrayStatus::Stopped,
                &token_persistence_failed,
                generated::ERROR,
            ),
        ];
        for (status, facts, expected) in cases {
            assert_eq!(pixmap_for(facts, status).as_slice(), expected);
        }
    }

    #[test]
    fn embedded_pixmaps_are_pairwise_distinct() {
        let marks = [
            generated::HEALTHY,
            generated::ATTENTION,
            generated::PAUSED,
            generated::OFFLINE,
            generated::ERROR,
            generated::CONNECTING,
        ];
        for (i, left) in marks.iter().enumerate() {
            for right in &marks[i + 1..] {
                assert_ne!(left, right);
            }
        }
    }

    #[test]
    fn unrecognized_mark_name_draws_offline_not_healthy() {
        let mut health = derive_health(&SyncFacts::default(), 1_000.0, 600.0);
        health.icon = "recording".into();
        let bytes = pixmap_from_health(&health, TrayStatus::Recording);
        assert_eq!(bytes.as_slice(), generated::OFFLINE);
        assert_ne!(bytes.as_slice(), generated::HEALTHY);
    }

    #[test]
    fn watcher_offline_returns_true_for_service_survival() {
        let test_tray = tray();
        assert!(test_tray.watcher_offline(ksni::OfflineReason::No));
    }

    #[test]
    fn tray_menu_shows_screen_attention_row_only_for_attention_states() {
        let mut t = tray();
        let first_label = |menu: &[MenuItem<KsniTray>]| match menu.first() {
            Some(MenuItem::Standard(item)) => Some(item.label.clone()),
            _ => None,
        };
        let attention_label = text!("linux.tray.screenneedsattention");

        t.model.status = TrayStatus::Idle;
        t.model.attention_sources.clear();
        assert_ne!(first_label(&t.menu()).as_deref(), Some(attention_label));

        t.model.status = TrayStatus::ScreenRetrying;
        t.model.attention_sources.clear();
        assert_ne!(first_label(&t.menu()).as_deref(), Some(attention_label));

        t.model.status = TrayStatus::ScreenAttention(tray_model::ScreenStartFault::MissingElements);
        t.model.attention_sources = vec![shell_model::TileId::Screen];
        assert_eq!(first_label(&t.menu()).as_deref(), Some(attention_label));

        t.model.status = TrayStatus::ScreenAttention(tray_model::ScreenStartFault::PortalDeclined);
        t.model.attention_sources = vec![shell_model::TileId::Screen];
        assert_eq!(first_label(&t.menu()).as_deref(), Some(attention_label));

        t.model.status = TrayStatus::ScreenAttention(tray_model::ScreenStartFault::StartFailed);
        t.model.attention_sources = vec![shell_model::TileId::Screen];
        assert_eq!(first_label(&t.menu()).as_deref(), Some(attention_label));
    }

    #[test]
    fn tray_menu_lists_all_attention_sources_without_duplicating_screen() {
        let mut t = tray();
        t.model.status = TrayStatus::ScreenAttention(tray_model::ScreenStartFault::StartFailed);
        t.model.attention_sources = vec![
            shell_model::TileId::Screen,
            shell_model::TileId::Terminal,
            shell_model::TileId::Browsers,
            shell_model::TileId::Obsidian,
            shell_model::TileId::Screenshots,
            shell_model::TileId::Folders,
            shell_model::TileId::Import,
        ];
        let menu = t.menu();
        let menu_labels = labels(&menu);
        let expected: Vec<String> = t
            .model
            .attention_sources
            .iter()
            .map(|&tile| shell_model::attention_label(tile))
            .collect();
        assert_eq!(&menu_labels[..expected.len()], expected.as_slice());
        assert_eq!(
            menu_labels
                .iter()
                .filter(|l| *l == &shell_model::attention_label(shell_model::TileId::Screen))
                .count(),
            1,
            "screen attention must never be duplicated"
        );
    }

    #[test]
    fn menu_status_line_distinguishes_syncing_waiting_connected_connecting_and_errors() {
        let model_from = |health: crate::sync_health::SyncHealth| {
            let mut m = tray().model;
            m.health_state = health.state;
            m.waiting_count = health.waiting_count;
            m
        };
        let mut base = SyncFacts {
            last_successful_contact: Some(1_000.0),
            pending_confirmed: Some(0),
            link: Some(LinkFactState {
                carrier_proven: true,
                observer_registered: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let connected = menu_status_line(&model_from(derive_health(&base, 1_000.0, 600.0)));
        assert!(!connected.is_empty());

        // Waiting with count vs unconfirmed (None) count.
        base.pending_confirmed = Some(3);
        let waiting_counted = menu_status_line(&model_from(derive_health(&base, 1_000.0, 600.0)));
        assert!(waiting_counted.contains('3'), "{waiting_counted}");

        base.pending_confirmed = None;
        let waiting_unconfirmed =
            menu_status_line(&model_from(derive_health(&base, 1_000.0, 600.0)));
        assert!(!waiting_unconfirmed.contains('0'), "{waiting_unconfirmed}");
        assert_ne!(waiting_unconfirmed, connected);

        // Active syncing with count vs linger (0).
        base.pending_confirmed = Some(2);
        base.in_progress = true;
        let syncing = menu_status_line(&model_from(derive_health(&base, 1_000.0, 600.0)));
        assert!(syncing.contains('2'), "{syncing}");
        assert_ne!(syncing, waiting_counted);

        let mut linger = derive_health(&base, 1_000.0, 600.0);
        linger.waiting_count = Some(0);
        let linger_line = menu_status_line(&model_from(linger));
        assert!(!linger_line.contains('0'), "{linger_line}");

        // Connecting & error states are non-empty.
        let connecting_facts = SyncFacts {
            link: Some(LinkFactState {
                carrier_proven: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let connecting = menu_status_line(&model_from(derive_health(
            &connecting_facts,
            1_000.0,
            600.0,
        )));
        assert!(!connecting.is_empty());
        assert_ne!(connecting, connected);

        let auth_err = SyncFacts {
            last_error_class: Some(ErrorType::Auth),
            ..Default::default()
        };
        assert!(
            !menu_status_line(&model_from(derive_health(&auth_err, 1_000.0, 600.0))).is_empty()
        );
    }

    #[test]
    fn timed_out_resume_never_starts_capture() {
        for pause in [None, Some(0)] {
            let (reply, rx) = std::sync::mpsc::sync_channel(1);
            let control = Control {
                deadline: std::time::Instant::now(),
                pause,
                reply: std::sync::Arc::new(reply),
            };
            control.apply(|p| {
                assert!(p.is_some());
                true
            });
            assert_eq!(rx.recv().unwrap(), pause.is_some());
        }
    }
}

// Python tray provenance (35/35):
// test_resolve_icon_theme_path_prefers_installed: retired-by-dependency; build-generated pixmaps replace icon-theme filesystem lookup.
// test_resolve_icon_theme_path_contrib_fallback: retired-by-dependency; build-generated pixmaps replace icon-theme filesystem lookup.
// test_make_app_uses_observer_config: retired-by-wiring; Rust components are constructed separately until the sibling run-loop work lands.
// test_build_menu_creates_expected_items -> tray::tests::menu_contains_reference_top_level_structure.
// test_update_status_paused -> tray_model::tests::paused_and_idle_snapshots_select_typed_status.
// test_update_status_idle -> tray_model::tests::paused_and_idle_snapshots_select_typed_status.
// test_update_status_stopped_sets_attention -> tray_model::tests::stopped_status_requests_attention.
// test_update_status_recording_uses_error_icon_when_error_set: retired; the Python error field has no production writer.
// test_update_sync_signals_label_change_only_once: retired-by-dependency; ksni owns property diffing.
// test_update_sync_synced -> tray_model::tests::sync_labels_follow_resolved_health_surfaces.
// test_update_sync_syncing -> tray_model::tests::sync_labels_follow_resolved_health_surfaces.
// test_update_sync_offline -> tray_model::tests::sync_labels_follow_resolved_health_surfaces.
// test_update_sync_update_needed_sets_attention -> tray_model::tests::update_needed_uses_live_attention_icon_and_attention.
// test_update_live_stats_updates_labels -> tray_model::tests::live_stats_and_tooltip_are_rendered_from_snapshot_and_health.
// test_update_live_stats_skips_unchanged_menu_updates: retired-by-dependency; ksni owns property diffing.
// test_update_live_stats_signals_resume_countdown_change_only_once: retired-by-dependency; ksni owns property diffing.
// test_update_header_emits_label_property_update: retired-by-dependency; ksni owns property diffing.
// test_header_recording_connected -> tray_model::tests::header_matrix_all_ten_typed_rows_byte_exact.
// test_header_paused_with_timer -> tray_model::tests::header_matrix_all_ten_typed_rows_byte_exact.
// test_header_recording_offline -> tray_model::tests::header_matrix_all_ten_typed_rows_byte_exact.
// test_compute_header_label -> tray_model::tests::header_matrix_all_ten_typed_rows_byte_exact; only the
//   "weird" row is retired because the typed TrayStatus contract eliminates it by construction.
// test_build_tooltip_default -> tray_model::tests::live_stats_and_tooltip_are_rendered_from_snapshot_and_health.
// test_build_tooltip_stopped -> tray_model::tests::stopped_and_syncing_tooltips_are_byte_exact.
// test_build_tooltip_error: retired; the Python error field has no production writer.
// test_build_tooltip_sync_progress -> tray_model::tests::stopped_and_syncing_tooltips_are_byte_exact.
// test_accessible_desc_properties: retired-by-dependency; ksni has no non-standard IconAccessibleDesc.
// test_on_about_to_show_forces_recompute: retired-by-dependency; ksni owns DBusMenu and exposes no
//   app-facing AboutToShow; the ~1s anchor-driven throttle recompute is the documented equivalent.
// test_about_to_show_returns_true_and_layout_has_refreshed_labels: retired-by-dependency; it is a
//   wire-level GetGroupProperties.__wrapped__ readback.
// test_on_about_to_show_failure_keeps_tray_and_last_known_layout -> desktop_component::tests::recompute_failure_keeps_task_alive_until_terminal_loss.
// test_first_update_clears_starting_tooltip: retired-by-construction; watch always contains an
//   initialized real snapshot, so "starting…" and the initial "on"/"segment: --:--"/"cache: --"/
//   "uptime: --" placeholders are unreachable. "sync: checking..." remains sourced
//   exclusively from SURFACE_BY_STATE.
// test_update_reads_observer_state -> tray_model::tests::live_stats_and_tooltip_are_rendered_from_snapshot_and_health.
// test_update_shows_paused -> tray_model::tests::paused_and_idle_snapshots_select_typed_status.
// test_config_paths_use_base_dir -> desktop_component::tests::component_uses_config.
// test_agent_instructions_template_uses_config_values -> clipboard::tests::instructions_use_config_values.
