// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use spl_transport::credential::Credential;
use tokio::sync::{mpsc, oneshot};

use crate::activity_prefs::{ActivityPolicy, ActivityPrefs};
use crate::config::{ConfigPaths, set_guided_field};
use crate::desktop_session::SessionPresence;
use crate::journal_mark::{
    JOURNAL_MARK_RECHECK_INTERVAL, PAIRING_ANSWER_FILENAME, begin_pairing_commit,
    credential_needs_asking, finish_pairing_commit_with_fault, is_pairing_confirmed,
    pairing_commit_pending, read_pairing_answer, retire_client_registration,
    write_pairing_answer_with_fault,
};
use crate::local_journal::{LocalJournal, encode_offer, link_stays_on_this_computer};
use crate::observer::{Mode, ScreenStartFailureKind, StateSnapshot};
use crate::private_file::DurableWriteFault;
use crate::private_link::{
    CREDENTIALS_FILENAME, LinkFact, LinkFacts, OpenJournalAccess, Pairer, PrivateLinkOwner,
    PrivateStateError, PrivateStateLock, PrivateTargetKind, format_spoken_mark,
    journal_identity_key, load_credential, pair_and_admit, parse_legacy_link,
    persist_pairing_guarded, read_private_file,
};
use crate::sync::{SyncResetHandle, SyncSampler, SyncTrigger};
use crate::sync_health::SyncHealth;
use crate::tray_model;
use crate::upload::UploadClient;

pub const CEREMONY_TTL: Duration = Duration::from_secs(600);
pub const PAIR_BOUND: Duration = Duration::from_secs(30);

pub const DEFAULT_DRAW_CURSOR: bool = true;
pub const DEFAULT_START_PAUSED: bool = false;
pub const DEFAULT_SEGMENT_INTERVAL: i64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphicalLinkError;

impl std::fmt::Display for GraphicalLinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "malformed pairing link")
    }
}

impl std::error::Error for GraphicalLinkError {}

pub fn adapt_graphical_link(input: &str) -> Result<String, GraphicalLinkError> {
    let s = input.trim();
    let (base, fragment) = s.split_once('#').ok_or(GraphicalLinkError)?;
    if fragment.is_empty() {
        return Err(GraphicalLinkError);
    }
    let (scheme, rest) = base.split_once("://").ok_or(GraphicalLinkError)?;
    if rest.contains('@') || rest.contains('?') || rest.contains(':') {
        return Err(GraphicalLinkError);
    }
    if scheme.eq_ignore_ascii_case("https") {
        if rest == "go.solstone.app/p" {
            return Ok(s.to_string());
        }
    } else if scheme.eq_ignore_ascii_case("solstone") && (rest == "pair" || rest == "pair/") {
        return Ok(s.to_string());
    }
    Err(GraphicalLinkError)
}

