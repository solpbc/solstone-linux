// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{
    config::Config,
    observer::{Clock, StateSnapshot},
    sync_health::SyncHealth,
    tray_model,
};
use std::sync::{Arc, Mutex};
use zbus::interface;

pub fn clamp_pause(duration_seconds: i32) -> Option<u64> {
    if duration_seconds > 0 {
        Some(duration_seconds as u64)
    } else {
        None
    }
}

pub trait ObserverCommands: Send + Sync + Clone {
    fn pause(&self, duration: Option<u64>) -> bool;
    fn resume(&self) -> bool;
    fn retry_screen(&self);
}

pub struct Observer1<C: Clock, O: ObserverCommands> {
    pub snapshot: Arc<Mutex<StateSnapshot>>,
    pub health: Arc<Mutex<SyncHealth>>,
    pub progress: Arc<Mutex<String>>,
    pub config: Config,
    pub clock: C,
    pub commands: O,
    pub window_control: crate::window_control::WindowControlHandler,
    pub shared: crate::shared_sources::Refresh,
    pub obsidian: crate::obsidian::ObsidianHandle,
    pub screenshots: crate::screenshots::ScreenshotsHandle,
    pub folders: crate::folders::FoldersHandle,
    pub imports: crate::import::ImportHandle,
    pub exports: crate::export_transfer::ExportTransferHandle,
    pub auth: crate::auth_broker::AuthHandle,
    pub catalog: crate::sources_catalog::CatalogHandle,
    pub tiles: crate::tiles::TilesHandle,
    pub tile_view: crate::tile_view::TileViewHandle,
    pub(crate) notices: crate::notices::NoticesHandle,
    pub held_segments: crate::sync::HeldSegmentRemover,
    pub(crate) agent_sessions_wake: crate::agent_sessions::WakeSignal,
}
impl<C: Clock, O: ObserverCommands> Observer1<C, O> {
    fn with_snapshot<R>(&self, f: impl FnOnce(&StateSnapshot) -> R) -> R {
        match self.snapshot.lock() {
            Ok(s) => f(&s),
            Err(e) => f(&e.into_inner()),
        }
    }
    fn now(&self) -> f64 {
        self.clock.monotonic_seconds()
    }
}

#[cfg(feature = "glow")]
pub(crate) struct Glow;
#[cfg(feature = "glow")]
#[interface(name = "org.solpbc.solstone.Glow1")]
impl Glow {
    fn glow(&self, request: String) -> String {
        crate::glow::action(&request).unwrap_or_default()
    }
}

#[cfg(feature = "spl2")]
pub(crate) struct Pairing(pub(crate) crate::window_control::WindowControlHandler);

#[cfg(feature = "spl2")]
#[interface(name = "org.solpbc.solstone.Pairing1")]
impl Pairing {
    async fn verified_pairing(&self, action: String, first: String, second: String) -> String {
        self.0.verified_pairing(action, first, second).await
    }
}

async fn control_reply(apply: impl FnOnce() -> bool + Send + 'static) -> zbus::fdo::Result<String> {
    if tokio::task::spawn_blocking(apply).await.unwrap_or(false) {
        Ok("ok".into())
    } else {
        Err(zbus::fdo::Error::Failed(
            solstone_i18n::text!("linux.terminal.control.solstoneappdidnotanswer").to_owned(),
        ))
    }
}

