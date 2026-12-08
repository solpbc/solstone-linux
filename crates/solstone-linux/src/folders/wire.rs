// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Wire transport adapter for the folder source: capability check, journal
//! supported-types fetch, facet list fetch, backfill estimate request, and
//! five-minute segment delivery against the checked pairing (protocol v3).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use solstone_folder_sync::photo_contract::{
    FOLDER_PHOTOS_CAPABILITY as CONTRACT_FOLDER_PHOTOS_CAPABILITY, FolderPhotoConfigureRequest,
    FolderPhotoNonCopyResponse, FolderPhotoScanBatchRequest, FolderPhotoScanBatchResponse,
    FolderPhotoScanChangesRequest, FolderPhotoScanChangesResponse, FolderPhotoScanFinishRequest,
    FolderPhotoScanFinishResponse, FolderPhotoScanStartRequest, FolderPhotoScanStartResponse,
    FolderPhotoStatusRequest, FolderPhotoStatusResponse, FolderPhotoWantedResponse,
    MetaPhotoUpload, PhotoCollectionStatus, WantedNonCopyReport,
};
use solstone_folder_sync::worker::{BoxFuture, Capability, Journal as FolderJournal};

use crate::private_link::LinkOutcome;
use crate::upload::{CapturedAssociation, PhotoUploadOutcome, UploadClient, UploadResult};

use super::engine::{DeliveryOutcome, SegmentDelivery};
use super::types::{
    BackfillEstimate, EstimateItem, FacetOption, FacetsAvailability, SupportedList,
};

/// Source identifier sent on device ingest (protocol v3).
pub const SOURCE: &str = "folder";
/// Capability name advertised by `/api/system/status`.
pub const CAPABILITY: &str = "folder";
/// Capability name advertised by `/api/system/status` for shared folder photo selection.
pub const FOLDER_PHOTOS_CAPABILITY: &str = CONTRACT_FOLDER_PHOTOS_CAPABILITY;

/// Structured outcome of a `/app/devices/ingest/folder/photos/*` control route call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoRouteOutcome<T> {
    Ok(T),
    /// Journal returned `404` (`folder_photos_disabled`) — feature is off.
    Disabled,
    /// Journal returned `409 photos_scan_restart` — restart full scan from `scan/start`.
    ScanRestart,
    /// Journal returned `423 photos_scan_busy` — back off and retry.
    ScanBusy,
    /// Non-retryable client rejection (`400`, other `4xx`).
    Rejected {
        status: u16,
        reason_code: Option<String>,
    },
    /// `403` terminal pairing revocation.
    Forbidden,
    /// Network, `5xx`, stale capability, or malformed response — retry with backoff.
    Transient,
}

