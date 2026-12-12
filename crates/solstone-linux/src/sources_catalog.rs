// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Typed wire schema, classification, and daemon handle for `GET /app/sources/api/catalog`.

use std::sync::Arc;

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::private_link::{LinkOutcome, SYSTEM_STATUS_TIMEOUT};
use crate::upload::UploadClient;

pub const EXPECTED_CATALOG_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogWaiting {
    #[serde(default)]
    pub repairs_count: usize,
    #[serde(default)]
    pub staged_reviews: Vec<CatalogStagedReview>,
    #[serde(default)]
    pub active_uploads_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogStagedReview {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub days: Option<u64>,
    #[serde(default)]
    pub thoughts: Option<u64>,
    #[serde(default)]
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogSync {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub status_label: String,
    #[serde(default)]
    pub href: String,
    #[serde(default)]
    pub synonyms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogCategory {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogImporter {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub scope_label: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub synonyms: Vec<String>,
    #[serde(default)]
    pub family: Vec<String>,
    #[serde(default)]
    pub popular: bool,
    #[serde(default)]
    pub heavy_desktop: bool,
    #[serde(default)]
    pub has_guide: bool,
    #[serde(default)]
    pub accept: Option<String>,
    #[serde(default)]
    pub href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogDevice {
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub last_seen_at: Option<String>,
    #[serde(default)]
    pub active_sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CatalogDeviceSource {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub scope_label: String,
    #[serde(default)]
    pub synonyms: Vec<String>,
    #[serde(default)]
    pub active_on: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SourcesCatalog {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_discovery: Option<Box<serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takeout_photos: Option<Box<serde_json::Value>>,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub waiting: CatalogWaiting,
    #[serde(default)]
    pub syncs: Vec<CatalogSync>,
    #[serde(default)]
    pub categories: Vec<CatalogCategory>,
    #[serde(default)]
    pub importers: Vec<CatalogImporter>,
    #[serde(default)]
    pub devices: Vec<CatalogDevice>,
    #[serde(default)]
    pub devices_unavailable: bool,
    #[serde(default)]
    pub device_sources: Vec<CatalogDeviceSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SourcesCatalogStatus {
    Ok { catalog: SourcesCatalog },
    Unpaired,
    Refused,
    Unsupported,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcesCatalogDocument {
    pub v: u32,
    #[serde(flatten)]
    pub status: SourcesCatalogStatus,
    /// This computer's `sha256:<lowercase-hex-of-DER>` client identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_cid: Option<String>,
}

impl SourcesCatalogDocument {
    #[must_use]
    pub fn new(status: SourcesCatalogStatus, self_cid: Option<String>) -> Self {
        Self {
            v: 1,
            status,
            self_cid,
        }
    }

    #[must_use]
    pub fn encoded(&self) -> String {
        serde_json::to_string(self).expect("sources catalog document serializes")
    }
}

#[must_use]
pub fn decode_document(text: &str) -> Option<SourcesCatalogDocument> {
    serde_json::from_str::<SourcesCatalogDocument>(text)
        .ok()
        .filter(|doc| doc.v == 1)
}

#[must_use]
pub(crate) fn classify_catalog_outcome(outcome: &LinkOutcome) -> SourcesCatalogStatus {
    match outcome {
        LinkOutcome::Forbidden => SourcesCatalogStatus::Refused,
        LinkOutcome::LocalRejected { status }
            if *status == StatusCode::UNAUTHORIZED || *status == StatusCode::FORBIDDEN =>
        {
            SourcesCatalogStatus::Refused
        }
        LinkOutcome::LocalRejected { status }
            if *status == StatusCode::NOT_FOUND
                || *status == StatusCode::METHOD_NOT_ALLOWED
                || *status == StatusCode::NOT_IMPLEMENTED =>
        {
            SourcesCatalogStatus::Unsupported
        }
        LinkOutcome::Success { status, body } if *status == StatusCode::OK => {
            match serde_json::from_slice::<SourcesCatalog>(body) {
                Ok(catalog) if catalog.version == EXPECTED_CATALOG_VERSION => {
                    SourcesCatalogStatus::Ok { catalog }
                }
                Ok(_) => SourcesCatalogStatus::Unsupported,
                Err(_) => SourcesCatalogStatus::Offline,
            }
        }
        LinkOutcome::Success { status, .. } if *status == StatusCode::NOT_IMPLEMENTED => {
            SourcesCatalogStatus::Unsupported
        }
        LinkOutcome::Success { .. }
        | LinkOutcome::LocalRejected { .. }
        | LinkOutcome::TransportUnavailable => SourcesCatalogStatus::Offline,
    }
}

/// Daemon-side read-only catalog fetcher exposed over D-Bus.
#[derive(Clone, Default)]
pub struct CatalogHandle {
    pub(crate) discovery: Option<Arc<crate::import_discovery::Service>>,
    upload: Option<Arc<UploadClient>>,
}

impl CatalogHandle {
    #[must_use]
    pub fn new(upload: Arc<UploadClient>) -> Self {
        Self {
            upload: Some(upload),
            discovery: None,
        }
    }

    pub async fn fetch(&self, locale: &str) -> String {
        self.fetch_document(locale).await.encoded()
    }

    pub async fn fetch_document(&self, locale: &str) -> SourcesCatalogDocument {
        let Some(upload) = &self.upload else {
            return SourcesCatalogDocument::new(SourcesCatalogStatus::Unpaired, None);
        };
        let assoc = upload.capture_association();
        let fallback_facts = upload.link_fact_state();
        if upload.is_revoked()
            || fallback_facts
                .as_ref()
                .is_some_and(|facts| facts.terminal_revocation)
        {
            return SourcesCatalogDocument::new(SourcesCatalogStatus::Refused, None);
        }
        let Some(cap) = assoc.capability.clone() else {
            return SourcesCatalogDocument::new(SourcesCatalogStatus::Unpaired, None);
        };
        let facts = cap.facts().snapshot();
        if facts.terminal_revocation {
            return SourcesCatalogDocument::new(SourcesCatalogStatus::Refused, None);
        }
        if facts.pairing_required || facts.journal_mark_held {
            return SourcesCatalogDocument::new(SourcesCatalogStatus::Unpaired, None);
        }
        let cred = cap.writer().current_credential();
        let self_cid = crate::terminal::takeover_continuity::device_id(&cred);
        let effective_locale = if locale.trim().is_empty() {
            solstone_i18n::locale()
        } else {
            locale.trim()
        };
        let outcome = cap
            .sources_catalog_get(Some(effective_locale), SYSTEM_STATUS_TIMEOUT)
            .await;
        if !upload.association_is_current(&assoc) {
            return SourcesCatalogDocument::new(SourcesCatalogStatus::Offline, None);
        }
        let status = classify_catalog_outcome(&outcome);
        if matches!(status, SourcesCatalogStatus::Refused) {
            upload.import_auth_failure(&assoc, &outcome);
        }
        SourcesCatalogDocument::new(status, self_cid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::private_link::{compute_pairing_id, start_private_link_for_test};
    use crate::private_link_test_peer::PrivateLinkPeer;
    use crate::test_support::MutableClock;

    const CATALOG_PATH: &str = "/app/sources/api/catalog";

    fn sample_payload(device_cid: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "waiting": {
                "repairs_count": 1,
                "staged_reviews": [
                    {
                        "id": "20261204_120000",
                        "source": "apple_health",
                        "display_name": "Apple Health",
                        "file_name": "export.zip",
                        "days": null,
                        "thoughts": null,
                        "href": "/app/import/20261204_120000"
                    }
                ],
                "active_uploads_count": 2
            },
            "syncs": [
                {
                    "slug": "email",
                    "name": "email",
                    "description": "Messages from connected accounts",
                    "icon": "mail",
                    "status": "attention",
                    "status_label": "needs reconnect",
                    "href": "/app/sources/email",
                    "synonyms": ["gmail", "imap"]
                }
            ],
            "categories": [
                { "slug": "popular", "label": "popular" },
                { "slug": "blogs", "label": "blogs" }
            ],
            "importers": [
                {
                    "slug": "old_blogs",
                    "name": "old blogs",
                    "description": "Blog posts and archives",
                    "icon": "rss",
                    "scope_label": "blog export",
                    "categories": ["blogs"],
                    "synonyms": ["blog", "posts"],
                    "family": ["WordPress", "Blogger", "Tumblr"],
                    "popular": true,
                    "heavy_desktop": false,
                    "has_guide": true,
                    "accept": ".xml,.zip",
                    "href": "/app/import/#guide/old_blogs"
                }
            ],
            "devices": [
                {
                    "client_id": device_cid,
                    "label": "Work Linux",
                    "platform": "linux",
                    "kind": "computer",
                    "last_seen_at": "2026-12-04T10:00:00Z",
                    "active_sources": ["screen", "terminal"]
                }
            ],
            "devices_unavailable": false,
            "device_sources": [
                {
                    "slug": "location",
                    "name": "location",
                    "description": "Places you visit",
                    "icon": "map-pin",
                    "platforms": ["ios", "ipados", "android"],
                    "scope_label": "the solstone app on iphone, ipad, and android",
                    "synonyms": ["places", "gps"],
                    "active_on": [device_cid]
                }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn classifies_full_catalog_and_degraded_outcomes() {
        let cid = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let ok = classify_catalog_outcome(&LinkOutcome::Success {
            status: StatusCode::OK,
            body: sample_payload(cid),
        });
        let SourcesCatalogStatus::Ok { catalog } = ok else {
            panic!("expected Ok catalog, got {ok:?}");
        };
        assert_eq!(catalog.version, 1);
        assert_eq!(catalog.waiting.repairs_count, 1);
        assert_eq!(catalog.waiting.active_uploads_count, 2);
        assert_eq!(catalog.waiting.staged_reviews.len(), 1);
        assert_eq!(catalog.waiting.staged_reviews[0].id, "20261204_120000");
        assert_eq!(catalog.waiting.staged_reviews[0].days, None);
        assert_eq!(catalog.waiting.staged_reviews[0].thoughts, None);
        assert_eq!(catalog.categories.len(), 2);
        assert_eq!(catalog.categories[1].slug, "blogs");
        assert_eq!(catalog.importers[0].family[0], "WordPress");
        assert_eq!(catalog.importers[0].accept.as_deref(), Some(".xml,.zip"));
        assert!(!catalog.devices_unavailable);

        for status in [
            StatusCode::NOT_FOUND,
            StatusCode::METHOD_NOT_ALLOWED,
            StatusCode::NOT_IMPLEMENTED,
        ] {
            assert_eq!(
                classify_catalog_outcome(&LinkOutcome::LocalRejected { status }),
                SourcesCatalogStatus::Unsupported
            );
        }
        assert_eq!(
            classify_catalog_outcome(&LinkOutcome::Success {
                status: StatusCode::NOT_IMPLEMENTED,
                body: Vec::new(),
            }),
            SourcesCatalogStatus::Unsupported
        );
        assert_eq!(
            classify_catalog_outcome(&LinkOutcome::Success {
                status: StatusCode::OK,
                body: br#"{"version":2}"#.to_vec(),
            }),
            SourcesCatalogStatus::Unsupported
        );
        for outcome in [
            LinkOutcome::Forbidden,
            LinkOutcome::LocalRejected {
                status: StatusCode::UNAUTHORIZED,
            },
            LinkOutcome::LocalRejected {
                status: StatusCode::FORBIDDEN,
            },
        ] {
            assert_eq!(
                classify_catalog_outcome(&outcome),
                SourcesCatalogStatus::Refused
            );
        }
        for outcome in [
            LinkOutcome::TransportUnavailable,
            LinkOutcome::Success {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                body: b"boom".to_vec(),
            },
            LinkOutcome::Success {
                status: StatusCode::OK,
                body: b"not json".to_vec(),
            },
            LinkOutcome::LocalRejected {
                status: StatusCode::PAYLOAD_TOO_LARGE,
            },
        ] {
            assert_eq!(
                classify_catalog_outcome(&outcome),
                SourcesCatalogStatus::Offline
            );
        }
    }

    #[tokio::test]
    async fn handle_fetches_catalog_with_der_self_cid_and_enforces_auth_and_mark_gates() {
        let peer = PrivateLinkPeer::start().await;
        let cred = peer.credential();
        let expected_cid = crate::terminal::takeover_continuity::device_id(&cred)
            .expect("DER device_id for test credential");
        assert!(expected_cid.starts_with("sha256:"));
        assert_ne!(
            expected_cid,
            compute_pairing_id(&cred.client_cert_pem),
            "DER device_id must never match raw PEM compute_pairing_id"
        );

        let (_state, owner) = start_private_link_for_test(cred, "desktop").await;
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let upload = Arc::new(UploadClient::new(
            &config,
            owner.capability(),
            Arc::new(MutableClock::new(0.0, 0.0)),
        ));
        let handle = CatalogHandle::new(Arc::clone(&upload));

        // 1. Happy path: returns Ok catalog + DER self_cid + sends X-Solstone-Locale.
        peer.set_route(CATALOG_PATH, 200, sample_payload(&expected_cid));
        let doc = decode_document(&handle.fetch("es-419").await).expect("valid v1 document");
        assert_eq!(doc.self_cid.as_deref(), Some(expected_cid.as_str()));
        assert!(matches!(doc.status, SourcesCatalogStatus::Ok { .. }));
        let reqs = peer.requests();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].path, CATALOG_PATH);
        assert!(reqs[0].headers.iter().any(|(name, value)| {
            name.eq_ignore_ascii_case("x-solstone-locale") && value == "es-419"
        }));

        // 2. Malformed/CRLF locale is omitted cleanly rather than failing the request.
        let doc = handle.fetch("en-US\r\nX-Injected: 1").await;
        assert!(matches!(
            decode_document(&doc).unwrap().status,
            SourcesCatalogStatus::Ok { .. }
        ));
        let reqs = peer.requests();
        assert_eq!(reqs.len(), 2);
        assert!(
            !reqs[1]
                .headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case("x-solstone-locale"))
        );

        // 3. 404 -> Unsupported without revoking.
        peer.set_route(CATALOG_PATH, 404, b"not found".to_vec());
        let doc = handle.fetch_document("en-US").await;
        assert_eq!(doc.status, SourcesCatalogStatus::Unsupported);
        assert!(!upload.is_revoked());

        // 4. 401 -> Refused without latching terminal revocation.
        peer.set_route(CATALOG_PATH, 401, b"unauthorized".to_vec());
        let doc = handle.fetch_document("en-US").await;
        assert_eq!(doc.status, SourcesCatalogStatus::Refused);
        assert!(!upload.is_revoked());

        // 5. 500 -> Offline without revoking.
        peer.set_route(CATALOG_PATH, 500, b"err".to_vec());
        let doc = handle.fetch_document("en-US").await;
        assert_eq!(doc.status, SourcesCatalogStatus::Offline);
        assert!(!upload.is_revoked());

        // 6. journal_mark_held -> Unpaired with zero HTTP requests sent.
        let count_before = peer.requests().len();
        upload.link_facts().set_journal_mark_held(true);
        let doc = handle.fetch_document("en-US").await;
        assert_eq!(doc.status, SourcesCatalogStatus::Unpaired);
        assert_eq!(doc.self_cid, None);
        assert_eq!(peer.requests().len(), count_before);

        // 7. Fresh capability: 403 -> Refused AND latches upload.is_revoked().
        let (_state2, owner2) = start_private_link_for_test(peer.credential(), "desktop").await;
        let upload2 = Arc::new(UploadClient::new(
            &config,
            owner2.capability(),
            Arc::new(MutableClock::new(0.0, 0.0)),
        ));
        let handle2 = CatalogHandle::new(Arc::clone(&upload2));
        peer.set_route(CATALOG_PATH, 403, b"forbidden".to_vec());
        let doc = handle2.fetch_document("en-US").await;
        assert_eq!(doc.status, SourcesCatalogStatus::Refused);
        assert!(upload2.is_revoked());

        // Subsequent call after revocation makes zero HTTP requests.
        let count_revoked = peer.requests().len();
        let doc = handle2.fetch_document("en-US").await;
        assert_eq!(doc.status, SourcesCatalogStatus::Refused);
        assert_eq!(peer.requests().len(), count_revoked);

        // 8. Default (no UploadClient) -> Unpaired.
        let empty = CatalogHandle::default().fetch_document("en-US").await;
        assert_eq!(empty.status, SourcesCatalogStatus::Unpaired);
        assert_eq!(empty.self_cid, None);

        owner2.shutdown().await.unwrap();
        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }
}
