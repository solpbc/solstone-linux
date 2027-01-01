// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use crate::folders::{DeliveryOutcome, SegmentDelivery};
use serde::de::IgnoredAny;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct Staged {
    pub files: Vec<PathBuf>,
    // The part number and extension are final only when the activity line is written.
    pub parts: BTreeMap<String, (String, String)>,
    pub skipped: BTreeSet<String>,
}

impl UploadClient {
    pub(crate) async fn upload_folder_segment(
        &self,
        delivery: &SegmentDelivery,
        captured: &CapturedAssociation,
    ) -> DeliveryOutcome {
        use std::os::unix::fs::PermissionsExt;
        let Some(capability) = captured.capability.as_ref() else {
            return DeliveryOutcome::Hold;
        };
        if !self.folder_paths_available(delivery).await {
            return DeliveryOutcome::Hold;
        }
        let Ok(stage) = tempfile::Builder::new()
            .prefix("solstone-folder-")
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
            .map(Arc::new)
        else {
            return DeliveryOutcome::Hold;
        };
        let dir = Arc::clone(&stage);
        let batch = delivery.clone();
        let Ok(Ok(staged)) =
            tokio::task::spawn_blocking(move || stage_folder_segment(&batch, dir.path())).await
        else {
            return DeliveryOutcome::Hold;
        };
        if !self.folder_paths_available(delivery).await {
            return DeliveryOutcome::Hold;
        }
        let folder = FolderEnvelopeMeta::from(delivery);
        for attempt in 0..self.inner.immediate_attempts {
            if attempt > 0 {
                tokio::select! {
                    () = tokio::time::sleep(retry_delay(&self.inner.retry_delays, attempt - 1)) => {}
                    () = self.inner.cancellation.cancelled() => return DeliveryOutcome::Hold,
                }
            }
            let Ok((form, length)) = build_multipart_form(
                &delivery.window.day,
                &delivery.window.segment,
                &staged.files,
                Some(EnvelopeMeta::Folder { folder: &folder }),
                Some(crate::folders::SOURCE),
            )
            .await
            else {
                return DeliveryOutcome::Hold;
            };
            if self.is_revoked() || self.with_sources_current(captured, || ()).is_none() {
                return DeliveryOutcome::Hold;
            }
            let reply = capability.ingest_structured(form, length).await;
            match reply {
                LinkOutcome::TransportUnavailable => continue,
                LinkOutcome::Forbidden => {
                    self.record_terminal_revocation(captured, &reply);
                    return DeliveryOutcome::Hold;
                }
                LinkOutcome::LocalRejected { .. } => return DeliveryOutcome::Hold,
                LinkOutcome::Success { status, body } => {
                    if !self.association_is_current(captured) {
                        return DeliveryOutcome::Hold;
                    }
                    if status == StatusCode::OK {
                        let outcome = staged
                            .accepted(delivery, &body)
                            .unwrap_or(DeliveryOutcome::Hold);
                        if matches!(
                            outcome,
                            DeliveryOutcome::Delivered
                                | DeliveryOutcome::DeliveredWithDetails { .. }
                        ) {
                            self.note_delivery(capability.writer().identity_key());
                        }
                        return outcome;
                    }
                    if let Some(result) = staged.rejected(status, &body) {
                        return result;
                    }
                    if !status.is_server_error() {
                        return DeliveryOutcome::Hold;
                    }
                }
            }
        }
        DeliveryOutcome::Hold
    }

    async fn folder_paths_available(&self, delivery: &SegmentDelivery) -> bool {
        let batch = delivery.clone();
        matches!(
            self.inner
                .folder_io
                .run(
                    delivery.folder_root.clone(),
                    Duration::from_secs(15),
                    move |_| verify_delivery_paths(&batch),
                )
                .await,
            Ok(true)
        )
    }
}

// Derived structs also accept positional arrays. Require an object even for
// nested rows, while preserving duplicate keys for the typed decoder to reject.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Map<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Map<T> {
            type Value = Object<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                map: A,
            ) -> Result<Self::Value, A::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map)).map(Object)
            }
        }
        d.deserialize_map(Map(std::marker::PhantomData))
    }
}

// Deserialize from the original bytes so duplicate decision fields fail. A present
// field must have its declared type, even where omission is allowed.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Refusal {
    error: String,
    reason_code: String,
    detail: String,
    #[serde(default, deserialize_with = "present")]
    status: Option<String>,
    #[serde(default, deserialize_with = "present")]
    refused_files: Option<Vec<Object<RefusedFile>>>,
}