/// Journal operations needed by the folder worker beyond `FolderJournal`.
pub trait FolderTransport:
    FolderJournal<Upload = SegmentDelivery, Reply = Option<DeliveryOutcome>>
{
    fn is_paired(&self) -> bool;
    fn is_offline(&self) -> bool;
    fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)>;
    fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>>;
    fn fetch_estimate(
        &self,
        folder_id: String,
        items: Vec<EstimateItem>,
    ) -> BoxFuture<'_, Option<BackfillEstimate>>;

    fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async { Capability::NotListed })
    }

    fn photo_scan_start(
        &self,
        _req: FolderPhotoScanStartRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_scan_batch(
        &self,
        _req: FolderPhotoScanBatchRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_scan_finish(
        &self,
        _req: FolderPhotoScanFinishRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_scan_changes(
        &self,
        _req: FolderPhotoScanChangesRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_status(
        &self,
        _req: FolderPhotoStatusRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_configure(
        &self,
        _req: FolderPhotoConfigureRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_wanted(
        &self,
        _folder_id: String,
        _limit: usize,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn photo_non_copy(
        &self,
        _req: WantedNonCopyReport,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
        Box::pin(async { PhotoRouteOutcome::Disabled })
    }

    fn upload_collection_photo(
        &self,
        _submitted_filename: String,
        _bytes: Vec<u8>,
        _meta_photo: MetaPhotoUpload,
        _captured_at: Option<String>,
    ) -> BoxFuture<'_, PhotoUploadOutcome> {
        Box::pin(async {
            PhotoUploadOutcome::Hold {
                status_code: None,
                reason_code: None,
            }
        })
    }
}

/// Live transport backed by the daemon's paired `UploadClient`.
pub(crate) struct LinkTransport {
    client: Arc<UploadClient>,
    asked: Mutex<Option<CapturedAssociation>>,
    last_folder_photos: Mutex<Option<Capability>>,
}

impl LinkTransport {
    pub(crate) fn new(client: Arc<UploadClient>) -> Self {
        Self {
            client,
            asked: Mutex::new(None),
            last_folder_photos: Mutex::new(None),
        }
    }

    fn decode_photo_route<T: DeserializeOwned>(
        &self,
        captured: &CapturedAssociation,
        outcome: LinkOutcome,
    ) -> PhotoRouteOutcome<T> {
        if !self.client.association_is_current(captured) {
            return PhotoRouteOutcome::Transient;
        }
        match outcome {
            LinkOutcome::Forbidden => {
                let _ = self.client.record_terminal_revocation(captured, &outcome);
                PhotoRouteOutcome::Forbidden
            }
            LinkOutcome::TransportUnavailable => PhotoRouteOutcome::Transient,
            LinkOutcome::LocalRejected { status } => PhotoRouteOutcome::Rejected {
                status: status.as_u16(),
                reason_code: None,
            },
            LinkOutcome::Success { status, body } => {
                if status == reqwest::StatusCode::OK {
                    return match serde_json::from_slice::<T>(&body) {
                        Ok(parsed) => PhotoRouteOutcome::Ok(parsed),
                        Err(_) => PhotoRouteOutcome::Transient,
                    };
                }
                let reason_code = serde_json::from_slice::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|v| {
                        v.get("reason_code")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned)
                    });
                if status == reqwest::StatusCode::NOT_FOUND {
                    return PhotoRouteOutcome::Disabled;
                }
                if status == reqwest::StatusCode::CONFLICT
                    && reason_code.as_deref() == Some("photos_scan_restart")
                {
                    return PhotoRouteOutcome::ScanRestart;
                }
                if status == reqwest::StatusCode::LOCKED {
                    return PhotoRouteOutcome::ScanBusy;
                }
                if status.is_client_error() {
                    return PhotoRouteOutcome::Rejected {
                        status: status.as_u16(),
                        reason_code,
                    };
                }
                PhotoRouteOutcome::Transient
            }
        }
    }
}

/// Map an `UploadResult` from `POST /app/devices/ingest` (`source = "folder"`)
/// onto a `DeliveryOutcome` per the protocol-v3 folder answers table.
#[must_use]
pub(crate) fn outcome_for(result: &UploadResult) -> DeliveryOutcome {
    if result.stale_capability {
        return DeliveryOutcome::Hold;
    }
    if result.success {
        if !result.refused_paths.is_empty() {
            return DeliveryOutcome::DeliveredWithRefusedContent(result.refused_paths.clone());
        }
        return DeliveryOutcome::Delivered;
    }
    match result.reason_code.as_deref() {
        Some("segment_removed" | "duplicate" | "collision") => DeliveryOutcome::Delivered,
        Some("folder_file_invalid") => {
            DeliveryOutcome::AllFilesRefused(result.refused_paths.clone())
        }
        Some("folder_invalid") => DeliveryOutcome::InvalidPermanent,
        Some("folder_ahead" | "journal_read_failed") => DeliveryOutcome::Hold,
        _ => DeliveryOutcome::Hold,
    }
}

impl FolderJournal for LinkTransport {
    type Upload = SegmentDelivery;
    type Reply = Option<DeliveryOutcome>;

    fn capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            *self.asked.lock().unwrap_or_else(|p| p.into_inner()) =
                Some(self.client.capture_association());
            *self
                .last_folder_photos
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = None;
            let Some(capability) = self.client.capability() else {
                return Capability::Unknown;
            };
            match capability.system_capabilities().await {
                Ok(listed) => {
                    let photos_cap = if solstone_folder_sync::photo_contract::journal_lists_folder_photos_capability(&listed) {
                        Capability::Supported
                    } else {
                        Capability::NotListed
                    };
                    *self
                        .last_folder_photos
                        .lock()
                        .unwrap_or_else(|p| p.into_inner()) = Some(photos_cap);
                    if listed.iter().any(|name| name == CAPABILITY) {
                        Capability::Supported
                    } else {
                        Capability::NotListed
                    }
                }
                Err(_) => Capability::Unknown,
            }
        })
    }

    fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            self.asked
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .is_some_and(|asked| self.client.association_is_current(asked))
        })
    }

    fn deliver<'a>(
        &'a self,
        upload: &'a SegmentDelivery,
    ) -> BoxFuture<'a, Option<DeliveryOutcome>> {
        Box::pin(async move {
            if !self.client.has_capability() || self.client.is_revoked() {
                return None;
            }
            let result = self.client.upload_folder_segment(upload).await;
            Some(outcome_for(&result))
        })
    }
}

