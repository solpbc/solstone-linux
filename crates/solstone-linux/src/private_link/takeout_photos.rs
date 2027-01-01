// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::{LinkOutcome, PrivateLinkCapability};
use crate::upload::{CapturedAssociation, UploadClient};
use serde_json::Value;
use solstone_import_archive::photos::transport::{Error, MAX_REPLY, MAX_REQUEST, PATH, response};
use std::{sync::Arc, time::Duration};

/// A transfer is permanently bound to the association captured before review.
pub struct PhotosLink {
    client: Arc<UploadClient>,
    association: CapturedAssociation,
}

struct BlockingPeer {
    link: PhotosLink,
    handle: tokio::runtime::Handle,
    changed: Box<dyn Fn() + Send + Sync>,
}
impl solstone_import_archive::photos::Peer for BlockingPeer {
    fn current(&self) -> bool {
        self.link.current()
    }
    fn capability(&self) -> Result<Value, Error> {
        self.handle.block_on(self.link.capability())
    }
    fn post(&self, body: &Value) -> Result<Value, Error> {
        self.handle.block_on(self.link.post(body))
    }
    fn changed(&self) {
        (self.changed)()
    }
}

impl PhotosLink {
    pub fn controller(
        self,
        dir: &std::path::Path,
        handle: tokio::runtime::Handle,
        changed: impl Fn() + Send + Sync + 'static,
    ) -> solstone_import_archive::photos::Controller {
        solstone_import_archive::photos::Controller::new(
            dir,
            Arc::new(BlockingPeer {
                link: self,
                handle,
                changed: Box::new(changed),
            }),
        )
    }

    pub fn new(client: Arc<UploadClient>) -> Self {
        let association = client.capture_association();
        Self {
            client,
            association,
        }
    }

    fn checked(&self) -> Result<&PrivateLinkCapability, Error> {
        let cap = self
            .association
            .capability
            .as_ref()
            .ok_or(Error::Unavailable)?;
        let facts = cap.facts().snapshot();
        if self.client.is_revoked()
            || facts.terminal_revocation
            || facts.pairing_required
            || facts.journal_mark_held
            || !self.client.association_is_current(&self.association)
        {
            return Err(Error::Unavailable);
        }
        Ok(cap)
    }

    pub fn current(&self) -> bool {
        self.checked().is_ok()
    }

    fn reply(&self, outcome: LinkOutcome) -> Result<Value, Error> {
        self.checked()?;
        if self
            .client
            .import_auth_failure(&self.association, &outcome)
            .is_some()
        {
            return Err(Error::Unavailable);
        }
        match outcome {
            LinkOutcome::Success { status, body } => response(status.as_u16(), &body),
            LinkOutcome::LocalRejected { status } => response(status.as_u16(), &[]),
            _ => Err(Error::Unavailable),
        }
    }

    pub async fn capability(&self) -> Result<Value, Error> {
        let result = self
            .checked()?
            .sources_catalog_get(None, Duration::from_secs(30))
            .await;
        Ok(self.reply(result)?["takeout_photos"].take())
    }

    pub async fn post(&self, body: &Value) -> Result<Value, Error> {
        let bytes = serde_json::to_vec(body).map_err(|_| Error::InvalidReply)?;
        if bytes.len() > MAX_REQUEST {
            return Err(Error::Limit);
        }
        let is_copy = body
            .get("action")
            .and_then(|action| action.get("op"))
            .and_then(Value::as_str)
            == Some("copy");
        let payload_bytes = bytes.len() as u64;
        let tracker = is_copy.then(|| self.client.transfer_activity());
        let mut guard = tracker.as_ref().map(|t| t.begin());
        let result = self
            .checked()?
            .send_optional_bounded(
                "POST",
                PATH,
                &[("Content-Type", "application/json")],
                bytes,
                Duration::from_secs(120),
                MAX_REPLY,
            )
            .await;
        let outcome = self.reply(result);
        // A copy the journal left out or held back added nothing.
        if is_copy
            && outcome
                .as_ref()
                .is_ok_and(|reply| matches!(reply["result"].as_str(), Some("received" | "linked")))
        {
            self.client.note_delivery_here(&self.association);
        }
        if is_copy
            && outcome.is_ok()
            && let Some(ref mut g) = guard
        {
            g.record_confirmed_bytes(payload_bytes);
        }
        outcome
    }
}

