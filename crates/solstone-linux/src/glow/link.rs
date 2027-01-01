// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::{
    bounded, save,
    scene::{Bundle, Scene},
    store,
};
use crate::private_file::{CachedRead, StampCache, invalidate_cached_regular, load_cached_regular};
use crate::upload::{CapturedAssociation, UploadClient};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

const CACHE_LIMIT: usize = 600 * 1024;
const CONFLICTS_LIMIT: usize = 512 * 1024;

type PairConflicts = (String, Vec<String>);

static CACHE_FILES: Mutex<StampCache<Arc<CachedGlow>>> = Mutex::new(StampCache::new());
static CONFLICTS_FILES: Mutex<StampCache<Arc<PairConflicts>>> = Mutex::new(StampCache::new());

pub(super) fn invalidate_path(path: &Path) {
    invalidate_cached_regular(&CACHE_FILES, path);
    invalidate_cached_regular(&CONFLICTS_FILES, path);
}

#[cfg(test)]
pub(super) fn test_cache_open_count(path: &Path) -> usize {
    crate::private_file::test_cached_open_count(&CACHE_FILES, path)
}

#[cfg(test)]
pub(super) fn test_conflicts_open_count(path: &Path) -> usize {
    crate::private_file::test_cached_open_count(&CONFLICTS_FILES, path)
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct Cache {
    pair: String,
    active: bool,
    success: Option<u64>,
    bundle: Option<Bundle>,
}

pub(super) struct CachedGlow {
    cache: Cache,
    ready_stars: bool,
    ready_garden: bool,
}

impl CachedGlow {
    fn from_cache(cache: Cache) -> Self {
        let (ready_stars, ready_garden) = if cache.active {
            match cache.bundle.as_ref() {
                Some(bundle) => (bundle.scene(false).is_some(), bundle.scene(true).is_some()),
                None => (false, false),
            }
        } else {
            (false, false)
        };
        Self {
            cache,
            ready_stars,
            ready_garden,
        }
    }

    pub(super) fn is_active(&self) -> bool {
        self.cache.active
    }

    pub(super) fn is_ready(&self, garden: bool) -> bool {
        if garden {
            self.ready_garden
        } else {
            self.ready_stars
        }
    }

    pub(super) fn scene(&self, garden: bool) -> Option<Scene> {
        if !self.cache.active {
            return None;
        }
        self.cache.bundle.as_ref()?.scene(garden)
    }
}

pub(super) struct Peer {
    client: Arc<UploadClient>,
    pub assoc: CapturedAssociation,
    pub pair: String,
    root: PathBuf,
}

pub(super) fn cache_for_pair(path: &Path, pair: &str) -> Option<Arc<CachedGlow>> {
    match load_cached_regular(&CACHE_FILES, path, Some(CACHE_LIMIT), |bytes| {
        serde_json::from_slice::<Cache>(bytes)
            .ok()
            .map(|c| Arc::new(CachedGlow::from_cache(c)))
    }) {
        CachedRead::Present(cached) if cached.cache.pair == pair => Some(cached),
        _ => None,
    }
}

fn cache(path: &Path, pair: &str) -> Cache {
    cache_for_pair(path, pair)
        .map(|cached| cached.cache.clone())
        .unwrap_or_else(|| Cache {
            pair: pair.into(),
            ..Cache::default()
        })
}

pub(super) fn conflicts_for_pair(root: &Path, pair: &str) -> Option<Arc<(String, Vec<String>)>> {
    let path = root.join("conflicts");
    match load_cached_regular(&CONFLICTS_FILES, &path, Some(CONFLICTS_LIMIT), |bytes| {
        serde_json::from_slice::<(String, Vec<String>)>(bytes)
            .ok()
            .map(Arc::new)
    }) {
        CachedRead::Present(cached) if cached.0 == pair => Some(cached),
        _ => None,
    }
}
fn supported(body: &[u8]) -> Option<bool> {
    #[derive(Deserialize)]
    struct Status {
        capabilities: Vec<String>,
    }
    Some(
        serde_json::from_slice::<Status>(body)
            .ok()?
            .capabilities
            .iter()
            .any(|s| s == "glow"),
    )
}

impl Peer {
    pub fn current(client: &Arc<UploadClient>, root: &Path) -> Option<Self> {
        let assoc = client.capture_association();
        let pair = assoc.capability.as_ref()?.writer().pairing_id().to_owned();
        let peer = Self {
            client: client.clone(),
            assoc,
            pair,
            root: root.into(),
        };
        peer.valid().then_some(peer)
    }

    pub fn valid(&self) -> bool {
        let Some(cap) = &self.assoc.capability else {
            return false;
        };
        let f = cap.facts().snapshot();
        !self.client.is_revoked()
            && !f.terminal_revocation
            && !f.pairing_required
            && !f.private_state_invalid
            && !f.journal_mark_held
            && self.client.association_is_current(&self.assoc)
    }
    fn commit(&self, f: impl FnOnce() -> io::Result<()>) -> Option<()> {
        if !self.valid() {
            return None;
        }
        self.client.with_association_current(&self.assoc, f)?.ok()
    }
    // The guide and the settings pane can both commit preferences.
    pub(super) fn update_settings(&self, update: impl FnOnce(&mut super::Settings)) -> Option<()> {
        static WRITER: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = WRITER.lock().ok()?;
        if !self.active() {
            return None;
        }
        self.commit(|| {
            let mut current = super::Settings::read(&self.root, &self.pair)?;
            update(&mut current);
            current.persist(&self.root, &crate::private_file::NoWriteFault)
        })
    }

    pub fn online(&self) -> bool {
        self.assoc.capability.as_ref().is_some_and(|cap| {
            let f = cap.facts().snapshot();
            f.carrier_proven && !f.transport_unavailable
        })
    }
    pub(super) fn cached(&self) -> Option<Arc<CachedGlow>> {
        if !self.valid() {
            return None;
        }
        cache_for_pair(&self.root.join("cache"), &self.pair)
    }

    pub fn active(&self) -> bool {
        self.cached().is_some_and(|c| c.is_active())
    }
    pub fn scene(&self, garden: bool) -> Option<Scene> {
        self.cached()?.scene(garden)
    }
    async fn request(
        &self,
        path: &str,
        body: Vec<u8>,
        session: Option<&str>,
    ) -> Option<(u16, Vec<u8>)> {
        if !self.valid() {
            return None;
        }
        let result = self
            .assoc
            .capability
            .as_ref()?
            .glow_request(path, body, session)
            .await?;
        self.valid().then_some(result)
    }

    async fn refresh(&self) -> Option<()> {
        let (200, body) = self.request("/api/system/status", vec![], None).await? else {
            return None;
        };
        let active = supported(&body)?;
        let file = self.root.join("cache");
        let mut c = cache(&file, &self.pair);
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()?
            .as_secs();
        let due = active && c.success.is_none_or(|t| now.saturating_sub(t) >= 86400);
        if active != c.active {
            c.active = active;

            self.commit(|| save(&file, &c))?;
        }
        if !active {
            return None;
        }
        if due {
            match self
                .request("/app/devices/ingest/glow/bundle", vec![], None)
                .await
            {
                Some((200, body)) => {
                    if let Ok(b) = serde_json::from_slice::<Bundle>(&body)
                        && b.scene(false).is_some()
                    {
                        c.bundle = Some(b);
                        c.success = Some(now);
                        self.commit(|| save(&file, &c))?;
                    }
                }
                Some((404 | 405, _)) => return None,
                _ => {}
            }
        }
        Some(())
    }

    pub(super) fn conflicts(&self) -> Vec<String> {
        conflicts_for_pair(&self.root, &self.pair)
            .map(|entry| entry.1.clone())
            .unwrap_or_default()
    }

    async fn send(&self, dir: &Path, id: &str) -> Option<()> {
        if store::has_live_twin(&self.root, id).ok()? {
            return None;
        }
        let finish = bounded(&dir.join("finish"), 4 << 20).ok()?;
        let meta: Value = serde_json::from_slice(&finish).ok()?;
        let count = meta["parts"].as_u64()?;
        if count == 0 || meta["id"] != id {
            return None;
        }
        let progress = self.root.join("progress");
        let key = (&self.pair, id);
        let mut index = bounded(&progress, 4096)
            .ok()
            .and_then(|b| serde_json::from_slice::<(String, String, u64)>(&b).ok())
            .filter(|p| p.0 == *key.0 && p.1 == key.1 && p.2 <= count)
            .map_or(0, |p| p.2);
        loop {
            let (path, body, part) = if index == count {
                ("/app/devices/ingest/glow/finish", finish.clone(), None)
            } else {
                (
                    "/app/devices/ingest/glow/part",
                    bounded(&dir.join(index.to_string()), 4 << 20).ok()?,
                    Some(index),
                )
            };
            let digest = format!("{:x}", Sha256::digest(&body));
            if body.is_empty() {
                return None;
            }
            if part.is_some() {
                let encoded: Value = serde_json::from_slice(&body).ok()?;
                if encoded["id"] != id || encoded["index"] != index {
                    return None;
                }
            }
            let session = if part.is_none() && dir.join("session").try_exists().ok()? {
                Some(String::from_utf8(bounded(&dir.join("session"), 36).ok()?).ok()?)
            } else {
                None
            };
            let (status, reply) = self.request(path, body, session.as_deref()).await?;
            let result: Value = serde_json::from_slice(&reply).ok()?;
            if status == 409 && result["reason_code"] == "glow_conflict" {
                let mut conflicts = self.conflicts();
                conflicts.push(id.to_owned());
                self.commit(|| save(&self.root.join("conflicts"), &(&self.pair, conflicts)))?;
                return None;
            }
            if status == 409 && incomplete(&result) {
                self.commit(|| save(&progress, &(key.0, key.1, 0)))?;
                return None;
            }
            if !receipt(status, &result, id, part, &digest) {
                return None;
            }
            if part.is_none() {
                self.client.note_delivery_here(&self.assoc);
                return self.commit(|| store::retire(&self.root, dir));
            }
            index += 1;
            self.commit(|| save(&progress, &(key.0, key.1, index)))?;
        }
    }
}

fn incomplete(v: &Value) -> bool {
    v["reason_code"] == "glow_incomplete"
}
fn receipt(status: u16, result: &Value, id: &str, index: Option<u64>, digest: &str) -> bool {
    matches!(status, 200 | 201)
        && result["id"] == id
        && result["sha256"] == digest
        && match index {
            Some(i) => result["index"] == i,
            None => result.get("index").is_none(),
        }
}

pub(super) async fn worker(
    client: Arc<UploadClient>,
    root: PathBuf,
    wake: Arc<tokio::sync::Notify>,
) {
    let mut delay = 15;
    loop {
        let mut delivered = false;
        if let Some(peer) = Peer::current(&client, &root)
            && peer.refresh().await.is_some()
            && let Ok(entries) = fs::read_dir(&root)
        {
            let mut dirs: Vec<_> = entries.flatten().map(|e| e.path()).collect();
            dirs.sort();
            let conflicts = peer.conflicts();
            for path in dirs {
                if let Some(id) = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.strip_prefix("ready-"))
                {
                    if conflicts.iter().any(|entry| entry == id) {
                        continue;
                    }
                    if peer.send(&path, id).await.is_none() {
                        if peer.conflicts().iter().any(|entry| entry == id) {
                            continue;
                        }
                        break;
                    }
                    delivered = true;
                }
            }
        }
        if delivered {
            delay = 15
        }
        tokio::select! {
           _=tokio::time::sleep(Duration::from_secs(delay))=>delay=(delay*2).min(300),
           _=wake.notified()=>delay=15,
        }
    }
}