impl FolderTransport for LinkTransport {
    fn is_paired(&self) -> bool {
        self.client.has_capability() && !self.client.is_revoked()
    }

    fn is_offline(&self) -> bool {
        !self.is_paired()
    }

    fn fetch_facets(&self) -> BoxFuture<'_, (FacetsAvailability, Vec<FacetOption>)> {
        Box::pin(async move {
            let Some(capability) = self.client.capability() else {
                return (FacetsAvailability::Unpaired, Vec::new());
            };
            if self.client.is_revoked() {
                return (FacetsAvailability::Unpaired, Vec::new());
            }
            match capability.journal_facets().await {
                LinkOutcome::Success { status, body } if status == reqwest::StatusCode::OK => {
                    match parse_facets(&body) {
                        Some(facets) => (FacetsAvailability::Ready, facets),
                        None => (FacetsAvailability::Offline, Vec::new()),
                    }
                }
                _ => (FacetsAvailability::Offline, Vec::new()),
            }
        })
    }

    fn fetch_supported(&self) -> BoxFuture<'_, Option<SupportedList>> {
        Box::pin(async move {
            let capability = self.client.capability()?;
            match capability.folder_supported_types().await {
                LinkOutcome::Success { status, body } if status == reqwest::StatusCode::OK => {
                    parse_supported_list(&body)
                }
                _ => None,
            }
        })
    }

    fn fetch_estimate(
        &self,
        folder_id: String,
        items: Vec<EstimateItem>,
    ) -> BoxFuture<'_, Option<BackfillEstimate>> {
        Box::pin(async move {
            let capability = self.client.capability()?;
            let body = serde_json::json!({
                "folder_id": folder_id,
                "items": items,
            });
            match capability.folder_backfill_estimate(&body).await {
                LinkOutcome::Success { status, body } if status == reqwest::StatusCode::OK => {
                    parse_estimate(&body)
                }
                _ => None,
            }
        })
    }

    fn folder_photos_capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            if let Some(cached) = self
                .last_folder_photos
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take()
            {
                return cached;
            }
            let Some(capability) = self.client.capability() else {
                return Capability::Unknown;
            };
            match capability.system_capabilities().await {
                Ok(listed)
                    if solstone_folder_sync::photo_contract::journal_lists_folder_photos_capability(
                        &listed,
                    ) =>
                {
                    Capability::Supported
                }
                Ok(_) => Capability::NotListed,
                Err(_) => Capability::Unknown,
            }
        })
    }

    fn photo_scan_start(
        &self,
        req: FolderPhotoScanStartRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanStartResponse>> {
        Box::pin(async move {
            let captured = self.client.capture_association();
            let Some(cap) = captured.capability.as_ref() else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_value(&req) else {
                return PhotoRouteOutcome::Rejected {
                    status: 400,
                    reason_code: None,
                };
            };
            let outcome = cap.folder_photos_scan_start(&body).await;
            self.decode_photo_route(&captured, outcome)
        })
    }

    fn photo_scan_batch(
        &self,
        req: FolderPhotoScanBatchRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanBatchResponse>> {
        Box::pin(async move {
            let captured = self.client.capture_association();
            let Some(cap) = captured.capability.as_ref() else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_value(&req) else {
                return PhotoRouteOutcome::Rejected {
                    status: 400,
                    reason_code: None,
                };
            };
            let outcome = cap.folder_photos_scan_batch(&body).await;
            self.decode_photo_route(&captured, outcome)
        })
    }

    fn photo_scan_finish(
        &self,
        req: FolderPhotoScanFinishRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanFinishResponse>> {
        Box::pin(async move {
            let captured = self.client.capture_association();
            let Some(cap) = captured.capability.as_ref() else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_value(&req) else {
                return PhotoRouteOutcome::Rejected {
                    status: 400,
                    reason_code: None,
                };
            };
            let outcome = cap.folder_photos_scan_finish(&body).await;
            self.decode_photo_route(&captured, outcome)
        })
    }

    fn photo_scan_changes(
        &self,
        req: FolderPhotoScanChangesRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoScanChangesResponse>> {
        Box::pin(async move {
            let captured = self.client.capture_association();
            let Some(cap) = captured.capability.as_ref() else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_value(&req) else {
                return PhotoRouteOutcome::Rejected {
                    status: 400,
                    reason_code: None,
                };
            };
            let outcome = cap.folder_photos_scan_changes(&body).await;
            self.decode_photo_route(&captured, outcome)
        })
    }

    fn photo_status(
        &self,
        req: FolderPhotoStatusRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoStatusResponse>> {
        Box::pin(async move {
            let captured = self.client.capture_association();
            let Some(cap) = captured.capability.as_ref() else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_value(&req) else {
                return PhotoRouteOutcome::Rejected {
                    status: 400,
                    reason_code: None,
                };
            };
            let outcome = cap.folder_photos_status(&body).await;
            self.decode_photo_route(&captured, outcome)
        })
    }

    fn photo_configure(
        &self,
        req: FolderPhotoConfigureRequest,
    ) -> BoxFuture<'_, PhotoRouteOutcome<PhotoCollectionStatus>> {
        Box::pin(async move {
            let captured = self.client.capture_association();
            let Some(cap) = captured.capability.as_ref() else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_value(&req) else {
                return PhotoRouteOutcome::Rejected {
                    status: 400,
                    reason_code: None,
                };
            };
            let outcome = cap.folder_photos_configure(&body).await;
            self.decode_photo_route(&captured, outcome)
        })
    }

    fn photo_wanted(
        &self,
        folder_id: String,
        limit: usize,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoWantedResponse>> {
        Box::pin(async move {
            let captured = self.client.capture_association();
            let Some(cap) = captured.capability.as_ref() else {
                return PhotoRouteOutcome::Transient;
            };
            let outcome = cap.folder_photos_wanted(&folder_id, limit).await;
            self.decode_photo_route(&captured, outcome)
        })
    }

    fn photo_non_copy(
        &self,
        req: WantedNonCopyReport,
    ) -> BoxFuture<'_, PhotoRouteOutcome<FolderPhotoNonCopyResponse>> {
        Box::pin(async move {
            let captured = self.client.capture_association();
            let Some(cap) = captured.capability.as_ref() else {
                return PhotoRouteOutcome::Transient;
            };
            let Ok(body) = serde_json::to_value(&req) else {
                return PhotoRouteOutcome::Rejected {
                    status: 400,
                    reason_code: None,
                };
            };
            let outcome = cap.folder_photos_non_copy(&body).await;
            self.decode_photo_route(&captured, outcome)
        })
    }

    fn upload_collection_photo(
        &self,
        submitted_filename: String,
        bytes: Vec<u8>,
        meta_photo: MetaPhotoUpload,
        captured_at: Option<String>,
    ) -> BoxFuture<'_, PhotoUploadOutcome> {
        Box::pin(async move {
            self.client
                .upload_collection_photo(
                    &submitted_filename,
                    &bytes,
                    &meta_photo,
                    captured_at.as_deref(),
                )
                .await
        })
    }
}

pub(crate) fn parse_facets(body: &[u8]) -> Option<Vec<FacetOption>> {
    #[derive(serde::Deserialize)]
    struct WireFacet {
        name: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        muted: bool,
    }
    #[derive(serde::Deserialize)]
    struct WireList {
        facets: Vec<WireFacet>,
    }
    let parsed: WireList = serde_json::from_slice(body).ok()?;
    let mut out: Vec<FacetOption> = parsed
        .facets
        .into_iter()
        .filter(|f| !f.muted && !f.name.trim().is_empty())
        .map(|f| FacetOption {
            title: if f.title.trim().is_empty() {
                f.name.clone()
            } else {
                f.title
            },
            name: f.name,
            color: f.color,
        })
        .collect();
    out.sort_by_key(|a| a.title.to_lowercase());
    Some(out)
}

pub(crate) fn parse_supported_list(body: &[u8]) -> Option<SupportedList> {
    #[derive(serde::Deserialize, Default)]
    struct WireThresholds {
        #[serde(default)]
        structured_prose_min_words: Option<usize>,
        #[serde(default)]
        structured_prose_min_heading_levels: Option<usize>,
        #[serde(default)]
        long_prose_min_words: Option<usize>,
    }
    #[derive(serde::Deserialize, Default)]
    struct WireKind {
        #[serde(default)]
        extensions: Vec<String>,
        #[serde(default)]
        convert_to_png_on_device: Vec<String>,
        #[serde(default)]
        thresholds: Option<WireThresholds>,
    }
    #[derive(serde::Deserialize, Default)]
    struct WireKinds {
        #[serde(default)]
        notes: WireKind,
        #[serde(default)]
        documents: WireKind,
        #[serde(default)]
        transcripts: WireKind,
        #[serde(default)]
        screenshots: WireKind,
        #[serde(default)]
        photos: WireKind,
    }
    #[derive(serde::Deserialize)]
    struct WireSupported {
        #[serde(default)]
        ruleset_version: Option<u32>,
        #[serde(default)]
        max_file_bytes: Option<u64>,
        #[serde(default)]
        max_note_bytes: Option<u64>,
        #[serde(default)]
        max_image_pixels: Option<u64>,
        #[serde(default)]
        document_revision_cooldown_seconds: Option<i64>,
        #[serde(default)]
        kinds: WireKinds,
    }

    let wire: WireSupported = serde_json::from_slice(body).ok()?;
    let mut list = SupportedList::default();
    let norm = |items: Vec<String>| -> BTreeSet<String> {
        items
            .into_iter()
            .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect()
    };

    let notes = norm(wire.kinds.notes.extensions);
    if !notes.is_empty() {
        list.note_extensions = notes;
    }

    // Document extensions exclude plain note extensions, which promote via
    // prose thresholds in `classify_text_file`.
    let docs: BTreeSet<String> = norm(wire.kinds.documents.extensions)
        .into_iter()
        .filter(|ext| !list.note_extensions.contains(ext))
        .collect();
    if !docs.is_empty() {
        list.document_extensions = docs;
    }
    if let Some(th) = wire.kinds.documents.thresholds {
        if let Some(w) = th.structured_prose_min_words {
            list.note_structured_words = w;
        }
        if let Some(h) = th.structured_prose_min_heading_levels {
            list.note_heading_levels = h;
        }
        if let Some(w) = th.long_prose_min_words {
            list.note_long_words = w;
        }
    }

    let transcripts = norm(wire.kinds.transcripts.extensions);
    if !transcripts.is_empty() {
        list.transcript_extensions = transcripts;
    }

    let mut accepted_images = norm(wire.kinds.screenshots.extensions);
    accepted_images.extend(norm(wire.kinds.photos.extensions));
    if !accepted_images.is_empty() {
        list.accepted_image_extensions = accepted_images;
    }

    let mut convertible = norm(wire.kinds.screenshots.convert_to_png_on_device);
    convertible.extend(norm(wire.kinds.photos.convert_to_png_on_device));
    if !convertible.is_empty() {
        list.convertible_image_extensions = convertible;
    }

    if let Some(v) = wire.ruleset_version {
        list.ruleset_version = v;
    }
    if let Some(max) = wire.max_file_bytes {
        list.max_content_bytes = max;
    }
    if let Some(max) = wire.max_note_bytes {
        list.max_note_bytes = max;
    }
    if let Some(px) = wire.max_image_pixels {
        list.max_image_pixels = px;
    }
    if let Some(secs) = wire.document_revision_cooldown_seconds
        && secs > 0
    {
        list.document_revision_cooldown_ms = secs.saturating_mul(1_000);
    }
    list.from_journal = true;
    Some(list)
}

pub(crate) fn parse_estimate(body: &[u8]) -> Option<BackfillEstimate> {
    #[derive(serde::Deserialize)]
    struct WireEstimate {
        segments: u64,
        days: u64,
        thoughts: u64,
        #[serde(default)]
        already_in_journal: u64,
    }
    let wire: WireEstimate = serde_json::from_slice(body).ok()?;
    Some(BackfillEstimate {
        segments: wire.segments,
        days: wire.days,
        thoughts: wire.thoughts,
        already_in_journal: wire.already_in_journal,
        from_journal: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_protocol_v3_supported_list() {
        let raw = br#"{
          "version": 1,
          "ruleset_version": 8,
          "window_seconds": 300,
          "max_file_bytes": 67108864,
          "max_note_bytes": 4194304,
          "max_image_pixels": 67108864,
          "document_revision_cooldown_seconds": 3600,
          "kinds": {
            "notes": { "extensions": ["md", "markdown", "txt", "log"], "mode": "first_sight_and_net_change" },
            "documents": {
              "extensions": ["pdf", "md", "markdown", "txt", "log"],
              "mode": "each_revision",
              "thresholds": {
                "structured_prose_min_words": 1500,
                "structured_prose_min_heading_levels": 2,
                "long_prose_min_words": 5000
              }
            },
            "transcripts": {
              "extensions": ["vtt", "srt", "md", "markdown", "txt", "log", "json", "csv", "tsv", "html"],
              "mode": "each_revision"
            },
            "screenshots": {
              "extensions": ["png", "jpg", "jpeg", "webp"],
              "convert_to_png_on_device": ["heic", "heif", "tif", "tiff", "gif", "bmp"],
              "mode": "once"
            },
            "photos": {
              "extensions": ["png", "jpg", "jpeg", "webp"],
              "convert_to_png_on_device": ["heic", "heif", "tif", "tiff", "gif", "bmp"],
              "mode": "once"
            },
            "other": { "extensions": [], "mode": "metadata_only" }
          },
          "activity_only": { "model_passes": 0 }
        }"#;
        let parsed = parse_supported_list(raw).unwrap();
        assert!(parsed.from_journal);
        assert_eq!(parsed.ruleset_version, 8);
        assert_eq!(parsed.max_content_bytes, 67_108_864);
        assert_eq!(parsed.max_note_bytes, 4_194_304);
        assert_eq!(parsed.document_revision_cooldown_ms, 3_600_000);
        assert!(parsed.note_extensions.contains("log"));
        assert!(parsed.document_extensions.contains("pdf"));
        assert!(!parsed.document_extensions.contains("docx"));
        assert!(parsed.transcript_extensions.contains("vtt"));
        assert!(parsed.convertible_image_extensions.contains("heic"));
    }

    #[test]
    fn parses_protocol_v3_facets_and_estimate() {
        let facets_raw = br##"{
          "facets": [
            { "name": "work", "title": "Work", "color": "#2f6fdd" },
            { "name": "personal", "title": "Personal", "color": "#2f6fdd" }
          ]
        }"##;
        let facets = parse_facets(facets_raw).unwrap();
        assert_eq!(facets.len(), 2);
        assert_eq!(facets[0].name, "personal");
        assert_eq!(facets[1].name, "work");

        let est_raw = br#"{
          "items": 2,
          "content_items": 1,
          "activity_only_items": 1,
          "already_in_journal": 3,
          "segments": 2,
          "content_segments": 1,
          "activity_only_segments": 1,
          "days": 2,
          "thoughts": 1,
          "backfill_paused": false
        }"#;
        let est = parse_estimate(est_raw).unwrap();
        assert!(est.from_journal);
        assert_eq!(est.segments, 2);
        assert_eq!(est.days, 2);
        assert_eq!(est.thoughts, 1);
        assert_eq!(est.already_in_journal, 3);
    }
}
