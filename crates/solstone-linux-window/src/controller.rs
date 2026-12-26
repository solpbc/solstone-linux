// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use solstone_linux::dbus_client::ControlClientError;
use solstone_linux::local_journal::LocalJournalOffer;
use solstone_linux::window_control::{
    ControlModel, MarkRenderDocument, SessionView, SettingsModel, decode_control_str,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InFlight<T> {
    pub id: u64,
    pub bus_owner: String,
    pub payload: T,
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntakeCommand {
    Pause(i32),
    Resume,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairingCommand {
    Begin(String),
    Answer {
        attempt_id: String,
        pairing_id: String,
        accept: bool,
    },
    Cancel(String),
    ConnectLocalJournal(String),
    #[cfg(feature = "spl2")]
    Verified {
        attempt: String,
        id: String,
        checking: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PairingPresentation {
    pub bus_owner: String,
    pub attempt_id: String,
    pub pairing_id: String,
    pub mark: Option<MarkRenderDocument>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsDraft {
    pub cursor: Option<bool>,
    pub cursor_dirty: bool,
    pub start_paused: Option<bool>,
    pub start_paused_dirty: bool,
    pub segment: Option<i64>,
    pub segment_dirty: bool,
    pub activity_source: Option<bool>,
    pub activity_source_dirty: bool,
    pub activity_titles: Option<bool>,
    pub activity_titles_dirty: bool,
    pub activity_urls: Option<bool>,
    pub activity_urls_dirty: bool,
    pub activity_exclude_apps: Option<Vec<String>>,
    pub activity_exclude_apps_dirty: bool,
    pub activity_exclude_titles: Option<Vec<String>>,
    pub activity_exclude_titles_dirty: bool,
    pub activity_through_pause: Option<bool>,
    pub activity_through_pause_dirty: bool,
    pub activity_only: Option<bool>,
    pub activity_only_dirty: bool,
    pub terminal: Option<bool>,
    pub terminal_dirty: bool,
    pub desktop_capture: Option<bool>,
    pub desktop_capture_dirty: bool,
    pub in_flight: Option<InFlight<SettingsModel>>,
    pub saved_verified: bool,
    pub write_failed: bool,
    pub waiting_confirming_read: bool,
    pub requested_writes: Vec<(&'static str, String)>,
    pub confirm_after: u64,
    pub write_uncertain: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsWriteOutcome {
    Complete,
    Rejected,
    Unknown,
}

impl SettingsDraft {
    pub fn is_dirty(&self) -> bool {
        self.cursor_dirty
            || self.start_paused_dirty
            || self.segment_dirty
            || self.activity_source_dirty
            || self.activity_titles_dirty
            || self.activity_urls_dirty
            || self.activity_exclude_apps_dirty
            || self.activity_exclude_titles_dirty
            || self.activity_through_pause_dirty
            || self.activity_only_dirty
            || self.terminal_dirty
            || self.desktop_capture_dirty
    }

    pub fn changed_writes(&self) -> Vec<(&'static str, String)> {
        let mut writes = Vec::new();
        if self.cursor_dirty
            && let Some(val) = self.cursor
        {
            writes.push(("draw_cursor", val.to_string()));
        }
        if self.start_paused_dirty
            && let Some(val) = self.start_paused
        {
            writes.push(("start_paused", val.to_string()));
        }
        if self.segment_dirty
            && let Some(val) = self.segment
        {
            writes.push(("segment_interval", val.to_string()));
        }
        // One atomic policy write carrying only the activity choices the owner
        // changed. Untouched choices stay unsaved, so they keep the app's defaults.
        let mut policy = serde_json::Map::new();
        if self.activity_source_dirty
            && let Some(val) = self.activity_source
        {
            policy.insert("activity_source".into(), val.into());
        }
        if self.activity_titles_dirty
            && let Some(val) = self.activity_titles
        {
            policy.insert("activity_titles".into(), val.into());
        }
        if self.activity_urls_dirty
            && let Some(val) = self.activity_urls
        {
            policy.insert("activity_urls".into(), val.into());
        }
        if self.activity_exclude_apps_dirty
            && let Some(ref val) = self.activity_exclude_apps
        {
            policy.insert("activity_exclude_apps".into(), val.clone().into());
        }
        if self.activity_exclude_titles_dirty
            && let Some(ref val) = self.activity_exclude_titles
        {
            policy.insert("activity_exclude_titles".into(), val.clone().into());
        }
        if self.activity_through_pause_dirty
            && let Some(val) = self.activity_through_pause
        {
            policy.insert("activity_through_pause".into(), val.into());
        }
        if !policy.is_empty() {
            writes.push((
                "activity_policy",
                serde_json::Value::Object(policy).to_string(),
            ));
        }
        if self.terminal_dirty
            && let Some(val) = self.terminal
        {
            writes.push(("terminal", val.to_string()));
        }
        if self.desktop_capture_dirty
            && let Some(val) = self.desktop_capture
        {
            writes.push(("desktop_capture", val.to_string()));
        }
        if self.activity_only_dirty
            && let Some(val) = self.activity_only
        {
            writes.push(("activity_only", val.to_string()));
        }
        writes
    }

    pub fn matches_writes(settings: &SettingsModel, writes: &[(&'static str, String)]) -> bool {
        writes.iter().all(|(field, expected)| match *field {
            "draw_cursor" => settings.draw_cursor.to_string() == *expected,
            "start_paused" => settings.start_paused.to_string() == *expected,
            "segment_interval" => settings.segment_interval.to_string() == *expected,
            "activity_only" => settings.activity_only.to_string() == *expected,
            "terminal" => settings.terminal.to_string() == *expected,
            "desktop_capture" => settings.desktop_capture.to_string() == *expected,
            "activity_policy" => {
                let Ok(serde_json::Value::Object(val)) =
                    serde_json::from_str::<serde_json::Value>(expected)
                else {
                    return false;
                };
                val.iter().all(|(key, item)| match key.as_str() {
                    "activity_source" => item.as_bool() == Some(settings.activity_source),
                    "activity_titles" => item.as_bool() == Some(settings.activity_titles),
                    "activity_urls" => item.as_bool() == Some(settings.activity_urls),
                    "activity_through_pause" => {
                        item.as_bool() == Some(settings.activity_through_pause)
                    }
                    "activity_exclude_apps" => {
                        serde_json::from_value::<Vec<String>>(item.clone()).ok()
                            == Some(settings.activity_exclude_apps.clone())
                    }
                    "activity_exclude_titles" => {
                        serde_json::from_value::<Vec<String>>(item.clone()).ok()
                            == Some(settings.activity_exclude_titles.clone())
                    }
                    _ => false,
                })
            }
            _ => false,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogSlot {
    pub in_flight: Option<InFlight<()>>,
    pub frozen: Option<crate::logs::FrozenLog>,
}

/// Whether the found journal may be offered at all, going by this app's own state.
pub fn offer_applies(model: &ControlModel) -> bool {
    model.durable == "unpaired" && !crate::copy_map::attempt_pending(model)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum StartActionKind {
    Start,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldInviteFeedback {
    StillNeedsUpdate,
    StillNotReady,
    Unreachable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldInviteRequestKind {
    Initial,
    Retry,
    Discard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingOpenTarget {
    Root,
    Path(String),
}

/// Maps an optional pending journal target to the D-Bus call path (`None` -> `open_journal()`,
/// `Some(path)` -> `open_journal_at_path(path)`). Root opens must never pass `"/"` to
/// `open_journal_at_path`, because `valid_path("/")` is false.
pub fn open_journal_method_target(target: Option<&PendingOpenTarget>) -> Option<&str> {
    match target {
        Some(PendingOpenTarget::Path(path)) => Some(path.as_str()),
        Some(PendingOpenTarget::Root) | None => None,
    }
}

/// A later link survives the completion of an earlier browser request.
/// Deliberately has no Debug implementation.
pub struct PendingJournalLink<T = String> {
    generation: u64,
    target: Option<(u64, T)>,
}

impl<T> Default for PendingJournalLink<T> {
    fn default() -> Self {
        Self {
            generation: 0,
            target: None,
        }
    }
}

impl<T: Clone> PendingJournalLink<T> {
    pub fn replace(&mut self, value: T) {
        self.generation += 1;
        self.target = Some((self.generation, value));
    }

    pub fn current(&self) -> Option<(u64, T)> {
        self.target.clone()
    }

    pub fn clear(&mut self) {
        self.generation += 1;
        self.target = None;
    }

    pub fn finish(&mut self, generation: u64, opened: bool) -> bool {
        if self.target.as_ref().is_none_or(|(id, _)| *id != generation) {
            return false;
        }
        if opened {
            self.target = None;
        }
        true
    }
}

impl PendingJournalLink<PendingOpenTarget> {
    pub fn clear_if_root(&mut self) {
        if matches!(self.target, Some((_, PendingOpenTarget::Root))) {
            self.clear();
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ServicePidCache {
    pub last_owner: Option<String>,
    pub last_bus_pid: Option<u32>,
    pub last_service_pid: Option<u32>,
    pub last_checked: Option<std::time::Instant>,
    pub last_errored: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ObsidianScanCache {
    pub was_off: bool,
    pub last_scanned: Option<std::time::Instant>,
}

#[allow(dead_code)]
pub struct Controller {
    pub refreshing: bool,
    next_id: u64,
    last_status_id: u64,
    pub service_owner_pid: Option<u32>,
    pub service_pid_cache: ServicePidCache,
    pub obsidian_scan_cache: ObsidianScanCache,
    pub older_daemon: bool,
    pub start_deadline: Option<std::time::Instant>,
    pub restart_expected: Option<(String, u32, Option<SettingsModel>, std::time::Instant)>,
    pub restart_verified: bool,
    pub pending_journal_link: PendingJournalLink<PendingOpenTarget>,
    pub pending_social_join: PendingJournalLink<String>,
    pub held_invite_request: Option<InFlight<HeldInviteRequestKind>>,
    pub held_invite_feedback: Option<HeldInviteFeedback>,
    pub browser_error: Option<solstone_linux::copy::CopyKey>,
    pub browser_request: Option<InFlight<()>>,
    pub bus_owner: Option<String>,
    pub document: ControlModel,
    pub intake_command: Option<InFlight<IntakeCommand>>,
    pub intake_error: Option<String>,
    pub intake_error_key: Option<solstone_linux::copy::CopyKey>,
    intake_deadline: Option<std::time::Instant>,
    intake_confirm_after: u64,
    intake_unverified: Option<InFlight<IntakeCommand>>,
    pub pairing: Option<InFlight<PairingCommand>>,
    pub pairing_attempt_outcome: Option<String>,
    pub pairing_error: Option<String>,
    pub last_answer_mark: Option<MarkRenderDocument>,
    pub local_journal_offer: Option<LocalJournalOffer>,
    pub local_pairing_absent: bool,
    pub connected_from_offer: bool,
    pub settings_draft: SettingsDraft,
    pub logs: LogSlot,
    pub start: Option<InFlight<StartActionKind>>,
    pub start_error: Option<String>,
    pub service_diagnostic: Option<String>,
    pub restart: Option<InFlight<()>>,
    pub restart_error: Option<String>,
    pub obsidian: Option<solstone_linux::obsidian::ObsidianDocument>,
    pub obsidian_found: Vec<solstone_linux::obsidian::FoundVault>,
    pub obsidian_refusal: Option<solstone_linux::obsidian::Refusal>,
    pub obsidian_busy: bool,
}

impl Default for Controller {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(dead_code)]
impl Controller {
    pub fn new() -> Self {
        Self {
            refreshing: false,
            next_id: 1,
            last_status_id: 0,
            service_owner_pid: None,
            service_pid_cache: ServicePidCache::default(),
            obsidian_scan_cache: ObsidianScanCache::default(),
            older_daemon: false,
            start_deadline: None,
            restart_expected: None,
            restart_verified: false,
            pending_journal_link: PendingJournalLink::default(),
            pending_social_join: PendingJournalLink::default(),
            held_invite_request: None,
            held_invite_feedback: None,
            browser_error: None,
            browser_request: None,
            bus_owner: None,
            document: ControlModel::unknown(),
            intake_command: None,
            intake_error: None,
            intake_error_key: None,
            intake_deadline: None,
            intake_confirm_after: 0,
            intake_unverified: None,
            pairing: None,
            pairing_attempt_outcome: None,
            pairing_error: None,
            last_answer_mark: None,
            local_journal_offer: None,
            local_pairing_absent: false,
            connected_from_offer: false,
            settings_draft: SettingsDraft::default(),
            logs: LogSlot::default(),
            start: None,
            start_error: None,
            service_diagnostic: None,
            restart: None,
            restart_error: None,
            obsidian: None,
            obsidian_found: Vec::new(),
            obsidian_refusal: None,
            obsidian_busy: false,
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn set_bus_owner(&mut self, owner: Option<String>) {
        if self.bus_owner != owner {
            self.bus_owner = owner;
            self.service_owner_pid = None;
            self.older_daemon = false;
            self.restart_verified = false;
            self.browser_error = None;
            self.browser_request = None;
            self.held_invite_request = None;
            self.held_invite_feedback = None;
            self.document = ControlModel::unknown();
            self.last_status_id = 0;
            self.settings_draft.saved_verified = false;
            if self.settings_draft.in_flight.is_some()
                || self.settings_draft.waiting_confirming_read
            {
                self.settings_draft.in_flight = None;
                self.settings_draft.waiting_confirming_read = true;
                self.settings_draft.confirm_after = 0;
                self.settings_draft.write_uncertain = true;
                self.settings_draft.write_failed = false;
            }
            if self.pairing.take().is_some() {
                self.pairing_attempt_outcome = Some("outcome-unknown".into());
            }
            self.make_intake_unverified();
        }
    }

    pub fn start_intake_command(&mut self, bus_owner: &str, command: IntakeCommand) -> u64 {
        let id = self.alloc_id();
        self.intake_command = Some(InFlight {
            id,
            bus_owner: bus_owner.to_string(),
            payload: command,
        });
        self.intake_error = None;
        self.intake_error_key = None;
        self.intake_unverified = None;
        self.intake_confirm_after = u64::MAX;
        self.intake_deadline = Some(std::time::Instant::now() + std::time::Duration::from_secs(30));
        id
    }

    fn make_intake_unverified(&mut self) {
        if let Some(command) = self.intake_command.take() {
            self.intake_confirm_after = self.alloc_id();
            self.intake_error_key = Some(match command.payload {
                IntakeCommand::Pause(_) => solstone_linux::copy::CopyKey::StatusPauseUnavailable,
                IntakeCommand::Resume => solstone_linux::copy::CopyKey::StatusResumeUnavailable,
            });
            self.intake_error = Some("outcome-unknown".into());
            self.intake_unverified = Some(command);
        }
        self.intake_deadline = None;
    }

    pub fn expire_intake(&mut self, now: std::time::Instant) {
        if self.intake_deadline.is_some_and(|deadline| now >= deadline) {
            self.make_intake_unverified();
        }
    }

    pub fn start_pairing(&mut self, bus_owner: &str, command: PairingCommand) -> u64 {
        if !matches!(command, PairingCommand::Answer { accept: true, .. }) {
            self.last_answer_mark = None;
        }
        let id = self.alloc_id();
        self.pairing = Some(InFlight {
            id,
            bus_owner: bus_owner.to_string(),
            payload: command,
        });
        self.pairing_error = None;
        self.pairing_attempt_outcome = None;
        id
    }

    /// The found journal, while this app holds no pairing and nothing else is under way.
    pub fn offer_to_show(&self) -> Option<&LocalJournalOffer> {
        offer_applies(&self.document)
            .then_some(self.local_journal_offer.as_ref())
            .flatten()
    }

    pub fn can_setup_local_journal(&self) -> bool {
        (offer_applies(&self.document) || (self.bus_owner.is_none() && self.local_pairing_absent))
            && self.pairing.is_none()
            && self.local_journal_offer.is_none()
    }

    pub fn start_connect_local_journal(&mut self, bus_owner: &str) -> Option<(u64, String)> {
        if self.pairing.is_some() {
            return None;
        }
        let instance_id = self.offer_to_show()?.instance_id.clone();
        let id = self.start_pairing(
            bus_owner,
            PairingCommand::ConnectLocalJournal(instance_id.clone()),
        );
        Some((id, instance_id))
    }

    pub fn pairing_presentation(&self) -> Option<PairingPresentation> {
        if self.pairing.is_some()
            || self.pairing_attempt_outcome.as_deref() == Some("outcome-unknown")
            || self.document.view == SessionView::Unknown
        {
            return None;
        }
        let attempt = self.document.attempt.as_ref()?;
        if attempt.state != "pending" || attempt.id.starts_with("spl2-") {
            return None;
        }
        Some(PairingPresentation {
            bus_owner: self.bus_owner.clone()?,
            attempt_id: attempt.id.clone(),
            pairing_id: attempt.pairing_id.clone(),
            mark: self.document.pending_mark.clone(),
        })
    }

    pub fn answer_presented(
        &mut self,
        shown: &PairingPresentation,
        accept: bool,
    ) -> Result<(u64, PairingCommand), solstone_linux::copy::CopyKey> {
        if self.pairing_presentation().as_ref() != Some(shown) {
            return Err(solstone_linux::copy::CopyKey::PairingStale);
        }
        if accept && shown.mark.is_none() {
            return Err(solstone_linux::copy::CopyKey::PairingUnavailableTitle);
        }
        let command = PairingCommand::Answer {
            attempt_id: shown.attempt_id.clone(),
            pairing_id: shown.pairing_id.clone(),
            accept,
        };
        self.last_answer_mark = if accept { shown.mark.clone() } else { None };
        let id = self.start_pairing(&shown.bus_owner, command.clone());
        Ok((id, command))
    }

    pub fn cancel_presented(
        &mut self,
        shown: &PairingPresentation,
    ) -> Result<(u64, PairingCommand), solstone_linux::copy::CopyKey> {
        if self.pairing_presentation().as_ref() != Some(shown) {
            return Err(solstone_linux::copy::CopyKey::PairingStale);
        }
        let command = PairingCommand::Cancel(shown.attempt_id.clone());
        let id = self.start_pairing(&shown.bus_owner, command.clone());
        Ok((id, command))
    }

    pub fn start_settings_save(&mut self, bus_owner: &str, settings: SettingsModel) -> u64 {
        self.restart_verified = false;
        let id = self.alloc_id();
        self.settings_draft.requested_writes = self.settings_draft.changed_writes();
        self.settings_draft.in_flight = Some(InFlight {
            id,
            bus_owner: bus_owner.to_string(),
            payload: settings,
        });
        self.settings_draft.saved_verified = false;
        self.settings_draft.write_failed = false;
        self.settings_draft.waiting_confirming_read = true;
        self.settings_draft.write_uncertain = false;
        self.settings_draft.confirm_after = u64::MAX;
        id
    }

    pub fn start_logs_request(&mut self, bus_owner: &str) -> u64 {
        let id = self.alloc_id();
        self.logs.in_flight = Some(InFlight {
            id,
            bus_owner: bus_owner.to_string(),
            payload: (),
        });
        id
    }

    pub fn start_held_invite_request(
        &mut self,
        bus_owner: &str,
        kind: HeldInviteRequestKind,
    ) -> Option<u64> {
        if self.held_invite_request.is_some() || self.browser_request.is_some() {
            return None;
        }
        let id = self.alloc_id();
        self.browser_error = None;
        if matches!(kind, HeldInviteRequestKind::Retry) {
            self.held_invite_feedback = None;
        }
        self.held_invite_request = Some(InFlight {
            id,
            bus_owner: bus_owner.to_string(),
            payload: kind,
        });
        Some(id)
    }

    pub fn apply_held_invite_reply(
        &mut self,
        id: u64,
        reply_owner: &str,
        social_generation: Option<u64>,
        reply: Result<String, ControlClientError>,
    ) {
        if self.bus_owner.as_deref() != Some(reply_owner) {
            return;
        }
        let Some(request) = self.held_invite_request.as_ref() else {
            return;
        };
        if request.id != id {
            return;
        }
        let kind = request.payload;
        self.held_invite_request = None;

        if let Some(generation) = social_generation {
            self.pending_social_join.finish(generation, true);
        }

        match kind {
            HeldInviteRequestKind::Discard => match reply {
                Ok(json) => {
                    if let Ok(model) = decode_control_str(&json)
                        && model.view != SessionView::Unknown
                    {
                        self.last_status_id = self.alloc_id();
                        self.set_document(model);
                    }
                    self.pending_social_join.clear();
                    self.held_invite_feedback = None;
                    self.browser_error = None;
                }
                Err(_) => {
                    self.held_invite_feedback = Some(HeldInviteFeedback::Unreachable);
                }
            },
            HeldInviteRequestKind::Initial | HeldInviteRequestKind::Retry => match reply {
                Ok(json) => {
                    let Ok(model) = decode_control_str(&json) else {
                        self.held_invite_feedback = Some(HeldInviteFeedback::Unreachable);
                        return;
                    };
                    let outcome = model.open_journal.clone();
                    if model.view != SessionView::Unknown {
                        self.last_status_id = self.alloc_id();
                        self.set_document(model);
                    }
                    match outcome.as_deref() {
                        Some("opened") | None => {
                            self.held_invite_feedback = None;
                            self.browser_error = None;
                        }
                        Some("social-needs-update") => {
                            self.browser_error = None;
                            self.held_invite_feedback = if kind == HeldInviteRequestKind::Retry {
                                Some(HeldInviteFeedback::StillNeedsUpdate)
                            } else {
                                None
                            };
                        }
                        Some("social-not-ready") => {
                            self.browser_error = None;
                            self.held_invite_feedback = if kind == HeldInviteRequestKind::Retry {
                                Some(HeldInviteFeedback::StillNotReady)
                            } else {
                                None
                            };
                        }
                        Some("social-unreachable") => {
                            self.browser_error = None;
                            self.held_invite_feedback = Some(HeldInviteFeedback::Unreachable);
                        }
                        Some("unavailable") => {
                            self.held_invite_feedback = None;
                            self.browser_error =
                                Some(solstone_linux::copy::CopyKey::BrowserOpenFailed);
                        }
                        _ => {
                            self.held_invite_feedback = Some(HeldInviteFeedback::Unreachable);
                        }
                    }
                }
                Err(_) => {
                    self.held_invite_feedback = Some(HeldInviteFeedback::Unreachable);
                }
            },
        }
    }

    fn set_document(&mut self, model: ControlModel) {
        self.document = model;
        self.prune_non_confirmed_root_open();
    }

    pub fn prune_non_confirmed_root_open(&mut self) {
        if self.document.view != SessionView::Unknown
            && self.document.view != SessionView::Confirmed
        {
            self.pending_journal_link.clear_if_root();
        }
    }

    pub fn arm_journal_root_open(&mut self) {
        self.browser_error = None;
        if self.document.view == SessionView::Unknown
            || self.document.view == SessionView::Confirmed
        {
            self.pending_journal_link.replace(PendingOpenTarget::Root);
        } else {
            self.pending_journal_link.clear_if_root();
        }
    }

    pub fn apply_open_journal_reply(
        &mut self,
        id: u64,
        reply_owner: &str,
        target: Option<u64>,
        reply: Result<String, ControlClientError>,
    ) {
        if self.bus_owner.as_deref() != Some(reply_owner)
            || !self
                .browser_request
                .as_ref()
                .is_some_and(|request| request.id == id)
        {
            return;
        }
        self.browser_request = None;
        let error = match reply {
            Ok(json) => {
                if let Ok(model) = decode_control_str(&json)
                    && model.view != SessionView::Unknown
                {
                    self.last_status_id = self.alloc_id();
                    self.set_document(model);
                    if self.document.held_social_join.is_none() {
                        self.held_invite_feedback = None;
                    }
                }
                crate::copy_map::map_open_journal_outcome(&json)
            }
            Err(_) => Some(solstone_linux::copy::CopyKey::BrowserOpenFailed),
        };
        let applies = match target {
            Some(generation) => self
                .pending_journal_link
                .finish(generation, error.is_none()),
            None => self.pending_journal_link.current().is_none(),
        };
        if applies {
            // Where the journal said no, the browser isn't to blame. The page says what to do.
            self.browser_error = error.filter(|_| !crate::copy_map::let_go(&self.document.health));
        }
    }

    pub fn start_service_start(&mut self, bus_owner: &str) -> u64 {
        let id = self.alloc_id();
        self.start = Some(InFlight {
            id,
            bus_owner: bus_owner.to_string(),
            payload: StartActionKind::Start,
        });
        self.start_error = None;
        self.service_diagnostic = None;
        id
    }

    pub fn start_service_restart(&mut self, bus_owner: &str) -> u64 {
        let id = self.alloc_id();
        self.restart = Some(InFlight {
            id,
            bus_owner: bus_owner.to_string(),
            payload: (),
        });
        self.restart_error = None;
        self.service_diagnostic = None;
        id
    }

    pub fn observe_service_reply(
        &mut self,
        id: u64,
        owner: &str,
        pid: Option<u32>,
        service_pid: Option<u32>,
        reply: Result<String, ControlClientError>,
    ) {
        self.set_bus_owner(Some(owner.to_string()));
        self.service_owner_pid = pid.filter(|pid| *pid != 0 && Some(*pid) == service_pid);
        self.apply_status_reply(id, owner, reply);
        if self.document.view != solstone_linux::window_control::SessionView::Unknown {
            self.start = None;
            self.start_error = None;
            self.start_deadline = None;
            if let Some((old_owner, old_pid, wanted, _)) = &self.restart_expected
                && owner != old_owner
                && pid.is_some_and(|pid| pid != *old_pid)
                && self.service_owner_pid == pid
                && pid.is_some()
                && self.document.saved_available
                && wanted
                    .as_ref()
                    .is_none_or(|wanted| self.document.settings == *wanted)
                && self.document.effective.as_ref() == Some(&self.document.settings)
            {
                self.restart_verified = true;
                self.restart = None;
                self.restart_expected = None;
                self.restart_error = None;
            }
        }
    }

    pub fn apply_status_reply(
        &mut self,
        id: u64,
        reply_owner: &str,
        reply: Result<String, ControlClientError>,
    ) {
        if Some(reply_owner) != self.bus_owner.as_deref() || id < self.last_status_id {
            return;
        }
        self.last_status_id = id;

        let older_daemon = matches!(reply, Err(ControlClientError::UnknownMethod));
        let model = match reply {
            Ok(json_str) => match decode_control_str(&json_str) {
                Ok(m) if m.view != SessionView::Unknown => m,
                _ => ControlModel::unknown(),
            },
            Err(_) => ControlModel::unknown(),
        };

        self.older_daemon = older_daemon;
        self.set_document(model);
        if self.document.held_social_join.is_none() {
            self.held_invite_feedback = None;
        }
        if self.document.view == SessionView::Unknown
            || !self.document.saved_available
            || self.document.effective.as_ref() != Some(&self.document.settings)
        {
            self.restart_verified = false;
        }
        if self.document.view == SessionView::Unknown {
            return;
        }

        let connected =
            self.document.durable == "confirmed" && !crate::copy_map::let_go(&self.document.health);
        if self.document.fault.is_some()
            || self.document.attempt.is_some()
            || (connected && self.pairing_attempt_outcome.as_deref() == Some("pair-failed"))
        {
            self.pairing_attempt_outcome = None;
        }
        if self.last_answer_mark.is_some()
            && self.document.confirmed_mark == self.last_answer_mark
            && self.document.durable == "confirmed"
            && self.document.owner == "running"
            && self.document.attempt.is_none()
            && self.document.fault.is_none()
        {
            self.pairing_attempt_outcome = Some("confirmed".into());
            self.last_answer_mark = None;
        }

        // Dirty settings fields stay dirty until a fresh read shows that field's requested value
        if self.document.saved_available {
            if self.settings_draft.saved_verified
                && !SettingsDraft::matches_writes(
                    &self.document.settings,
                    &self.settings_draft.requested_writes,
                )
            {
                self.settings_draft.saved_verified = false;
            }
            if self.settings_draft.cursor_dirty
                && let Some(val) = self.settings_draft.cursor
                && val == self.document.settings.draw_cursor
            {
                self.settings_draft.cursor_dirty = false;
            }
            if self.settings_draft.start_paused_dirty
                && let Some(val) = self.settings_draft.start_paused
                && val == self.document.settings.start_paused
            {
                self.settings_draft.start_paused_dirty = false;
            }
            if self.settings_draft.segment_dirty
                && let Some(val) = self.settings_draft.segment
                && val == self.document.settings.segment_interval
            {
                self.settings_draft.segment_dirty = false;
            }
            if self.settings_draft.activity_source_dirty
                && let Some(val) = self.settings_draft.activity_source
                && val == self.document.settings.activity_source
            {
                self.settings_draft.activity_source_dirty = false;
            }
            if self.settings_draft.activity_titles_dirty
                && let Some(val) = self.settings_draft.activity_titles
                && val == self.document.settings.activity_titles
            {
                self.settings_draft.activity_titles_dirty = false;
            }
            if self.settings_draft.activity_urls_dirty
                && let Some(val) = self.settings_draft.activity_urls
                && val == self.document.settings.activity_urls
            {
                self.settings_draft.activity_urls_dirty = false;
            }
            if self.settings_draft.activity_exclude_apps_dirty
                && let Some(ref val) = self.settings_draft.activity_exclude_apps
                && val == &self.document.settings.activity_exclude_apps
            {
                self.settings_draft.activity_exclude_apps_dirty = false;
            }
            if self.settings_draft.activity_exclude_titles_dirty
                && let Some(ref val) = self.settings_draft.activity_exclude_titles
                && val == &self.document.settings.activity_exclude_titles
            {
                self.settings_draft.activity_exclude_titles_dirty = false;
            }
            if self.settings_draft.activity_through_pause_dirty
                && let Some(val) = self.settings_draft.activity_through_pause
                && val == self.document.settings.activity_through_pause
            {
                self.settings_draft.activity_through_pause_dirty = false;
            }
            if self.settings_draft.terminal_dirty
                && self.settings_draft.terminal == Some(self.document.settings.terminal)
            {
                self.settings_draft.terminal_dirty = false;
            }
            if self.settings_draft.desktop_capture_dirty
                && self.settings_draft.desktop_capture
                    == Some(self.document.settings.desktop_capture)
            {
                self.settings_draft.desktop_capture_dirty = false;
            }
            if self.settings_draft.activity_only_dirty
                && let Some(val) = self.settings_draft.activity_only
                && val == self.document.settings.activity_only
            {
                self.settings_draft.activity_only_dirty = false;
            }
        }

        if self.settings_draft.waiting_confirming_read
            && self.document.saved_available
            && self.settings_draft.in_flight.is_none()
            && id > self.settings_draft.confirm_after
        {
            if SettingsDraft::matches_writes(
                &self.document.settings,
                &self.settings_draft.requested_writes,
            ) {
                self.settings_draft.saved_verified = !self.settings_draft.is_dirty();
                self.settings_draft.waiting_confirming_read = false;
                self.settings_draft.write_failed = false;
                self.settings_draft.write_uncertain = false;
            } else if !self.settings_draft.write_uncertain {
                self.settings_draft.saved_verified = false;
                self.settings_draft.waiting_confirming_read = false;
                self.settings_draft.write_failed = true;
            }
        }

        // Completion of Pause/Resume: later document whose pause facts match the request
        if let Some(in_flight) = self
            .intake_command
            .as_ref()
            .or(self.intake_unverified.as_ref())
            .cloned()
            && in_flight.id <= id
            && id > self.intake_confirm_after
        {
            match in_flight.payload {
                IntakeCommand::Pause(_) => {
                    if self.document.capture == "paused" {
                        self.intake_command = None;
                        self.intake_unverified = None;
                        self.intake_deadline = None;
                        self.intake_error = None;
                        self.intake_error_key = None;
                    }
                }
                IntakeCommand::Resume => {
                    if matches!(
                        self.document.capture.as_str(),
                        "recording" | "idle" | "waiting" | "stopped"
                    ) && self.document.pause_bounded.is_none()
                    {
                        self.intake_command = None;
                        self.intake_unverified = None;
                        self.intake_deadline = None;
                        self.intake_error = None;
                        self.intake_error_key = None;
                    }
                }
            }
        }
    }

    pub fn apply_intake_reply(
        &mut self,
        id: u64,
        reply_owner: &str,
        reply: Result<String, ControlClientError>,
    ) {
        if self.bus_owner.as_deref() != Some(reply_owner)
            || !self
                .intake_command
                .as_ref()
                .is_some_and(|request| request.id == id && request.bus_owner == reply_owner)
        {
            return;
        }
        match reply {
            Ok(_) => self.intake_confirm_after = self.alloc_id(),
            Err(error) => {
                self.make_intake_unverified();
                self.intake_error = Some(error.to_string());
            }
        }
    }

    pub fn apply_pairing_reply(
        &mut self,
        id: u64,
        reply_owner: &str,
        reply: Result<String, ControlClientError>,
    ) {
        if self.bus_owner.as_deref() != Some(reply_owner) {
            return;
        }
        if let Some(in_flight) = &self.pairing
            && in_flight.id == id
            && in_flight.bus_owner == reply_owner
        {
            match reply {
                Ok(payload) => {
                    let from_offer =
                        matches!(in_flight.payload, PairingCommand::ConnectLocalJournal(_));
                    let from_link = matches!(in_flight.payload, PairingCommand::Begin(_));
                    #[cfg(feature = "spl2")]
                    if let PairingCommand::Verified {
                        attempt,
                        id,
                        checking: true,
                    } = &in_flight.payload
                        && decode_control_str(&payload).is_ok_and(|model| {
                            model.durable == "confirmed"
                                && model.owner == "running"
                                && model.fault.is_none()
                                && model.attempt.is_some_and(|receipt| {
                                    receipt.state == "confirmed"
                                        && receipt.id == *attempt
                                        && receipt.pairing_id == *id
                                })
                        })
                    {
                        self.pairing_attempt_outcome = Some("confirmed".into());
                        self.connected_from_offer = attempt.starts_with("spl2-local-");
                        self.local_journal_offer = None;
                    }
                    self.pairing = None;
                    self.pairing_error = None;
                    // A status poll answered during the press can make this reply the older
                    // document, but it's still the only word on how the pairing came about.
                    if from_offer
                        && decode_control_str(&payload)
                            .is_ok_and(|model| model.durable == "confirmed")
                    {
                        self.connected_from_offer = true;
                        self.local_journal_offer = None;
                    }
                    // A link the service did nothing with must not look like nothing happened.
                    if from_link
                        && decode_control_str(&payload).is_ok_and(|model| {
                            model.view != SessionView::Unknown
                                && model.attempt.is_none()
                                && model.fault.is_none()
                        })
                    {
                        self.pairing_attempt_outcome = Some("pair-failed".into());
                    }
                    if id < self.last_status_id {
                        return;
                    }
                    self.last_status_id = id;
                    match decode_control_str(&payload) {
                        Ok(model) if model.view != SessionView::Unknown => self.set_document(model),
                        _ => {
                            self.set_document(ControlModel::unknown());
                            self.pairing_attempt_outcome = Some("outcome-unknown".into());
                        }
                    }
                }
                Err(e) => {
                    self.pairing_error = Some(e.to_string());
                    self.pairing_attempt_outcome = Some("outcome-unknown".into());
                    self.pairing = None;
                }
            }
        }
    }

    pub fn apply_settings_write_reply(
        &mut self,
        id: u64,
        reply_owner: &str,
        reply: SettingsWriteOutcome,
    ) {
        if self.bus_owner.as_deref() != Some(reply_owner) {
            return;
        }
        let matches = self
            .settings_draft
            .in_flight
            .as_ref()
            .is_some_and(|request| request.id == id && request.bus_owner == reply_owner);
        if matches {
            self.settings_draft.confirm_after = self.alloc_id();
            self.settings_draft.in_flight = None;
            self.settings_draft.waiting_confirming_read = true;
            self.settings_draft.write_failed = false;
            self.settings_draft.write_uncertain = reply == SettingsWriteOutcome::Unknown;
        }
    }

    pub fn apply_logs_reply(&mut self, id: u64, reply_owner: &str, frozen: crate::logs::FrozenLog) {
        if let Some(in_flight) = &self.logs.in_flight
            && in_flight.id == id
            && in_flight.bus_owner == reply_owner
        {
            self.logs.frozen = Some(frozen);
            self.logs.in_flight = None;
        }
    }

    pub fn apply_start_reply(&mut self, id: u64, reply_owner: &str, res: Result<(), String>) {
        if let Some(in_flight) = &self.start
            && in_flight.id == id
            && in_flight.bus_owner == reply_owner
        {
            match res {
                Ok(()) => {
                    self.start = None;
                    self.start_error = None;
                }
                Err(e) => {
                    self.start_error = Some(e);
                    self.start = None;
                }
            }
        }
    }

    pub fn apply_restart_reply(&mut self, id: u64, reply_owner: &str, res: Result<(), String>) {
        if let Some(in_flight) = &self.restart
            && in_flight.id == id
            && in_flight.bus_owner == reply_owner
        {
            match res {
                Ok(()) => {
                    self.restart = None;
                    self.restart_error = None;
                }
                Err(e) => {
                    self.restart_error = Some(e);
                    self.restart = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_reply_does_not_overwrite_settings_draft_or_logs() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));

        controller.settings_draft.segment = Some(7);
        controller.settings_draft.segment_dirty = true;
        controller.logs.frozen = Some(crate::logs::FrozenLog {
            content: "pre-existing log".into(),
            outcome: crate::logs::LogOutcome::Complete,
        });

        let doc_json = r#"{
            "v": 1,
            "durable": "confirmed",
            "owner": "running",
            "health": "connected",
            "capture": "recording",
            "settings": {
                "draw_cursor": true,
                "start_paused": false,
                "segment_interval": 10
            },
            "saved_available": true
        }"#;

        controller.apply_status_reply(1, ":1.100", Ok(doc_json.into()));

        // Settings draft is preserved and still dirty because 10 != 7
        assert_eq!(controller.settings_draft.segment, Some(7));
        assert!(controller.settings_draft.segment_dirty);

        // Logs are untouched
        assert_eq!(
            controller.logs.frozen.as_ref().unwrap().content,
            "pre-existing log"
        );
    }

    #[test]
    fn test_clean_available_status_read_does_not_set_saved_verified() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));

        let doc_json = r#"{
            "v": 1,
            "durable": "confirmed",
            "owner": "running",
            "health": "connected",
            "capture": "recording",
            "settings": {
                "draw_cursor": true,
                "start_paused": false,
                "segment_interval": 10
            },
            "saved_available": true
        }"#;

        controller.apply_status_reply(1, ":1.100", Ok(doc_json.into()));
        assert!(!controller.settings_draft.saved_verified);
    }

    #[test]
    fn test_dirty_fields_clear_when_read_matches_requested() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));

        controller.settings_draft.segment = Some(7);
        controller.settings_draft.segment_dirty = true;

        let doc_json = r#"{
            "v": 1,
            "durable": "confirmed",
            "owner": "running",
            "health": "connected",
            "capture": "recording",
            "settings": {
                "draw_cursor": true,
                "start_paused": false,
                "segment_interval": 7
            },
            "saved_available": true
        }"#;

        controller.apply_status_reply(1, ":1.100", Ok(doc_json.into()));
        assert!(!controller.settings_draft.segment_dirty);
        assert!(!controller.settings_draft.saved_verified);
    }

    fn begin_segment_save(controller: &mut Controller) -> u64 {
        controller.settings_draft.segment = Some(7);
        controller.settings_draft.segment_dirty = true;
        let owner = controller.bus_owner.clone().unwrap();
        controller.start_settings_save(
            &owner,
            SettingsModel {
                draw_cursor: true,
                start_paused: false,
                segment_interval: 7,
                activity_source: false,
                activity_titles: false,
                activity_urls: false,
                activity_exclude_apps: Vec::new(),
                activity_exclude_titles: Vec::new(),
                activity_through_pause: false,
                activity_only: false,
                terminal: false,
                desktop_capture: true,
                journal_notice_alerts: false,
                terminal_status: String::new(),
            },
        )
    }

    fn saved_segment_reply() -> String {
        CURRENT_RESPONSE.replace("\"segment_interval\":300", "\"segment_interval\":7")
    }

    fn fresh_reply(controller: &mut Controller, reply: Result<String, ControlClientError>) {
        let id = controller.alloc_id();
        controller.apply_status_reply(id, ":1.100", reply);
    }

    #[test]
    fn saved_requires_a_read_started_after_write_completion() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        let save_id = begin_segment_save(&mut controller);
        let older_read_id = controller.alloc_id();
        controller.apply_settings_write_reply(save_id, ":1.100", SettingsWriteOutcome::Complete);
        controller.apply_status_reply(older_read_id, ":1.100", Ok(saved_segment_reply()));
        assert!(!controller.settings_draft.saved_verified);
        assert!(controller.settings_draft.waiting_confirming_read);
        fresh_reply(&mut controller, Ok(saved_segment_reply()));
        assert!(controller.settings_draft.saved_verified);
        assert!(!controller.settings_draft.waiting_confirming_read);
    }

    #[test]
    fn failed_followup_read_does_not_report_save_success_or_definite_failure() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        let id = begin_segment_save(&mut controller);
        controller.apply_settings_write_reply(id, ":1.100", SettingsWriteOutcome::Complete);
        fresh_reply(&mut controller, Err(ControlClientError::Timeout));
        assert!(!controller.settings_draft.saved_verified);
        assert!(!controller.settings_draft.write_failed);
        assert!(controller.settings_draft.waiting_confirming_read);
        assert!(controller.settings_draft.segment_dirty);
        fresh_reply(&mut controller, Ok(saved_segment_reply()));
        assert!(controller.settings_draft.saved_verified);
    }

    #[test]
    fn lost_reply_settles_when_a_fresh_read_establishes_every_requested_write() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        let id = begin_segment_save(&mut controller);
        controller.apply_settings_write_reply(id, ":1.100", SettingsWriteOutcome::Unknown);
        assert!(!controller.settings_draft.write_failed);
        assert!(controller.settings_draft.write_uncertain);
        fresh_reply(&mut controller, Ok(saved_segment_reply()));
        assert!(controller.settings_draft.saved_verified);
        assert!(!controller.settings_draft.write_uncertain);
    }

    #[test]
    fn partial_save_keeps_outstanding_edits_and_a_lost_reply_stays_unknown() {
        for outcome in [
            SettingsWriteOutcome::Rejected,
            SettingsWriteOutcome::Unknown,
        ] {
            let mut controller = Controller::new();
            controller.set_bus_owner(Some(":1.100".into()));
            controller.settings_draft.cursor = Some(false);
            controller.settings_draft.cursor_dirty = true;
            let id = begin_segment_save(&mut controller);
            controller.apply_settings_write_reply(id, ":1.100", outcome);
            fresh_reply(&mut controller, Ok(saved_segment_reply()));
            assert!(!controller.settings_draft.segment_dirty);
            assert!(controller.settings_draft.cursor_dirty);
            assert!(!controller.settings_draft.saved_verified);
            assert_eq!(
                controller.settings_draft.write_failed,
                outcome == SettingsWriteOutcome::Rejected
            );
            assert_eq!(
                controller.settings_draft.write_uncertain,
                outcome == SettingsWriteOutcome::Unknown
            );
        }
    }

    #[test]
    fn edits_made_after_save_are_preserved_without_a_whole_form_saved_claim() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        let id = begin_segment_save(&mut controller);
        controller.settings_draft.segment = Some(8);
        controller.settings_draft.segment_dirty = true;
        controller.apply_settings_write_reply(id, ":1.100", SettingsWriteOutcome::Complete);
        fresh_reply(&mut controller, Ok(saved_segment_reply()));
        assert_eq!(controller.settings_draft.segment, Some(8));
        assert!(controller.settings_draft.segment_dirty);
        assert!(!controller.settings_draft.saved_verified);
        assert!(!controller.settings_draft.waiting_confirming_read);
    }

    fn sample_baseline() -> SettingsModel {
        SettingsModel {
            draw_cursor: true,
            start_paused: false,
            segment_interval: 300,
            activity_source: false,
            activity_titles: false,
            activity_urls: false,
            activity_exclude_apps: Vec::new(),
            activity_exclude_titles: Vec::new(),
            activity_through_pause: false,
            activity_only: false,
            terminal: false,
            desktop_capture: true,
            journal_notice_alerts: false,
            terminal_status: String::new(),
        }
    }

    #[test]
    fn test_changed_writes_contains_only_dirty_fields() {
        let mut draft = SettingsDraft::default();
        assert!(draft.changed_writes().is_empty());

        draft.cursor = Some(false);
        assert!(draft.changed_writes().is_empty()); // not dirty yet

        draft.cursor_dirty = true;
        assert_eq!(
            draft.changed_writes(),
            vec![("draw_cursor", "false".to_string())]
        );

        draft.start_paused = Some(true);
        draft.start_paused_dirty = true;
        draft.segment = Some(15);
        draft.segment_dirty = true;

        assert_eq!(
            draft.changed_writes(),
            vec![
                ("draw_cursor", "false".to_string()),
                ("start_paused", "true".to_string()),
                ("segment_interval", "15".to_string()),
            ]
        );
    }

    #[test]
    fn test_changed_writes_activity_policy_carries_only_changed_choices() {
        let draft = SettingsDraft {
            activity_titles: Some(false),
            activity_titles_dirty: true,
            activity_through_pause: Some(true),
            activity_through_pause_dirty: true,
            // Shown but untouched: not sent, so it keeps the app's default.
            activity_source: Some(true),
            ..SettingsDraft::default()
        };

        let writes = draft.changed_writes();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].0, "activity_policy");
        let val: serde_json::Value = serde_json::from_str(&writes[0].1).unwrap();
        assert_eq!(
            val,
            serde_json::json!({"activity_titles": false, "activity_through_pause": true})
        );

        let mut saved = sample_baseline();
        assert!(!SettingsDraft::matches_writes(&saved, &writes));
        saved.activity_through_pause = true;
        assert!(SettingsDraft::matches_writes(&saved, &writes));
    }

    #[test]
    fn save_applies_exclusions_before_content_reads() {
        use std::cell::Cell;

        use solstone_linux::activity::{ActivityFacts, BoundBackends};
        use solstone_linux::activity_prefs::{ActivityPolicy, ActivityPrefs};
        use solstone_linux::activity_source::{
            ActivitySampler, ForegroundProvider, ForegroundRead, ForegroundWindow, PollInput,
        };
        use solstone_linux::config::Config;
        use solstone_linux::observer::ActivityState;

        struct Sentinel {
            app: &'static str,
            title: &'static str,
            identity_reads: Cell<usize>,
            title_reads: Cell<usize>,
            url_reads: Cell<usize>,
        }

        impl ForegroundProvider for Sentinel {
            fn read_foreground(
                &mut self,
                want_title: bool,
                _facts: &ActivityFacts,
            ) -> ForegroundRead {
                let title = if want_title {
                    self.title_reads.set(self.title_reads.get() + 1);
                    Some(self.title.to_string())
                } else {
                    self.identity_reads.set(self.identity_reads.get() + 1);
                    None
                };
                ForegroundRead::Window(ForegroundWindow {
                    app: self.app.into(),
                    app_id: None,
                    title,
                    pid: Some(4),
                    window_id: 9,
                    window_token: String::new(),
                })
            }

            fn read_committed_url(&mut self, _pid: u32) -> Option<String> {
                self.url_reads.set(self.url_reads.get() + 1);
                Some("https://user:secret@sentinel.example/path?q=1#frag".into())
            }
        }

        fn poll(sampler: &mut ActivitySampler, prefs: &ActivityPrefs, provider: &mut Sentinel) {
            sampler.poll(
                &PollInput {
                    now_ms: 1_000,
                    prefs: prefs.snapshot(),
                    activity: ActivityState::default(),
                    bound: BoundBackends::default(),
                    paused: false,
                    route: "gnome-shell",
                },
                provider,
                &ActivityFacts::default(),
                &mut || true,
            );
        }

        fn withheld(blob: &str) {
            assert!(!blob.contains("SENTINEL_APP"));
            assert!(!blob.contains("SENTINEL_TITLE"));
            assert!(!blob.contains("sentinel.example"));
            assert!(!blob.contains("secret"));
            assert!(!blob.contains("Notes"));
        }

        // What the app applies: its current choices with the sent ones on top.
        fn applied(base: &Config, sent: &str) -> ActivityPolicy {
            let mut policy = serde_json::to_value(ActivityPolicy::from_config(base)).unwrap();
            let sent: serde_json::Value = serde_json::from_str(sent).unwrap();
            for (key, value) in sent.as_object().unwrap() {
                policy[key] = value.clone();
            }
            serde_json::from_value(policy).unwrap()
        }

        let off = Config {
            activity_source: false,
            ..Config::default()
        };
        let draft = SettingsDraft {
            activity_source: Some(true),
            activity_source_dirty: true,
            activity_titles: Some(true),
            activity_titles_dirty: true,
            activity_urls: Some(true),
            activity_urls_dirty: true,
            activity_exclude_apps: Some(vec!["SENTINEL_APP".into()]),
            activity_exclude_apps_dirty: true,
            activity_exclude_titles: Some(vec!["SENTINEL_TITLE".into()]),
            activity_exclude_titles_dirty: true,
            ..SettingsDraft::default()
        };
        let writes = draft.changed_writes();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].0, "activity_policy");

        let policy = applied(&off, &writes[0].1);
        assert!(policy.activity_source);
        assert!(policy.activity_titles);
        assert!(policy.activity_urls);
        assert_eq!(
            policy.activity_exclude_apps,
            vec!["SENTINEL_APP".to_string()]
        );
        assert_eq!(
            policy.activity_exclude_titles,
            vec!["SENTINEL_TITLE".to_string()]
        );

        let prefs = ActivityPrefs::new(&off);
        let mut sampler = ActivitySampler::new();
        let mut provider = Sentinel {
            app: "SENTINEL_APP",
            title: "SENTINEL_TITLE",
            identity_reads: Cell::new(0),
            title_reads: Cell::new(0),
            url_reads: Cell::new(0),
        };
        poll(&mut sampler, &prefs, &mut provider);
        sampler.seal(2_000);
        assert_eq!(provider.identity_reads.get(), 0);
        assert_eq!(provider.title_reads.get(), 0);
        assert_eq!(provider.url_reads.get(), 0);
        withheld(&serde_json::to_string(&sampler.take_pending()).unwrap());

        prefs.apply_policy(policy);
        poll(&mut sampler, &prefs, &mut provider);
        sampler.seal(2_000);
        assert_eq!(provider.identity_reads.get(), 1);
        assert_eq!(provider.title_reads.get(), 0);
        assert_eq!(provider.url_reads.get(), 0);
        withheld(&serde_json::to_string(&sampler.take_pending()).unwrap());

        let title_draft = SettingsDraft {
            activity_source: Some(true),
            activity_source_dirty: true,
            activity_titles: Some(true),
            activity_titles_dirty: true,
            activity_urls: Some(true),
            activity_urls_dirty: true,
            activity_exclude_titles: Some(vec!["SENTINEL_TITLE".into()]),
            activity_exclude_titles_dirty: true,
            ..SettingsDraft::default()
        };
        let title_writes = title_draft.changed_writes();
        assert_eq!(title_writes.len(), 1);
        assert_eq!(title_writes[0].0, "activity_policy");
        let title_policy = applied(&Config::default(), &title_writes[0].1);
        assert!(title_policy.activity_exclude_apps.is_empty());
        let title_prefs = ActivityPrefs::new(&Config::default());
        title_prefs.apply_policy(title_policy);
        let mut title_sampler = ActivitySampler::new();
        let mut title_provider = Sentinel {
            app: "Notes",
            title: "SENTINEL_TITLE",
            identity_reads: Cell::new(0),
            title_reads: Cell::new(0),
            url_reads: Cell::new(0),
        };
        poll(&mut title_sampler, &title_prefs, &mut title_provider);
        title_sampler.seal(2_000);
        assert_eq!(title_provider.identity_reads.get(), 1);
        assert_eq!(title_provider.title_reads.get(), 1);
        assert_eq!(title_provider.url_reads.get(), 0);
        withheld(&serde_json::to_string(&title_sampler.take_pending()).unwrap());
    }

    #[test]
    fn test_superseded_or_mismatched_owner_is_ignored() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));

        let id1 = controller.start_intake_command(":1.100", IntakeCommand::Pause(10));
        let id2 = controller.start_intake_command(":1.100", IntakeCommand::Resume);

        // Reply for old id1 is ignored
        controller.apply_intake_reply(id1, ":1.100", Err(ControlClientError::Timeout));
        assert!(controller.intake_error.is_none());
        assert_eq!(controller.intake_command.as_ref().unwrap().id, id2);

        // Reply for wrong owner is ignored
        controller.apply_intake_reply(id2, ":1.999", Err(ControlClientError::NoOwner));
        assert!(controller.intake_error.is_none());
    }

    #[test]
    fn test_pause_ok_does_not_complete_until_subsequent_status_matches() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));

        let id = controller.start_intake_command(":1.100", IntakeCommand::Pause(60));
        controller.apply_intake_reply(id, ":1.100", Ok("ok".into()));

        // In-flight command is NOT completed yet
        assert!(controller.intake_command.is_some());

        // Status still says recording
        let rec_json = r#"{
            "v": 1,
            "durable": "confirmed",
            "owner": "running",
            "health": "connected",
            "capture": "recording",
            "settings": {
                "draw_cursor": true,
                "start_paused": false,
                "segment_interval": 10
            }
        }"#;
        controller.apply_status_reply(id, ":1.100", Ok(rec_json.into()));
        assert!(controller.intake_command.is_some());

        // Now status says paused
        let pau_json = r#"{
            "v": 1,
            "durable": "confirmed",
            "owner": "running",
            "health": "connected",
            "capture": "paused",
            "pause_bounded": true,
            "settings": {
                "draw_cursor": true,
                "start_paused": false,
                "segment_interval": 10
            }
        }"#;
        let read_id = controller.alloc_id();
        controller.apply_status_reply(read_id, ":1.100", Ok(pau_json.into()));
        assert!(controller.intake_command.is_none());
    }

    #[test]
    fn test_transport_error_decodes_to_unknown() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));

        controller.apply_status_reply(1, ":1.100", Err(ControlClientError::Timeout));
        assert_eq!(controller.document.view, SessionView::Unknown);
        assert!(!controller.document.saved_available);
    }

    #[test]
    fn intake_read_started_before_dispatch_completion_cannot_enable_the_next_change() {
        let mut c = Controller::new();
        c.set_bus_owner(Some(":1.100".into()));
        let id = c.start_intake_command(":1.100", IntakeCommand::Pause(0));
        let early_read = c.alloc_id();
        let paused = CURRENT_RESPONSE.replace("recording", "paused");
        c.apply_status_reply(early_read, ":1.100", Ok(paused.clone()));
        assert!(c.intake_command.is_some());
        c.apply_intake_reply(id, ":1.100", Ok("ok".into()));
        c.apply_status_reply(early_read, ":1.100", Ok(paused.clone()));
        assert!(c.intake_command.is_some());
        let fresh_read = c.alloc_id();
        c.apply_status_reply(fresh_read, ":1.100", Ok(paused));
        assert!(c.intake_command.is_none());
    }

    #[test]
    fn acknowledged_intake_change_has_a_bound_and_only_fresh_matching_state_clears_uncertainty() {
        for command in [IntakeCommand::Pause(0), IntakeCommand::Resume] {
            let mut c = Controller::new();
            c.set_bus_owner(Some(":1.100".into()));
            c.document = decode_control_str(CURRENT_RESPONSE).unwrap();
            let id = c.start_intake_command(":1.100", command.clone());
            c.apply_intake_reply(id, ":1.100", Ok("ok".into()));
            assert!(c.intake_command.is_some());
            c.expire_intake(c.intake_deadline.unwrap());
            assert!(c.intake_command.is_none());
            assert!(c.intake_error_key.is_some());
            let id = c.alloc_id();
            c.apply_status_reply(id, ":1.100", Err(ControlClientError::Timeout));
            assert!(c.intake_error_key.is_some());
            let reply = match command {
                IntakeCommand::Pause(_) => CURRENT_RESPONSE.replace("recording", "paused"),
                IntakeCommand::Resume => CURRENT_RESPONSE.into(),
            };
            let id = c.alloc_id();
            c.apply_status_reply(id, ":1.100", Ok(reply));
            assert!(c.intake_error_key.is_none());
        }
    }

    #[test]
    fn save_reconciliation_survives_owner_replacement_without_erasing_partial_edits() {
        for complete in [false, true] {
            let mut c = Controller::new();
            c.set_bus_owner(Some(":1.old".into()));
            c.document = decode_control_str(CURRENT_RESPONSE).unwrap();
            c.settings_draft.segment = Some(7);
            c.settings_draft.segment_dirty = true;
            c.settings_draft.cursor = Some(false);
            c.settings_draft.cursor_dirty = true;
            let wanted = SettingsModel {
                segment_interval: 7,
                draw_cursor: false,
                ..c.document.settings.clone()
            };
            let write_id = c.start_settings_save(":1.old", wanted);
            c.set_bus_owner(Some(":1.new".into()));
            c.apply_settings_write_reply(write_id, ":1.old", SettingsWriteOutcome::Complete);
            assert!(c.settings_draft.waiting_confirming_read);
            let mut reply = response_with_effective(7);
            if complete {
                reply = reply.replace("\"draw_cursor\":true", "\"draw_cursor\":false");
            }
            let id = c.alloc_id();
            c.apply_status_reply(id, ":1.new", Ok(reply));
            assert_eq!(c.settings_draft.saved_verified, complete);
            assert!(!c.settings_draft.segment_dirty);
            assert_eq!(c.settings_draft.cursor_dirty, !complete);
            assert_eq!(c.settings_draft.write_uncertain, !complete);
        }
    }

    #[test]
    fn new_save_and_changed_instance_facts_invalidate_previous_restart_success() {
        let mut c = Controller::new();
        c.set_bus_owner(Some(":1.old".into()));
        c.document = decode_control_str(&response_with_effective(300)).unwrap();
        c.restart_verified = true;
        begin_segment_save(&mut c);
        assert!(!c.restart_verified);
        c.restart_verified = true;
        let mismatch = response_with_effective(7).replace(
            "\"effective\":{\"draw_cursor\":true",
            "\"effective\":{\"draw_cursor\":false",
        );
        c.apply_status_reply(100, ":1.old", Ok(mismatch));
        assert!(!c.restart_verified);
        c.restart_verified = true;
        c.set_bus_owner(None);
        assert!(!c.restart_verified);
    }

    #[test]
    fn confirming_one_mark_cannot_hide_a_later_replacement_ceremony() {
        let mark = r##"{"icon1":{"name":"circle","svg":"<circle cx='12' cy='12' r='8'/>","color":{"name":"amber","hex":"#f59e0b"},"rot":0},"icon2":{"name":"circle","svg":"<circle cx='12' cy='12' r='8'/>","color":{"name":"magenta","hex":"#c026d3"},"rot":45},"words":["afoot","unfixed"]}"##;
        let pending = format!(
            "{},\"attempt\":{{\"id\":\"a\",\"pairing_id\":\"pair-a\",\"state\":\"pending\",\"mark\":\"afoot·unfixed\"}},\"pending_mark\":{mark}}}",
            CURRENT_RESPONSE.strip_suffix('}').unwrap()
        );
        let confirmed = format!(
            "{},\"confirmed_mark\":{mark}}}",
            CURRENT_RESPONSE.strip_suffix('}').unwrap()
        );
        let mut c = Controller::new();
        c.set_bus_owner(Some(":1.100".into()));
        c.apply_status_reply(1, ":1.100", Ok(pending));
        let shown = c.pairing_presentation().unwrap();
        let (id, _) = c.answer_presented(&shown, true).unwrap();
        c.apply_pairing_reply(id, ":1.100", Ok(confirmed.clone()));
        let id = c.alloc_id();
        c.apply_status_reply(id, ":1.100", Ok(confirmed.clone()));
        assert_eq!(c.pairing_attempt_outcome.as_deref(), Some("confirmed"));
        let id = c.start_pairing(":1.100", PairingCommand::Begin("new link".into()));
        let replacement_mark = mark.replace("afoot", "verse");
        let replacement = format!(
            "{},\"attempt\":{{\"id\":\"b\",\"pairing_id\":\"pair-b\",\"state\":\"pending\",\"mark\":\"verse·unfixed\"}},\"pending_mark\":{replacement_mark}}}",
            confirmed.strip_suffix('}').unwrap()
        );
        c.apply_pairing_reply(id, ":1.100", Ok(replacement.clone()));
        let id = c.alloc_id();
        c.apply_status_reply(id, ":1.100", Ok(replacement));
        assert_eq!(c.pairing_presentation().unwrap().attempt_id, "b");
        assert!(
            crate::copy_map::map_pairing(&c.document, c.pairing_attempt_outcome.as_deref())
                .confirm_action
                .is_some()
        );
    }

    fn response_with_effective(segment: i64) -> String {
        CURRENT_RESPONSE.replace("\"saved_available\":true}",
            "\"saved_available\":true,\"effective\":{\"draw_cursor\":true,\"start_paused\":false,\"segment_interval\":300}}")
            .replace("\"segment_interval\":300", &format!("\"segment_interval\":{segment}"))
    }

    #[test]
    fn restart_waits_for_a_new_owned_instance_and_verified_saved_effective_values() {
        let wanted = decode_control_str(&response_with_effective(7))
            .unwrap()
            .settings;
        for (owner, pid, service_pid, reply) in [
            (":1.old", Some(40), Some(40), Ok(response_with_effective(7))),
            (":1.new", Some(40), Some(40), Ok(response_with_effective(7))),
            (":1.old", Some(41), Some(41), Ok(response_with_effective(7))),
            (":1.new", Some(41), Some(99), Ok(response_with_effective(7))),
            (":1.new", Some(41), Some(41), Ok(response_with_effective(8))),
            (
                ":1.new",
                Some(41),
                Some(41),
                Ok(response_with_effective(7)
                    .replace("\"saved_available\":true", "\"saved_available\":false")),
            ),
            (
                ":1.new",
                Some(41),
                Some(41),
                Err(ControlClientError::Timeout),
            ),
        ] {
            let mut c = Controller::new();
            c.set_bus_owner(Some(":1.old".into()));
            c.start_service_restart(":1.old");
            c.restart_expected = Some((
                ":1.old".into(),
                40,
                Some(wanted.clone()),
                std::time::Instant::now(),
            ));
            c.observe_service_reply(10, owner, pid, service_pid, reply);
            assert!(!c.restart_verified);
            assert!(c.restart.is_some());
            c.observe_service_reply(
                11,
                ":1.new",
                Some(41),
                Some(41),
                Ok(response_with_effective(7)),
            );
            assert!(c.restart_verified);
            assert!(c.restart.is_none());
        }
    }

    #[test]
    fn older_daemon_recovery_uses_fresh_settings_without_pre_restart_defaults() {
        let mut c = Controller::new();
        c.observe_service_reply(
            1,
            ":1.old",
            Some(40),
            Some(40),
            Err(ControlClientError::UnknownMethod),
        );
        assert!(c.older_daemon);
        assert!(!c.document.saved_available);
        c.start_service_restart(":1.old");
        c.restart_expected = Some((":1.old".into(), 40, None, std::time::Instant::now()));
        c.observe_service_reply(
            2,
            ":1.old",
            Some(40),
            Some(40),
            Ok(response_with_effective(9)),
        );
        assert!(!c.restart_verified);
        c.observe_service_reply(
            3,
            ":1.new",
            Some(41),
            Some(41),
            Ok(response_with_effective(9)),
        );
        assert!(c.restart_verified);
    }

    #[test]
    fn start_acknowledgement_is_not_a_status_confirmation() {
        let mut c = Controller::new();
        c.start_service_start("");
        c.observe_service_reply(
            2,
            ":1.new",
            Some(41),
            Some(41),
            Err(ControlClientError::Timeout),
        );
        assert!(c.start.is_some());
        c.observe_service_reply(3, ":1.new", Some(41), Some(41), Ok(CURRENT_RESPONSE.into()));
        assert!(c.start.is_none());
    }

    #[test]
    fn unsupported_pairing_reply_invalidates_the_previous_presentation() {
        let mut c = Controller::new();
        c.set_bus_owner(Some(":1.old".into()));
        c.document = decode_control_str(CURRENT_RESPONSE).unwrap();
        let id = c.start_pairing(":1.old", PairingCommand::Begin("pending".into()));
        c.apply_pairing_reply(
            id,
            ":1.old",
            Ok(CURRENT_RESPONSE.replace("\"v\":1", "\"v\":99")),
        );
        assert_eq!(c.document.view, SessionView::Unknown);
        assert!(c.pairing_presentation().is_none());
    }

    const CURRENT_RESPONSE: &str = r#"{"v":1,"durable":"confirmed","owner":"running","health":"connected","capture":"recording","settings":{"draw_cursor":true,"start_paused":false,"segment_interval":300},"saved_available":true}"#;

    #[test]
    fn failed_reads_do_not_consume_drafts_or_finish_resume() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        controller.settings_draft.segment = Some(1);
        controller.settings_draft.segment_dirty = true;
        controller.start_intake_command(":1.100", IntakeCommand::Resume);
        controller.apply_status_reply(2, ":1.100", Err(ControlClientError::Timeout));
        assert!(controller.settings_draft.segment_dirty);
        assert!(controller.intake_command.is_some());
        assert!(!controller.settings_draft.saved_verified);

        let unreadable =
            CURRENT_RESPONSE.replace("\"saved_available\":true", "\"saved_available\":false");
        controller.apply_status_reply(3, ":1.100", Ok(unreadable));
        assert!(controller.settings_draft.segment_dirty);
    }

    #[test]
    fn owner_loss_invalidates_status_and_fences_old_mutation_replies() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        controller.apply_status_reply(1, ":1.100", Ok(CURRENT_RESPONSE.into()));
        assert_eq!(controller.document.view, SessionView::Confirmed);
        let pairing_id =
            controller.start_pairing(":1.100", PairingCommand::Begin("synthetic".into()));
        let save_id =
            controller.start_settings_save(":1.100", controller.document.settings.clone());
        controller.set_bus_owner(None);
        assert_eq!(controller.document.view, SessionView::Unknown);
        controller.set_bus_owner(Some(":1.200".into()));
        controller.apply_pairing_reply(pairing_id, ":1.100", Ok(CURRENT_RESPONSE.into()));
        controller.apply_settings_write_reply(save_id, ":1.100", SettingsWriteOutcome::Complete);
        assert_eq!(controller.document.view, SessionView::Unknown);
        assert!(!controller.settings_draft.saved_verified);
    }

    #[test]
    fn older_status_cannot_replace_newer_success_or_unavailability() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        controller.apply_status_reply(20, ":1.100", Ok(CURRENT_RESPONSE.into()));
        controller.apply_status_reply(19, ":1.100", Err(ControlClientError::Timeout));
        assert_eq!(controller.document.view, SessionView::Confirmed);
        controller.apply_status_reply(21, ":1.100", Err(ControlClientError::Timeout));
        controller.apply_status_reply(20, ":1.100", Ok(CURRENT_RESPONSE.into()));
        assert_eq!(controller.document.view, SessionView::Unknown);
    }

    #[cfg(feature = "spl2")]
    #[test]
    fn verified_success_requires_the_reply_for_this_question() {
        for (reply_bus, attempt, pair, success) in [
            (":1.100", "spl2-local-7", "generation", true),
            (":1.101", "spl2-local-7", "generation", false),
            (":1.100", "spl2-local-8", "generation", false),
            (":1.100", "spl2-local-7", "different", false),
            (":1.100", "", "", false),
        ] {
            let mut c = Controller::new();
            c.set_bus_owner(Some(":1.100".into()));
            let id = c.start_pairing(
                ":1.100",
                PairingCommand::Verified {
                    attempt: "spl2-local-7".into(),
                    id: "generation".into(),
                    checking: true,
                },
            );
            let mut reply: serde_json::Value = serde_json::from_str(CURRENT_RESPONSE).unwrap();
            if !attempt.is_empty() {
                reply["attempt"] =
                    serde_json::json!({"id":attempt,"pairing_id":pair,"state":"confirmed"});
            }
            c.apply_pairing_reply(id, reply_bus, Ok(reply.to_string()));
            c.apply_status_reply(id + 1, ":1.100", Ok(CURRENT_RESPONSE.into()));
            assert_eq!(
                c.pairing_attempt_outcome.as_deref() == Some("confirmed"),
                success
            );
            assert_eq!(c.connected_from_offer, success);
        }
    }

    #[test]
    fn answer_is_bound_to_the_displayed_attempt_and_mark() {
        use solstone_linux::copy::CopyKey;
        use solstone_linux::window_control::{AttemptModel, MarkColorDocument, MarkIconDocument};
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        controller.document = decode_control_str(CURRENT_RESPONSE).unwrap();
        controller.document.view = SessionView::Pending;
        controller.document.durable = "unpaired".into();
        controller.document.owner = "absent".into();
        controller.document.health = "not-reported".into();
        controller.document.attempt = Some(AttemptModel {
            id: "candidate-a".into(),
            pairing_id: "ceremony-a".into(),
            state: "pending".into(),
            mark: Some("afoot·unfixed".into()),
        });
        let icon = MarkIconDocument {
            name: "circle".into(),
            svg: "<circle cx='12' cy='12' r='8'/>".into(),
            color: MarkColorDocument {
                name: "amber".into(),
                hex: "#f59e0b".into(),
            },
            rot: 0,
        };
        controller.document.pending_mark = Some(MarkRenderDocument {
            icon1: icon.clone(),
            icon2: icon,
            words: ["afoot".into(), "unfixed".into()],
        });
        let shown = controller.pairing_presentation().unwrap();
        controller.document.attempt.as_mut().unwrap().id = "candidate-b".into();
        controller.document.attempt.as_mut().unwrap().pairing_id = "ceremony-b".into();
        controller.document.pending_mark.as_mut().unwrap().words[0] = "verse".into();
        assert_eq!(
            controller.answer_presented(&shown, true),
            Err(CopyKey::PairingStale)
        );
        assert!(controller.pairing.is_none());

        let current = controller.pairing_presentation().unwrap();
        let (_, command) = controller.answer_presented(&current, true).unwrap();
        assert_eq!(
            command,
            PairingCommand::Answer {
                attempt_id: current.attempt_id.clone(),
                pairing_id: current.pairing_id.clone(),
                accept: true,
            }
        );
        assert_eq!(
            controller.answer_presented(&current, true),
            Err(CopyKey::PairingStale)
        );
        controller.set_bus_owner(None);
        assert_eq!(
            controller.answer_presented(&current, true),
            Err(CopyKey::PairingStale)
        );
    }

    mod local_journal_offer {
        use super::*;
        use solstone_linux::window_control::decode_control_str;

        const UNPAIRED: &str = r#"{"v":1,"durable":"unpaired","owner":"absent","health":"not-reported","capture":"","settings":{"draw_cursor":true,"start_paused":false,"segment_interval":300},"saved_available":true}"#;
        const CONFIRMED: &str = r#"{"v":1,"durable":"confirmed","owner":"running","health":"connected","capture":"recording","settings":{"draw_cursor":true,"start_paused":false,"segment_interval":300},"saved_available":true}"#;

        fn offer() -> LocalJournalOffer {
            LocalJournalOffer {
                instance_id: "instance".into(),
                mark: MarkRenderDocument {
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
            }
        }

        fn unpaired_with_offer() -> Controller {
            let mut c = Controller::new();
            c.bus_owner = Some(":1.1".into());
            c.document = decode_control_str(UNPAIRED).unwrap();
            c.local_journal_offer = Some(offer());
            c
        }

        #[test]
        fn the_press_carries_the_journal_shown_and_only_one_runs_at_a_time() {
            let mut c = unpaired_with_offer();
            let (_, instance) = c.start_connect_local_journal(":1.1").unwrap();
            assert_eq!(instance, "instance");
            assert!(c.start_connect_local_journal(":1.1").is_none());
        }

        #[test]
        fn nothing_is_offered_to_an_app_that_holds_a_pairing() {
            let mut c = unpaired_with_offer();
            c.document = decode_control_str(CONFIRMED).unwrap();
            assert!(c.offer_to_show().is_none());
            assert!(c.start_connect_local_journal(":1.1").is_none());
            assert!(c.pairing.is_none());
        }

        #[test]
        fn local_setup_yields_to_a_found_journal_or_pairing() {
            let mut c = unpaired_with_offer();
            assert!(!c.can_setup_local_journal());
            c.local_journal_offer = None;
            assert!(c.can_setup_local_journal());
            c.start_pairing(":1.1", PairingCommand::Begin("private link".into()));
            assert!(!c.can_setup_local_journal());
            c.pairing = None;
            c.document.durable = "held".into();
            assert!(!c.can_setup_local_journal());
            c.document = decode_control_str(CONFIRMED).unwrap();
            assert!(!c.can_setup_local_journal());
        }

        #[test]
        fn fresh_setup_does_not_need_an_app_service_but_keeps_an_existing_pairing() {
            let mut c = Controller::new();
            assert!(!c.can_setup_local_journal());
            c.local_pairing_absent = true;
            assert!(c.can_setup_local_journal());
            c.local_pairing_absent = false;
            assert!(!c.can_setup_local_journal());
        }

        #[test]
        fn a_connect_that_lands_leaves_no_offer_and_remembers_how_it_connected() {
            let mut c = unpaired_with_offer();
            let (id, _) = c.start_connect_local_journal(":1.1").unwrap();
            c.apply_pairing_reply(id, ":1.1", Ok(CONFIRMED.to_string()));
            assert!(c.connected_from_offer);
            assert!(c.offer_to_show().is_none());
            assert!(c.pairing.is_none());
        }

        #[test]
        fn a_status_poll_answered_during_the_press_doesnt_lose_how_it_connected() {
            let mut c = unpaired_with_offer();
            let (id, _) = c.start_connect_local_journal(":1.1").unwrap();
            c.last_status_id = id + 1;
            c.apply_pairing_reply(id, ":1.1", Ok(CONFIRMED.to_string()));
            assert!(c.connected_from_offer);
            assert!(c.local_journal_offer.is_none());
        }

        #[test]
        fn a_connect_that_fails_keeps_the_offer_for_another_try() {
            let mut c = unpaired_with_offer();
            let (id, _) = c.start_connect_local_journal(":1.1").unwrap();
            let failed = UNPAIRED.replacen(
                r#""capture":"","#,
                r#""capture":"","fault":"local-connect-failed","#,
                1,
            );
            c.apply_pairing_reply(id, ":1.1", Ok(failed));
            assert!(!c.connected_from_offer);
            assert!(c.offer_to_show().is_some());
            assert_eq!(
                crate::copy_map::map_pairing(&c.document, None).title,
                Some(solstone_linux::copy::CopyKey::LocalJournalConnectFailed)
            );
        }
    }
}

