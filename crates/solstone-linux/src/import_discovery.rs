// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{
    PhotosLink,
    config::Config,
    folders::FoldersHandle,
    import::ImportHandle,
    observer::StateSnapshot,
    private_link::PrivateLinkCapability,
    sources_catalog::{CatalogHandle, SourcesCatalogStatus},
    takeout_photos_model::{TakeoutPhotosPhase, parse_phase},
    upload::{CapturedAssociation, UploadClient},
};
use serde_json::{Value, json};
use solstone_import_archive::{
    discovery::{self, Discovery, Effect},
    photos::{Checkpoint, Controller, OwnedGrant, transport::Error},
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;

fn downloads(home: &Path, config: &str) -> Option<PathBuf> {
    let value = config
        .lines()
        .find_map(|line| line.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?;
    let path = value.strip_prefix('"')?.strip_suffix('"')?;
    if path.contains(['\\', '"', '`']) {
        return None;
    }
    if let Some(rel) = path.strip_prefix("$HOME/") {
        return Some(home.join(rel));
    }
    let path = PathBuf::from(path);
    path.is_absolute().then_some(path)
}

/// What a photos import keeps from the journal, as `(sealed_waiting, holds_back, has_refused)`.
/// `dir` is where it saves its place. That is there from the owner's yes until the import
/// finishes or the owner ends it, so while it is there photos may remain.
fn photos_kept(state: &Value, dir: &Path) -> (u64, bool, bool) {
    let phase = parse_phase(state).unwrap_or(TakeoutPhotosPhase::Idle);
    let saved = !matches!(
        Checkpoint::new(dir).load(),
        Ok(Value::Null) | Err(Error::Unavailable)
    );
    (
        phase.sealed_waiting(),
        phase.holds_back() || saved,
        phase.has_refused(),
    )
}

/// Names a pairing's own directory. Takes no lock.
fn binding(capability: &PrivateLinkCapability) -> String {
    let writer = capability.writer();
    solstone_folder_sync::files::sha256_hex(
        format!("{}:{}", writer.identity_key(), writer.pairing_id()).as_bytes(),
    )
}

#[derive(Clone)]
struct Pair {
    binding: String,
    mark: Value,
    captured: CapturedAssociation,
}
struct Photos {
    pair: Pair,
    controller: Option<Arc<Controller>>,
    availability: &'static str,
}
pub(crate) struct Service {
    client: Arc<UploadClient>,
    config: PathBuf,
    private: PathBuf,
    desktop: watch::Receiver<StateSnapshot>,
    engine: Arc<Discovery>,
    photos: Mutex<Option<Photos>>,
}
impl Service {
    pub fn start(
        runtime: &tokio::runtime::Runtime,
        client: Arc<UploadClient>,
        config: &Config,
        mut desktop: watch::Receiver<StateSnapshot>,
        mut sleep: watch::Receiver<bool>,
    ) -> Option<Arc<Self>> {
        let private = config.state_dir().join("local-import");
        crate::private_file::ensure_private_directory(&private).ok()?;
        let home = std::env::home_dir()?;
        let xdg = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        let dirs = std::fs::read_to_string(xdg.join("user-dirs.dirs")).unwrap_or_default();
        let engine = Arc::new(
            Discovery::new(&private, home.clone(), downloads(&home, &dirs))
                .with_photos_slot()
                .with_small_mixed_notes_slot(),
        );
        let service = Arc::new(Self {
            client,
            config: config.config_dir.clone(),
            private,
            engine,
            photos: Mutex::default(),
            desktop: desktop.clone(),
        });
        let weak = Arc::downgrade(&service);
        runtime.spawn(async move {
            let mut timer = tokio::time::interval(Duration::from_secs(60));
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut away = desktop.borrow().away;
            let mut last_pair = String::new();
            loop {
                let mut action = tokio::select! {
                    _ = timer.tick() => "tick",
                    event = sleep.changed() => {
                        if event.is_err() { break }
                        if *sleep.borrow() { "lock" } else { "wake" }
                    },
                    event = desktop.changed() => {
                        if event.is_err() { break }
                        let previous = away;
                        away = desktop.borrow().away;
                        if !away && previous { "wake" } else { "status" }
                    }
                };
                let Some(d) = weak.upgrade() else { break };
                let pair = d.pair();
                let binding = pair.as_ref().map_or("", |p| p.binding.as_str());
                let changed = binding != last_pair;
                if changed {
                    if !last_pair.is_empty() {
                        d.clear_photos();
                    }
                    last_pair = binding.to_owned();
                    action = "wake";
                }
                if let Some(p) = pair {
                    let locked = away || *sleep.borrow();
                    d.engine.update(
                        &p.binding,
                        p.mark["words"].as_str().unwrap_or_default(),
                        None,
                        locked,
                    );
                    if !locked && matches!(action, "wake" | "tick") && d.engine.subscribed() {
                        tokio::spawn(async move {
                            d.action(action, "", None).await;
                        });
                    }
                } else if changed || d.engine.subscribed() {
                    d.engine.update("", "", None, true)
                }
            }
        });
        Some(service)
    }
    fn pair(&self) -> Option<Pair> {
        let assoc = self.client.capture_association();
        let cap = assoc.capability.as_ref()?;
        let facts = cap.facts().snapshot();
        if self.client.is_revoked()
            || facts.terminal_revocation
            || facts.journal_mark_held
            || facts.pairing_required
        {
            return None;
        }
        let writer = cap.writer();
        if !crate::journal_mark::is_pairing_confirmed(&self.config, writer.pairing_id()) {
            return None;
        }
        let spec = crate::mark_cache::render_spec(&crate::journal_mark::mark_jid(
            &writer.current_credential(),
        ))?;
        let binding = binding(cap);
        let mark = json!({"words":spec.words.join(" · "),"chips":[{"hex":spec.icon1.color.hex,"rotated":spec.icon1.rot!=0},{"hex":spec.icon2.color.hex,"rotated":spec.icon2.rot!=0}]});
        Some(Pair {
            binding,
            mark,
            captured: assoc,
        })
    }
    fn active(&self, p: &Pair) -> bool {
        !self.desktop.borrow().away
            && self.client.association_is_current(&p.captured)
            && !self.client.is_revoked()
    }
    fn clear_photos(&self) {
        if let Some(old) = self.photos.lock().unwrap().take() {
            tokio::task::spawn_blocking(move || {
                if let Some(c) = old.controller {
                    let _ = c.clear();
                }
            });
        }
    }
    async fn refresh(&self, fresh: bool) -> Option<Pair> {
        let p = self.pair()?;
        if !self.active(&p) {
            return None;
        }
        let catalog = CatalogHandle::new(self.client.clone())
            .fetch_document("")
            .await;
        if !self.active(&p) {
            return None;
        }
        let v = match catalog.status {
            SourcesCatalogStatus::Ok { catalog } => Some(
                json!({"version":catalog.version,"import_discovery":catalog.import_discovery,"takeout_photos":catalog.takeout_photos}),
            ),
            SourcesCatalogStatus::Unsupported => Some(Value::Null),
            SourcesCatalogStatus::Offline => None,
            _ => {
                self.engine.update("", "", None, true);
                self.clear_photos();
                return None;
            }
        };
        let availability = match v.as_ref() {
            None => "journal_offline",
            Some(v) if discovery::dashboard_photos(&v["takeout_photos"]) => "ready",
            Some(_) => "journal_unsupported",
        };
        let mut photos = self.photos.lock().unwrap();
        if photos
            .as_ref()
            .is_some_and(|a| !self.client.association_is_current(&a.pair.captured))
        {
            let old = photos.take().unwrap();
            tokio::task::spawn_blocking(move || {
                if let Some(c) = old.controller {
                    let _ = c.clear();
                }
            });
        }
        let dir = self.private.join(&p.binding);
        let availability = if availability == "ready"
            && crate::private_file::ensure_private_directory(&dir).is_err()
        {
            "service_unavailable"
        } else {
            availability
        };
        let slot = photos.get_or_insert_with(|| Photos {
            pair: p.clone(),
            controller: None,
            availability,
        });
        slot.availability = availability;
        if slot.controller.is_none() && availability == "ready" {
            slot.controller = Some(Arc::new(PhotosLink::new(self.client.clone()).controller(
                &dir,
                tokio::runtime::Handle::current(),
                || {},
            )));
        }
        if slot.controller.as_ref().is_some_and(|c| !c.storage_ready()) {
            slot.availability = "service_unavailable";
        }
        self.engine.update_local(
            &p.binding,
            p.mark["words"].as_str()?,
            v.as_ref(),
            false,
            slot.availability == "ready" && slot.controller.is_some(),
        );
        self.engine
            .authority(&p.binding, p.captured.authority_epoch());
        if slot.availability == "service_unavailable"
            && let Some(c) = slot.controller.take()
        {
            tokio::task::spawn_blocking(move || drop(c));
        }
        if fresh && v.is_none() {
            let _ = self.engine.action(&p.binding, "offline", "");
            return None;
        }
        Some(p)
    }
    pub fn state(&self, folders: &FoldersHandle) -> String {
        let Some(pair) = self.pair().filter(|p| self.active(p)) else {
            return json!({"unseen":0,"capability_issue":"offline","locked":true}).to_string();
        };
        self.engine
            .authority(&pair.binding, pair.captured.authority_epoch());
        let mut state = self.engine.state_for(&pair.binding);
        if state["one_time"].is_object() || state["repeat_check"].is_object() {
            let data: Value = serde_json::from_str(&folders.state_json()).unwrap_or_default();
            for key in ["one_time", "repeat_check"] {
                if let Some(location) = state[key]["location"].as_str() {
                    let overlap = data["folders"].as_array().is_some_and(|rows| {
                        rows.iter()
                            .filter_map(|r| r["path"].as_str())
                            .any(|p| Path::new(location).starts_with(p))
                    });
                    state[key]["overlaps_folders"] = json!(overlap);
                }
            }
        }
        state.to_string()
    }
    pub async fn stop(&self, id: &str, folders: &FoldersHandle) -> String {
        let Some(pair) = self.pair().filter(|p| self.active(p) && !id.is_empty()) else {
            return self.state(folders);
        };
        self.engine
            .authority(&pair.binding, pair.captured.authority_epoch());
        let engine = self.engine.clone();
        let binding = pair.binding.clone();
        let id = id.to_owned();
        let stopped = matches!(
            tokio::task::spawn_blocking(move || engine.action(&binding, "stop", &id)).await,
            Ok(Ok(Effect::None))
        );
        let mut view: Value = serde_json::from_str(&self.state(folders)).unwrap_or_default();
        if stopped && self.active(&pair) && view.get("repeat_check") == Some(&Value::Null) {
            view["stopped"] = json!(true);
        }
        view.to_string()
    }
    pub async fn action(&self, action: &str, id: &str, imports: Option<&ImportHandle>) {
        if action == "tick" && !self.engine.due() {
            return;
        }
        let fresh = matches!(action, "choose" | "confirm" | "prepare_photos");
        let p = if fresh
            || matches!(
                action,
                "check_folder"
                    | "check_downloads"
                    | "retry"
                    | "check_now"
                    | "enter"
                    | "tick"
                    | "wake"
            ) {
            self.refresh(fresh).await
        } else {
            self.pair()
        };
        let Some(pair) = p.filter(|p| self.active(p)) else {
            return;
        };
        self.engine
            .authority(&pair.binding, pair.captured.authority_epoch());
        let engine = self.engine.clone();
        let (binding, op, arg) = (pair.binding.clone(), action.to_owned(), id.to_owned());
        let Ok(Ok(effect)) =
            tokio::task::spawn_blocking(move || engine.action(&binding, &op, &arg)).await
        else {
            return;
        };
        if !self.active(&pair) {
            if let Effect::Import(choice) = effect {
                let _ = self.engine.finish(&choice, false);
            }
            return;
        }
        match effect {
            Effect::None => {}
            Effect::Reveal(path) => {
                crate::export_transfer::reveal_saved_file(&path).await;
            }
            Effect::Import(choice) => {
                let choice = Arc::new(choice);
                let engine = self.engine.clone();
                let copy = choice.clone();
                let captured = pair.captured.clone();
                let guard = Arc::new(move |paths: Option<(&Path, &Path)>| match paths {
                    Some((from, to)) => engine.publish_rename(&copy, from, to),
                    None if engine.current(&copy) => Ok(()),
                    None => Err(std::io::Error::other("changed")),
                });
                let accepted = if let (Some(imports), Ok(file)) = (imports, choice.file.try_clone())
                {
                    imports
                        .add_discovered(
                            choice
                                .path
                                .file_name()
                                .unwrap()
                                .to_string_lossy()
                                .into_owned(),
                            file,
                            guard,
                            captured,
                        )
                        .await
                } else {
                    false
                };
                let _ = self.engine.finish(&choice, accepted);
            }
            Effect::Photos(items) => {
                if let Some(controller) = self.controller(false)
                    && self.active(&pair)
                {
                    let grants = items
                        .into_iter()
                        .map(|c| OwnedGrant {
                            file: c.file,
                            length: c.length,
                            relative_name: c
                                .path
                                .file_name()
                                .unwrap()
                                .to_string_lossy()
                                .into_owned(),
                        })
                        .collect();
                    let _ = tokio::task::spawn_blocking(move || {
                        controller.prepare(grants, "discovery")
                    })
                    .await;
                }
            }
        }
    }
    fn controller(&self, local: bool) -> Option<Arc<Controller>> {
        self.photos
            .lock()
            .unwrap()
            .as_ref()
            .filter(|p| (local || p.availability == "ready") && self.active(&p.pair))
            .and_then(|p| p.controller.clone())
    }
    pub fn photos_state(&self) -> String {
        let guard = self.photos.lock().unwrap();
        let Some(p) = guard.as_ref().filter(|p| self.active(&p.pair)) else {
            return json!({"service_available":false,"availability":"service_unavailable","destination_mark":null,"phase":{"kind":"idle"}}).to_string();
        };
        json!({"service_available":p.availability!="service_unavailable","availability":p.availability,"destination_mark":p.pair.mark,"phase":p.controller.as_ref().map_or_else(||json!({"kind":"idle"}),|c|c.state())}).to_string()
    }
    /// What the photos import keeps, for the status. Unlike [`Self::photos_state`] it answers
    /// while the screen is locked, and before the owner has opened Import: nothing is started,
    /// and only the app's own saved place is read. The sampler calls this holding the sync
    /// facts, so it can't use [`Self::pair`], which waits for the credential.
    pub fn sample_photos(&self) -> (u64, bool, bool) {
        let Some(binding) = self.client.capability_now().as_ref().map(binding) else {
            return (0, false, false);
        };
        let photos = self.photos.lock().unwrap();
        let state = photos
            .as_ref()
            .filter(|p| p.pair.binding == binding)
            .and_then(|p| p.controller.as_ref())
            .map_or_else(|| json!({"kind":"idle"}), |c| c.state());
        drop(photos);
        photos_kept(&state, &self.private.join(binding))
    }
    pub async fn open_review(
        self: &Arc<Self>,
        id: String,
        window: &crate::window_control::WindowControlHandler,
    ) {
        let Some(pair) = self.refresh(true).await else {
            return;
        };
        let Some(controller) = self.controller(false) else {
            return;
        };
        let service = self.clone();
        window
            .open_when_current(Box::new(move || {
                if !service.active(&pair) || !Arc::ptr_eq(&service.controller(false)?, &controller)
                {
                    return None;
                }
                discovery::photos_review_path(&controller.state(), &id)
            }))
            .await;
    }
    pub async fn photos_action(&self, action: &str, id: &str) {
        if matches!(action, "confirm_import" | "select_range") {
            return;
        }
        if action == "start_from_discovery" {
            self.action("prepare_photos", id, None).await;
            return;
        }
        if matches!(action, "start_scan" | "retry_run" | "rescan_to_resume")
            && self.refresh(true).await.is_none()
        {
            return;
        }
        let local = matches!(action, "dismiss_run" | "cancel_run" | "remove_input_item");
        let Some(c) = self.controller(local) else {
            return;
        };
        if id.len() > 65536 {
            let _ = c.reject_pick(action, true);
            return;
        }
        let (action, id) = (action.to_owned(), id.to_owned());
        let _ = tokio::task::spawn_blocking(move || match action.as_str() {
            "pick_folder" => {
                let _ = c.pick(&action, &[PathBuf::from(id)]);
            }
            "pick_archives" | "add_more_parts" | "relocate_export" => {
                let _ = match serde_json::from_str::<Vec<PathBuf>>(&id) {
                    Ok(paths) => c.pick(&action, &paths),
                    Err(_) => c.reject_pick(&action, false),
                };
            }
            _ => {
                let _ = c.action(&action, &id);
            }
        })
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xdg_is_explicit() {
        let home = Path::new("/home/example");
        assert_eq!(
            downloads(home, "XDG_DOWNLOAD_DIR=\"$HOME/Descargas\""),
            Some(home.join("Descargas"))
        );
        assert_eq!(
            downloads(home, "XDG_DOWNLOAD_DIR=\"$HOME/\""),
            Some(home.to_owned())
        );
        assert_eq!(downloads(home, ""), None);
    }

    fn at_desk() -> StateSnapshot {
        StateSnapshot {
            mode: crate::observer::Mode::Idle,
            paused: false,
            segment_open: false,
            captures_today: 0,
            total_size_mb: 0,
            pause_until: None,
            segment_start_mono: None,
            process_start_mono: 0.,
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

    fn saved_place() -> Value {
        json!({"run":"a".repeat(64),"review_id":"b".repeat(64),"fingerprint":"c".repeat(64)})
    }

    #[test]
    fn a_saved_photos_import_is_kept_back_until_it_is_finished_or_ended() {
        let dir = tempfile::tempdir().unwrap();
        let store = Checkpoint::new(dir.path());
        let kept = |state: Value| photos_kept(&state, dir.path());
        assert_eq!(kept(json!({"kind":"idle"})), (0, false, false));
        let never_made = dir.path().join("never-made");
        assert_eq!(
            photos_kept(&json!({"kind":"idle"}), &never_made),
            (0, false, false)
        );

        store.save(&saved_place()).unwrap();
        // Before Import is opened, and while the owner picks the export again.
        for state in [
            json!({"kind":"idle"}),
            json!({"kind":"preparing"}),
            json!({"kind":"scanning"}),
            json!({"kind":"ready_to_review"}),
            json!({"kind":"interrupted","stage_before_interrupt":"scanning"}),
            json!({"kind":"interrupted","stage_before_interrupt":"transferring"}),
        ] {
            assert_eq!(kept(state.clone()), (0, true, false), "{state}");
        }
        // One that goes on by itself is still counted.
        let sending = json!({"kind":"transferring","chosen_total":5,"pending_to_deliver":2});
        assert_eq!(kept(sending).0, 2);

        std::fs::write(dir.path().join("takeout-photos.json"), b"{").unwrap();
        assert!(
            kept(json!({"kind":"idle"})).1,
            "damaged, so some may be left"
        );
        store.clear().unwrap();
        for kind in ["idle", "preparing", "completed", "cancelled"] {
            assert_eq!(kept(json!({"kind":kind})), (0, false, false), "{kind}");
        }
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test]
    async fn status_counts_a_paused_photos_import_without_import_being_opened() {
        use crate::{
            private_link::start_private_link_for_test, private_link_test_peer::PrivateLinkPeer,
            sync::WaitingSourcesRegistry, test_support::MutableClock,
        };
        let peer = PrivateLinkPeer::start().await;
        let (_state, owner) = start_private_link_for_test(peer.credential(), "desktop").await;
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(UploadClient::new(
            &config,
            owner.capability(),
            Arc::new(MutableClock::new(0., 0.)),
        ));
        let capability = client.capture_association().capability.unwrap();
        crate::private_file::ensure_private_directory(&config.config_dir).unwrap();
        crate::journal_mark::write_pairing_answer(
            &config.config_dir,
            capability.writer().pairing_id(),
        )
        .unwrap();
        let home = temp.path();
        // Each start of the app, with nothing opened.
        let start = || {
            let (lock, desktop) = watch::channel(at_desk());
            let service = Arc::new(Service {
                client: client.clone(),
                config: config.config_dir.clone(),
                private: home.to_owned(),
                desktop,
                engine: Arc::new(Discovery::new(home, home.to_owned(), None).with_photos_slot()),
                photos: Mutex::default(),
            });
            let sources = WaitingSourcesRegistry::default();
            sources.attach_sources(
                Default::default(),
                Default::default(),
                FoldersHandle::default(),
                Some(service.clone()),
            );
            let held = move || {
                sources
                    .sample_with_agent_sessions(0, None, &Arc::default(), &[], &[])
                    .holds_uncounted
            };
            (lock, service, held)
        };
        let (_lock, service, held) = start();
        assert!(!held(), "nothing was ever brought in");
        let dir = home.join(service.pair().unwrap().binding);
        std::fs::create_dir(&dir).unwrap();
        assert!(!held());
        // One left by an earlier pairing isn't this journal's.
        let other = home.join("other");
        std::fs::create_dir(&other).unwrap();
        Checkpoint::new(&other).save(&saved_place()).unwrap();
        assert!(!held());

        let store = Checkpoint::new(&dir);
        store.save(&saved_place()).unwrap();
        let (lock, service, held) = start();
        assert!(held(), "paused when the app stopped");
        lock.send_modify(|s| s.away = true);
        assert!(held(), "and while the screen is locked");
        let shown = || serde_json::from_str::<Value>(&service.photos_state()).unwrap();
        assert_eq!(
            shown()["phase"]["kind"],
            "idle",
            "nothing shows over the lock"
        );
        lock.send_modify(|s| s.away = false);
        // The sampler holds the sync facts. A token refresh that can't be saved wants them
        // while it holds the credential, and so can a pairing change.
        let writer = capability.writer();
        let answer = |held: Box<dyn FnOnce() -> bool + Send>| {
            let (send, answer) = std::sync::mpsc::channel();
            std::thread::spawn(move || send.send(held()));
            answer.recv_timeout(Duration::from_secs(5))
        };
        let (_lock, _service, sample) = start();
        let credential = writer.hold_credential_for_test();
        let sampled = answer(Box::new(sample));
        drop(credential);
        assert_eq!(sampled, Ok(true), "it doesn't wait for the credential");
        let (_lock, _service, sample) = start();
        let pairing = client.hold_capability_for_test();
        let sampled = answer(Box::new(sample));
        drop(pairing);
        assert!(sampled.is_ok(), "or for a pairing");
        assert!(peer.requests().is_empty(), "the journal wasn't asked");
        assert_eq!(store.load().unwrap(), saved_place(), "nothing was resumed");

        // The owner opens Import, and the same import is there to end.
        let catalog = || {
            let gate = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let body = json!({"version":1,"takeout_photos":{"version":2,"mode":"in_place","review":"dashboard"}});
            peer.set_pending_route(
                "/app/sources/api/catalog",
                200,
                serde_json::to_vec(&body).unwrap(),
                gate.clone(),
                false,
            );
            gate
        };
        let open = |gate: Arc<std::sync::atomic::AtomicBool>| {
            gate.store(true, std::sync::atomic::Ordering::Release);
            peer.notify_response_gates();
        };
        open(catalog());
        service.action("enter", "", None).await;
        assert_eq!(shown()["phase"]["reason"], "app_restarted");
        assert!(held());
        lock.send_modify(|s| s.away = true);
        assert!(held());
        lock.send_modify(|s| s.away = false);

        // The owner picks an export, and then cancels that or its scan.
        let export = home.join("takeout-001.zip");
        std::fs::write(&export, b"never read").unwrap();
        let picked = json!([export]).to_string();
        service.photos_action("pick_archives", &picked).await;
        assert_eq!(shown()["phase"]["kind"], "preparing");
        assert!(held());
        service.photos_action("dismiss_run", "").await;
        assert_eq!(shown()["phase"]["reason"], "app_restarted");
        assert!(held(), "the pick is cancelled, not the import");
        service.photos_action("pick_archives", &picked).await;
        let asked = peer.requests().len();
        let (first, scan) = (catalog(), service.clone());
        let scan = tokio::spawn(async move { scan.photos_action("start_scan", "").await });
        peer.wait_for_requests(asked + 1).await;
        let second = catalog();
        open(first);
        scan.await.unwrap();
        peer.wait_for_requests(asked + 2).await;
        assert_eq!(shown()["phase"]["kind"], "scanning");
        service.photos_action("cancel_run", "").await;
        open(second);
        tokio::time::timeout(Duration::from_secs(5), async {
            while shown()["phase"]["kind"] == "scanning" {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert!(held(), "the scan is cancelled, not the import");
        assert_eq!(shown()["phase"]["reason"], "app_restarted");
        assert_eq!(store.load().unwrap(), saved_place());

        service.photos_action("dismiss_run", "").await;
        assert_eq!(shown()["phase"]["kind"], "idle");
        assert!(!held(), "removed by the owner");
        let (_lock, _service, held) = start();
        assert!(!held(), "and still gone after a restart");
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn discovery_only_fetches_catalog_and_rejects_reinstalled_authority() {
        use crate::{
            private_link::start_private_link_for_test, private_link_test_peer::PrivateLinkPeer,
            test_support::MutableClock,
        };
        let peer = PrivateLinkPeer::start().await;
        let (_state, owner) = start_private_link_for_test(peer.credential(), "desktop").await;
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let client = Arc::new(UploadClient::new(
            &config,
            owner.capability(),
            Arc::new(MutableClock::new(0., 0.)),
        ));
        let capability = client.capture_association().capability.unwrap();
        crate::private_file::ensure_private_directory(&config.config_dir).unwrap();
        crate::journal_mark::write_pairing_answer(
            &config.config_dir,
            capability.writer().pairing_id(),
        )
        .unwrap();
        let (lock, desktop) = watch::channel(at_desk());
        let home = temp.path();
        let root = home.join("private-root");
        std::fs::create_dir(&root).unwrap();
        let data = root.join("sensitive.enex");
        let file = std::fs::File::create(&data).unwrap();
        file.set_len(128).unwrap();
        file.set_modified(std::time::SystemTime::now() - Duration::from_secs(10))
            .unwrap();
        drop(file);
        let service = Service {
            client: client.clone(),
            config: config.config_dir,
            private: home.to_owned(),
            desktop,
            engine: Arc::new(
                Discovery::new(home, home.to_owned(), Some(root.clone())).with_photos_slot(),
            ),
            photos: Mutex::default(),
        };
        let folders = FoldersHandle::default();
        let state = || serde_json::from_str::<Value>(&service.state(&folders)).unwrap();
        const PATH: &str = "/app/sources/api/catalog";
        peer.set_route(PATH, 404, vec![]);
        service.action("enter", "", None).await;
        assert_eq!(state()["capability_issue"], "unsupported");
        let photos = || serde_json::from_str::<Value>(&service.photos_state()).unwrap();
        assert_eq!(photos()["availability"], "journal_unsupported");
        assert!(service.controller(false).is_none());
        peer.set_route(
            PATH,
            200,
            serde_json::to_vec(
                &json!({"version":1,"import_discovery":{"version":1,"formats":["enex"]}}),
            )
            .unwrap(),
        );
        service.action("check_downloads", "", None).await;
        let checked = state();
        assert_eq!(photos()["availability"], "journal_unsupported");
        assert_eq!(
            checked["one_time"]["rows"][0]["name"], "sensitive.enex",
            "{checked}"
        );
        let row = checked["one_time"]["rows"][0]["id"].as_str().unwrap();
        service.action("choose", row, None).await;
        assert!(state()["confirmation"].is_object());
        lock.send_modify(|s| s.away = true);
        assert_eq!(state()["unseen"], 0);
        assert!(state()["one_time"].is_null());
        lock.send_modify(|s| s.away = false);
        client.install_capability(capability);
        service
            .action(
                "enable_repeat",
                checked["one_time"]["id"].as_str().unwrap(),
                None,
            )
            .await;
        assert!(state()["confirmation"].is_null());
        assert!(!service.engine.subscribed());
        let requests = peer.requests();
        assert_eq!(requests.len(), 3);
        for r in requests {
            assert_eq!(r.path, PATH);
            assert_eq!(r.method, "GET");
            assert!(r.body.is_empty());
            assert!(!format!("{:?}", r.headers).contains("sensitive"));
        }
        service.action("check_downloads", "", None).await;
        service
            .action(
                "enable_repeat",
                state()["one_time"]["id"].as_str().unwrap(),
                None,
            )
            .await;
        let repeat = state()["repeat_check"]["id"].as_str().unwrap().to_owned();
        lock.send_modify(|s| s.away = true);
        let locked: Value = serde_json::from_str(&service.stop(&repeat, &folders).await).unwrap();
        assert!(locked["stopped"].is_null());
        assert!(service.engine.subscribed());
        lock.send_modify(|s| s.away = false);
        let stale: Value = serde_json::from_str(&service.stop("stale", &folders).await).unwrap();
        assert!(stale["stopped"].is_null());
        assert!(service.engine.subscribed());
        let stopped: Value = serde_json::from_str(&service.stop(&repeat, &folders).await).unwrap();
        assert_eq!(stopped["stopped"], true);
        assert!(!service.engine.subscribed());
        let target = home.join("outside");
        std::fs::create_dir(&target).unwrap();
        let sentinel = target.join("takeout-photos.json");
        std::fs::write(&sentinel, b"must survive").unwrap();
        std::os::unix::fs::symlink(&target, home.join(service.pair().unwrap().binding)).unwrap();
        peer.set_route(PATH,200,serde_json::to_vec(&json!({"version":1,"import_discovery":{"version":1,"formats":["keep"]},"takeout_photos":{"version":2,"mode":"in_place","review":"dashboard"}})).unwrap());
        #[cfg(feature = "full-tests")]
        {
            let zip = root.join("mixed.zip");
            assert!(
                std::process::Command::new("python3")
                    .args([
                        "-c",
                        r#"
import sys, zipfile
with zipfile.ZipFile(sys.argv[1],"w") as z:
 z.writestr("Keep/one.json","{}")
 z.writestr("Google Photos/Album/still.jpg","fixture")
"#
                    ])
                    .arg(&zip)
                    .status()
                    .unwrap()
                    .success()
            );
            std::fs::File::options()
                .write(true)
                .open(&zip)
                .unwrap()
                .set_modified(std::time::SystemTime::now() - Duration::from_secs(10))
                .unwrap();
        }
        service.action("check_downloads", "", None).await;
        assert_eq!(state()["one_time"]["rows"], json!([]));
        assert_eq!(photos()["availability"], "service_unavailable");
        assert!(service.controller(true).is_none());
        #[cfg(feature = "full-tests")]
        {
            std::fs::remove_file(home.join(service.pair().unwrap().binding)).unwrap();
            service.action("check_downloads", "", None).await;
            let view = state();
            let row = &view["one_time"]["rows"][0];
            assert_eq!(row["kind"], "takeout_photos");
            let id = row["id"].as_str().unwrap();
            service.action("prepare_photos", id, None).await;
            assert_eq!(photos()["phase"]["kind"], "preparing");
            service
                .photos_action("add_more_parts", &"x".repeat(65537))
                .await;
            assert_eq!(photos()["phase"]["blocking_issue"]["kind"], "picker_limit");
            service.photos_action("pick_archives", "null").await;
            assert_eq!(
                photos()["phase"]["blocking_issue"]["kind"],
                "unreadable_input"
            );
            service
                .photos_action(
                    "pick_archives",
                    &json!([root.join("mixed.zip")]).to_string(),
                )
                .await;
            assert_eq!(photos()["phase"]["can_start_scan"], true);
            assert!(state()["confirmation"].is_null());
            assert!(
                peer.requests()
                    .iter()
                    .all(|r| r.path == PATH && r.method == "GET")
            );
        }
        service.clear_photos();
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"must survive");
        peer.shutdown().await;
    }

    #[test]
    fn small_mixed_takeout_opt_in_gate_keeps_default_model_safe_and_offers_notes_when_enabled() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let downloads = home.join("Downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        let zip_path = downloads.join("takeout-20261212T000000Z-001.zip");
        {
            let entries: &[(&str, &[u8])] = &[
                ("Takeout/Keep/note.json", &[b'k'; 9000]),
                ("Takeout/Google Photos/Album/a.jpg", &[b'p'; 500]),
            ];
            let mut bytes = Vec::new();
            let mut cd = Vec::new();
            for (name, data) in entries {
                let off = bytes.len() as u32;
                let n = name.len() as u16;
                let len = data.len() as u32;
                let mut lh = [0u8; 30];
                lh[0..4].copy_from_slice(&0x04034b50u32.to_le_bytes());
                lh[4..6].copy_from_slice(&20u16.to_le_bytes());
                lh[18..22].copy_from_slice(&len.to_le_bytes());
                lh[22..26].copy_from_slice(&len.to_le_bytes());
                lh[26..28].copy_from_slice(&n.to_le_bytes());
                let mut ch = [0u8; 46];
                ch[0..4].copy_from_slice(&0x02014b50u32.to_le_bytes());
                ch[6..30].copy_from_slice(&lh[4..28]);
                ch[42..46].copy_from_slice(&off.to_le_bytes());
                cd.extend_from_slice(&ch);
                cd.extend_from_slice(name.as_bytes());
                bytes.extend_from_slice(&lh);
                bytes.extend_from_slice(name.as_bytes());
                bytes.extend_from_slice(data);
            }
            let cd_start = bytes.len() as u32;
            let cd_len = cd.len() as u32;
            bytes.extend_from_slice(&cd);
            let mut eocd = [0u8; 22];
            eocd[0..4].copy_from_slice(&0x06054b50u32.to_le_bytes());
            eocd[8..10].copy_from_slice(&(entries.len() as u16).to_le_bytes());
            eocd[10..12].copy_from_slice(&(entries.len() as u16).to_le_bytes());
            eocd[12..16].copy_from_slice(&cd_len.to_le_bytes());
            eocd[16..20].copy_from_slice(&cd_start.to_le_bytes());
            bytes.extend_from_slice(&eocd);
            std::fs::write(&zip_path, bytes).unwrap();
        }
        std::fs::File::options()
            .write(true)
            .open(&zip_path)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(10))
            .unwrap();
        let catalog = json!({
            "version": 1,
            "import_discovery": {"version": 1, "formats": ["keep", "blogger"]},
            "takeout_photos": {"version": 2, "mode": "in_place", "review": "dashboard"},
        });

        // Default off: current shell_model::discovery_model::parse_state decodes cleanly.
        let default_engine =
            Discovery::new(&home, home.clone(), Some(downloads.clone())).with_photos_slot();
        default_engine.update_local("pair", "a b", Some(&catalog), false, true);
        default_engine
            .action("pair", "check_downloads", "")
            .unwrap();
        let raw = default_engine.state_for("pair").to_string();
        let parsed = crate::shell_model::discovery_model::parse_state(&raw)
            .expect("default-off state must decode under current shell_model");
        assert_eq!(parsed.one_time.unwrap().rows.len(), 1);

        // Opted in: offers Keep whole-ZIP send with whole_file_with_photos confirmation scope
        // and round-trips through shell_model::discovery_model::parse_state at every phase.
        let opted_in = Discovery::new(&home, home.clone(), Some(downloads))
            .with_photos_slot()
            .with_small_mixed_notes_slot();
        opted_in.update_local("pair", "a b", Some(&catalog), false, true);
        opted_in.action("pair", "check_downloads", "").unwrap();
        let state_before = opted_in.state_for("pair").to_string();
        let parsed_before = crate::shell_model::discovery_model::parse_state(&state_before)
            .expect("opted-in check state must decode under shell_model");
        let parsed_row = &parsed_before.one_time.as_ref().unwrap().rows[0];
        assert_eq!(
            parsed_row.kind,
            crate::shell_model::discovery_model::DiscoveryRowKind::TakeoutPhotos
        );
        assert!(parsed_row.includes_photos);
        assert_eq!(
            parsed_row.whole_zip_notes_kind,
            Some(crate::shell_model::discovery_model::DiscoveryWholeZipNotesKind::Keep)
        );
        assert_eq!(
            crate::shell_model::discovery_model::effective_photos_notes_kind(parsed_row),
            Some(crate::shell_model::discovery_model::DiscoveryWholeZipNotesKind::Keep)
        );
        assert!(
            !crate::shell_model::discovery_model::can_render_whole_file_confirmation(
                parsed_row,
                parsed_before.confirmation.as_ref()
            )
        );

        let row_id = parsed_row.id.clone();
        opted_in.action("pair", "choose", &row_id).unwrap();
        let state_confirming = opted_in.state_for("pair").to_string();
        let parsed_confirming = crate::shell_model::discovery_model::parse_state(&state_confirming)
            .expect("opted-in confirming state must decode under shell_model");
        let confirm = parsed_confirming
            .confirmation
            .as_ref()
            .expect("confirmation present after choose");
        assert_eq!(
            confirm.scope,
            crate::shell_model::discovery_model::DiscoveryConfirmationScope::WholeFileWithPhotos
        );
        let confirming_row = &parsed_confirming.one_time.as_ref().unwrap().rows[0];
        assert!(
            crate::shell_model::discovery_model::can_render_whole_file_confirmation(
                confirming_row,
                parsed_confirming.confirmation.as_ref()
            )
        );

        let Effect::Import(choice) = opted_in.action("pair", "confirm", &confirm.id).unwrap()
        else {
            panic!("expected Effect::Import");
        };
        assert_eq!(choice.kind, "keep");
        opted_in.finish(&choice, true).unwrap();

        let state_after = opted_in.state_for("pair").to_string();
        let parsed_after = crate::shell_model::discovery_model::parse_state(&state_after)
            .expect("post-finish state must decode under shell_model");
        assert!(parsed_after.confirmation.is_none());
        let after_row = &parsed_after.one_time.as_ref().unwrap().rows[0];
        assert_eq!(after_row.whole_zip_notes_kind, None);
        assert!(
            !crate::shell_model::discovery_model::can_render_whole_file_confirmation(
                after_row,
                parsed_after.confirmation.as_ref()
            )
        );
        let stale_confirm = crate::shell_model::discovery_model::ImportDiscoveryConfirmation {
            id: confirm.id.clone(),
            row_id: after_row.id.clone(),
            destination: confirm.destination.clone(),
            scope:
                crate::shell_model::discovery_model::DiscoveryConfirmationScope::WholeFileWithPhotos,
        };
        assert!(
            !crate::shell_model::discovery_model::can_render_whole_file_confirmation(
                after_row,
                Some(&stale_confirm)
            )
        );
    }
}