#[test]
fn glow_status_and_receipts() {
    use serde_json::json;
    assert_eq!(supported(br#"{"capabilities":["glow",null]}"#), None);
    assert_eq!(supported(br#"{"capabilities":["glows"]}"#), Some(false));
    assert_eq!(supported(br#"{"capabilities":["glow"]}"#), Some(true));
    let part = json!({"id":"a","sha256":"s","index":2});
    assert!(receipt(201, &part, "a", Some(2), "s"));
    for (code, id, i, h) in [
        (202, "a", Some(2), "s"),
        (200, "b", Some(2), "s"),
        (200, "a", Some(2), "x"),
        (200, "a", None, "s"),
        (200, "a", Some(1), "s"),
    ] {
        assert!(!receipt(code, &part, id, i, h));
    }
    assert!(receipt(
        200,
        &json!({"id":"a","sha256":"s"}),
        "a",
        None,
        "s"
    ));
}

#[cfg(all(test, feature = "full-tests"))]
#[tokio::test]
async fn glow_peer_replay_and_retirement() {
    use crate::{
        config::Config, private_link::start_private_link_for_test,
        private_link_test_peer::PrivateLinkPeer, test_support::MutableClock,
    };
    use serde_json::json;
    let remote = PrivateLinkPeer::start().await;
    let (_link, owner) = start_private_link_for_test(remote.credential(), "desktop").await;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("glow");
    super::ensure(&root).unwrap();
    let config = Config {
        base_dir: tmp.path().join("data"),
        config_dir: tmp.path().join("config"),
        ..Config::default()
    };
    let client = Arc::new(UploadClient::new(
        &config,
        owner.capability(),
        Arc::new(MutableClock::new(0.0, 0.0)),
    ));
    let peer = Peer::current(&client, &root).unwrap();
    const STATUS: &str = "/api/system/status";
    const BUNDLE: &str = "/app/devices/ingest/glow/bundle";
    const PART: &str = "/app/devices/ingest/glow/part";
    const FINISH: &str = "/app/devices/ingest/glow/finish";
    let calls = |path: &str| remote.requests().iter().filter(|r| r.path == path).count();
    remote.set_route(STATUS, 200, br#"{"capabilities":[]}"#.to_vec());
    assert!(peer.refresh().await.is_none());
    assert_eq!(calls(BUNDLE), 0);
    remote.set_route(
        STATUS,
        200,
        br#"{"capabilities":["glow"],"dashboard_locked":true}"#.to_vec(),
    );
    remote.set_route(BUNDLE, 200, b"{}".to_vec());
    assert!(peer.refresh().await.is_some());
    assert!(peer.refresh().await.is_some());
    assert_eq!(calls(BUNDLE), 2);
    assert!(peer.scene(true).is_none());
    let mut c = cache(&root.join("cache"), &peer.pair);
    c.success = Some(
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    );
    save(&root.join("cache"), &c).unwrap();
    assert!(peer.refresh().await.is_some());
    assert_eq!(calls(BUNDLE), 2);
    let mut draft = store::Draft::open(&root, "2026-12-12T23:59:58.000-07:00".into()).unwrap();
    draft.mode(10, true).unwrap();
    draft.replace(20, "café".into()).unwrap();
    drop(draft);
    store::freeze(&root).unwrap();
    let dir = fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.join("finish").is_file())
        .unwrap();
    let session = "94b31086-8737-41f3-b682-0678504526a6";
    fs::write(dir.join("session"), session).unwrap();
    let finish = fs::read(dir.join("finish")).unwrap();
    let f: Value = serde_json::from_slice(&finish).unwrap();
    let id = f["id"].as_str().unwrap();
    let part = fs::read(dir.join("0")).unwrap();
    let receipt = |b: &[u8]| json!({"id":id,"sha256":format!("{:x}",Sha256::digest(b))});
    let mut ack = receipt(&part);
    ack["index"] = json!(0);
    remote.set_route(PART, 201, b"{}".to_vec());
    assert!(peer.send(&dir, id).await.is_none());
    assert_eq!(calls(FINISH), 0);
    remote.set_route(PART, 200, serde_json::to_vec(&ack).unwrap());
    remote.set_route(
        FINISH,
        409,
        br#"{"reason_code":"glow_incomplete"}"#.to_vec(),
    );
    assert!(peer.send(&dir, id).await.is_none());
    remote.set_route(FINISH, 200, serde_json::to_vec(&receipt(&part)).unwrap());
    assert!(peer.send(&dir, id).await.is_none());
    assert!(dir.exists());
    assert_eq!(calls(PART), 3);
    let gate = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let response = serde_json::to_vec(&receipt(&finish)).unwrap();
    remote.set_pending_route(FINISH, 201, response.clone(), gate.clone(), true);
    let n = remote.requests().len();
    let (late, _) = tokio::join!(peer.send(&dir, id), async {
        remote.wait_for_requests(n + 1).await;
        client.install_capability(owner.capability());
        gate.store(true, std::sync::atomic::Ordering::Release);
        remote.notify_response_gates();
    });
    assert!(late.is_none());
    assert!(dir.exists());
    assert_eq!(calls(PART), 3);
    remote.set_route(FINISH, 409, br#"{"reason_code":"glow_conflict"}"#.to_vec());
    let current = Peer::current(&client, &root).unwrap();
    assert!(current.send(&dir, id).await.is_none());
    assert_eq!(current.conflicts(), [id]);
    assert!(dir.exists());
    super::forget(tmp.path());
    assert!(current.conflicts().is_empty());
    assert!(!root.join("cache").exists());
    remote.set_route(FINISH, 200, response);
    let current = Peer::current(&client, &root).unwrap();
    current.refresh().await.unwrap();
    current.send(&dir, id).await.unwrap();
    assert_eq!(calls(PART), 4);
    assert!(!dir.exists());
    for request in remote.requests() {
        if request.path == PART || request.path == FINISH {
            assert_eq!(request.method, "POST");
            assert_eq!(
                request
                    .headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("x-solstone-glow-session"))
                    .map(|(_, v)| v.as_str()),
                (request.path == FINISH).then_some(session)
            );
            assert!(
                request.headers.iter().any(|(k, v)| k
                    .eq_ignore_ascii_case("x-solstone-protocol-version")
                    && v == "3")
            );
            assert_eq!(
                &request.body,
                if request.path == PART { &part } else { &finish }
            );
        }
    }
}

#[cfg(all(test, feature = "full-tests"))]
#[tokio::test]
#[ignore = "requires a private display, isolated Pulse server and sealed helper"]
async fn glow_sealed_session() {
    use crate::{
        config::Config, private_link::start_private_link_for_test,
        private_link_test_peer::PrivateLinkPeer, test_support::MutableClock,
    };
    let lab = PathBuf::from(std::env::var_os("GLOW_TEST_FIXTURE").unwrap());
    let body = fs::read(lab.join("bundle.json")).unwrap();
    let remote = PrivateLinkPeer::start().await;
    let (_link, owner) = start_private_link_for_test(remote.credential(), "desktop").await;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("glow");
    super::ensure(&root).unwrap();
    let config = Config {
        base_dir: tmp.path().join("data"),
        config_dir: tmp.path().join("config"),
        ..Config::default()
    };
    let client = Arc::new(UploadClient::new(
        &config,
        owner.capability(),
        Arc::new(MutableClock::new(0.0, 0.0)),
    ));
    let peer = Peer::current(&client, &root).unwrap();
    const STATUS: &str = "/api/system/status";
    const BUNDLE: &str = "/app/devices/ingest/glow/bundle";
    remote.set_route(
        STATUS,
        200,
        br#"{"capabilities":["glow"],"dashboard_locked":true}"#.to_vec(),
    );
    remote.set_route(BUNDLE, 503, vec![]);
    peer.refresh().await.unwrap();
    assert!(peer.scene(false).is_none());
    remote.set_route(BUNDLE, 200, body);
    peer.refresh().await.unwrap();
    remote.set_route(STATUS, 200, br#"{"capabilities":[]}"#.to_vec());
    assert!(peer.refresh().await.is_none());
    assert!(peer.scene(false).is_none());
    remote.set_route(
        STATUS,
        200,
        br#"{"capabilities":["glow"],"dashboard_locked":true}"#.to_vec(),
    );
    peer.refresh().await.unwrap();
    assert_eq!(
        remote
            .requests()
            .iter()
            .filter(|r| r.path == BUNDLE)
            .count(),
        2
    );
    remote.set_route(STATUS, 503, vec![]);
    assert!(peer.refresh().await.is_none());
    let raw = fs::read(root.join("cache")).unwrap();
    let mut bad: Value = serde_json::from_slice(&raw).unwrap();
    bad["bundle"]["garden"] = Value::String("bad".into());
    save(&root.join("cache"), &bad).unwrap();
    assert!(peer.scene(false).is_none());
    super::write(&root.join("cache"), &raw).unwrap();
    let scene = peer.scene(false).unwrap();
    assert_eq!(scene.words, ["marigold"]);
    assert!(peer.scene(true).is_some());
    let (tx, rx) = std::sync::mpsc::channel();
    assert!(
        super::SERVICE
            .set(super::Service {
                root: root.clone(),
                client,
                tx,
                wake: Arc::default(),
                busy: false.into(),
                failed: false.into(),
                save_failed: false.into(),
                full: false.into(),
                from_tray: false.into(),
                obstacle: None.into(),
                lock_unseen: None.into(),
            })
            .is_ok()
    );
    let mut settings = super::Settings::read(&root, &peer.pair).unwrap();
    settings.garden = lab.join("garden").exists();
    settings.microphone = Some("labMic".into());
    let request = serde_json::to_string(&settings).unwrap();
    let location = root.join("settings");
    super::write(&location, b"{").unwrap();
    assert!(peer.update_settings(|s| s.guided = true).is_none());
    assert!(super::action("tray").is_none());
    let status: Value = serde_json::from_str(&super::action("status").unwrap()).unwrap();
    assert_eq!(status["failed"], true);
    assert_eq!(fs::read(&location).unwrap(), b"{");
    fs::remove_file(&location).unwrap();
    fs::create_dir(&location).unwrap();
    assert!(super::action(&request).is_none());
    fs::remove_dir(&location).unwrap();
    super::action(&request).unwrap();
    assert!(!super::Settings::read(&root, &peer.pair).unwrap().guided);
    super::action("tray").unwrap();
    assert!(matches!(rx.try_recv(), Ok(super::TrayCommand::Glow)));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let opening = super::Running::launch(&runtime, 1).unwrap();
    if lab.join("withdraw").exists() {
        tokio::time::sleep(std::time::Duration::from_secs(7)).await;
        assert!(!opening.done());
        assert!(!root.join("live").exists());
        remote.set_route(STATUS, 200, br#"{"capabilities":[]}"#.to_vec());
        assert!(peer.refresh().await.is_none());
    }
    let result = opening.task.await;
    runtime.shutdown_background();
    result.unwrap().unwrap();
    if lab.join("cancel").exists() || lab.join("withdraw").exists() {
        assert!(!super::Settings::read(&root, &peer.pair).unwrap().guided);
        assert!(!root.join("live").exists());
        assert!(
            !fs::read_dir(&root)
                .unwrap()
                .any(|e| e.unwrap().path().join("finish").exists())
        );
        return;
    }
    // An edit from a pane opened before the guide must not reset acknowledgement.
    super::action(&request).unwrap();
    let saved = super::Settings::read(&root, &peer.pair).unwrap();
    assert!(saved.guided);
    assert_eq!(saved.microphone, settings.microphone);
    let send = fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.join("finish").is_file())
        .unwrap();
    super::forget(root.parent().unwrap());
    assert!(!root.join("cache").exists());
    let output = lab.join("send");
    fs::create_dir(&output).unwrap();
    for entry in fs::read_dir(send).unwrap().flatten() {
        fs::copy(entry.path(), output.join(entry.file_name())).unwrap();
    }
}