#[cfg(test)]
mod journal_link_tests {
    use super::{Controller, PendingJournalLink, PendingOpenTarget, open_journal_method_target};
    use solstone_linux::window_control::SessionView;

    #[test]
    fn a_later_target_survives_an_earlier_completion_and_failed_launch_is_retryable() {
        let mut pending: PendingJournalLink<String> = PendingJournalLink::default();
        pending.replace("/app/open/first".into());
        let (first, _) = pending.current().unwrap();
        pending.replace("/app/open/second~090020".into());
        assert!(!pending.finish(first, true));
        assert!(!pending.finish(first, false));
        let (second, path) = pending.current().unwrap();
        assert_eq!(path, "/app/open/second~090020");
        assert!(pending.finish(second, false));
        assert_eq!(pending.current().unwrap().1, path);
        assert!(pending.finish(second, true));
        assert!(pending.current().is_none());
    }

    #[test]
    fn held_invite_controller_transitions_and_isolation_from_open_links() {
        use super::{HeldInviteFeedback, HeldInviteRequestKind};
        use solstone_linux::copy::CopyKey;
        use solstone_linux::dbus_client::ControlClientError;

        let doc = |open_journal: Option<&str>, held: Option<&str>| {
            serde_json::json!({
                "v": 1,
                "durable": "confirmed",
                "owner": "running",
                "attempt": null,
                "health": "connected",
                "capture": "idle",
                "settings": {"draw_cursor": true, "start_paused": false, "segment_interval": 300},
                "restart_required": null,
                "open_journal": open_journal,
                "fault": null,
                "held_social_join": held
            })
            .to_string()
        };

        let mut c = Controller::new();
        c.set_bus_owner(Some(":1.1".into()));

        // Initial social join returning needs-update shows State A with NO re-probe feedback.
        c.pending_social_join
            .replace("/app/experiences/?join=encoded".into());
        let (generation, _) = c.pending_social_join.current().unwrap();
        let id = c
            .start_held_invite_request(":1.1", HeldInviteRequestKind::Initial)
            .unwrap();
        c.apply_held_invite_reply(
            id,
            ":1.1",
            Some(generation),
            Ok(doc(Some("social-needs-update"), Some("needs-update"))),
        );
        assert!(c.pending_social_join.current().is_none());
        assert_eq!(c.document.held_social_join.as_deref(), Some("needs-update"));
        assert_eq!(c.held_invite_feedback, None);
        assert_eq!(c.browser_error, None);

        // Retry returning still 404/501 sets StillNeedsUpdate feedback.
        let id = c
            .start_held_invite_request(":1.1", HeldInviteRequestKind::Retry)
            .unwrap();
        c.apply_held_invite_reply(
            id,
            ":1.1",
            None,
            Ok(doc(Some("social-needs-update"), Some("needs-update"))),
        );
        assert_eq!(
            c.held_invite_feedback,
            Some(HeldInviteFeedback::StillNeedsUpdate)
        );

        // Retry returning 302 updates card to not-ready and sets StillNotReady feedback.
        let id = c
            .start_held_invite_request(":1.1", HeldInviteRequestKind::Retry)
            .unwrap();
        c.apply_held_invite_reply(
            id,
            ":1.1",
            None,
            Ok(doc(Some("social-not-ready"), Some("not-ready"))),
        );
        assert_eq!(c.document.held_social_join.as_deref(), Some("not-ready"));
        assert_eq!(
            c.held_invite_feedback,
            Some(HeldInviteFeedback::StillNotReady)
        );

        // Retry returning unreachable keeps card state and sets Unreachable feedback.
        let id = c
            .start_held_invite_request(":1.1", HeldInviteRequestKind::Retry)
            .unwrap();
        c.apply_held_invite_reply(
            id,
            ":1.1",
            None,
            Ok(doc(Some("social-unreachable"), Some("not-ready"))),
        );
        assert_eq!(c.document.held_social_join.as_deref(), Some("not-ready"));
        assert_eq!(
            c.held_invite_feedback,
            Some(HeldInviteFeedback::Unreachable)
        );

        // Retry hitting D-Bus error sets Unreachable feedback without dropping card.
        let id = c
            .start_held_invite_request(":1.1", HeldInviteRequestKind::Retry)
            .unwrap();
        c.apply_held_invite_reply(id, ":1.1", None, Err(ControlClientError::Timeout));
        assert_eq!(c.document.held_social_join.as_deref(), Some("not-ready"));
        assert_eq!(
            c.held_invite_feedback,
            Some(HeldInviteFeedback::Unreachable)
        );

        // Normal /app/open/... link does not disturb held_social_join or held_invite_feedback.
        c.pending_journal_link
            .replace(PendingOpenTarget::Path("/app/open/opaque".into()));
        let (open_gen, _) = c.pending_journal_link.current().unwrap();
        let open_id = c.alloc_id();
        c.browser_request = Some(super::InFlight {
            id: open_id,
            bus_owner: ":1.1".into(),
            payload: (),
        });
        c.apply_open_journal_reply(
            open_id,
            ":1.1",
            Some(open_gen),
            Ok(doc(Some("opened"), Some("not-ready"))),
        );
        assert!(c.pending_journal_link.current().is_none());
        assert_eq!(c.document.held_social_join.as_deref(), Some("not-ready"));
        assert_eq!(c.browser_error, None);

        // Normal `open journal` auto-replaying on 200 clears held_social_join and feedback.
        let open_id = c.alloc_id();
        c.browser_request = Some(super::InFlight {
            id: open_id,
            bus_owner: ":1.1".into(),
            payload: (),
        });
        c.apply_open_journal_reply(open_id, ":1.1", None, Ok(doc(Some("opened"), None)));
        assert_eq!(c.document.held_social_join, None);
        assert_eq!(c.held_invite_feedback, None);
        assert_eq!(c.browser_error, None);

        // Discard clears pending_social_join, held_social_join, and feedback.
        c.pending_social_join
            .replace("/app/experiences/?join=encoded".into());
        let id = c
            .start_held_invite_request(":1.1", HeldInviteRequestKind::Discard)
            .unwrap();
        c.apply_held_invite_reply(id, ":1.1", None, Ok(doc(None, None)));
        assert!(c.pending_social_join.current().is_none());
        assert_eq!(c.document.held_social_join, None);
        assert_eq!(c.held_invite_feedback, None);

        // Retry returning `unavailable` (probe 200, browser launch failed) surfaces BrowserOpenFailed.
        let id = c
            .start_held_invite_request(":1.1", HeldInviteRequestKind::Retry)
            .unwrap();
        c.apply_held_invite_reply(
            id,
            ":1.1",
            None,
            Ok(doc(Some("unavailable"), Some("needs-update"))),
        );
        assert_eq!(c.browser_error, Some(CopyKey::BrowserOpenFailed));
        assert_eq!(c.held_invite_feedback, None);
    }

