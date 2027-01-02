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
pub struct ObsidianScanCache {
    pub was_off: bool,
    pub last_scanned: Option<std::time::Instant>,
}

#[allow(dead_code)]
pub struct Controller {
    pub refreshing: bool,
    next_id: std::rc::Rc<std::cell::Cell<u64>>,
    last_status_id: u64,
    /// Monotonic watermark across polls and status-advancing replies; never reset
    /// on bus-owner transitions so a slower poll from an older owner or an
    /// `OwnerAbsent` cannot overwrite a newer observation.
    last_observation_id: u64,
    pub service_owner_pid: Option<u32>,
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
    /// No journal was connected here at the last word on it.
    without_journal: bool,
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
        Self::with_shared_seq(std::rc::Rc::new(std::cell::Cell::new(1)))
    }

    pub fn with_shared_seq(next_id: std::rc::Rc<std::cell::Cell<u64>>) -> Self {
        Self {
            refreshing: false,
            next_id,
            last_status_id: 0,
            last_observation_id: 0,
            service_owner_pid: None,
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
            without_journal: false,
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
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        id
    }

    pub fn is_stale_observation(&self, id: u64) -> bool {
        id < self.last_observation_id
    }

    pub fn record_observation_id(&mut self, id: u64) {
        self.last_observation_id = self.last_observation_id.max(id);
    }

    fn advance_status_id(&mut self, id: u64) {
        self.last_status_id = id;
        self.last_observation_id = self.last_observation_id.max(id);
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
                        let next = self.alloc_id();
                        self.advance_status_id(next);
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
                        let next = self.alloc_id();
                        self.advance_status_id(next);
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
        self.without_journal |= self.document.durable == "unpaired";
        // An old failure must not come back when this computer is paired again.
        if self.document.view != SessionView::Unknown
            && (self.document.durable != "confirmed"
                || crate::copy_map::let_go(&self.document.health))
        {
            self.browser_error = None;
        }
        self.prune_non_confirmed_root_open();
    }

    /// Whether a journal just connected where there was none, once for each. Not while
    /// a link the owner followed is still to open: the journal page says how that goes.
    pub fn take_first_connection(&mut self) -> bool {
        if self.document.durable != "confirmed" || self.document.view == SessionView::Pending {
            return false;
        }
        std::mem::take(&mut self.without_journal)
            && self.pending_journal_link.current().is_none()
            && self.pending_social_join.current().is_none()
            && self.document.held_social_join.is_none()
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
                    let next = self.alloc_id();
                    self.advance_status_id(next);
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
            // Where the journal said no or didn't answer, the browser isn't to blame.
            // The page or the invite card says what to do.
            self.browser_error = error.filter(|_| {
                !crate::copy_map::let_go(&self.document.health)
                    && self.document.held_social_join.as_deref() != Some("unreachable")
            });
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
        self.advance_status_id(id);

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
            Ok(_) => {
                let next = self.alloc_id();
                self.intake_confirm_after = next;
                self.record_observation_id(next);
            }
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
                    self.advance_status_id(id);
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
    fn test_status_reply_does_not_overwrite_logs() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));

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

        // Logs are untouched
        assert_eq!(
            controller.logs.frozen.as_ref().unwrap().content,
            "pre-existing log"
        );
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
    fn changed_instance_facts_invalidate_previous_restart_success() {
        let mut c = Controller::new();
        c.set_bus_owner(Some(":1.old".into()));
        c.document = decode_control_str(&response_with_effective(300)).unwrap();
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
    fn failed_reads_do_not_finish_resume() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        controller.start_intake_command(":1.100", IntakeCommand::Resume);
        controller.apply_status_reply(2, ":1.100", Err(ControlClientError::Timeout));
        assert!(controller.intake_command.is_some());
    }

    #[test]
    fn owner_loss_invalidates_status_and_fences_old_mutation_replies() {
        let mut controller = Controller::new();
        controller.set_bus_owner(Some(":1.100".into()));
        controller.apply_status_reply(1, ":1.100", Ok(CURRENT_RESPONSE.into()));
        assert_eq!(controller.document.view, SessionView::Confirmed);
        let pairing_id =
            controller.start_pairing(":1.100", PairingCommand::Begin("synthetic".into()));
        controller.set_bus_owner(None);
        assert_eq!(controller.document.view, SessionView::Unknown);
        controller.set_bus_owner(Some(":1.200".into()));
        controller.apply_pairing_reply(pairing_id, ":1.100", Ok(CURRENT_RESPONSE.into()));
        assert_eq!(controller.document.view, SessionView::Unknown);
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
    fn a_first_connection_is_told_once_and_waits_for_a_followed_link() {
        let without = CURRENT_RESPONSE.replace("\"confirmed\"", "\"unpaired\"");
        let held = CURRENT_RESPONSE.replace("\"confirmed\"", "\"held\"");
        let asking = |document: &str| {
            format!(
                r#"{},"attempt":{{"id":"a","pairing_id":"pair-a","state":"pending"}}}}"#,
                document.strip_suffix('}').unwrap()
            )
        };
        let after = |documents: &[&str], link: Option<&str>| {
            let mut c = Controller::new();
            c.set_bus_owner(Some(":1.100".into()));
            if let Some(path) = link {
                c.pending_journal_link
                    .replace(PendingOpenTarget::Path(path.into()));
            }
            documents
                .iter()
                .map(|document| {
                    let id = c.alloc_id();
                    c.apply_status_reply(id, ":1.100", Ok((*document).to_owned()));
                    c.take_first_connection()
                })
                .collect::<Vec<_>>()
        };

        let first = [
            without.as_str(),
            &asking(&held),
            CURRENT_RESPONSE,
            CURRENT_RESPONSE,
        ];
        assert_eq!(after(&first, None), [false, false, true, false]);
        assert_eq!(after(&first, Some("/app/open/a~1")), [false; 4]);
        // A journal that was connected all along, while its mark is asked about again.
        for again in [asking(CURRENT_RESPONSE), held] {
            assert_eq!(
                after(&[CURRENT_RESPONSE, &again, CURRENT_RESPONSE], None),
                [false; 3]
            );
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

        // The open button's own failure shows, unless no browser was tried because the
        // journal didn't answer: the invite card says that.
        for (held, shown) in [
            (None, Some(CopyKey::BrowserOpenFailed)),
            (Some("unreachable"), None),
        ] {
            let open_id = c.alloc_id();
            c.browser_request = Some(super::InFlight {
                id: open_id,
                bus_owner: ":1.1".into(),
                payload: (),
            });
            c.apply_open_journal_reply(open_id, ":1.1", None, Ok(doc(Some("unavailable"), held)));
            assert_eq!(c.browser_error, shown);
        }

        // It stays while the button does, and goes when this computer is no longer paired.
        c.browser_error = Some(CopyKey::BrowserOpenFailed);
        let mut failing = c.document.clone();
        failing.view = SessionView::ConfirmedUnavailable;
        c.set_document(failing);
        assert_eq!(c.browser_error, Some(CopyKey::BrowserOpenFailed));
        let mut unpaired = c.document.clone();
        unpaired.durable = "unpaired".into();
        unpaired.view = SessionView::Unpaired;
        c.set_document(unpaired);
        assert_eq!(c.browser_error, None);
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