#[derive(Deserialize)]
struct RefusedFile {
    path: String,
    part: String,
    reason_code: String,
    detail: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Acceptance {
    status: String,
    #[serde(default, deserialize_with = "present")]
    segment: Option<String>,
    #[serde(default, deserialize_with = "present")]
    existing_segment: Option<String>,
    #[serde(default, deserialize_with = "present")]
    segment_original: Option<String>,
    #[serde(default, deserialize_with = "present")]
    refused_files: Option<Vec<Object<RefusedFile>>>,
    #[serde(default, deserialize_with = "present")]
    meta: Option<Object<Echo>>,
    #[serde(rename = "files")]
    _files: Option<Vec<String>>,
    #[serde(rename = "bytes")]
    _bytes: Option<u64>,
    #[serde(rename = "file_descriptors")]
    _descriptors: Option<IgnoredAny>,
    #[serde(rename = "message")]
    _message: Option<IgnoredAny>,
    #[serde(rename = "metadata_ack")]
    _ack: Option<IgnoredAny>,
}

#[derive(Deserialize)]
struct Echo {
    folder: Object<FolderEnvelopeMeta>,
}

impl From<&SegmentDelivery> for FolderEnvelopeMeta {
    fn from(delivery: &SegmentDelivery) -> Self {
        Self {
            v: 1,
            id: delivery.folder_id.clone(),
            name: delivery.folder_name.clone(),
            facet: delivery.facet.clone(),
            kinds: delivery
                .kinds
                .enabled_names()
                .into_iter()
                .map(str::to_owned)
                .collect(),
        }
    }
}

fn collision_key(requested: &str, landed: &str) -> bool {
    let (Some((start, _)), Some((other, duration))) =
        (requested.split_once('_'), landed.split_once('_'))
    else {
        return false;
    };
    start == other
        && landed != requested
        && duration
            .parse::<u64>()
            .is_ok_and(|n| n > 0 && n.to_string() == duration)
}

impl Staged {
    fn refused_ids(&self, files: Vec<Object<RefusedFile>>) -> Option<BTreeSet<String>> {
        let mut ids = BTreeSet::new();
        for Object(file) in files {
            let (path, id) = self.parts.get(&file.part)?;
            if file.reason_code != "folder_file_invalid"
                || file.detail.trim().is_empty()
                || &file.path != path
                || !ids.insert(id.clone())
            {
                return None;
            }
        }
        (!ids.is_empty()).then_some(ids)
    }

    pub(crate) fn rejected(&self, status: StatusCode, body: &[u8]) -> Option<DeliveryOutcome> {
        let Object(r): Object<Refusal> = serde_json::from_slice(body).ok()?;
        Some(self.classify(status, r).unwrap_or(DeliveryOutcome::Hold))
    }

    fn classify(&self, status: StatusCode, r: Refusal) -> Option<DeliveryOutcome> {
        if r.error.trim().is_empty() || r.detail.trim().is_empty() {
            return None;
        }
        match (
            status,
            r.status.as_deref(),
            r.reason_code.as_str(),
            r.refused_files,
        ) {
            (StatusCode::BAD_REQUEST, None, "folder_invalid", None) => {
                Some(DeliveryOutcome::InvalidPermanent)
            }
            (StatusCode::BAD_REQUEST, None, "folder_file_invalid", Some(files)) => {
                Some(DeliveryOutcome::Refused(self.refused_ids(files)?))
            }
            (StatusCode::INTERNAL_SERVER_ERROR, Some("failed"), "segment_removed", None) => {
                Some(self.delivered(BTreeSet::new()))
            }
            _ => None,
        }
    }

    pub(crate) fn accepted(&self, d: &SegmentDelivery, body: &[u8]) -> Option<DeliveryOutcome> {
        let Object(r): Object<Acceptance> = serde_json::from_slice(body).ok()?;
        let requested = &d.window.segment;
        match (
            r.status.as_str(),
            r.segment,
            r.existing_segment,
            r.segment_original,
        ) {
            ("ok", Some(key), None, None) if &key == requested => {}
            ("duplicate", None, Some(key), None) if &key == requested => {}
            ("collision", Some(key), None, Some(original))
                if &original == requested && collision_key(requested, &key) => {}
            _ => return None,
        }
        if let Some(Object(echo)) = r.meta {
            if echo.folder.0 != FolderEnvelopeMeta::from(d) {
                return None;
            }
        } else if r.refused_files.is_some() {
            return None;
        }
        let refused = match r.refused_files {
            None => BTreeSet::new(),
            Some(files) if r.status == "ok" && files.len() < d.events.len() => {
                self.refused_ids(files)?
            }
            Some(_) => return None,
        };
        Some(self.delivered(refused))
    }

    fn delivered(&self, refused: BTreeSet<String>) -> DeliveryOutcome {
        if refused.is_empty() && self.skipped.is_empty() {
            DeliveryOutcome::Delivered
        } else {
            DeliveryOutcome::DeliveredWithDetails {
                refused,
                skipped: self.skipped.clone(),
            }
        }
    }
}