#[interface(name = "org.solpbc.solstone.Observer1")]
impl<C: Clock + Send + Sync + 'static, O: ObserverCommands + 'static> Observer1<C, O> {
    #[zbus(property(emits_changed_signal = "false"), name = "Status")]
    fn current_status(&self) -> String {
        self.with_snapshot(|s| tray_model::status_name(tray_model::status(s)).into())
    }
    #[zbus(property)]
    fn sync_status(&self) -> String {
        match self.health.lock() {
            Ok(h) => h.dbus.clone(),
            Err(e) => e.into_inner().dbus.clone(),
        }
    }
    #[zbus(property(emits_changed_signal = "false"), name = "SyncProgress")]
    fn current_sync_progress(&self) -> String {
        match self.progress.lock() {
            Ok(p) => p.clone(),
            Err(e) => e.into_inner().clone(),
        }
    }
    #[zbus(property)]
    fn capture_dir(&self) -> String {
        self.config.captures_dir().display().to_string()
    }
    #[zbus(property)]
    fn segment_timer(&self) -> i32 {
        let now = self.now();
        self.with_snapshot(|s| tray_model::segment_remaining(s, self.config.segment_interval, now))
    }
    #[zbus(property)]
    fn pause_remaining(&self) -> i32 {
        let now = self.now();
        self.with_snapshot(|s| tray_model::pause_remaining(s, now))
    }
    #[zbus(property)]
    fn error(&self) -> String {
        String::new()
    }
    #[zbus(property)]
    fn stream(&self) -> String {
        self.config.stream.clone()
    }
    #[zbus(property)]
    fn segment_interval(&self) -> i32 {
        self.config.segment_interval as i32
    }
    async fn pause(&self, duration_seconds: i32) -> zbus::fdo::Result<String> {
        let commands = self.commands.clone();
        control_reply(move || commands.pause(clamp_pause(duration_seconds))).await
    }
    async fn resume(&self) -> zbus::fdo::Result<String> {
        let commands = self.commands.clone();
        control_reply(move || commands.resume()).await
    }
    fn retry_screen(&self) -> String {
        self.commands.retry_screen();
        "ok".into()
    }
    fn get_stats(&self) -> std::collections::HashMap<String, zbus::zvariant::OwnedValue> {
        let now = self.now();
        self.with_snapshot(|s| {
            std::collections::HashMap::from([
                (
                    "captures_today".into(),
                    zbus::zvariant::OwnedValue::from(s.captures_today as i32),
                ),
                (
                    "total_size_mb".into(),
                    zbus::zvariant::OwnedValue::from(s.total_size_mb as i32),
                ),
                (
                    "uptime_seconds".into(),
                    zbus::zvariant::OwnedValue::from(tray_model::uptime(s, now)),
                ),
            ])
        })
    }
    fn get_control_state(&self) -> String {
        self.window_control.get_control_state()
    }
    fn remove_held_segment(&self, segment_key: String) -> String {
        match self.held_segments.remove(&self.config, &segment_key) {
            Ok(()) => serde_json::json!({"ok": true}).to_string(),
            Err(error) => serde_json::json!({
                "ok": false,
                "error": error.code(),
            })
            .to_string(),
        }
    }
    fn import_discovery_state(&self) -> String {
        self.catalog.discovery.as_ref().map_or_else(
            || r#"{"unseen":0,"capability_issue":"offline"}"#.into(),
            |d| d.state(&self.folders),
        )
    }
    async fn import_discovery_action(&self, action: String, id: String) -> String {
        if let Some(d) = &self.catalog.discovery
            && id.len() <= 4096
            && !matches!(action.as_str(), "tick" | "wake")
        {
            if action == "stop" {
                return d.stop(&id, &self.folders).await;
            }
            d.action(&action, &id, Some(&self.imports)).await;
        }
        self.import_discovery_state()
    }
    fn takeout_photos_state(&self) -> String {
        self.catalog
            .discovery
            .as_ref()
            .map_or_else(|| "{}".into(), |d| d.photos_state())
    }
    async fn takeout_photos_action(&self, action: String, id: String) -> String {
        if let Some(d) = &self.catalog.discovery
            && (id.len() <= 65536
                || matches!(
                    action.as_str(),
                    "pick_archives" | "add_more_parts" | "pick_folder" | "relocate_export"
                ))
        {
            if action == "open_review" {
                d.open_review(id, &self.window_control).await;
            } else {
                d.photos_action(&action, &id).await;
            }
        }
        self.takeout_photos_state()
    }
    fn import_state(&self) -> String {
        self.imports.state_json()
    }
    async fn import_files(&self, paths: Vec<String>) -> String {
        serde_json::json!({"ok":self.imports.add_files(paths).await}).to_string()
    }
    async fn import_picked(
        &self,
        files: Vec<(String, zbus::zvariant::OwnedFd)>,
        options: String,
    ) -> String {
        let refused = || {
            serde_json::json!({"outcome":"refused","reason":crate::import::step_error()})
                .to_string()
        };
        if options.len() > 32 * 1024 {
            return refused();
        }
        let Ok(handoff) = serde_json::from_str::<crate::import::Handoff>(&options) else {
            return refused();
        };
        if files.is_empty()
            || files.len() > 64
            || handoff.area.is_empty()
            || serde_json::to_vec(&handoff.context).map_or(true, |bytes| bytes.len() > 16 * 1024)
            || handoff.area.len() > 96
            || !handoff
                .area
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return refused();
        }
        let mut selected = Vec::with_capacity(files.len());
        for (name, fd) in files {
            if std::path::Path::new(&name)
                .file_name()
                .and_then(|n| n.to_str())
                != Some(name.as_str())
            {
                return refused();
            }
            let fd: std::os::fd::OwnedFd = fd.into();
            selected.push((name, std::fs::File::from(fd)));
        }
        self.imports
            .add_open_files(selected, handoff)
            .await
            .to_string()
    }
    fn import_item_status(&self, id: String) -> String {
        self.imports.handoff_status(&id).to_string()
    }
    async fn import_retry(&self, id: String) -> String {
        serde_json::json!({"ok":self.imports.retry(id).await}).to_string()
    }
    async fn import_cancel(&self, id: String) -> String {
        serde_json::json!({"ok":self.imports.cancel(id).await}).to_string()
    }
    async fn import_begin_remove(
        &self,
        id: String,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
    ) -> String {
        let Some(owner) = header.sender().map(|owner| owner.to_string()) else {
            return "null".to_owned();
        };
        match self.imports.begin_remove(&id, &owner) {
            Ok(Some(confirmation)) => {
                if watch_remove_owner(self.imports.clone(), connection.clone(), owner.clone()).await
                {
                    serde_json::to_string(&confirmation).expect("remove confirmation serializes")
                } else {
                    self.imports.cancel_remove(&id, &confirmation.token, &owner);
                    "{}".to_owned()
                }
            }
            Ok(None) => "null".to_owned(),
            Err(_) => "{}".to_owned(),
        }
    }
    fn import_cancel_remove(
        &self,
        id: String,
        token: String,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> String {
        if let Some(owner) = header.sender() {
            self.imports.cancel_remove(&id, &token, owner);
        }
        "ok".to_owned()
    }
    async fn import_remove(
        &self,
        id: String,
        token: String,
        may_have_saved: bool,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> String {
        let Some(owner) = header.sender().map(|owner| owner.to_string()) else {
            return "failed".to_owned();
        };
        self.imports
            .remove_confirmed(id, token, owner, may_have_saved)
            .await
            .to_owned()
    }
    fn import_dismiss_interrupted(&self) -> String {
        self.imports.dismiss_interrupted();
        "ok".to_owned()
    }
    fn import_reconcile(&self) -> String {
        self.imports.request_reconcile();
        "ok".to_owned()
    }
    async fn import_reopen_store(&self) -> String {
        let imports = self.imports.clone();
        let ok = tokio::task::spawn_blocking(move || imports.reopen_store().is_ok())
            .await
            .unwrap_or(false);
        serde_json::json!({"ok": ok}).to_string()
    }
    async fn export_start(&self, payload: String) -> String {
        self.exports.start(&payload).await
    }
    fn export_status(&self, payload: String) -> String {
        self.exports.status(&payload)
    }
    async fn export_pause(&self, payload: String) -> String {
        self.exports.pause(&payload).await
    }
    async fn export_resume(&self, payload: String) -> String {
        self.exports.resume(&payload).await
    }
    async fn export_cancel(&self, payload: String) -> String {
        self.exports.cancel(&payload).await
    }
    async fn export_reveal(&self, payload: String) -> String {
        self.exports.reveal(&payload).await
    }
    fn export_device_space(&self, payload: String) -> String {
        self.exports.device_space(&payload)
    }
    async fn auth_prepare(
        &self,
        payload: String,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
    ) -> String {
        let Some(owner) = header.sender().map(|owner| owner.to_string()) else {
            return serde_json::json!({
                "type": "auth.prepared",
                "id": "",
                "outcome": "unavailable",
                "reason": "missing_sender"
            })
            .to_string();
        };
        let (reply, prepared_session) = self.auth.prepare(&owner, &payload).await;
        if prepared_session.is_some()
            && !watch_auth_owner(self.auth.clone(), connection.clone(), owner.clone()).await
        {
            self.auth.cancel_owner(&owner).await;
            let id = serde_json::from_str::<serde_json::Value>(&payload)
                .ok()
                .and_then(|v| v.get("id").and_then(|x| x.as_str()).map(str::to_owned))
                .unwrap_or_default();
            return serde_json::json!({
                "type": "auth.prepared",
                "id": id,
                "outcome": "unavailable",
                "reason": "owner_gone"
            })
            .to_string();
        }
        reply
    }
    async fn auth_authorize(
        &self,
        payload: String,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> String {
        let Some(owner) = header.sender().map(|owner| owner.to_string()) else {
            return serde_json::json!({
                "type": "auth.result",
                "id": "",
                "outcome": "refused",
                "reason": "missing_sender"
            })
            .to_string();
        };
        self.auth.authorize(&owner, &payload).await
    }
    async fn auth_cancel(
        &self,
        payload: String,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> String {
        let Some(owner) = header.sender().map(|owner| owner.to_string()) else {
            return serde_json::json!({
                "type": "auth.result",
                "id": "",
                "outcome": "cancelled"
            })
            .to_string();
        };
        self.auth.cancel(&owner, &payload).await
    }
    async fn begin_pairing(&self, link: String) -> String {
        self.window_control.begin_pairing(link).await
    }
    async fn local_journal_offer(&self) -> String {
        self.window_control.local_journal_offer().await
    }
    async fn connect_local_journal(&self, instance_id: String) -> String {
        self.window_control.connect_local_journal(instance_id).await
    }
    async fn answer_pairing(&self, attempt_id: String, pairing_id: String, accept: bool) -> String {
        self.window_control
            .answer_pairing(attempt_id, pairing_id, accept)
            .await
    }
    async fn cancel_pairing(&self, attempt_id: String) -> String {
        self.window_control.cancel_pairing(attempt_id).await
    }
    async fn abandon_pairing(&self, attempt_id: String) -> String {
        self.window_control.abandon_pairing(attempt_id).await
    }
    async fn write_setting(&self, field: String, value: String) -> String {
        self.window_control.write_setting(field, value).await
    }
    async fn terminal_recheck(&self) -> String {
        self.window_control.recheck_terminal().await;
        "ok".to_owned()
    }
    async fn open_journal(&self) -> String {
        self.window_control.open_journal().await
    }
    async fn notice_history(&self) -> String {
        self.notices.click().await
    }
    async fn open_journal_at_path(&self, path: String) -> String {
        self.window_control.open_journal_at_path(&path).await
    }
    /// Open the journal at `/` or a page of it, from a press in the app's window.
    async fn open_journal_in_front(&self, path: String, token: String) -> String {
        self.window_control
            .open_journal_in_front(&path, &token)
            .await
    }
    async fn open_journal_view(&self, number: u8, token: String) -> String {
        self.window_control.open_journal_view(number, &token).await
    }
    /// Ctrl+0 in the journal window.
    fn show_home(&self, token: String) {
        crate::cli::show_home(&token);
    }
    async fn retry_held_invite(&self) -> String {
        self.window_control.retry_held_invite().await
    }
    async fn discard_held_invite(&self) -> String {
        self.window_control.discard_held_invite().await
    }
    fn refresh_known_sources(&self, detail: bool) -> String {
        self.shared.request(detail);
        "ok".into()
    }
    fn known_vaults(&self) -> String {
        let refused = crate::sync_health::load_facts_with_liveness(
            &self.config.state_dir(),
            crate::private_link::PrivateStateLockLiveness::LiveOwner,
        )
        .link
        .is_some_and(|l| l.terminal_revocation || l.journal_mark_held || l.pairing_required);
        serde_json::to_string(&crate::shared_sources::visible(&self.config, refused))
            .unwrap_or_default()
    }
    async fn sources_catalog(&self, locale: String) -> String {
        self.catalog.fetch(&locale).await
    }
    async fn tile_pins(&self) -> String {
        self.tiles.pins().await
    }
    fn tile_icon(&self, cid: String) -> Vec<u8> {
        self.tiles.icon(&cid)
    }
    async fn unpin_tile(&self, tile_id: String) -> String {
        self.tiles.unpin(&tile_id).await
    }
    /// A tile card's tap, or a tile link (no manifest). The card ignores the
    /// answer; the link's caller falls back on `unsupported`.
    async fn open_web_tile(&self, tile_id: String, manifest_cid: String, _title: String) -> String {
        let entry = if manifest_cid.is_empty() {
            crate::tile_view::Entry::Link
        } else {
            crate::tile_view::Entry::Card
        };
        self.tile_view.open(&tile_id, entry).await.json()
    }
    /// The journal window's dashboard opening a tile (`tile.open`).
    async fn tile_open(&self, tile_id: String) -> String {
        self.tile_view
            .open(&tile_id, crate::tile_view::Entry::Dashboard)
            .await
            .json()
    }
    /// The journal window's dashboard locked: an open tile closes.
    fn tile_locked(&self) {
        self.tile_view.close();
    }
    async fn agent_sessions_status(&self) -> String {
        crate::agent_sessions::control(
            self.config.state_dir(),
            "",
            "status",
            &self.agent_sessions_wake,
        )
        .await
    }
    async fn agent_sessions_set(&self, agent: String, action: String) -> String {
        crate::agent_sessions::control(
            self.config.state_dir(),
            &agent,
            &action,
            &self.agent_sessions_wake,
        )
        .await
    }
    fn obsidian_state(&self) -> String {
        self.obsidian.state_json()
    }
    async fn obsidian_turn_on(&self, path: String) -> String {
        self.obsidian.turn_on(path).await
    }
    async fn obsidian_turn_off(&self) -> String {
        self.obsidian.turn_off().await
    }
    async fn obsidian_try_again(&self) -> String {
        self.obsidian.try_again().await
    }
    async fn obsidian_continue(&self) -> String {
        self.obsidian.continue_warning().await
    }
    async fn obsidian_cancel(&self) -> String {
        self.obsidian.cancel_warning().await
    }
    fn screenshots_state(&self) -> String {
        self.screenshots.state_json()
    }
    async fn screenshots_turn_on(&self) -> String {
        self.screenshots.turn_on().await
    }
    async fn screenshots_turn_off(&self) -> String {
        self.screenshots.turn_off().await
    }
    async fn screenshots_choose_folder(&self, path: String) -> String {
        self.screenshots.choose_folder(path).await
    }
    async fn screenshots_count(&self, span: String) -> String {
        self.screenshots.count(span).await
    }
    async fn screenshots_confirm(&self, span: String) -> String {
        self.screenshots.confirm(span).await
    }
    async fn screenshots_retry(&self) -> String {
        self.screenshots.retry().await
    }
    fn folders_state(&self) -> String {
        self.folders.state_json()
    }
    async fn folders_check_path(&self, path: String) -> String {
        self.folders.check_path(path).await
    }
    async fn folders_action(&self, payload: String) -> String {
        self.folders.action(&payload).await
    }
    #[zbus(signal)]
    pub(crate) async fn status_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        status: &str,
    ) -> zbus::Result<()>;
    #[zbus(signal)]
    pub(crate) async fn sync_progress_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        progress: &str,
    ) -> zbus::Result<()>;
    // Reference parity: declared for introspection, but the dead Error field has zero emit sites.
    #[zbus(signal)]
    async fn error_occurred(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        message: &str,
    ) -> zbus::Result<()>;
}

// Python Observer1 provenance (25/25):
// TestObserverServiceStatus::test_status_recording -> dbus_service::tests::status_recording.
// TestObserverServiceStatus::test_status_idle -> dbus_service::tests::status_idle.
// TestObserverServiceStatus::test_status_paused -> dbus_service::tests::status_paused.
// TestPauseResume::test_pause_calls_observer -> dbus_service::tests::pause_calls_observer.
// TestPauseResume::test_pause_indefinite_calls_observer -> dbus_service::tests::pause_indefinite_calls_observer.
// TestPauseResume::test_resume_calls_observer -> dbus_service::tests::resume_calls_observer.
// TestAutoResume::test_auto_resume_expiry -> observer::tests::paused_finalize_saves_three_hits_with_capture_length_and_timed_pause_resumes.
// TestSegmentTimerAndPauseRemaining::test_segment_timer_while_recording -> dbus_service::tests::segment_timer_while_recording.
// TestSegmentTimerAndPauseRemaining::test_segment_timer_zero_when_paused -> dbus_service::tests::segment_timer_zero_when_paused.
// TestSegmentTimerAndPauseRemaining::test_segment_timer_zero_when_no_segment -> dbus_service::tests::segment_timer_zero_when_no_segment.
// TestSegmentTimerAndPauseRemaining::test_pause_remaining_during_timed_pause -> dbus_service::tests::pause_remaining_during_timed_pause.
// TestSegmentTimerAndPauseRemaining::test_pause_remaining_zero_when_not_paused -> dbus_service::tests::pause_remaining_zero_when_not_paused.
// TestSegmentTimerAndPauseRemaining::test_pause_remaining_zero_for_indefinite_pause -> dbus_service::tests::pause_remaining_zero_for_indefinite_pause.
// TestComputeCaptureStats::test_returns_walk_counts -> capture_stats::tests::capture_walk_counts.
// TestComputeCaptureStats::test_empty_captures -> capture_stats::tests::capture_empty.
// TestGetStats::test_returns_cached_stats_dict -> dbus_service::tests::get_stats_returns_cached_shape.
// TestGetStats::test_empty_captures -> dbus_service::tests::get_stats_empty_captures.
// TestGetStats::test_uses_cached_today_count -> dbus_service::tests::get_stats_uses_cached_today_count.
// TestSyncStatusTracking::test_initial_status -> dbus_service::tests::fresh_sync_properties_are_not_reported_and_empty.
// TestSyncStatusTracking::test_progress_drives_syncing_status -> dbus_service::tests::in_progress_sync_properties_pass_through.
// TestSyncStatusTracking::test_progress_change_emits_signal -> desktop_component::tests::progress_change_emits_syncing_composite.
// TestObserverServiceConfig::test_capture_dir -> dbus_service::tests::config_properties_match_config.
// TestObserverServiceConfig::test_stream -> dbus_service::tests::config_properties_match_config.
// TestObserverServiceConfig::test_segment_interval -> dbus_service::tests::config_properties_match_config.

// Python introspection provenance (2/2):
// test_hyphenated_portal_property_names_parse_without_monkeypatch: retired-by-dependency;
//   it tests dbus-fast portal XML parsing, not Observer1.
// test_served_introspection_matches_legacy_baseline
//   -> dbus_service::tests::introspection_matches_authoritative_fixture for Observer1; SNI and
//      DBusMenu cases are retired-by-dependency because ksni owns those interfaces.
// Python DBusMenu provenance (8/8):
// test_default_emits_enabled_and_visible_true: retired-by-dependency; ksni owns DBusMenu properties.
// test_explicit_false_emits_false: retired-by-dependency; ksni owns DBusMenu properties.
// test_toggle_true_after_false_still_emits: retired-by-dependency; ksni owns DBusMenu properties.
// test_other_keys_still_conditional: retired-by-dependency; ksni owns DBusMenu properties.
// test_update_properties_emits_items_properties_updated: retired-by-dependency; ksni owns property diffing.
// test_update_properties_noop_when_no_names: retired-by-dependency; ksni owns property diffing.
// test_about_to_show_uses_optional_hook: retired-by-dependency; ksni exposes no AboutToShow hook.
// test_about_to_show_group_uses_optional_hook: retired-by-dependency; ksni exposes no AboutToShowGroup hook.

async fn watch_remove_owner(
    handle: crate::import::ImportHandle,
    connection: zbus::Connection,
    owner: String,
) -> bool {
    use futures_util::StreamExt;
    let (ready, waiting) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let mut ready = Some(ready);
        let _: Result<(), zbus::Error> = async {
            let proxy = zbus::fdo::DBusProxy::new(&connection).await?;
            let mut changes = proxy
                .receive_name_owner_changed_with_args(&[(0, owner.as_str())])
                .await?;
            let name = zbus::names::BusName::try_from(owner.as_str())
                .map_err(|e| zbus::Error::Failure(e.to_string()))?;
            if !proxy.name_has_owner(name).await? {
                return Ok(());
            }
            let _ = ready.take().expect("readiness sent once").send(true);
            while let Some(change) = changes.next().await {
                if change.args()?.new_owner().is_none() {
                    break;
                }
            }
            Ok(())
        }
        .await;
        if let Some(ready) = ready {
            let _ = ready.send(false);
        }
        handle.cancel_remove_owner(&owner);
    });
    waiting.await.unwrap_or(false)
}