#[cfg(feature = "spl2")]
pub(crate) fn parse_graphical_v2_invitation(
    adapted: &str,
) -> Option<spl_core::pairlink::v2::Invitation> {
    adapted
        .split_once('#')
        .filter(|(_, fragment)| !fragment.contains('#'))
        .and_then(|(_, fragment)| spl_core::pairlink::v2::parse(fragment))
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MarkColorDocument {
    pub name: String,
    pub hex: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MarkIconDocument {
    pub name: String,
    pub svg: String,
    pub color: MarkColorDocument,
    pub rot: u16,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MarkRenderDocument {
    pub icon1: MarkIconDocument,
    pub icon2: MarkIconDocument,
    pub words: [String; 2],
}

impl From<spl_core::mark::MarkRenderSpec> for MarkRenderDocument {
    fn from(spec: spl_core::mark::MarkRenderSpec) -> Self {
        Self {
            icon1: MarkIconDocument {
                name: spec.icon1.name,
                svg: spec.icon1.svg,
                color: MarkColorDocument {
                    name: spec.icon1.color.name,
                    hex: spec.icon1.color.hex,
                },
                rot: spec.icon1.rot,
            },
            icon2: MarkIconDocument {
                name: spec.icon2.name,
                svg: spec.icon2.svg,
                color: MarkColorDocument {
                    name: spec.icon2.color.name,
                    hex: spec.icon2.color.hex,
                },
                rot: spec.icon2.rot,
            },
            words: spec.words,
        }
    }
}

/// Something that answered where the paired journal was expected. No address means
/// the relay; no mark means it presented no identity.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct UnknownJournalDocument {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<MarkRenderDocument>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SampledInstantDocument {
    pub at: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ScreenStartDocument {
    /// `"starting"` | `"retrying"` | `"missing_elements"` | `"portal_declined"` | `"start_failed"`
    /// | `"desktop_unreachable"` | `"login_unavailable"`
    pub state: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_elements: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pipewire: bool,
}

fn is_zero_u64(value: &u64) -> bool {
    *value == 0
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ControlDocument {
    pub v: u32,
    pub durable: String,
    pub owner: String,
    pub attempt: Option<AttemptDocument>,
    pub health: String,
    pub capture: String,
    pub settings: SettingsDocument,
    pub restart_required: Option<bool>,
    pub open_journal: Option<String>,
    pub fault: Option<String>,
    #[serde(default)]
    pub saved_available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective: Option<SettingsDocument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_status: Option<RouteStatusDocument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_mark: Option<MarkRenderDocument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed_mark: Option<MarkRenderDocument>,
    #[cfg(feature = "spl2")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disconnect_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_journals: Vec<UnknownJournalDocument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_bounded: Option<bool>,
    /// Paused, while desktop activity keeps going.
    #[serde(default)]
    pub activity_through_pause: bool,
    #[serde(default)]
    pub capture_attention: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_start: Option<ScreenStartDocument>,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub screen_retry_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_available: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting_sources: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_segments: Vec<crate::sync::HeldSegmentDocument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_delivery: Option<SampledInstantDocument>,
    /// The current journal has accepted a recorded memory or an imported item.
    /// An app too old to say reads as not yet.
    #[serde(default)]
    pub delivery_confirmed: bool,
    /// A source keeps something the waiting count leaves out.
    #[serde(default)]
    pub holds_uncounted: bool,
    /// A source keeps a refused or failed-for-good item on this computer.
    #[serde(default)]
    pub has_refused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daemon_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_social_join: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_lock_unseen: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AttemptDocument {
    pub id: String,
    pub pairing_id: String,
    pub state: String,
    pub mark: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RouteStatusDocument {
    #[serde(default)]
    pub route: Option<String>,
    #[serde(default = "default_capability_status")]
    pub foreground: String,
    #[serde(default = "default_capability_status")]
    pub title: String,
    #[serde(default = "default_capability_status")]
    pub url: String,
    #[serde(default = "default_capability_status")]
    pub idle: String,
}

fn default_capability_status() -> String {
    "unavailable".to_string()
}

impl Default for RouteStatusDocument {
    fn default() -> Self {
        Self {
            route: None,
            foreground: "unavailable".into(),
            title: "unavailable".into(),
            url: "unavailable".into(),
            idle: "unavailable".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteStatusModel {
    pub route: Option<String>,
    pub foreground: String,
    pub title: String,
    pub url: String,
    pub idle: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SettingsDocument {
    pub draw_cursor: bool,
    pub start_paused: bool,
    pub segment_interval: i64,
    #[serde(default)]
    pub activity_source: bool,
    #[serde(default)]
    pub activity_titles: bool,
    #[serde(default)]
    pub activity_urls: bool,
    #[serde(default)]
    pub activity_exclude_apps: Vec<String>,
    #[serde(default)]
    pub activity_exclude_titles: Vec<String>,
    #[serde(default)]
    pub activity_through_pause: bool,
    #[serde(default)]
    pub activity_only: bool,
    #[serde(default)]
    pub terminal: bool,
    #[serde(default = "default_true")]
    pub desktop_capture: bool,
    #[serde(default)]
    pub audio_capture: bool,
    #[serde(default)]
    pub journal_notice_alerts: bool,
    /// One line on what terminal capture is doing now.
    #[serde(default)]
    pub terminal_status: String,
}

fn default_true() -> bool {
    true
}

/// Applies a saved owner switch to the running app, without a restart.
pub trait LiveSettings: Send + Sync {
    fn terminal(&self, enabled: bool);
    /// New terminal settings, applied at the next engine start.
    fn terminal_settings(&self, _settings: serde_json::Value) {}
    /// Looks again now for anything that holds terminal capture back.
    fn recheck_terminal(&self) {}
    fn desktop_capture(&self, enabled: bool);
    fn audio_available(&self) -> Option<bool> {
        None
    }
    fn desktop_inputs(&self, screen: bool, audio: bool) {
        if screen == audio {
            self.desktop_capture(screen);
        }
    }
    fn journal_notice_alerts(&self, _enabled: bool) {}
    fn pause(&self, minutes: Option<u64>) -> bool;
    fn resume(&self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionView {
    Confirmed,
    Disconnected,
    Unavailable,
    Pending,
    ConfirmedUnavailable,
    Failed,
    Held,
    Unpaired,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ControlModel {
    pub view: SessionView,
    pub durable: String,
    pub owner: String,
    pub attempt: Option<AttemptModel>,
    pub health: String,
    pub capture: String,
    pub settings: SettingsModel,
    pub restart_required: Option<bool>,
    pub open_journal: Option<String>,
    pub fault: Option<String>,
    pub saved_available: bool,
    pub effective: Option<SettingsModel>,
    pub route_status: Option<RouteStatusModel>,
    pub pending_mark: Option<MarkRenderDocument>,
    pub confirmed_mark: Option<MarkRenderDocument>,
    #[cfg(feature = "spl2")]
    pub disconnect_id: Option<String>,
    pub unknown_journals: Vec<UnknownJournalDocument>,
    pub pause_bounded: Option<bool>,
    pub activity_through_pause: bool,
    pub capture_attention: bool,
    pub screen_start: Option<ScreenStartDocument>,
    pub screen_retry_seq: u64,
    pub audio_available: Option<bool>,
    pub queue_count: Option<i64>,
    pub waiting_sources: Vec<String>,
    pub held_segments: Vec<crate::sync::HeldSegmentDocument>,
    pub last_delivery: Option<SampledInstantDocument>,
    pub delivery_confirmed: bool,
    pub holds_uncounted: bool,
    pub has_refused: bool,
    pub daemon_version: Option<String>,
    pub config_path: Option<String>,
    pub held_social_join: Option<String>,
    pub screen_lock_unseen: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttemptModel {
    pub id: String,
    pub pairing_id: String,
    pub state: String,
    pub mark: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsModel {
    pub draw_cursor: bool,
    pub start_paused: bool,
    pub segment_interval: i64,
    pub activity_source: bool,
    pub activity_titles: bool,
    pub activity_urls: bool,
    pub activity_exclude_apps: Vec<String>,
    pub activity_exclude_titles: Vec<String>,
    pub activity_through_pause: bool,
    pub activity_only: bool,
    pub terminal: bool,
    pub desktop_capture: bool,
    pub journal_notice_alerts: bool,
    pub terminal_status: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    #[allow(dead_code)]
    InvalidJson(String),
    UnsupportedVersion(u32),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::InvalidJson(msg) => write!(f, "Invalid JSON: {msg}"),
            DecodeError::UnsupportedVersion(v) => write!(f, "Unsupported version: {v}"),
        }
    }
}

impl std::error::Error for DecodeError {}

impl ControlModel {
    pub fn unknown() -> Self {
        Self {
            view: SessionView::Unknown,
            durable: "unavailable".into(),
            owner: "absent".into(),
            attempt: None,
            health: "not-reported".into(),
            capture: String::new(),
            settings: SettingsModel {
                draw_cursor: DEFAULT_DRAW_CURSOR,
                start_paused: DEFAULT_START_PAUSED,
                segment_interval: DEFAULT_SEGMENT_INTERVAL,
                activity_source: crate::config::DEFAULT_ACTIVITY_SOURCE,
                activity_titles: crate::config::DEFAULT_ACTIVITY_TITLES,
                activity_urls: false,
                activity_exclude_apps: Vec::new(),
                activity_exclude_titles: Vec::new(),
                activity_through_pause: crate::config::DEFAULT_ACTIVITY_THROUGH_PAUSE,
                activity_only: false,
                terminal: false,
                desktop_capture: true,
                journal_notice_alerts: false,
                terminal_status: String::new(),
            },
            restart_required: None,
            open_journal: None,
            fault: None,
            saved_available: false,
            effective: None,
            route_status: None,
            pending_mark: None,
            confirmed_mark: None,
            #[cfg(feature = "spl2")]
            disconnect_id: None,
            unknown_journals: Vec::new(),
            pause_bounded: None,
            activity_through_pause: false,
            capture_attention: false,
            screen_start: None,
            screen_retry_seq: 0,
            audio_available: None,
            queue_count: None,
            waiting_sources: Vec::new(),
            held_segments: Vec::new(),
            last_delivery: None,
            delivery_confirmed: false,
            holds_uncounted: false,
            has_refused: false,
            daemon_version: None,
            config_path: None,
            held_social_join: None,
            screen_lock_unseen: None,
        }
    }
}

pub fn decode_control<E: std::fmt::Display>(
    raw: Result<String, E>,
) -> Result<ControlModel, DecodeError> {
    let s = match raw {
        Ok(s) => s,
        Err(_) => return Ok(ControlModel::unknown()),
    };
    let val: Value = match serde_json::from_str(&s) {
        Ok(v) => v,
        Err(_) => return Ok(ControlModel::unknown()),
    };
    let version = val.get("v").and_then(Value::as_u64).unwrap_or(0) as u32;
    if version != 1 {
        return Err(DecodeError::UnsupportedVersion(version));
    }
    let doc: ControlDocument = match serde_json::from_value(val) {
        Ok(doc) => doc,
        Err(_) => return Ok(ControlModel::unknown()),
    };
    let view = derive_session_view(&doc);
    Ok(ControlModel {
        view,
        durable: doc.durable,
        owner: doc.owner,
        attempt: doc.attempt.map(|a| AttemptModel {
            id: a.id,
            pairing_id: a.pairing_id,
            state: a.state,
            mark: a.mark,
        }),
        health: doc.health,
        capture: doc.capture,
        settings: SettingsModel {
            draw_cursor: doc.settings.draw_cursor,
            start_paused: doc.settings.start_paused,
            segment_interval: doc.settings.segment_interval,
            activity_source: doc.settings.activity_source,
            activity_titles: doc.settings.activity_titles,
            activity_urls: doc.settings.activity_urls,
            activity_exclude_apps: doc.settings.activity_exclude_apps,
            activity_exclude_titles: doc.settings.activity_exclude_titles,
            activity_through_pause: doc.settings.activity_through_pause,
            activity_only: doc.settings.activity_only,
            terminal: doc.settings.terminal,
            desktop_capture: doc.settings.desktop_capture,
            journal_notice_alerts: doc.settings.journal_notice_alerts,
            terminal_status: doc.settings.terminal_status.clone(),
        },
        restart_required: doc.restart_required,
        open_journal: doc.open_journal,
        fault: doc.fault,
        saved_available: doc.saved_available,
        effective: doc.effective.map(|s| SettingsModel {
            draw_cursor: s.draw_cursor,
            start_paused: s.start_paused,
            segment_interval: s.segment_interval,
            activity_source: s.activity_source,
            activity_titles: s.activity_titles,
            activity_urls: s.activity_urls,
            activity_exclude_apps: s.activity_exclude_apps,
            activity_exclude_titles: s.activity_exclude_titles,
            activity_through_pause: s.activity_through_pause,
            activity_only: s.activity_only,
            terminal: s.terminal,
            desktop_capture: s.desktop_capture,
            journal_notice_alerts: s.journal_notice_alerts,
            terminal_status: s.terminal_status.clone(),
        }),
        route_status: doc.route_status.map(|r| RouteStatusModel {
            route: r.route,
            foreground: r.foreground,
            title: r.title,
            url: r.url,
            idle: r.idle,
        }),
        pending_mark: doc.pending_mark,
        confirmed_mark: doc.confirmed_mark,
        #[cfg(feature = "spl2")]
        disconnect_id: doc.disconnect_id,
        unknown_journals: doc.unknown_journals,
        pause_bounded: doc.pause_bounded,
        activity_through_pause: doc.activity_through_pause,
        capture_attention: doc.capture_attention,
        screen_start: doc.screen_start,
        screen_retry_seq: doc.screen_retry_seq,
        audio_available: doc.audio_available,
        queue_count: doc.queue_count,
        waiting_sources: doc.waiting_sources,
        held_segments: doc.held_segments,
        last_delivery: doc.last_delivery,
        delivery_confirmed: doc.delivery_confirmed,
        holds_uncounted: doc.holds_uncounted,
        has_refused: doc.has_refused,
        daemon_version: doc.daemon_version,
        config_path: doc.config_path,
        held_social_join: doc.held_social_join,
        screen_lock_unseen: doc.screen_lock_unseen,
    })
}

pub fn decode_control_str(s: &str) -> Result<ControlModel, DecodeError> {
    decode_control(Ok::<_, &'static str>(s.to_string()))
}

fn derive_session_view(doc: &ControlDocument) -> SessionView {
    if let Some(ref attempt) = doc.attempt
        && attempt.state == "pending"
    {
        return SessionView::Pending;
    }

    if doc.durable == "confirmed" {
        if doc.owner == "running" {
            match doc.health.as_str() {
                "connected" | "syncing" | "waiting" | "connecting" | "listener-ready" => {
                    SessionView::Confirmed
                }
                "offline"
                | "transport-unavailable"
                | "unsafe-link-state"
                | "token-persistence-failed"
                | "re-pair-required"
                | "update-required"
                | "journal-mark-held"
                | "pairing-required" => SessionView::Disconnected,
                "not-reported" => SessionView::Unavailable,
                _ => SessionView::Unavailable,
            }
        } else {
            SessionView::ConfirmedUnavailable
        }
    } else {
        let is_failed_attempt = doc
            .attempt
            .as_ref()
            .is_some_and(|a| matches!(a.state.as_str(), "failed" | "unverifiable" | "malformed"));
        let is_failed_fault = doc.fault.as_deref().is_some_and(|f| {
            matches!(
                f,
                "pair-failed" | "unverifiable" | "malformed-link" | "local-connect-failed"
            )
        });
        if is_failed_attempt || is_failed_fault {
            SessionView::Failed
        } else {
            match doc.durable.as_str() {
                "held" => SessionView::Held,
                "unpaired" => SessionView::Unpaired,
                "unavailable" => SessionView::Unavailable,
                _ => SessionView::Unknown,
            }
        }
    }
}

pub(crate) trait ManagedOwner: Send {
    fn fence_writer(&self);
    fn install_journal(&self, access: &OpenJournalAccess);
    fn arm(&self, upload: &UploadClient);
    fn shutdown(
        self: Box<Self>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), PrivateStateError>> + Send>>;
}

pub(crate) trait OwnerStarter: Send + Sync {
    #[allow(clippy::type_complexity)]
    fn start_owner(
        &self,
        lock: PrivateStateLock,
        credential: &Credential,
        stream: &str,
        link_facts: LinkFacts,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<Box<dyn ManagedOwner>, PrivateStateError>>
                + Send,
        >,
    >;
}

pub(crate) trait CeremonyClock: Send + Sync {
    fn monotonic_seconds(&self) -> f64;
    fn sleep(
        &self,
        duration: Duration,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>;
    fn sleep_until(
        &self,
        deadline_seconds: f64,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>;
}

pub(crate) struct ProductionOwner {
    pub(crate) owner: PrivateLinkOwner,
}

impl ManagedOwner for ProductionOwner {
    fn fence_writer(&self) {
        self.owner.fence_writer();
    }
    fn install_journal(&self, access: &OpenJournalAccess) {
        access.install(self.owner.open_journal_capability());
    }
    fn arm(&self, upload: &UploadClient) {
        upload.install_capability(self.owner.capability());
    }
    fn shutdown(
        self: Box<Self>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), PrivateStateError>> + Send>>
    {
        Box::pin(async move {
            let writer = self.owner.capability().writer();
            let stopped = self.owner.shutdown().await;
            let drain = tokio::task::spawn_blocking(move || writer.wait_for_writes());
            match tokio::time::timeout(Duration::from_secs(2), drain).await {
                Ok(Ok(())) => stopped,
                _ => Err(PrivateStateError::ShutdownFailed),
            }
        })
    }
}

pub(crate) struct ProductionOwnerStarter;

impl OwnerStarter for ProductionOwnerStarter {
    fn start_owner(
        &self,
        lock: PrivateStateLock,
        credential: &Credential,
        stream: &str,
        link_facts: LinkFacts,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<Box<dyn ManagedOwner>, PrivateStateError>>
                + Send,
        >,
    > {
        let cred = credential.clone();
        let stream = stream.to_string();
        Box::pin(async move {
            let owner = crate::private_link::start_private_link_owner_with_lock(
                lock, cred, &stream, link_facts,
            )
            .await?;
            Ok(Box::new(ProductionOwner { owner }) as Box<dyn ManagedOwner>)
        })
    }
}

enum DiskOriginState {
    Unpaired,
    Held,
    Confirmed {
        credential: Box<Credential>,
        pairing_id: String,
        identity_key: String,
    },
    Unreadable,
}

fn classify_disk_origin_state(config_root: &std::path::Path) -> DiskOriginState {
    let cred = match load_credential(config_root) {
        Ok(Some(cred)) => cred,
        Ok(None) => return DiskOriginState::Unpaired,
        Err(_) => return DiskOriginState::Unreadable,
    };
    let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);
    if pairing_commit_pending(config_root)
        || credential_needs_asking(config_root, &cred, &pairing_id)
    {
        return DiskOriginState::Held;
    }
    match read_pairing_answer(config_root) {
        Ok(Some(answer)) if !answer.confirmed.is_empty() && answer.confirmed == pairing_id => {
            let identity_key = journal_identity_key(&cred);
            DiskOriginState::Confirmed {
                credential: Box::new(cred),
                pairing_id,
                identity_key,
            }
        }
        Ok(Some(_)) | Ok(None) => DiskOriginState::Held,
        Err(_) => DiskOriginState::Unreadable,
    }
}

async fn close_journal_in_blocking(open_journal: OpenJournalAccess) {
    let _ = tokio::task::spawn_blocking(move || {
        open_journal.close_current();
    })
    .await;
}

async fn forget_origin_in_blocking(config_root: PathBuf, reason: &'static str) {
    if !crate::journal_origin::has_state(&config_root) {
        return;
    }
    let _ = tokio::task::spawn_blocking(move || {
        crate::journal_origin::forget_or_warn(&config_root, reason);
    })
    .await;
}

async fn drain_origin_in_blocking(config_root: PathBuf, reason: &'static str) {
    if !crate::journal_origin::has_state(&config_root) {
        return;
    }
    let _ = tokio::task::spawn_blocking(move || {
        crate::journal_origin::drain_pending_or_warn(&config_root, reason);
    })
    .await;
}

async fn close_journal_and_forget(
    open_journal: OpenJournalAccess,
    config_root: PathBuf,
    reason: &'static str,
) {
    let _ = tokio::task::spawn_blocking(move || {
        open_journal.close_current();
        crate::journal_origin::forget_or_warn(&config_root, reason);
    })
    .await;
}

async fn reconcile_origin_for_non_confirmed(config_root: &std::path::Path, stage: &'static str) {
    match classify_disk_origin_state(config_root) {
        DiskOriginState::Unpaired | DiskOriginState::Held => {
            forget_origin_in_blocking(config_root.to_path_buf(), stage).await;
        }
        DiskOriginState::Unreadable | DiskOriginState::Confirmed { .. } => {
            drain_origin_in_blocking(config_root.to_path_buf(), stage).await;
        }
    }
}

pub(crate) struct SystemCeremonyClock;

impl CeremonyClock for SystemCeremonyClock {
    fn monotonic_seconds(&self) -> f64 {
        static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        ORIGIN
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
    }
    fn sleep(
        &self,
        duration: Duration,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        Box::pin(tokio::time::sleep(duration))
    }
    fn sleep_until(
        &self,
        deadline_seconds: f64,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        let now = self.monotonic_seconds();
        if deadline_seconds <= now {
            return Box::pin(std::future::ready(()));
        }
        let remaining = Duration::from_secs_f64(deadline_seconds - now);
        Box::pin(tokio::time::sleep(remaining))
    }
}

#[derive(Clone)]
struct PendingCandidate {
    attempt_id: String,
    pairing_id: String,
    credential: Credential,
    spoken_mark: String,
    expires_at: f64,
}

pub(crate) struct Phase {
    pub(crate) durable: String,
    pub(crate) owner_status: String,
    pub(crate) attempt: Option<AttemptDocument>,
    pub(crate) fault: Option<String>,
    pub(crate) restart_required: Option<bool>,
    pub(crate) open_journal: Option<String>,
    pub(crate) failed_owner_pairing_id: Option<String>,
    pub(crate) current_owner_pairing_id: Option<String>,
    pub(crate) pending_instance_id: Option<String>,
    #[cfg(feature = "spl2")]
    pairing_ended: bool,
}

#[cfg(feature = "spl2")]
mod keyed;

pub(crate) enum SupervisorCommand {
    #[cfg(feature = "spl2")]
    VerifiedPairing {
        action: String,
        first: String,
        second: String,
        responder: oneshot::Sender<String>,
    },
    BeginPairing {
        link: String,
        responder: oneshot::Sender<String>,
    },
    AnswerPairing {
        attempt_id: String,
        pairing_id: String,
        accept: bool,
        responder: oneshot::Sender<String>,
    },
    CancelPairing {
        attempt_id: String,
        responder: oneshot::Sender<String>,
    },
    AbandonPairing {
        attempt_id: String,
        responder: oneshot::Sender<String>,
    },
    ConnectLocalJournal {
        instance_id: String,
        responder: oneshot::Sender<String>,
    },
    WriteSetting {
        field: String,
        value: String,
        responder: oneshot::Sender<String>,
    },
    RecheckTerminal {
        responder: oneshot::Sender<()>,
    },
    OpenTileRecord(crate::tile_view::RecordDestination),
    OpenJournal {
        destination: Box<dyn FnOnce() -> Option<String> + Send>,
        opener: Opener,
        responder: oneshot::Sender<String>,
    },
    OpenJournalView {
        view: crate::journal_viewer::NumberedView,
        opener: Option<CustomOpener>,
        responder: oneshot::Sender<String>,
    },
    RetryHeldInvite {
        opener: Opener,
        responder: oneshot::Sender<String>,
    },
    DiscardHeldInvite {
        responder: oneshot::Sender<String>,
    },
}

pub(crate) fn resolve_config_dir(paths: &ConfigPaths) -> PathBuf {
    crate::config::resolve_config_paths(paths).config_dir
}

pub(crate) fn resolve_config_file(paths: &ConfigPaths) -> PathBuf {
    crate::config::resolve_config_paths(paths).config_path()
}

fn resolve_state_dir(paths: &ConfigPaths) -> PathBuf {
    crate::config::resolve_config_paths(paths).state_dir()
}

fn held_social_join_status(config_paths: &ConfigPaths) -> Option<String> {
    let held = crate::held_social_join::load(&resolve_state_dir(config_paths))?;
    Some(
        held.state
            .map_or(
                "pending",
                crate::held_social_join::HeldSocialJoinState::as_str,
            )
            .to_owned(),
    )
}

pub fn default_settings_doc() -> SettingsDocument {
    SettingsDocument {
        draw_cursor: DEFAULT_DRAW_CURSOR,
        start_paused: DEFAULT_START_PAUSED,
        segment_interval: DEFAULT_SEGMENT_INTERVAL,
        activity_source: crate::config::DEFAULT_ACTIVITY_SOURCE,
        activity_titles: crate::config::DEFAULT_ACTIVITY_TITLES,
        // Addresses wait for the owner's own address choice.
        activity_urls: false,
        activity_exclude_apps: Vec::new(),
        activity_exclude_titles: Vec::new(),
        activity_through_pause: crate::config::DEFAULT_ACTIVITY_THROUGH_PAUSE,
        activity_only: false,
        terminal: crate::config::DEFAULT_TERMINAL,
        desktop_capture: crate::config::DEFAULT_DESKTOP_CAPTURE,
        audio_capture: false,
        journal_notice_alerts: false,
        terminal_status: String::new(),
    }
}

fn parse_saved_settings_bytes(bytes: &[u8]) -> Option<SettingsDocument> {
    let val = serde_json::from_slice::<Value>(bytes).ok()?;
    let obj = val.as_object()?;

    let draw_cursor = match obj.get("draw_cursor") {
        None => Ok(DEFAULT_DRAW_CURSOR),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(()),
    };
    let start_paused = match obj.get("start_paused") {
        None => Ok(DEFAULT_START_PAUSED),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(()),
    };
    let segment_interval = match obj.get("segment_interval") {
        None => Ok(DEFAULT_SEGMENT_INTERVAL),
        Some(Value::Number(n)) => n.as_i64().ok_or(()),
        Some(_) => Err(()),
    };
    let activity_only = match obj.get("activity_only") {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(()),
    };
    // The same reading the app itself uses: defaults from code for missing keys,
    // and addresses only with the owner's address consent.
    let activity = crate::config::read_saved_activity(obj);

    match (
        draw_cursor,
        start_paused,
        segment_interval,
        activity,
        activity_only,
    ) {
        (Ok(d), Ok(p), Ok(s), Ok(activity), Ok(aonly)) => Some(SettingsDocument {
            draw_cursor: d,
            start_paused: p,
            segment_interval: s,
            activity_source: activity.source,
            activity_titles: activity.titles,
            activity_urls: activity.urls,
            activity_exclude_apps: activity.exclude_apps,
            activity_exclude_titles: activity.exclude_titles,
            activity_through_pause: activity.through_pause,
            activity_only: aonly,
            terminal: obj
                .get("terminal")
                .and_then(Value::as_bool)
                .unwrap_or(crate::config::DEFAULT_TERMINAL),
            desktop_capture: crate::config::desktop_inputs(obj).0,
            audio_capture: crate::config::desktop_inputs(obj).1,
            journal_notice_alerts: obj
                .get("journal_notice_alerts")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            terminal_status: String::new(),
        }),
        _ => None,
    }
}

pub fn read_saved_settings(config_paths: &ConfigPaths) -> (SettingsDocument, bool) {
    let config_path = resolve_config_file(config_paths);
    let bytes = match fs::read(&config_path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return (default_settings_doc(), true);
        }
        Err(_) => {
            return (default_settings_doc(), false);
        }
    };

    let Some(mut settings) = parse_saved_settings_bytes(&bytes) else {
        return (default_settings_doc(), false);
    };
    settings.terminal_status = crate::terminal::state::TerminalState::read(
        &crate::config::resolve_config_paths(config_paths).state_dir(),
    )
    .map(|state| state.engine_line())
    .unwrap_or_default();
    (settings, true)
}

fn apply_activity_status(
    phase: &mut Phase,
    fault: &Mutex<Option<Arc<crate::activity_source::ActivityFault>>>,
    capability: &Mutex<Option<Arc<Mutex<crate::activity_source::CapabilityStatus>>>>,
    route: &mut Option<RouteStatusDocument>,
) {
    let activity_token = fault
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
        .and_then(|item| item.token());
    match activity_token {
        Some(token) if phase.fault.is_none() => {
            phase.fault = Some(token);
        }
        None if phase.fault.as_deref() == Some(crate::activity_source::ACTIVITY_FAULT) => {
            phase.fault = None;
        }
        _ => {}
    }
    if let Some(slot) = capability
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
    {
        let status = slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if status.published {
            *route = Some(RouteStatusDocument {
                route: status.route,
                foreground: status.foreground,
                title: status.title,
                url: status.url,
                idle: status.idle,
            });
        }
    }
}

/// A saved credential the owner hasn't confirmed is held, whatever the answer
/// file says, which is the reading `status` and `doctor` take too.
fn durable_state_on_disk(config_root: &std::path::Path) -> String {
    use crate::private_link::{DiskCredential, read_disk_credential};
    if pairing_commit_pending(config_root) {
        return "held".into();
    }
    let answer = read_pairing_answer(config_root).ok().flatten();
    match read_disk_credential(config_root) {
        Ok(DiskCredential::Legacy(cred)) => {
            let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);
            if is_pairing_confirmed(config_root, &pairing_id) {
                "confirmed".into()
            } else {
                "held".into()
            }
        }
        Ok(DiskCredential::Absent) => "unpaired".into(),
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedVacant) => "unpaired".into(),
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedHeld(_)) => "held".into(),
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedConfirmed(_)) => "confirmed".into(),
        #[cfg(feature = "spl2")]
        Ok(DiskCredential::KeyedInvalid) => "unavailable".into(),
        Err(_) if answer.is_some_and(|ans| ans.confirmed.is_empty()) => "unpaired".into(),
        Err(_) => "held".into(),
    }
}

fn serialize_control_document(doc: &ControlDocument) -> String {
    serde_json::to_string(doc).unwrap_or_else(|_| {
        r#"{"v":1,"durable":"unavailable","owner":"absent","health":"not-reported","capture":"","settings":{"draw_cursor":true,"start_paused":false,"segment_interval":300},"saved_available":false}"#.into()
    })
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn build_control_document(
    phase: &Phase,
    health: &SyncHealth,
    snapshot: &StateSnapshot,
    config_paths: &ConfigPaths,
    restart_override: Option<bool>,
    sync_facts: Option<&crate::sync_health::SyncFacts>,
    effective: Option<&SettingsDocument>,
    route_status: Option<&RouteStatusDocument>,
    captures_dir: Option<&std::path::Path>,
    attempt_override: Option<AttemptDocument>,
) -> ControlDocument {
    let saved = read_saved_settings(config_paths);
    build_control_document_with_saved(
        phase,
        health,
        snapshot,
        config_paths,
        restart_override,
        sync_facts,
        effective,
        route_status,
        captures_dir,
        attempt_override,
        saved,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_control_document_with_saved(
    phase: &Phase,
    health: &SyncHealth,
    snapshot: &StateSnapshot,
    config_paths: &ConfigPaths,
    restart_override: Option<bool>,
    sync_facts: Option<&crate::sync_health::SyncFacts>,
    effective: Option<&SettingsDocument>,
    route_status: Option<&RouteStatusDocument>,
    captures_dir: Option<&std::path::Path>,
    attempt_override: Option<AttemptDocument>,
    saved: (SettingsDocument, bool),
) -> ControlDocument {
    use crate::private_link::{DiskCredential, read_disk_credential};
    let (settings, saved_available) = saved;
    let capture_status = tray_model::status_name(tray_model::status(snapshot)).to_string();
    let config_root = resolve_config_dir(config_paths);
    let disk = read_disk_credential(&config_root).ok();

    let confirmed_mark = if phase.durable == "confirmed" {
        let cred = match disk.as_ref() {
            Some(DiskCredential::Legacy(cred)) => Some(cred.as_ref()),
            #[cfg(feature = "spl2")]
            Some(DiskCredential::KeyedConfirmed(cred)) => Some(cred.as_ref()),
            _ => None,
        };
        cred.and_then(|cred| crate::mark_cache::render_spec(&crate::journal_mark::mark_jid(cred)))
            .map(Into::into)
    } else {
        None
    };

    // With no attempt in the window, a held pairing's mark is the saved credential's.
    let held_instance_id = (phase.pending_instance_id.is_none() && phase.durable == "held")
        .then(|| match disk.as_ref() {
            Some(DiskCredential::Legacy(cred)) => Some(crate::journal_mark::mark_jid(cred)),
            #[cfg(feature = "spl2")]
            Some(DiskCredential::KeyedHeld(cred)) => Some(crate::journal_mark::mark_jid(cred)),
            _ => None,
        })
        .flatten();
    let pending_mark = phase
        .pending_instance_id
        .as_deref()
        .or(held_instance_id.as_deref())
        .and_then(crate::mark_cache::render_spec)
        .map(Into::into);

    let pause_bounded = if snapshot.paused {
        Some(snapshot.pause_until.is_some())
    } else {
        None
    };

    let tray_status = tray_model::status(snapshot);
    let capture_attention = tray_status.needs_attention();
    let screen_start =
        match tray_status {
            tray_model::TrayStatus::Waiting(SessionPresence::Unreachable) => {
                Some(ScreenStartDocument {
                    state: "desktop_unreachable".into(),
                    missing_elements: Vec::new(),
                    pipewire: false,
                })
            }
            tray_model::TrayStatus::Waiting(SessionPresence::LoginUnavailable) => {
                Some(ScreenStartDocument {
                    state: "login_unavailable".into(),
                    missing_elements: Vec::new(),
                    pipewire: false,
                })
            }
            tray_model::TrayStatus::ScreenStarting => Some(ScreenStartDocument {
                state: "starting".into(),
                missing_elements: Vec::new(),
                pipewire: false,
            }),
            tray_model::TrayStatus::ScreenRetrying => Some(ScreenStartDocument {
                state: "retrying".into(),
                missing_elements: Vec::new(),
                pipewire: false,
            }),
            tray_model::TrayStatus::ScreenAttention(_) => snapshot
                .screen_start_failure
                .as_ref()
                .map(|failure| match &failure.kind {
                    ScreenStartFailureKind::MissingElements { elements, pipewire } => {
                        ScreenStartDocument {
                            state: "missing_elements".into(),
                            missing_elements: elements.clone(),
                            pipewire: *pipewire,
                        }
                    }
                    ScreenStartFailureKind::PortalDeclined => ScreenStartDocument {
                        state: "portal_declined".into(),
                        missing_elements: Vec::new(),
                        pipewire: false,
                    },
                    ScreenStartFailureKind::StartFailed => ScreenStartDocument {
                        state: "start_failed".into(),
                        missing_elements: Vec::new(),
                        pipewire: false,
                    },
                }),
            _ => None,
        };

    let (queue_count, waiting_sources, last_delivery, unknown_journals) = match sync_facts {
        Some(facts) => {
            let q = facts
                .total_confirmed_waiting()
                .map(|n| i64::try_from(n).unwrap_or(i64::MAX));
            let ws = facts.waiting_sources.clone();
            let l = Some(SampledInstantDocument {
                at: facts.last_successful_sync,
            });
            let u = facts.link.as_ref().map_or_else(Vec::new, |link| {
                link.unknown_journals
                    .iter()
                    .zip(&link.unknown_marks)
                    .map(|(sighting, mark)| UnknownJournalDocument {
                        address: sighting.address.clone(),
                        mark: mark.clone().map(Into::into),
                    })
                    .collect()
            });
            (q, ws, l, u)
        }
        None => (None, Vec::new(), None, Vec::new()),
    };

    let (current_identity, current_pairing) = match disk.as_ref() {
        Some(DiskCredential::Legacy(cred)) => (
            Some(journal_identity_key(cred)),
            Some(crate::private_link::compute_pairing_id(
                &cred.client_cert_pem,
            )),
        ),
        #[cfg(feature = "spl2")]
        Some(DiskCredential::KeyedConfirmed(cred)) => (
            Some(journal_identity_key(cred)),
            Some(crate::private_link::compute_pairing_id(
                &cred.client_cert_pem,
            )),
        ),
        _ => (None, None),
    };
    let held_segments = captures_dir
        .map(|dir| {
            crate::sync::collect_held_segments(
                dir,
                current_identity.as_deref(),
                current_pairing.as_deref(),
            )
        })
        .unwrap_or_default();

    ControlDocument {
        v: 1,
        durable: phase.durable.clone(),
        owner: phase.owner_status.clone(),
        attempt: attempt_override.or_else(|| phase.attempt.clone()),
        health: health.dbus.clone(),
        capture: capture_status,
        settings,
        restart_required: restart_override.or(phase.restart_required),
        open_journal: phase.open_journal.clone(),
        #[cfg(not(feature = "spl2"))]
        fault: phase.fault.clone(),
        #[cfg(feature = "spl2")]
        fault: phase.fault.clone().or_else(|| {
            phase.pairing_ended.then(|| {
                if phase.owner_status == "failed" {
                    "owner-stop-failed"
                } else {
                    "pairing-ended"
                }
                .into()
            })
        }),
        saved_available,
        effective: effective.cloned(),
        route_status: route_status.cloned(),
        pending_mark,
        confirmed_mark,
        #[cfg(feature = "spl2")]
        disconnect_id: current_pairing.filter(|id| {
            phase.durable == "confirmed"
                && matches!(disk, Some(DiskCredential::KeyedConfirmed(_)))
                && phase
                    .current_owner_pairing_id
                    .as_ref()
                    .or(phase.failed_owner_pairing_id.as_ref())
                    == Some(id)
        }),
        unknown_journals,
        pause_bounded,
        activity_through_pause: snapshot.paused && snapshot.activity_through_pause,
        capture_attention,
        screen_start,
        screen_retry_seq: snapshot.screen_retry_seq,
        audio_available: Some(snapshot.audio_available),
        queue_count,
        waiting_sources,
        held_segments,
        last_delivery,
        delivery_confirmed: health.delivery_confirmed,
        holds_uncounted: health.holds_uncounted,
        has_refused: health.has_refused,
        daemon_version: Some(env!("CARGO_PKG_VERSION").to_string()),
        config_path: Some(resolve_config_file(config_paths).display().to_string()),
        held_social_join: held_social_join_status(config_paths),
        screen_lock_unseen: snapshot.screen_lock_unseen.clone(),
    }
}

fn validate_exclusion_list(val: &Value) -> Result<(), &'static str> {
    let Some(arr) = val.as_array() else {
        return Err("invalid-setting");
    };
    if arr.len() > 64 {
        return Err("invalid-setting");
    }
    let mut seen = std::collections::HashSet::new();
    for item in arr {
        let Some(s) = item.as_str() else {
            return Err("invalid-setting");
        };
        if s.is_empty() || s.len() > 256 {
            return Err("invalid-setting");
        }
        if !seen.insert(s) {
            return Err("invalid-setting");
        }
    }
    Ok(())
}

fn is_lone_activity_field(field: &str) -> bool {
    matches!(
        field,
        "activity_source"
            | "activity_titles"
            | "activity_urls"
            | "activity_exclude_apps"
            | "activity_exclude_titles"
    )
}

fn exclusion_superset(value: &Value, current: &[String]) -> bool {
    let Some(items) = value.as_array() else {
        return false;
    };
    let next: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
    current.iter().all(|item| next.contains(&item.as_str()))
}

/// A lone activity key may only keep the running policy or make it stricter.
/// Enabling the source, titles, or addresses, or dropping an exclusion, has to
/// arrive in one `activity_policy` so the running source never sees a gap.
fn lone_activity_write_keeps_or_tightens(
    field: &str,
    value: &Value,
    prefs: Option<&ActivityPrefs>,
) -> bool {
    let Some(prefs) = prefs else {
        return match field {
            "activity_source" | "activity_titles" | "activity_urls" => {
                value.as_bool() == Some(false)
            }
            "activity_exclude_apps" | "activity_exclude_titles" => exclusion_superset(value, &[]),
            _ => false,
        };
    };
    let snap = prefs.snapshot();
    match field {
        "activity_source" => value.as_bool().is_some_and(|next| !next || snap.source),
        "activity_titles" => value.as_bool().is_some_and(|next| !next || snap.titles),
        "activity_urls" => value.as_bool().is_some_and(|next| !next || snap.urls),
        "activity_exclude_apps" => exclusion_superset(value, &snap.exclude_apps),
        "activity_exclude_titles" => exclusion_superset(value, &snap.exclude_titles),
        _ => false,
    }
}

fn apply_live_activity_policy(supervisor: &WindowControlSupervisor, policy: ActivityPolicy) {
    if let Some(ref prefs) = supervisor.activity_prefs {
        let current = prefs.snapshot();
        let unchanged = current.source == policy.activity_source
            && current.titles == policy.activity_titles
            && current.urls == policy.activity_urls
            && current.exclude_apps == policy.activity_exclude_apps
            && current.exclude_titles == policy.activity_exclude_titles
            && current.through_pause == policy.activity_through_pause;
        if !unchanged {
            prefs.apply_policy(policy.clone());
        }
    }
    if let Ok(mut eff_lock) = supervisor.status.effective_settings.lock()
        && let Some(ref mut eff) = *eff_lock
    {
        eff.activity_source = policy.activity_source;
        eff.activity_titles = policy.activity_titles;
        eff.activity_urls = policy.activity_urls;
        eff.activity_exclude_apps = policy.activity_exclude_apps.clone();
        eff.activity_exclude_titles = policy.activity_exclude_titles;
        eff.activity_through_pause = policy.activity_through_pause;
    }
}

fn validate_setting(field: &str, value: &str) -> Result<Value, &'static str> {
    if value.is_empty() {
        return Err("invalid-setting");
    }
    match field {
        "draw_cursor"
        | "start_paused"
        | "activity_source"
        | "activity_titles"
        | "activity_urls"
        | "activity_only"
        | "terminal"
        | "desktop_capture"
        | "screen_capture"
        | "audio_capture"
        | "journal_notice_alerts" => {
            let normalized = value.trim().to_lowercase();
            match normalized.as_str() {
                "y" | "yes" | "true" => Ok(Value::Bool(true)),
                "n" | "no" | "false" => Ok(Value::Bool(false)),
                _ => Err("invalid-setting"),
            }
        }
        "segment_interval" => {
            let n = value.trim().parse::<i64>().map_err(|_| "invalid-setting")?;
            if n <= 0 {
                return Err("invalid-setting");
            }
            Ok(Value::Number(n.into()))
        }
        "activity_exclude_apps" | "activity_exclude_titles" => {
            let val: Value = serde_json::from_str(value.trim()).map_err(|_| "invalid-setting")?;
            validate_exclusion_list(&val)?;
            Ok(val)
        }
        "activity_policy" => {
            let val: Value = serde_json::from_str(value.trim()).map_err(|_| "invalid-setting")?;
            let Some(obj) = val.as_object() else {
                return Err("invalid-setting");
            };
            // Only the choices the owner changed. Each one present must be valid.
            if obj.is_empty() {
                return Err("invalid-setting");
            }
            for (key, item) in obj {
                match key.as_str() {
                    "activity_source"
                    | "activity_titles"
                    | "activity_urls"
                    | "activity_through_pause" => {
                        if !item.is_boolean() {
                            return Err("invalid-setting");
                        }
                    }
                    "activity_exclude_apps" | "activity_exclude_titles" => {
                        validate_exclusion_list(item)?;
                    }
                    _ => return Err("invalid-setting"),
                }
            }
            Ok(val)
        }
        _ => Err("invalid-setting"),
    }
}

/// A credential for the journal the owner was shown, proved over the pinned connection.
/// A failure after the journal registered this app hands the credential back to retire.
async fn verified_local_credential(
    journal: Arc<dyn LocalJournal>,
    pairer: Arc<dyn Pairer>,
    clock: Arc<dyn CeremonyClock>,
    device_label: String,
    instance_id: String,
) -> Result<Credential, Option<Credential>> {
    let instance_id = instance_id.as_str();
    if journal.committed_instance().await.as_deref() != Some(instance_id) {
        tracing::warn!("same-computer connect: the journal shown is no longer the one answering");
        return Err(None);
    }
    let Some(link) = journal.mint_link(&device_label).await else {
        tracing::warn!("same-computer connect: the journal gave no link");
        return Err(None);
    };
    if !link_stays_on_this_computer(&link) {
        tracing::warn!("same-computer connect: the link reaches past this computer");
        return Err(None);
    }
    // A journal restarted or rebound during the mint must not pair under the old offer.
    if journal.committed_instance().await.as_deref() != Some(instance_id) {
        tracing::warn!("same-computer connect: the journal changed during the mint");
        return Err(None);
    }

    let deadline = clock.monotonic_seconds() + PAIR_BOUND.as_secs_f64();
    let credential = tokio::select! {
        paired = pair_and_admit(pairer.as_ref(), &link, &device_label) => paired,
        _ = clock.sleep_until(deadline) => Err(PrivateStateError::PairingFailed),
    }
    .map_err(|_| {
        tracing::warn!("same-computer connect: pairing didn't finish");
        None
    })?;

    // The mark comes from the key this app pinned, whatever anything else says.
    if crate::journal_mark::mark_jid(&credential) != instance_id
        || credential.instance_id != instance_id
        || format_spoken_mark(instance_id).is_none()
    {
        tracing::warn!("same-computer connect: the pinned key isn't the journal shown");
        return Err(Some(credential));
    }
    if !journal.authenticated_as(&credential, instance_id).await {
        tracing::warn!("same-computer connect: the authenticated read didn't prove the journal");
        return Err(Some(credential));
    }
    Ok(credential)
}

pub struct WindowControlSupervisor {
    #[cfg(feature = "spl2")]
    keyed_slot: bool,
    #[cfg(feature = "spl2")]
    keyed_pending: Option<crate::private_link::direct::Session>,
    #[cfg(feature = "spl2")]
    keyed: Option<Arc<crate::private_link::persistent::Owner>>,
    cloned_lock: PrivateStateLock,
    upload: Arc<UploadClient>,
    config_paths: ConfigPaths,
    stream: String,
    transport_enabled: bool,
    open_journal: OpenJournalAccess,
    shutdown_notify: Arc<tokio::sync::Notify>,
    sync_trigger: Option<SyncTrigger>,
    sync_reset: SyncResetHandle,
    clock: Arc<dyn CeremonyClock>,
    device_label: String,
    starter: Arc<dyn OwnerStarter>,
    pairer: Arc<dyn Pairer>,
    durable_fault: Arc<dyn DurableWriteFault>,
    phase: Arc<Mutex<Phase>>,
    status: ControlStatus,
    activity_prefs: Option<Arc<ActivityPrefs>>,
    owner: Option<Box<dyn ManagedOwner>>,
    current_owner_identity_key: Option<String>,
    revocation_handled_epoch: Option<u64>,
    activation_blocked: bool,
    pending_candidate: Option<PendingCandidate>,
    attempt_counter: u64,
    local_journal: Arc<dyn LocalJournal>,
    cmd_rx: mpsc::Receiver<SupervisorCommand>,
    /// Told when the owner has just paired a journal, so each source starts its
    /// first setup again for it.
    new_pairing: Option<Arc<dyn Fn() + Send + Sync>>,
    #[cfg(test)]
    social_probe_override: Option<Arc<Mutex<Option<crate::private_link::SocialStatusProbe>>>>,
}

impl WindowControlSupervisor {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        cloned_lock: PrivateStateLock,
        upload: Arc<UploadClient>,
        config_paths: ConfigPaths,
        stream: String,
        transport_enabled: bool,
        open_journal: OpenJournalAccess,
        shutdown_notify: Arc<tokio::sync::Notify>,
        sync_trigger: Option<SyncTrigger>,
        sync_reset: SyncResetHandle,
        clock: Arc<dyn CeremonyClock>,
        device_label: String,
        starter: Arc<dyn OwnerStarter>,
        pairer: Arc<dyn Pairer>,
        durable_fault: Arc<dyn DurableWriteFault>,
        health: Arc<Mutex<SyncHealth>>,
        snapshot: Arc<Mutex<StateSnapshot>>,
        effective_settings: Arc<Mutex<Option<SettingsDocument>>>,
        captures_dir: Option<PathBuf>,
        activity_prefs: Option<Arc<ActivityPrefs>>,
        route_status: Arc<Mutex<Option<RouteStatusDocument>>>,
        local_journal: Arc<dyn LocalJournal>,
    ) -> (Self, WindowControlHandler) {
        let (cmd_tx, cmd_rx) = mpsc::channel(32);
        let sampler = Some(sync_reset.sampler_handle());
        let phase = Arc::new(Mutex::new(Phase {
            durable: "unavailable".into(),
            owner_status: "absent".into(),
            attempt: None,
            fault: None,
            restart_required: None,
            open_journal: None,
            failed_owner_pairing_id: None,
            current_owner_pairing_id: None,
            pending_instance_id: None,
            #[cfg(feature = "spl2")]
            pairing_ended: false,
        }));
        let status = ControlStatus {
            health,
            sampler,
            snapshot,
            effective_settings,
            route_status,
            activity_fault: Arc::new(Mutex::new(None)),
            activity_capability: Arc::new(Mutex::new(None)),
            live_settings: Arc::new(Mutex::new(None)),
            captures_dir,
            saved_settings_cache: Arc::new(Mutex::new(crate::private_file::StampCache::new())),
            terminal_status_cache: Arc::new(Mutex::new(crate::private_file::StampCache::new())),
        };
        let handler = WindowControlHandler {
            inner: Arc::new(WindowControlHandlerInner {
                phase: Arc::clone(&phase),
                tx: Some(cmd_tx),
                config_paths: config_paths.clone(),
                status: status.clone(),
                custom_opener: None,
                local_journal: Some(Arc::clone(&local_journal)),
            }),
        };
        let supervisor = Self {
            cloned_lock,
            upload,
            config_paths,
            stream,
            transport_enabled,
            open_journal,
            shutdown_notify,
            sync_trigger,
            sync_reset,
            clock,
            device_label,
            starter,
            pairer,
            durable_fault,
            phase,
            status,
            activity_prefs,
            #[cfg(feature = "spl2")]
            keyed_slot: false,
            #[cfg(feature = "spl2")]
            keyed_pending: None,
            #[cfg(feature = "spl2")]
            keyed: None,
            owner: None,
            current_owner_identity_key: None,
            revocation_handled_epoch: None,
            activation_blocked: false,
            pending_candidate: None,
            attempt_counter: 0,
            local_journal,
            cmd_rx,
            new_pairing: None,
            #[cfg(test)]
            social_probe_override: None,
        };
        (supervisor, handler)
    }

    #[cfg(test)]
    pub(crate) fn set_social_probe_override(
        &mut self,
        override_slot: Arc<Mutex<Option<crate::private_link::SocialStatusProbe>>>,
    ) {
        self.social_probe_override = Some(override_slot);
    }

    pub(crate) fn attach_new_pairing(&mut self, hook: Arc<dyn Fn() + Send + Sync>) {
        self.new_pairing = Some(hook);
    }

    /// A pairing the owner just made is saved and confirmed. Not a relaunch or
    /// a reconnect, which find the pairing already on disk.
    fn paired_anew(&self) {
        self.sync_reset.pairing_confirmed();
        if let Some(hook) = &self.new_pairing {
            hook();
        }
    }

    pub(crate) fn attach_live_settings(&self, live: Arc<dyn LiveSettings>) {
        *self
            .status
            .live_settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(live);
    }

    pub(crate) fn attach_activity_runtime(
        &self,
        fault: Arc<crate::activity_source::ActivityFault>,
        capability: Arc<Mutex<crate::activity_source::CapabilityStatus>>,
    ) {
        self.status.attach_activity_runtime(fault, capability);
    }

    fn assemble_current(&self, restart_override: Option<bool>) -> String {
        self.assemble_current_with_attempt(restart_override, None)
    }

    #[cfg(feature = "spl2")]
    fn health_and_facts(&self) -> (SyncHealth, Option<crate::sync_health::SyncFacts>) {
        self.status.health_and_facts()
    }

    fn assemble_current_with_attempt(
        &self,
        restart_override: Option<bool>,
        attempt_override: Option<AttemptDocument>,
    ) -> String {
        self.status.assemble(
            &self.phase,
            &self.config_paths,
            restart_override,
            attempt_override,
        )
    }

    fn check_durable_state(&self) -> String {
        durable_state_on_disk(&resolve_config_dir(&self.config_paths))
    }

    pub(crate) async fn run(mut self) -> Result<(), PrivateStateError> {
        if !self.transport_enabled {
            self.upload
                .publish_link_fact(LinkFact::ConfigSanitationFailed);
            return Err(PrivateStateError::BridgeUnavailable);
        }

        self.upload.prepare_new_owner();

        #[cfg(feature = "spl2")]
        if let Err(error) = self.start_configured().await {
            if !self.keyed_slot {
                return Err(error);
            }
            drain_origin_in_blocking(resolve_config_dir(&self.config_paths), "startup").await;
            let invalid = matches!(error, PrivateStateError::MalformedCredential);
            self.upload.publish_link_fact(if invalid {
                LinkFact::PrivateStateInvalid
            } else {
                LinkFact::TransportUnavailable
            });
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.durable = if invalid {
                "unavailable"
            } else if phase.failed_owner_pairing_id.is_some() {
                "confirmed"
            } else {
                "held"
            }
            .into();
            phase.owner_status = "failed".into();
            phase.fault = Some("owner-start-failed".into());
        }
        #[cfg(not(feature = "spl2"))]
        self.start_legacy().await?;

        #[cfg(feature = "spl2")]
        let mut due = self.clock.monotonic_seconds() + JOURNAL_MARK_RECHECK_INTERVAL.as_secs_f64();
        loop {
            #[cfg(feature = "spl2")]
            if self.keyed_slot && self.clock.monotonic_seconds() >= due {
                self.recheck_cli_confirm().await;
                due = self.clock.monotonic_seconds() + JOURNAL_MARK_RECHECK_INTERVAL.as_secs_f64();
            }
            self.check_expiry().await;
            let revocation_facts = self.upload.link_facts();
            let revocation_fut = revocation_facts.revocation_notified();
            tokio::pin!(revocation_fut);
            revocation_fut.as_mut().enable();
            self.handle_pending_revocation().await;
            #[cfg(not(feature = "spl2"))]
            let sleep_future = self.clock.sleep(JOURNAL_MARK_RECHECK_INTERVAL);
            #[cfg(feature = "spl2")]
            let sleep_future = if self.keyed_slot {
                self.clock.sleep_until(due)
            } else {
                self.clock.sleep(JOURNAL_MARK_RECHECK_INTERVAL)
            };
            tokio::select! {
                _ = self.shutdown_notify.notified() => {
                    if let Some(cand) = self.pending_candidate.take() {
                        retire_client_registration(&cand.credential).await;
                    }
                    if let Some(owner) = self.owner.take() {
                        owner.fence_writer();
                        owner.shutdown().await?;
                    }
                    return Ok(());
                }
                _ = &mut revocation_fut => {
                    self.handle_pending_revocation().await;
                }
                cmd = self.cmd_rx.recv() => {
                    let Some(cmd) = cmd else {
                        if let Some(cand) = self.pending_candidate.take() {
                            retire_client_registration(&cand.credential).await;
                        }
                        if let Some(owner) = self.owner.take() {
                            owner.fence_writer();
                            owner.shutdown().await?;
                        }
                        return Ok(());
                    };
                    self.handle_pending_revocation().await;
                    self.handle_command(cmd).await;
                }
                _ = sleep_future => {
                    #[cfg(feature="spl2")]
                    if self.keyed_slot {continue;}
                    self.check_expiry().await;
                    self.recheck_cli_confirm().await;
                }
            }
        }
    }

    async fn start_legacy(&mut self) -> Result<(), PrivateStateError> {
        let config_root = resolve_config_dir(&self.config_paths);
        {
            let _answer_lock = crate::journal_mark::AnswerLock::acquire(&config_root).await?;
            let _ = crate::journal_mark::grandfather_answer_file_with_fault(
                &config_root,
                None,
                self.durable_fault.as_ref(),
            );
        }

        let cred_opt = crate::private_link::load_credential(&config_root)
            .ok()
            .flatten();
        let is_confirmed = if let Some(ref cred) = cred_opt {
            let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);
            is_pairing_confirmed(&config_root, &pairing_id)
        } else {
            false
        };
        if is_confirmed {
            if let Some(cred) = cred_opt {
                let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);
                let identity_key = journal_identity_key(&cred);
                let lock_clone = self
                    .cloned_lock
                    .try_clone()
                    .map_err(|_| PrivateStateError::LockContended)?;
                match self
                    .starter
                    .start_owner(lock_clone, &cred, &self.stream, self.upload.link_facts())
                    .await
                {
                    Ok(owner) => {
                        owner.install_journal(&self.open_journal);
                        owner.arm(&self.upload);
                        if let Some(ref trigger) = self.sync_trigger {
                            trigger.trigger();
                        }
                        self.owner = Some(owner);
                        self.current_owner_identity_key = Some(identity_key);
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.durable = "confirmed".into();
                        phase.owner_status = "running".into();
                        phase.current_owner_pairing_id = Some(pairing_id);
                        phase.failed_owner_pairing_id = None;
                    }
                    Err(_) => {
                        self.upload
                            .publish_link_fact(LinkFact::TransportUnavailable);
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.durable = "confirmed".into();
                        phase.owner_status = "failed".into();
                        phase.fault = Some("owner-start-failed".into());
                        phase.failed_owner_pairing_id = Some(pairing_id);
                    }
                }
            } else {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.durable = "confirmed".into();
                phase.owner_status = "failed".into();
            }
        } else {
            reconcile_origin_for_non_confirmed(&config_root, "startup").await;
            let durable_state = self.check_durable_state();
            if durable_state == "held" {
                self.upload.link_facts().set_journal_mark_held(true);
            } else {
                self.upload.link_facts().set_journal_mark_held(false);
                self.upload.publish_link_fact(LinkFact::PairingRequired);
            }
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.durable = durable_state;
            phase.owner_status = "absent".into();
        }

        Ok(())
    }

    #[cfg(feature = "spl2")]
    async fn start_configured(&mut self) -> Result<(), PrivateStateError> {
        use crate::private_link::persistent::{self, Startup};
        self.keyed_slot = true;
        let initial = persistent::inspect(&self.cloned_lock)?;
        match initial {
            Startup::Legacy => {
                self.keyed_slot = false;
                return self.start_legacy().await;
            }
            Startup::Held => {
                let session = crate::private_link::direct::window::pending(&self.cloned_lock)
                    .map_err(|_| PrivateStateError::MalformedCredential)?;
                forget_origin_in_blocking(resolve_config_dir(&self.config_paths), "startup").await;
                self.hold_keyed(session);
            }
            Startup::Vacant => {
                forget_origin_in_blocking(resolve_config_dir(&self.config_paths), "startup").await;
                self.upload.publish_link_fact(LinkFact::PairingRequired);
                self.phase.lock().unwrap_or_else(|p| p.into_inner()).durable = "unpaired".into();
            }
            Startup::Confirmed(keyed) => return self.start_keyed_owner(keyed).await,
        }
        Ok(())
    }

    #[cfg(feature = "spl2")]
    async fn start_keyed_owner(
        &mut self,
        keyed: Arc<crate::private_link::persistent::Owner>,
    ) -> Result<(), PrivateStateError> {
        use crate::private_link::persistent;
        // A failed bridge startup can still leave a confirmed local pairing.
        self.phase
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .failed_owner_pairing_id = Some(crate::private_link::compute_pairing_id(
            &keyed.view()?.client_cert_pem,
        ));
        let owner = ProductionOwner {
            owner: persistent::start(
                keyed.clone(),
                self.cloned_lock.try_clone()?,
                &self.stream,
                self.upload.link_facts(),
            )
            .await?,
        };
        let writer = owner.owner.capability().writer();
        self.current_owner_identity_key = Some(writer.identity_key().to_owned());
        owner.install_journal(&self.open_journal);
        owner.arm(&self.upload);
        self.owner = Some(Box::new(owner));
        self.keyed = Some(keyed);
        {
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.durable = "confirmed".into();
            phase.owner_status = "running".into();
            phase.current_owner_pairing_id = Some(writer.pairing_id().to_owned());
            phase.failed_owner_pairing_id = None;
        }
        if let Some(ref trigger) = self.sync_trigger {
            trigger.trigger();
        }
        Ok(())
    }

    async fn handle_pending_revocation(&mut self) {
        let facts = self.upload.link_facts();
        let epoch = facts.association_epoch();
        if facts.is_terminally_revoked() && self.revocation_handled_epoch != Some(epoch) {
            self.revocation_handled_epoch = Some(epoch);
            #[cfg(feature = "spl2")]
            if self.keyed.take().is_some() {
                if let Some(owner) = self.owner.take() {
                    owner.fence_writer();
                    if owner.shutdown().await.is_err() {
                        self.activation_blocked = true;
                    }
                }
                self.current_owner_identity_key = None;
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.verified_removal(self.activation_blocked);
            }
            let config_root = resolve_config_dir(&self.config_paths);
            close_journal_and_forget(
                self.open_journal.clone(),
                config_root,
                "terminal-revocation",
            )
            .await;
        }
    }

    async fn check_expiry(&mut self) {
        if let Some(ref cand) = self.pending_candidate
            && self.clock.monotonic_seconds() >= cand.expires_at
        {
            let cand = self.pending_candidate.take().unwrap();
            retire_client_registration(&cand.credential).await;
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.pending_instance_id = None;
            phase.attempt = Some(AttemptDocument {
                id: cand.attempt_id,
                pairing_id: cand.pairing_id,
                state: "expired".into(),
                mark: None,
            });
        }
    }

    async fn recheck_cli_confirm(&mut self) {
        #[cfg(feature = "spl2")]
        if self.keyed_slot {
            if let Some(keyed) = &self.keyed
                && !keyed.is_current()
                && !self.upload.is_revoked()
            {
                self.keyed = None;
                if let Some(owner) = self.owner.take() {
                    owner.fence_writer();
                    let _ = owner.shutdown().await;
                }
                close_journal_in_blocking(self.open_journal.clone()).await;
                drain_origin_in_blocking(
                    resolve_config_dir(&self.config_paths),
                    "recheck-unreadable",
                )
                .await;
                self.upload.prepare_new_owner();
                self.upload.publish_link_fact(LinkFact::PrivateStateInvalid);
                self.current_owner_identity_key = None;
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.current_owner_pairing_id = None;
                phase.durable = "unavailable".into();
                phase.owner_status = "failed".into();
            }
            return;
        }
        if self.activation_blocked {
            return;
        }
        let config_root = resolve_config_dir(&self.config_paths);
        let disk_state = classify_disk_origin_state(&config_root);

        if self.owner.is_some() {
            let current_pairing_id = self
                .phase
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .current_owner_pairing_id
                .clone();
            match &disk_state {
                DiskOriginState::Confirmed {
                    pairing_id,
                    identity_key,
                    ..
                } if current_pairing_id.as_deref() == Some(pairing_id.as_str())
                    && self.current_owner_identity_key.as_deref()
                        == Some(identity_key.as_str()) =>
                {
                    return;
                }
                DiskOriginState::Unreadable => {
                    drain_origin_in_blocking(config_root, "recheck-unreadable").await;
                    return;
                }
                DiskOriginState::Unpaired
                | DiskOriginState::Held
                | DiskOriginState::Confirmed { .. } => {
                    let old = self.owner.take().expect("checked is_some");
                    self.current_owner_identity_key = None;
                    {
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.current_owner_pairing_id = None;
                    }
                    old.fence_writer();
                    let stopped = old.shutdown().await;
                    close_journal_and_forget(
                        self.open_journal.clone(),
                        config_root.clone(),
                        "recheck-mismatch",
                    )
                    .await;
                    if stopped.is_err() {
                        self.activation_blocked = true;
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.owner_status = "failed".into();
                        phase.fault = Some("owner-stop-failed".into());
                        return;
                    }
                    self.upload.prepare_new_owner();
                    if matches!(disk_state, DiskOriginState::Confirmed { .. }) {
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.durable = "unpaired".into();
                        phase.owner_status = "absent".into();
                    } else {
                        let durable = match disk_state {
                            DiskOriginState::Held => "held",
                            DiskOriginState::Unpaired => "unpaired",
                            _ => unreachable!(),
                        };
                        {
                            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                            phase.durable = durable.into();
                            phase.owner_status = "absent".into();
                        }
                        if durable == "held" {
                            self.upload.link_facts().set_journal_mark_held(true);
                        } else {
                            self.upload.link_facts().set_journal_mark_held(false);
                            self.upload.publish_link_fact(LinkFact::PairingRequired);
                        }
                        return;
                    }
                }
            }
        }

        match disk_state {
            DiskOriginState::Confirmed {
                credential: cred,
                pairing_id,
                identity_key,
            } => {
                let (already_failed, was_confirmed) = {
                    let phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    (
                        phase.failed_owner_pairing_id.as_deref() == Some(&pairing_id),
                        phase.durable == "confirmed",
                    )
                };
                if already_failed {
                    return;
                }
                self.upload.prepare_new_owner();
                self.sync_reset.reset_association_blockers();
                // The terminal's setup or confirm finished a pairing while the
                // app was running.
                if !was_confirmed {
                    self.paired_anew();
                }
                let lock_res = self.cloned_lock.try_clone();
                let Ok(lock_clone) = lock_res else { return };
                match self
                    .starter
                    .start_owner(lock_clone, &cred, &self.stream, self.upload.link_facts())
                    .await
                {
                    Ok(owner) => {
                        owner.install_journal(&self.open_journal);
                        owner.arm(&self.upload);
                        if let Some(ref trigger) = self.sync_trigger {
                            trigger.trigger();
                        }
                        self.owner = Some(owner);
                        self.current_owner_identity_key = Some(identity_key);
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.durable = "confirmed".into();
                        phase.owner_status = "running".into();
                        phase.current_owner_pairing_id = Some(pairing_id);
                        phase.failed_owner_pairing_id = None;
                        phase.fault = None;
                    }
                    Err(_) => {
                        self.upload
                            .publish_link_fact(LinkFact::TransportUnavailable);
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.durable = "confirmed".into();
                        phase.owner_status = "failed".into();
                        phase.fault = Some("owner-start-failed".into());
                        phase.failed_owner_pairing_id = Some(pairing_id);
                    }
                }
            }
            DiskOriginState::Unpaired => {
                forget_origin_in_blocking(config_root, "recheck-unpaired").await;
                // `confirm` answering no drops a held pairing while the app runs.
                let was_held = {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    let was_held = phase.durable == "held";
                    if was_held {
                        phase.durable = "unpaired".into();
                    }
                    was_held
                };
                if was_held {
                    self.upload.link_facts().set_journal_mark_held(false);
                    self.upload.publish_link_fact(LinkFact::PairingRequired);
                }
            }
            DiskOriginState::Held => {
                forget_origin_in_blocking(config_root, "recheck-held").await;
            }
            DiskOriginState::Unreadable => {
                drain_origin_in_blocking(config_root, "recheck-unreadable-idle").await;
            }
        }
    }

    async fn handle_command(&mut self, cmd: SupervisorCommand) {
        match cmd {
            #[cfg(feature = "spl2")]
            SupervisorCommand::VerifiedPairing {
                action,
                first,
                second,
                responder,
            } => {
                let doc = self.handle_verified(&action, &first, &second).await;
                let _ = responder.send(doc);
            }
            #[cfg(feature = "spl2")]
            SupervisorCommand::BeginPairing { responder, .. }
            | SupervisorCommand::AnswerPairing { responder, .. }
            | SupervisorCommand::CancelPairing { responder, .. }
            | SupervisorCommand::AbandonPairing { responder, .. }
                if (self.keyed_slot && self.pending_candidate.is_none())
                    || !self.legacy_writable() =>
            {
                let _ = responder.send(self.assemble_current(None));
            }
            SupervisorCommand::BeginPairing { link, responder } => {
                let doc = self.handle_begin_pairing(link).await;
                let _ = responder.send(doc);
            }
            SupervisorCommand::AnswerPairing {
                attempt_id,
                pairing_id,
                accept,
                responder,
            } => {
                let doc = self
                    .handle_answer_pairing(attempt_id, pairing_id, accept)
                    .await;
                let _ = responder.send(doc);
            }
            SupervisorCommand::CancelPairing {
                attempt_id,
                responder,
            } => {
                let doc = self.handle_cancel_pairing(attempt_id).await;
                let _ = responder.send(doc);
            }
            SupervisorCommand::AbandonPairing {
                attempt_id,
                responder,
            } => {
                let doc = self.handle_abandon_pairing(attempt_id).await;
                let _ = responder.send(doc);
            }
            SupervisorCommand::ConnectLocalJournal {
                instance_id,
                responder,
            } => {
                let doc = if cfg!(feature = "spl2") {
                    // An old window cannot present the verified local question.
                    self.assemble_current(None)
                } else {
                    self.handle_connect_local_journal(instance_id).await
                };
                let _ = responder.send(doc);
            }
            SupervisorCommand::WriteSetting {
                field,
                value,
                responder,
            } => {
                let doc = self.handle_write_setting(field, value).await;
                let _ = responder.send(doc);
            }
            SupervisorCommand::RecheckTerminal { responder } => {
                let live = self
                    .status
                    .live_settings
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .clone();
                if let Some(live) = live {
                    live.recheck_terminal();
                }
                let _ = responder.send(());
            }
            SupervisorCommand::OpenTileRecord(destination) => {
                let confirmed =
                    self.phase.lock().unwrap_or_else(|p| p.into_inner()).durable == "confirmed";
                if confirmed && let Some(path) = destination() {
                    let capability = self.open_journal.snapshot();
                    // A record is already resolved. Never treat it as a held
                    // invitation or discard its guard in the blocking queue.
                    let _ = tokio::task::spawn_blocking(move || {
                        capability?.open_tile_record(&path, || {
                            destination().as_deref() == Some(path.as_str())
                        })
                    })
                    .await;
                }
            }
            SupervisorCommand::OpenJournal {
                destination,
                opener,
                responder,
            } => {
                let doc = match destination() {
                    Some(path) => self.handle_open_journal(&path, opener).await,
                    None => self.assemble_current(None),
                };
                let _ = responder.send(doc);
            }
            SupervisorCommand::OpenJournalView {
                view,
                opener,
                responder,
            } => {
                let doc = self.handle_open_journal_view(view, opener).await;
                let _ = responder.send(doc);
            }
            SupervisorCommand::RetryHeldInvite { opener, responder } => {
                let doc = self.handle_retry_held_invite(opener).await;
                let _ = responder.send(doc);
            }
            SupervisorCommand::DiscardHeldInvite { responder } => {
                let doc = self.handle_discard_held_invite().await;
                let _ = responder.send(doc);
            }
        }
    }

    async fn handle_begin_pairing(&mut self, link: String) -> String {
        let link = adapt_graphical_link(&link)
            .map_err(|_| PrivateStateError::PairInputInvalid)
            .and_then(|link| parse_legacy_link(&link).map(|_| link));
        // A refused link must not retire a registration awaiting an answer.
        let refusal = match &link {
            Err(PrivateStateError::InsecureRelay) => Some("insecure-relay"),
            Err(_) if self.pending_candidate.is_some() => Some("malformed-link"),
            _ => None,
        };
        if let Some(reason) = refusal {
            self.phase.lock().unwrap_or_else(|p| p.into_inner()).fault = Some(reason.into());
            return self.assemble_current(None);
        }
        if let Some(cand) = self.pending_candidate.take() {
            retire_client_registration(&cand.credential).await;
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.pending_instance_id = None;
        }

        self.attempt_counter += 1;
        let attempt_id = self.attempt_counter.to_string();

        let link = match link {
            Ok(link) => link,
            Err(_) => {
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.pending_instance_id = None;
                    phase.attempt = Some(AttemptDocument {
                        id: attempt_id,
                        pairing_id: String::new(),
                        state: "malformed".into(),
                        mark: None,
                    });
                    phase.fault = Some("malformed-link".into());
                }
                return self.assemble_current(None);
            }
        };

        let deadline = self.clock.monotonic_seconds() + PAIR_BOUND.as_secs_f64();
        let pair_future = pair_and_admit(self.pairer.as_ref(), &link, &self.device_label);
        let sleep_future = self.clock.sleep_until(deadline);

        tokio::pin!(pair_future);
        tokio::pin!(sleep_future);

        let pair_result = tokio::select! {
            res = &mut pair_future => Some(res),
            _ = &mut sleep_future => None,
        };

        let credential = match pair_result {
            Some(Ok(cred)) => cred,
            Some(Err(PrivateStateError::PairWindowClosed)) => {
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.pending_instance_id = None;
                    phase.attempt = Some(AttemptDocument {
                        id: attempt_id,
                        pairing_id: String::new(),
                        state: "expired".into(),
                        mark: None,
                    });
                    phase.fault = None;
                }
                return self.assemble_current(None);
            }
            Some(Err(_)) => {
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.pending_instance_id = None;
                    phase.attempt = Some(AttemptDocument {
                        id: attempt_id,
                        pairing_id: String::new(),
                        state: "failed".into(),
                        mark: None,
                    });
                    phase.fault = Some("pair-failed".into());
                }
                return self.assemble_current(None);
            }
            None => {
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.pending_instance_id = None;
                    phase.attempt = Some(AttemptDocument {
                        id: attempt_id,
                        pairing_id: String::new(),
                        state: "failed".into(),
                        mark: None,
                    });
                    phase.fault = Some("pair-failed".into());
                }
                return self.assemble_current(None);
            }
        };

        let pairing_id = crate::private_link::compute_pairing_id(&credential.client_cert_pem);

        let spoken_mark_str = match format_spoken_mark(&credential.instance_id) {
            Some(mark) => mark,
            None => {
                retire_client_registration(&credential).await;
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.pending_instance_id = None;
                    phase.attempt = Some(AttemptDocument {
                        id: attempt_id,
                        pairing_id,
                        state: "unverifiable".into(),
                        mark: None,
                    });
                    phase.fault = Some("unverifiable".into());
                }
                return self.assemble_current(None);
            }
        };

        let expires_at = self.clock.monotonic_seconds() + CEREMONY_TTL.as_secs_f64();

        self.pending_candidate = Some(PendingCandidate {
            attempt_id: attempt_id.clone(),
            pairing_id: pairing_id.clone(),
            credential: credential.clone(),
            spoken_mark: spoken_mark_str.clone(),
            expires_at,
        });

        {
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.pending_instance_id = Some(credential.instance_id.clone());
            phase.attempt = Some(AttemptDocument {
                id: attempt_id,
                pairing_id,
                state: "pending".into(),
                mark: Some(spoken_mark_str),
            });
            phase.fault = None;
        }

        self.assemble_current(None)
    }

    /// The owner pressed connect on the journal this app found. The link comes from the
    /// journal's owner socket and never from a caller, so this path can't be reached
    /// with a pasted or clicked link. Those keep the owner's comparison.
    async fn handle_connect_local_journal(&mut self, instance_id: String) -> String {
        self.check_expiry().await;
        if self.pending_candidate.is_some()
            || self.owner.is_some()
            || self.check_durable_state() != "unpaired"
        {
            return self.assemble_current(None);
        }
        self.attempt_counter += 1;
        let attempt_id = self.attempt_counter.to_string();

        let verified = verified_local_credential(
            Arc::clone(&self.local_journal),
            Arc::clone(&self.pairer),
            Arc::clone(&self.clock),
            self.device_label.clone(),
            instance_id,
        );
        let credential = match verified.await {
            Ok(credential) => credential,
            Err(minted) => {
                if let Some(credential) = minted {
                    retire_client_registration(&credential).await;
                }
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.pending_instance_id = None;
                    phase.attempt = Some(AttemptDocument {
                        id: attempt_id,
                        pairing_id: String::new(),
                        state: "failed".into(),
                        mark: None,
                    });
                    phase.fault = Some("local-connect-failed".into());
                }
                return self.assemble_current(None);
            }
        };

        let pairing_id = crate::private_link::compute_pairing_id(&credential.client_cert_pem);
        // The app verified this itself, so the commit runs now and nothing asks the owner.
        self.pending_candidate = Some(PendingCandidate {
            attempt_id: attempt_id.clone(),
            pairing_id: pairing_id.clone(),
            spoken_mark: format_spoken_mark(&credential.instance_id).unwrap_or_default(),
            credential,
            expires_at: self.clock.monotonic_seconds() + CEREMONY_TTL.as_secs_f64(),
        });
        self.handle_answer_pairing(attempt_id, pairing_id, true)
            .await
    }

    async fn handle_answer_pairing(
        &mut self,
        attempt_id: String,
        pairing_id: String,
        accept: bool,
    ) -> String {
        self.check_expiry().await;
        let Some(candidate) = self.pending_candidate.clone() else {
            return self.assemble_current(None);
        };

        if candidate.attempt_id != attempt_id || candidate.pairing_id != pairing_id {
            // Refuse the old answer without destroying the newer comparison.
            let mut doc: ControlDocument = serde_json::from_str(&self.assemble_current(None))
                .expect("serialized control document");
            doc.fault = Some("stale-answer".into());
            return serde_json::to_string(&doc).expect("control document serialization");
        }

        if !accept {
            self.pending_candidate = None;
            retire_client_registration(&candidate.credential).await;
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.pending_instance_id = None;
                phase.attempt = Some(AttemptDocument {
                    id: candidate.attempt_id,
                    pairing_id: candidate.pairing_id,
                    state: "rejected".into(),
                    mark: None,
                });
                phase.fault = None;
            }
            return self.assemble_current(None);
        }

        let verified = match format_spoken_mark(&candidate.credential.instance_id) {
            Some(ref mark) => mark == &candidate.spoken_mark,
            None => false,
        };

        if !verified {
            self.pending_candidate = None;
            retire_client_registration(&candidate.credential).await;
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.pending_instance_id = None;
                phase.attempt = Some(AttemptDocument {
                    id: candidate.attempt_id,
                    pairing_id: candidate.pairing_id,
                    state: "unverifiable".into(),
                    mark: None,
                });
                phase.fault = Some("unverifiable".into());
            }
            return self.assemble_current(None);
        }

        if let Some(old) = self.owner.take() {
            self.current_owner_identity_key = None;
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.current_owner_pairing_id = None;
            }
            old.fence_writer();
            if old.shutdown().await.is_err() {
                self.activation_blocked = true;
            }
            close_journal_in_blocking(self.open_journal.clone()).await;
        }
        if self.activation_blocked {
            self.pending_candidate = None;
            retire_client_registration(&candidate.credential).await;
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.pending_instance_id = None;
                phase.owner_status = "failed".into();
                phase.fault = Some("owner-stop-failed".into());
                phase.attempt = None;
            }
            return self.assemble_current(None);
        }

        self.upload.prepare_new_owner();
        let config_root = resolve_config_dir(&self.config_paths);
        let fault = self.durable_fault.clone();
        let cand = candidate.clone();
        let mut credential_write_attempted = false;

        let commit_result = async {
            let _answer_lock = crate::journal_mark::AnswerLock::acquire(&config_root).await?;
            // Refuse unreadable/unsafe previous state rather than treating it as absent.
            read_private_file(
                &config_root.join(CREDENTIALS_FILENAME),
                PrivateTargetKind::Credential,
            )?;
            read_private_file(
                &config_root.join(PAIRING_ANSWER_FILENAME),
                PrivateTargetKind::PairingAnswer,
            )?;
            // No rollback can be guaranteed after an I/O error. Leave this durable fence
            // through every partial write; a fresh explicit confirmation can finish it.
            #[cfg(feature = "spl2")]
            if self.keyed_slot && !keyed::legacy_vacancy(&self.cloned_lock) {
                return Err(PrivateStateError::CredentialChanged);
            }
            begin_pairing_commit(&config_root, &cand.pairing_id, fault.as_ref())?;
            credential_write_attempted = true;
            #[cfg(feature = "spl2")]
            let vacant = self.keyed_slot;
            #[cfg(not(feature = "spl2"))]
            let vacant = false;
            persist_pairing_guarded(&config_root, &cand.credential, fault.as_ref(), vacant)?;
            write_pairing_answer_with_fault(&config_root, &cand.pairing_id, fault.as_ref())?;
            finish_pairing_commit_with_fault(&config_root, &cand.pairing_id, fault.as_ref())
        }
        .await;

        if let Err(error) = commit_result {
            let uncertain = matches!(error, PrivateStateError::PairingCommitUncertain);
            if credential_write_attempted
                || uncertain
                || matches!(load_credential(&config_root), Ok(None))
            {
                forget_origin_in_blocking(config_root.clone(), "commit-failed").await;
            }
            let durable_state = if uncertain {
                "unavailable".into()
            } else {
                self.check_durable_state()
            };
            #[cfg(feature = "spl2")]
            let durable_state = if !uncertain && self.keyed_slot && self.legacy_writable() {
                "unpaired".into()
            } else {
                durable_state
            };
            self.upload
                .link_facts()
                .set_journal_mark_held(durable_state == "held");
            self.pending_candidate = None;
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.pending_instance_id = None;
                phase.durable = durable_state;
                phase.owner_status = "absent".into();
                phase.current_owner_pairing_id = None;
                phase.fault = Some(
                    if uncertain {
                        "commit-outcome-unknown"
                    } else {
                        "commit-failed"
                    }
                    .into(),
                );
                if uncertain {
                    phase.failed_owner_pairing_id = Some(cand.pairing_id.clone());
                }
                phase.attempt = Some(AttemptDocument {
                    id: cand.attempt_id,
                    pairing_id: cand.pairing_id,
                    state: if uncertain {
                        "outcome-unknown"
                    } else {
                        "failed"
                    }
                    .into(),
                    mark: None,
                });
            }
            return self.assemble_current(None);
        }

        #[cfg(feature = "spl2")]
        {
            self.keyed_slot = false;
        }
        forget_origin_in_blocking(config_root.clone(), "pairing-replaced").await;
        self.sync_reset.reset_association_blockers();
        self.paired_anew();

        let lock_clone = match self.cloned_lock.try_clone() {
            Ok(l) => l,
            Err(_) => {
                self.pending_candidate = None;
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.pending_instance_id = None;
                    phase.durable = "confirmed".into();
                    phase.owner_status = "failed".into();
                    phase.failed_owner_pairing_id = Some(cand.pairing_id.clone());
                    phase.fault = Some("owner-start-failed".into());
                    phase.attempt = None;
                }
                return self.assemble_current(None);
            }
        };

        match self
            .starter
            .start_owner(
                lock_clone,
                &cand.credential,
                &self.stream,
                self.upload.link_facts(),
            )
            .await
        {
            Ok(owner) => {
                owner.install_journal(&self.open_journal);
                owner.arm(&self.upload);
                if let Some(ref trigger) = self.sync_trigger {
                    trigger.trigger();
                }
                self.owner = Some(owner);
                self.current_owner_identity_key = Some(journal_identity_key(&cand.credential));
                self.pending_candidate = None;
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.pending_instance_id = None;
                    phase.durable = "confirmed".into();
                    phase.owner_status = "running".into();
                    phase.current_owner_pairing_id = Some(cand.pairing_id.clone());
                    phase.failed_owner_pairing_id = None;
                    phase.fault = None;
                    phase.attempt = None;
                }
            }
            Err(_) => {
                self.upload
                    .publish_link_fact(LinkFact::TransportUnavailable);
                self.pending_candidate = None;
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.pending_instance_id = None;
                    phase.durable = "confirmed".into();
                    phase.owner_status = "failed".into();
                    phase.failed_owner_pairing_id = Some(cand.pairing_id.clone());
                    phase.fault = Some("owner-start-failed".into());
                    phase.attempt = None;
                }
            }
        }

        self.assemble_current(None)
    }

    async fn handle_cancel_pairing(&mut self, attempt_id: String) -> String {
        if let Some(candidate) = self.pending_candidate.clone()
            && candidate.attempt_id == attempt_id
        {
            self.pending_candidate = None;
            retire_client_registration(&candidate.credential).await;
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.pending_instance_id = None;
            phase.attempt = Some(AttemptDocument {
                id: candidate.attempt_id,
                pairing_id: candidate.pairing_id,
                state: "cancelled".into(),
                mark: None,
            });
            phase.fault = None;
        }
        self.assemble_current(None)
    }

    async fn handle_abandon_pairing(&mut self, attempt_id: String) -> String {
        if let Some(candidate) = self.pending_candidate.clone()
            && candidate.attempt_id == attempt_id
        {
            self.pending_candidate = None;
            retire_client_registration(&candidate.credential).await;
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.pending_instance_id = None;
            phase.attempt = Some(AttemptDocument {
                id: candidate.attempt_id,
                pairing_id: candidate.pairing_id,
                state: "abandoned".into(),
                mark: None,
            });
            phase.fault = None;
        }
        self.assemble_current(None)
    }

    async fn handle_write_setting(&mut self, field: String, value: String) -> String {
        let normalized = match validate_setting(&field, &value) {
            Ok(v) => v,
            Err(fault) => {
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.fault = Some(fault.into());
                }
                return self.assemble_current(None);
            }
        };

        if is_lone_activity_field(&field)
            && !lone_activity_write_keeps_or_tightens(
                &field,
                &normalized,
                self.activity_prefs.as_deref(),
            )
        {
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.fault = Some("invalid-setting".into());
            drop(phase);
            return self.assemble_current(None);
        }

        let config_paths = self.config_paths.clone();
        let field_for_write = field.clone();
        let value_for_write = normalized.clone();
        let live = self
            .status
            .live_settings
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let terminal_live = live.clone();
        let result = tokio::task::spawn_blocking(move || {
            if field_for_write == "terminal" {
                let dir = crate::config::resolve_config_paths(&config_paths).state_dir();
                return crate::terminal::control::write_terminal(
                    &config_paths,
                    &dir,
                    value_for_write.as_bool().unwrap_or_default(),
                    terminal_live.as_deref(),
                );
            }
            set_guided_field(&config_paths, &field_for_write, value_for_write)
        })
        .await
        .unwrap_or_else(|e| Err(io::Error::other(e.to_string())));
        crate::private_file::invalidate_cached_regular(
            &self.status.saved_settings_cache,
            &resolve_config_file(&self.config_paths),
        );
        match result {
            Ok(saved) => {
                if matches!(
                    field.as_str(),
                    "terminal"
                        | "desktop_capture"
                        | "screen_capture"
                        | "audio_capture"
                        | "journal_notice_alerts"
                ) {
                    let enabled = normalized.as_bool().unwrap_or_default();
                    if let Some(live) = live {
                        match field.as_str() {
                            "desktop_capture" | "screen_capture" | "audio_capture" => {
                                live.desktop_inputs(saved.desktop_capture, saved.audio_capture)
                            }
                            "journal_notice_alerts" => live.journal_notice_alerts(enabled),
                            _ => {}
                        }
                    }
                    if let Ok(mut eff_lock) = self.status.effective_settings.lock()
                        && let Some(eff) = eff_lock.as_mut()
                    {
                        match field.as_str() {
                            "terminal" => eff.terminal = enabled,
                            "desktop_capture" | "screen_capture" | "audio_capture" => {
                                eff.desktop_capture = saved.desktop_capture;
                                eff.audio_capture = saved.audio_capture;
                            }
                            "journal_notice_alerts" => eff.journal_notice_alerts = enabled,
                            _ => {}
                        }
                    }
                    {
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.fault = None;
                    }
                    self.assemble_current(None)
                } else if field == "activity_policy" || is_lone_activity_field(&field) {
                    // The saved file, read back with its defaults, is the policy.
                    apply_live_activity_policy(self, ActivityPolicy::from_config(&saved));
                    {
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.fault = None;
                    }
                    self.assemble_current(None)
                } else {
                    {
                        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                        phase.restart_required = Some(true);
                        phase.fault = None;
                    }
                    self.assemble_current(Some(true))
                }
            }
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.fault = Some("invalid-config".into());
                }
                self.assemble_current(None)
            }
            Err(_) => {
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.fault = Some("invalid-setting".into());
                }
                self.assemble_current(None)
            }
        }
    }

    async fn probe_social_status(&mut self) -> crate::private_link::SocialStatusProbe {
        #[cfg(test)]
        if let Some(ref slot) = self.social_probe_override
            && let Some(probe) = *slot.lock().unwrap_or_else(|p| p.into_inner())
        {
            return probe;
        }
        let Some(capability) = self.upload.capability() else {
            return crate::private_link::SocialStatusProbe::Unreachable;
        };
        capability.social_status_probe().await
    }

    async fn open_browser_at_path(&mut self, path: &str, opener: Opener) -> Result<(), ()> {
        // The loopback server runs on Tokio. On a single worker, waiting for
        // the renderer here would prevent it from receiving its first page.
        let capability = self.open_journal.snapshot();
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            let capability = capability?;
            let token = opener.token.as_deref();
            match opener.custom {
                Some(custom) => capability.open_inner(&path, |url| custom(url, token)),
                None => capability.open_at_path(&path, token),
            }
        })
        .await
        .unwrap_or(Err(()))
    }

    /// A number pressed on Home. With no journal paired, or one without numbered
    /// views, nothing opens and nothing went wrong. It leaves a held invitation for
    /// the button that is about it.
    async fn handle_open_journal_view(
        &mut self,
        view: crate::journal_viewer::NumberedView,
        opener: Option<CustomOpener>,
    ) -> String {
        let is_confirmed = {
            let phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.durable == "confirmed"
        };
        let mut outcome = None;
        if is_confirmed {
            let capability = self.open_journal.snapshot();
            let opened = tokio::task::spawn_blocking(move || match opener {
                Some(opener) => capability?
                    .open_inner("/", |url| opener(url, view.token()))
                    .map(|()| true),
                None => capability?.open_view(&view),
            })
            .await;
            outcome = match opened {
                Ok(Ok(true)) => Some("opened".to_owned()),
                Ok(Ok(false)) => None,
                Ok(Err(())) | Err(_) => Some("unavailable".to_owned()),
            };
        }
        self.phase
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .open_journal = outcome;
        self.assemble_current(None)
    }

    async fn probe_and_open_held_social_join(
        &mut self,
        state_dir: &std::path::Path,
        space_ref: &str,
        prior_state: Option<crate::held_social_join::HeldSocialJoinState>,
        opener: Opener,
    ) -> String {
        use crate::held_social_join::HeldSocialJoinState;
        use crate::private_link::SocialStatusProbe;

        let outcome = match self.probe_social_status().await {
            SocialStatusProbe::Supported => {
                let Some(join_path) = crate::journal_link::social_join_path(space_ref) else {
                    return self.assemble_current(None);
                };
                if self.open_browser_at_path(&join_path, opener).await.is_ok() {
                    let _ = crate::held_social_join::clear(state_dir);
                    "opened"
                } else {
                    "unavailable"
                }
            }
            SocialStatusProbe::NeedsUpdate => {
                let _ = crate::held_social_join::store(
                    state_dir,
                    space_ref,
                    Some(HeldSocialJoinState::NeedsUpdate),
                );
                "social-needs-update"
            }
            SocialStatusProbe::NotReady => {
                let _ = crate::held_social_join::store(
                    state_dir,
                    space_ref,
                    Some(HeldSocialJoinState::NotReady),
                );
                "social-not-ready"
            }
            SocialStatusProbe::Unreachable => {
                let kept_state = match prior_state {
                    Some(HeldSocialJoinState::NeedsUpdate | HeldSocialJoinState::NotReady) => {
                        prior_state
                    }
                    _ => Some(HeldSocialJoinState::Unreachable),
                };
                let _ = crate::held_social_join::store(state_dir, space_ref, kept_state);
                "social-unreachable"
            }
        };
        {
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.open_journal = Some(outcome.into());
        }
        self.assemble_current(None)
    }

    async fn handle_open_journal(&mut self, path: &str, opener: Opener) -> String {
        use crate::held_social_join::HeldSocialJoinState;
        use crate::private_link::SocialStatusProbe;

        let state_dir = resolve_state_dir(&self.config_paths);

        if let Some(space_ref) = crate::journal_link::social_join_space_ref(path) {
            let prior_state = crate::held_social_join::load(&state_dir)
                .filter(|held| held.space_ref() == space_ref)
                .and_then(|held| held.state);
            let _ = crate::held_social_join::store(&state_dir, &space_ref, prior_state);
            let is_confirmed = {
                let phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.durable == "confirmed"
            };
            if !is_confirmed {
                {
                    let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                    phase.open_journal = Some("not-confirmed".into());
                }
                return self.assemble_current(None);
            }
            return self
                .probe_and_open_held_social_join(&state_dir, &space_ref, prior_state, opener)
                .await;
        }

        let is_confirmed = {
            let phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.durable == "confirmed"
        };
        if !is_confirmed {
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.open_journal = Some("not-confirmed".into());
            }
            return self.assemble_current(None);
        }

        if path == "/"
            && let Some(held) = crate::held_social_join::load(&state_dir)
        {
            let outcome = match self.probe_social_status().await {
                SocialStatusProbe::Supported => {
                    let Some(join_path) = held.join_path() else {
                        return self.assemble_current(None);
                    };
                    if self.open_browser_at_path(&join_path, opener).await.is_ok() {
                        let _ = crate::held_social_join::clear(&state_dir);
                        "opened"
                    } else {
                        "unavailable"
                    }
                }
                SocialStatusProbe::NeedsUpdate => {
                    let _ = crate::held_social_join::store(
                        &state_dir,
                        held.space_ref(),
                        Some(HeldSocialJoinState::NeedsUpdate),
                    );
                    if self.open_browser_at_path("/", opener).await.is_ok() {
                        "opened"
                    } else {
                        "unavailable"
                    }
                }
                SocialStatusProbe::NotReady => {
                    let _ = crate::held_social_join::store(
                        &state_dir,
                        held.space_ref(),
                        Some(HeldSocialJoinState::NotReady),
                    );
                    if self.open_browser_at_path("/", opener).await.is_ok() {
                        "opened"
                    } else {
                        "unavailable"
                    }
                }
                SocialStatusProbe::Unreachable => {
                    let kept_state = match held.state {
                        Some(HeldSocialJoinState::NeedsUpdate | HeldSocialJoinState::NotReady) => {
                            held.state
                        }
                        _ => Some(HeldSocialJoinState::Unreachable),
                    };
                    let _ =
                        crate::held_social_join::store(&state_dir, held.space_ref(), kept_state);
                    "unavailable"
                }
            };
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.open_journal = Some(outcome.into());
            }
            return self.assemble_current(None);
        }

        let open_result = self.open_browser_at_path(path, opener).await;
        if open_result.is_err() {
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.open_journal = Some("unavailable".into());
        } else {
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.open_journal = Some("opened".into());
        }
        self.assemble_current(None)
    }

    async fn handle_retry_held_invite(&mut self, opener: Opener) -> String {
        let is_confirmed = {
            let phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.durable == "confirmed"
        };
        if !is_confirmed {
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                phase.open_journal = Some("not-confirmed".into());
            }
            return self.assemble_current(None);
        }
        let state_dir = resolve_state_dir(&self.config_paths);
        let Some(held) = crate::held_social_join::load(&state_dir) else {
            {
                let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
                if matches!(
                    phase.open_journal.as_deref(),
                    Some("social-needs-update" | "social-not-ready" | "social-unreachable")
                ) {
                    phase.open_journal = None;
                }
            }
            return self.assemble_current(None);
        };
        self.probe_and_open_held_social_join(&state_dir, held.space_ref(), held.state, opener)
            .await
    }

    async fn handle_discard_held_invite(&mut self) -> String {
        let state_dir = resolve_state_dir(&self.config_paths);
        let _ = crate::held_social_join::clear(&state_dir);
        {
            let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
            if matches!(
                phase.open_journal.as_deref(),
                Some("social-needs-update" | "social-not-ready" | "social-unreachable")
            ) {
                phase.open_journal = None;
            }
        }
        self.assemble_current(None)
    }
}

