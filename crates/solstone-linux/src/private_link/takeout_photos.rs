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
        self.reply(result)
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
}