async fn watch_auth_owner(
    handle: crate::auth_broker::AuthHandle,
    connection: zbus::Connection,
    owner: String,
) -> bool {
    use futures_util::StreamExt;
    let (ready, waiting) = tokio::sync::oneshot::channel();
    tokio::spawn(async move {
        let mut ready = Some(ready);
        let _: Result<(), zbus::Error> = async {
            let proxy = zbus::fdo::DBusProxy::new(&connection).await?;
            let mut changes = proxy
                .receive_name_owner_changed_with_args(&[(0, owner.as_str())])
                .await?;
            let name = zbus::names::BusName::try_from(owner.as_str())
                .map_err(|e| zbus::Error::Failure(e.to_string()))?;
            if !proxy.name_has_owner(name).await? {
                return Ok(());
            }
            let _ = ready.take().expect("readiness sent once").send(true);
            while let Some(change) = changes.next().await {
                if change.args()?.new_owner().is_none() {
                    break;
                }
            }
            Ok(())
        }
        .await;
        if let Some(ready) = ready {
            let _ = ready.send(false);
        }
        handle.cancel_owner(&owner).await;
    });
    waiting.await.unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use zbus::object_server::Interface;
    #[test]
    fn clamp_never_wraps() {
        assert_eq!(clamp_pause(-1), None);
        assert_eq!(clamp_pause(i32::MIN), None);
        assert_eq!(clamp_pause(0), None);
        assert_eq!(clamp_pause(1), Some(1));
        assert_eq!(clamp_pause(i32::MAX), Some(i32::MAX as u64));
    }
    #[derive(Clone)]
    struct TestClock(Arc<std::sync::atomic::AtomicU64>);
    impl Clock for TestClock {
        fn wall_seconds(&self) -> f64 {
            0.0
        }
        fn monotonic_seconds(&self) -> f64 {
            self.0.load(std::sync::atomic::Ordering::Acquire) as f64
        }
    }
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum RecordedCommand {
        Pause(Option<u64>),
        Resume,
        RetryScreen,
    }
    #[derive(Clone, Default)]
    struct Commands(Arc<Mutex<Vec<RecordedCommand>>>);
    impl ObserverCommands for Commands {
        fn pause(&self, duration: Option<u64>) -> bool {
            self.0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(RecordedCommand::Pause(duration));
            true
        }
        fn resume(&self) -> bool {
            self.0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(RecordedCommand::Resume);
            true
        }
        fn retry_screen(&self) {
            self.0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(RecordedCommand::RetryScreen);
        }
    }
    fn snapshot(mode: crate::observer::Mode, paused: bool) -> StateSnapshot {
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
    fn not_reported_health() -> SyncHealth {
        crate::sync_health::derive_health(&Default::default(), 0.0, 600.0)
    }
    fn service(
        snapshot: StateSnapshot,
        config: Config,
        health: SyncHealth,
        progress: &str,
        now: u64,
    ) -> (
        Observer1<TestClock, Commands>,
        Commands,
        Arc<std::sync::atomic::AtomicU64>,
    ) {
        let commands = Commands::default();
        let clock = Arc::new(std::sync::atomic::AtomicU64::new(now));
        (
            Observer1 {
                snapshot: Arc::new(Mutex::new(snapshot)),
                health: Arc::new(Mutex::new(health)),
                progress: Arc::new(Mutex::new(progress.into())),
                config,
                clock: TestClock(clock.clone()),
                commands: commands.clone(),
                window_control: crate::window_control::WindowControlHandler::default(),
                shared: Default::default(),
                obsidian: crate::obsidian::ObsidianHandle::default(),
                screenshots: crate::screenshots::ScreenshotsHandle::default(),
                folders: crate::folders::FoldersHandle::default(),
                imports: crate::import::ImportHandle::default(),
                exports: crate::export_transfer::ExportTransferHandle::default(),
                auth: crate::auth_broker::AuthHandle::default(),
                catalog: crate::sources_catalog::CatalogHandle::default(),
                tiles: crate::tiles::TilesHandle::default(),
                tile_view: crate::tile_view::TileViewHandle::default(),
                notices: crate::notices::NoticesHandle::default(),
                held_segments: crate::sync::HeldSegmentRemover::default(),
                agent_sessions_wake: Default::default(),
            },
            commands,
            clock,
        )
    }
    type Normalized = (
        BTreeMap<String, Vec<(String, String)>>,
        BTreeMap<String, Vec<(String, String)>>,
        BTreeMap<String, (String, String)>,
    );
    fn normalized(xml: &str) -> Normalized {
        let xml = xml
            .find("<node")
            .or_else(|| xml.find("<interface"))
            .map_or(xml, |start| &xml[start..]);
        let doc =
            roxmltree::Document::parse(xml).unwrap_or_else(|e| panic!("invalid test XML: {e}"));
        let iface = doc
            .descendants()
            .find(|n| {
                n.has_tag_name("interface")
                    && n.attribute("name") == Some("org.solpbc.solstone.Observer1")
            })
            .unwrap_or_else(|| panic!("Observer1 missing"));
        let args = |member: roxmltree::Node<'_, '_>, signal: bool| {
            member
                .children()
                .filter(|n| n.has_tag_name("arg"))
                .map(|a| {
                    let direction = a
                        .attribute("direction")
                        .unwrap_or(if signal { "out" } else { "" })
                        .to_owned();
                    (direction, a.attribute("type").unwrap_or("").to_owned())
                })
                .collect()
        };
        let methods = iface
            .children()
            .filter(|n| n.has_tag_name("method"))
            .map(|n| (n.attribute("name").unwrap_or("").to_owned(), args(n, false)))
            .collect();
        let signals = iface
            .children()
            .filter(|n| n.has_tag_name("signal"))
            .map(|n| (n.attribute("name").unwrap_or("").to_owned(), args(n, true)))
            .collect();
        let properties = iface
            .children()
            .filter(|n| n.has_tag_name("property"))
            .map(|n| {
                (
                    n.attribute("name").unwrap_or("").to_owned(),
                    (
                        n.attribute("type").unwrap_or("").to_owned(),
                        n.attribute("access").unwrap_or("").to_owned(),
                    ),
                )
            })
            .collect();
        (methods, signals, properties)
    }
    #[test]
    fn introspection_matches_authoritative_fixture() {
        let config = Config::default();
        let snapshot = StateSnapshot {
            mode: crate::observer::Mode::Idle,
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
        let health = crate::sync_health::derive_health(&Default::default(), 0.0, 600.0);
        let service = Observer1 {
            snapshot: Arc::new(Mutex::new(snapshot)),
            health: Arc::new(Mutex::new(health)),
            progress: Arc::new(Mutex::new(String::new())),
            config,
            clock: TestClock(Arc::new(std::sync::atomic::AtomicU64::new(0))),
            commands: Commands::default(),
            window_control: crate::window_control::WindowControlHandler::default(),
            shared: Default::default(),
            obsidian: crate::obsidian::ObsidianHandle::default(),
            screenshots: crate::screenshots::ScreenshotsHandle::default(),
            folders: crate::folders::FoldersHandle::default(),
            imports: crate::import::ImportHandle::default(),
            exports: crate::export_transfer::ExportTransferHandle::default(),
            auth: crate::auth_broker::AuthHandle::default(),
            catalog: crate::sources_catalog::CatalogHandle::default(),
            tiles: crate::tiles::TilesHandle::default(),
            tile_view: crate::tile_view::TileViewHandle::default(),
            notices: crate::notices::NoticesHandle::default(),
            held_segments: crate::sync::HeldSegmentRemover::default(),
            agent_sessions_wake: Default::default(),
        };
        let mut xml = String::new();
        service.introspect_to_writer(&mut xml, 0);
        assert_eq!(
            normalized(&xml),
            normalized(include_str!("../testdata/introspection/observer1.xml"))
        );
    }
    #[test]
    fn segment_timer_decreases_between_property_reads() {
        let now = Arc::new(std::sync::atomic::AtomicU64::new(100));
        let snapshot = StateSnapshot {
            mode: crate::observer::Mode::Screencast,
            paused: false,
            segment_open: true,
            captures_today: 0,
            total_size_mb: 0,
            pause_until: None,
            segment_start_mono: Some(100.0),
            process_start_mono: 50.0,
            session: Default::default(),
            activity_through_pause: false,
            away: false,
            screen_starting: false,
            screen_start_failure: None,
            screen_retry_seq: 0,
            audio_available: true,
            screen_lock_unseen: None,
        };
        let service = Observer1 {
            snapshot: Arc::new(Mutex::new(snapshot)),
            health: Arc::new(Mutex::new(crate::sync_health::derive_health(
                &Default::default(),
                0.0,
                600.0,
            ))),
            progress: Arc::new(Mutex::new(String::new())),
            config: Config::default(),
            clock: TestClock(now.clone()),
            commands: Commands::default(),
            window_control: crate::window_control::WindowControlHandler::default(),
            shared: Default::default(),
            obsidian: crate::obsidian::ObsidianHandle::default(),
            screenshots: crate::screenshots::ScreenshotsHandle::default(),
            folders: crate::folders::FoldersHandle::default(),
            imports: crate::import::ImportHandle::default(),
            exports: crate::export_transfer::ExportTransferHandle::default(),
            auth: crate::auth_broker::AuthHandle::default(),
            catalog: crate::sources_catalog::CatalogHandle::default(),
            tiles: crate::tiles::TilesHandle::default(),
            tile_view: crate::tile_view::TileViewHandle::default(),
            notices: crate::notices::NoticesHandle::default(),
            held_segments: crate::sync::HeldSegmentRemover::default(),
            agent_sessions_wake: Default::default(),
        };
        let first = service.segment_timer();
        now.store(101, std::sync::atomic::Ordering::Release);
        let second = service.segment_timer();
        assert!(second < first, "{second} must be less than {first}");
    }
    #[test]
    fn status_recording() {
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Screencast, false),
            Config::default(),
            not_reported_health(),
            "",
            0,
        );
        assert_eq!(s.current_status(), "recording");
    }
    #[test]
    fn status_idle() {
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Idle, false),
            Config::default(),
            not_reported_health(),
            "",
            0,
        );
        assert_eq!(s.current_status(), "idle");
    }
    #[test]
    fn status_paused() {
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Screencast, true),
            Config::default(),
            not_reported_health(),
            "",
            0,
        );
        assert_eq!(s.current_status(), "paused");
    }
    #[tokio::test]
    async fn pause_calls_observer() {
        let (s, c, _) = service(
            snapshot(crate::observer::Mode::Idle, false),
            Config::default(),
            not_reported_health(),
            "",
            0,
        );
        assert_eq!(s.pause(30).await.unwrap(), "ok");
        assert_eq!(
            *c.0.lock().unwrap_or_else(|e| e.into_inner()),
            [RecordedCommand::Pause(Some(30))]
        );
    }
    #[tokio::test]
    async fn pause_indefinite_calls_observer() {
        let (s, c, _) = service(
            snapshot(crate::observer::Mode::Idle, false),
            Config::default(),
            not_reported_health(),
            "",
            0,
        );
        s.pause(0).await.unwrap();
        assert_eq!(
            *c.0.lock().unwrap_or_else(|e| e.into_inner()),
            [RecordedCommand::Pause(None)]
        );
    }
    #[tokio::test]
    async fn resume_calls_observer() {
        let (s, c, _) = service(
            snapshot(crate::observer::Mode::Idle, true),
            Config::default(),
            not_reported_health(),
            "",
            0,
        );
        assert_eq!(s.resume().await.unwrap(), "ok");
        assert_eq!(
            *c.0.lock().unwrap_or_else(|e| e.into_inner()),
            [RecordedCommand::Resume]
        );
    }
    #[test]
    fn segment_timer_while_recording() {
        let mut v = snapshot(crate::observer::Mode::Screencast, false);
        v.segment_open = true;
        v.segment_start_mono = Some(100.0);
        let (s, _, _) = service(v, Config::default(), not_reported_health(), "", 160);
        assert_eq!(s.segment_timer(), 240);
    }
    #[test]
    fn segment_timer_zero_when_paused() {
        let mut v = snapshot(crate::observer::Mode::Screencast, true);
        v.segment_start_mono = Some(100.0);
        let (s, _, _) = service(v, Config::default(), not_reported_health(), "", 160);
        assert_eq!(s.segment_timer(), 0);
    }
    #[test]
    fn segment_timer_zero_when_no_segment() {
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Screencast, false),
            Config::default(),
            not_reported_health(),
            "",
            160,
        );
        assert_eq!(s.segment_timer(), 0);
    }
    #[test]
    fn pause_remaining_during_timed_pause() {
        let mut v = snapshot(crate::observer::Mode::Idle, true);
        v.pause_until = Some(220.0);
        let (s, _, _) = service(v, Config::default(), not_reported_health(), "", 100);
        assert_eq!(s.pause_remaining(), 120);
    }
    #[test]
    fn pause_remaining_zero_when_not_paused() {
        let mut v = snapshot(crate::observer::Mode::Idle, false);
        v.pause_until = Some(220.0);
        let (s, _, _) = service(v, Config::default(), not_reported_health(), "", 100);
        assert_eq!(s.pause_remaining(), 0);
    }
    #[test]
    fn pause_remaining_zero_for_indefinite_pause() {
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Idle, true),
            Config::default(),
            not_reported_health(),
            "",
            100,
        );
        assert_eq!(s.pause_remaining(), 0);
    }
    #[test]
    fn pause_remaining_decreases_between_property_reads() {
        let mut v = snapshot(crate::observer::Mode::Idle, true);
        v.pause_until = Some(220.0);
        let (s, _, clock) = service(v, Config::default(), not_reported_health(), "", 100);
        let first = s.pause_remaining();
        clock.store(101, std::sync::atomic::Ordering::Release);
        assert!(s.pause_remaining() < first);
    }
    #[test]
    fn get_stats_returns_cached_shape() {
        let mut v = snapshot(crate::observer::Mode::Idle, false);
        v.captures_today = 7;
        v.total_size_mb = 42;
        v.process_start_mono = 50.0;
        let (s, _, _) = service(v, Config::default(), not_reported_health(), "", 100);
        let stats = s.get_stats();
        assert_eq!(stats.len(), 3);
        assert_eq!(
            stats.get("captures_today"),
            Some(&zbus::zvariant::OwnedValue::from(7i32))
        );
        assert_eq!(
            stats.get("total_size_mb"),
            Some(&zbus::zvariant::OwnedValue::from(42i32))
        );
        assert_eq!(
            stats.get("uptime_seconds"),
            Some(&zbus::zvariant::OwnedValue::from(50i32))
        );
    }
    #[test]
    fn get_stats_empty_captures() {
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Idle, false),
            Config::default(),
            not_reported_health(),
            "",
            0,
        );
        let stats = s.get_stats();
        assert_eq!(
            stats.get("captures_today"),
            Some(&zbus::zvariant::OwnedValue::from(0i32))
        );
        assert_eq!(
            stats.get("total_size_mb"),
            Some(&zbus::zvariant::OwnedValue::from(0i32))
        );
    }
    #[test]
    fn get_stats_uses_cached_today_count() {
        let mut v = snapshot(crate::observer::Mode::Idle, false);
        v.captures_today = 1;
        let (s, _, _) = service(v, Config::default(), not_reported_health(), "", 0);
        assert_eq!(
            s.get_stats().get("captures_today"),
            Some(&zbus::zvariant::OwnedValue::from(1i32))
        );
    }
    #[test]
    fn get_stats_uptime_increases_between_reads() {
        let mut v = snapshot(crate::observer::Mode::Idle, false);
        v.process_start_mono = 50.0;
        let (s, _, clock) = service(v, Config::default(), not_reported_health(), "", 100);
        let first = i32::try_from(
            s.get_stats()
                .remove("uptime_seconds")
                .unwrap_or_else(|| panic!("uptime missing")),
        )
        .unwrap_or_else(|e| panic!("invalid uptime: {e}"));
        clock.store(101, std::sync::atomic::Ordering::Release);
        let second = i32::try_from(
            s.get_stats()
                .remove("uptime_seconds")
                .unwrap_or_else(|| panic!("uptime missing")),
        )
        .unwrap_or_else(|e| panic!("invalid uptime: {e}"));
        assert!(second > first);
    }
    #[test]
    fn fresh_sync_properties_are_not_reported_and_empty() {
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Idle, false),
            Config::default(),
            not_reported_health(),
            "",
            0,
        );
        assert_eq!(s.sync_status(), "not-reported");
        assert_eq!(s.current_sync_progress(), "");
    }
    #[test]
    fn in_progress_sync_properties_pass_through() {
        let h = crate::sync_health::derive_health(
            &crate::sync_health::SyncFacts {
                in_progress: true,
                progress: "uploading 120000_300".into(),
                last_successful_contact: Some(0.0),
                link: Some(crate::private_link::LinkFactState {
                    carrier_proven: true,
                    observer_registered: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            0.0,
            600.0,
        );
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Idle, false),
            Config::default(),
            h,
            "uploading 120000_300",
            0,
        );
        assert_eq!(s.sync_status(), "syncing");
        assert_eq!(s.current_sync_progress(), "uploading 120000_300");
    }
    #[test]
    fn config_properties_match_config() {
        let config = Config {
            base_dir: std::path::PathBuf::from("/tmp/observer1"),
            stream: "test-stream".into(),
            segment_interval: 300,
            ..Default::default()
        };
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Idle, false),
            config,
            not_reported_health(),
            "",
            0,
        );
        assert_eq!(s.capture_dir(), "/tmp/observer1/captures");
        assert_eq!(s.stream(), "test-stream");
        assert_eq!(s.segment_interval(), 300);
    }

    #[test]
    fn remove_held_segment_returns_structured_not_found_and_invalid_key_errors() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let (s, _, _) = service(
            snapshot(crate::observer::Mode::Idle, false),
            config,
            not_reported_health(),
            "",
            0,
        );
        let raw = s.remove_held_segment("20261214/archon/120000_300".to_string());
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON reply");
        assert_eq!(parsed["ok"], serde_json::Value::Bool(false));
        assert_eq!(
            parsed["error"].as_str(),
            Some("not-found"),
            "unexpected reply: {raw}"
        );
        let invalid = s.remove_held_segment("../etc/passwd".to_string());
        let parsed_invalid: serde_json::Value =
            serde_json::from_str(&invalid).expect("valid JSON reply");
        assert_eq!(parsed_invalid["ok"], serde_json::Value::Bool(false));
        assert_eq!(parsed_invalid["error"].as_str(), Some("invalid-key"));
    }
}