#[allow(dead_code)]
pub type CustomOpener = Arc<dyn Fn(&str, Option<&str>) -> Result<(), ()> + Send + Sync>;

/// How one request opens the journal. Never logged.
pub(crate) struct Opener {
    custom: Option<CustomOpener>,
    /// What lets a browser take the focus from the window where the owner pressed.
    token: Option<String>,
}

type SharedLiveSettings = Arc<Mutex<Option<Arc<dyn LiveSettings>>>>;

// The observer can be blocked in the screen picker while the independent
// audio device starts or stops between snapshots. Sample without draining.
fn live_snapshot(snapshot: &Mutex<StateSnapshot>, live: &SharedLiveSettings) -> StateSnapshot {
    let mut current = snapshot.lock().unwrap_or_else(|p| p.into_inner()).clone();
    if current.session.is_live()
        && let Some(available) = live
            .lock()
            .ok()
            .and_then(|live| live.as_ref()?.audio_available())
    {
        current.audio_available = available;
    }
    current
}

#[derive(Clone)]
struct ControlStatus {
    health: Arc<Mutex<SyncHealth>>,
    sampler: Option<SyncSampler>,
    snapshot: Arc<Mutex<StateSnapshot>>,
    effective_settings: Arc<Mutex<Option<SettingsDocument>>>,
    route_status: Arc<Mutex<Option<RouteStatusDocument>>>,
    activity_fault: Arc<Mutex<Option<Arc<crate::activity_source::ActivityFault>>>>,
    activity_capability: Arc<Mutex<Option<Arc<Mutex<crate::activity_source::CapabilityStatus>>>>>,
    live_settings: SharedLiveSettings,
    captures_dir: Option<PathBuf>,
    saved_settings_cache: Arc<Mutex<crate::private_file::StampCache<SettingsDocument>>>,
    terminal_status_cache: Arc<Mutex<crate::private_file::StampCache<String>>>,
}

impl ControlStatus {
    fn read_saved_settings_cached(&self, config_paths: &ConfigPaths) -> (SettingsDocument, bool) {
        let config_path = resolve_config_file(config_paths);
        match crate::private_file::load_cached_regular(
            &self.saved_settings_cache,
            &config_path,
            None,
            parse_saved_settings_bytes,
        ) {
            crate::private_file::CachedRead::Absent => (default_settings_doc(), true),
            crate::private_file::CachedRead::Present(mut settings) => {
                let terminal_path =
                    crate::terminal::state::TerminalState::path(&resolve_state_dir(config_paths));
                settings.terminal_status = match crate::private_file::load_cached_regular(
                    &self.terminal_status_cache,
                    &terminal_path,
                    None,
                    |bytes| {
                        serde_json::from_slice::<crate::terminal::state::TerminalState>(bytes)
                            .ok()
                            .map(|state| state.engine_line())
                    },
                ) {
                    crate::private_file::CachedRead::Present(line) => line,
                    crate::private_file::CachedRead::Absent
                    | crate::private_file::CachedRead::Unusable => String::new(),
                };
                (settings, true)
            }
            crate::private_file::CachedRead::Unusable => (default_settings_doc(), false),
        }
    }

    fn attach_activity_runtime(
        &self,
        fault: Arc<crate::activity_source::ActivityFault>,
        capability: Arc<Mutex<crate::activity_source::CapabilityStatus>>,
    ) {
        *self
            .activity_fault
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(fault);
        *self
            .activity_capability
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(capability);
    }

    fn health_and_facts(&self) -> (SyncHealth, Option<crate::sync_health::SyncFacts>) {
        match self.sampler.as_ref() {
            Some(sampler) => {
                let (health, facts) = sampler.health_and_facts();
                (health, Some(facts))
            }
            None => (
                self.health
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone(),
                None,
            ),
        }
    }

    fn assemble(
        &self,
        phase: &Mutex<Phase>,
        config_paths: &ConfigPaths,
        restart_override: Option<bool>,
        attempt_override: Option<AttemptDocument>,
    ) -> String {
        let mut phase = phase.lock().unwrap_or_else(|p| p.into_inner());
        let mut route = self
            .route_status
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        apply_activity_status(
            &mut phase,
            &self.activity_fault,
            &self.activity_capability,
            &mut route,
        );
        let (health, sync_facts) = self.health_and_facts();
        let snapshot = live_snapshot(&self.snapshot, &self.live_settings);
        let eff = self.effective_settings.lock().ok().and_then(|g| g.clone());
        let saved = self.read_saved_settings_cached(config_paths);
        let doc = build_control_document_with_saved(
            &phase,
            &health,
            &snapshot,
            config_paths,
            restart_override,
            sync_facts.as_ref(),
            eff.as_ref(),
            route.as_ref(),
            self.captures_dir.as_deref(),
            attempt_override,
            saved,
        );
        serialize_control_document(&doc)
    }
}

struct WindowControlHandlerInner {
    phase: Arc<Mutex<Phase>>,
    tx: Option<mpsc::Sender<SupervisorCommand>>,
    config_paths: ConfigPaths,
    status: ControlStatus,
    custom_opener: Option<CustomOpener>,
    local_journal: Option<Arc<dyn LocalJournal>>,
}

#[derive(Clone)]
pub struct WindowControlHandler {
    inner: Arc<WindowControlHandlerInner>,
}

impl Default for WindowControlHandler {
    fn default() -> Self {
        let paths = ConfigPaths::default();
        let phase = Arc::new(Mutex::new(Phase {
            durable: "unavailable".into(),
            owner_status: "absent".into(),
            attempt: None,
            fault: None,
            restart_required: None,
            open_journal: None,
            failed_owner_pairing_id: None,
            current_owner_pairing_id: None,
            pending_instance_id: None,
            #[cfg(feature = "spl2")]
            pairing_ended: false,
        }));
        Self {
            inner: Arc::new(WindowControlHandlerInner {
                phase,
                tx: None,
                config_paths: paths,
                status: ControlStatus {
                    live_settings: Arc::new(Mutex::new(None)),
                    health: Arc::new(Mutex::new(crate::sync_health::derive_health(
                        &Default::default(),
                        0.0,
                        600.0,
                    ))),
                    sampler: None,
                    snapshot: Arc::new(Mutex::new(StateSnapshot {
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
                    })),
                    effective_settings: Arc::new(Mutex::new(None)),
                    route_status: Arc::new(Mutex::new(None)),
                    activity_fault: Arc::new(Mutex::new(None)),
                    activity_capability: Arc::new(Mutex::new(None)),
                    captures_dir: None,
                    saved_settings_cache: Arc::new(Mutex::new(
                        crate::private_file::StampCache::new(),
                    )),
                    terminal_status_cache: Arc::new(Mutex::new(
                        crate::private_file::StampCache::new(),
                    )),
                },
                custom_opener: None,
                local_journal: None,
            }),
        }
    }
}

impl WindowControlHandler {
    pub fn with_custom_opener(&self, opener: CustomOpener) -> Self {
        Self {
            inner: Arc::new(WindowControlHandlerInner {
                phase: Arc::clone(&self.inner.phase),
                tx: self.inner.tx.clone(),
                config_paths: self.inner.config_paths.clone(),
                status: self.inner.status.clone(),
                custom_opener: Some(opener),
                local_journal: self.inner.local_journal.clone(),
            }),
        }
    }

    pub fn attach_activity_runtime(
        &self,
        fault: Arc<crate::activity_source::ActivityFault>,
        capability: Arc<Mutex<crate::activity_source::CapabilityStatus>>,
    ) {
        self.inner.status.attach_activity_runtime(fault, capability);
    }

    pub fn get_control_state(&self) -> String {
        self.inner
            .status
            .assemble(&self.inner.phase, &self.inner.config_paths, None, None)
    }