#[cfg(all(test, feature = "full-tests"))]
mod tests {
    use super::*;
    use crate::{
        config::Config, private_link::start_private_link_for_test,
        private_link_test_peer::PrivateLinkPeer, test_support::MutableClock,
    };
    use serde_json::json;
    #[tokio::test]
    async fn takeout_post_is_bounded_paired_and_does_not_follow_redirects() {
        let peer = PrivateLinkPeer::start().await;
        let (_state, owner) = start_private_link_for_test(peer.credential(), "desktop").await;
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let link = PhotosLink::new(Arc::new(UploadClient::new(
            &config,
            owner.capability(),
            Arc::new(MutableClock::new(0., 0.)),
        )));
        peer.set_route(
            "/app/sources/api/catalog",
            200,
            br#"{"takeout_photos":{"version":2,"mode":"in_place","review":"dashboard"}}"#.to_vec(),
        );
        assert!(solstone_import_archive::discovery::dashboard_photos(
            &link.capability().await.unwrap()
        ));
        let body = json!({"version":2,"action":{"op":"seal"}});
        let reply = json!({"pending":(0..45000).collect::<Vec<usize>>()});
        peer.set_route(PATH, 200, reply.to_string().into_bytes());
        assert_eq!(link.post(&body).await.unwrap(), reply);
        for code in [307, 503] {
            peer.set_route(PATH, code, reply.to_string().into_bytes());
            assert!(link.post(&body).await.is_err());
        }
        peer.set_route(PATH, 200, vec![b' '; MAX_REPLY + 1]);
        assert!(link.post(&body).await.is_err());
        let requests = peer.requests();
        assert_eq!(requests.len(), 5);
        for r in &requests[1..] {
            assert_eq!(r.path, PATH);
            assert_eq!(r.method, "POST");
            assert_eq!(serde_json::from_slice::<Value>(&r.body).unwrap(), body);
        }
    }

    #[tokio::test]
    async fn only_a_copy_the_journal_took_in_counts_as_a_delivery() {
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
        let link = PhotosLink::new(client.clone());
        let tracker = client.transfer_activity();
        let body = json!({"version": 2, "action": {"op": "copy"}});
        for result in ["left_out", "suppressed", "received"] {
            peer.set_route(
                PATH,
                200,
                json!({"result": result}).to_string().into_bytes(),
            );
            assert!(link.post(&body).await.is_ok());
            assert_eq!(
                tracker.deliveries().confirmed(None),
                result == "received",
                "{result}"
            );
        }
    }

    #[tokio::test]
    async fn transfer_activity_activates_only_on_2xx_uploads_survives_rebind_and_decays_at_15s() {
        let peer = PrivateLinkPeer::start().await;
        let (_state, owner) = start_private_link_for_test(peer.credential(), "desktop").await;
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let clock = Arc::new(MutableClock::new(1_000.0, 1_000.0));
        let client = Arc::new(UploadClient::new(
            &config,
            owner.capability(),
            clock.clone(),
        ));
        let tracker = client.transfer_activity();
        assert!(!tracker.is_active());

        let link = PhotosLink::new(client.clone());
        let ok_reply = json!({"ok": true}).to_string().into_bytes();
        peer.set_route(PATH, 200, ok_reply.clone());

        // Non-copy takeout operations never activate transfer activity.
        for op in ["status", "cancel", "seal"] {
            let body = json!({"version": 2, "action": {"op": op}});
            assert!(link.post(&body).await.is_ok());
            assert!(
                !tracker.is_active(),
                "non-copy takeout op {op} must not activate transfer tracker"
            );
        }

        // Failed copy (413 / 500) releases in_flight and records 0 bytes.
        for status in [413, 500] {
            peer.set_route(PATH, status, b"{\"error\":\"no\"}".to_vec());
            let body = json!({"version": 2, "action": {"op": "copy"}});
            assert!(link.post(&body).await.is_err());
            assert!(
                !tracker.is_active(),
                "failed copy {status} must not activate transfer tracker"
            );
        }

        // Successful 200 copy activates and decays after 15.0s.
        peer.set_route(PATH, 200, ok_reply);
        let copy_body = json!({"version": 2, "action": {"op": "copy"}});
        assert!(link.post(&copy_body).await.is_ok());
        assert!(tracker.is_active());
        clock.set_wall(1_014.9);
        clock.set_mono(1_014.9);
        assert!(tracker.is_active());
        clock.set_wall(1_015.1);
        clock.set_mono(1_015.1);
        assert!(!tracker.is_active());

        // Rebinding capability via install_capability keeps tracker attached; read-only
        // endpoints stay calm while upload endpoints activate on 2xx.
        let (_state2, owner2) = start_private_link_for_test(peer.credential(), "desktop").await;
        client.install_capability(owner2.capability());
        let cap = client.capability().unwrap();

        #[cfg(feature = "glow")]
        {
            peer.set_route("/api/system/status", 200, b"{}".to_vec());
            peer.set_route("/app/devices/ingest/glow/bundle", 200, b"bundle".to_vec());
            let _ = cap
                .glow_request("/api/system/status", Vec::new(), None)
                .await;
            assert!(!tracker.is_active());
            let _ = cap
                .glow_request("/app/devices/ingest/glow/bundle", Vec::new(), None)
                .await;
            assert!(!tracker.is_active());

            // Glow upload part failing 413 records 0 bytes; 200 activates.
            peer.set_route("/app/devices/ingest/glow/part", 413, b"{}".to_vec());
            let _ = cap
                .glow_request("/app/devices/ingest/glow/part", b"chunk".to_vec(), None)
                .await;
            assert!(!tracker.is_active());

            peer.set_route("/app/devices/ingest/glow/part", 200, b"{}".to_vec());
            let _ = cap
                .glow_request("/app/devices/ingest/glow/part", b"chunk".to_vec(), None)
                .await;
            assert!(tracker.is_active());
        }
        #[cfg(not(feature = "glow"))]
        let _ = cap;
    }
}