    #[test]
    fn journal_root_open_uses_open_journal_and_stays_non_sticky_across_non_confirmed_views() {
        assert_eq!(open_journal_method_target(None), None);
        assert_eq!(
            open_journal_method_target(Some(&PendingOpenTarget::Root)),
            None
        );
        assert_eq!(
            open_journal_method_target(Some(&PendingOpenTarget::Path("/app/open/tok".into()))),
            Some("/app/open/tok")
        );

        let status_json = |durable: &str, health: &str, open_journal: Option<&str>| {
            let oj = open_journal
                .map(|s| format!("\"{s}\""))
                .unwrap_or_else(|| "null".into());
            format!(
                r#"{{"v":1,"durable":"{durable}","owner":"running","attempt":null,"health":"{health}","capture":"capturing","settings":{{"draw_cursor":false,"start_paused":false,"segment_interval":300}},"restart_required":null,"open_journal":{oj},"fault":null}}"#
            )
        };

        // 1. Confirmed connecting stays armed until connected, then clears cleanly on open reply.
        let mut c = Controller::new();
        c.set_bus_owner(Some(":1.1".into()));
        c.arm_journal_root_open();
        assert!(matches!(
            c.pending_journal_link.current(),
            Some((_, PendingOpenTarget::Root))
        ));
        let status_id = c.alloc_id();
        c.apply_status_reply(
            status_id,
            ":1.1",
            Ok(status_json("confirmed", "connecting", None)),
        );
        assert_eq!(c.document.view, SessionView::Confirmed);
        assert!(matches!(
            c.pending_journal_link.current(),
            Some((_, PendingOpenTarget::Root))
        ));

        let (open_gen, _) = c.pending_journal_link.current().unwrap();
        let open_id = c.alloc_id();
        c.browser_request = Some(super::InFlight {
            id: open_id,
            bus_owner: ":1.1".into(),
            payload: (),
        });
        c.apply_open_journal_reply(
            open_id,
            ":1.1",
            Some(open_gen),
            Ok(status_json("confirmed", "connected", Some("opened"))),
        );
        assert!(c.pending_journal_link.current().is_none());
        assert_eq!(c.browser_error, None);

        // The journal has let this computer go: no word about the browser, and a page the
        // owner asked for is still wanted once it is paired again.
        c.pending_journal_link
            .replace(PendingOpenTarget::Path("/app/today".into()));
        let generation = c.pending_journal_link.current().map(|(id, _)| id);
        let open_id = c.alloc_id();
        c.browser_request = Some(super::InFlight {
            id: open_id,
            bus_owner: ":1.1".into(),
            payload: (),
        });
        c.apply_open_journal_reply(
            open_id,
            ":1.1",
            generation,
            Ok(status_json(
                "confirmed",
                "re-pair-required",
                Some("not-opened"),
            )),
        );
        assert!(c.pending_journal_link.current().is_some());
        assert_eq!(c.browser_error, None);
        let link_id = c.start_pairing(":1.1", super::PairingCommand::Begin("link".into()));
        c.apply_pairing_reply(
            link_id,
            ":1.1",
            Ok(status_json("confirmed", "re-pair-required", None)),
        );
        assert_eq!(
            crate::copy_map::map_pairing(&c.document, c.pairing_attempt_outcome.as_deref()).title,
            Some(solstone_linux::copy::CopyKey::PairingFailed)
        );
        let status_id = c.alloc_id();
        c.apply_status_reply(
            status_id,
            ":1.1",
            Ok(status_json("confirmed", "connected", None)),
        );
        assert_eq!(c.pairing_attempt_outcome, None);

        // 2. Every resolved non-Confirmed view clears pending Root (unpaired, refused/disconnected
        // with durable == "confirmed", mark-held, offline/unavailable) while keeping Path sticky.
        for (durable, health) in [
            ("unpaired", "unpaired"),
            ("confirmed", "re-pair-required"),
            ("confirmed", "pairing-required"),
            ("confirmed", "journal-mark-held"),
            ("confirmed", "offline"),
            ("confirmed", "transport-unavailable"),
        ] {
            let mut ctrl = Controller::new();
            ctrl.set_bus_owner(Some(":1.1".into()));
            ctrl.arm_journal_root_open();
            assert!(ctrl.pending_journal_link.current().is_some());
            let sid = ctrl.alloc_id();
            ctrl.apply_status_reply(sid, ":1.1", Ok(status_json(durable, health, None)));
            assert!(
                ctrl.pending_journal_link.current().is_none(),
                "pending Root should clear for ({durable}, {health}), view={:?}",
                ctrl.document.view
            );
            // Already-resolved non-Confirmed controller must not arm Root on later SHOW_CLICKED_LINK.
            ctrl.arm_journal_root_open();
            assert!(
                ctrl.pending_journal_link.current().is_none(),
                "arm_journal_root_open must not arm on resolved non-Confirmed ({durable}, {health})"
            );

            // Explicit /app/open/... Path remains sticky across the same resolved state.
            ctrl.pending_journal_link
                .replace(PendingOpenTarget::Path("/app/open/tok".into()));
            let sid2 = ctrl.alloc_id();
            ctrl.apply_status_reply(sid2, ":1.1", Ok(status_json(durable, health, None)));
            assert!(matches!(
                ctrl.pending_journal_link.current(),
                Some((_, PendingOpenTarget::Path(_)))
            ));
        }
    }
}