    #[cfg(feature = "spl2")]
    pub async fn verified_pairing(&self, action: String, first: String, second: String) -> String {
        let Some(tx) = &self.inner.tx else {
            return self.get_control_state();
        };
        let (responder, response) = oneshot::channel();
        if tx
            .send(SupervisorCommand::VerifiedPairing {
                action,
                first,
                second,
                responder,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        response.await.unwrap_or_else(|_| self.get_control_state())
    }

    pub async fn begin_pairing(&self, link: String) -> String {
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::BeginPairing {
                link,
                responder: resp_tx,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    /// The journal to offer, encoded for the bus. Silent while this app holds any pairing
    /// or has a mark question open.
    pub async fn local_journal_offer(&self) -> String {
        let eligible = {
            let phase = self.inner.phase.lock().unwrap_or_else(|p| p.into_inner());
            phase.durable == "unpaired" && phase.pending_instance_id.is_none()
        };
        let offer = match (&self.inner.local_journal, eligible) {
            (Some(journal), true) => journal
                .committed_instance()
                .await
                .and_then(crate::local_journal::offer_for),
            _ => None,
        };
        encode_offer(offer.as_ref())
    }

    pub async fn connect_local_journal(&self, instance_id: String) -> String {
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::ConnectLocalJournal {
                instance_id,
                responder: resp_tx,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    pub async fn answer_pairing(
        &self,
        attempt_id: String,
        pairing_id: String,
        accept: bool,
    ) -> String {
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::AnswerPairing {
                attempt_id,
                pairing_id,
                accept,
                responder: resp_tx,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    pub async fn cancel_pairing(&self, attempt_id: String) -> String {
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::CancelPairing {
                attempt_id,
                responder: resp_tx,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    pub async fn abandon_pairing(&self, attempt_id: String) -> String {
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::AbandonPairing {
                attempt_id,
                responder: resp_tx,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    pub async fn write_setting(&self, field: String, value: String) -> String {
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::WriteSetting {
                field,
                value,
                responder: resp_tx,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    pub fn screen_runtime_flags(&self, paused: bool) -> (bool, bool, bool, bool) {
        let eff = self
            .inner
            .status
            .effective_settings
            .lock()
            .ok()
            .and_then(|g| g.clone());
        let desktop_capture = eff.as_ref().is_some_and(|s| s.desktop_capture);
        let activity_only = eff.as_ref().is_some_and(|s| s.activity_only);
        let activity_source = eff.as_ref().is_some_and(|s| s.activity_source);
        let activity_through_pause = eff.as_ref().is_some_and(|s| s.activity_through_pause);
        let activity_running = desktop_capture
            && crate::shell_model::activity_running(
                activity_source,
                paused,
                activity_through_pause,
            );
        let activity_fault = self
            .inner
            .status
            .activity_fault
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
            .and_then(|item| item.token())
            .is_some();
        (
            desktop_capture,
            activity_only,
            activity_running,
            activity_fault,
        )
    }

    pub async fn recheck_terminal(&self) {
        let Some(ref tx) = self.inner.tx else {
            return;
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::RecheckTerminal { responder: resp_tx })
            .await
            .is_ok()
        {
            let _ = resp_rx.await;
        }
    }

    fn opener(&self, token: &str) -> Opener {
        Opener {
            custom: self.inner.custom_opener.clone(),
            token: crate::journal_viewer::focus_token(token).map(str::to_owned),
        }
    }

    pub async fn open_journal(&self) -> String {
        self.request_open_journal("/", "").await
    }

    /// Open the journal at `/` or a page of it, from a press in the app's window.
    /// `token` lets the browser come to the front.
    pub async fn open_journal_in_front(&self, path: &str, token: &str) -> String {
        if path != "/" && !valid_journal_path(path) {
            return self.fallback_unavailable();
        }
        self.request_open_journal(path, token).await
    }

    pub async fn open_journal_at_path(&self, path: &str) -> String {
        if !valid_journal_path(path) {
            return self.fallback_unavailable();
        }
        self.request_open_journal(path, "").await
    }

    /// Open the journal at a view by its number in the menu, from a key on Home.
    /// `token` lets the journal window come to the front.
    pub async fn open_journal_view(&self, number: u8, token: &str) -> String {
        let Some(view) = crate::journal_viewer::NumberedView::new(number, token) else {
            return self.get_control_state();
        };
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::OpenJournalView {
                view,
                opener: self.inner.custom_opener.clone(),
                responder: resp_tx,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    /// Open the journal window for the tile view: tiles itself, or a record
    /// link a tile's read named, already checked.
    pub async fn open_journal_at_tile_path(&self, path: &str) -> String {
        if path != "/app/tiles/" && !crate::tile_view::valid_tile_record_path(path) {
            return self.fallback_unavailable();
        }
        self.request_open_journal(path, "").await
    }

    pub async fn retry_held_invite(&self) -> String {
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::RetryHeldInvite {
                opener: self.opener(""),
                responder: resp_tx,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    pub async fn discard_held_invite(&self) -> String {
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::DiscardHeldInvite { responder: resp_tx })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    pub(crate) async fn open_tile_record(&self, destination: crate::tile_view::RecordDestination) {
        if let Some(tx) = &self.inner.tx {
            let _ = tx
                .send(SupervisorCommand::OpenTileRecord(destination))
                .await;
        }
    }

    async fn request_open_journal(&self, path: &str, token: &str) -> String {
        let path = path.to_owned();
        self.open_with(Box::new(move || Some(path)), self.opener(token))
            .await
    }

    // Pair replacement is serialized by the supervisor. Resolve sensitive
    // review links only after earlier pairing commands have completed.
    pub(crate) async fn open_when_current(
        &self,
        destination: Box<dyn FnOnce() -> Option<String> + Send>,
    ) -> String {
        self.open_with(destination, self.opener("")).await
    }

    async fn open_with(
        &self,
        destination: Box<dyn FnOnce() -> Option<String> + Send>,
        opener: Opener,
    ) -> String {
        let Some(ref tx) = self.inner.tx else {
            return self.get_control_state();
        };
        let (resp_tx, resp_rx) = oneshot::channel();
        if tx
            .send(SupervisorCommand::OpenJournal {
                destination,
                opener,
                responder: resp_tx,
            })
            .await
            .is_err()
        {
            return self.get_control_state();
        }
        resp_rx
            .await
            .unwrap_or_else(|_| self.fallback_unavailable())
    }

    fn fallback_unavailable(&self) -> String {
        "{\"v\":1,\"durable\":\"unavailable\",\"owner\":\"absent\",\"attempt\":null,\"health\":\"not-reported\",\"capture\":\"\",\"settings\":{\"draw_cursor\":true,\"start_paused\":false,\"segment_interval\":300},\"restart_required\":null,\"open_journal\":null,\"fault\":null}".to_string()
    }
}

/// Validate canonical 1-hop in-app journal destinations for sources and import flows.
///
/// Kept separate from untrusted external `solstone://` / `go.solstone.app` validators
/// (`crate::journal_link::valid_path`).
#[must_use]
pub fn valid_sources_or_import_path(path: &str) -> bool {
    if matches!(
        path,
        "/app/sources/" | "/app/sources/#add" | "/app/import/" | "/app/import/?action=drop"
    ) {
        return true;
    }
    if solstone_folder_sync::photo_contract::is_valid_journal_folder_detail_path(path) {
        return true;
    }
    if let Some(slug) = path.strip_prefix("/app/sources/") {
        return valid_catalog_slug(slug);
    }
    if let Some(slug) = path.strip_prefix("/app/import/#guide/") {
        return valid_catalog_slug(slug);
    }
    if let Some(import_id) = path.strip_prefix("/app/import/") {
        return crate::import::valid_import_id(import_id);
    }
    false
}

fn valid_catalog_slug(slug: &str) -> bool {
    let bytes = slug.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    if !matches!(bytes[0], b'a'..=b'z' | b'0'..=b'9') {
        return false;
    }
    bytes
        .iter()
        .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
}

pub fn valid_journal_path(path: &str) -> bool {
    valid_sources_or_import_path(path)
        || crate::journal_link::valid_path(path)
        || crate::notices::valid_notice_history_path(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tempfile::tempdir;

    use crate::config::ConfigPaths;
    use crate::journal_mark::{
        PAIRING_ANSWER_FILENAME, is_pairing_confirmed, read_pairing_answer, sample_credential,
    };
    use crate::observer::{Mode, StateSnapshot};
    use crate::private_file::{DurableWriteFault, DurableWriteStage, NoWriteFault};
    use crate::private_link::{
        CREDENTIALS_FILENAME, LinkFact, LinkFacts, OpenJournalAccess, OpenJournalCapability,
        Pairer, PrivateLinkCapability, PrivateStateError, PrivateStateLock, compute_pairing_id,
        open_journal_fixture,
    };
    use crate::run::SystemClock;
    use crate::sync::{SyncResetHandle, SyncSampler};
    use crate::sync_health::{SyncFacts, SyncHealth};
    use crate::upload::UploadClient;
    use spl_transport::credential::EndpointAddr;

    struct ManualClockInner {
        monotonic_seconds: f64,
        sleepers: Vec<(f64, oneshot::Sender<()>)>,
    }

    #[derive(Clone)]
    pub struct ManualClock {
        inner: Arc<Mutex<ManualClockInner>>,
    }

    impl ManualClock {
        pub fn new() -> Self {
            Self {
                inner: Arc::new(Mutex::new(ManualClockInner {
                    monotonic_seconds: 1000.0,
                    sleepers: Vec::new(),
                })),
            }
        }

        pub fn pending_sleeps(&self) -> usize {
            let mut inner = self.inner.lock().unwrap();
            inner.sleepers.retain(|(_, tx)| !tx.is_closed());
            inner
                .sleepers
                .iter()
                .filter(|(deadline, _)| {
                    *deadline <= inner.monotonic_seconds + PAIR_BOUND.as_secs_f64() + 0.1
                })
                .count()
        }

        pub fn advance(&self, duration: Duration) {
            let mut inner = self.inner.lock().unwrap();
            inner.monotonic_seconds += duration.as_secs_f64();
            let current = inner.monotonic_seconds;
            let mut remaining = Vec::new();
            for (target, tx) in inner.sleepers.drain(..) {
                if target <= current {
                    let _ = tx.send(());
                } else if !tx.is_closed() {
                    remaining.push((target, tx));
                }
            }
            inner.sleepers = remaining;
        }

        pub async fn advance_and_yield(&self, duration: Duration) {
            self.advance(duration);
            tokio::task::yield_now().await;
            tokio::task::yield_now().await;
        }
    }

    impl CeremonyClock for ManualClock {
        fn monotonic_seconds(&self) -> f64 {
            self.inner.lock().unwrap().monotonic_seconds
        }

        fn sleep(
            &self,
            duration: Duration,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
            let target = self.monotonic_seconds() + duration.as_secs_f64();
            self.sleep_until(target)
        }

        fn sleep_until(
            &self,
            deadline_seconds: f64,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
            let mut inner = self.inner.lock().unwrap();
            let current = inner.monotonic_seconds;
            if deadline_seconds <= current {
                return Box::pin(std::future::ready(()));
            }
            let (tx, rx) = oneshot::channel();
            inner.sleepers.push((deadline_seconds, tx));
            Box::pin(async move {
                let _ = rx.await;
            })
        }
    }

    pub struct FakeLocalJournal {
        pub instance: Arc<Mutex<Option<String>>>,
        pub link: Arc<Mutex<Option<String>>>,
        pub authenticated: Arc<AtomicBool>,
        pub reads: Arc<AtomicUsize>,
    }

    impl FakeLocalJournal {
        pub fn absent() -> Self {
            Self {
                instance: Arc::new(Mutex::new(None)),
                link: Arc::new(Mutex::new(Some(
                    crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.to_string(),
                ))),
                authenticated: Arc::new(AtomicBool::new(true)),
                reads: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    impl LocalJournal for FakeLocalJournal {
        fn committed_instance(
            &self,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<String>> + Send + '_>>
        {
            self.reads.fetch_add(1, Ordering::SeqCst);
            let found = self.instance.lock().unwrap().clone();
            Box::pin(async move { found })
        }

        fn mint_link<'a>(
            &'a self,
            _device_label: &'a str,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<String>> + Send + 'a>>
        {
            let link = self.link.lock().unwrap().clone();
            Box::pin(async move { link })
        }

        fn authenticated_as<'a>(
            &'a self,
            _credential: &'a Credential,
            _instance_id: &'a str,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>> {
            let ok = self.authenticated.load(Ordering::SeqCst);
            Box::pin(async move { ok })
        }
    }

    pub struct FakePairer {
        pub result: Arc<Mutex<Option<Credential>>>,
        pub error: Arc<Mutex<Option<PrivateStateError>>>,
        pub calls: Arc<AtomicUsize>,
        pub hang: Arc<AtomicBool>,
    }

    impl FakePairer {
        pub fn new(cred: Credential) -> Self {
            Self {
                result: Arc::new(Mutex::new(Some(cred))),
                error: Arc::new(Mutex::new(None)),
                calls: Arc::new(AtomicUsize::new(0)),
                hang: Arc::new(AtomicBool::new(false)),
            }
        }

        pub fn hanging() -> Self {
            Self {
                result: Arc::new(Mutex::new(None)),
                error: Arc::new(Mutex::new(None)),
                calls: Arc::new(AtomicUsize::new(0)),
                hang: Arc::new(AtomicBool::new(true)),
            }
        }
    }

    impl Pairer for FakePairer {
        fn pair<'a>(
            &'a self,
            _link: &'a str,
            _device_label: &'a str,
            _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<Output = Result<Credential, PrivateStateError>> + Send + 'a,
            >,
        > {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let hang = self.hang.load(Ordering::SeqCst);
            let cred = self.result.lock().unwrap().clone();
            let err = self.error.lock().unwrap().as_ref().map(|e| match e {
                PrivateStateError::PairWindowClosed => PrivateStateError::PairWindowClosed,
                _ => PrivateStateError::PairingFailed,
            });
            Box::pin(async move {
                if hang {
                    std::future::pending::<()>().await;
                }
                if let Some(err) = err {
                    return Err(err);
                }
                cred.ok_or(PrivateStateError::PairingFailed)
            })
        }
    }

    #[allow(dead_code)]
    pub struct FakeOwnerState {
        pub fenced: Arc<AtomicBool>,
        pub shutdown: Arc<AtomicBool>,
        pub shutdown_fails: Arc<AtomicBool>,
        pub credential: Credential,
        pub link_facts: LinkFacts,
    }

    pub struct FakeOwner {
        pub state: Arc<FakeOwnerState>,
        pub open_journal_cap: Option<OpenJournalCapability>,
    }

    impl ManagedOwner for FakeOwner {
        fn fence_writer(&self) {
            self.state.fenced.store(true, Ordering::SeqCst);
        }

        fn install_journal(&self, access: &OpenJournalAccess) {
            if let Some(ref cap) = self.open_journal_cap {
                access.install(cap.clone());
            }
        }

        fn arm(&self, _upload: &UploadClient) {
            self.state.link_facts.publish(LinkFact::ListenerReady);
        }

        fn shutdown(
            self: Box<Self>,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<(), PrivateStateError>> + Send>,
        > {
            self.state.shutdown.store(true, Ordering::SeqCst);
            Box::pin(async move {
                if self.state.shutdown_fails.load(Ordering::SeqCst) {
                    Err(PrivateStateError::ShutdownFailed)
                } else {
                    Ok(())
                }
            })
        }
    }

    #[derive(Clone, Default)]
    pub struct FakeOwnerStarter {
        pub should_fail: Arc<AtomicBool>,
        pub starts: Arc<AtomicUsize>,
        pub recorded_link_facts: Arc<Mutex<Vec<LinkFacts>>>,
        pub states: Arc<Mutex<Vec<Arc<FakeOwnerState>>>>,
        pub open_journal_cap: Arc<Mutex<Option<OpenJournalCapability>>>,
    }

    impl OwnerStarter for FakeOwnerStarter {
        fn start_owner(
            &self,
            _lock: PrivateStateLock,
            credential: &Credential,
            _stream: &str,
            link_facts: LinkFacts,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<Output = Result<Box<dyn ManagedOwner>, PrivateStateError>>
                    + Send,
            >,
        > {
            self.starts.fetch_add(1, Ordering::SeqCst);
            if self.should_fail.load(Ordering::SeqCst) {
                return Box::pin(async move { Err(PrivateStateError::BridgeUnavailable) });
            }
            let state = Arc::new(FakeOwnerState {
                fenced: Arc::new(AtomicBool::new(false)),
                shutdown: Arc::new(AtomicBool::new(false)),
                shutdown_fails: Arc::new(AtomicBool::new(false)),
                credential: credential.clone(),
                link_facts: link_facts.clone(),
            });
            self.states.lock().unwrap().push(Arc::clone(&state));
            self.recorded_link_facts.lock().unwrap().push(link_facts);
            let cap = self.open_journal_cap.lock().unwrap().clone();
            Box::pin(async move {
                Ok(Box::new(FakeOwner {
                    state,
                    open_journal_cap: cap,
                }) as Box<dyn ManagedOwner>)
            })
        }
    }

    pub struct FailWriteFault;
    impl DurableWriteFault for FailWriteFault {
        fn before(&self, _stage: DurableWriteStage) -> io::Result<()> {
            Err(io::Error::other("injected durable write fault"))
        }
    }

    fn test_snapshot(mode: Mode, paused: bool) -> StateSnapshot {
        StateSnapshot {
            mode,
            paused,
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

    fn sample_valid_credential(cert_pem: &str) -> Credential {
        sample_credential("01234567-89ab-cdef-0123-456789abcdef", cert_pem)
    }

    fn sample_tls_credential() -> Credential {
        static CACHED: std::sync::OnceLock<Credential> = std::sync::OnceLock::new();
        CACHED
            .get_or_init(|| {
                use rcgen::{
                    BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair,
                    KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
                };
                let ca_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
                let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
                ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
                ca_params.key_usages = vec![
                    KeyUsagePurpose::DigitalSignature,
                    KeyUsagePurpose::KeyCertSign,
                ];
                let ca = ca_params.self_signed(&ca_key).unwrap();
                let client_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
                let mut client_params =
                    CertificateParams::new(vec!["observer.test".into()]).unwrap();
                client_params
                    .extended_key_usages
                    .push(ExtendedKeyUsagePurpose::ClientAuth);
                let client = client_params.signed_by(&client_key, &ca, &ca_key).unwrap();
                let ca_der = ca.der();
                Credential {
                    client_key_pem: client_key.serialize_pem(),
                    client_cert_pem: client.pem(),
                    ca_chain_pem: vec![ca.pem()],
                    ca_fp_prefix: spl_core::ca::sha256(ca_der.as_ref())[..16].to_vec(),
                    instance_id: spl_core::relay_window::jid_from_spki(
                        &spl_core::ca::extract_spki_der(ca_der.as_ref()).unwrap(),
                    )
                    .unwrap(),
                    home_label: "home".into(),
                    endpoints: vec![EndpointAddr {
                        host: "127.0.0.1".into(),
                        port: 7657,
                    }],
                    home_attestation: Some("attestation".into()),
                    local_endpoints: Some(serde_json::json!([{"host":"127.0.0.1","port":7657}])),
                    relay_origin: None,
                    device_token: None,
                    device_token_expires_at: None,
                }
            })
            .clone()
    }

    const TEST_PAIR_LINK: &str = "https://go.solstone.app/p#0G0QY00004EYJ001081G81860W40J2GB1G6GW3X0M6HA7955MTKTHADANEPAVBNF";

    fn relay_pair_link_for(origin: &str) -> String {
        assert!(u8::try_from(origin.len()).is_ok());
        let mut blob = vec![0x06];
        blob.extend_from_slice(&[0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]);
        blob.push(0x01);
        blob.extend_from_slice(&[0xde; 16]);
        blob.push(origin.len() as u8);
        blob.extend_from_slice(origin.as_bytes());
        format!(
            "https://go.solstone.app/p#{}",
            spl_core::crockford::encode(&blob)
        )
    }

    #[allow(dead_code)]
    struct TestHarness {
        local_journal: Arc<FakeLocalJournal>,
        _temp_dir: tempfile::TempDir,
        config_paths: ConfigPaths,
        config_root: PathBuf,
        state_dir: PathBuf,
        _daemon_lock: PrivateStateLock,
        clock: ManualClock,
        pairer: Arc<FakePairer>,
        starter: Arc<FakeOwnerStarter>,
        health: Arc<Mutex<SyncHealth>>,
        snapshot: Arc<Mutex<StateSnapshot>>,
        upload: Arc<UploadClient>,
        sync_reset: SyncResetHandle,
        sync_facts: Arc<Mutex<SyncFacts>>,
        shutdown_notify: Arc<tokio::sync::Notify>,
        open_journal: OpenJournalAccess,
        activity_prefs: Arc<ActivityPrefs>,
        effective_settings: Arc<Mutex<Option<SettingsDocument>>>,
        handler: WindowControlHandler,
        supervisor_task: tokio::task::JoinHandle<Result<(), PrivateStateError>>,
        new_pairings: Arc<AtomicUsize>,
        social_probe_override: Arc<Mutex<Option<crate::private_link::SocialStatusProbe>>>,
    }

    fn count_new_pairings(supervisor: &mut WindowControlSupervisor, count: &Arc<AtomicUsize>) {
        let count = Arc::clone(count);
        supervisor.attach_new_pairing(Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }));
    }

    impl TestHarness {
        async fn new(
            initial_cred: Option<Credential>,
            initial_confirmed: bool,
            pairer: Arc<FakePairer>,
            starter: Arc<FakeOwnerStarter>,
            fault: Arc<dyn DurableWriteFault>,
        ) -> Self {
            Self::seeded(
                initial_cred,
                initial_confirmed,
                pairer,
                starter,
                fault,
                |_| {},
            )
            .await
        }

        async fn seeded(
            initial_cred: Option<Credential>,
            initial_confirmed: bool,
            pairer: Arc<FakePairer>,
            starter: Arc<FakeOwnerStarter>,
            fault: Arc<dyn DurableWriteFault>,
            seed: impl FnOnce(&PrivateStateLock),
        ) -> Self {
            let local_journal = Arc::new(FakeLocalJournal::absent());
            let temp_dir = tempfile::tempdir().unwrap();
            let config_root = temp_dir.path().join("config");
            let state_dir = temp_dir.path().join("state");
            fs::create_dir_all(&config_root).unwrap();
            fs::create_dir_all(&state_dir).unwrap();

            if let Some(ref cred) = initial_cred {
                let _ = crate::private_link::persist_credential_with_fault(
                    &config_root,
                    cred,
                    &NoWriteFault,
                );
                let pairing_id = compute_pairing_id(&cred.client_cert_pem);
                let confirmed_id = if initial_confirmed {
                    pairing_id.as_str()
                } else {
                    ""
                };
                let _ =
                    crate::journal_mark::store_answer(&config_root, confirmed_id, &NoWriteFault);
            }

            let config_paths = ConfigPaths {
                config_dir: Some(config_root.clone()),
                base_dir: Some(temp_dir.path().to_path_buf()),
            };

            let daemon_lock = PrivateStateLock::acquire(&config_root).unwrap();
            seed(&daemon_lock);
            let supervisor_lock = daemon_lock.try_clone().unwrap();

            let clock = ManualClock::new();
            let sync_health = if initial_confirmed {
                SyncHealth {
                    dbus: "connected".into(),
                    ..crate::sync_health::derive_health(&Default::default(), 0.0, 600.0)
                }
            } else {
                crate::sync_health::derive_health(&Default::default(), 0.0, 600.0)
            };
            let health = Arc::new(Mutex::new(sync_health));
            let snapshot = Arc::new(Mutex::new(test_snapshot(Mode::Idle, false)));

            let mut initial_settings = default_settings_doc();
            initial_settings.segment_interval = 77;
            let effective_settings = Arc::new(Mutex::new(Some(initial_settings)));
            let activity_prefs = Arc::new(ActivityPrefs::new(&crate::config::Config::default()));

            let config = crate::config::resolve_config_paths(&config_paths);
            let upload = Arc::new(UploadClient::new(
                &config,
                None::<PrivateLinkCapability>,
                Arc::new(SystemClock::new()),
            ));
            let sync_facts = Arc::new(Mutex::new(SyncFacts::default()));
            let sync_reset = SyncResetHandle::new_for_test(
                Arc::clone(&sync_facts),
                upload.link_facts(),
                state_dir.clone(),
            );
            let shutdown_notify = Arc::new(tokio::sync::Notify::new());
            let open_journal = OpenJournalAccess::default();

            let (mut supervisor, handler) = WindowControlSupervisor::new(
                supervisor_lock,
                Arc::clone(&upload),
                config_paths.clone(),
                "test-stream".into(),
                true,
                open_journal.clone(),
                Arc::clone(&shutdown_notify),
                None,
                sync_reset.clone(),
                Arc::new(clock.clone()),
                "test-device".into(),
                Arc::clone(&starter) as Arc<dyn OwnerStarter>,
                Arc::clone(&pairer) as Arc<dyn Pairer>,
                fault,
                Arc::clone(&health),
                Arc::clone(&snapshot),
                Arc::clone(&effective_settings),
                None,
                Some(Arc::clone(&activity_prefs)),
                Arc::new(Mutex::new(None)),
                Arc::clone(&local_journal) as Arc<dyn LocalJournal>,
            );

            let new_pairings = Arc::new(AtomicUsize::new(0));
            count_new_pairings(&mut supervisor, &new_pairings);
            let social_probe_override = Arc::new(Mutex::new(None));
            supervisor.set_social_probe_override(Arc::clone(&social_probe_override));
            let supervisor_task = tokio::spawn(supervisor.run());
            tokio::task::yield_now().await;

            Self {
                local_journal,
                _temp_dir: temp_dir,
                config_paths,
                config_root,
                state_dir,
                _daemon_lock: daemon_lock,
                clock,
                pairer,
                starter,
                health,
                snapshot,
                upload,
                sync_reset,
                sync_facts,
                shutdown_notify,
                open_journal,
                activity_prefs,
                effective_settings,
                handler,
                supervisor_task,
                new_pairings,
                social_probe_override,
            }
        }

        fn check_durable_state_on_root(&self) -> String {
            durable_state_on_disk(&self.config_root)
        }

        async fn restart(&mut self) {
            self.shutdown_notify.notify_one();
            (&mut self.supervisor_task).await.unwrap().unwrap();
            let config = crate::config::resolve_config_paths(&self.config_paths);
            self.upload = Arc::new(UploadClient::new(
                &config,
                None::<PrivateLinkCapability>,
                Arc::new(SystemClock::new()),
            ));
            self.sync_facts = Arc::new(Mutex::new(SyncFacts::default()));
            self.sync_reset = SyncResetHandle::new_for_test(
                self.sync_facts.clone(),
                self.upload.link_facts(),
                self.state_dir.clone(),
            );
            self.open_journal = OpenJournalAccess::default();
            self.shutdown_notify = Arc::new(tokio::sync::Notify::new());
            let (mut supervisor, handler) = WindowControlSupervisor::new(
                self._daemon_lock.try_clone().unwrap(),
                self.upload.clone(),
                self.config_paths.clone(),
                "test-stream".into(),
                true,
                self.open_journal.clone(),
                self.shutdown_notify.clone(),
                None,
                self.sync_reset.clone(),
                Arc::new(self.clock.clone()),
                "test-device".into(),
                self.starter.clone(),
                self.pairer.clone(),
                Arc::new(NoWriteFault),
                self.health.clone(),
                self.snapshot.clone(),
                Arc::clone(&self.effective_settings),
                None,
                Some(Arc::clone(&self.activity_prefs)),
                Arc::new(Mutex::new(None)),
                Arc::clone(&self.local_journal) as Arc<dyn LocalJournal>,
            );
            count_new_pairings(&mut supervisor, &self.new_pairings);
            supervisor.set_social_probe_override(Arc::clone(&self.social_probe_override));
            self.handler = handler;
            self.supervisor_task = tokio::spawn(supervisor.run());
            // Go through the real command channel after startup has reconstructed disk state.
            self.handler.open_journal().await;
        }

        async fn shutdown(self) {
            self.shutdown_notify.notify_one();
            let _ = self.supervisor_task.await;
        }
    }

    #[tokio::test]
    async fn malformed_https_06_keeps_the_pending_window_registration() {
        let h = TestHarness::new(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("pending"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
        )
        .await;
        let first = h.handler.begin_pairing(TEST_PAIR_LINK.to_owned()).await;
        let pending = decode_control_str(&first).unwrap().attempt.unwrap();
        assert_eq!(pending.state, "pending");
        let fragment =
            crate::private_link::tests::relay_pair_link_for("https://relay.invalid/path");
        let reply = h
            .handler
            .begin_pairing(format!("https://go.solstone.app/p#{fragment}"))
            .await;
        let state = decode_control_str(&reply).unwrap();
        assert_eq!(state.fault.as_deref(), Some("malformed-link"));
        assert_eq!(state.attempt, Some(pending));
        assert_eq!(h.pairer.calls.load(Ordering::SeqCst), 1);
        h.shutdown().await;
    }

    #[tokio::test]
    async fn non_https_06_window_refuses_without_dial_fallback_or_replacement() {
        let fragment = crate::private_link::tests::relay_pair_link_for("http://127.0.0.1:9090");
        let link = format!("https://go.solstone.app/p#{fragment}");
        for confirmed in [false, true] {
            let h = TestHarness::new(
                confirmed.then(|| sample_valid_credential("before")),
                confirmed,
                Arc::new(FakePairer::new(sample_valid_credential("other"))),
                Arc::new(FakeOwnerStarter::default()),
                Arc::new(NoWriteFault),
            )
            .await;
            let path = h.config_root.join(CREDENTIALS_FILENAME);
            let before = fs::read(&path).ok();
            let association = h.upload.capture_association();
            let result = h.handler.begin_pairing(link.clone()).await;
            let state = decode_control_str(&result).unwrap();
            assert_eq!(state.fault.as_deref(), Some("insecure-relay"));
            assert_eq!(
                state.durable,
                if confirmed { "confirmed" } else { "unpaired" }
            );
            assert!(state.attempt.is_none());
            #[cfg(feature = "spl2")]
            if !confirmed {
                let reply = h
                    .handler
                    .verified_pairing(
                        "link".into(),
                        format!("solstone://pair#{fragment}"),
                        String::new(),
                    )
                    .await;
                let state = decode_control_str(&reply).unwrap();
                assert_eq!(state.fault.as_deref(), Some("insecure-relay"));
                assert_eq!(state.durable, "unpaired");
            }
            assert_eq!(h.pairer.calls.load(Ordering::SeqCst), 0);
            assert_eq!(fs::read(path).ok(), before);
            assert!(h.upload.association_is_current(&association));
            h.shutdown().await;
        }
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_question_survives_restart_but_answers_do_not() {
        for local in [false, true] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let mut h = TestHarness::seeded(
                None,
                false,
                Arc::new(FakePairer::new(sample_valid_credential("other"))),
                Arc::new(FakeOwnerStarter::default()),
                Arc::new(NoWriteFault),
                |lock| {
                    crate::private_link::persistent::pending_fixture(
                        lock,
                        local,
                        listener.local_addr().unwrap().port(),
                    )
                },
            )
            .await;
            let before = decode_control_str(&h.handler.get_control_state()).unwrap();
            assert!(before.pending_mark.is_some());
            let old = before.attempt.unwrap();
            assert_eq!(old.id.starts_with("spl2-local-"), local);
            h.restart().await;
            let current = decode_control_str(&h.handler.get_control_state()).unwrap();
            assert_eq!(current.pending_mark, before.pending_mark);
            let shown = current.attempt.unwrap();
            assert_eq!(shown.state, "pending");
            assert_ne!(shown.id, old.id);
            assert_eq!(shown.pairing_id, old.pairing_id);
            let saved = fs::read(h.config_root.join(CREDENTIALS_FILENAME)).unwrap();
            h.handler
                .verified_pairing("yes".into(), old.id, old.pairing_id)
                .await;
            h.handler
                .verified_pairing("yes".into(), shown.id.clone(), "other".into())
                .await;
            h.handler
                .answer_pairing(shown.id.clone(), shown.pairing_id.clone(), true)
                .await;
            h.handler
                .verified_pairing("retry".into(), shown.id.clone(), shown.pairing_id.clone())
                .await;
            assert!(saved == fs::read(h.config_root.join(CREDENTIALS_FILENAME)).unwrap());
            let reply = h
                .handler
                .verified_pairing("no".into(), shown.id.clone(), shown.pairing_id.clone())
                .await;
            let after = decode_control_str(&reply).unwrap();
            assert_eq!(after.durable, "unpaired");
            assert_eq!(after.fault.as_deref(), Some("mark-mismatch"));
            h.handler
                .verified_pairing("yes".into(), shown.id, shown.pairing_id)
                .await;
            assert_eq!(
                listener.accept().unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            assert!(!h.upload.has_capability());
            h.shutdown().await;
        }
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_failed_first_request_retries_proof_only() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut h = TestHarness::seeded(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
            |lock| crate::private_link::persistent::pending_fixture(lock, true, port),
        )
        .await;
        listener.set_nonblocking(true).unwrap();
        let listener = tokio::net::TcpListener::from_std(listener).unwrap();
        let held = decode_control_str(&h.handler.get_control_state())
            .unwrap()
            .attempt
            .unwrap();
        let (doc, ()) = tokio::join!(
            h.handler
                .verified_pairing("yes".into(), held.id, held.pairing_id.clone()),
            crate::private_link::persistent::expect_proof(&listener)
        );
        let approved = decode_control_str(&doc).unwrap().attempt.unwrap();
        assert_eq!(approved.state, "approved");
        h.restart().await;
        let next = decode_control_str(&h.handler.get_control_state())
            .unwrap()
            .attempt
            .unwrap();
        assert_eq!(next.state, "approved");
        let (retry, ()) = tokio::join!(
            h.handler
                .verified_pairing("retry".into(), next.id, next.pairing_id),
            crate::private_link::persistent::expect_proof(&listener)
        );
        let latest = decode_control_str(&retry).unwrap().attempt.unwrap();
        assert_eq!(latest.pairing_id, held.pairing_id);
        assert_eq!(latest.state, "approved");
        assert!(!h.upload.has_capability());
        assert_eq!(h.pairer.calls.load(Ordering::SeqCst), 0);
        let result = h
            .handler
            .verified_pairing("abandon".into(), latest.id, latest.pairing_id)
            .await;
        assert_eq!(decode_control_str(&result).unwrap().durable, "unpaired");
        h.shutdown().await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_supervisor_keeps_legacy_pairing_and_writes_out() {
        use spl_transport::journal_bridge::CarrierOpener;
        for confirmed in [false, true] {
            let pairer = Arc::new(FakePairer::new(sample_valid_credential("other")));
            let starter = Arc::new(FakeOwnerStarter::default());
            let harness = TestHarness::seeded(
                None,
                false,
                pairer.clone(),
                starter.clone(),
                Arc::new(NoWriteFault),
                |lock| crate::private_link::persistent::fixture(lock, confirmed),
            )
            .await;
            let path = harness.config_root.join(CREDENTIALS_FILENAME);
            let saved = fs::read(&path).unwrap();
            let state = harness
                .handler
                .begin_pairing(TEST_PAIR_LINK.to_owned())
                .await;
            let model = decode_control_str(&state).unwrap();
            assert_eq!(model.durable, if confirmed { "confirmed" } else { "held" });
            assert_eq!(pairer.calls.load(Ordering::SeqCst), 0);
            assert_eq!(starter.starts.load(Ordering::SeqCst), 0);
            assert!(!harness.config_root.join(PAIRING_ANSWER_FILENAME).exists());
            assert_eq!(harness.upload.has_capability(), confirmed);
            if confirmed {
                let cap = harness.upload.capability().unwrap();
                let writer = cap.writer();
                let view = writer.current_credential();
                assert!(
                    view.client_key_pem.is_empty()
                        && view.device_token.is_none()
                        && view.endpoints.is_empty()
                );
                assert_eq!(
                    writer.pairing_id(),
                    compute_pairing_id(&view.client_cert_pem)
                );
                assert_eq!(writer.identity_key(), journal_identity_key(&view));
                assert_eq!(
                    crate::private_link::current_identity_and_pairing_from_config(
                        &harness.config_root
                    ),
                    (
                        Some(journal_identity_key(&view)),
                        Some(compute_pairing_id(&view.client_cert_pem))
                    )
                );
                writer.create_token_hook()("unused", 99);
                assert!(fs::read(&path).unwrap() == saved);
                assert!(cap.opener().cloned_lan_transport().is_none());
                let capture = harness.upload.capture_association();
                assert!(!harness.upload.record_terminal_revocation(
                    &capture,
                    &crate::private_link::LinkOutcome::Forbidden
                ));
                assert!(!harness.upload.is_revoked());
                harness
                    .clock
                    .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
                    .await;
                harness
                    .handler
                    .begin_pairing(TEST_PAIR_LINK.to_owned())
                    .await;
                assert!(harness.upload.association_is_current(&capture));
                fs::write(&path, b"damaged").unwrap();
                assert_eq!(
                    crate::private_link::current_identity_and_pairing_from_config(
                        &harness.config_root
                    ),
                    (None, None)
                );
                for _ in 0..3 {
                    harness
                        .clock
                        .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL / 3)
                        .await;
                    harness
                        .handler
                        .begin_pairing(TEST_PAIR_LINK.to_owned())
                        .await;
                }
                assert!(!harness.upload.has_capability());
                assert_eq!(
                    decode_control_str(&harness.handler.get_control_state())
                        .unwrap()
                        .durable,
                    "unavailable"
                );
                assert!(cap.opener().dial_carrier().await.is_err());
                assert!(fs::read(&path).unwrap() == b"damaged");
                let root = harness.config_root.clone();
                harness.shutdown_notify.notify_one();
                harness.supervisor_task.await.unwrap().unwrap();
                drop(harness._daemon_lock);
                assert!(PrivateStateLock::acquire(&root).is_ok());
            } else {
                assert!(fs::read(&path).unwrap() == saved);
                harness.shutdown().await;
            }
        }
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_removal_shutdown_failure_requires_restart() {
        let h = TestHarness::new(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
        )
        .await;
        h.handler.inner.phase.lock().unwrap().verified_removal(true);
        let doc = decode_control_str(&h.handler.get_control_state()).unwrap();
        assert_eq!(doc.durable, "unavailable");
        assert_eq!(doc.owner, "failed");
        assert_eq!(doc.fault.as_deref(), Some("owner-stop-failed"));
        h.shutdown().await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_durable_state_and_damaged_startup_report_unavailable() {
        use crate::private_link::persistent;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let lock = PrivateStateLock::acquire(root).unwrap();
        let cred_path = root.join(CREDENTIALS_FILENAME);
        persistent::fixture(&lock, false);
        assert_eq!(durable_state_on_disk(root), "held");
        fs::remove_file(&cred_path).unwrap();
        persistent::fixture(&lock, true);
        assert_eq!(durable_state_on_disk(root), "confirmed");
        let vacant_body = b"\"Vacant\"";
        let vacant_sum = serde_json::to_string(&spl_core::ca::sha256(vacant_body)).unwrap();
        fs::write(
            &cred_path,
            format!(r#"{{"spl2":"Vacant","checksum":{vacant_sum}}}"#),
        )
        .unwrap();
        assert_eq!(durable_state_on_disk(root), "unpaired");
        fs::write(&cred_path, br#"{"spl2":"Vacant","checksum":[0]}"#).unwrap();
        fs::write(root.join(PAIRING_ANSWER_FILENAME), r#"{"confirmed":""}"#).unwrap();
        assert_eq!(durable_state_on_disk(root), "unavailable");
        drop(lock);

        let harness = TestHarness::seeded(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
            |lock| {
                fs::write(
                    lock.root().join(CREDENTIALS_FILENAME),
                    br#"{"spl2":"Vacant","checksum":[0]}"#,
                )
                .unwrap();
            },
        )
        .await;
        assert_eq!(
            decode_control_str(&harness.handler.get_control_state())
                .unwrap()
                .durable,
            "unavailable"
        );
        harness.shutdown().await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_disconnect_retires_only_the_displayed_owner() {
        use crate::private_link::persistent;
        let mut h = TestHarness::seeded(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
            |lock| persistent::fixture(lock, true),
        )
        .await;
        let shown = decode_control_str(&h.handler.get_control_state()).unwrap();
        let old = shown.disconnect_id.unwrap();
        let captured = h.upload.capture_association();
        let disconnect = |id| {
            h.handler
                .verified_pairing("disconnect".into(), String::new(), id)
        };
        disconnect("stale".into()).await;
        assert!(h.upload.association_is_current(&captured));
        assert!(h.upload.has_capability());
        assert!(crate::journal_origin::active_store_id_for_test(&h.config_root).is_some());
        let result = decode_control_str(&disconnect(old).await).unwrap();
        assert_eq!(
            (result.durable.as_str(), result.owner.as_str()),
            ("unpaired", "absent")
        );
        assert!(result.disconnect_id.is_none() && result.confirmed_mark.is_none());
        assert!(matches!(
            persistent::inspect(&h._daemon_lock),
            Ok(persistent::Startup::Vacant)
        ));
        assert!(crate::journal_origin::active_store_id_for_test(&h.config_root).is_none());
        assert!(!h.upload.has_capability() && !h.upload.is_revoked());
        assert!(!h.upload.association_is_current(&captured));
        expect_new_invitation(&h).await;
        h.restart().await;
        assert_eq!(
            decode_control_str(&h.handler.get_control_state())
                .unwrap()
                .durable,
            "unpaired"
        );
        h.shutdown().await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_disconnect_accepts_legacy_link_immediately_and_after_restart() {
        use crate::private_link::persistent;
        for restart in [false, true] {
            let mut h = TestHarness::seeded(
                None,
                false,
                Arc::new(FakePairer::new(sample_valid_credential("other"))),
                Arc::new(FakeOwnerStarter::default()),
                Arc::new(NoWriteFault),
                |lock| persistent::fixture(lock, true),
            )
            .await;
            let shown = decode_control_str(&h.handler.get_control_state()).unwrap();
            h.handler
                .verified_pairing(
                    "disconnect".into(),
                    String::new(),
                    shown.disconnect_id.unwrap(),
                )
                .await;
            if restart {
                h.restart().await;
            }
            let begin = h
                .handler
                .verified_pairing("link".into(), TEST_PAIR_LINK.to_owned(), String::new())
                .await;
            let pending = decode_control_str(&begin).unwrap();
            assert_eq!(pending.view, SessionView::Pending);
            let attempt = pending.attempt.unwrap();
            assert!(attempt.mark.is_some());
            assert!(matches!(
                persistent::inspect(&h._daemon_lock),
                Ok(persistent::Startup::Vacant)
            ));
            let answer = h
                .handler
                .answer_pairing(attempt.id, attempt.pairing_id, true)
                .await;
            assert_eq!(decode_control_str(&answer).unwrap().owner, "running");
            assert!(matches!(
                persistent::inspect(&h._daemon_lock),
                Ok(persistent::Startup::Legacy)
            ));
            h.restart().await;
            let reopened = decode_control_str(&h.handler.get_control_state()).unwrap();
            assert_eq!(reopened.durable, "confirmed");
            assert_eq!(reopened.owner, "running");
            assert!(reopened.disconnect_id.is_none());
            h.shutdown().await;
        }
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_disconnect_cannot_report_success_after_storage_loss() {
        use crate::private_link::persistent;
        let h = TestHarness::seeded(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
            |lock| persistent::fixture(lock, true),
        )
        .await;
        let shown = decode_control_str(&h.handler.get_control_state()).unwrap();
        fs::write(h.config_root.join(CREDENTIALS_FILENAME), b"damaged").unwrap();
        let reply = h
            .handler
            .verified_pairing(
                "disconnect".into(),
                String::new(),
                shown.disconnect_id.unwrap(),
            )
            .await;
        let result = decode_control_str(&reply).unwrap();
        assert_eq!(result.durable, "unavailable");
        assert_eq!(result.fault.as_deref(), Some("disconnect-failed"));
        assert!(!h.upload.has_capability());
        h.shutdown().await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_revocation_clears_control_state_and_keeps_terminal_health() {
        use crate::private_link::persistent;
        let harness = TestHarness::seeded(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
            |lock| persistent::fixture(lock, true),
        )
        .await;
        persistent::revoke_fixture(&harness.upload.capability().unwrap().opener());
        for _ in 0..2 {
            let state = harness
                .handler
                .begin_pairing(TEST_PAIR_LINK.to_owned())
                .await;
            let model = decode_control_str(&state).unwrap();
            assert_eq!(model.durable, "unpaired");
            assert_eq!(model.owner, "absent");
            assert_eq!(model.fault.as_deref(), Some("pairing-ended"));
            assert!(harness.upload.is_revoked());
            let saved = harness
                .handler
                .write_setting("segment_interval".into(), "60".into())
                .await;
            assert_eq!(
                decode_control_str(&saved).unwrap().fault.as_deref(),
                Some("pairing-ended")
            );
            harness
                .clock
                .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
                .await;
        }
        expect_new_invitation(&harness).await;
        assert!(harness.upload.is_revoked());
        harness.shutdown().await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    async fn expect_new_invitation(harness: &TestHarness) {
        use spl_core::pairlink::v2::{Route, encode};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fragment = encode(
            &Route::Direct {
                addresses: vec![std::net::Ipv4Addr::LOCALHOST],
                port: listener.local_addr().unwrap().port(),
            },
            [1; 16],
            &[2; 32],
        )
        .unwrap();
        let link = format!("https://go.solstone.app/p#{}", fragment.expose());
        let (reply, ()) = tokio::join!(
            harness
                .handler
                .verified_pairing("link".into(), link, String::new()),
            async {
                let _connection = tokio::time::timeout(Duration::from_secs(3), listener.accept())
                    .await
                    .unwrap()
                    .unwrap();
            }
        );
        assert_eq!(
            decode_control_str(&reply).unwrap().fault.as_deref(),
            Some("pair-failed")
        );
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_damage_keeps_the_supervisor_responsive_and_writers_out() {
        for bytes in [
            br#"{"spl2":"#.as_slice(),
            br#"{"spl2":"Vacant","checksum":[0]}"#,
        ] {
            let pairer = Arc::new(FakePairer::new(sample_valid_credential("next")));
            let h = TestHarness::seeded(
                None,
                false,
                pairer.clone(),
                Arc::new(FakeOwnerStarter::default()),
                Arc::new(NoWriteFault),
                |lock| {
                    crate::private_link::persistent::fixture(lock, true);
                    fs::write(lock.root().join(CREDENTIALS_FILENAME), bytes).unwrap();
                },
            )
            .await;
            let state = h.handler.begin_pairing(TEST_PAIR_LINK.to_owned()).await;
            assert_eq!(decode_control_str(&state).unwrap().owner, "failed");
            assert!(!h.supervisor_task.is_finished());
            assert!(h.upload.link_facts().snapshot().private_state_invalid);
            assert!(!h.upload.has_capability());
            assert_eq!(pairer.calls.load(Ordering::SeqCst), 0);
            assert_eq!(
                fs::read(h.config_root.join(CREDENTIALS_FILENAME)).unwrap(),
                bytes
            );
            h.shutdown().await;
        }
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_startup_and_recheck_reconcile_journal_origin() {
        use crate::private_link::persistent;
        use std::os::unix::fs::PermissionsExt;

        let write_vacant = |root: &std::path::Path| {
            let body = b"\"Vacant\"";
            let sum = serde_json::to_string(&spl_core::ca::sha256(body)).unwrap();
            let path = root.join(CREDENTIALS_FILENAME);
            fs::write(&path, format!(r#"{{"spl2":"Vacant","checksum":{sum}}}"#)).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        };

        // 1. Vacant keyed slot clears stale origin on startup.
        let mut stale_vacant_dir = None;
        let h_vacant = TestHarness::seeded(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
            |lock| {
                write_vacant(lock.root());
                let prepared =
                    crate::journal_origin::prepare_for_pairing(lock.root(), "stale", "stale:01")
                        .unwrap();
                stale_vacant_dir = Some(prepared.data_dir);
            },
        )
        .await;
        h_vacant.handler.recheck_terminal().await;
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&h_vacant.config_root),
            None
        );
        assert!(!stale_vacant_dir.unwrap().exists());
        assert_eq!(
            decode_control_str(&h_vacant.handler.get_control_state())
                .unwrap()
                .durable,
            "unpaired"
        );
        h_vacant.shutdown().await;

        // 2. Held keyed slot clears stale origin on startup while keeping the attempt active.
        let mut stale_held_dir = None;
        let h_held = TestHarness::seeded(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
            |lock| {
                persistent::pending_fixture(lock, false, 64321);
                let prepared =
                    crate::journal_origin::prepare_for_pairing(lock.root(), "stale", "stale:02")
                        .unwrap();
                stale_held_dir = Some(prepared.data_dir);
            },
        )
        .await;
        h_held.handler.recheck_terminal().await;
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&h_held.config_root),
            None
        );
        assert!(!stale_held_dir.unwrap().exists());
        assert_eq!(
            decode_control_str(&h_held.handler.get_control_state())
                .unwrap()
                .durable,
            "held"
        );
        h_held.shutdown().await;

        // 3. Damaged keyed slot preserves active origin and drains orphans on startup.
        let mut damaged_active = None;
        let mut damaged_orphan = None;
        let h_damaged = TestHarness::seeded(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
            |lock| {
                let path = lock.root().join(CREDENTIALS_FILENAME);
                fs::write(&path, br#"{"spl2":"Vacant","checksum":[0]}"#).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
                let active =
                    crate::journal_origin::prepare_for_pairing(lock.root(), "live", "live:01")
                        .unwrap();
                let orphan = lock
                    .root()
                    .join(crate::journal_origin::VIEWER_STORAGE_DIRNAME)
                    .join("cccccccccccccccccccccccccccccccc");
                fs::create_dir(&orphan).unwrap();
                damaged_active = Some((active.store_id, active.data_dir));
                damaged_orphan = Some(orphan);
            },
        )
        .await;
        h_damaged.handler.recheck_terminal().await;
        let (active_id, active_data_dir) = damaged_active.unwrap();
        assert!(!damaged_orphan.unwrap().exists());
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&h_damaged.config_root),
            Some(active_id)
        );
        assert!(active_data_dir.exists());
        assert_eq!(
            decode_control_str(&h_damaged.handler.get_control_state())
                .unwrap()
                .durable,
            "unavailable"
        );
        h_damaged.shutdown().await;

        // 4. Tampered confirmed slot on runtime recheck closes retained journal, clears snapshot,
        //    drains orphans, and preserves active origin.
        let h_recheck = TestHarness::seeded(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
            |lock| persistent::fixture(lock, true),
        )
        .await;
        h_recheck.handler.recheck_terminal().await;
        let active_id = crate::journal_origin::active_store_id_for_test(&h_recheck.config_root)
            .expect("confirmed keyed startup prepares active origin");
        let active_store_dir = h_recheck
            .config_root
            .join(crate::journal_origin::VIEWER_STORAGE_DIRNAME)
            .join(&active_id);
        assert!(active_store_dir.exists());
        let (_target, cap) = open_journal_fixture("https://journal.example");
        h_recheck.open_journal.install(cap);
        assert!(h_recheck.open_journal.available());
        let orphan = h_recheck
            .config_root
            .join(crate::journal_origin::VIEWER_STORAGE_DIRNAME)
            .join("dddddddddddddddddddddddddddddddd");
        fs::create_dir(&orphan).unwrap();
        let cred_path = h_recheck.config_root.join(CREDENTIALS_FILENAME);
        fs::write(&cred_path, br#"{"spl2":"Vacant","checksum":[0]}"#).unwrap();
        fs::set_permissions(&cred_path, fs::Permissions::from_mode(0o600)).unwrap();
        h_recheck
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        h_recheck.handler.recheck_terminal().await;
        assert!(!h_recheck.open_journal.available());
        assert!(h_recheck.open_journal.snapshot().is_err());
        assert!(!orphan.exists());
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&h_recheck.config_root),
            Some(active_id)
        );
        assert!(active_store_dir.exists());
        assert_eq!(
            decode_control_str(&h_recheck.handler.get_control_state())
                .unwrap()
                .durable,
            "unavailable"
        );
        h_recheck.shutdown().await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_gui_rejects_double_envelope_pairing_links() {
        use spl_core::pairlink::v2::{Route, encode};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let fragment = encode(
            &Route::Direct {
                addresses: vec![std::net::Ipv4Addr::LOCALHOST],
                port: listener.local_addr().unwrap().port(),
            },
            [5; 16],
            &[6; 32],
        )
        .unwrap();
        let h = TestHarness::new(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("other"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
        )
        .await;
        for link in [
            format!(
                "solstone://pair#https://go.solstone.app/p#{}",
                fragment.expose()
            ),
            format!(
                "https://go.solstone.app/p#https://go.solstone.app/p#{}",
                fragment.expose()
            ),
        ] {
            let reply = h
                .handler
                .verified_pairing("link".into(), link, String::new())
                .await;
            let model = decode_control_str(&reply).unwrap();
            assert_eq!(model.durable, "unpaired");
            assert_eq!(model.fault.as_deref(), Some("malformed-link"));
        }
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        h.shutdown().await;
    }

    #[tokio::test]
    async fn unpaired_begin_shows_mark_and_yes_confirms() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness =
            TestHarness::new(None, false, pairer, starter.clone(), Arc::new(NoWriteFault)).await;

        let initial_doc = harness.handler.get_control_state();
        let initial_model = decode_control_str(&initial_doc).unwrap();
        assert_eq!(initial_model.view, SessionView::Unpaired);
        assert_eq!(initial_model.durable, "unpaired");
        assert_eq!(initial_model.owner, "absent");
        assert!(initial_model.attempt.is_none());

        let begin_doc = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let begin_model = decode_control_str(&begin_doc).unwrap();
        assert_eq!(begin_model.view, SessionView::Pending);
        let attempt = begin_model.attempt.expect("attempt should be present");
        assert_eq!(attempt.state, "pending");
        assert!(attempt.mark.is_some());
        assert_eq!(
            attempt.pairing_id,
            compute_pairing_id(&cred.client_cert_pem)
        );

        assert!(!harness.config_root.join(CREDENTIALS_FILENAME).exists());
        assert!(!is_pairing_confirmed(
            &harness.config_root,
            &attempt.pairing_id
        ));
        assert_eq!(
            read_pairing_answer(&harness.config_root)
                .unwrap()
                .unwrap()
                .confirmed,
            ""
        );
        assert_eq!(starter.starts.load(Ordering::SeqCst), 0);

        harness.health.lock().unwrap().dbus = "connected".into();

        let answer_doc = harness
            .handler
            .answer_pairing(attempt.id, attempt.pairing_id, true)
            .await;
        let answer_model = decode_control_str(&answer_doc).unwrap();
        assert_eq!(answer_model.view, SessionView::Confirmed);
        assert_eq!(answer_model.durable, "confirmed");
        assert_eq!(answer_model.owner, "running");
        assert_eq!(answer_model.health, "listener-ready");
        assert!(answer_model.attempt.is_none());

        assert!(harness.config_root.join(CREDENTIALS_FILENAME).exists());
        assert!(harness.config_root.join(PAIRING_ANSWER_FILENAME).exists());
        assert_eq!(starter.starts.load(Ordering::SeqCst), 1);
        assert_eq!(starter.recorded_link_facts.lock().unwrap().len(), 1);

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn a_pairing_confirmed_here_starts_sources_again_and_a_relaunch_does_not() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let mut harness =
            TestHarness::new(None, false, pairer, starter.clone(), Arc::new(NoWriteFault)).await;

        let begin = harness.handler.begin_pairing(TEST_PAIR_LINK.into()).await;
        let att = decode_control_str(&begin).unwrap().attempt.unwrap();
        assert_eq!(
            harness.new_pairings.load(Ordering::SeqCst),
            0,
            "not before yes"
        );
        let answer = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;
        assert_eq!(decode_control_str(&answer).unwrap().durable, "confirmed");
        assert_eq!(harness.new_pairings.load(Ordering::SeqCst), 1);

        harness.restart().await;
        assert_eq!(starter.starts.load(Ordering::SeqCst), 2, "running again");
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        harness.handler.open_journal().await;
        assert_eq!(
            harness.new_pairings.load(Ordering::SeqCst),
            1,
            "a relaunch is not a new pairing"
        );
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn a_mark_answered_no_starts_nothing_again() {
        let pairer = Arc::new(FakePairer::new(sample_valid_credential("cert-pem-bytes")));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
        let begin = harness.handler.begin_pairing(TEST_PAIR_LINK.into()).await;
        let att = decode_control_str(&begin).unwrap().attempt.unwrap();
        harness
            .handler
            .answer_pairing(att.id, att.pairing_id, false)
            .await;
        assert_eq!(harness.new_pairings.load(Ordering::SeqCst), 0);
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn direct_and_relay_admission_behavior() {
        let mut direct_cred = sample_valid_credential("direct-cert");
        direct_cred.endpoints = vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port: 7657,
        }];
        direct_cred.local_endpoints =
            Some(serde_json::json!([{"host": "127.0.0.1", "port": 7657}]));

        let pairer = Arc::new(FakePairer::new(direct_cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
        let begin_doc = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let begin_model = decode_control_str(&begin_doc).unwrap();
        let att = begin_model.attempt.unwrap();
        let _ = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;

        let saved = crate::private_link::load_credential(&harness.config_root)
            .unwrap()
            .unwrap();
        assert!(!saved.endpoints.is_empty());
        assert!(saved.local_endpoints.is_some());
        harness.shutdown().await;

        let relay_link = relay_pair_link_for("https://relay.example.com");
        let mut relay_cred = sample_tls_credential();
        relay_cred.relay_origin = Some("https://relay.example.com".into());
        relay_cred.device_token = Some(crate::private_link::tests::test_jwt_for_instance(
            &relay_cred.instance_id,
            i64::MAX / 2,
        ));
        relay_cred.device_token_expires_at = Some(i64::MAX / 2);
        relay_cred.endpoints = vec![EndpointAddr {
            host: "127.0.0.1".into(),
            port: 7657,
        }];
        relay_cred.local_endpoints = Some(serde_json::json!([{"host": "127.0.0.1", "port": 7657}]));

        let pairer = Arc::new(FakePairer::new(relay_cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
        let begin_doc = harness.handler.begin_pairing(relay_link.clone()).await;
        let begin_model = decode_control_str(&begin_doc).unwrap();
        let att = begin_model.attempt.clone().unwrap();
        let _ = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;

        let saved = crate::private_link::load_credential(&harness.config_root)
            .unwrap()
            .unwrap();
        assert!(saved.endpoints.is_empty());
        assert!(saved.local_endpoints.is_none());
        harness.shutdown().await;

        let mut mismatch_cred = sample_tls_credential();
        mismatch_cred.relay_origin = Some("https://other.relay".into());
        let pairer = Arc::new(FakePairer::new(mismatch_cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
        let mismatch_doc = harness.handler.begin_pairing(relay_link).await;
        let mismatch_model = decode_control_str(&mismatch_doc).unwrap();
        assert_eq!(mismatch_model.view, SessionView::Failed);
        assert_eq!(mismatch_model.fault, Some("pair-failed".into()));
        harness.shutdown().await;

        let pairer = Arc::new(FakePairer::new(direct_cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness =
            TestHarness::new(None, false, pairer.clone(), starter, Arc::new(NoWriteFault)).await;
        let malformed_doc = harness
            .handler
            .begin_pairing("not-a-pair-link".into())
            .await;
        let malformed_model = decode_control_str(&malformed_doc).unwrap();
        assert_eq!(malformed_model.view, SessionView::Failed);
        assert_eq!(malformed_model.fault, Some("malformed-link".into()));
        assert_eq!(pairer.calls.load(Ordering::SeqCst), 0);
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn stale_and_duplicate_answers_do_not_confirm() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness =
            TestHarness::new(None, false, pairer, starter.clone(), Arc::new(NoWriteFault)).await;

        let begin_doc = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let begin_model = decode_control_str(&begin_doc).unwrap();
        let att = begin_model.attempt.unwrap();

        let stale_doc = harness
            .handler
            .answer_pairing("wrong_attempt".into(), att.pairing_id.clone(), true)
            .await;
        let stale_model = decode_control_str(&stale_doc).unwrap();
        assert_eq!(stale_model.fault.as_deref(), Some("stale-answer"));
        assert_eq!(stale_model.attempt.as_ref().unwrap().id, att.id);
        assert_eq!(stale_model.attempt.as_ref().unwrap().state, "pending");
        assert_eq!(stale_model.attempt.as_ref().unwrap().mark, att.mark);
        let fresh = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert!(fresh.fault.is_none());
        assert_eq!(fresh.attempt.unwrap().mark, att.mark);
        assert_eq!(starter.starts.load(Ordering::SeqCst), 0);

        let stale_doc2 = harness
            .handler
            .answer_pairing(att.id.clone(), "wrong_pairing".into(), true)
            .await;
        let stale_model2 = decode_control_str(&stale_doc2).unwrap();
        assert_eq!(stale_model2.fault.as_deref(), Some("stale-answer"));
        assert_eq!(stale_model2.attempt.as_ref().unwrap().id, att.id);
        assert_eq!(stale_model2.attempt.as_ref().unwrap().mark, att.mark);
        assert_eq!(starter.starts.load(Ordering::SeqCst), 0);

        let ok_doc = harness
            .handler
            .answer_pairing(att.id.clone(), att.pairing_id.clone(), true)
            .await;
        let ok_model = decode_control_str(&ok_doc).unwrap();
        assert_eq!(ok_model.durable, "confirmed");
        assert_eq!(starter.starts.load(Ordering::SeqCst), 1);

        let dup_doc = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;
        let dup_model = decode_control_str(&dup_doc).unwrap();
        assert!(dup_model.attempt.is_none());
        assert_eq!(dup_model.durable, "confirmed");
        assert_eq!(starter.starts.load(Ordering::SeqCst), 1);

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn reject_cancel_abandon_expiry_leave_files_unchanged() {
        let cred = sample_valid_credential("cert-pem-bytes");

        {
            let pairer = Arc::new(FakePairer::new(cred.clone()));
            let starter = Arc::new(FakeOwnerStarter::default());
            let harness =
                TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
            let b = harness
                .handler
                .begin_pairing(TEST_PAIR_LINK.to_string())
                .await;
            let att = decode_control_str(&b).unwrap().attempt.unwrap();
            let rej = harness
                .handler
                .answer_pairing(att.id, att.pairing_id.clone(), false)
                .await;
            let m = decode_control_str(&rej).unwrap();
            assert_eq!(m.attempt.unwrap().state, "rejected");
            assert!(!harness.config_root.join(CREDENTIALS_FILENAME).exists());
            assert!(!is_pairing_confirmed(&harness.config_root, &att.pairing_id));
            assert_eq!(
                read_pairing_answer(&harness.config_root)
                    .unwrap()
                    .unwrap()
                    .confirmed,
                ""
            );
            harness.shutdown().await;
        }

        {
            let pairer = Arc::new(FakePairer::new(cred.clone()));
            let starter = Arc::new(FakeOwnerStarter::default());
            let harness =
                TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
            let b = harness
                .handler
                .begin_pairing(TEST_PAIR_LINK.to_string())
                .await;
            let att = decode_control_str(&b).unwrap().attempt.unwrap();
            let can = harness.handler.cancel_pairing(att.id).await;
            let m = decode_control_str(&can).unwrap();
            assert_eq!(m.attempt.unwrap().state, "cancelled");
            assert!(!harness.config_root.join(CREDENTIALS_FILENAME).exists());
            assert!(!is_pairing_confirmed(&harness.config_root, &att.pairing_id));
            assert_eq!(
                read_pairing_answer(&harness.config_root)
                    .unwrap()
                    .unwrap()
                    .confirmed,
                ""
            );
            harness.shutdown().await;
        }

        {
            let pairer = Arc::new(FakePairer::new(cred.clone()));
            let starter = Arc::new(FakeOwnerStarter::default());
            let harness =
                TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
            let b = harness
                .handler
                .begin_pairing(TEST_PAIR_LINK.to_string())
                .await;
            let att = decode_control_str(&b).unwrap().attempt.unwrap();
            let ab = harness.handler.abandon_pairing(att.id).await;
            let m = decode_control_str(&ab).unwrap();
            assert_eq!(m.attempt.unwrap().state, "abandoned");
            assert!(!harness.config_root.join(CREDENTIALS_FILENAME).exists());
            assert!(!is_pairing_confirmed(&harness.config_root, &att.pairing_id));
            assert_eq!(
                read_pairing_answer(&harness.config_root)
                    .unwrap()
                    .unwrap()
                    .confirmed,
                ""
            );
            harness.shutdown().await;
        }

        {
            let pairer = Arc::new(FakePairer::new(cred.clone()));
            let starter = Arc::new(FakeOwnerStarter::default());
            let harness =
                TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
            let b = harness
                .handler
                .begin_pairing(TEST_PAIR_LINK.to_string())
                .await;
            let m = decode_control_str(&b).unwrap();
            assert_eq!(m.attempt.as_ref().unwrap().state, "pending");
            let att = m.attempt.unwrap();

            harness.clock.advance_and_yield(CEREMONY_TTL).await;
            let mut expired = false;
            let mut exp_model = None;
            for _ in 0..64 {
                let exp_doc = harness.handler.get_control_state();
                let m = decode_control_str(&exp_doc).unwrap();
                if m.attempt.as_ref().map(|a| a.state.as_str()) == Some("expired") {
                    expired = true;
                    exp_model = Some(m);
                    break;
                }
                tokio::task::yield_now().await;
            }
            assert!(expired, "attempt did not expire in time");
            let exp_model = exp_model.unwrap();
            assert_eq!(exp_model.attempt.unwrap().state, "expired");
            assert!(!harness.config_root.join(CREDENTIALS_FILENAME).exists());
            assert!(!is_pairing_confirmed(&harness.config_root, &att.pairing_id));
            assert_eq!(
                read_pairing_answer(&harness.config_root)
                    .unwrap()
                    .unwrap()
                    .confirmed,
                ""
            );
            harness.shutdown().await;
        }
    }

    #[tokio::test]
    async fn unverifiable_mark_retires_and_does_not_persist() {
        let unparseable_cred = sample_credential("not-a-valid-uuid", "cert-pem");
        let pairer = Arc::new(FakePairer::new(unparseable_cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;

        let begin_doc = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let begin_model = decode_control_str(&begin_doc).unwrap();
        assert_eq!(begin_model.view, SessionView::Failed);
        assert_eq!(begin_model.attempt.unwrap().state, "unverifiable");
        assert_eq!(begin_model.fault, Some("unverifiable".into()));
        assert!(!harness.config_root.join(CREDENTIALS_FILENAME).exists());
        assert_eq!(
            read_pairing_answer(&harness.config_root)
                .unwrap()
                .unwrap()
                .confirmed,
            ""
        );

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn grandfather_behavior_with_pending_candidate_and_legacy() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);

        {
            let temp = tempdir().unwrap();
            let _ = crate::private_link::persist_credential_with_fault(
                temp.path(),
                &cred,
                &NoWriteFault,
            );
            let _ = crate::journal_mark::grandfather_answer_file_with_fault(
                temp.path(),
                Some(&pairing_id),
                &NoWriteFault,
            );
            let ans = crate::journal_mark::read_pairing_answer(temp.path())
                .unwrap()
                .unwrap();
            assert_eq!(ans.confirmed, "");
        }

        {
            let temp = tempdir().unwrap();
            let _ = crate::private_link::persist_credential_with_fault(
                temp.path(),
                &cred,
                &NoWriteFault,
            );
            let _ = crate::journal_mark::grandfather_answer_file_with_fault(
                temp.path(),
                None,
                &NoWriteFault,
            );
            let ans = crate::journal_mark::read_pairing_answer(temp.path())
                .unwrap()
                .unwrap();
            assert_eq!(ans.confirmed, pairing_id);
        }
    }

    #[tokio::test]
    async fn unpaired_commit_fault_and_persistence() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness =
            TestHarness::new(None, false, pairer, starter, Arc::new(FailWriteFault)).await;

        let b = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att = decode_control_str(&b).unwrap().attempt.unwrap();
        let ans = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;
        let m = decode_control_str(&ans).unwrap();

        assert_eq!(m.fault, Some("commit-failed".into()));
        assert_ne!(m.view, SessionView::Confirmed);
        assert_ne!(m.health, "connected");
        assert_eq!(m.durable, "unpaired");

        let check_durable = harness.check_durable_state_on_root();
        assert_eq!(check_durable, "unpaired");

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn stored_id_that_is_not_its_cas_starts_held_with_the_cas_mark() {
        let genuine = sample_tls_credential();
        let ca_jid = genuine.instance_id.clone();
        let mut stored = genuine;
        stored.instance_id = "f30ed159-ef46-8e9c-913f-e49f0fe7d201".into();
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(stored),
            true,
            Arc::new(FakePairer::new(sample_valid_credential("next-cert"))),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        harness.handler.open_journal().await;
        let model = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert_eq!(model.durable, "held");
        assert_eq!(model.view, SessionView::Held);
        assert_eq!(
            model.pending_mark.as_ref().map(|mark| mark.words.clone()),
            spl_core::mark::mark_from_jid(&ca_jid)
                .ok()
                .map(|mark| mark.to_render_spec().words)
        );
        assert_eq!(starter.starts.load(Ordering::SeqCst), 0);
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn stored_pairing_with_no_readable_ca_starts_held_with_no_mark() {
        let mut stored = sample_tls_credential();
        stored.ca_chain_pem = Vec::new();
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(stored),
            true,
            Arc::new(FakePairer::new(sample_valid_credential("next-cert"))),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        harness.handler.open_journal().await;
        let model = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert_eq!(model.durable, "held");
        assert_eq!(model.pending_mark, None);
        assert_eq!(starter.starts.load(Ordering::SeqCst), 0);
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn first_pairing_left_at_the_terminal_reads_held_with_its_mark() {
        let cred = sample_valid_credential("held-cert");
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(cred.clone()),
            false,
            Arc::new(FakePairer::new(sample_valid_credential("next-cert"))),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        harness.handler.open_journal().await;
        let model = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert_eq!(model.durable, "held");
        assert_eq!(model.view, SessionView::Held);
        assert_eq!(model.attempt, None);
        assert_eq!(
            model.pending_mark.as_ref().map(|mark| mark.words.clone()),
            spl_core::mark::mark_from_jid(&cred.instance_id)
                .ok()
                .map(|mark| mark.to_render_spec().words)
        );
        assert_eq!(starter.starts.load(Ordering::SeqCst), 0);

        // `confirm` answering no drops the credential while the app runs.
        fs::remove_file(harness.config_root.join(CREDENTIALS_FILENAME)).unwrap();
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        harness.handler.open_journal().await;
        let model = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert_eq!(model.durable, "unpaired");
        assert_eq!(model.pending_mark, None);
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn cli_confirmation_recovers_interrupted_commit_without_held_health() {
        let cred = sample_valid_credential("held-cert");
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(cred),
            false,
            Arc::new(FakePairer::new(sample_valid_credential("next-cert"))),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        harness.handler.open_journal().await;
        begin_pairing_commit(&harness.config_root, &pairing_id, &NoWriteFault).unwrap();
        {
            let _lock = crate::journal_mark::AnswerLock::acquire(&harness.config_root)
                .await
                .unwrap();
            crate::journal_mark::write_pairing_answer(&harness.config_root, &pairing_id).unwrap();
        }
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        harness.handler.open_journal().await;
        let model = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert_eq!(starter.starts.load(Ordering::SeqCst), 1);
        assert_eq!(model.durable, "confirmed");
        assert_eq!(model.owner, "running");
        assert_eq!(model.health, "listener-ready");
        assert!(!pairing_commit_pending(&harness.config_root));
        assert_eq!(
            harness.new_pairings.load(Ordering::SeqCst),
            1,
            "confirmed at the terminal while the app ran"
        );
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn starting_with_a_confirmed_pairing_is_not_a_new_pairing() {
        let cred = sample_valid_credential("saved-cert");
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(cred),
            true,
            Arc::new(FakePairer::new(sample_valid_credential("next-cert"))),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        harness.handler.open_journal().await;
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        harness.handler.open_journal().await;
        assert_eq!(starter.starts.load(Ordering::SeqCst), 1);
        assert_eq!(harness.new_pairings.load(Ordering::SeqCst), 0);
        harness.shutdown().await;
    }

    struct FinalCommitSyncFault {
        armed: AtomicBool,
        syncs: AtomicUsize,
    }

    impl DurableWriteFault for FinalCommitSyncFault {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            if self.armed.load(Ordering::SeqCst)
                && stage == DurableWriteStage::DirSync
                && self.syncs.fetch_add(1, Ordering::SeqCst) == 3
            {
                return Err(io::Error::other("controlled final commit sync failure"));
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn uncertain_final_commit_cannot_activate_until_restart_settles_it() {
        let starter = Arc::new(FakeOwnerStarter::default());
        let fault = Arc::new(FinalCommitSyncFault {
            armed: AtomicBool::new(false),
            syncs: AtomicUsize::new(0),
        });
        let mut harness = TestHarness::new(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("new-cert"))),
            starter.clone(),
            fault.clone(),
        )
        .await;
        let begin = harness.handler.begin_pairing(TEST_PAIR_LINK.into()).await;
        let att = decode_control_str(&begin).unwrap().attempt.unwrap();
        fault.armed.store(true, Ordering::SeqCst);
        let answer = harness
            .handler
            .answer_pairing(att.id, att.pairing_id.clone(), true)
            .await;
        let model = decode_control_str(&answer).unwrap();
        assert_eq!(model.fault.as_deref(), Some("commit-outcome-unknown"));
        assert_eq!(model.durable, "unavailable");
        assert_eq!(model.attempt.unwrap().state, "outcome-unknown");
        assert_eq!(starter.starts.load(Ordering::SeqCst), 0);
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        harness.handler.open_journal().await;
        assert_eq!(starter.starts.load(Ordering::SeqCst), 0);
        // Both files had persisted after explicit yes; the real surviving filesystem
        // settles the removal uncertainty on a fresh supervisor reconstruction.
        harness.restart().await;
        assert_eq!(starter.starts.load(Ordering::SeqCst), 1);
        assert_eq!(
            decode_control_str(&harness.handler.get_control_state())
                .unwrap()
                .durable,
            "confirmed"
        );
        assert!(is_pairing_confirmed(&harness.config_root, &att.pairing_id));
        harness.shutdown().await;
    }

    struct CommitWriteFault {
        armed: AtomicBool,
        writes: AtomicUsize,
        target: usize,
        stage: DurableWriteStage,
    }

    impl DurableWriteFault for CommitWriteFault {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            if self.armed.load(Ordering::SeqCst) {
                if stage == DurableWriteStage::Create {
                    self.writes.fetch_add(1, Ordering::SeqCst);
                }
                if self.writes.load(Ordering::SeqCst) == self.target && stage == self.stage {
                    return Err(io::Error::other("controlled commit write failure"));
                }
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn the_old_pairing_running_again_after_a_failed_commit_is_not_a_new_pairing() {
        let starter = Arc::new(FakeOwnerStarter::default());
        let fault = Arc::new(CommitWriteFault {
            armed: AtomicBool::new(false),
            writes: AtomicUsize::new(0),
            target: 1,
            stage: DurableWriteStage::Create,
        });
        let harness = TestHarness::new(
            Some(sample_valid_credential("old-cert")),
            true,
            Arc::new(FakePairer::new(sample_valid_credential("new-cert"))),
            starter.clone(),
            fault.clone(),
        )
        .await;
        let begin = harness.handler.begin_pairing(TEST_PAIR_LINK.into()).await;
        let att = decode_control_str(&begin).unwrap().attempt.unwrap();
        fault.armed.store(true, Ordering::SeqCst);
        let answer = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;
        let model = decode_control_str(&answer).unwrap();
        assert_eq!(model.fault.as_deref(), Some("commit-failed"));
        assert_eq!(model.durable, "confirmed", "the old pairing stands");
        fault.armed.store(false, Ordering::SeqCst);
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        harness.handler.open_journal().await;
        assert_eq!(starter.starts.load(Ordering::SeqCst), 2, "running again");
        assert_eq!(harness.new_pairings.load(Ordering::SeqCst), 0);
        harness.shutdown().await;
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[tokio::test]
    async fn keyed_vacancy_after_interrupted_legacy_commit_allows_a_fresh_ceremony() {
        use crate::private_link::persistent;
        for keyed in [false, true] {
            let fault = Arc::new(CommitWriteFault {
                armed: AtomicBool::new(false),
                writes: AtomicUsize::new(0),
                target: 2,
                stage: DurableWriteStage::Rename,
            });
            let mut h = TestHarness::seeded(
                None,
                false,
                Arc::new(FakePairer::new(sample_valid_credential("next"))),
                Arc::new(FakeOwnerStarter::default()),
                fault.clone(),
                |lock| persistent::fixture(lock, true),
            )
            .await;
            let shown = decode_control_str(&h.handler.get_control_state()).unwrap();
            h.handler
                .verified_pairing(
                    "disconnect".into(),
                    String::new(),
                    shown.disconnect_id.unwrap(),
                )
                .await;
            let begin = h
                .handler
                .verified_pairing("link".into(), TEST_PAIR_LINK.into(), String::new())
                .await;
            let att = decode_control_str(&begin).unwrap().attempt.unwrap();
            fault.armed.store(true, Ordering::SeqCst);
            let failed = h
                .handler
                .answer_pairing(att.id, att.pairing_id.clone(), true)
                .await;
            let model = decode_control_str(&failed).unwrap();
            assert_eq!(model.fault.as_deref(), Some("commit-failed"));
            assert_eq!(model.durable, "unpaired");
            assert!(crate::journal_mark::interrupted_vacancy(&h.config_root));
            h.restart().await;
            assert!(crate::journal_mark::interrupted_vacancy(&h.config_root));
            assert!(!is_pairing_confirmed(&h.config_root, &att.pairing_id));
            assert!(!h.upload.has_capability());
            if keyed {
                // The fresh invitation reaches the test listener; its failed
                // handshake cannot publish the interrupted legacy pairing.
                expect_new_invitation(&h).await;
                assert!(matches!(
                    persistent::inspect(&h._daemon_lock),
                    Ok(persistent::Startup::Vacant)
                ));
                assert!(!h.upload.has_capability());
            } else {
                let begin = h
                    .handler
                    .verified_pairing("link".into(), TEST_PAIR_LINK.into(), String::new())
                    .await;
                let fresh = decode_control_str(&begin).unwrap().attempt.unwrap();
                assert!(fresh.mark.is_some());
                assert!(pairing_commit_pending(&h.config_root));
                assert!(!h.upload.has_capability());
                let yes = h
                    .handler
                    .answer_pairing(fresh.id, fresh.pairing_id.clone(), true)
                    .await;
                assert_eq!(decode_control_str(&yes).unwrap().durable, "confirmed");
                assert!(is_pairing_confirmed(&h.config_root, &fresh.pairing_id));
            }
            assert!(!pairing_commit_pending(&h.config_root));
            h.shutdown().await;
        }
    }

    #[tokio::test]
    async fn interrupted_credential_and_answer_writes_stay_held_after_restart() {
        for replacement in [false, true] {
            for target in [2, 3] {
                for stage in [
                    DurableWriteStage::Create,
                    DurableWriteStage::Write,
                    DurableWriteStage::Fsync,
                    DurableWriteStage::Rename,
                    DurableWriteStage::DirSync,
                ] {
                    let cred = sample_valid_credential("new-cert");
                    let pairer = Arc::new(FakePairer::new(cred.clone()));
                    let starter = Arc::new(FakeOwnerStarter::default());
                    let fault = Arc::new(CommitWriteFault {
                        armed: AtomicBool::new(false),
                        writes: AtomicUsize::new(0),
                        target,
                        stage,
                    });
                    let mut harness = TestHarness::new(
                        replacement.then(|| sample_valid_credential("old-cert")),
                        replacement,
                        pairer,
                        starter.clone(),
                        fault.clone(),
                    )
                    .await;
                    let begin = harness.handler.begin_pairing(TEST_PAIR_LINK.into()).await;
                    let att = decode_control_str(&begin).unwrap().attempt.unwrap();
                    fault.armed.store(true, Ordering::SeqCst);
                    let answer = harness
                        .handler
                        .answer_pairing(att.id, att.pairing_id.clone(), true)
                        .await;
                    let model = decode_control_str(&answer).unwrap();
                    assert_eq!(model.fault.as_deref(), Some("commit-failed"));
                    assert_eq!(model.durable, "held");
                    assert_ne!(model.view, SessionView::Confirmed);
                    assert!(pairing_commit_pending(&harness.config_root));
                    assert!(!is_pairing_confirmed(&harness.config_root, &att.pairing_id));
                    assert_eq!(
                        starter.starts.load(Ordering::SeqCst),
                        usize::from(replacement)
                    );
                    harness.restart().await;
                    let restarted =
                        decode_control_str(&harness.handler.get_control_state()).unwrap();
                    assert_eq!(restarted.durable, "held");
                    assert_eq!(restarted.owner, "absent");
                    assert_eq!(
                        starter.starts.load(Ordering::SeqCst),
                        usize::from(replacement)
                    );
                    // A later deliberate ceremony recovers, without rollback or migration.
                    #[cfg(feature = "spl2")]
                    let begin = harness
                        .handler
                        .verified_pairing("link".into(), TEST_PAIR_LINK.into(), String::new())
                        .await;
                    #[cfg(not(feature = "spl2"))]
                    let begin = harness.handler.begin_pairing(TEST_PAIR_LINK.into()).await;
                    let att = decode_control_str(&begin).unwrap().attempt.unwrap();
                    let answer = harness
                        .handler
                        .answer_pairing(att.id, att.pairing_id.clone(), true)
                        .await;
                    assert_eq!(decode_control_str(&answer).unwrap().durable, "confirmed");
                    assert!(!pairing_commit_pending(&harness.config_root));
                    assert!(is_pairing_confirmed(&harness.config_root, &att.pairing_id));
                    harness.shutdown().await;
                }
            }
        }
    }

    #[tokio::test]
    async fn answer_rechecks_deadline_when_timer_delivery_is_delayed() {
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            None,
            false,
            Arc::new(FakePairer::new(sample_valid_credential("new-cert"))),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        let begin = harness.handler.begin_pairing(TEST_PAIR_LINK.into()).await;
        let att = decode_control_str(&begin).unwrap().attempt.unwrap();
        {
            let mut clock = harness.clock.inner.lock().unwrap();
            assert!(clock.sleepers.iter().any(|(deadline, tx)| !tx.is_closed()
                && *deadline
                    == clock.monotonic_seconds + JOURNAL_MARK_RECHECK_INTERVAL.as_secs_f64()));
            // Advance the clock, intentionally withholding timer delivery.
            clock.monotonic_seconds += CEREMONY_TTL.as_secs_f64() + 1.0;
        }
        let answer = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;
        let model = decode_control_str(&answer).unwrap();
        assert_eq!(model.attempt.unwrap().state, "expired");
        assert_eq!(starter.starts.load(Ordering::SeqCst), 0);
        assert!(!harness.config_root.join(CREDENTIALS_FILENAME).exists());
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn failed_quiescence_blocks_replacement_and_later_activation() {
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(sample_valid_credential("old-cert")),
            true,
            Arc::new(FakePairer::new(sample_valid_credential("new-cert"))),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        let before = fs::read(harness.config_root.join(CREDENTIALS_FILENAME)).unwrap();
        let before_answer = fs::read(harness.config_root.join(PAIRING_ANSWER_FILENAME)).unwrap();
        for _ in 0..2 {
            let begin = harness.handler.begin_pairing(TEST_PAIR_LINK.into()).await;
            let att = decode_control_str(&begin).unwrap().attempt.unwrap();
            starter.states.lock().unwrap()[0]
                .shutdown_fails
                .store(true, Ordering::SeqCst);
            let answer = harness
                .handler
                .answer_pairing(att.id, att.pairing_id, true)
                .await;
            let model = decode_control_str(&answer).unwrap();
            assert_eq!(model.fault.as_deref(), Some("owner-stop-failed"));
            assert_eq!(model.owner, "failed");
            assert_eq!(starter.starts.load(Ordering::SeqCst), 1);
            assert_eq!(
                fs::read(harness.config_root.join(CREDENTIALS_FILENAME)).unwrap(),
                before
            );
            assert_eq!(
                fs::read(harness.config_root.join(PAIRING_ANSWER_FILENAME)).unwrap(),
                before_answer
            );
        }
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        harness.handler.open_journal().await;
        assert_eq!(starter.starts.load(Ordering::SeqCst), 1);
        assert_eq!(
            decode_control_str(&harness.handler.get_control_state())
                .unwrap()
                .owner,
            "failed"
        );
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn owner_start_failure_recovers_on_subsequent_pairing() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        starter.should_fail.store(true, Ordering::SeqCst);

        let harness = TestHarness::new(
            None,
            false,
            pairer.clone(),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;

        let b1 = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att1 = decode_control_str(&b1).unwrap().attempt.unwrap();
        let ans1 = harness
            .handler
            .answer_pairing(att1.id, att1.pairing_id, true)
            .await;
        let m1 = decode_control_str(&ans1).unwrap();
        assert_eq!(m1.view, SessionView::ConfirmedUnavailable);
        assert_eq!(m1.fault, Some("owner-start-failed".into()));
        assert_eq!(m1.owner, "failed");

        starter.should_fail.store(false, Ordering::SeqCst);
        harness.health.lock().unwrap().dbus = "connected".into();

        let b2 = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att2 = decode_control_str(&b2).unwrap().attempt.unwrap();
        let ans2 = harness
            .handler
            .answer_pairing(att2.id, att2.pairing_id, true)
            .await;
        let m2 = decode_control_str(&ans2).unwrap();
        assert_eq!(m2.view, SessionView::Confirmed);
        assert_eq!(m2.owner, "running");
        assert!(m2.fault.is_none());

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn revoked_owner_replacement_clears_circuit_and_auth() {
        let initial_cred = sample_valid_credential("initial-cert");
        let pairer = Arc::new(FakePairer::new(sample_valid_credential("replacement-cert")));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(initial_cred),
            true,
            pairer,
            starter,
            Arc::new(NoWriteFault),
        )
        .await;

        harness.upload.revoke_for_test();
        harness
            .sync_reset
            .shared_circuit_open_permanent()
            .store(true, Ordering::Release);
        harness
            .sync_reset
            .circuit_unblock_requested()
            .store(false, Ordering::Release);
        {
            let mut facts = harness.sync_facts.lock().unwrap();
            facts.last_error_class = Some(crate::sync_health::ErrorType::Auth);
            let _ = crate::sync_health::save_facts(&harness.state_dir, &facts);
        }
        assert!(harness.upload.is_revoked());

        let b = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att = decode_control_str(&b).unwrap().attempt.unwrap();
        let _ = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;

        assert!(!harness.upload.is_revoked());
        assert!(
            harness
                .sync_reset
                .circuit_unblock_requested()
                .load(Ordering::Acquire)
        );
        assert!(
            !harness
                .sync_reset
                .shared_circuit_open_permanent()
                .load(Ordering::Acquire)
        );
        let saved_facts = crate::sync_health::load_facts(&harness.state_dir);
        assert!(saved_facts.last_error_class.is_none());

        harness.shutdown().await;
    }

    #[cfg(feature = "spl2")]
    #[tokio::test]
    async fn a_new_link_replaces_only_a_pairing_the_journal_has_ended() {
        use spl_core::pairlink::v2::{Route, encode};
        let old = sample_valid_credential("initial-cert");
        let pairer = Arc::new(FakePairer::new(sample_valid_credential("replacement-cert")));
        let harness = TestHarness::new(
            Some(old.clone()),
            true,
            Arc::clone(&pairer),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
        )
        .await;
        let link = |link: String| {
            harness
                .handler
                .verified_pairing("link".into(), link, String::new())
        };
        let on_disk = || {
            load_credential(&harness.config_root)
                .unwrap()
                .unwrap()
                .client_cert_pem
        };

        let connected = decode_control_str(&link(TEST_PAIR_LINK.into()).await).unwrap();
        assert!(connected.attempt.is_none());
        assert_eq!(pairer.calls.load(Ordering::SeqCst), 0);

        harness.sync_facts.lock().unwrap().last_error_class =
            Some(crate::sync_health::ErrorType::Auth);
        let newer = encode(
            &Route::Direct {
                addresses: vec![std::net::Ipv4Addr::LOCALHOST],
                port: 1,
            },
            [1; 16],
            &[2; 32],
        )
        .unwrap();
        let newer = format!("https://go.solstone.app/p#{}", newer.expose());
        let refused = decode_control_str(&link(newer).await).unwrap();
        assert_eq!(refused.fault.as_deref(), Some("malformed-link"));
        assert_eq!(refused.durable, "confirmed");

        for accept in [false, true] {
            *pairer.result.lock().unwrap() = Some(sample_valid_credential("replacement-cert"));
            let asked = decode_control_str(&link(TEST_PAIR_LINK.into()).await).unwrap();
            let attempt = asked.attempt.unwrap();
            assert_eq!(attempt.state, "pending");
            assert_eq!(asked.fault, None);
            assert_eq!(on_disk(), old.client_cert_pem, "kept until the answer");
            let done = harness
                .handler
                .answer_pairing(attempt.id, attempt.pairing_id, accept)
                .await;
            assert_eq!(decode_control_str(&done).unwrap().durable, "confirmed");
            assert_eq!(on_disk() == old.client_cert_pem, !accept);
        }
        harness.shutdown().await;

        // Paired in the terminal and its mark never confirmed.
        let harness = TestHarness::new(
            Some(old),
            false,
            Arc::new(FakePairer::new(sample_valid_credential("another-cert"))),
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
        )
        .await;
        let shown = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert_eq!(shown.durable, "held");
        let asked = harness
            .handler
            .verified_pairing("link".into(), TEST_PAIR_LINK.into(), String::new())
            .await;
        let attempt = decode_control_str(&asked).unwrap().attempt.unwrap();
        assert_eq!(attempt.state, "pending");
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn two_successive_replacements_fences_and_shuts_down_first_owner() {
        let cred1 = sample_valid_credential("cert-1");
        let cred2 = sample_valid_credential("cert-2");
        let pairer = Arc::new(FakePairer::new(cred1.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());

        let harness = TestHarness::new(
            None,
            false,
            pairer.clone(),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;

        let b1 = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att1 = decode_control_str(&b1).unwrap().attempt.unwrap();
        let _ = harness
            .handler
            .answer_pairing(att1.id, att1.pairing_id, true)
            .await;

        assert_eq!(starter.states.lock().unwrap().len(), 1);
        let owner1_state = Arc::clone(&starter.states.lock().unwrap()[0]);
        assert!(!owner1_state.fenced.load(Ordering::Acquire));
        assert!(!owner1_state.shutdown.load(Ordering::Acquire));

        *pairer.result.lock().unwrap() = Some(cred2.clone());

        let b2 = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att2 = decode_control_str(&b2).unwrap().attempt.unwrap();
        let _ = harness
            .handler
            .answer_pairing(att2.id, att2.pairing_id, true)
            .await;

        assert_eq!(starter.states.lock().unwrap().len(), 2);
        assert!(owner1_state.fenced.load(Ordering::Acquire));
        assert!(owner1_state.shutdown.load(Ordering::Acquire));

        let saved_cred = crate::private_link::load_credential(&harness.config_root)
            .unwrap()
            .unwrap();
        assert_eq!(saved_cred.client_cert_pem, cred2.client_cert_pem);

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn late_stale_upload_and_fenced_refresh_rejection() {
        let cred1 = sample_valid_credential("cert-1");
        let cred2 = sample_valid_credential("cert-2");
        let pairer = Arc::new(FakePairer::new(cred1.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());

        let harness = TestHarness::new(
            None,
            false,
            pairer.clone(),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;

        let b1 = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att1 = decode_control_str(&b1).unwrap().attempt.unwrap();
        let _ = harness
            .handler
            .answer_pairing(att1.id, att1.pairing_id, true)
            .await;

        let writer1 = Arc::new(crate::private_link::OrderedCredentialWriter::new(
            harness.config_root.clone(),
            cred1.clone(),
            Arc::new(NoWriteFault),
            Arc::new(AtomicBool::new(false)),
            harness.upload.link_facts(),
        ));

        *pairer.result.lock().unwrap() = Some(cred2.clone());
        let b2 = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att2 = decode_control_str(&b2).unwrap().attempt.unwrap();
        let _ = harness
            .handler
            .answer_pairing(att2.id, att2.pairing_id, true)
            .await;

        let cred2_bytes = fs::read(harness.config_root.join(CREDENTIALS_FILENAME)).unwrap();

        writer1.fence_shutdown();
        let old_pairing_id = compute_pairing_id(&cred1.client_cert_pem);
        writer1.commit_mandatory_refresh(&old_pairing_id, 1, "stale-token", 99999999);

        let bytes_after = fs::read(harness.config_root.join(CREDENTIALS_FILENAME)).unwrap();
        assert_eq!(bytes_after, cred2_bytes);

        harness.health.lock().unwrap().dbus = "connected".into();
        let _attempt =
            writer1.metadata_attempt(tokio::time::Instant::now() + Duration::from_secs(1));
        assert_eq!(harness.health.lock().unwrap().dbus, "connected");

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn fake_owner_publishes_on_provided_link_facts() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());

        let harness =
            TestHarness::new(None, false, pairer, starter.clone(), Arc::new(NoWriteFault)).await;

        let b = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att = decode_control_str(&b).unwrap().attempt.unwrap();
        let _ = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;

        let link_facts = starter.recorded_link_facts.lock().unwrap()[0].clone();
        link_facts.publish(LinkFact::ListenerReady);

        let sampler = SyncSampler {
            imports: crate::import::ImportHandle::default(),
            facts: harness.sync_facts.clone(),
            clock: Arc::new(SystemClock::new()),
            stale_threshold: 600.0,
            poison_reports: Arc::new(AtomicUsize::new(0)),
            link_facts: link_facts.clone(),
            presenter: Arc::default(),
            fresh_check: Default::default(),
            state_dir: None,
            transfer_activity: None,
            waiting_sources: Default::default(),
            segment_sources: Arc::new(Mutex::new(Vec::new())),
            legacy_refused: Arc::new(Mutex::new(std::collections::HashSet::new())),
        };

        assert_eq!(sampler.health().dbus, "listener-ready");

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn sightings_reach_the_document_beside_the_connections_own_state() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(cred),
            true,
            pairer,
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        let before = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert!(before.unknown_journals.is_empty());

        let link_facts = starter.recorded_link_facts.lock().unwrap()[0].clone();
        let claimed_jid = "b9b9cf9d-6318-894d-8688-cf3060a24f49";
        link_facts.note_unknown_journals(vec![
            spl_transport::UnknownJournal {
                address: Some("192.168.1.100:5015".into()),
                jid: Some(claimed_jid.into()),
            },
            spl_transport::UnknownJournal {
                address: Some("192.168.1.101:5015".into()),
                jid: None,
            },
            spl_transport::UnknownJournal {
                address: None,
                jid: Some(claimed_jid.into()),
            },
        ]);

        let raw = harness.handler.get_control_state();
        assert!(!raw.contains(claimed_jid), "the mark is shown, not the id");
        let model = decode_control_str(&raw).unwrap();
        let expected: MarkRenderDocument = spl_core::mark::mark_from_jid(claimed_jid)
            .unwrap()
            .to_render_spec()
            .into();
        assert_eq!(
            model.unknown_journals,
            vec![
                UnknownJournalDocument {
                    address: Some("192.168.1.100:5015".into()),
                    mark: Some(expected.clone()),
                },
                UnknownJournalDocument {
                    address: Some("192.168.1.101:5015".into()),
                    mark: None,
                },
                UnknownJournalDocument {
                    address: None,
                    mark: Some(expected),
                },
            ]
        );
        assert_eq!(model.durable, before.durable);
        assert_eq!(model.owner, before.owner);
        assert_eq!(model.view, before.view);
        assert_eq!(model.confirmed_mark, before.confirmed_mark);

        link_facts.note_unknown_journals(Vec::new());
        let cleared = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert!(cleared.unknown_journals.is_empty());

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn reading_the_state_again_does_not_derive_the_mark_again() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let jid = crate::journal_mark::mark_jid(&cred);
        let pairer = Arc::new(FakePairer::new(cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness =
            TestHarness::new(Some(cred), true, pairer, starter, Arc::new(NoWriteFault)).await;

        let first = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert!(first.confirmed_mark.is_some());
        let second = decode_control_str(&harness.handler.get_control_state()).unwrap();
        assert_eq!(second.confirmed_mark, first.confirmed_mark);
        assert_eq!(crate::mark_cache::derivations(&jid), 1);

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn window_terminal_off_revokes_the_pending_move() {
        use crate::terminal::takeover_state::{self, TakeoverState};
        let pairer = Arc::new(FakePairer::new(sample_valid_credential("cert-pem-bytes")));
        let h = TestHarness::new(
            None,
            false,
            pairer,
            Arc::new(FakeOwnerStarter::default()),
            Arc::new(NoWriteFault),
        )
        .await;
        takeover_state::save(
            &h.state_dir,
            &TakeoverState {
                service_was_on: true,
                owner_turned_on: true,
                ..Default::default()
            },
        )
        .unwrap();
        let doc = h
            .handler
            .write_setting("terminal".into(), "false".into())
            .await;
        assert!(!decode_control_str(&doc).unwrap().settings.terminal);
        let state = takeover_state::load(&h.state_dir);
        let pending = state.present().unwrap();
        assert!(!pending.service_was_on && !pending.owner_turned_on);
    }

    #[tokio::test]
    async fn write_setting_validation_and_preservation() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;

        let config_file = harness.config_root.join("config.json");
        let initial_json = serde_json::json!({
            "unknown_key": "some_value",
            "panel_icon_offer": false,
            "draw_cursor": false,
            "start_paused": true,
            "segment_interval": 120,
        });
        fs::write(&config_file, serde_json::to_vec(&initial_json).unwrap()).unwrap();

        let doc = harness.handler.get_control_state();
        let m = decode_control_str(&doc).unwrap();
        assert!(!m.settings.draw_cursor);
        assert!(m.settings.start_paused);
        assert_eq!(m.settings.segment_interval, 120);

        let mut current_map: serde_json::Map<String, Value> =
            serde_json::from_slice(&fs::read(&config_file).unwrap()).unwrap();
        current_map.insert("hand_edit".into(), Value::String("after_read".into()));
        fs::write(&config_file, serde_json::to_vec(&current_map).unwrap()).unwrap();

        let inv2 = harness
            .handler
            .write_setting("draw_cursor".into(), "not_bool".into())
            .await;
        let m_inv2 = decode_control_str(&inv2).unwrap();
        assert_eq!(m_inv2.fault, Some("invalid-setting".into()));

        let inv3 = harness
            .handler
            .write_setting("segment_interval".into(), "0".into())
            .await;
        let m_inv3 = decode_control_str(&inv3).unwrap();
        assert_eq!(m_inv3.fault, Some("invalid-setting".into()));

        let ok = harness
            .handler
            .write_setting("segment_interval".into(), "600".into())
            .await;
        let m_ok = decode_control_str(&ok).unwrap();
        assert_eq!(m_ok.settings.segment_interval, 600);
        assert_eq!(m_ok.restart_required, Some(true));
        assert!(m_ok.fault.is_none());

        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&config_file).unwrap()).unwrap();
        assert_eq!(
            saved.get("unknown_key").unwrap().as_str().unwrap(),
            "some_value"
        );
        assert_eq!(
            saved.get("hand_edit").unwrap().as_str().unwrap(),
            "after_read"
        );
        assert!(!saved.get("panel_icon_offer").unwrap().as_bool().unwrap());
        assert!(!saved.get("draw_cursor").unwrap().as_bool().unwrap());
        assert!(saved.get("start_paused").unwrap().as_bool().unwrap());
        assert_eq!(
            saved.get("segment_interval").unwrap().as_i64().unwrap(),
            600
        );

        fs::write(&config_file, b"corrupted json").unwrap();
        let inv_json = harness
            .handler
            .write_setting("segment_interval".into(), "60".into())
            .await;
        let m_inv_json = decode_control_str(&inv_json).unwrap();
        assert_eq!(m_inv_json.fault, Some("invalid-config".into()));

        fs::write(&config_file, b"{}").unwrap();
        let def_doc = harness.handler.get_control_state();
        let m_def = decode_control_str(&def_doc).unwrap();
        assert_eq!(m_def.settings.draw_cursor, DEFAULT_DRAW_CURSOR);
        assert_eq!(m_def.settings.start_paused, DEFAULT_START_PAUSED);
        assert_eq!(m_def.settings.segment_interval, DEFAULT_SEGMENT_INTERVAL);

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn write_setting_rejects_a_frame_rate() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;

        let config_file = harness.config_root.join("config.json");
        let initial = br#"{"segment_interval":120}"#;
        fs::write(&config_file, initial).unwrap();

        // The screen is always recorded at one frame a second; there is no rate to set.
        let doc = harness
            .handler
            .write_setting("capture_framerate".into(), "5".into())
            .await;
        let m = decode_control_str(&doc).unwrap();
        assert_eq!(m.fault, Some("invalid-setting".into()));
        assert_eq!(fs::read(&config_file).unwrap(), initial);

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn segment_and_browser_files_unmodified_across_transition() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;

        let captures_dir = harness._temp_dir.path().join("captures");
        let segment_dir = captures_dir.join("20261017").join("140000");
        fs::create_dir_all(&segment_dir).unwrap();
        let frame_file = segment_dir.join("00001.raw");
        let frame_bytes = b"pixel_data_12345";
        fs::write(&frame_file, frame_bytes).unwrap();

        let browser_dir = harness._temp_dir.path().join("browser");
        fs::create_dir_all(&browser_dir).unwrap();
        let custody_file = browser_dir.join("custody.wal");
        let custody_bytes = b"browser_history_wal_bytes";
        fs::write(&custody_file, custody_bytes).unwrap();

        let b = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let att = decode_control_str(&b).unwrap().attempt.unwrap();
        let _ = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;

        assert_eq!(fs::read(&frame_file).unwrap(), frame_bytes);
        assert_eq!(fs::read(&custody_file).unwrap(), custody_bytes);

        let entries = fs::read_dir(&segment_dir)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].file_name(), "00001.raw");

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn planted_secrets_absent_from_encoded_document_and_debug() {
        let planted_pem =
            "-----BEGIN CERTIFICATE-----\nSECRET_PLANTED_PEM_VALUE\n-----END CERTIFICATE-----";
        let planted_token = "SECRET_PLANTED_TOKEN_VALUE";
        let planted_link = "0R0J6HB7H6NWVVR1VTPVXVYAZTXBW0938NKRKAYDXW00_SECRET_LINK";
        let planted_url = "https://secret.solstone.app/journal/planted-target-url";

        let mut cred = sample_valid_credential(planted_pem);
        cred.device_token = Some(planted_token.into());

        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;

        let b = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let m_pending = decode_control_str(&b).unwrap();
        let spoken_mark = m_pending.attempt.as_ref().unwrap().mark.clone().unwrap();

        assert!(!spoken_mark.is_empty());

        let att = m_pending.attempt.unwrap();
        let ans = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;
        let m_confirmed = decode_control_str(&ans).unwrap();

        assert!(m_confirmed.attempt.is_none());

        let doc_str = harness.handler.get_control_state();
        let debug_doc = format!(
            "{:?}",
            serde_json::from_str::<ControlDocument>(&doc_str).unwrap()
        );
        let debug_model = format!("{:?}", m_confirmed);

        for secret in [planted_pem, planted_token, planted_link, planted_url] {
            assert!(
                !doc_str.contains(secret),
                "doc_str should not contain {secret}"
            );
            assert!(
                !debug_doc.contains(secret),
                "debug_doc should not contain {secret}"
            );
            assert!(
                !debug_model.contains(secret),
                "debug_model should not contain {secret}"
            );
        }

        assert!(!doc_str.contains(&spoken_mark));
        assert!(!debug_doc.contains(&spoken_mark));
        assert!(!debug_model.contains(&spoken_mark));

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn open_journal_behavior() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());

        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;

        let opened_target = Arc::new(Mutex::new(None));
        let opener_target = Arc::clone(&opened_target);
        let handler = harness
            .handler
            .with_custom_opener(Arc::new(move |target, _| {
                *opener_target.lock().unwrap() = Some(target.to_string());
                Ok(())
            }));

        let doc1 = handler.open_journal().await;
        let m1 = decode_control_str(&doc1).unwrap();
        assert_eq!(m1.open_journal, Some("not-confirmed".into()));
        assert!(opened_target.lock().unwrap().is_none());

        let b = handler.begin_pairing(TEST_PAIR_LINK.to_string()).await;
        let att = decode_control_str(&b).unwrap().attempt.unwrap();
        let _ = handler.answer_pairing(att.id, att.pairing_id, true).await;

        let doc2 = handler.open_journal().await;
        let m2 = decode_control_str(&doc2).unwrap();
        assert_eq!(m2.open_journal, Some("unavailable".into()));
        assert!(opened_target.lock().unwrap().is_none());

        let (target, cap) = open_journal_fixture("https://journal.solstone.app/owner");
        harness.open_journal.install(cap);

        let doc3 = handler.open_journal().await;
        let m3 = decode_control_str(&doc3).unwrap();
        assert_eq!(m3.open_journal, Some("opened".into()));
        assert_eq!(
            opened_target.lock().unwrap().as_deref(),
            Some("https://journal.solstone.app/owner")
        );

        target.close();
        let doc4 = handler.open_journal().await;
        let m4 = decode_control_str(&doc4).unwrap();
        assert_eq!(m4.open_journal, Some("unavailable".into()));

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn a_press_in_the_window_hands_its_focus_to_the_browser() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness =
            TestHarness::new(Some(cred), true, pairer, starter, Arc::new(NoWriteFault)).await;
        let (_target, cap) = open_journal_fixture("https://journal.example");
        harness.open_journal.install(cap);
        let opened = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&opened);
        let handler = harness
            .handler
            .with_custom_opener(Arc::new(move |target, token| {
                record
                    .lock()
                    .unwrap()
                    .push((target.to_owned(), token.map(str::to_owned)));
                Ok(())
            }));

        handler.open_journal_in_front("/", "token-1").await;
        handler
            .open_journal_in_front("/app/import/", "token-2")
            .await;
        // A desktop without one, and something that can't be one.
        handler.open_journal_in_front("/", "").await;
        handler.open_journal_in_front("/", "two words").await;
        handler.open_journal().await;
        handler.open_journal_view(3, "token-3").await;
        let refused = handler.open_journal_in_front("/elsewhere", "token-4").await;

        let root = "https://journal.example";
        let token = |token: &str| Some(token.to_owned());
        assert_eq!(
            *opened.lock().unwrap(),
            [
                (root.to_owned(), token("token-1")),
                (format!("{root}/app/import/"), token("token-2")),
                (root.to_owned(), None),
                (root.to_owned(), None),
                (root.to_owned(), None),
                (root.to_owned(), token("token-3")),
            ]
        );
        assert!(!refused.contains("token-4"));
        harness.shutdown().await;
    }

    #[test]
    fn valid_journal_path_admits_canonical_sources_and_import_routes_while_external_link_stays_strict()
     {
        for ok in [
            "/app/sources/",
            "/app/sources/#add",
            "/app/sources/email",
            "/app/sources/google-calendar",
            "/app/sources/apple_photos",
            "/app/import/",
            "/app/import/?action=drop",
            "/app/import/#guide/day_one",
            "/app/import/#guide/old_blogs",
            "/app/import/#guide/apple-notes",
            "/app/import/20261204_120000",
            "/app/sources/folders/photos-1?device_cid=sha256%3Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "/app/sources/folders/photos-1?device_cid=sha256%3Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa&action=history",
        ] {
            assert!(valid_journal_path(ok), "expected valid_journal_path: {ok}");
            assert!(
                valid_sources_or_import_path(ok),
                "expected valid_sources_or_import_path: {ok}"
            );
            assert!(
                !crate::journal_link::valid_path(ok),
                "external journal_link::valid_path must reject in-app route: {ok}"
            );
        }

        let max_len = format!("/app/sources/{}", "a".repeat(64));
        let too_long = format!("/app/sources/{}", "a".repeat(65));
        assert!(valid_journal_path(&max_len));

        for bad in [
            "",
            "/",
            "/app/settings/",
            "//evil.example/app/sources/",
            "http://127.0.0.1:9/app/sources/",
            "/app/sources/../settings",
            "/app/sources/-bad",
            "/app/sources/_bad",
            "/app/sources/Email",
            "/app/sources/email/",
            "/app/sources/email?x=1",
            "/app/sources/email#x",
            "/app/sources/?add=calendar",
            "/app/sources/#other",
            "/app/import/#guide/",
            "/app/import/#guide/-bad",
            "/app/import/#guide/day_one/extra",
            "/app/import/#guide/day%20one",
            "/app/import/?action=other",
            "/app/import/?action=drop#frag",
            "/app/import/20261204_120000#frag",
            "/app/import/20261204_120000?x=1",
            "/app/import/not-an-id",
            "/app/import/\u{0662}\u{0660}\u{0662}\u{0666}\u{0661}\u{0662}\u{0660}\u{0664}_\u{0661}\u{0662}\u{0660}\u{0660}\u{0660}\u{0660}",
            "/app/sources/folders/photos-1?device_cid=sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "/app/sources/folders/photos-1?device_cid=dev-1&action=other",
            "/app/sources/folders/photos-1?device_cid=dev-1&action=history&extra=1",
            "/app/sources/folders/photos-1?device_cid=dev-1#frag",
            "/app/sources/folders/../settings?device_cid=dev-1",
            "/app/sources/folders/photos-1?device_cid=",
            "/app/sources/folders/photos-1?device_cid=..%2Fbad",
            "/app/sources/folders/photos-1?device_cid=dev%201",
            &too_long,
        ] {
            assert!(
                !valid_journal_path(bad),
                "expected valid_journal_path to reject: {bad}"
            );
        }
    }

    #[tokio::test]
    async fn open_journal_at_path_forwards_canonical_sources_and_guide_routes_and_rejects_bad_paths()
     {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;

        let opened = Arc::new(Mutex::new(Vec::new()));
        let opened_copy = Arc::clone(&opened);
        let handler = harness
            .handler
            .with_custom_opener(Arc::new(move |target, _| {
                opened_copy.lock().unwrap().push(target.to_string());
                Ok(())
            }));

        let b = handler.begin_pairing(TEST_PAIR_LINK.to_string()).await;
        let att = decode_control_str(&b).unwrap().attempt.unwrap();
        let _ = handler.answer_pairing(att.id, att.pairing_id, true).await;

        let (_target, cap) = open_journal_fixture("https://journal.solstone.app");
        harness.open_journal.install(cap);

        let folder_detail_path = "/app/sources/folders/photos-1?device_cid=sha256%3Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa&action=history";
        for path in [
            "/app/sources/email",
            "/app/sources/#add",
            "/app/import/#guide/old_blogs",
            "/app/import/?action=drop",
            folder_detail_path,
        ] {
            let reply = handler.open_journal_at_path(path).await;
            let model = decode_control_str(&reply).unwrap();
            assert_eq!(model.open_journal.as_deref(), Some("opened"), "{path}");
        }
        assert_eq!(
            opened.lock().unwrap().as_slice(),
            &[
                "https://journal.solstone.app/app/sources/email",
                "https://journal.solstone.app/app/sources/#add",
                "https://journal.solstone.app/app/import/#guide/old_blogs",
                "https://journal.solstone.app/app/import/?action=drop",
                &format!("https://journal.solstone.app{folder_detail_path}"),
            ]
        );

        let before = opened.lock().unwrap().len();
        let rejected = handler
            .open_journal_at_path("/app/sources/../settings")
            .await;
        assert_eq!(
            decode_control_str(&rejected).unwrap().durable,
            "unavailable"
        );
        assert_eq!(opened.lock().unwrap().len(), before);

        harness.shutdown().await;
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn journal_link_path_uses_confirmation_and_preserves_the_target_after_failure() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
        let opened = Arc::new(Mutex::new(Vec::new()));
        let opened_copy = Arc::clone(&opened);
        let fail = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let fail_copy = Arc::clone(&fail);
        let handler = harness
            .handler
            .with_custom_opener(Arc::new(move |target, _| {
                opened_copy.lock().unwrap().push(target.to_owned());
                if fail_copy.load(std::sync::atomic::Ordering::Relaxed) {
                    Err(())
                } else {
                    Ok(())
                }
            }));
        let path = "/app/open/opaque~090020";
        let doc = handler.open_journal_at_path(path).await;
        assert_eq!(
            decode_control_str(&doc).unwrap().open_journal.as_deref(),
            Some("not-confirmed")
        );
        assert!(opened.lock().unwrap().is_empty());
        let pairing = handler.begin_pairing(TEST_PAIR_LINK.to_owned()).await;
        let attempt = decode_control_str(&pairing).unwrap().attempt.unwrap();
        handler
            .answer_pairing(attempt.id, attempt.pairing_id, true)
            .await;
        assert_eq!(
            decode_control_str(&handler.open_journal_at_path(path).await)
                .unwrap()
                .open_journal
                .as_deref(),
            Some("unavailable")
        );
        let (_target, cap) = open_journal_fixture("https://journal.example");
        harness.open_journal.install(cap);
        assert_eq!(
            decode_control_str(&handler.open_journal_at_path(path).await)
                .unwrap()
                .open_journal
                .as_deref(),
            Some("unavailable")
        );
        fail.store(false, std::sync::atomic::Ordering::Relaxed);
        let doc = handler.open_journal_at_path(path).await;
        assert_eq!(
            decode_control_str(&doc).unwrap().open_journal.as_deref(),
            Some("opened")
        );
        assert!(!doc.contains("opaque"));
        assert_eq!(
            opened.lock().unwrap().as_slice(),
            [
                "https://journal.example/app/open/opaque~090020",
                "https://journal.example/app/open/opaque~090020"
            ]
        );
        handler.open_journal_at_path("//other.example/").await;
        handler.open_journal_at_path("/app/open/opaque?x").await;
        assert_eq!(opened.lock().unwrap().len(), 2);

        let import_doc = handler
            .open_journal_at_path("/app/import/20261121_181500")
            .await;
        assert_eq!(
            decode_control_str(&import_doc)
                .unwrap()
                .open_journal
                .as_deref(),
            Some("opened")
        );
        assert_eq!(
            opened.lock().unwrap().last().map(String::as_str),
            Some("https://journal.example/app/import/20261121_181500")
        );
        let before_rejects = opened.lock().unwrap().len();
        for bad in [
            "/app/import/not-a-timestamp",
            "/app/import/../settings",
            "/app/import/20261121_181500?x=1",
            "/app/import/20261121_181500#frag",
            "/app/import/20261121_181500/",
            "/app/import/20261121_181500/extra",
            "/app/import/２０２６１１２１_１８１５００",
            "/app/import",
        ] {
            assert!(!valid_journal_path(bad), "expected reject for {bad}");
            let rejected = handler.open_journal_at_path(bad).await;
            assert_eq!(decode_control_str(&rejected).unwrap().open_journal, None);
        }
        assert_eq!(opened.lock().unwrap().len(), before_rejects);
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn pair_bound_timeout_fails_attempt() {
        let pairer = Arc::new(FakePairer::hanging());
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;

        let handler = harness.handler.clone();
        let begin_task =
            tokio::spawn(async move { handler.begin_pairing(TEST_PAIR_LINK.to_string()).await });

        let mut sleeper_ready = false;
        for _ in 0..64 {
            if harness.clock.pending_sleeps() > 0 {
                sleeper_ready = true;
                break;
            }
            tokio::task::yield_now().await;
        }
        assert!(sleeper_ready, "timeout sleeper was not registered in time");
        harness.clock.advance(PAIR_BOUND);

        let doc = begin_task.await.unwrap();
        let model = decode_control_str(&doc).unwrap();
        assert_eq!(model.view, SessionView::Failed);
        assert_eq!(model.fault, Some("pair-failed".into()));
        assert_eq!(model.attempt.unwrap().state, "failed");

        harness.shutdown().await;
    }

    #[test]
    fn decoder_parses_all_control_document_fields_and_rejects_unsupported_versions() {
        let valid_json = serde_json::json!({
            "v": 1,
            "durable": "confirmed",
            "owner": "running",
            "attempt": {
                "id": "attempt-1",
                "pairing_id": "pair-1",
                "state": "pending",
                "mark": "red, blue · word·word"
            },
            "health": "connected",
            "capture": "idle",
            "settings": {
                "draw_cursor": false,
                "start_paused": true,
                "segment_interval": 600
            },
            "restart_required": true,
            "open_journal": "opened",
            "fault": "none"
        });

        let doc_str = serde_json::to_string(&valid_json).unwrap();
        let model = decode_control_str(&doc_str).unwrap();

        assert_eq!(model.view, SessionView::Pending);
        assert_eq!(model.durable, "confirmed");
        assert_eq!(model.owner, "running");
        let att = model.attempt.unwrap();
        assert_eq!(att.id, "attempt-1");
        assert_eq!(att.pairing_id, "pair-1");
        assert_eq!(att.state, "pending");
        assert_eq!(att.mark, Some("red, blue · word·word".into()));
        assert_eq!(model.health, "connected");
        assert_eq!(model.capture, "idle");
        assert!(!model.settings.draw_cursor);
        assert!(model.settings.start_paused);
        assert_eq!(model.settings.segment_interval, 600);
        assert_eq!(model.restart_required, Some(true));
        assert_eq!(model.open_journal, Some("opened".into()));
        assert_eq!(model.fault, Some("none".into()));

        let mut v2_json = valid_json.clone();
        v2_json["v"] = serde_json::json!(2);
        let v2_str = serde_json::to_string(&v2_json).unwrap();
        let err = decode_control_str(&v2_str).unwrap_err();
        assert_eq!(err, DecodeError::UnsupportedVersion(2));

        let mut v0_json = valid_json.clone();
        v0_json["v"] = serde_json::json!(0);
        let v0_str = serde_json::to_string(&v0_json).unwrap();
        let err0 = decode_control_str(&v0_str).unwrap_err();
        assert_eq!(err0, DecodeError::UnsupportedVersion(0));

        let err_result = decode_control::<&str>(Err("bus-error")).unwrap();
        assert_eq!(err_result.view, SessionView::Unknown);
        assert_ne!(err_result.view, SessionView::Confirmed);
        assert_ne!(err_result.health, "connected");

        let unparseable = decode_control_str("not-a-valid-json").unwrap();
        assert_eq!(unparseable.view, SessionView::Unknown);
        assert_ne!(unparseable.view, SessionView::Confirmed);
        assert_ne!(unparseable.health, "connected");
    }

    #[test]
    fn adapt_graphical_link_validates_and_normalizes() {
        assert_eq!(
            adapt_graphical_link("https://go.solstone.app/p#FRAG"),
            Ok("https://go.solstone.app/p#FRAG".to_string())
        );
        assert_eq!(
            adapt_graphical_link("https://go.solstone.app/p/#FRAG"),
            Err(GraphicalLinkError)
        );
        assert_eq!(
            adapt_graphical_link("solstone://pair#FRAG"),
            Ok("solstone://pair#FRAG".to_string())
        );
        assert_eq!(
            adapt_graphical_link("solstone://pair/#FRAG"),
            Ok("solstone://pair/#FRAG".to_string())
        );

        assert_eq!(
            adapt_graphical_link("HTTPS://go.solstone.app/p#FRAG"),
            Ok("HTTPS://go.solstone.app/p#FRAG".to_string())
        );
        assert_eq!(
            adapt_graphical_link("SoLsToNe://pair/#FRAG"),
            Ok("SoLsToNe://pair/#FRAG".to_string())
        );

        assert_eq!(
            adapt_graphical_link("   https://go.solstone.app/p#FRAG  \n"),
            Ok("https://go.solstone.app/p#FRAG".to_string())
        );

        assert_eq!(adapt_graphical_link("FRAG"), Err(GraphicalLinkError));
        assert_eq!(adapt_graphical_link("#FRAG"), Err(GraphicalLinkError));

        assert_eq!(
            adapt_graphical_link("https://go.solstone.app/p?query=1#FRAG"),
            Err(GraphicalLinkError)
        );

        assert_eq!(
            adapt_graphical_link("https://user@go.solstone.app/p#FRAG"),
            Err(GraphicalLinkError)
        );
        assert_eq!(
            adapt_graphical_link("https://go.solstone.app:443/p#FRAG"),
            Err(GraphicalLinkError)
        );

        assert_eq!(
            adapt_graphical_link("https://go.solstone.app/p#"),
            Err(GraphicalLinkError)
        );

        assert_eq!(
            adapt_graphical_link("https://evil.solstone.app/p#FRAG"),
            Err(GraphicalLinkError)
        );
        assert_eq!(
            adapt_graphical_link("http://go.solstone.app/p#FRAG"),
            Err(GraphicalLinkError)
        );
        assert_eq!(adapt_graphical_link(""), Err(GraphicalLinkError));
        assert_eq!(adapt_graphical_link("not-a-link"), Err(GraphicalLinkError));

        let secret_link = "https://evil.com#super_secret_fragment_12345";
        let err = adapt_graphical_link(secret_link).unwrap_err();
        assert!(!format!("{err}").contains("super_secret_fragment"));
        assert!(!format!("{err}").contains(secret_link));
    }

    #[test]
    fn read_saved_settings_availability_and_fallback() {
        let temp_dir = tempfile::tempdir().unwrap();
        let config_dir = temp_dir.path().join("config");
        let config_file = config_dir.join("config.json");
        let paths = ConfigPaths {
            config_dir: Some(config_dir.clone()),
            base_dir: Some(temp_dir.path().to_path_buf()),
        };

        let (settings, available) = read_saved_settings(&paths);
        assert!(available);
        assert_eq!(settings.draw_cursor, DEFAULT_DRAW_CURSOR);
        assert_eq!(settings.start_paused, DEFAULT_START_PAUSED);
        assert_eq!(settings.segment_interval, DEFAULT_SEGMENT_INTERVAL);

        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(&config_file, b"{}").unwrap();
        let (settings, available) = read_saved_settings(&paths);
        assert!(available);
        assert_eq!(settings.draw_cursor, DEFAULT_DRAW_CURSOR);
        assert_eq!(settings.start_paused, DEFAULT_START_PAUSED);
        assert_eq!(settings.segment_interval, DEFAULT_SEGMENT_INTERVAL);

        std::fs::write(&config_file, br#"{"draw_cursor": false}"#).unwrap();
        let (settings, available) = read_saved_settings(&paths);
        assert!(available);
        assert!(!settings.draw_cursor);
        assert_eq!(settings.start_paused, DEFAULT_START_PAUSED);
        assert_eq!(settings.segment_interval, DEFAULT_SEGMENT_INTERVAL);

        std::fs::write(&config_file, br#"{"segment_interval": -50}"#).unwrap();
        let (settings, available) = read_saved_settings(&paths);
        assert!(available);
        assert_eq!(settings.segment_interval, -50);

        std::fs::write(&config_file, b"not valid json").unwrap();
        let (settings, available) = read_saved_settings(&paths);
        assert!(!available);
        assert_eq!(settings.segment_interval, DEFAULT_SEGMENT_INTERVAL);

        std::fs::write(&config_file, b"[1, 2, 3]").unwrap();
        let (_settings, available) = read_saved_settings(&paths);
        assert!(!available);

        std::fs::write(&config_file, br#"{"segment_interval": "five"}"#).unwrap();
        let (_settings, available) = read_saved_settings(&paths);
        assert!(!available);

        std::fs::write(&config_file, br#"{"draw_cursor": "true"}"#).unwrap();
        let (_settings, available) = read_saved_settings(&paths);
        assert!(!available);

        std::fs::remove_file(&config_file).unwrap();
        std::fs::create_dir(&config_file).unwrap();
        let (_settings, available) = read_saved_settings(&paths);
        assert!(!available);
    }

    struct PolicySentinel {
        title_reads: std::cell::Cell<usize>,
        url_reads: std::cell::Cell<usize>,
    }

    impl crate::activity_source::ForegroundProvider for PolicySentinel {
        fn read_foreground(
            &mut self,
            want_title: bool,
            _facts: &crate::activity::ActivityFacts,
        ) -> crate::activity_source::ForegroundRead {
            if want_title {
                self.title_reads.set(self.title_reads.get() + 1);
                return crate::activity_source::ForegroundRead::Window(
                    crate::activity_source::ForegroundWindow {
                        app: "SENTINEL_APP".into(),
                        app_id: None,
                        title: Some("SENTINEL_TITLE".into()),
                        pid: Some(9),
                        window_id: 7,
                        window_token: String::new(),
                    },
                );
            }
            crate::activity_source::ForegroundRead::Window(
                crate::activity_source::ForegroundWindow {
                    app: "SENTINEL_APP".into(),
                    app_id: None,
                    title: None,
                    pid: Some(9),
                    window_id: 7,
                    window_token: String::new(),
                },
            )
        }

        fn read_committed_url(&mut self, _pid: u32) -> Option<String> {
            self.url_reads.set(self.url_reads.get() + 1);
            Some("https://user:secret@sentinel.example/path?q=1#frag".into())
        }
    }

    #[tokio::test]
    async fn paused_status_says_when_desktop_activity_keeps_going() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
        for through_pause in [false, true] {
            {
                let mut snapshot = harness.snapshot.lock().unwrap();
                *snapshot = test_snapshot(Mode::Screencast, true);
                snapshot.activity_through_pause = through_pause;
            }
            let model = decode_control_str(&harness.handler.get_control_state()).unwrap();
            assert_eq!(model.capture, "paused");
            assert_eq!(model.activity_through_pause, through_pause);
        }
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn write_setting_policy_apply() {
        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;

        // Desktop activity starts on. A lone write may turn it off.
        assert!(harness.activity_prefs.snapshot().source);
        for field in ["activity_source", "activity_titles"] {
            let _ = harness
                .handler
                .write_setting(field.into(), "false".into())
                .await;
        }
        let initial_gen = harness.activity_prefs.generation();
        assert!(!harness.activity_prefs.snapshot().source);

        // Lone enables stay off. A later exclusion must not arrive after the source is already on.
        for (field, value) in [
            ("activity_source", "true"),
            ("activity_titles", "true"),
            ("activity_urls", "true"),
        ] {
            let _ = harness
                .handler
                .write_setting(field.into(), value.into())
                .await;
        }
        let rejected = harness.activity_prefs.snapshot();
        assert!(!rejected.source);
        assert!(!rejected.titles);
        assert!(!rejected.urls);
        assert_eq!(harness.activity_prefs.generation(), initial_gen);

        let mut sampler = crate::activity_source::ActivitySampler::new();
        let mut provider = PolicySentinel {
            title_reads: std::cell::Cell::new(0),
            url_reads: std::cell::Cell::new(0),
        };
        let activity = crate::observer::ActivityState {
            session: crate::desktop_session::SessionPresence::Live,
            ..crate::observer::ActivityState::default()
        };
        sampler.poll(
            &crate::activity_source::PollInput {
                now_ms: 1_000,
                prefs: rejected,
                activity,
                bound: crate::activity::BoundBackends::default(),
                paused: false,
                route: "gnome-shell",
            },
            &mut provider,
            &crate::activity::ActivityFacts::default(),
            &mut || true,
        );
        sampler.seal(2_000);
        assert_eq!(provider.title_reads.get(), 0);
        assert_eq!(provider.url_reads.get(), 0);
        let early = serde_json::to_string(&sampler.take_pending()).unwrap();
        assert!(!early.contains("SENTINEL_APP"));
        assert!(!early.contains("SENTINEL_TITLE"));
        assert!(!early.contains("sentinel.example"));

        // One policy enables the source and both exclusions together.
        let policy_json = serde_json::json!({
            "activity_source": true,
            "activity_titles": true,
            "activity_urls": true,
            "activity_exclude_apps": ["SENTINEL_APP"],
            "activity_exclude_titles": ["SENTINEL_TITLE"]
        })
        .to_string();

        let _doc1 = harness
            .handler
            .write_setting("activity_policy".into(), policy_json.clone())
            .await;
        let snap1 = harness.activity_prefs.snapshot();
        assert!(snap1.source);
        assert!(snap1.titles);
        assert!(snap1.urls);
        assert_eq!(snap1.exclude_apps, vec!["SENTINEL_APP".to_string()]);
        assert_eq!(snap1.exclude_titles, vec!["SENTINEL_TITLE".to_string()]);
        assert_eq!(harness.activity_prefs.generation(), initial_gen + 1);

        let mut provider = PolicySentinel {
            title_reads: std::cell::Cell::new(0),
            url_reads: std::cell::Cell::new(0),
        };
        let activity = crate::observer::ActivityState {
            session: crate::desktop_session::SessionPresence::Live,
            ..crate::observer::ActivityState::default()
        };
        sampler.poll(
            &crate::activity_source::PollInput {
                now_ms: 1_000,
                prefs: snap1.clone(),
                activity,
                bound: crate::activity::BoundBackends::default(),
                paused: false,
                route: "gnome-shell",
            },
            &mut provider,
            &crate::activity::ActivityFacts::default(),
            &mut || true,
        );
        sampler.seal(2_000);
        assert_eq!(provider.title_reads.get(), 0);
        assert_eq!(provider.url_reads.get(), 0);
        let blob = serde_json::to_string(&sampler.take_pending()).unwrap();
        assert!(!blob.contains("SENTINEL_APP"));
        assert!(!blob.contains("SENTINEL_TITLE"));
        assert!(!blob.contains("sentinel.example"));
        assert!(!blob.contains("secret"));

        let _ = harness
            .handler
            .write_setting("activity_exclude_apps".into(), "[]".into())
            .await;
        let kept = harness.activity_prefs.snapshot();
        assert_eq!(kept.exclude_apps, vec!["SENTINEL_APP".to_string()]);
        assert_eq!(kept.exclude_titles, vec!["SENTINEL_TITLE".to_string()]);
        assert_eq!(harness.activity_prefs.generation(), initial_gen + 1);

        let _ = harness
            .handler
            .write_setting("activity_source".into(), "false".into())
            .await;
        let stopped = harness.activity_prefs.snapshot();
        assert!(!stopped.source);
        assert_eq!(stopped.exclude_apps, vec!["SENTINEL_APP".to_string()]);
        assert_eq!(stopped.exclude_titles, vec!["SENTINEL_TITLE".to_string()]);
        assert_eq!(harness.activity_prefs.generation(), initial_gen + 2);

        // write_setting("activity_only", "true") then a second policy write: decoded document restart_required is still true, and effective segment interval is still 77.
        let _ = harness
            .handler
            .write_setting("activity_only".into(), "true".into())
            .await;

        let doc2 = harness
            .handler
            .write_setting("activity_policy".into(), policy_json)
            .await;
        let model2 = decode_control_str(&doc2).unwrap();
        assert_eq!(model2.restart_required, Some(true));
        assert_eq!(model2.effective.as_ref().unwrap().segment_interval, 77);

        // Keeping activity on through the pause is one more choice in the policy,
        // and it takes effect without a restart.
        assert!(!harness.activity_prefs.runs_through_pause());
        let doc3 = harness
            .handler
            .write_setting(
                "activity_policy".into(),
                serde_json::json!({"activity_through_pause": true}).to_string(),
            )
            .await;
        assert!(harness.activity_prefs.runs_through_pause());
        let model3 = decode_control_str(&doc3).unwrap();
        assert!(model3.settings.activity_through_pause);
        assert!(model3.effective.as_ref().unwrap().activity_through_pause);

        harness.shutdown().await;
    }

    mod same_computer_connect {
        use super::*;
        use crate::local_journal::decode_offer;

        const CERT: &str = "cert-pem";

        async fn unpaired_harness(found: bool) -> (TestHarness, Credential) {
            let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", CERT);
            let harness = TestHarness::new(
                None,
                false,
                Arc::new(FakePairer::new(cred.clone())),
                Arc::new(FakeOwnerStarter::default()),
                Arc::new(NoWriteFault),
            )
            .await;
            if found {
                *harness.local_journal.instance.lock().unwrap() = Some(cred.instance_id.clone());
            }
            (harness, cred)
        }

        async fn control(harness: &TestHarness) -> ControlModel {
            decode_control_str(&harness.handler.get_control_state()).unwrap()
        }

        #[tokio::test]
        async fn a_committed_journal_is_offered_with_its_mark_and_nothing_starts() {
            let (harness, cred) = unpaired_harness(true).await;
            let offer = decode_offer(&harness.handler.local_journal_offer().await).unwrap();
            assert_eq!(offer.instance_id, cred.instance_id);
            assert_eq!(
                offer.mark,
                crate::mark_cache::render_spec(&cred.instance_id)
                    .map(MarkRenderDocument::from)
                    .unwrap()
            );
            assert_eq!(harness.pairer.calls.load(Ordering::SeqCst), 0);
            assert_eq!(control(&harness).await.durable, "unpaired");
            assert_eq!(harness.starter.starts.load(Ordering::SeqCst), 0);
        }

        #[tokio::test]
        async fn no_journal_or_one_still_in_first_run_is_silent() {
            let (harness, _) = unpaired_harness(false).await;
            assert_eq!(
                decode_offer(&harness.handler.local_journal_offer().await),
                None
            );
        }

        #[tokio::test]
        async fn an_app_holding_a_pairing_is_offered_nothing_and_doesnt_even_look() {
            let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", CERT);
            for confirmed in [true, false] {
                let harness = TestHarness::new(
                    Some(cred.clone()),
                    confirmed,
                    Arc::new(FakePairer::new(cred.clone())),
                    Arc::new(FakeOwnerStarter::default()),
                    Arc::new(NoWriteFault),
                )
                .await;
                *harness.local_journal.instance.lock().unwrap() = Some(cred.instance_id.clone());
                let before = control(&harness).await;
                assert_eq!(
                    decode_offer(&harness.handler.local_journal_offer().await),
                    None
                );
                assert_eq!(harness.local_journal.reads.load(Ordering::SeqCst), 0);
                let after: ControlModel = decode_control_str(
                    &harness
                        .handler
                        .connect_local_journal(cred.instance_id.clone())
                        .await,
                )
                .unwrap();
                assert_eq!(after.durable, before.durable);
                assert_eq!(harness.pairer.calls.load(Ordering::SeqCst), 0);
            }
        }

        #[tokio::test]
        async fn a_mark_question_open_means_no_offer() {
            let (harness, _) = unpaired_harness(true).await;
            harness
                .handler
                .begin_pairing(TEST_PAIR_LINK.to_string())
                .await;
            assert_eq!(
                decode_offer(&harness.handler.local_journal_offer().await),
                None
            );
        }

        #[cfg(feature = "spl2")]
        #[tokio::test]
        async fn keyed_window_requires_the_new_local_command() {
            let (h, cred) = unpaired_harness(true).await;
            let doc = h.handler.connect_local_journal(cred.instance_id).await;
            assert_eq!(decode_control_str(&doc).unwrap().durable, "unpaired");
            assert_eq!(h.pairer.calls.load(Ordering::SeqCst), 0);
            assert_eq!(h.local_journal.reads.load(Ordering::SeqCst), 0);
            h.shutdown().await;
        }

        #[cfg(not(feature = "spl2"))]
        #[tokio::test]
        async fn one_press_connects_with_no_mark_question() {
            let (harness, cred) = unpaired_harness(true).await;
            let model = decode_control_str(
                &harness
                    .handler
                    .connect_local_journal(cred.instance_id.clone())
                    .await,
            )
            .unwrap();
            assert_eq!(model.durable, "confirmed");
            assert_eq!(model.owner, "running");
            assert!(model.attempt.is_none());
            assert!(model.fault.is_none());
            assert_eq!(harness.pairer.calls.load(Ordering::SeqCst), 1);
            assert_eq!(harness.starter.starts.load(Ordering::SeqCst), 1);
            assert_eq!(harness.check_durable_state_on_root(), "confirmed");
        }

        #[cfg(not(feature = "spl2"))]
        async fn assert_nothing_connected(harness: &TestHarness, model: ControlModel) {
            assert_eq!(model.durable, "unpaired");
            assert_eq!(model.owner, "absent");
            assert_eq!(model.fault.as_deref(), Some("local-connect-failed"));
            assert_eq!(harness.starter.starts.load(Ordering::SeqCst), 0);
            assert_eq!(harness.check_durable_state_on_root(), "unpaired");
        }

        #[cfg(not(feature = "spl2"))]
        #[tokio::test]
        async fn a_failed_proof_connects_nothing_says_so_and_can_be_tried_again() {
            let (harness, cred) = unpaired_harness(true).await;
            harness
                .local_journal
                .authenticated
                .store(false, Ordering::SeqCst);
            let model = decode_control_str(
                &harness
                    .handler
                    .connect_local_journal(cred.instance_id.clone())
                    .await,
            )
            .unwrap();
            assert_nothing_connected(&harness, model).await;
            assert_eq!(harness.pairer.calls.load(Ordering::SeqCst), 1);

            assert!(decode_offer(&harness.handler.local_journal_offer().await).is_some());
            harness
                .local_journal
                .authenticated
                .store(true, Ordering::SeqCst);
            let model = decode_control_str(
                &harness
                    .handler
                    .connect_local_journal(cred.instance_id.clone())
                    .await,
            )
            .unwrap();
            assert_eq!(model.durable, "confirmed");
            assert!(model.fault.is_none());
        }

        #[cfg(not(feature = "spl2"))]
        #[tokio::test]
        async fn a_journal_other_than_the_one_shown_is_never_paired() {
            let (harness, _) = unpaired_harness(true).await;
            let model = decode_control_str(
                &harness
                    .handler
                    .connect_local_journal("not-the-offered-journal".into())
                    .await,
            )
            .unwrap();
            assert_nothing_connected(&harness, model).await;
            assert_eq!(harness.pairer.calls.load(Ordering::SeqCst), 0);
        }

        #[cfg(not(feature = "spl2"))]
        #[tokio::test]
        async fn a_link_reaching_past_this_computer_is_never_paired() {
            let (harness, cred) = unpaired_harness(true).await;
            *harness.local_journal.link.lock().unwrap() =
                Some(crate::local_journal::tests::LAN_PAIR_LINK.to_string());
            let model = decode_control_str(
                &harness
                    .handler
                    .connect_local_journal(cred.instance_id.clone())
                    .await,
            )
            .unwrap();
            assert_nothing_connected(&harness, model).await;
            assert_eq!(harness.pairer.calls.load(Ordering::SeqCst), 0);
        }

        #[cfg(not(feature = "spl2"))]
        #[tokio::test]
        async fn a_credential_whose_key_isnt_the_offered_journals_never_connects() {
            let (harness, cred) = unpaired_harness(true).await;
            let other = "fedcba98-7654-3210-fedc-ba9876543210".to_string();
            *harness.local_journal.instance.lock().unwrap() = Some(other.clone());
            let model =
                decode_control_str(&harness.handler.connect_local_journal(other).await).unwrap();
            assert_nothing_connected(&harness, model).await;
            assert_eq!(harness.pairer.calls.load(Ordering::SeqCst), 1);
            drop(cred);
        }

        #[tokio::test]
        async fn a_pasted_link_to_this_computer_still_asks_the_owner_to_compare() {
            let (harness, _) = unpaired_harness(true).await;
            let model = decode_control_str(
                &harness
                    .handler
                    .begin_pairing(TEST_PAIR_LINK.to_string())
                    .await,
            )
            .unwrap();
            assert_eq!(model.view, SessionView::Pending);
            assert_eq!(model.durable, "unpaired");
            assert_eq!(harness.starter.starts.load(Ordering::SeqCst), 0);
        }
    }

    #[test]
    fn control_document_propagates_screen_start_retrying_and_attention() {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths {
            base_dir: Some(dir.path().to_path_buf()),
            config_dir: Some(dir.path().to_path_buf()),
        };
        let phase = Phase {
            durable: "unpaired".into(),
            owner_status: "absent".into(),
            attempt: None,
            fault: None,
            restart_required: None,
            open_journal: None,
            failed_owner_pairing_id: None,
            current_owner_pairing_id: None,
            pending_instance_id: None,
            #[cfg(feature = "spl2")]
            pairing_ended: false,
        };
        let health = crate::sync_health::derive_health(&Default::default(), 0.0, 600.0);

        let model = |snapshot| {
            let doc = build_control_document(
                &phase, &health, snapshot, &paths, None, None, None, None, None, None,
            );
            decode_control_str(&serialize_control_document(&doc)).unwrap()
        };
        let mut starting_snap = test_snapshot(Mode::Idle, false);
        starting_snap.screen_starting = true;
        let starting_model = model(&starting_snap);
        assert_eq!(starting_model.capture, "idle");
        assert!(!starting_model.capture_attention);
        assert_eq!(
            starting_model
                .screen_start
                .as_ref()
                .map(|d| d.state.as_str()),
            Some("starting")
        );

        let mut retrying_snap = test_snapshot(Mode::Idle, false);
        retrying_snap.screen_start_failure = Some(crate::observer::ScreenStartFailure {
            kind: ScreenStartFailureKind::StartFailed,
            consecutive_failures: 1,
        });
        let retry_model = model(&retrying_snap);
        assert_eq!(retry_model.capture, "idle");
        assert!(!retry_model.capture_attention);
        assert_eq!(
            retry_model.screen_start.as_ref().map(|d| d.state.as_str()),
            Some("retrying")
        );

        let mut missing_snap = test_snapshot(Mode::Idle, false);
        missing_snap.screen_retry_seq = 3;
        missing_snap.screen_start_failure = Some(crate::observer::ScreenStartFailure {
            kind: ScreenStartFailureKind::MissingElements {
                elements: vec!["pipewiresrc".into()],
                pipewire: true,
            },
            consecutive_failures: 1,
        });
        let missing_model = model(&missing_snap);
        assert_eq!(missing_model.capture, "idle");
        assert!(missing_model.capture_attention);
        assert_eq!(missing_model.screen_retry_seq, 3);
        let start = missing_model.screen_start.expect("screen_start populated");
        assert_eq!(start.state, "missing_elements");
        assert_eq!(start.missing_elements, vec!["pipewiresrc".to_string()]);
        assert!(start.pipewire);
    }

    #[tokio::test]
    async fn pair_window_closed_sets_expired_attempt_and_clears_prior_fault() {
        let pairer = Arc::new(FakePairer {
            result: Arc::new(Mutex::new(None)),
            error: Arc::new(Mutex::new(Some(PrivateStateError::PairingFailed))),
            calls: Arc::new(AtomicUsize::new(0)),
            hang: Arc::new(AtomicBool::new(false)),
        });
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness =
            TestHarness::new(None, false, pairer.clone(), starter, Arc::new(NoWriteFault)).await;

        let first = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let first_model = decode_control_str(&first).unwrap();
        assert_eq!(first_model.fault, Some("pair-failed".into()));

        *pairer.error.lock().unwrap() = Some(PrivateStateError::PairWindowClosed);
        let second = harness
            .handler
            .begin_pairing(TEST_PAIR_LINK.to_string())
            .await;
        let second_model = decode_control_str(&second).unwrap();
        assert_eq!(second_model.fault, None);
        assert_eq!(
            second_model.attempt.as_ref().map(|a| a.state.as_str()),
            Some("expired")
        );

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn held_social_join_probe_open_retry_discard_and_isolation() {
        use crate::held_social_join::HeldSocialJoinState;
        use crate::private_link::SocialStatusProbe;

        const SPACE: &str =
            "at:space/did:plc:abcdefghijklmnopqrstuvwx/app.solstone.memory.shared/3lbtb5mvqxk2c";
        let join_path = crate::journal_link::social_join_path(SPACE).unwrap();

        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred.clone()));
        let starter = Arc::new(FakeOwnerStarter::default());
        let mut harness =
            TestHarness::new(Some(cred), true, pairer, starter, Arc::new(NoWriteFault)).await;

        let opened = Arc::new(Mutex::new(Vec::new()));
        let opened_copy = Arc::clone(&opened);
        let fail_open = Arc::new(AtomicBool::new(false));
        let fail_copy = Arc::clone(&fail_open);
        let make_handler = |base: &WindowControlHandler| {
            let opened_copy = Arc::clone(&opened_copy);
            let fail_copy = Arc::clone(&fail_copy);
            base.with_custom_opener(Arc::new(move |target, _| {
                opened_copy.lock().unwrap().push(target.to_owned());
                if fail_copy.load(Ordering::Relaxed) {
                    Err(())
                } else {
                    Ok(())
                }
            }))
        };
        let (_target, cap) = open_journal_fixture("https://journal.example");
        harness.open_journal.install(cap);
        let handler = make_handler(&harness.handler);

        // 1. Clicking a social join link when journal returns 404/501 (NeedsUpdate) holds on disk
        //    and does NOT open /app/experiences/?join=..., and never leaks space_ref in ControlDocument.
        *harness.social_probe_override.lock().unwrap() = Some(SocialStatusProbe::NeedsUpdate);
        let doc = handler.open_journal_at_path(&join_path).await;
        let model = decode_control_str(&doc).unwrap();
        assert_eq!(model.open_journal.as_deref(), Some("social-needs-update"));
        assert_eq!(model.held_social_join.as_deref(), Some("needs-update"));
        assert!(opened.lock().unwrap().is_empty());
        assert!(!doc.contains("abcdefghijklmnopqrstuvwx"));
        assert!(!doc.contains("3lbtb5mvqxk2c"));
        assert!(!format!("{model:?}").contains("abcdefghijklmnopqrstuvwx"));
        assert_eq!(
            crate::held_social_join::load(&harness.state_dir)
                .unwrap()
                .state,
            Some(HeldSocialJoinState::NeedsUpdate)
        );

        // 2. Normal /app/open/... link opens normally and leaves held social invite completely untouched.
        let open_doc = handler
            .open_journal_at_path("/app/open/opaque~090020")
            .await;
        let open_model = decode_control_str(&open_doc).unwrap();
        assert_eq!(open_model.open_journal.as_deref(), Some("opened"));
        assert_eq!(open_model.held_social_join.as_deref(), Some("needs-update"));
        assert_eq!(
            opened.lock().unwrap().last().map(String::as_str),
            Some("https://journal.example/app/open/opaque~090020")
        );
        assert!(crate::held_social_join::load(&harness.state_dir).is_some());

        // 3. Normal `open_journal` ("open journal" button) on NeedsUpdate preserves held invite AND opens `/`.
        let doc = handler.open_journal().await;
        let model = decode_control_str(&doc).unwrap();
        assert_eq!(model.open_journal.as_deref(), Some("opened"));
        assert_eq!(model.held_social_join.as_deref(), Some("needs-update"));
        assert_eq!(
            opened.lock().unwrap().last().map(String::as_str),
            Some("https://journal.example")
        );
        assert!(crate::held_social_join::load(&harness.state_dir).is_some());

        // A number pressed on Home opens `/` and never reaches for the invite, which
        // would be ready to open now. 0 and 10 are not views.
        *harness.social_probe_override.lock().unwrap() = Some(SocialStatusProbe::Supported);
        let before = opened.lock().unwrap().len();
        for (number, opens) in [(0, 0), (10, 0), (3, 1)] {
            let doc = handler.open_journal_view(number, "token").await;
            let model = decode_control_str(&doc).unwrap();
            assert_eq!(model.held_social_join.as_deref(), Some("needs-update"));
            assert_eq!(opened.lock().unwrap().len(), before + opens);
        }
        // One that can't open says so.
        fail_open.store(true, Ordering::Relaxed);
        let model = decode_control_str(&handler.open_journal_view(3, "token").await).unwrap();
        assert_eq!(model.open_journal.as_deref(), Some("unavailable"));
        fail_open.store(false, Ordering::Relaxed);
        assert_eq!(
            opened.lock().unwrap().last().map(String::as_str),
            Some("https://journal.example")
        );
        assert!(crate::held_social_join::load(&harness.state_dir).is_some());

        // 4. Normal `open_journal` on 302 (NotReady) preserves held invite (updated to not-ready) AND opens `/`.
        *harness.social_probe_override.lock().unwrap() = Some(SocialStatusProbe::NotReady);
        let doc = handler.open_journal().await;
        let model = decode_control_str(&doc).unwrap();
        assert_eq!(model.open_journal.as_deref(), Some("opened"));
        assert_eq!(model.held_social_join.as_deref(), Some("not-ready"));
        assert_eq!(
            opened.lock().unwrap().last().map(String::as_str),
            Some("https://journal.example")
        );
        assert_eq!(
            crate::held_social_join::load(&harness.state_dir)
                .unwrap()
                .state,
            Some(HeldSocialJoinState::NotReady)
        );

        // 5. `retry_held_invite` on Unreachable keeps prior `not-ready` state on disk and reports `social-unreachable`.
        let count_before = opened.lock().unwrap().len();
        *harness.social_probe_override.lock().unwrap() = Some(SocialStatusProbe::Unreachable);
        let doc = handler.retry_held_invite().await;
        let model = decode_control_str(&doc).unwrap();
        assert_eq!(model.open_journal.as_deref(), Some("social-unreachable"));
        assert_eq!(model.held_social_join.as_deref(), Some("not-ready"));
        assert_eq!(opened.lock().unwrap().len(), count_before);

        // 6. Normal `open_journal` on Unreachable preserves held invite and returns `unavailable`.
        let doc = handler.open_journal().await;
        let model = decode_control_str(&doc).unwrap();
        assert_eq!(model.open_journal.as_deref(), Some("unavailable"));
        assert_eq!(model.held_social_join.as_deref(), Some("not-ready"));
        assert_eq!(opened.lock().unwrap().len(), count_before);

        // 7. Held invite survives daemon restart.
        harness.restart().await;
        let (_target2, cap2) = open_journal_fixture("https://journal.example");
        harness.open_journal.install(cap2);
        let handler = make_handler(&harness.handler);
        let after_restart = decode_control_str(&handler.get_control_state()).unwrap();
        assert_eq!(after_restart.held_social_join.as_deref(), Some("not-ready"));

        // 8. Normal `open_journal` on 200 (Supported) when browser launch fails keeps held invite on disk.
        *harness.social_probe_override.lock().unwrap() = Some(SocialStatusProbe::Supported);
        fail_open.store(true, Ordering::Relaxed);
        let doc = handler.open_journal().await;
        let model = decode_control_str(&doc).unwrap();
        assert_eq!(model.open_journal.as_deref(), Some("unavailable"));
        assert!(crate::held_social_join::load(&harness.state_dir).is_some());

        // 9. Normal `open_journal` on 200 (Supported) auto-replays `/app/experiences/?join=...` and clears disk!
        fail_open.store(false, Ordering::Relaxed);
        let doc = handler.open_journal().await;
        let model = decode_control_str(&doc).unwrap();
        assert_eq!(model.open_journal.as_deref(), Some("opened"));
        assert_eq!(model.held_social_join, None);
        assert_eq!(
            opened.lock().unwrap().last().map(String::as_str),
            Some(format!("https://journal.example{join_path}").as_str())
        );
        assert_eq!(crate::held_social_join::load(&harness.state_dir), None);

        // 10. `discard_held_invite` clears persisted held invite and state.
        *harness.social_probe_override.lock().unwrap() = Some(SocialStatusProbe::NotReady);
        let held_doc = handler.open_journal_at_path(&join_path).await;
        assert_eq!(
            decode_control_str(&held_doc)
                .unwrap()
                .held_social_join
                .as_deref(),
            Some("not-ready")
        );
        assert!(crate::held_social_join::load(&harness.state_dir).is_some());

        let discarded = handler.discard_held_invite().await;
        let discarded_model = decode_control_str(&discarded).unwrap();
        assert_eq!(discarded_model.held_social_join, None);
        assert_eq!(discarded_model.open_journal, None);
        assert_eq!(crate::held_social_join::load(&harness.state_dir), None);

        // 11. `retry_held_invite` replays and clears when journal updates to 200.
        *harness.social_probe_override.lock().unwrap() = Some(SocialStatusProbe::NeedsUpdate);
        let _ = handler.open_journal_at_path(&join_path).await;
        *harness.social_probe_override.lock().unwrap() = Some(SocialStatusProbe::Supported);
        let retried = handler.retry_held_invite().await;
        let retried_model = decode_control_str(&retried).unwrap();
        assert_eq!(retried_model.open_journal.as_deref(), Some("opened"));
        assert_eq!(retried_model.held_social_join, None);
        assert_eq!(crate::held_social_join::load(&harness.state_dir), None);
        assert_eq!(
            opened.lock().unwrap().last().map(String::as_str),
            Some(format!("https://journal.example{join_path}").as_str())
        );

        harness.shutdown().await;
    }

    #[tokio::test]
    async fn social_join_while_unpaired_persists_until_paired_and_replayed() {
        use crate::private_link::SocialStatusProbe;

        const SPACE: &str =
            "at:space/did:plc:abcdefghijklmnopqrstuvwx/app.solstone.memory.shared/3lbtb5mvqxk2e";
        let join_path = crate::journal_link::social_join_path(SPACE).unwrap();

        let cred = sample_valid_credential("cert-pem-bytes");
        let pairer = Arc::new(FakePairer::new(cred));
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(None, false, pairer, starter, Arc::new(NoWriteFault)).await;
        let opened = Arc::new(Mutex::new(Vec::new()));
        let opened_copy = Arc::clone(&opened);
        let handler = harness
            .handler
            .with_custom_opener(Arc::new(move |target, _| {
                opened_copy.lock().unwrap().push(target.to_owned());
                Ok(())
            }));

        // Unpaired click persists invite on disk as "pending" and returns not-confirmed.
        let doc = handler.open_journal_at_path(&join_path).await;
        let model = decode_control_str(&doc).unwrap();
        assert_eq!(model.open_journal.as_deref(), Some("not-confirmed"));
        assert_eq!(model.held_social_join.as_deref(), Some("pending"));
        assert!(opened.lock().unwrap().is_empty());
        assert!(crate::held_social_join::load(&harness.state_dir).is_some());

        // Pair and confirm; held invite survives pairing.
        let pairing = handler.begin_pairing(TEST_PAIR_LINK.to_owned()).await;
        let attempt = decode_control_str(&pairing).unwrap().attempt.unwrap();
        let confirmed = handler
            .answer_pairing(attempt.id, attempt.pairing_id, true)
            .await;
        assert_eq!(
            decode_control_str(&confirmed)
                .unwrap()
                .held_social_join
                .as_deref(),
            Some("pending")
        );

        // Once paired, `open_journal` probes and replays on 200.
        let (_target, cap) = open_journal_fixture("https://journal.example");
        harness.open_journal.install(cap);
        *harness.social_probe_override.lock().unwrap() = Some(SocialStatusProbe::Supported);
        let replayed = handler.open_journal().await;
        let replayed_model = decode_control_str(&replayed).unwrap();
        assert_eq!(replayed_model.open_journal.as_deref(), Some("opened"));
        assert_eq!(replayed_model.held_social_join, None);
        assert_eq!(crate::held_social_join::load(&harness.state_dir), None);
        assert_eq!(
            opened.lock().unwrap().as_slice(),
            [format!("https://journal.example{join_path}")]
        );

        harness.shutdown().await;
    }

    struct FailAfterNthWrite {
        remaining: AtomicUsize,
    }

    impl DurableWriteFault for FailAfterNthWrite {
        fn before(&self, stage: DurableWriteStage) -> io::Result<()> {
            if stage == DurableWriteStage::Rename
                && self.remaining.fetch_sub(1, Ordering::SeqCst) == 0
            {
                return Err(io::Error::other("injected post-credential fault"));
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn gui_pairing_replacement_and_partial_commit_fault_teardown_origin() {
        let old_cred = sample_valid_credential("old-gui-cert");
        let new_cred = sample_valid_credential("new-gui-cert");
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(old_cred.clone()),
            true,
            Arc::new(FakePairer::new(new_cred.clone())),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;

        let old_id = compute_pairing_id(&old_cred.client_cert_pem);
        let old_key = journal_identity_key(&old_cred);
        let seeded =
            crate::journal_origin::prepare_for_pairing(&harness.config_root, &old_id, &old_key)
                .unwrap();
        let (_target, cap) = open_journal_fixture("https://journal.example");
        harness.open_journal.install(cap);

        let begin = harness.handler.begin_pairing(TEST_PAIR_LINK.into()).await;
        let att = decode_control_str(&begin).unwrap().attempt.unwrap();
        let _ = harness
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;

        assert!(
            starter.states.lock().unwrap()[0]
                .shutdown
                .load(Ordering::SeqCst)
        );
        assert!(!harness.open_journal.available());
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&harness.config_root),
            None
        );
        assert!(!seeded.data_dir.exists());
        harness.shutdown().await;

        // Post-persist fault (begin_pairing_commit Rename=0 ok, persist_credential Rename=1 ok,
        // write_pairing_answer Rename=2 fails) wipes prior origin and clears current_owner_pairing_id.
        let starter_fault = Arc::new(FakeOwnerStarter::default());
        let post_fault = Arc::new(FailAfterNthWrite {
            remaining: AtomicUsize::new(2),
        });
        let harness_fault = TestHarness::new(
            Some(old_cred.clone()),
            true,
            Arc::new(FakePairer::new(new_cred.clone())),
            starter_fault,
            post_fault,
        )
        .await;
        let seeded_fault = crate::journal_origin::prepare_for_pairing(
            &harness_fault.config_root,
            &old_id,
            &old_key,
        )
        .unwrap();
        let begin = harness_fault
            .handler
            .begin_pairing(TEST_PAIR_LINK.into())
            .await;
        let att = decode_control_str(&begin).unwrap().attempt.unwrap();
        let reply = harness_fault
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;
        let model = decode_control_str(&reply).unwrap();
        assert_eq!(model.fault.as_deref(), Some("commit-failed"));
        assert_eq!(model.owner, "absent");
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&harness_fault.config_root),
            None
        );
        assert!(!seeded_fault.data_dir.exists());
        harness_fault.shutdown().await;

        // Pre-begin_pairing_commit read fault (corrupt pairing-answer.json) leaves untouched origin intact.
        let starter_pre = Arc::new(FakeOwnerStarter::default());
        let harness_pre = TestHarness::new(
            Some(old_cred),
            true,
            Arc::new(FakePairer::new(new_cred)),
            starter_pre,
            Arc::new(NoWriteFault),
        )
        .await;
        let seeded_pre =
            crate::journal_origin::prepare_for_pairing(&harness_pre.config_root, &old_id, &old_key)
                .unwrap();
        let begin = harness_pre
            .handler
            .begin_pairing(TEST_PAIR_LINK.into())
            .await;
        let att = decode_control_str(&begin).unwrap().attempt.unwrap();
        fs::remove_file(harness_pre.config_root.join(PAIRING_ANSWER_FILENAME)).unwrap();
        std::os::unix::fs::symlink(
            harness_pre.config_root.join("missing-target"),
            harness_pre.config_root.join(PAIRING_ANSWER_FILENAME),
        )
        .unwrap();
        let reply = harness_pre
            .handler
            .answer_pairing(att.id, att.pairing_id, true)
            .await;
        assert_eq!(
            decode_control_str(&reply).unwrap().fault.as_deref(),
            Some("commit-failed")
        );
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&harness_pre.config_root),
            Some(seeded_pre.store_id)
        );
        harness_pre.shutdown().await;
    }

    #[tokio::test]
    async fn terminal_revocation_closes_journal_and_wipes_origin_once_per_association_epoch() {
        let cred = sample_valid_credential("revoked-cert");
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);
        let identity_key = journal_identity_key(&cred);
        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(cred),
            true,
            Arc::new(FakePairer::new(sample_valid_credential("next-cert"))),
            starter,
            Arc::new(NoWriteFault),
        )
        .await;

        let seeded = crate::journal_origin::prepare_for_pairing(
            &harness.config_root,
            &pairing_id,
            &identity_key,
        )
        .unwrap();
        let (_target, cap) = open_journal_fixture("https://journal.example");
        harness.open_journal.install(cap);
        assert!(harness.open_journal.available());

        // Publish TerminalRevocation and synchronize through a supervisor command.
        harness
            .upload
            .link_facts()
            .publish(LinkFact::TerminalRevocation);
        assert!(harness.upload.link_facts().is_terminally_revoked());
        let _ = harness.handler.open_journal().await;

        assert!(!harness.open_journal.available());
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&harness.config_root),
            None
        );
        assert!(!seeded.data_dir.exists());

        // Re-publishing within the same association_epoch
        // must not re-run forget on a canary origin record.
        let canary =
            crate::journal_origin::prepare_for_pairing(&harness.config_root, "canary", "canary:01")
                .unwrap();
        harness
            .upload
            .link_facts()
            .publish(LinkFact::TransportUnavailable);
        let _ = harness.handler.open_journal().await;
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&harness.config_root),
            Some(canary.store_id)
        );
        harness.shutdown().await;
    }

    #[tokio::test]
    async fn terminal_revocation_published_during_start_owner_is_not_missed() {
        struct RevokingStarter;
        impl OwnerStarter for RevokingStarter {
            fn start_owner(
                &self,
                _lock: PrivateStateLock,
                credential: &Credential,
                _stream: &str,
                link_facts: LinkFacts,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<Box<dyn ManagedOwner>, PrivateStateError>,
                        > + Send,
                >,
            > {
                let cred = credential.clone();
                let facts = link_facts.clone();
                Box::pin(async move {
                    facts.publish(LinkFact::TerminalRevocation);
                    let (_target, cap) = open_journal_fixture("https://journal.example");
                    // Keep target alive via leaked Box? Better: install through harness.
                    let _ = cap;
                    Ok(Box::new(FakeOwner {
                        state: Arc::new(FakeOwnerState {
                            fenced: Arc::new(AtomicBool::new(false)),
                            shutdown: Arc::new(AtomicBool::new(false)),
                            shutdown_fails: Arc::new(AtomicBool::new(false)),
                            credential: cred,
                            link_facts: facts,
                        }),
                        open_journal_cap: None,
                    }) as Box<dyn ManagedOwner>)
                })
            }
        }

        let temp = tempdir().unwrap();
        let config_root = temp.path().join("config");
        let state_dir = temp.path().join("state");
        fs::create_dir_all(&config_root).unwrap();
        fs::create_dir_all(&state_dir).unwrap();
        let cred = sample_valid_credential("pre-select-revoked");
        let pairing_id = compute_pairing_id(&cred.client_cert_pem);
        let identity = journal_identity_key(&cred);
        crate::private_link::persist_credential(&config_root, &cred).unwrap();
        crate::journal_mark::write_pairing_answer(&config_root, &pairing_id).unwrap();
        let seeded =
            crate::journal_origin::prepare_for_pairing(&config_root, &pairing_id, &identity)
                .unwrap();

        let daemon_lock = PrivateStateLock::acquire(&config_root).unwrap();
        let supervisor_lock = daemon_lock.try_clone().unwrap();
        let config_paths = ConfigPaths {
            config_dir: Some(config_root.clone()),
            base_dir: Some(temp.path().to_path_buf()),
        };
        let cfg = crate::config::resolve_config_paths(&config_paths);
        let upload = Arc::new(UploadClient::new(
            &cfg,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        let open_journal = OpenJournalAccess::default();
        let (_target, cap) = open_journal_fixture("https://journal.example");
        open_journal.install(cap);
        let shutdown_notify = Arc::new(tokio::sync::Notify::new());
        let facts = Arc::new(Mutex::new(SyncFacts::default()));
        let health = Arc::new(Mutex::new(crate::sync_health::derive_health(
            &Default::default(),
            0.0,
            600.0,
        )));
        let snapshot = Arc::new(Mutex::new(test_snapshot(Mode::Idle, false)));
        let sync_reset =
            SyncResetHandle::new_for_test(Arc::clone(&facts), upload.link_facts(), state_dir);
        let (supervisor, handler) = WindowControlSupervisor::new(
            supervisor_lock,
            upload,
            config_paths,
            "desktop".into(),
            true,
            open_journal.clone(),
            Arc::clone(&shutdown_notify),
            None,
            sync_reset,
            Arc::new(ManualClock::new()),
            "host".into(),
            Arc::new(RevokingStarter),
            Arc::new(FakePairer::new(sample_valid_credential("unused"))),
            Arc::new(NoWriteFault),
            health,
            snapshot,
            Arc::new(Mutex::new(None)),
            None,
            None,
            Arc::new(Mutex::new(None)),
            Arc::new(FakeLocalJournal::absent()),
        );
        let task = tokio::spawn(supervisor.run());
        let _ = handler.open_journal().await;

        assert!(!open_journal.available());
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&config_root),
            None
        );
        assert!(!seeded.data_dir.exists());

        shutdown_notify.notify_one();
        let _ = task.await;
    }

    #[tokio::test]
    async fn startup_reconciles_origin_for_unpaired_held_and_unreadable_states() {
        // Unpaired wipes stale origin.
        let temp_unpaired = tempdir().unwrap();
        let stale =
            crate::journal_origin::prepare_for_pairing(temp_unpaired.path(), "stale", "stale:01")
                .unwrap();
        reconcile_origin_for_non_confirmed(temp_unpaired.path(), "test-unpaired").await;
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(temp_unpaired.path()),
            None
        );
        assert!(!stale.data_dir.exists());

        // Held pairing wipes stale origin.
        let temp_held = tempdir().unwrap();
        let cred = sample_valid_credential("held-startup-cert");
        crate::private_link::persist_credential(temp_held.path(), &cred).unwrap();
        crate::journal_mark::store_answer(temp_held.path(), "", &NoWriteFault).unwrap();
        let stale_held =
            crate::journal_origin::prepare_for_pairing(temp_held.path(), "stale", "stale:01")
                .unwrap();
        reconcile_origin_for_non_confirmed(temp_held.path(), "test-held").await;
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(temp_held.path()),
            None
        );
        assert!(!stale_held.data_dir.exists());

        // Unreadable credential with empty pairing-answer.json preserves active origin and drains orphans.
        let temp_err = tempdir().unwrap();
        fs::write(temp_err.path().join(CREDENTIALS_FILENAME), b"{corrupt").unwrap();
        crate::journal_mark::store_answer(temp_err.path(), "", &NoWriteFault).unwrap();
        let active =
            crate::journal_origin::prepare_for_pairing(temp_err.path(), "live", "live:01").unwrap();
        let orphan = temp_err
            .path()
            .join(crate::journal_origin::VIEWER_STORAGE_DIRNAME)
            .join("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        fs::create_dir(&orphan).unwrap();
        reconcile_origin_for_non_confirmed(temp_err.path(), "test-unreadable").await;
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(temp_err.path()),
            Some(active.store_id)
        );
        assert!(active.data_dir.exists());
        assert!(!orphan.exists());
    }

    #[tokio::test]
    async fn recheck_reconciles_cross_process_mutations_and_guards_errors_and_failed_stop() {
        let cred_a = sample_valid_credential("recheck-a");
        let id_a = compute_pairing_id(&cred_a.client_cert_pem);
        let key_a = journal_identity_key(&cred_a);
        let cred_b = sample_valid_credential("recheck-b");
        let id_b = compute_pairing_id(&cred_b.client_cert_pem);

        let starter = Arc::new(FakeOwnerStarter::default());
        let harness = TestHarness::new(
            Some(cred_a.clone()),
            true,
            Arc::new(FakePairer::new(cred_b.clone())),
            starter.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        let seeded_a =
            crate::journal_origin::prepare_for_pairing(&harness.config_root, &id_a, &key_a)
                .unwrap();

        // 1. Same-pairing credential rewrite (e.g. token refresh) keeps owner and origin intact.
        let mut refreshed = cred_a.clone();
        refreshed.device_token = Some("refreshed-token".into());
        crate::private_link::persist_credential(&harness.config_root, &refreshed).unwrap();
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        let _ = harness.handler.open_journal().await;
        assert!(
            !starter.states.lock().unwrap()[0]
                .shutdown
                .load(Ordering::SeqCst)
        );
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&harness.config_root),
            Some(seeded_a.store_id.clone())
        );

        // 2. Corrupt credentials.json while running preserves owner and origin, drains orphans.
        let orphan = harness
            .config_root
            .join(crate::journal_origin::VIEWER_STORAGE_DIRNAME)
            .join("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        fs::create_dir(&orphan).unwrap();
        fs::write(harness.config_root.join(CREDENTIALS_FILENAME), b"{bad").unwrap();
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        let _ = harness.handler.open_journal().await;
        assert!(
            !starter.states.lock().unwrap()[0]
                .shutdown
                .load(Ordering::SeqCst)
        );
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&harness.config_root),
            Some(seeded_a.store_id.clone())
        );
        assert!(!orphan.exists());

        // 3. Cross-process replacement to a new confirmed pairing stops old owner, wipes origin, starts new owner.
        crate::private_link::persist_credential(&harness.config_root, &cred_b).unwrap();
        crate::journal_mark::write_pairing_answer(&harness.config_root, &id_b).unwrap();
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        let _ = harness.handler.open_journal().await;
        assert!(
            starter.states.lock().unwrap()[0]
                .shutdown
                .load(Ordering::SeqCst)
        );
        assert_eq!(starter.starts.load(Ordering::SeqCst), 2);
        assert!(!seeded_a.data_dir.exists());

        // 4. Cross-process unconfirm (pairing-answer cleared to "") stops owner and wipes origin.
        let key_b = journal_identity_key(&cred_b);
        let seeded_b =
            crate::journal_origin::prepare_for_pairing(&harness.config_root, &id_b, &key_b)
                .unwrap();
        let (_target, cap) = open_journal_fixture("https://journal.example");
        harness.open_journal.install(cap);
        crate::journal_mark::store_answer(&harness.config_root, "", &NoWriteFault).unwrap();
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        let _ = harness.handler.open_journal().await;
        assert!(
            starter.states.lock().unwrap()[1]
                .shutdown
                .load(Ordering::SeqCst)
        );
        assert!(!harness.open_journal.available());
        assert!(!seeded_b.data_dir.exists());
        assert_eq!(
            decode_control_str(&harness.handler.get_control_state())
                .unwrap()
                .durable,
            "held"
        );

        // 5. While idle with empty pairing-answer.json and corrupt credentials.json, active origin is preserved.
        let seeded_idle =
            crate::journal_origin::prepare_for_pairing(&harness.config_root, &id_b, &key_b)
                .unwrap();
        fs::write(harness.config_root.join(CREDENTIALS_FILENAME), b"{bad").unwrap();
        harness
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        let _ = harness.handler.open_journal().await;
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(&harness.config_root),
            Some(seeded_idle.store_id)
        );
        harness.shutdown().await;

        // 6. Cross-process removal stops running owner and wipes origin.
        let starter_rm = Arc::new(FakeOwnerStarter::default());
        let harness_rm = TestHarness::new(
            Some(cred_a.clone()),
            true,
            Arc::new(FakePairer::new(cred_b.clone())),
            starter_rm.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        let seeded_rm =
            crate::journal_origin::prepare_for_pairing(&harness_rm.config_root, &id_a, &key_a)
                .unwrap();
        fs::remove_file(harness_rm.config_root.join(CREDENTIALS_FILENAME)).unwrap();
        harness_rm
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        let _ = harness_rm.handler.open_journal().await;
        assert!(
            starter_rm.states.lock().unwrap()[0]
                .shutdown
                .load(Ordering::SeqCst)
        );
        assert!(harness_rm.upload.capability().is_none());
        assert!(!seeded_rm.data_dir.exists());
        assert_eq!(
            decode_control_str(&harness_rm.handler.get_control_state())
                .unwrap()
                .durable,
            "unpaired"
        );
        harness_rm.shutdown().await;

        // 7. Failed old.shutdown().await sets activation_blocked and does NOT start replacement owner.
        let starter_fail = Arc::new(FakeOwnerStarter::default());
        let harness_fail = TestHarness::new(
            Some(cred_a),
            true,
            Arc::new(FakePairer::new(cred_b.clone())),
            starter_fail.clone(),
            Arc::new(NoWriteFault),
        )
        .await;
        starter_fail.states.lock().unwrap()[0]
            .shutdown_fails
            .store(true, Ordering::SeqCst);
        crate::private_link::persist_credential(&harness_fail.config_root, &cred_b).unwrap();
        crate::journal_mark::write_pairing_answer(&harness_fail.config_root, &id_b).unwrap();
        harness_fail
            .clock
            .advance_and_yield(JOURNAL_MARK_RECHECK_INTERVAL)
            .await;
        let _ = harness_fail.handler.open_journal().await;
        assert_eq!(starter_fail.starts.load(Ordering::SeqCst), 1);
        let model = decode_control_str(&harness_fail.handler.get_control_state()).unwrap();
        assert_eq!(model.owner, "failed");
        assert_eq!(model.fault.as_deref(), Some("owner-stop-failed"));
        harness_fail.shutdown().await;
    }

    #[test]
    fn valid_journal_path_admits_the_two_notice_history_shapes() {
        let id = "0123456789abcdef0123456789abcdef";
        assert!(valid_journal_path("/app/notifications/"));
        assert!(valid_journal_path(&format!("/app/notifications/{id}")));
        assert!(valid_journal_path("/app/sources/"));
        assert!(!valid_journal_path("/app/sources/../settings"));
        for bad in [
            "/app/notifications",
            "/app/notifications/ready.json",
            "/app/notifications/abc",
            &format!("/app/notifications/{id}aa"),
            "/app/notifications/0123456789ABCDEF0123456789ABCDEF",
            "/app/notifications/?x=1",
            &format!("/app/notifications/{id}?x=1"),
            "/app/notifications/#x",
            "/app/notifications/../settings",
        ] {
            assert!(!valid_journal_path(bad), "{bad}");
        }
    }

    #[test]
    fn apply_activity_status_sets_clears_activity_fault_and_preserves_unrelated_fault() {
        let fault = Arc::new(crate::activity_source::ActivityFault::new());
        let fault_slot = Mutex::new(Some(Arc::clone(&fault)));
        let cap_slot = Mutex::new(None);
        let mut route = None;
        let mut phase = Phase {
            durable: "paired".into(),
            owner_status: "running".into(),
            attempt: None,
            fault: None,
            restart_required: None,
            open_journal: None,
            failed_owner_pairing_id: None,
            current_owner_pairing_id: None,
            pending_instance_id: None,
            #[cfg(feature = "spl2")]
            pairing_ended: false,
        };

        // Recording a write error surfaces ACTIVITY_FAULT in phase.fault.
        fault.record_write_error();
        apply_activity_status(&mut phase, &fault_slot, &cap_slot, &mut route);
        assert_eq!(
            phase.fault.as_deref(),
            Some(crate::activity_source::ACTIVITY_FAULT)
        );

        // Clearing ActivityFault unlatches ACTIVITY_FAULT in phase.fault.
        fault.clear();
        apply_activity_status(&mut phase, &fault_slot, &cap_slot, &mut route);
        assert_eq!(phase.fault, None);

        // Unrelated faults stay untouched when ActivityFault is clear.
        phase.fault = Some("owner-stop-failed".into());
        apply_activity_status(&mut phase, &fault_slot, &cap_slot, &mut route);
        assert_eq!(phase.fault.as_deref(), Some("owner-stop-failed"));
    }

    #[tokio::test]
    async fn write_setting_journal_notice_alerts_applies_live_and_rejects_invalid() {
        struct RecordingLive {
            alerts: Mutex<Vec<bool>>,
        }
        impl LiveSettings for RecordingLive {
            fn terminal(&self, _enabled: bool) {}
            fn desktop_capture(&self, _enabled: bool) {}
            fn audio_available(&self) -> Option<bool> {
                Some(false)
            }
            fn journal_notice_alerts(&self, enabled: bool) {
                self.alerts.lock().unwrap().push(enabled);
            }
            fn pause(&self, _minutes: Option<u64>) -> bool {
                true
            }
            fn resume(&self) -> bool {
                true
            }
        }

        let temp_dir = tempfile::tempdir().unwrap();
        let config_root = temp_dir.path().join("config");
        let state_dir = temp_dir.path().join("state");
        fs::create_dir_all(&config_root).unwrap();
        fs::create_dir_all(&state_dir).unwrap();
        let config_paths = ConfigPaths {
            config_dir: Some(config_root.clone()),
            base_dir: Some(temp_dir.path().to_path_buf()),
        };

        // Non-boolean value on disk degrades to false while keeping saved_available == true.
        fs::write(
            config_root.join("config.json"),
            r#"{"config_version":1,"journal_notice_alerts":"true"}"#,
        )
        .unwrap();
        let (saved_nonbool, available) = read_saved_settings(&config_paths);
        assert!(available);
        assert!(!saved_nonbool.journal_notice_alerts);

        let daemon_lock = PrivateStateLock::acquire(&config_root).unwrap();
        let supervisor_lock = daemon_lock.try_clone().unwrap();
        let clock = ManualClock::new();
        let health = Arc::new(Mutex::new(crate::sync_health::derive_health(
            &Default::default(),
            0.0,
            600.0,
        )));
        let snapshot = Arc::new(Mutex::new(test_snapshot(Mode::Idle, false)));
        let effective_settings = Arc::new(Mutex::new(Some(default_settings_doc())));
        let config = crate::config::resolve_config_paths(&config_paths);
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        let sync_facts = Arc::new(Mutex::new(SyncFacts::default()));
        let sync_reset =
            SyncResetHandle::new_for_test(Arc::clone(&sync_facts), upload.link_facts(), state_dir);
        let shutdown_notify = Arc::new(tokio::sync::Notify::new());
        let (supervisor, handler) = WindowControlSupervisor::new(
            supervisor_lock,
            upload,
            config_paths.clone(),
            "test-stream".into(),
            true,
            OpenJournalAccess::default(),
            Arc::clone(&shutdown_notify),
            None,
            sync_reset,
            Arc::new(clock),
            "test-device".into(),
            Arc::new(FakeOwnerStarter::default()) as Arc<dyn OwnerStarter>,
            Arc::new(FakePairer::hanging()) as Arc<dyn Pairer>,
            Arc::new(NoWriteFault),
            health,
            snapshot,
            Arc::clone(&effective_settings),
            None,
            None,
            Arc::new(Mutex::new(None)),
            Arc::new(FakeLocalJournal::absent()) as Arc<dyn LocalJournal>,
        );
        let live = Arc::new(RecordingLive {
            alerts: Mutex::new(Vec::new()),
        });
        supervisor.attach_live_settings(Arc::clone(&live) as Arc<dyn LiveSettings>);
        let poll = || decode_control_str(&handler.get_control_state()).unwrap();
        assert_eq!(poll().audio_available, Some(false));
        supervisor.status.snapshot.lock().unwrap().session = SessionPresence::NotActive;
        assert_eq!(poll().audio_available, Some(true));
        supervisor.status.snapshot.lock().unwrap().session = SessionPresence::Live;
        let task = tokio::spawn(supervisor.run());
        tokio::task::yield_now().await;

        // Invalid boolean value returns invalid-setting without calling live or mutating effective.
        let bad_reply = handler
            .write_setting("journal_notice_alerts".into(), "bogus".into())
            .await;
        let bad_model = decode_control_str(&bad_reply).unwrap();
        assert_eq!(bad_model.fault.as_deref(), Some("invalid-setting"));
        assert!(live.alerts.lock().unwrap().is_empty());
        assert!(
            !effective_settings
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .journal_notice_alerts
        );

        // Valid write persists to resolved config_paths, invokes LiveSettings, updates effective,
        // and does not mark restart_required.
        let ok_reply = handler
            .write_setting("journal_notice_alerts".into(), "true".into())
            .await;
        let ok_model = decode_control_str(&ok_reply).unwrap();
        assert_eq!(ok_model.fault, None);
        assert_eq!(ok_model.audio_available, Some(false));
        assert_eq!(ok_model.restart_required, None);
        assert!(ok_model.settings.journal_notice_alerts);
        assert_eq!(
            ok_model.effective.as_ref().map(|e| e.journal_notice_alerts),
            Some(true)
        );
        assert_eq!(*live.alerts.lock().unwrap(), vec![true]);
        assert!(crate::config::journal_notice_alerts_enabled(&config_paths));

        let (off, on) = tokio::join!(
            handler.write_setting("journal_notice_alerts".into(), "false".into()),
            handler.write_setting("journal_notice_alerts".into(), "true".into())
        );
        for (reply, expected) in [(off, false), (on, true)] {
            let doc = decode_control_str(&reply).unwrap();
            assert!(doc.fault.is_none());
            assert_eq!(doc.settings.journal_notice_alerts, expected);
            assert_eq!(doc.effective.unwrap().journal_notice_alerts, expected);
        }
        let current = poll();
        let last = *live.alerts.lock().unwrap().last().unwrap();
        assert_eq!(current.settings.journal_notice_alerts, last);
        assert_eq!(current.effective.unwrap().journal_notice_alerts, last);

        shutdown_notify.notify_one();
        let _ = task.await;
    }

    #[test]
    fn standalone_control_reads_stored_health_without_delivery_facts() {
        let dir = tempfile::tempdir().unwrap();
        let mut handler = WindowControlHandler::default();
        let inner = Arc::get_mut(&mut handler.inner).unwrap();
        inner.config_paths = ConfigPaths {
            config_dir: Some(dir.path().to_owned()),
            base_dir: Some(dir.path().to_owned()),
        };
        inner.status.health.lock().unwrap().dbus = "waiting".into();
        let doc = decode_control_str(&handler.get_control_state()).unwrap();
        assert_eq!(doc.health, "waiting");
        assert!(doc.saved_available);
        assert!(doc.effective.is_none());
        assert!(doc.queue_count.is_none());
        assert!(doc.last_delivery.is_none());
        assert!(doc.waiting_sources.is_empty());
    }

    #[test]
    fn get_control_state_and_assemble_current_sample_waiting_sources_once() {
        use crate::observer::Clock;
        use crate::terminal::takeover_state::{self, Continuity, Phase, RootRecord, TakeoverState};

        let temp_dir = tempfile::tempdir().unwrap();
        let config_root = temp_dir.path().join("config");
        let state_dir = temp_dir.path().join("state");
        fs::create_dir_all(&config_root).unwrap();
        fs::create_dir_all(&state_dir).unwrap();

        let legacy_root = temp_dir.path().join("legacy");
        let mut roots = std::collections::BTreeMap::new();
        roots.insert(
            legacy_root.clone(),
            RootRecord {
                recovered: true,
                problem: None,
                held: 0,
                problem_paths: Vec::new(),
                waiting: 4,
            },
        );
        takeover_state::save(
            &state_dir,
            &TakeoverState {
                phase: Phase::Done,
                data_roots: vec![legacy_root],
                roots,
                continuity: Some(Continuity::Adopted),
                ..TakeoverState::default()
            },
        )
        .unwrap();

        let config_paths = ConfigPaths {
            config_dir: Some(config_root.clone()),
            base_dir: Some(temp_dir.path().to_path_buf()),
        };
        let daemon_lock = PrivateStateLock::acquire(&config_root).unwrap();
        let supervisor_lock = daemon_lock.try_clone().unwrap();
        let config = crate::config::resolve_config_paths(&config_paths);
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        upload.publish_link_fact(LinkFact::CarrierProven);
        upload.publish_link_fact(LinkFact::ObserverRegistered);
        let now_wall = SystemClock::new().wall_seconds();
        let sync_facts = Arc::new(Mutex::new(SyncFacts {
            last_successful_contact: Some(now_wall),
            last_successful_sync: Some(now_wall),
            pending_confirmed: Some(3),
            ..SyncFacts::default()
        }));
        let sync_reset =
            SyncResetHandle::new_for_test(Arc::clone(&sync_facts), upload.link_facts(), state_dir)
                .with_imports_for_test(crate::import::ImportHandle::failed_for_test());
        let waiting_sources = sync_reset.waiting_sources_for_test().clone();
        let health = Arc::new(Mutex::new(crate::sync_health::derive_health(
            &Default::default(),
            0.0,
            600.0,
        )));
        let snapshot = Arc::new(Mutex::new(test_snapshot(Mode::Idle, false)));
        let (supervisor, handler) = WindowControlSupervisor::new(
            supervisor_lock,
            upload,
            config_paths,
            "test-stream".into(),
            true,
            OpenJournalAccess::default(),
            Arc::new(tokio::sync::Notify::new()),
            None,
            sync_reset,
            Arc::new(ManualClock::new()),
            "test-device".into(),
            Arc::new(FakeOwnerStarter::default()) as Arc<dyn OwnerStarter>,
            Arc::new(FakePairer::hanging()) as Arc<dyn Pairer>,
            Arc::new(NoWriteFault),
            health,
            snapshot,
            Arc::new(Mutex::new(Some(default_settings_doc()))),
            None,
            None,
            Arc::new(Mutex::new(None)),
            Arc::new(FakeLocalJournal::absent()) as Arc<dyn LocalJournal>,
        );

        assert_eq!(waiting_sources.test_sample_count(), 0);

        let handler_raw = handler.get_control_state();
        assert_eq!(waiting_sources.test_sample_count(), 1);
        let handler_doc = decode_control_str(&handler_raw).unwrap();
        assert_eq!(handler_doc.waiting_sources, vec!["terminal".to_owned()]);
        // store_error == true clears facts.pending_confirmed (so queue_count is None)
        // while health was still derived before clearing.
        assert_eq!(handler_doc.queue_count, None);
        assert_eq!(handler_doc.health, "waiting");
        assert_eq!(handler_doc.last_delivery.unwrap().at, Some(now_wall));

        let receipt = AttemptDocument {
            id: "spl2-local-test".into(),
            pairing_id: "test-pairing".into(),
            state: "confirmed".into(),
            mark: None,
        };
        let supervisor_raw =
            supervisor.assemble_current_with_attempt(Some(true), Some(receipt.clone()));
        assert_eq!(waiting_sources.test_sample_count(), 2);
        let reply: ControlDocument = serde_json::from_str(&supervisor_raw).unwrap();
        assert_eq!(reply.attempt, Some(receipt));
        assert_eq!(reply.restart_required, Some(true));
        let supervisor_doc = decode_control_str(&supervisor_raw).unwrap();
        assert_eq!(supervisor_doc.waiting_sources, vec!["terminal".to_owned()]);
        assert_eq!(supervisor_doc.queue_count, None);
        assert_eq!(supervisor_doc.health, "waiting");
        assert_eq!(supervisor_doc.last_delivery.unwrap().at, Some(now_wall));

        let custom = handler.with_custom_opener(Arc::new(|_, _| Ok(())));
        drop(handler);
        assert!(!supervisor.cmd_rx.is_closed());
        let fresh = decode_control_str(&custom.get_control_state()).unwrap();
        assert_eq!(waiting_sources.test_sample_count(), 3);
        assert!(fresh.attempt.is_none());
        assert!(fresh.restart_required.is_none());
        drop(custom);
        assert!(supervisor.cmd_rx.is_closed());
    }

    #[test]
    fn control_document_propagates_and_decodes_screen_lock_unseen() {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths {
            base_dir: Some(dir.path().to_path_buf()),
            config_dir: Some(dir.path().to_path_buf()),
        };
        let phase = Phase {
            durable: "unpaired".into(),
            owner_status: "absent".into(),
            attempt: None,
            fault: None,
            restart_required: None,
            open_journal: None,
            failed_owner_pairing_id: None,
            current_owner_pairing_id: None,
            pending_instance_id: None,
            #[cfg(feature = "spl2")]
            pairing_ended: false,
        };
        let health = crate::sync_health::derive_health(&Default::default(), 0.0, 600.0);

        // Absent on snapshot -> omitted from JSON and decoded as None.
        let mut snap = test_snapshot(Mode::Idle, false);
        let absent_doc = build_control_document(
            &phase, &health, &snap, &paths, None, None, None, None, None, None,
        );
        assert_eq!(absent_doc.screen_lock_unseen, None);
        let absent_json = serialize_control_document(&absent_doc);
        assert!(!absent_json.contains("screen_lock_unseen"), "{absent_json}");
        assert_eq!(
            decode_control_str(&absent_json).unwrap().screen_lock_unseen,
            None
        );

        // Present on snapshot -> propagated in JSON and decoded back verbatim.
        let report = "desktop: lxqt\nasked: org.freedesktop.ScreenSaver";
        snap.screen_lock_unseen = Some(report.to_owned());
        let present_doc = build_control_document(
            &phase, &health, &snap, &paths, None, None, None, None, None, None,
        );
        assert_eq!(present_doc.screen_lock_unseen.as_deref(), Some(report));
        let present_json = serialize_control_document(&present_doc);
        assert_eq!(
            decode_control_str(&present_json)
                .unwrap()
                .screen_lock_unseen
                .as_deref(),
            Some(report)
        );

        // Independently authored legacy daemon JSON omitting screen_lock_unseen decodes as None.
        let legacy_json = r#"{"v":1,"durable":"confirmed","owner":"running","health":"connected","capture":"recording","settings":{"draw_cursor":true,"start_paused":false,"segment_interval":300},"saved_available":true}"#;
        assert_eq!(
            decode_control_str(legacy_json).unwrap().screen_lock_unseen,
            None
        );
    }

    #[test]
    fn control_status_stamp_cache_shares_across_clones_and_fails_closed() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths {
            base_dir: Some(dir.path().join("data")),
            config_dir: Some(dir.path().join("config")),
        };
        let resolved = crate::config::resolve_config_paths(&paths);
        fs::create_dir_all(&resolved.config_dir).unwrap();
        fs::create_dir_all(resolved.state_dir()).unwrap();
        let config_path = resolved.config_path();
        let terminal_path = crate::terminal::state::TerminalState::path(&resolved.state_dir());

        let base = WindowControlHandler::default();
        let handler = WindowControlHandler {
            inner: Arc::new(WindowControlHandlerInner {
                phase: Arc::clone(&base.inner.phase),
                tx: None,
                config_paths: paths.clone(),
                status: base.inner.status.clone(),
                custom_opener: None,
                local_journal: None,
            }),
        };
        let with_opener = handler.with_custom_opener(Arc::new(|_, _| Ok(())));

        // NotFound -> saved_available = true, defaults, 0 opens.
        let doc_absent = decode_control_str(&handler.get_control_state()).unwrap();
        assert!(doc_absent.saved_available);
        assert_eq!(doc_absent.settings.segment_interval, 300);
        assert_eq!(
            crate::private_file::test_cached_open_count(
                &handler.inner.status.saved_settings_cache,
                &config_path,
            ),
            0
        );

        // Regular config.json + terminal.json -> 1 open shared across handler and with_custom_opener.
        fs::write(
            &config_path,
            r#"{"segment_interval": 180, "terminal": true}"#,
        )
        .unwrap();
        let term = crate::terminal::state::TerminalState {
            terminal: true,
            state: crate::terminal::state::EngineState::Running,
            tmux_path: Some(PathBuf::from("/usr/bin/tmux")),
            error: None,
            ignored_settings: Vec::new(),
            failures: 0,
        };
        term.write(&resolved.state_dir());

        let d1 = decode_control_str(&handler.get_control_state()).unwrap();
        let d2 = decode_control_str(&with_opener.get_control_state()).unwrap();
        assert!(d1.saved_available && d2.saved_available);
        assert_eq!(d1.settings.segment_interval, 180);
        assert_eq!(d2.settings.segment_interval, 180);
        assert_eq!(d1.settings.terminal_status, term.engine_line());
        assert_eq!(d2.settings.terminal_status, term.engine_line());
        assert_eq!(
            crate::private_file::test_cached_open_count(
                &handler.inner.status.saved_settings_cache,
                &config_path,
            ),
            1
        );
        assert_eq!(
            crate::private_file::test_cached_open_count(
                &handler.inner.status.terminal_status_cache,
                &terminal_path,
            ),
            1
        );

        // Atomic replace -> immediately observed on next call.
        let tmp = resolved.config_dir.join("config.json.tmp");
        fs::write(&tmp, r#"{"segment_interval": 600}"#).unwrap();
        fs::rename(&tmp, &config_path).unwrap();
        let d3 = decode_control_str(&handler.get_control_state()).unwrap();
        assert!(d3.saved_available);
        assert_eq!(d3.settings.segment_interval, 600);
        assert_eq!(
            crate::private_file::test_cached_open_count(
                &handler.inner.status.saved_settings_cache,
                &config_path,
            ),
            2
        );

        // chmod 000 (non-root) -> saved_available = false on the very next call.
        if rustix::process::geteuid().as_raw() != 0 {
            struct RestoreMode(PathBuf);
            impl Drop for RestoreMode {
                fn drop(&mut self) {
                    let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o600));
                }
            }
            fs::set_permissions(&config_path, fs::Permissions::from_mode(0o000)).unwrap();
            let _restore = RestoreMode(config_path.clone());
            let denied = decode_control_str(&handler.get_control_state()).unwrap();
            assert!(!denied.saved_available);
            drop(_restore);
        }

        // Corrupt JSON -> saved_available = false.
        fs::write(&config_path, b"{bad json").unwrap();
        assert!(
            !decode_control_str(&handler.get_control_state())
                .unwrap()
                .saved_available
        );

        // Symlink -> saved_available = false (fail closed).
        let target = dir.path().join("other-config.json");
        fs::write(&target, r#"{"segment_interval": 240}"#).unwrap();
        fs::remove_file(&config_path).unwrap();
        std::os::unix::fs::symlink(&target, &config_path).unwrap();
        assert!(
            !decode_control_str(&handler.get_control_state())
                .unwrap()
                .saved_available
        );

        // Directory -> saved_available = false.
        fs::remove_file(&config_path).unwrap();
        fs::create_dir(&config_path).unwrap();
        assert!(
            !decode_control_str(&handler.get_control_state())
                .unwrap()
                .saved_available
        );

        // Valid config.json with corrupt/missing terminal.json -> saved_available = true, empty terminal_status.
        fs::remove_dir(&config_path).unwrap();
        fs::write(&config_path, r#"{"segment_interval": 300}"#).unwrap();
        fs::write(&terminal_path, b"{corrupt").unwrap();
        let corrupt_term = decode_control_str(&handler.get_control_state()).unwrap();
        assert!(corrupt_term.saved_available);
        assert_eq!(corrupt_term.settings.terminal_status, "");
    }

    #[tokio::test]
    async fn control_status_stamp_cache_shared_across_write_setting_and_custom_opener() {
        let temp_dir = tempfile::tempdir().unwrap();
        let config_root = temp_dir.path().join("config");
        let state_dir = temp_dir.path().join("state");
        fs::create_dir_all(&config_root).unwrap();
        fs::create_dir_all(&state_dir).unwrap();
        let config_paths = ConfigPaths {
            config_dir: Some(config_root.clone()),
            base_dir: Some(temp_dir.path().to_path_buf()),
        };
        let config_path = resolve_config_file(&config_paths);
        fs::write(&config_path, r#"{"segment_interval": 300}"#).unwrap();

        let daemon_lock = PrivateStateLock::acquire(&config_root).unwrap();
        let supervisor_lock = daemon_lock.try_clone().unwrap();
        let config = crate::config::resolve_config_paths(&config_paths);
        let upload = Arc::new(UploadClient::new(
            &config,
            None::<PrivateLinkCapability>,
            Arc::new(SystemClock::new()),
        ));
        let sync_facts = Arc::new(Mutex::new(SyncFacts::default()));
        let sync_reset =
            SyncResetHandle::new_for_test(Arc::clone(&sync_facts), upload.link_facts(), state_dir);
        let health = Arc::new(Mutex::new(crate::sync_health::derive_health(
            &Default::default(),
            0.0,
            600.0,
        )));
        let snapshot = Arc::new(Mutex::new(test_snapshot(Mode::Idle, false)));
        let shutdown = Arc::new(tokio::sync::Notify::new());
        let (supervisor, handler) = WindowControlSupervisor::new(
            supervisor_lock,
            upload,
            config_paths,
            "test-stream".into(),
            true,
            OpenJournalAccess::default(),
            Arc::clone(&shutdown),
            None,
            sync_reset,
            Arc::new(ManualClock::new()),
            "test-device".into(),
            Arc::new(FakeOwnerStarter::default()) as Arc<dyn OwnerStarter>,
            Arc::new(FakePairer::hanging()) as Arc<dyn Pairer>,
            Arc::new(NoWriteFault),
            health,
            snapshot,
            Arc::new(Mutex::new(Some(default_settings_doc()))),
            None,
            None,
            Arc::new(Mutex::new(None)),
            Arc::new(FakeLocalJournal::absent()) as Arc<dyn LocalJournal>,
        );
        let with_opener = handler.with_custom_opener(Arc::new(|_, _| Ok(())));
        let task = tokio::spawn(supervisor.run());

        // First read opens config.json once; with_custom_opener hits the same shared cache.
        let d1 = decode_control_str(&handler.get_control_state()).unwrap();
        let d2 = decode_control_str(&with_opener.get_control_state()).unwrap();
        assert_eq!(d1.settings.segment_interval, 300);
        assert_eq!(d2.settings.segment_interval, 300);
        assert_eq!(
            crate::private_file::test_cached_open_count(
                &handler.inner.status.saved_settings_cache,
                &config_path,
            ),
            1
        );

        // WriteSetting invalidates the shared cache and immediately returns the written value.
        let written_raw = handler
            .write_setting("segment_interval".into(), "180".into())
            .await;
        let written = decode_control_str(&written_raw).unwrap();
        assert!(written.saved_available);
        assert_eq!(written.settings.segment_interval, 180);
        assert_eq!(
            crate::private_file::test_cached_open_count(
                &handler.inner.status.saved_settings_cache,
                &config_path,
            ),
            2
        );

        // Subsequent reads from both handler and with_custom_opener reuse the refreshed cache.
        let d3 = decode_control_str(&handler.get_control_state()).unwrap();
        let d4 = decode_control_str(&with_opener.get_control_state()).unwrap();
        assert_eq!(d3.settings.segment_interval, 180);
        assert_eq!(d4.settings.segment_interval, 180);
        assert_eq!(
            crate::private_file::test_cached_open_count(
                &handler.inner.status.saved_settings_cache,
                &config_path,
            ),
            2
        );

        shutdown.notify_waiters();
        let _ = task.await;
    }
}
