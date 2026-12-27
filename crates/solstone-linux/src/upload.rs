// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{
    config::Config,
    observer::Clock,
    private_link::{LinkOutcome, PrivateLinkCapability},
    sync_health::ErrorType,
};
use reqwest::{StatusCode, multipart};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio_util::bytes::Bytes;
use tokio_util::sync::CancellationToken;

#[cfg(test)]
const OBSERVER_PROTOCOL_VERSION_HEADER: &str = "X-Solstone-Protocol-Version";
const DEFAULT_RETRY_DELAYS: [i64; 4] = [5, 30, 120, 300];
const MAX_IMMEDIATE_ATTEMPTS: usize = 2;
pub(crate) const MAX_SEGMENT_REQUEST_BODY_BYTES: u64 = 128 * 1024 * 1024;
pub(crate) const MAX_MULTIPART_PART_BYTES: u64 = 64 * 1024 * 1024;
pub const PHOTOS_SOURCE: &str = "photos";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoUploadOutcome {
    Receipt(Box<solstone_folder_sync::photo_contract::PixelReceiptAck>),
    NotWanted {
        reason_code: Option<String>,
    },
    Hold {
        status_code: Option<u16>,
        reason_code: Option<String>,
    },
    Attention {
        status_code: Option<u16>,
        reason_code: Option<String>,
    },
    Forbidden,
    StaleCapability,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadResult {
    pub success: bool,
    pub error_type: Option<ErrorType>,
    /// The HTTP status of the response that produced this result; `None` when there was no response.
    pub status_code: Option<u16>,
    pub stored_key: Option<String>,
    pub file_descriptors: Option<Vec<FileDescriptor>>,
    pub metadata_ack: Option<solstone_folder_sync::photo_contract::MetadataAck>,
    pub reason_code: Option<String>,
    pub refused_paths: Vec<String>,
    pub is_local_failure: bool,
    pub captured_identity_key: Option<String>,
    pub captured_pairing_id: Option<String>,
    pub association_epoch: Option<u64>,
    pub stale_capability: bool,
}

impl UploadResult {
    fn failure(
        error_type: Option<ErrorType>,
        status_code: Option<u16>,
        reason_code: Option<String>,
    ) -> Self {
        Self {
            success: false,
            error_type,
            status_code,
            stored_key: None,
            file_descriptors: None,
            metadata_ack: None,
            reason_code,
            refused_paths: Vec::new(),
            is_local_failure: false,
            captured_identity_key: None,
            captured_pairing_id: None,
            association_epoch: None,
            stale_capability: false,
        }
    }

    fn local_failure(error_type: Option<ErrorType>, status_code: Option<u16>) -> Self {
        Self {
            success: false,
            error_type,
            status_code,
            stored_key: None,
            file_descriptors: None,
            metadata_ack: None,
            reason_code: None,
            refused_paths: Vec::new(),
            is_local_failure: true,
            captured_identity_key: None,
            captured_pairing_id: None,
            association_epoch: None,
            stale_capability: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct FileDescriptor {
    pub submitted: String,
    pub written: String,
    pub size: u64,
    pub sha256: String,
    pub disposition: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ListingFile {
    #[serde(default, deserialize_with = "deserialize_lenient_option")]
    pub submitted_name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_option")]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_option")]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_option")]
    pub sha256: Option<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_option")]
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ListingEntry {
    #[serde(default, deserialize_with = "deserialize_lenient_option")]
    pub key: Option<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_option")]
    pub stream: Option<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_option")]
    pub segment: Option<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_option")]
    pub files: Option<Vec<ListingFile>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayCustody {
    pub day_present: bool,
    pub items: Vec<ListingEntry>,
    pub proof_available: bool,
    pub error_type: Option<ErrorType>,
    pub status_code: Option<u16>,
}

pub(crate) struct Inner {
    capability: std::sync::RwLock<Option<PrivateLinkCapability>>,
    capability_watch: tokio::sync::watch::Sender<u64>,
    fallback_link_facts: crate::private_link::LinkFacts,
    installation_generation: AtomicU64,
    #[cfg(test)]
    expose_link_facts: AtomicBool,
    revoked: AtomicBool,
    cancellation: CancellationToken,
    retry_delays: Vec<i64>,
    immediate_attempts: usize,
    folder_io: crate::folders::local::FolderIoGate,
    transfer_activity: Arc<crate::transfer_activity::TransferActivityTracker>,
}

#[derive(Clone)]
pub(crate) struct CapturedAssociation {
    pub(crate) capability: Option<PrivateLinkCapability>,
    installation: std::sync::Weak<Inner>,
    facts: crate::private_link::LinkFacts,
    epoch: u64,
    installation_generation: u64,
}

impl CapturedAssociation {
    pub(crate) fn authority_epoch(&self) -> (u64, u64) {
        (self.installation_generation, self.epoch)
    }
}

struct CapturedCapability {
    capability: PrivateLinkCapability,
    identity_key: String,
    pairing_id: String,
    association_epoch: u64,
}

pub struct UploadClient {
    inner: Arc<Inner>,
}

impl UploadClient {
    /// Create the linked upload client.
    pub(crate) fn new(
        config: &Config,
        capability: impl Into<Option<PrivateLinkCapability>>,
        clock: Arc<dyn Clock + Send + Sync>,
    ) -> Self {
        let retry_delays = if config.sync_retry_delays.is_empty() {
            DEFAULT_RETRY_DELAYS.to_vec()
        } else {
            config.sync_retry_delays.clone()
        };
        let (capability_watch, _) = tokio::sync::watch::channel(0u64);
        let clock_for_tracker = Arc::clone(&clock);
        let transfer_activity = Arc::new(
            crate::transfer_activity::TransferActivityTracker::with_clock(Arc::new(move || {
                clock_for_tracker.wall_seconds()
            })),
        );
        let capability = capability.into();
        if let Some(ref cap) = capability {
            cap.attach_transfer_activity(Arc::clone(&transfer_activity));
        }
        let inner = Arc::new(Inner {
            capability: std::sync::RwLock::new(capability),
            capability_watch,
            fallback_link_facts: crate::private_link::LinkFacts::default(),
            installation_generation: AtomicU64::new(0),
            #[cfg(test)]
            expose_link_facts: AtomicBool::new(true),
            revoked: AtomicBool::new(false),
            cancellation: CancellationToken::new(),
            retry_delays,
            immediate_attempts: config
                .sync_max_retries
                .clamp(1, MAX_IMMEDIATE_ATTEMPTS as i64) as usize,
            folder_io: crate::folders::local::FolderIoGate::default(),
            transfer_activity,
        });
        Self { inner }
    }

    pub fn transfer_activity(&self) -> Arc<crate::transfer_activity::TransferActivityTracker> {
        Arc::clone(&self.inner.transfer_activity)
    }

    pub fn is_revoked(&self) -> bool {
        #[cfg(feature = "spl2")]
        if self.link_facts().is_terminally_revoked() {
            return true;
        }
        self.inner.revoked.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub(crate) fn revoke_for_test(&self) {
        self.inner.revoked.store(true, Ordering::Release);
    }

    pub(crate) fn has_capability(&self) -> bool {
        self.inner.capability().is_some()
    }

    pub(crate) fn capability(&self) -> Option<PrivateLinkCapability> {
        self.inner.capability()
    }

    pub(crate) fn subscribe_capability(&self) -> tokio::sync::watch::Receiver<u64> {
        self.inner.capability_watch.subscribe()
    }

    pub(crate) fn link_fact_state(&self) -> Option<crate::private_link::LinkFactState> {
        #[cfg(test)]
        if !self.inner.expose_link_facts.load(Ordering::Acquire) {
            return None;
        }
        Some(
            self.inner
                .capability()
                .map_or_else(
                    || self.inner.fallback_link_facts.clone(),
                    |capability| capability.facts(),
                )
                .snapshot(),
        )
    }

    pub(crate) fn link_facts(&self) -> crate::private_link::LinkFacts {
        self.inner.capability().map_or_else(
            || self.inner.fallback_link_facts.clone(),
            |capability| capability.facts(),
        )
    }

    pub(crate) fn publish_link_fact(&self, fact: crate::private_link::LinkFact) {
        self.inner.publish_link_fact(fact);
    }

    pub(crate) fn capture_association(&self) -> CapturedAssociation {
        let installed = self
            .inner
            .capability
            .read()
            .unwrap_or_else(|p| p.into_inner());
        let capability = installed.clone();
        let facts = capability.as_ref().map_or_else(
            || self.inner.fallback_link_facts.clone(),
            |capability| capability.facts(),
        );
        CapturedAssociation {
            installation: Arc::downgrade(&self.inner),
            epoch: facts.association_epoch(),
            facts,
            capability,
            installation_generation: self.inner.installation_generation.load(Ordering::Acquire),
        }
    }

    pub(crate) fn association_is_current(&self, captured: &CapturedAssociation) -> bool {
        std::sync::Weak::ptr_eq(&captured.installation, &Arc::downgrade(&self.inner))
            && self.inner.installation_generation.load(Ordering::Acquire)
                == captured.installation_generation
            && captured.facts.association_epoch() == captured.epoch
    }

    pub(crate) fn import_auth_failure(
        &self,
        captured: &CapturedAssociation,
        outcome: &LinkOutcome,
    ) -> Option<u16> {
        let status = outcome
            .status_code()
            .filter(|status| matches!(status, 401 | 403))?;
        let capability = captured.capability.as_ref()?;
        let mut accepted = false;
        let current = self
            .inner
            .with_installed_for_epoch(capability, captured.epoch, || {
                if self.inner.installation_generation.load(Ordering::Acquire)
                    != captured.installation_generation
                {
                    return;
                }
                accepted = true;
                if status == 403 && capability.refused_by_http(captured.epoch) {
                    self.inner.revoked.store(true, Ordering::Release);
                }
            });
        (current && accepted).then_some(status)
    }

    pub(crate) fn record_terminal_revocation(
        &self,
        captured: &CapturedAssociation,
        outcome: &LinkOutcome,
    ) -> bool {
        if !matches!(outcome, LinkOutcome::Forbidden)
            || !std::sync::Weak::ptr_eq(&captured.installation, &Arc::downgrade(&self.inner))
        {
            return false;
        }
        let Some(capability) = captured.capability.as_ref() else {
            return false;
        };
        let mut published = false;
        let current = self
            .inner
            .with_installed_for_epoch(capability, captured.epoch, || {
                if self.inner.installation_generation.load(Ordering::Acquire)
                    != captured.installation_generation
                {
                    return;
                }
                if capability.refused_by_http(captured.epoch) {
                    self.inner.revoked.store(true, Ordering::Release);
                    published = true;
                }
            });
        current && published
    }

    /// Local segment disposal only: no client, health or facts callbacks inside action.
    pub(crate) fn with_association_current<R>(
        &self,
        captured: &CapturedAssociation,
        action: impl FnOnce() -> R,
    ) -> Option<R> {
        let _installed = self
            .inner
            .capability
            .read()
            .unwrap_or_else(|p| p.into_inner());
        if !self.association_is_current(captured) {
            return None;
        }
        captured
            .facts
            .with_association_current(captured.epoch, action)
    }

    pub(crate) fn with_sources_current<R>(
        &self,
        captured: &CapturedAssociation,
        action: impl FnOnce() -> R,
    ) -> Option<R> {
        let _installed = self
            .inner
            .capability
            .read()
            .unwrap_or_else(|p| p.into_inner());
        if !self.association_is_current(captured) {
            return None;
        }
        captured.facts.with_source_access(captured.epoch, action)
    }

    pub(crate) fn prepare_new_owner(&self) {
        let (previous, next_gen) = {
            let mut installed = self
                .inner
                .capability
                .write()
                .unwrap_or_else(|p| p.into_inner());
            let next_gen = self
                .inner
                .installation_generation
                .fetch_add(1, Ordering::AcqRel)
                .wrapping_add(1);
            (installed.take(), next_gen)
        };
        self.inner.revoked.store(false, Ordering::Release);
        let _ = self.inner.capability_watch.send(next_gen);
        if let Some(capability) = previous {
            capability.facts().begin_owner_generation();
        }
        self.inner.fallback_link_facts.begin_owner_generation();
    }

    pub fn request_stop(&self) {
        self.inner.cancellation.cancel();
    }

    pub(crate) fn install_capability(&self, capability: PrivateLinkCapability) {
        capability.attach_transfer_activity(Arc::clone(&self.inner.transfer_activity));
        let next_gen = {
            let mut installed = self
                .inner
                .capability
                .write()
                .unwrap_or_else(|p| p.into_inner());
            let next_gen = self
                .inner
                .installation_generation
                .fetch_add(1, Ordering::AcqRel)
                .wrapping_add(1);
            *installed = Some(capability.clone());
            self.inner.revoked.store(false, Ordering::Release);
            next_gen
        };
        let _ = self.inner.capability_watch.send(next_gen);
        capability.facts().republish_current();
        #[cfg(feature = "glow")]
        crate::glow::connected();
    }

    pub async fn upload_segment(
        &self,
        day: &str,
        segment: &str,
        files: &[PathBuf],
    ) -> UploadResult {
        self.upload_segment_with_meta(day, segment, files, None)
            .await
    }

    pub async fn upload_segment_with_meta(
        &self,
        day: &str,
        segment: &str,
        files: &[PathBuf],
        meta: Option<&crate::recovery::CaptureZone>,
    ) -> UploadResult {
        self.upload_source_segment(day, segment, files, meta, None)
            .await
    }

    /// Upload a segment as one of the device's sources; `None` is the primary capture.
    pub async fn upload_source_segment(
        &self,
        day: &str,
        segment: &str,
        files: &[PathBuf],
        meta: Option<&crate::recovery::CaptureZone>,
        source: Option<&str>,
    ) -> UploadResult {
        self.upload_described(day, segment, files, meta.map(EnvelopeMeta::Zone), source)
            .await
    }

    /// Retries must send the same bytes even if the old spool changes.
    pub(crate) async fn upload_legacy_terminal(
        &self,
        day: &str,
        segment: &str,
        files: &[(PathBuf, Bytes)],
        meta: Option<&crate::recovery::CaptureZone>,
    ) -> UploadResult {
        self.upload_described(
            day,
            segment,
            files,
            meta.map(EnvelopeMeta::Zone),
            Some(crate::terminal::SOURCE),
        )
        .await
    }

    /// Upload one screenshot under the `screenshots` source, with its `meta.screenshot`.
    pub async fn upload_screenshot(
        &self,
        day: &str,
        segment: &str,
        file: &std::path::Path,
        screenshot: &ScreenshotMeta,
    ) -> UploadResult {
        self.upload_described(
            day,
            segment,
            &[file.to_path_buf()],
            Some(EnvelopeMeta::Screenshot { screenshot }),
            Some(crate::screenshots::SOURCE),
        )
        .await
    }

    /// Upload one five-minute folder segment (activity JSONL plus any staged
    /// companion content parts) conforming to protocol v3 (`source = "folder"`).
    pub async fn upload_folder_segment(
        &self,
        delivery: &crate::folders::SegmentDelivery,
    ) -> UploadResult {
        use std::os::unix::fs::PermissionsExt;
        let delivery_pre = delivery.clone();
        let pre_ok = self
            .inner
            .folder_io
            .run(
                delivery.folder_root.clone(),
                std::time::Duration::from_secs(15),
                move |_cancel| verify_delivery_paths(&delivery_pre),
            )
            .await;
        if !matches!(pre_ok, Ok(true)) {
            return UploadResult::failure(Some(ErrorType::Transient), None, None);
        }

        let Ok(stage) = tempfile::Builder::new()
            .prefix("solstone-folder-")
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
            .map(Arc::new)
        else {
            return UploadResult::failure(Some(ErrorType::Transient), None, None);
        };
        let stage_for_io = Arc::clone(&stage);
        let delivery_stage = delivery.clone();
        let staged = tokio::task::spawn_blocking(move || {
            stage_folder_segment(&delivery_stage, stage_for_io.path())
        })
        .await;
        let Ok(Ok(files)) = staged else {
            return UploadResult::failure(Some(ErrorType::Transient), None, None);
        };

        let delivery_post = delivery.clone();
        let post_ok = self
            .inner
            .folder_io
            .run(
                delivery.folder_root.clone(),
                std::time::Duration::from_secs(15),
                move |_cancel| verify_delivery_paths(&delivery_post),
            )
            .await;
        if !matches!(post_ok, Ok(true)) {
            return UploadResult::failure(Some(ErrorType::Transient), None, None);
        }

        let meta = FolderEnvelopeMeta {
            v: 1,
            id: delivery.folder_id.clone(),
            name: delivery.folder_name.clone(),
            facet: delivery.facet.clone(),
            kinds: delivery.kinds.enabled_names(),
        };
        let result = self
            .upload_described(
                &delivery.window.day,
                &delivery.window.segment,
                &files,
                Some(EnvelopeMeta::Folder { folder: &meta }),
                Some(crate::folders::SOURCE),
            )
            .await;
        drop(stage);
        result
    }

    /// Upload one selected collection photo (`library_photo.jpg` or
    /// `photo_original.<ext>`) under `POST /app/devices/ingest` with
    /// `source = "photos"` and additive `meta.photo`.
    pub async fn upload_collection_photo(
        &self,
        submitted_filename: &str,
        bytes: &[u8],
        meta_photo: &solstone_folder_sync::photo_contract::MetaPhotoUpload,
        captured_at_rfc3339: Option<&str>,
    ) -> PhotoUploadOutcome {
        use std::os::unix::fs::PermissionsExt;

        if self.is_revoked() {
            return PhotoUploadOutcome::Forbidden;
        }
        if submitted_filename.is_empty()
            || submitted_filename.contains('/')
            || submitted_filename.contains('\\')
            || submitted_filename == "."
            || submitted_filename == ".."
        {
            return PhotoUploadOutcome::Attention {
                status_code: Some(StatusCode::BAD_REQUEST.as_u16()),
                reason_code: Some("invalid_submitted_filename".to_owned()),
            };
        }
        if bytes.len() as u64 > MAX_MULTIPART_PART_BYTES {
            return PhotoUploadOutcome::Attention {
                status_code: Some(StatusCode::PAYLOAD_TOO_LARGE.as_u16()),
                reason_code: Some("multipart_part_too_large".to_owned()),
            };
        }
        let Some(capability) = self.inner.capability() else {
            return PhotoUploadOutcome::Hold {
                status_code: None,
                reason_code: None,
            };
        };
        let association_epoch = capability.facts().association_epoch();
        let Ok(stage) = tempfile::Builder::new()
            .prefix("solstone-photo-")
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
        else {
            return PhotoUploadOutcome::Hold {
                status_code: None,
                reason_code: None,
            };
        };
        let staged_path = stage.path().join(submitted_filename);
        if tokio::fs::write(&staged_path, bytes).await.is_err() {
            return PhotoUploadOutcome::Hold {
                status_code: None,
                reason_code: None,
            };
        }
        let (day, segment) = photo_envelope_window(captured_at_rfc3339);
        let files = [staged_path];
        let (form, framed_length) = match build_multipart_form(
            &day,
            &segment,
            &files,
            Some(EnvelopeMeta::Photo { photo: meta_photo }),
            Some(PHOTOS_SOURCE),
        )
        .await
        {
            Ok(built) => built,
            Err(MultipartBuildError::PartTooLarge | MultipartBuildError::RequestTooLarge) => {
                return PhotoUploadOutcome::Attention {
                    status_code: Some(StatusCode::PAYLOAD_TOO_LARGE.as_u16()),
                    reason_code: Some("multipart_part_too_large".to_owned()),
                };
            }
            Err(_) => {
                return PhotoUploadOutcome::Hold {
                    status_code: None,
                    reason_code: None,
                };
            }
        };
        let outcome = capability.ingest_photo(form, framed_length).await;
        drop(stage);
        if !self
            .inner
            .is_installed_for_epoch(&capability, association_epoch)
        {
            return PhotoUploadOutcome::StaleCapability;
        }
        match outcome {
            LinkOutcome::Success { status, body } => {
                classify_photo_upload_response(status, &body, meta_photo)
            }
            LinkOutcome::LocalRejected { status } => {
                classify_photo_upload_response(status, &[], meta_photo)
            }
            LinkOutcome::Forbidden => {
                let _ = self
                    .inner
                    .with_installed_for_epoch(&capability, association_epoch, || {
                        if capability.refused_by_http(association_epoch) {
                            self.inner.revoked.store(true, Ordering::Release);
                        }
                    });
                PhotoUploadOutcome::Forbidden
            }
            LinkOutcome::TransportUnavailable => PhotoUploadOutcome::Hold {
                status_code: None,
                reason_code: None,
            },
        }
    }

    async fn upload_described(
        &self,
        day: &str,
        segment: &str,
        files: &[impl MultipartInput],
        meta: Option<EnvelopeMeta<'_>>,
        source: Option<&str>,
    ) -> UploadResult {
        let Some(capability) = self.inner.capability() else {
            return UploadResult::failure(Some(ErrorType::Transient), None, None);
        };
        let writer = capability.writer();
        let captured = CapturedCapability {
            capability: capability.clone(),
            identity_key: writer.identity_key().to_owned(),
            pairing_id: writer.pairing_id().to_owned(),
            association_epoch: capability.facts().association_epoch(),
        };
        let mut result = self
            .upload_with_capability(day, segment, files, meta, source, &captured)
            .await;
        result.captured_identity_key = Some(captured.identity_key.clone());
        result.captured_pairing_id = Some(captured.pairing_id.clone());
        result.association_epoch = Some(captured.association_epoch);
        result.stale_capability = !self
            .inner
            .is_installed_for_epoch(&captured.capability, captured.association_epoch);
        result
    }

    async fn upload_with_capability(
        &self,
        day: &str,
        segment: &str,
        files: &[impl MultipartInput],
        meta: Option<EnvelopeMeta<'_>>,
        source: Option<&str>,
        captured: &CapturedCapability,
    ) -> UploadResult {
        if self.is_revoked() {
            return UploadResult::failure(Some(ErrorType::Auth), None, None);
        }
        let mut last_error = None;
        let mut last_status = None;
        let mut last_reason_code = None;
        for attempt in 0..self.inner.immediate_attempts {
            let (form, framed_length) = match build_multipart_form(
                day, segment, files, meta, source,
            )
            .await
            {
                Ok(form) => form,
                Err(MultipartBuildError::NoFiles) => {
                    return UploadResult::local_failure(Some(ErrorType::Client), None);
                }
                Err(MultipartBuildError::File { path, error }) => {
                    tracing::warn!(path = %path.display(), %error, "Unable to prepare upload file");
                    return UploadResult::local_failure(Some(ErrorType::Client), None);
                }
                Err(MultipartBuildError::PartTooLarge | MultipartBuildError::RequestTooLarge) => {
                    return UploadResult::local_failure(Some(ErrorType::Client), Some(413));
                }
            };
            debug_assert!(framed_length <= MAX_SEGMENT_REQUEST_BODY_BYTES);

            {
                match captured.capability.ingest(form, framed_length).await {
                    LinkOutcome::Success { status, body, .. } if status == StatusCode::OK => {
                        match serde_json::from_slice::<Value>(&body) {
                            Ok(body) => {
                                return parse_upload_body(body);
                            }
                            Err(error) => {
                                tracing::warn!(
                                    attempt = attempt + 1,
                                    %error,
                                    "Upload attempt returned malformed JSON"
                                );
                                last_error = Some(ErrorType::Transient);
                                last_status = Some(StatusCode::OK.as_u16());
                                last_reason_code = None;
                            }
                        }
                    }
                    LinkOutcome::Success { status, body, .. } => {
                        let parsed = serde_json::from_slice::<Value>(&body).ok();
                        let reason_code = parsed.as_ref().and_then(|val| {
                            val.get("reason_code")
                                .and_then(Value::as_str)
                                .map(str::to_owned)
                        });
                        let refused_paths = parsed
                            .as_ref()
                            .map(extract_refused_paths)
                            .unwrap_or_default();
                        let mut error_type = Self::classify_error(Some(status.as_u16()), false);
                        if status == StatusCode::CONFLICT
                            && let Some(ref code) = reason_code
                            && (code == "pairing_identity_unavailable"
                                || code == "foreign_stream_binding")
                        {
                            error_type = ErrorType::Transient;
                        }
                        last_error = Some(error_type);
                        last_status = Some(status.as_u16());
                        last_reason_code = reason_code.clone();
                        if error_type != ErrorType::Transient || reason_code.is_some() {
                            let mut failure = UploadResult::failure(
                                Some(error_type),
                                Some(status.as_u16()),
                                reason_code,
                            );
                            failure.refused_paths = refused_paths;
                            return failure;
                        }
                    }
                    LinkOutcome::LocalRejected { status } => {
                        let error_type = Self::classify_error(Some(status.as_u16()), false);
                        last_error = Some(error_type);
                        last_status = Some(status.as_u16());
                        last_reason_code = None;
                        if error_type != ErrorType::Transient {
                            return UploadResult::failure(
                                Some(error_type),
                                Some(status.as_u16()),
                                None,
                            );
                        }
                    }
                    LinkOutcome::Forbidden => {
                        let _ = self.inner.with_installed_for_epoch(
                            &captured.capability,
                            captured.association_epoch,
                            || {
                                if captured
                                    .capability
                                    .refused_by_http(captured.association_epoch)
                                {
                                    self.inner.revoked.store(true, Ordering::Release);
                                }
                            },
                        );
                        return UploadResult::failure(
                            Some(ErrorType::Auth),
                            Some(StatusCode::FORBIDDEN.as_u16()),
                            None,
                        );
                    }
                    LinkOutcome::TransportUnavailable => {
                        last_error = Some(ErrorType::Transient);
                        last_status = None;
                        last_reason_code = None;
                    }
                }
            }
            if attempt + 1 < self.inner.immediate_attempts {
                tokio::select! {
                    () = tokio::time::sleep(retry_delay(&self.inner.retry_delays, attempt)) => {}
                    () = self.inner.cancellation.cancelled() => {
                        return UploadResult::failure(Some(ErrorType::Transient), None, None);
                    }
                }
            }
        }
        UploadResult::failure(last_error, last_status, last_reason_code)
    }

    pub async fn fetch_day_custody(&self, day: &str) -> DayCustody {
        self.fetch_source_day_custody(day, None).await
    }

    pub async fn fetch_source_day_custody(&self, day: &str, source: Option<&str>) -> DayCustody {
        if self.is_revoked() {
            return custody_failure(ErrorType::Auth, None);
        }
        let Some(capability) = self.inner.capability() else {
            return custody_failure(ErrorType::Transient, None);
        };

        let epoch = capability.facts().association_epoch();
        let outcome = capability.segments_day(day, source).await;
        if !self.inner.is_installed_for_epoch(&capability, epoch) {
            return custody_failure(ErrorType::Transient, None);
        }
        let (segments, status_code) = match self
            .read_json(outcome, "segments", &capability, epoch)
            .await
        {
            Ok(value) => value,
            Err(failure) => return failure,
        };
        parse_segments_envelope(segments, status_code)
    }

    pub fn classify_error(status_code: Option<u16>, is_network_error: bool) -> ErrorType {
        if is_network_error {
            return ErrorType::Transient;
        }
        match status_code {
            Some(401 | 403) => ErrorType::Auth,
            // An unavailable ingest route is a client/server contract mismatch, not a
            // request the v3 client can make succeed by retrying.
            Some(404 | 426) => ErrorType::Incompatible,
            Some(400..=425) => ErrorType::Client,
            _ => ErrorType::Transient,
        }
    }

    async fn read_json(
        &self,
        outcome: LinkOutcome,
        route: &str,
        capability: &PrivateLinkCapability,
        epoch: u64,
    ) -> Result<(Value, u16), DayCustody> {
        match outcome {
            LinkOutcome::Success { status, body } if status == StatusCode::OK => {
                serde_json::from_slice(&body)
                    .map(|body| (body, status.as_u16()))
                    .map_err(|error| {
                        tracing::debug!(%error, %route, "V3 custody read returned malformed JSON");
                        custody_failure(ErrorType::Incompatible, Some(status.as_u16()))
                    })
            }
            outcome => Err(self.read_failure(outcome, route, capability, epoch).await),
        }
    }

    async fn read_failure(
        &self,
        outcome: LinkOutcome,
        _route: &str,
        capability: &PrivateLinkCapability,
        epoch: u64,
    ) -> DayCustody {
        match outcome {
            LinkOutcome::Success { status, .. } | LinkOutcome::LocalRejected { status } => {
                custody_failure(
                    Self::classify_error(Some(status.as_u16()), false),
                    Some(status.as_u16()),
                )
            }
            LinkOutcome::Forbidden => {
                // The v3 authority's linked_device_required refusal is an auth latch, not a
                // retryable transport failure.
                self.inner.with_installed_for_epoch(capability, epoch, || {
                    if capability.refused_by_http(epoch) {
                        self.inner.revoked.store(true, Ordering::Release);
                    }
                });
                custody_failure(ErrorType::Auth, Some(StatusCode::FORBIDDEN.as_u16()))
            }
            LinkOutcome::TransportUnavailable => custody_failure(ErrorType::Transient, None),
        }
    }
}

#[cfg(test)]
/// Installs no capability and therefore makes no requests; used by scheduler/lifecycle and zero-request preflight tests, not as a transport path.
pub(crate) fn capability_less_client_for_test(
    config: &Config,
    clock: Arc<dyn Clock + Send + Sync>,
) -> UploadClient {
    let client = UploadClient::new(config, None, clock);
    client
        .inner
        .expose_link_facts
        .store(false, Ordering::Release);
    client
}

#[cfg(test)]
pub(crate) fn linked_fixture_client_for_test(
    config: &Config,
    origin: &str,
    clock: Arc<dyn Clock + Send + Sync>,
) -> UploadClient {
    let capability = crate::test_support::linked_fixture_capability(origin)
        .expect("linked fixture registered for configured test origin");
    UploadClient::new(config, Some(capability), clock)
}

impl Inner {
    fn publish_link_fact(&self, fact: crate::private_link::LinkFact) {
        self.capability()
            .map_or_else(
                || self.fallback_link_facts.clone(),
                |capability| capability.facts(),
            )
            .publish(fact);
    }

    fn capability(&self) -> Option<PrivateLinkCapability> {
        self.capability
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn is_installed_for_epoch(&self, capability: &PrivateLinkCapability, epoch: u64) -> bool {
        self.capability
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .is_some_and(|installed| {
                installed.same_instance(capability)
                    && capability.facts().association_epoch() == epoch
            })
    }

    fn with_installed_for_epoch(
        &self,
        capability: &PrivateLinkCapability,
        epoch: u64,
        action: impl FnOnce(),
    ) -> bool {
        let installed = self
            .capability
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !installed.as_ref().is_some_and(|installed| {
            installed.same_instance(capability) && capability.facts().association_epoch() == epoch
        }) {
            return false;
        }
        action();
        true
    }
}

fn extract_refused_paths(body: &Value) -> Vec<String> {
    body.get("refused_files")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("path").and_then(Value::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_optional_metadata_ack(
    body: &Value,
) -> Option<solstone_folder_sync::photo_contract::MetadataAck> {
    let raw = body.get("metadata_ack")?;
    if raw.is_null() {
        return None;
    }
    match serde_json::from_value::<solstone_folder_sync::photo_contract::MetadataAck>(raw.clone()) {
        Ok(ack) => match ack.validate() {
            Ok(()) => Some(ack),
            Err(error) => {
                tracing::warn!(%error, "Ignoring invalid metadata_ack on accepted folder segment");
                None
            }
        },
        Err(error) => {
            tracing::warn!(%error, "Ignoring malformed metadata_ack on accepted folder segment");
            None
        }
    }
}

fn photo_envelope_window(captured_at_rfc3339: Option<&str>) -> (String, String) {
    if let Some(raw) = captured_at_rfc3339
        && let Some(parsed) = parse_rfc3339_window(raw)
    {
        return parsed;
    }
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0);
    let formatted = solstone_folder_sync::photo_metadata::format_epoch_ms_rfc3339(now_ms);
    parse_rfc3339_window(&formatted)
        .unwrap_or_else(|| ("19700101".to_owned(), "000000_1".to_owned()))
}

fn parse_rfc3339_window(raw: &str) -> Option<(String, String)> {
    let bytes = raw.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    let is_digits = |range: std::ops::Range<usize>| bytes[range].iter().all(|b| b.is_ascii_digit());
    if !is_digits(0..4)
        || bytes[4] != b'-'
        || !is_digits(5..7)
        || bytes[7] != b'-'
        || !is_digits(8..10)
        || (bytes[10] != b'T' && bytes[10] != b't')
        || !is_digits(11..13)
        || bytes[13] != b':'
        || !is_digits(14..16)
        || bytes[16] != b':'
        || !is_digits(17..19)
    {
        return None;
    }
    let (Ok(month), Ok(day_num), Ok(hour), Ok(min), Ok(sec)) = (
        raw[5..7].parse::<u32>(),
        raw[8..10].parse::<u32>(),
        raw[11..13].parse::<u32>(),
        raw[14..16].parse::<u32>(),
        raw[17..19].parse::<u32>(),
    ) else {
        return None;
    };
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day_num)
        || hour > 23
        || min > 59
        || sec > 59
    {
        return None;
    }
    let day = format!("{}{}{}", &raw[0..4], &raw[5..7], &raw[8..10]);
    let segment = format!("{}{}{}_1", &raw[11..13], &raw[14..16], &raw[17..19]);
    Some((day, segment))
}

pub(crate) fn classify_photo_upload_response(
    status: StatusCode,
    body: &[u8],
    submitted: &solstone_folder_sync::photo_contract::MetaPhotoUpload,
) -> PhotoUploadOutcome {
    let parsed = serde_json::from_slice::<Value>(body).ok();
    let reason_code = parsed.as_ref().and_then(|val| {
        val.get("reason_code")
            .and_then(Value::as_str)
            .map(str::to_owned)
    });
    match status {
        StatusCode::OK => {
            let Some(val) = parsed else {
                return PhotoUploadOutcome::Hold {
                    status_code: Some(status.as_u16()),
                    reason_code: Some("malformed_json".to_owned()),
                };
            };
            match val.get("status").and_then(Value::as_str) {
                Some("ok" | "collision" | "duplicate") => {
                    let Some(raw_ack) = val.get("pixel_receipt_ack") else {
                        return PhotoUploadOutcome::Hold {
                            status_code: Some(status.as_u16()),
                            reason_code: Some("missing_pixel_receipt_ack".to_owned()),
                        };
                    };
                    match serde_json::from_value::<
                        solstone_folder_sync::photo_contract::PixelReceiptAck,
                    >(raw_ack.clone())
                    {
                        Ok(ack)
                            if ack.validate().is_ok()
                                && ack.client_class
                                    == solstone_folder_sync::photo_contract::PixelReceiptClientClass::Delivered =>
                        {
                            if ack.matches_upload(submitted) {
                                PhotoUploadOutcome::Receipt(Box::new(ack))
                            } else {
                                PhotoUploadOutcome::Hold {
                                    status_code: Some(status.as_u16()),
                                    reason_code: Some("mismatched_pixel_receipt_ack".to_owned()),
                                }
                            }
                        }
                        _ => PhotoUploadOutcome::Hold {
                            status_code: Some(status.as_u16()),
                            reason_code: Some("invalid_pixel_receipt_ack".to_owned()),
                        },
                    }
                }
                Some("failed") => PhotoUploadOutcome::Attention {
                    status_code: Some(status.as_u16()),
                    reason_code,
                },
                _ => PhotoUploadOutcome::Hold {
                    status_code: Some(status.as_u16()),
                    reason_code,
                },
            }
        }
        StatusCode::CONFLICT => {
            if reason_code.as_deref() == Some("photo_not_wanted") {
                PhotoUploadOutcome::NotWanted { reason_code }
            } else {
                PhotoUploadOutcome::Hold {
                    status_code: Some(status.as_u16()),
                    reason_code,
                }
            }
        }
        StatusCode::BAD_REQUEST
        | StatusCode::PAYLOAD_TOO_LARGE
        | StatusCode::UNPROCESSABLE_ENTITY => PhotoUploadOutcome::Attention {
            status_code: Some(status.as_u16()),
            reason_code,
        },
        _ => PhotoUploadOutcome::Hold {
            status_code: Some(status.as_u16()),
            reason_code,
        },
    }
}

fn parse_upload_body(body: Value) -> UploadResult {
    let status = body.get("status").and_then(Value::as_str);
    let file_descriptors: Option<Vec<FileDescriptor>> = body
        .get("file_descriptors")
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let metadata_ack = parse_optional_metadata_ack(&body);
    let refused_paths = extract_refused_paths(&body);

    match status {
        Some("ok" | "collision") => {
            let stored_key = body
                .get("segment")
                .and_then(Value::as_str)
                .map(str::to_owned);
            UploadResult {
                success: true,
                error_type: None,
                status_code: Some(StatusCode::OK.as_u16()),
                stored_key,
                file_descriptors,
                metadata_ack,
                reason_code: None,
                refused_paths,
                is_local_failure: false,
                captured_identity_key: None,
                captured_pairing_id: None,
                association_epoch: None,
                stale_capability: false,
            }
        }
        Some("duplicate") => {
            let stored_key = body
                .get("existing_segment")
                .and_then(Value::as_str)
                .map(str::to_owned);
            UploadResult {
                success: true,
                error_type: None,
                status_code: Some(StatusCode::OK.as_u16()),
                stored_key,
                file_descriptors,
                metadata_ack,
                reason_code: None,
                refused_paths,
                is_local_failure: false,
                captured_identity_key: None,
                captured_pairing_id: None,
                association_epoch: None,
                stale_capability: false,
            }
        }
        Some("failed") => UploadResult::failure(
            Some(ErrorType::Client),
            Some(StatusCode::OK.as_u16()),
            body.get("reason_code")
                .and_then(Value::as_str)
                .map(str::to_owned),
        ),
        _ => UploadResult::failure(
            Some(ErrorType::Incompatible),
            Some(StatusCode::OK.as_u16()),
            None,
        ),
    }
}

fn retry_delay(delays: &[i64], attempt: usize) -> Duration {
    Duration::from_secs(delays[attempt.min(delays.len() - 1)].max(0) as u64)
}

trait MultipartInput {
    fn input(&self) -> (&Path, Option<&Bytes>);
}

impl MultipartInput for PathBuf {
    fn input(&self) -> (&Path, Option<&Bytes>) {
        (self, None)
    }
}

impl MultipartInput for (PathBuf, Bytes) {
    fn input(&self) -> (&Path, Option<&Bytes>) {
        (&self.0, Some(&self.1))
    }
}

async fn multipart_part(
    path: &Path,
    snapshot: Option<&Bytes>,
) -> Result<(multipart::Part, u64, String, &'static str), std::io::Error> {
    let content_type = match path.extension().and_then(|value| value.to_str()) {
        Some(extension) if extension.eq_ignore_ascii_case("flac") => "audio/flac",
        Some(extension) if extension.eq_ignore_ascii_case("webm") => "video/webm",
        Some(extension) if extension.eq_ignore_ascii_case("jsonl") => "application/jsonl",
        Some(extension) if extension.eq_ignore_ascii_case("png") => "image/png",
        Some(extension)
            if extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg") =>
        {
            "image/jpeg"
        }
        Some(extension) if extension.eq_ignore_ascii_case("webp") => "image/webp",
        Some(extension) if extension.eq_ignore_ascii_case("gif") => "image/gif",
        Some(extension) if extension.eq_ignore_ascii_case("heic") => "image/heic",
        Some(extension) if extension.eq_ignore_ascii_case("heif") => "image/heif",
        _ => "application/octet-stream",
    };
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (part, length) = if let Some(bytes) = snapshot {
        let len = bytes.len() as u64;
        (multipart::Part::stream_with_length(bytes.clone(), len), len)
    } else {
        let file = tokio::fs::File::open(path).await?;
        let len = file.metadata().await?.len();
        (multipart::Part::stream_with_length(file, len), len)
    };
    let part = part
        .file_name(file_name.clone())
        .mime_str(content_type)
        .map_err(std::io::Error::other)?;
    Ok((part, length, file_name, content_type))
}

#[derive(Debug)]
enum MultipartBuildError {
    NoFiles,
    File {
        path: PathBuf,
        error: std::io::Error,
    },
    PartTooLarge,
    RequestTooLarge,
}

#[derive(Serialize)]
struct UploadEnvelope<'a> {
    day: &'a str,
    segment: &'a str,
    files: Vec<SubmittedFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    meta: Option<EnvelopeMeta<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'a str>,
}

/// The envelope one screenshot travels under, as the journal reads it.
#[cfg(test)]
pub(crate) fn screenshot_envelope(
    day: &str,
    segment: &str,
    file: &str,
    screenshot: &ScreenshotMeta,
) -> String {
    serde_json::to_string(&UploadEnvelope {
        day,
        segment,
        files: vec![SubmittedFile {
            submitted: file.to_owned(),
        }],
        meta: Some(EnvelopeMeta::Screenshot { screenshot }),
        source: Some(crate::screenshots::SOURCE),
    })
    .expect("upload envelope is serializable")
}

/// The envelope's `meta`: a capture's zone, a screenshot's moment, or folder metadata.
#[derive(Clone, Copy, Serialize)]
#[serde(untagged)]
enum EnvelopeMeta<'a> {
    Zone(&'a crate::recovery::CaptureZone),
    Screenshot {
        screenshot: &'a ScreenshotMeta,
    },
    Folder {
        folder: &'a FolderEnvelopeMeta,
    },
    Photo {
        photo: &'a solstone_folder_sync::photo_contract::MetaPhotoUpload,
    },
}

/// `meta.folder` attached to a five-minute folder segment upload (protocol v3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FolderEnvelopeMeta {
    pub v: u32,
    pub id: String,
    pub name: String,
    pub facet: Option<String>,
    pub kinds: Vec<&'static str>,
}

fn convert_folder_image(source: &Path, target: &Path, kind: crate::folders::FileKind) -> bool {
    let Some(window) = crate::service::current_executable()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("solstone-linux-window")))
    else {
        return false;
    };
    let arg = match kind {
        crate::folders::FileKind::Screenshot => crate::screenshots::CONVERT_ARG,
        _ => crate::import::CONVERT_PHOTO_ARG,
    };
    let mut command = std::process::Command::new(window);
    command.arg(arg).arg(source).arg(target);
    matches!(
        crate::bounded_process::run(&mut command, Some(Duration::from_secs(120)), 16 * 1024),
        Ok(out) if out.status.success() && target.is_file()
    )
}

fn verify_delivery_paths(delivery: &crate::folders::SegmentDelivery) -> bool {
    delivery.events.iter().all(|event| {
        event.verb == crate::folders::ActivityVerb::Removed
            || crate::folders::local::object(&delivery.folder_root, Path::new(&event.rel_path))
                .is_ok_and(|file| {
                    file.metadata().is_ok_and(|m| m.is_file())
                        && (event.delivery != crate::folders::DeliveryMode::Content
                            || event.from_mount_read
                            || crate::folders::local::content_available(&file))
                })
    })
}

/// Stage companion content parts (`c_01.<ext>`, ...) and the SHA-256-named
/// activity log (`folder_<sha256>.jsonl`) for one five-minute folder segment.
pub(crate) fn stage_folder_segment(
    delivery: &crate::folders::SegmentDelivery,
    stage_dir: &Path,
) -> std::io::Result<Vec<PathBuf>> {
    use std::collections::{BTreeMap, HashMap};

    let mut staged_parts: HashMap<&str, (String, String)> = HashMap::new();
    let mut companion_paths: Vec<PathBuf> = Vec::new();
    let mut next_index = 1usize;

    for content in &delivery.content_files {
        let orig_ext = Path::new(&content.rel_path)
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_alphanumeric()));

        let relative = Path::new(&content.rel_path);
        let ext = orig_ext.as_deref().unwrap_or("bin");
        let part_name = format!("c_{next_index:02}.{ext}");
        let mut dest = stage_dir.join(&part_name);
        let mut part_name = part_name;
        if let Some(ref note_text) = content.note_payload {
            let from_mount_read = delivery
                .events
                .iter()
                .find(|ev| ev.id == content.event_id)
                .is_some_and(|ev| ev.from_mount_read);
            if !from_mount_read {
                let current = crate::folders::local::object(&delivery.folder_root, relative)?;
                if !current.metadata()?.is_file() {
                    return Err(std::io::Error::other("waiting note is unavailable"));
                }
            }
            std::fs::write(&dest, note_text.as_bytes())?;
        } else {
            if let Some(ref staged_local) = content.staged_path {
                std::fs::copy(staged_local, &dest)?;
            } else {
                crate::folders::local::copy_file(
                    &delivery.folder_root,
                    relative,
                    crate::folders::types::MAX_CONTENT_BYTES,
                    &mut std::fs::File::create(&dest)?,
                )?;
            }
            let hash = solstone_folder_sync::files::hash_local_file(&dest)?;
            if content
                .content_hash
                .as_ref()
                .is_some_and(|expected| expected != &hash)
            {
                return Err(std::io::Error::other("folder file changed before staging"));
            }
            if content.needs_image_convert {
                let out_ext = if content.kind == crate::folders::FileKind::Screenshot {
                    "png"
                } else {
                    "jpg"
                };
                part_name = format!("c_{next_index:02}.{out_ext}");
                let converted = stage_dir.join(&part_name);
                let ok = convert_folder_image(&dest, &converted, content.kind);
                std::fs::remove_file(&dest)?;
                if !ok {
                    continue;
                }
                dest = converted;
            }
        }
        let hash = solstone_folder_sync::files::hash_local_file(&dest)?;
        staged_parts.insert(content.event_id.as_str(), (part_name, hash));
        companion_paths.push(dest);
        next_index += 1;
    }

    let mut activity_bytes = Vec::new();
    for ev in &delivery.events {
        let observed_ms = if ev.observed_ms != 0 {
            ev.observed_ms
        } else {
            ev.event_ms
        };
        let at = solstone_vault::Stamp::new(ev.event_ms, ev.offset_s).rfc3339();
        let observed_at = solstone_vault::Stamp::new(observed_ms, ev.offset_s).rfc3339();
        let created_at = ev
            .metadata
            .created_ms
            .map(|ms| solstone_vault::Stamp::new(ms, ev.offset_s).rfc3339());
        let modified_at =
            solstone_vault::Stamp::new(ev.metadata.modified_ms, ev.offset_s).rfc3339();
        let file_type = ev
            .metadata
            .extension
            .as_deref()
            .filter(|ft| !ft.is_empty() && ft.len() <= 64 && !ft.chars().any(char::is_control));

        let (part, content_hash) = if ev.verb != crate::folders::ActivityVerb::Removed {
            match staged_parts.get(ev.id.as_str()) {
                Some((p, h)) => (Some(p.clone()), Some(h.clone())),
                None => (None, None),
            }
        } else {
            (None, None)
        };
        let kind_hint = part.as_ref().and_then(|_| ev.kind.kind_hint());

        let clean_plat = |raw: Option<&str>| -> Option<String> {
            let trimmed = raw?.trim();
            if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
                return None;
            }
            if trimmed.len() <= 2048 {
                return Some(trimmed.to_owned());
            }
            let mut end = 2048;
            while end > 0 && !trimmed.is_char_boundary(end) {
                end -= 1;
            }
            Some(trimmed[..end].to_owned())
        };
        let origin_url = clean_plat(ev.metadata.origin_url.as_deref());
        let referrer_url = clean_plat(ev.metadata.referrer_url.as_deref());

        let mut xattrs: BTreeMap<&'static str, &str> = BTreeMap::new();
        if let Some(ref origin) = origin_url {
            xattrs.insert("user.xdg.origin.url", origin.as_str());
        }
        if let Some(ref referrer) = referrer_url {
            xattrs.insert("user.xdg.referrer.url", referrer.as_str());
        }
        let platform = if origin_url.is_some() || referrer_url.is_some() {
            let mut obj = serde_json::Map::new();
            if let Some(ref origin) = origin_url {
                obj.insert("origin_url".into(), Value::String(origin.clone()));
            }
            if let Some(ref referrer) = referrer_url {
                obj.insert("referrer_url".into(), Value::String(referrer.clone()));
            }
            if !xattrs.is_empty() {
                obj.insert("xattrs".into(), serde_json::json!(xattrs));
            }
            Some(Value::Object(obj))
        } else {
            None
        };

        let mut line = serde_json::Map::new();
        line.insert("v".into(), Value::from(1u32));
        line.insert("event".into(), Value::from(ev.verb.wire_event()));
        line.insert("path".into(), Value::from(ev.rel_path.as_str()));
        if ev.verb == crate::folders::ActivityVerb::Renamed
            && let Some(ref prev) = ev.previous_path
        {
            line.insert("previous_path".into(), Value::from(prev.as_str()));
        }
        line.insert("at".into(), Value::from(at));
        line.insert("observed_at".into(), Value::from(observed_at));
        if let Some(ft) = file_type {
            line.insert("file_type".into(), Value::from(ft));
        }
        line.insert("size".into(), Value::from(ev.metadata.size_bytes));
        if let Some(c) = created_at {
            line.insert("created_at".into(), Value::from(c));
        }
        line.insert("modified_at".into(), Value::from(modified_at));
        if let Some(h) = content_hash {
            line.insert("content_hash".into(), Value::from(h));
        }
        match part {
            Some(p) => line.insert("part".into(), Value::from(p)),
            None => line.insert("part".into(), Value::Null),
        };
        if let Some(kh) = kind_hint {
            line.insert("kind_hint".into(), Value::from(kh));
        }
        if let Some(plat) = platform {
            line.insert("platform".into(), plat);
        }

        let mut raw = serde_json::to_vec(&Value::Object(line))
            .map_err(|err| std::io::Error::other(err.to_string()))?;
        raw.push(b'\n');
        activity_bytes.extend_from_slice(&raw);
    }

    let activity_hash = solstone_folder_sync::files::sha256_hex(&activity_bytes);
    let activity_path = stage_dir.join(format!("folder_{activity_hash}.jsonl"));
    std::fs::write(&activity_path, &activity_bytes)?;

    let mut files = Vec::with_capacity(1 + companion_paths.len());
    files.push(activity_path);
    files.extend(companion_paths);
    Ok(files)
}

/// `meta.screenshot`, as the client ingest contract defines it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ScreenshotMeta {
    pub v: u32,
    /// RFC 3339 with the offset in force where it was taken.
    pub captured_at: String,
    /// `platform` or `file`.
    pub taken_from: &'static str,
}

#[derive(Serialize)]
struct SubmittedFile {
    submitted: String,
}

fn multipart_field_length(
    boundary: &str,
    name: &str,
    value_length: u64,
    filename: Option<&str>,
    content_type: Option<&str>,
) -> Option<u64> {
    let mut header = format!("Content-Disposition: form-data; name=\"{name}\"");
    if let Some(filename) = filename {
        let filename = filename
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\r', "\\\r")
            .replace('\n', "\\\n");
        header.push_str(&format!("; filename=\"{filename}\""));
    }
    if let Some(content_type) = content_type {
        header.push_str("\r\nContent-Type: ");
        header.push_str(content_type);
    }
    2_u64
        .checked_add(boundary.len() as u64)?
        .checked_add(2)?
        .checked_add(header.len() as u64)?
        .checked_add(4)?
        .checked_add(value_length)?
        .checked_add(2)
}

async fn build_multipart_form(
    day: &str,
    segment: &str,
    files: &[impl MultipartInput],
    meta: Option<EnvelopeMeta<'_>>,
    source: Option<&str>,
) -> Result<(multipart::Form, u64), MultipartBuildError> {
    let form = multipart::Form::new();
    let boundary = form.boundary().to_owned();
    let mut prepared = Vec::with_capacity(files.len());
    let mut submitted = Vec::with_capacity(files.len());
    for input in files {
        let (path, snapshot) = input.input();
        let (part, file_length, filename, content_type) = multipart_part(path, snapshot)
            .await
            .map_err(|error| MultipartBuildError::File {
                path: path.to_owned(),
                error,
            })?;
        if file_length > MAX_MULTIPART_PART_BYTES {
            return Err(MultipartBuildError::PartTooLarge);
        }
        prepared.push((part, file_length, filename.clone(), content_type));
        submitted.push(SubmittedFile {
            submitted: filename,
        });
    }
    if prepared.is_empty() {
        return Err(MultipartBuildError::NoFiles);
    }
    let envelope = serde_json::to_string(&UploadEnvelope {
        day,
        segment,
        files: submitted,
        meta,
        source,
    })
    .expect("upload envelope is serializable");
    if envelope.len() as u64 > MAX_MULTIPART_PART_BYTES {
        return Err(MultipartBuildError::PartTooLarge);
    }
    let mut length =
        multipart_field_length(&boundary, "envelope", envelope.len() as u64, None, None)
            .ok_or(MultipartBuildError::RequestTooLarge)?;
    let mut form = form.text("envelope", envelope);
    for (part, file_length, filename, content_type) in prepared {
        let field_length = multipart_field_length(
            &boundary,
            "files",
            file_length,
            Some(&filename),
            Some(content_type),
        )
        .ok_or(MultipartBuildError::RequestTooLarge)?;
        length = length
            .checked_add(field_length)
            .ok_or(MultipartBuildError::RequestTooLarge)?;
        form = form.part("files", part);
    }
    length = length
        .checked_add(2)
        .and_then(|length| length.checked_add(boundary.len() as u64))
        .and_then(|length| length.checked_add(4))
        .ok_or(MultipartBuildError::RequestTooLarge)?;
    if length > MAX_SEGMENT_REQUEST_BODY_BYTES {
        return Err(MultipartBuildError::RequestTooLarge);
    }
    Ok((form, length))
}

fn custody_failure(error_type: ErrorType, status_code: Option<u16>) -> DayCustody {
    DayCustody {
        day_present: false,
        items: Vec::new(),
        proof_available: false,
        error_type: Some(error_type),
        status_code,
    }
}

fn deserialize_lenient_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

fn parse_segments_envelope(body: Value, status_code: u16) -> DayCustody {
    let Some(object) = body.as_object() else {
        return custody_failure(ErrorType::Incompatible, Some(status_code));
    };
    let Some(protocol_version) = object.get("protocol_version").and_then(Value::as_u64) else {
        return custody_failure(ErrorType::Incompatible, Some(status_code));
    };
    let Some(total) = object.get("total").and_then(Value::as_u64) else {
        return custody_failure(ErrorType::Incompatible, Some(status_code));
    };
    let Some(items) = object.get("items").and_then(Value::as_array) else {
        return custody_failure(ErrorType::Incompatible, Some(status_code));
    };
    if protocol_version != 3 {
        return custody_failure(ErrorType::Incompatible, Some(status_code));
    }
    if total != items.len() as u64 {
        let mut failure = custody_failure(ErrorType::Incompatible, Some(status_code));
        failure.day_present = true;
        return failure;
    }
    let Some(items) = parse_listing_items(items) else {
        return custody_failure(ErrorType::Incompatible, Some(status_code));
    };
    DayCustody {
        day_present: true,
        items,
        proof_available: true,
        error_type: None,
        status_code: Some(status_code),
    }
}

fn parse_listing_items(values: &[Value]) -> Option<Vec<ListingEntry>> {
    let mut keys = std::collections::HashSet::with_capacity(values.len());
    let mut items = Vec::with_capacity(values.len());
    for value in values {
        let object = value.as_object()?;
        let key = object.get("key")?.as_str()?.to_owned();
        if !keys.insert(key.clone()) {
            return None;
        }
        let files_value = object.get("files")?.as_array()?;
        let mut files = Vec::with_capacity(files_value.len());
        for file in files_value {
            let file = file.as_object()?;
            let name = file.get("name")?.as_str()?.to_owned();
            let size = file.get("size")?.as_u64()?;
            let sha256 = file.get("sha256")?.as_str()?.to_owned();
            let status = file.get("status")?.as_str()?;
            if !matches!(status, "present" | "missing" | "processed") {
                return None;
            }
            let submitted_name = match file.get("submitted_name") {
                Some(value) => Some(value.as_str()?.to_owned()),
                None => None,
            };
            files.push(ListingFile {
                submitted_name,
                name: Some(name),
                status: Some(status.to_owned()),
                sha256: Some(sha256),
                size: Some(size),
            });
        }
        // Physical fields are absent together or present together as nonempty strings.
        let physical = |field: &str| match object.get(field) {
            Some(value) => value
                .as_str()
                .filter(|value| !value.is_empty())
                .map(|value| Some(value.to_owned())),
            None => Some(None),
        };
        let (stream, segment) = (physical("stream")?, physical("segment")?);
        if stream.is_some() != segment.is_some() {
            return None;
        }
        items.push(ListingEntry {
            key: Some(key),
            stream,
            segment,
            files: Some(files),
        });
    }
    Some(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        private_link::start_private_link_session,
        private_link_test_peer::PrivateLinkPeer,
        test_support::{
            Action, DayCustodyFixture, MockServer, MutableClock, OpportunisticDefaultListenerTrap,
            wait_for_requests,
        },
    };
    use tempfile::TempDir;

    fn config(_server: &MockServer, temp: &TempDir) -> Config {
        Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        }
    }

    fn client(config: &Config, origin: &str) -> UploadClient {
        crate::upload::linked_fixture_client_for_test(
            config,
            origin,
            Arc::new(MutableClock::new(0.0, 0.0)),
        )
    }

    async fn linked_client(
        status: u16,
        body: Value,
    ) -> (
        TempDir,
        MockServer,
        PrivateLinkPeer,
        crate::private_link::PrivateLinkSession,
        UploadClient,
    ) {
        linked_client_with_prefixed_custody(status, body, None).await
    }

    async fn linked_client_with_prefixed_custody(
        status: u16,
        body: Value,
        custody: Option<DayCustodyFixture>,
    ) -> (
        TempDir,
        MockServer,
        PrivateLinkPeer,
        crate::private_link::PrivateLinkSession,
        UploadClient,
    ) {
        let legacy = MockServer::new(vec![]).await;
        let peer = PrivateLinkPeer::start().await;
        if let Some(custody) = custody {
            peer.enqueue_day_custody(custody);
        }
        peer.enqueue_response(status, serde_json::to_vec(&body).unwrap());
        let temp = TempDir::new().unwrap();
        let config = Config {
            stream: "host-a".into(),
            ..config(&legacy, &temp)
        };
        let session = start_private_link_session(&config.config_dir, peer.credential(), "host-a")
            .await
            .unwrap();
        let client = UploadClient::new(
            &config,
            session.capability(),
            Arc::new(MutableClock::new(0.0, 0.0)),
        );
        (temp, legacy, peer, session, client)
    }

    fn peer_header<'a>(
        request: &'a crate::private_link_test_peer::PeerRequest,
        name: &str,
    ) -> Option<&'a str> {
        request
            .headers
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    fn write_file(temp: &TempDir, name: &str, body: &[u8]) -> PathBuf {
        let path = temp.path().join(name);
        std::fs::write(&path, body).unwrap();
        path
    }

    async fn fetch_custody_fixture(fixture: DayCustodyFixture) -> DayCustody {
        let server = MockServer::new(vec![]).await;
        let temp = TempDir::new().unwrap();
        server.enqueue_day_custody(fixture);
        client(&config(&server, &temp), &server.url)
            .fetch_day_custody("20260101")
            .await
    }

    fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
    }

    #[test]
    fn localhost_5015_opportunistic_clause_reports_or_asserts() {
        let trap = OpportunisticDefaultListenerTrap::bind();
        trap.assert_zero_connections();
    }

    type ParsedPart<'a> = (Vec<(&'a str, &'a str)>, &'a [u8]);

    fn parse_multipart<'a>(body: &'a [u8], boundary: &str) -> Vec<ParsedPart<'a>> {
        let delimiter = format!("--{boundary}").into_bytes();
        let next_delimiter = [b"\r\n".as_slice(), delimiter.as_slice()].concat();
        let mut cursor = body;
        let mut parts = Vec::new();
        loop {
            assert!(cursor.starts_with(&delimiter));
            cursor = &cursor[delimiter.len()..];
            if cursor.starts_with(b"--\r\n") {
                assert_eq!(cursor, b"--\r\n");
                return parts;
            }
            assert!(cursor.starts_with(b"\r\n"));
            cursor = &cursor[2..];
            let header_end = find_bytes(cursor, b"\r\n\r\n").unwrap();
            let header_text = std::str::from_utf8(&cursor[..header_end]).unwrap();
            let headers = header_text
                .split("\r\n")
                .map(|line| {
                    let (name, value) = line.split_once(": ").unwrap();
                    (name, value)
                })
                .collect();
            cursor = &cursor[header_end + 4..];
            let body_end = find_bytes(cursor, &next_delimiter).unwrap();
            parts.push((headers, &cursor[..body_end]));
            cursor = &cursor[body_end + 2..];
        }
    }

    #[tokio::test]
    async fn linked_upload_over_16mib_is_byte_exact_under_64mib() {
        let (temp, legacy, peer, session, client) =
            linked_client(200, json!({"status":"ok","segment":"large"})).await;
        let flac = vec![0x46; 9 * 1024 * 1024];
        let webm = vec![0x57; 8 * 1024 * 1024];
        let flac_path = write_file(&temp, "audio.flac", &flac);
        let webm_path = write_file(&temp, "screen.webm", &webm);

        assert!(
            client
                .upload_segment("20260101", "large", &[flac_path, webm_path])
                .await
                .success
        );
        peer.wait_for_requests(1).await;
        let requests = peer.requests();
        let request = &requests[0];
        let content_type = request
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
            .map(|(_, value)| value.as_str())
            .unwrap();
        let boundary = content_type
            .strip_prefix("multipart/form-data; boundary=")
            .unwrap();
        let parts = parse_multipart(&request.body, boundary);
        assert_eq!(parts.len(), 3);
        assert_eq!(
            parts
                .iter()
                .filter(|(headers, _)| {
                    headers
                        .iter()
                        .any(|(_, value)| *value == "form-data; name=\"envelope\"")
                })
                .count(),
            1
        );
        assert_eq!(
            parts
                .iter()
                .filter(|(headers, _)| {
                    headers
                        .iter()
                        .any(|(_, value)| value.starts_with("form-data; name=\"files\""))
                })
                .count(),
            2
        );
        let envelope = parts
            .iter()
            .find(|(headers, _)| {
                headers
                    .iter()
                    .any(|(_, value)| *value == "form-data; name=\"envelope\"")
            })
            .expect("one envelope part");
        assert!(
            envelope
                .0
                .iter()
                .all(|(_, value)| !value.contains("filename="))
        );
        let envelope: Value = serde_json::from_slice(envelope.1).unwrap();
        assert_eq!(envelope["day"], "20260101");
        assert_eq!(envelope["segment"], "large");
        assert_eq!(
            envelope["files"],
            json!([{"submitted":"audio.flac"}, {"submitted":"screen.webm"}])
        );
        assert!(envelope.get("stream").is_none());
        assert!(envelope.get("observer").is_none());
        assert!(envelope.get("host").is_none());
        assert!(envelope.get("platform").is_none());
        if let Some(meta) = envelope.get("meta") {
            let obj = meta.as_object().unwrap();
            for key in obj.keys() {
                assert!(key == "tz" || key == "utc_offset_seconds");
            }
            if let Some(tz) = obj.get("tz") {
                assert!(tz.is_string());
            }
            if let Some(offset) = obj.get("utc_offset_seconds") {
                assert!(offset.is_number());
            }
        }
        for (name, mime, expected) in [
            ("audio.flac", "audio/flac", flac.as_slice()),
            ("screen.webm", "video/webm", webm.as_slice()),
        ] {
            let (headers, body) = parts
                .iter()
                .find(|(headers, _)| {
                    headers
                        .iter()
                        .any(|(_, value)| value.contains(&format!("filename=\"{name}\"")))
                })
                .unwrap();
            assert!(headers.iter().any(|(key, value)| {
                key.eq_ignore_ascii_case("content-type") && *value == mime
            }));
            assert_eq!(*body, expected);
        }
        assert!(legacy.requests().is_empty());
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn large_backpressured_upload_allows_small_concurrent_request() {
        let (temp, legacy, peer, session, client) = linked_client_with_prefixed_custody(
            200,
            json!({"status":"ok","segment":"large"}),
            Some(DayCustodyFixture::new("20260101", Vec::new())),
        )
        .await;
        peer.hold_request_credit();
        let media = write_file(&temp, "screen.webm", &vec![0x57; 17 * 1024 * 1024]);
        let client = Arc::new(client);
        let upload_client = Arc::clone(&client);
        let upload = tokio::spawn(async move {
            upload_client
                .upload_segment("20260101", "large", &[media])
                .await
        });
        peer.wait_for_request_staged_at_least(spl_core::mux::INITIAL_WINDOW)
            .await;
        assert_eq!(peer.max_request_staged(), spl_core::mux::INITIAL_WINDOW);
        assert!(!upload.is_finished());
        let listing_client = Arc::clone(&client);
        let listing =
            tokio::spawn(async move { listing_client.fetch_day_custody("20260101").await });
        peer.wait_for_requests(1).await;
        assert!(listing.await.unwrap().error_type.is_none());
        assert!(!upload.is_finished());
        peer.release_request_credit();
        assert!(upload.await.unwrap().success);
        peer.wait_for_requests(2).await;
        assert_eq!(peer.requests().len(), 2);
        assert!(legacy.requests().is_empty());
        drop(client);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn declared_over_64mib_is_local_413_and_preserves_custody() {
        let (temp, legacy, peer, session, client) =
            linked_client(200, json!({"status":"ok"})).await;
        let media = temp.path().join("oversize.webm");
        let file = std::fs::File::create(&media).unwrap();
        file.set_len((64 * 1024 * 1024 + 1) as u64).unwrap();
        drop(file);
        let result = client
            .upload_segment("20260101", "oversize", std::slice::from_ref(&media))
            .await;
        assert_eq!(result.status_code, Some(413));
        assert_eq!(result.error_type, Some(ErrorType::Client));
        assert!(media.exists());
        assert!(peer.requests().is_empty());
        assert!(legacy.requests().is_empty());
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn multipart_part_at_64mib_is_admitted_pre_request() {
        let temp = TempDir::new().unwrap();
        let media = temp.path().join("limit.webm");
        let file = std::fs::File::create(&media).unwrap();
        file.set_len(MAX_MULTIPART_PART_BYTES).unwrap();
        drop(file);
        assert!(
            build_multipart_form("20260101", "boundary", &[media], None, None)
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn encoded_body_within_128mib_is_admitted_pre_request() {
        let temp = TempDir::new().unwrap();
        let first = temp.path().join("first.webm");
        let second = temp.path().join("second.webm");
        for path in [&first, &second] {
            let file = std::fs::File::create(path).unwrap();
            file.set_len(MAX_MULTIPART_PART_BYTES - 4096).unwrap();
        }
        let (_, encoded_length) =
            build_multipart_form("20260101", "boundary", &[first, second], None, None)
                .await
                .unwrap();
        assert!(encoded_length <= MAX_SEGMENT_REQUEST_BODY_BYTES);
    }

    #[tokio::test]
    async fn multipart_overhead_crossing_128mib_is_local_413() {
        let (temp, legacy, peer, session, client) =
            linked_client(200, json!({"status":"ok"})).await;
        let media = temp.path().join("boundary.webm");
        let file = std::fs::File::create(&media).unwrap();
        file.set_len(MAX_MULTIPART_PART_BYTES).unwrap();
        drop(file);
        let second = temp.path().join("boundary-two.webm");
        let second_file = std::fs::File::create(&second).unwrap();
        second_file.set_len(MAX_MULTIPART_PART_BYTES).unwrap();
        drop(second_file);
        assert!(matches!(
            build_multipart_form(
                "20260101",
                "boundary",
                &[media.clone(), second.clone()],
                None,
                None,
            )
            .await,
            Err(MultipartBuildError::RequestTooLarge)
        ));
        let result = client
            .upload_segment("20260101", "boundary", &[media.clone(), second.clone()])
            .await;
        assert_eq!(result.status_code, Some(413));
        assert!(media.exists() && second.exists());
        assert!(peer.requests().is_empty());
        assert!(legacy.requests().is_empty());
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn concurrent_401_requests_record_auth_without_registration() {
        let peer = PrivateLinkPeer::start().await;
        let temp = TempDir::new().unwrap();
        let config = Config {
            stream: "desktop".into(),
            config_dir: temp.path().to_path_buf(),
            ..Config::default()
        };
        let session = start_private_link_session(temp.path(), peer.credential(), "desktop")
            .await
            .unwrap();
        let client = Arc::new(UploadClient::new(
            &config,
            session.capability(),
            Arc::new(MutableClock::new(0.0, 0.0)),
        ));
        let media = write_file(&temp, "capture.flac", b"audio");
        peer.enqueue_response(401, Vec::new());
        peer.enqueue_response(401, Vec::new());
        let listing = {
            let client = Arc::clone(&client);
            tokio::spawn(async move { client.fetch_day_custody("20260101").await })
        };
        let upload = {
            let client = Arc::clone(&client);
            tokio::spawn(async move { client.upload_segment("20260101", "120000", &[media]).await })
        };
        let (listing, upload) = tokio::join!(listing, upload);
        let listing = listing.unwrap();
        let upload = upload.unwrap();
        assert_eq!(listing.error_type, Some(ErrorType::Auth));
        assert_eq!(upload.error_type, Some(ErrorType::Auth));
        assert_eq!(
            peer.requests()
                .iter()
                .filter(|request| request.path == format!("{}/{}", "/app/devices", "register"))
                .count(),
            0
        );
        drop(client);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    // a burst is bounded by cooldown and the next 300-second window starts fresh.
    #[tokio::test]
    async fn upload_multipart_shape_headers_and_content_types() {
        let server = MockServer::new(vec![(200, json!({"status":"ok"}))]).await;
        let temp = TempDir::new().unwrap();
        let config = config(&server, &temp);
        let files = vec![
            write_file(&temp, "audio.flac", b"audio-content"),
            write_file(&temp, "screen.webm", b"video-content"),
            write_file(&temp, "notes.bin", b"binary-content"),
        ];
        assert!(
            client(&config, &server.url)
                .upload_segment("20260101", "120000_005", &files)
                .await
                .success
        );
        let request = &server.requests()[0];
        assert_eq!(request.method, "POST");
        assert_eq!(request.uri, "/app/devices/ingest");
        assert!(!request.headers.contains_key("authorization"));
        assert!(!request.headers.contains_key("x-solstone-observer"));
        assert_eq!(request.headers[OBSERVER_PROTOCOL_VERSION_HEADER], "3");
        let body = String::from_utf8_lossy(&request.body);
        for expected in [
            "name=\"envelope\"",
            "{\"day\":\"20260101\",\"segment\":\"120000_005\",\"files\":[{\"submitted\":\"audio.flac\"},{\"submitted\":\"screen.webm\"},{\"submitted\":\"notes.bin\"}]}",
            "name=\"files\"",
            "filename=\"audio.flac\"",
            "audio/flac",
            "audio-content",
            "filename=\"screen.webm\"",
            "video/webm",
            "video-content",
            "filename=\"notes.bin\"",
            "application/octet-stream",
            "binary-content",
        ] {
            assert!(body.contains(expected), "missing {expected:?} in {body}");
        }
        for forbidden in ["stream", "observer", "host", "platform"] {
            assert!(!body.contains(&format!("\"{forbidden}\":")));
        }
        assert_eq!(body.matches("name=\"files\"").count(), 3);
    }

    #[tokio::test]
    async fn upload_multipart_meta_capture_zone_shape() {
        use crate::segment::civil_time_in_zoneinfo;

        for (zone, instant, expected_offset) in [
            ("America/Denver", 1768503600_i64, -25200_i32),
            ("America/Denver", 1784138400_i64, -21600_i32),
            ("Asia/Kolkata", 1768458600_i64, 19800_i32),
        ] {
            let civil = civil_time_in_zoneinfo(zone, instant).unwrap();
            assert_eq!(civil.utc_offset_seconds, expected_offset);

            let date = jiff::civil::Date::strptime("%Y%m%d", &civil.day).unwrap();
            let time = jiff::civil::Time::strptime("%H%M%S", &civil.hms).unwrap();
            let wall_unix = jiff::tz::Offset::UTC
                .to_timestamp(date.to_datetime(time))
                .unwrap()
                .as_second();
            assert_eq!(wall_unix - i64::from(civil.utc_offset_seconds), instant);

            let server = MockServer::new(vec![(200, json!({"status":"ok"}))]).await;
            let temp = TempDir::new().unwrap();
            let config = config(&server, &temp);
            let media = write_file(&temp, "audio.flac", b"audio-bytes");

            let capture_zone = crate::recovery::CaptureZone {
                tz: Some(zone.to_string()),
                utc_offset_seconds: civil.utc_offset_seconds,
            };
            let seg_key = format!("{}_060", civil.hms);

            assert!(
                client(&config, &server.url)
                    .upload_segment_with_meta(&civil.day, &seg_key, &[media], Some(&capture_zone))
                    .await
                    .success
            );

            let request = &server.requests()[0];
            let body = String::from_utf8_lossy(&request.body);

            for forbidden in ["stream", "observer", "host", "platform"] {
                assert!(!body.contains(&format!("\"{forbidden}\":")));
            }
            assert!(!body.contains(":null"));

            let expected_meta = format!(
                "\"meta\":{{\"tz\":\"{zone}\",\"utc_offset_seconds\":{}}}",
                civil.utc_offset_seconds
            );
            assert!(
                body.contains(&expected_meta),
                "missing {expected_meta:?} in {body}"
            );
        }

        let server = MockServer::new(vec![(200, json!({"status":"ok"}))]).await;
        let temp = TempDir::new().unwrap();
        let config = config(&server, &temp);
        let media = write_file(&temp, "audio.flac", b"audio-bytes");
        let capture_zone_no_tz = crate::recovery::CaptureZone {
            tz: None,
            utc_offset_seconds: 19800,
        };
        assert!(
            client(&config, &server.url)
                .upload_segment_with_meta(
                    "20260115",
                    "120000_060",
                    &[media],
                    Some(&capture_zone_no_tz)
                )
                .await
                .success
        );
        let request = &server.requests()[0];
        let body = String::from_utf8_lossy(&request.body);
        assert!(body.contains("\"meta\":{\"utc_offset_seconds\":19800}"));
        assert!(!body.contains("\"tz\""));
        assert!(!body.contains(":null"));
    }

    // tests/test_upload.py::test_upload_segment_returns_stored_key
    #[tokio::test]
    async fn upload_segment_returns_stored_key() {
        for (body, key) in [
            (json!({"status":"ok", "segment":"120000_005"}), "120000_005"),
            (
                json!({"status":"collision", "segment":"120000_006"}),
                "120000_006",
            ),
            (
                json!({"status":"duplicate", "existing_segment":"115959_300"}),
                "115959_300",
            ),
        ] {
            let server = MockServer::new(vec![(200, body)]).await;
            let temp = TempDir::new().unwrap();
            let config = config(&server, &temp);
            let media = write_file(&temp, "audio.flac", b"audio");
            let result = client(&config, &server.url)
                .upload_segment("day", "segment", &[media])
                .await;
            assert!(result.success);
            assert_eq!(result.stored_key.as_deref(), Some(key));
        }
    }

    #[test]
    fn upload_statuses_keep_authoritative_and_informational_keys_distinct() {
        let collision = parse_upload_body(json!({
            "status": "collision",
            "segment": "server-key",
            "segment_original": "client-key",
        }));
        assert!(collision.success);
        assert_eq!(collision.stored_key.as_deref(), Some("server-key"));

        let failed = parse_upload_body(json!({"status": "failed"}));
        assert!(!failed.success);
        assert_eq!(failed.error_type, Some(ErrorType::Client));
        assert!(failed.stored_key.is_none());

        let unknown = parse_upload_body(json!({"status": "future"}));
        assert!(!unknown.success);
        assert_eq!(unknown.error_type, Some(ErrorType::Incompatible));
        assert!(unknown.stored_key.is_none());
    }

    #[test]
    fn listing_file_size_is_leniently_parsed_but_never_defaulted() {
        for value in [json!({}), json!({"size": -1}), json!({"size": 1.5})] {
            assert!(
                serde_json::from_value::<ListingFile>(value)
                    .unwrap()
                    .size
                    .is_none()
            );
        }
        assert_eq!(
            serde_json::from_value::<ListingFile>(json!({"size": 6}))
                .unwrap()
                .size,
            Some(6)
        );
    }

    async fn attempts_for(max_retries: i64) -> (usize, UploadResult) {
        let server = MockServer::new(vec![(500, json!({})), (500, json!({}))]).await;
        let temp = TempDir::new().unwrap();
        let mut config = config(&server, &temp);
        config.sync_max_retries = max_retries;
        config.sync_retry_delays = vec![0];
        let media = write_file(&temp, "audio.flac", b"audio");
        let result = client(&config, &server.url)
            .upload_segment("day", "segment", &[media])
            .await;
        (server.requests().len(), result)
    }

    // tests/test_upload.py::test_upload_bounds_immediate_attempts
    #[tokio::test]
    async fn upload_bounds_immediate_attempts() {
        let (attempts, result) = attempts_for(10).await;
        assert_eq!(attempts, 2);
        assert_eq!(result.error_type, Some(ErrorType::Transient));
    }

    // tests/test_upload.py::test_upload_low_cap_makes_single_attempt
    // tests/test_upload.py::test_upload_zero_retries_makes_single_attempt
    // tests/test_upload.py::test_upload_negative_retries_makes_single_attempt
    #[tokio::test]
    async fn upload_low_zero_and_negative_caps_make_one_attempt() {
        for cap in [1, 0, -1] {
            assert_eq!(attempts_for(cap).await.0, 1);
        }
    }

    // terminal client/protocol upload responses are not retried.
    #[tokio::test]
    async fn upload_terminal_statuses_make_one_request() {
        for (status, expected) in [
            (400, ErrorType::Client),
            (409, ErrorType::Client),
            (413, ErrorType::Client),
            (426, ErrorType::Incompatible),
        ] {
            let server = MockServer::new(vec![(status, json!({})), (200, json!({}))]).await;
            let temp = TempDir::new().unwrap();
            let mut config = config(&server, &temp);
            config.sync_max_retries = 10;
            config.sync_retry_delays = vec![0];
            let media = write_file(&temp, "audio.flac", b"audio");
            let result = client(&config, &server.url)
                .upload_segment("d", "s", &[media])
                .await;
            assert_eq!(result.error_type, Some(expected));
            assert_eq!(server.requests().len(), 1);
        }
    }

    // tests/test_upload.py::test_upload_interrupt_during_wait_returns_transient
    #[tokio::test]
    async fn upload_interrupt_before_wait_returns_transient() {
        let server = MockServer::new(vec![(500, json!({})), (200, json!({}))]).await;
        let temp = TempDir::new().unwrap();
        let mut config = config(&server, &temp);
        config.sync_max_retries = 10;
        let media = write_file(&temp, "audio.flac", b"audio");
        let client = client(&config, &server.url);
        client.request_stop();
        let result = tokio::time::timeout(
            Duration::from_millis(500),
            client.upload_segment("d", "s", &[media]),
        )
        .await
        .unwrap();
        assert_eq!(server.requests().len(), 1);
        assert_eq!(result.error_type, Some(ErrorType::Transient));
    }

    // pre-cancellation does not override the only attempt's own result
    #[tokio::test]
    async fn pre_cancelled_single_attempt_returns_attempt_error() {
        let server = MockServer::new(vec![(400, json!({}))]).await;
        let temp = TempDir::new().unwrap();
        let mut config = config(&server, &temp);
        config.sync_max_retries = 1;
        let media = write_file(&temp, "audio.flac", b"audio");
        let client = client(&config, &server.url);
        client.request_stop();
        let result = client.upload_segment("d", "s", &[media]).await;
        assert_eq!(result.error_type, Some(ErrorType::Client));
        assert_eq!(server.requests().len(), 1);
    }

    // retry rebuilds multipart streams and attempt two receives complete file bytes
    #[tokio::test]
    async fn retry_rebuilds_complete_multipart_body() {
        let server = MockServer::new(vec![(500, json!({})), (200, json!({"status":"ok"}))]).await;
        let temp = TempDir::new().unwrap();
        let mut config = config(&server, &temp);
        config.sync_retry_delays = vec![0];
        let media = write_file(&temp, "audio.flac", b"complete-on-retry");
        assert!(
            client(&config, &server.url)
                .upload_segment("d", "s", &[media])
                .await
                .success
        );
        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert!(
            requests[1]
                .body
                .windows(17)
                .any(|bytes| bytes == b"complete-on-retry")
        );
    }

    // malformed upload JSON is transient and retries
    #[tokio::test]
    async fn malformed_upload_json_retries_as_transient() {
        let server = MockServer::new_actions(vec![
            Action::Raw(200, "not-json"),
            Action::Response(200, json!({"status":"ok", "segment":"s"})),
        ])
        .await;
        let temp = TempDir::new().unwrap();
        let mut config = config(&server, &temp);
        config.sync_retry_delays = vec![0];
        let media = write_file(&temp, "audio.flac", b"audio");
        let result = client(&config, &server.url)
            .upload_segment("d", "s", &[media])
            .await;
        assert!(result.success);
        assert_eq!(server.requests().len(), 2);

        let terminal_server = MockServer::new_actions(vec![Action::Raw(200, "not-json")]).await;
        let terminal_temp = TempDir::new().unwrap();
        let mut terminal_config = self::config(&terminal_server, &terminal_temp);
        terminal_config.sync_max_retries = 1;
        let terminal_media = write_file(&terminal_temp, "audio.flac", b"audio");
        let terminal_result = client(&terminal_config, &terminal_server.url)
            .upload_segment("d", "s", &[terminal_media])
            .await;
        assert_eq!(terminal_result.error_type, Some(ErrorType::Transient));
    }

    // a client without a linked capability is classified Transient.
    #[tokio::test]
    async fn capability_less_upload_is_transient() {
        let temp = TempDir::new().unwrap();
        let config = Config {
            sync_max_retries: 1,
            ..Config::default()
        };
        let media = write_file(&temp, "audio.flac", b"audio");
        let result =
            capability_less_client_for_test(&config, Arc::new(MutableClock::new(0.0, 0.0)))
                .upload_segment("d", "s", &[media])
                .await;
        assert_eq!(result.error_type, Some(ErrorType::Transient));
    }

    #[tokio::test]
    async fn v3_custody_requires_segments_response() {
        let server = MockServer::new(vec![]).await;
        let temp = TempDir::new().unwrap();
        server.enqueue_day_custody(DayCustodyFixture::new(
            "20260101",
            vec![json!({"key":"new", "observed":true, "files":[{
                "name":"a.flac", "size":1, "status":"present", "sha256":"a"
            }]})],
        ));
        let result = client(&config(&server, &temp), &server.url)
            .fetch_day_custody("20260101")
            .await;
        assert!(result.day_present && result.proof_available);
        assert_eq!(result.items[0].key.as_deref(), Some("new"));
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].uri, "/app/devices/ingest/segments/20260101");
        assert_eq!(requests[0].headers[OBSERVER_PROTOCOL_VERSION_HEADER], "3");
        assert!(!requests[0].headers.contains_key("authorization"));
        assert!(!requests[0].headers.contains_key("x-solstone-observer"));
    }

    #[tokio::test]
    async fn v3_total_mismatch_is_reachable_but_unproven() {
        let server = MockServer::new(vec![]).await;
        let temp = TempDir::new().unwrap();
        server.enqueue_day_custody(
            DayCustodyFixture::new("20260101", vec![json!({"key":"a"})]).with_segments_total(2),
        );
        let result = client(&config(&server, &temp), &server.url)
            .fetch_day_custody("20260101")
            .await;
        assert!(result.day_present);
        assert!(!result.proof_available);
        assert_eq!(result.error_type, Some(ErrorType::Incompatible));
    }

    #[test]
    fn v3_listing_accepts_current_journal_items_without_observed() {
        let sha256 = "a".repeat(64);
        let parsed = parse_segments_envelope(
            json!({"protocol_version":3,"total":1,"items":[{
                "key":"120000_60","files":[{
                    "name":"screen.webm","size":4,"sha256":sha256,"status":"present"
                }]
            }]}),
            200,
        );
        assert!(parsed.proof_available);
        assert_eq!(parsed.error_type, None);
        let file = &parsed.items[0].files.as_ref().unwrap()[0];
        assert_eq!(file.sha256.as_deref(), Some(sha256.as_str()));
        assert_eq!(file.size, Some(4));
        assert_eq!(file.status.as_deref(), Some("present"));
    }

    #[test]
    fn v3_listing_rejects_duplicate_keys() {
        let entry = json!({
            "key":"alias","observed":true,"files":[{"name":"x","size":1,"sha256":"hash","status":"present"}],
            "stream":"archon","segment":"original"
        });
        let parsed = parse_segments_envelope(
            json!({"protocol_version":3,"total":2,"items":[entry.clone(), entry]}),
            200,
        );
        assert!(!parsed.proof_available);
        assert_eq!(parsed.error_type, Some(ErrorType::Incompatible));
    }

    #[test]
    fn v3_listing_rejects_malformed_physical_coordinates() {
        for item in [
            vec![json!({"key":"alias","observed":true,"files":[],"stream":"archon"})],
            vec![json!({"key":"alias","observed":true,"files":[],"segment":"original"})],
            vec![
                json!({"key":"alias","observed":true,"files":[],"stream":"","segment":"original"}),
            ],
            vec![json!({"key":"alias","observed":true,"files":[],"stream":"archon","segment":""})],
            vec![json!({"key":"alias","observed":true,"files":[],"stream":"","segment":""})],
        ] {
            let parsed =
                parse_segments_envelope(json!({"protocol_version":3,"total":1,"items":item}), 200);
            assert!(!parsed.proof_available);
            assert_eq!(parsed.error_type, Some(ErrorType::Incompatible));
        }
    }

    #[test]
    fn pinned_collision_fixtures_keep_every_physical_entry_and_refuse_duplicate_keys() {
        let document: Value = serde_json::from_str(include_str!(
            "../../../vendor/observer-client-contract/fixtures/wire-behavior.json"
        ))
        .unwrap();
        let fixture = |id: &str| {
            document["fixtures"]
                .as_array()
                .unwrap()
                .iter()
                .find(|fixture| fixture["id"] == id)
                .unwrap()
                .clone()
        };

        let distinct =
            fixture("declared.client.ingestSegments.collision.same_basename_distinct_streams");
        let parsed = parse_segments_envelope(distinct["payload"].clone(), 200);
        assert!(parsed.proof_available);
        let selected: Vec<Value> = parsed
            .items
            .iter()
            .map(|item| json!({"key":item.key,"segment":item.segment,"stream":item.stream}))
            .collect();
        assert_eq!(
            Value::from(selected),
            distinct["consumer_decision"]["selected"]
        );

        let duplicate =
            fixture("declared.client.ingestSegments.collision.duplicate_wire_key_refused");
        assert_eq!(duplicate["consumer_decision"]["accepted"], false);
        let parsed = parse_segments_envelope(duplicate["payload"].clone(), 200);
        assert!(!parsed.proof_available);
        assert!(parsed.items.is_empty());
        assert_eq!(parsed.error_type, Some(ErrorType::Incompatible));
    }

    #[test]
    fn v3_listing_requires_complete_typed_file_entries_and_exact_total() {
        for file in [
            json!({"name":"x","size":1,"status":"present"}),
            json!({"name":"x","size":-1,"sha256":"hash","status":"present"}),
            json!({"name":"x","size":1,"sha256":"hash","status":"unknown"}),
        ] {
            let parsed = parse_segments_envelope(
                json!({"protocol_version":3,"total":1,"items":[{"key":"k","observed":true,"files":[file]}]}),
                200,
            );
            assert!(!parsed.proof_available);
        }
        let unknown_additive_field = parse_segments_envelope(
            json!({"protocol_version":3,"total":1,"items":[{
                "key":"alias","observed":true,"files":[{"name":"x","size":1,"sha256":"hash","status":"present","future_file":true}],
                "stream":"archon","segment":"original","future_item":true
            }],"future_envelope":true}),
            200,
        );
        assert!(unknown_additive_field.proof_available);
        assert_eq!(
            unknown_additive_field.items[0].stream.as_deref(),
            Some("archon")
        );
        let wrong_total = parse_segments_envelope(
            json!({"protocol_version":3,"total":0,"items":[{"key":"k","observed":true,"files":[]}]}),
            200,
        );
        assert!(!wrong_total.proof_available);
    }

    #[tokio::test]
    async fn v3_wrong_segments_protocol_and_malformed_legs_are_incompatible() {
        let protocol = fetch_custody_fixture(
            DayCustodyFixture::new("20260101", Vec::new()).with_segments_protocol_version(2),
        )
        .await;
        assert_eq!(protocol.error_type, Some(ErrorType::Incompatible));

        let malformed = fetch_custody_fixture(
            DayCustodyFixture::new("20260101", Vec::new()).with_malformed(b"not-json"),
        )
        .await;
        assert_eq!(malformed.error_type, Some(ErrorType::Incompatible));
    }

    #[tokio::test]
    async fn v2_shaped_segments_body_is_incompatible_without_a_legacy_request() {
        let server = MockServer::new(vec![]).await;
        let temp = TempDir::new().unwrap();
        server.enqueue_day_custody(
            DayCustodyFixture::new("20260101", Vec::new()).with_malformed(br#"[]"#),
        );
        let result = client(&config(&server, &temp), &server.url)
            .fetch_day_custody("20260101")
            .await;
        assert_eq!(result.error_type, Some(ErrorType::Incompatible));
        assert_eq!(
            server
                .requests()
                .iter()
                .map(|request| request.uri.as_str())
                .collect::<Vec<_>>(),
            vec!["/app/devices/ingest/segments/20260101"]
        );
    }

    // all missing files are a local client failure and issue no request.
    #[tokio::test]
    async fn all_missing_files_make_no_request() {
        let server = MockServer::new(vec![]).await;
        let temp = TempDir::new().unwrap();
        let result = client(&config(&server, &temp), &server.url)
            .upload_segment("d", "s", &[temp.path().join("missing")])
            .await;
        assert_eq!(result.error_type, Some(ErrorType::Client));
        assert!(!result.success);
        assert!(server.requests().is_empty());
    }

    // A paired keyless capability can use the v3 mTLS ingest route.
    #[tokio::test]
    async fn paired_keyless_upload_uses_v3_route() {
        let peer = PrivateLinkPeer::start().await;
        peer.enqueue_response(200, json!({"status":"ok", "segment":"s"}).to_string());
        let temp = TempDir::new().unwrap();
        let config = Config {
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let session = start_private_link_session(&config.config_dir, peer.credential(), "desktop")
            .await
            .unwrap();
        let client = UploadClient::new(
            &config,
            session.capability(),
            Arc::new(MutableClock::new(0.0, 0.0)),
        );
        let media = write_file(&temp, "a.flac", b"a");
        let result = client.upload_segment("d", "s", &[media]).await;
        assert!(result.success);
        peer.wait_for_requests(1).await;
        let request = &peer.requests()[0];
        assert_eq!(request.path, "/app/devices/ingest");
        assert_eq!(
            peer_header(request, OBSERVER_PROTOCOL_VERSION_HEADER),
            Some("3")
        );
        assert_eq!(peer_header(request, "authorization"), None);
        assert_eq!(peer_header(request, "x-solstone-observer"), None);
        drop(client);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    // pure classification covers protocol statuses and timeout-shaped missing statuses
    #[test]
    fn error_classification() {
        assert_eq!(
            UploadClient::classify_error(Some(401), false),
            ErrorType::Auth
        );
        assert_eq!(
            UploadClient::classify_error(Some(404), false),
            ErrorType::Incompatible
        );
        assert_eq!(
            UploadClient::classify_error(Some(400), false),
            ErrorType::Client
        );
        assert_eq!(
            UploadClient::classify_error(Some(500), false),
            ErrorType::Transient
        );
        assert_eq!(
            UploadClient::classify_error(None, true),
            ErrorType::Transient
        );
        assert_eq!(
            UploadClient::classify_error(None, false),
            ErrorType::Transient
        );
    }

    // UploadResult preserves an HTTP status and uses None without a response.
    #[tokio::test]
    async fn upload_result_status_matches_terminal_attempt() {
        for status in [401, 403] {
            let server = MockServer::new(vec![(status, json!({}))]).await;
            let temp = TempDir::new().unwrap();
            let media = write_file(&temp, "a.flac", b"a");
            let result = client(&config(&server, &temp), &server.url)
                .upload_segment("d", "s", &[media])
                .await;
            assert_eq!(result.error_type, Some(ErrorType::Auth));
            assert_eq!(result.status_code, Some(status));
        }

        let temp = TempDir::new().unwrap();
        let transport_config = Config {
            sync_max_retries: 1,
            ..Config::default()
        };
        let media = write_file(&temp, "a.flac", b"a");
        let result = capability_less_client_for_test(
            &transport_config,
            Arc::new(MutableClock::new(0.0, 0.0)),
        )
        .upload_segment("d", "s", &[media])
        .await;
        assert_eq!(result.error_type, Some(ErrorType::Transient));
        assert_eq!(result.status_code, None);
    }

    // empty retry delays use the complete local fallback
    #[tokio::test]
    async fn empty_retry_delays_use_full_fallback() {
        let server = MockServer::new(vec![]).await;
        let temp = TempDir::new().unwrap();
        let mut config = config(&server, &temp);
        config.sync_retry_delays.clear();
        let client = client(&config, &server.url);
        assert_eq!(client.inner.retry_delays, vec![5, 30, 120, 300]);
    }

    // cancellation raised during backoff interrupts the active wait
    #[tokio::test]
    async fn cancellation_during_backoff_interrupts_wait() {
        let server = MockServer::new(vec![(500, json!({})), (200, json!({}))]).await;
        let temp = TempDir::new().unwrap();
        let mut config = config(&server, &temp);
        config.sync_retry_delays = vec![30];
        let media = write_file(&temp, "a.flac", b"a");
        let client = Arc::new(client(&config, &server.url));
        let worker = {
            let client = Arc::clone(&client);
            tokio::spawn(async move { client.upload_segment("d", "s", &[media]).await })
        };
        wait_for_requests(&server, 1).await;
        client.request_stop();
        let result = tokio::time::timeout(Duration::from_secs(1), worker)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(result.error_type, Some(ErrorType::Transient));
        assert_eq!(server.requests().len(), 1);
    }

    async fn assert_403_latches(path: &str) {
        let default_trap = OpportunisticDefaultListenerTrap::bind();
        let (temp, legacy, peer, session, client) = linked_client(403, json!({})).await;
        match path {
            "upload" => {
                let media = write_file(&temp, "a.flac", b"a");
                assert!(!client.upload_segment("d", "s", &[media]).await.success);
                assert!(client.is_revoked());
            }
            "listing" => {
                assert!(
                    client
                        .fetch_day_custody("20260101")
                        .await
                        .error_type
                        .is_some()
                );
                assert!(client.is_revoked());
            }
            _ => unreachable!(),
        }
        assert!(legacy.requests().is_empty());
        default_trap.assert_zero_connections();
        assert_eq!(peer.requests().len(), 1);
        drop(client);
        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn ingest_403_latches_revocation() {
        assert_403_latches("upload").await;
    }
    // upload 403 latches revoked
    #[tokio::test]
    async fn upload_403_latches_revoked() {
        assert_403_latches("upload").await;
    }

    #[test]
    fn captured_associations_are_scoped_to_client_installation() {
        let config = Config::default();
        let clock = Arc::new(MutableClock::new(0.0, 0.0));
        let first = UploadClient::new(&config, None::<PrivateLinkCapability>, clock.clone());
        let second = UploadClient::new(&config, None::<PrivateLinkCapability>, clock);
        let captured = first.capture_association();
        assert!(first.association_is_current(&captured));
        assert!(!second.association_is_current(&captured));
        first.prepare_new_owner();
        assert!(!first.association_is_current(&captured));
    }

    async fn assert_stale_forbidden_preserves_replacement(listing: bool) {
        let old_temp = TempDir::new().unwrap();
        let old_config = Config {
            config_dir: old_temp.path().join("config"),
            ..Config::default()
        };
        let old_peer = PrivateLinkPeer::start().await;
        let old_session =
            start_private_link_session(&old_config.config_dir, old_peer.credential(), "old-owner")
                .await
                .unwrap();
        let client = Arc::new(UploadClient::new(
            &old_config,
            old_session.capability(),
            Arc::new(MutableClock::new(0.0, 0.0)),
        ));
        let gate = Arc::new(tokio::sync::Notify::new());
        old_peer.enqueue_gated_response(403, br#"{}"#.to_vec(), Arc::clone(&gate));
        let media = write_file(&old_temp, "audio.flac", b"audio");
        let attempt = {
            let client = Arc::clone(&client);
            tokio::spawn(async move {
                if listing {
                    let result = client.fetch_day_custody("20261017").await;
                    assert!(!result.proof_available);
                    assert_eq!(result.error_type, Some(ErrorType::Transient));
                    None
                } else {
                    Some(client.upload_segment("d", "s", &[media]).await)
                }
            })
        };
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if old_peer.requests().iter().any(|request| {
                    request.path
                        == if listing {
                            "/app/devices/ingest/segments/20261017"
                        } else {
                            "/app/devices/ingest"
                        }
                }) {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();

        let new_temp = TempDir::new().unwrap();
        let new_config = Config {
            config_dir: new_temp.path().join("config"),
            ..Config::default()
        };
        let new_peer = PrivateLinkPeer::start().await;
        let new_session =
            start_private_link_session(&new_config.config_dir, new_peer.credential(), "new-owner")
                .await
                .unwrap();
        client.install_capability(new_session.capability());
        gate.notify_one();

        let result = attempt.await.unwrap();
        if let Some(ref result) = result {
            assert!(result.stale_capability);
        }
        assert!(!client.is_revoked());
        assert!(
            !new_session
                .capability()
                .facts()
                .snapshot()
                .terminal_revocation
        );
        if let Some(result) = result {
            assert_eq!(
                result.captured_pairing_id.as_deref(),
                Some(old_session.capability().writer().pairing_id())
            );
        }
        old_session.shutdown().await.unwrap();
        new_session.shutdown().await.unwrap();
        old_peer.shutdown().await;
        new_peer.shutdown().await;
    }
    #[tokio::test]
    async fn stale_forbidden_completion_does_not_revoke_replacement_capability() {
        assert_stale_forbidden_preserves_replacement(false).await;
    }

    #[tokio::test]
    #[ignore = "loopback transport integration; run explicitly"]
    async fn stale_forbidden_custody_read_does_not_revoke_replacement_capability() {
        assert_stale_forbidden_preserves_replacement(true).await;
    }

    // listing 403 latches revoked
    #[tokio::test]
    async fn listing_403_latches_revoked() {
        assert_403_latches("listing").await;
    }
    // Protocol: SPL session § 7. Falsified by treating the bridge's local 502 as an outage
    // after it stopped for access denied: the device never reaches "pair again".
    #[tokio::test]
    async fn only_an_access_denied_handshake_latches_revocation() {
        for (alert, revoked) in [(49, true), (46, false), (48, false)] {
            let legacy = MockServer::new(vec![]).await;
            let peer = PrivateLinkPeer::start().await;
            peer.refuse_handshakes_with_alert(alert);
            let temp = TempDir::new().unwrap();
            let config = Config {
                stream: "host-a".into(),
                ..config(&legacy, &temp)
            };
            let session =
                start_private_link_session(&config.config_dir, peer.credential(), "host-a")
                    .await
                    .unwrap();
            let client = UploadClient::new(
                &config,
                session.capability(),
                Arc::new(MutableClock::new(0.0, 0.0)),
            );
            let error = client.fetch_day_custody("20260101").await.error_type;
            let expected = if revoked {
                ErrorType::Auth
            } else {
                ErrorType::Transient
            };
            assert_eq!(error, Some(expected), "alert {alert}");
            assert_eq!(client.is_revoked(), revoked, "alert {alert}");
            assert!(legacy.requests().is_empty());
            drop(client);
            session.shutdown().await.unwrap();
            peer.shutdown().await;
        }
    }

    #[tokio::test]
    async fn carrier_failure_does_not_latch_revocation() {
        let default_trap = OpportunisticDefaultListenerTrap::bind();
        let legacy = MockServer::new(vec![]).await;
        let peer = PrivateLinkPeer::start().await;
        let temp = TempDir::new().unwrap();
        let config = Config {
            stream: "host-a".into(),
            ..config(&legacy, &temp)
        };
        let session = start_private_link_session(&config.config_dir, peer.credential(), "host-a")
            .await
            .unwrap();
        let client = UploadClient::new(
            &config,
            session.capability(),
            Arc::new(MutableClock::new(0.0, 0.0)),
        );
        peer.shutdown().await;
        assert!(
            client
                .fetch_day_custody("20260101")
                .await
                .error_type
                .is_some()
        );
        assert!(!client.is_revoked());
        assert!(legacy.requests().is_empty());
        default_trap.assert_zero_connections();
        drop(client);
        session.shutdown().await.unwrap();
    }

    // Revoked upload and listing preflight make zero requests.
    #[tokio::test]
    async fn revoked_preflight_makes_zero_requests() {
        let server = MockServer::new(vec![(403, json!({}))]).await;
        let temp = TempDir::new().unwrap();
        let config = config(&server, &temp);
        let client = client(&config, &server.url);
        let media = write_file(&temp, "a.flac", b"a");
        assert_eq!(
            client.upload_segment("d", "s", &[media]).await.error_type,
            Some(ErrorType::Auth)
        );
        assert!(client.is_revoked());
        let before = server.requests().len();
        let media = write_file(&temp, "b.flac", b"b");
        assert_eq!(
            client.upload_segment("d", "s", &[media]).await.error_type,
            Some(ErrorType::Auth)
        );
        assert_eq!(
            client.fetch_day_custody("d").await.error_type,
            Some(ErrorType::Auth)
        );
        assert_eq!(server.requests().len(), before);
    }

    #[test]
    fn folder_stage_matches_protocol_v3_wire_contract() {
        use crate::folders::{
            ActivityVerb, DeliveryMode, FileKind, FolderKinds, PlatformMetadata, SegmentDelivery,
            engine::{PendingEvent, StagedContentFile},
        };
        use solstone_vault::Window;

        let tmp = TempDir::new().unwrap();
        let stage = tmp.path().join("stage");
        std::fs::create_dir_all(&stage).unwrap();
        std::fs::create_dir(tmp.path().join("notes")).unwrap();
        std::fs::write(tmp.path().join("notes/plan.md"), "# plan\nhello").unwrap();
        std::fs::create_dir(tmp.path().join("shots")).unwrap();
        let disk_png = tmp.path().join("shots/folder_reserved_name.png");
        std::fs::write(&disk_png, b"\x89PNG\r\n\x1a\nfake").unwrap();

        let window = Window {
            day: "20261127".into(),
            segment: "140500_300".into(),
        };
        // 2026-11-27T14:06:10-07:00 == 2026-11-27T21:06:10Z
        let t_ms: i64 = 1_795_727_170_000;
        let offset_s: i32 = -7 * 3600;
        let delivery = SegmentDelivery {
            folder_id: "desktop-b2c3d4e5".into(),
            folder_name: "Desktop".into(),
            folder_root: tmp.path().to_path_buf(),
            facet: Some("work".into()),
            kinds: FolderKinds::default(),
            window: window.clone(),
            events: vec![
                PendingEvent {
                    id: "ev1".into(),
                    rel_path: "notes/plan.md".into(),
                    previous_path: None,
                    verb: ActivityVerb::Added,
                    kind: FileKind::Note,
                    delivery: DeliveryMode::Content,
                    event_ms: t_ms,
                    observed_ms: t_ms + 2_000,
                    offset_s,
                    window: window.clone(),
                    window_end_ms: t_ms + 230_000,
                    metadata: PlatformMetadata {
                        size_bytes: 12,
                        modified_ms: t_ms,
                        created_ms: Some(t_ms - 1_000),
                        extension: Some("md".into()),
                        mime: Some("text/markdown".into()),
                        origin_url: None,
                        referrer_url: None,
                        origin_domain: None,
                    },
                    content_hash: None,
                    note_payload: Some("# plan\nhello".into()),
                    note_is_diff: false,
                    is_revision: false,
                    backfill: false,
                    retry_at_ms: None,
                    tries: 0,
                    staged_file: None,
                    from_mount_read: false,
                },
                PendingEvent {
                    id: "ev2".into(),
                    rel_path: "shots/folder_reserved_name.png".into(),
                    previous_path: None,
                    verb: ActivityVerb::Added,
                    kind: FileKind::Screenshot,
                    delivery: DeliveryMode::Content,
                    event_ms: t_ms + 5_000,
                    observed_ms: t_ms + 6_000,
                    offset_s,
                    window: window.clone(),
                    window_end_ms: t_ms + 230_000,
                    metadata: PlatformMetadata {
                        size_bytes: 12,
                        modified_ms: t_ms + 5_000,
                        created_ms: None,
                        extension: Some("png".into()),
                        mime: Some("image/png".into()),
                        origin_url: Some("https://releases.example/shot.png".into()),
                        referrer_url: Some("https://releases.example/page".into()),
                        origin_domain: Some("releases.example".into()),
                    },
                    content_hash: None,
                    note_payload: None,
                    note_is_diff: false,
                    is_revision: false,
                    backfill: false,
                    retry_at_ms: None,
                    tries: 0,
                    staged_file: None,
                    from_mount_read: false,
                },
                PendingEvent {
                    id: "ev3".into(),
                    rel_path: "archive/new.pdf".into(),
                    previous_path: Some("archive/old.pdf".into()),
                    verb: ActivityVerb::Renamed,
                    kind: FileKind::Document,
                    delivery: DeliveryMode::MetadataOnly,
                    event_ms: t_ms + 10_000,
                    observed_ms: t_ms + 11_000,
                    offset_s,
                    window,
                    window_end_ms: t_ms + 230_000,
                    metadata: PlatformMetadata {
                        size_bytes: 512,
                        modified_ms: t_ms + 10_000,
                        created_ms: None,
                        extension: Some("pdf".into()),
                        mime: Some("application/pdf".into()),
                        origin_url: None,
                        referrer_url: None,
                        origin_domain: None,
                    },
                    content_hash: None,
                    note_payload: None,
                    note_is_diff: false,
                    is_revision: false,
                    backfill: false,
                    retry_at_ms: None,
                    tries: 0,
                    staged_file: None,
                    from_mount_read: false,
                },
            ],
            content_files: vec![
                StagedContentFile {
                    event_id: "ev1".into(),
                    rel_path: "notes/plan.md".into(),
                    kind: FileKind::Note,
                    content_hash: None,
                    note_payload: Some("# plan\nhello".into()),
                    note_is_diff: false,
                    is_revision: false,
                    needs_image_convert: false,
                    staged_path: None,
                },
                StagedContentFile {
                    event_id: "ev2".into(),
                    rel_path: "shots/folder_reserved_name.png".into(),
                    kind: FileKind::Screenshot,
                    content_hash: None,
                    note_payload: None,
                    note_is_diff: false,
                    is_revision: false,
                    needs_image_convert: false,
                    staged_path: None,
                },
            ],
        };

        let files = stage_folder_segment(&delivery, &stage).unwrap();
        assert_eq!(files.len(), 3);
        let jsonl_name = files[0].file_name().unwrap().to_str().unwrap();
        assert!(jsonl_name.starts_with("folder_"));
        assert!(jsonl_name.ends_with(".jsonl"));
        let jsonl_bytes = std::fs::read(&files[0]).unwrap();
        assert!(jsonl_bytes.ends_with(b"\n"));
        assert_eq!(
            jsonl_name,
            format!(
                "folder_{}.jsonl",
                solstone_folder_sync::files::sha256_hex(&jsonl_bytes)
            )
        );
        // Companion parts use safe `c_01.*`, `c_02.*` simple names (never reserved prefixes).
        assert_eq!(files[1].file_name().unwrap().to_str().unwrap(), "c_01.md");
        assert_eq!(files[2].file_name().unwrap().to_str().unwrap(), "c_02.png");

        let lines: Vec<Value> = std::str::from_utf8(&jsonl_bytes)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 3);

        // Line 1: note content
        assert_eq!(lines[0]["v"], 1);
        assert_eq!(lines[0]["event"], "added");
        assert_eq!(lines[0]["path"], "notes/plan.md");
        assert!(lines[0].get("previous_path").is_none());
        assert_eq!(lines[0]["part"], "c_01.md");
        assert_eq!(lines[0]["kind_hint"], "notes");
        assert_eq!(
            lines[0]["content_hash"],
            solstone_folder_sync::files::sha256_hex(b"# plan\nhello")
        );

        // Line 2: screenshot with xattr origin metadata
        assert_eq!(lines[1]["part"], "c_02.png");
        assert_eq!(lines[1]["kind_hint"], "screenshots");
        assert_eq!(
            lines[1]["platform"]["origin_url"],
            "https://releases.example/shot.png"
        );
        assert_eq!(
            lines[1]["platform"]["xattrs"]["user.xdg.origin.url"],
            "https://releases.example/shot.png"
        );

        // Line 3: renamed (previous_path required, part null, no content_hash)
        assert_eq!(lines[2]["event"], "renamed");
        assert_eq!(lines[2]["previous_path"], "archive/old.pdf");
        assert!(lines[2]["part"].is_null());
        assert!(lines[2].get("content_hash").is_none());

        // Meta envelope serialization matches protocol v3 schema.
        let meta = FolderEnvelopeMeta {
            v: 1,
            id: delivery.folder_id.clone(),
            name: delivery.folder_name.clone(),
            facet: delivery.facet.clone(),
            kinds: delivery.kinds.enabled_names(),
        };
        let env_meta = serde_json::to_value(EnvelopeMeta::Folder { folder: &meta }).unwrap();
        assert_eq!(env_meta["folder"]["v"], 1);
        assert_eq!(env_meta["folder"]["id"], "desktop-b2c3d4e5");
        assert_eq!(env_meta["folder"]["name"], "Desktop");
        assert_eq!(env_meta["folder"]["facet"], "work");
        assert_eq!(
            env_meta["folder"]["kinds"],
            json!([
                "notes",
                "documents",
                "transcripts",
                "screenshots",
                "photos",
                "other"
            ])
        );
    }

    #[test]
    fn stage_folder_segment_uses_staged_path_for_mount_read_without_rereading_source() {
        use crate::folders::engine::{PendingEvent, SegmentDelivery, StagedContentFile};
        use crate::folders::{ActivityVerb, DeliveryMode, FileKind, FolderKinds, PlatformMetadata};

        let tmp = TempDir::new().unwrap();
        let mount_root = tmp.path().join("mount");
        let staged_copy = tmp.path().join("staged_doc.pdf");
        let stage = tmp.path().join("stage");
        std::fs::create_dir_all(&mount_root).unwrap();
        std::fs::create_dir_all(&stage).unwrap();

        let payload = b"%PDF-1.4 read once from remote mount";
        std::fs::write(&staged_copy, payload).unwrap();
        let expected_hash = solstone_folder_sync::files::sha256_hex(payload);

        // Deliberately do NOT create `mount_root/doc.pdf` so any attempt to read
        // from `folder_root` instead of `staged_path` would fail immediately.
        let t_ms = 1_795_689_670_000i64;
        let window = solstone_vault::Stamp::new(t_ms, 0).window();
        let delivery = SegmentDelivery {
            folder_id: "cloud-12345678".into(),
            folder_name: "Cloud".into(),
            folder_root: mount_root,
            facet: None,
            kinds: FolderKinds::default(),
            window: window.clone(),
            events: vec![PendingEvent {
                id: "ev-mount".into(),
                rel_path: "doc.pdf".into(),
                previous_path: None,
                verb: ActivityVerb::Added,
                kind: FileKind::Document,
                delivery: DeliveryMode::Content,
                event_ms: t_ms,
                observed_ms: t_ms + 1_000,
                offset_s: 0,
                window,
                window_end_ms: t_ms + 230_000,
                metadata: PlatformMetadata {
                    size_bytes: payload.len() as u64,
                    modified_ms: t_ms,
                    created_ms: None,
                    extension: Some("pdf".into()),
                    mime: Some("application/pdf".into()),
                    origin_url: None,
                    referrer_url: None,
                    origin_domain: None,
                },
                content_hash: Some(expected_hash.clone()),
                note_payload: None,
                note_is_diff: false,
                is_revision: false,
                backfill: false,
                retry_at_ms: None,
                tries: 0,
                staged_file: Some("staged_doc.pdf".into()),
                from_mount_read: true,
            }],
            content_files: vec![StagedContentFile {
                event_id: "ev-mount".into(),
                rel_path: "doc.pdf".into(),
                kind: FileKind::Document,
                content_hash: Some(expected_hash.clone()),
                note_payload: None,
                note_is_diff: false,
                is_revision: false,
                needs_image_convert: false,
                staged_path: Some(staged_copy),
            }],
        };

        let files = stage_folder_segment(&delivery, &stage).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(std::fs::read(&files[1]).unwrap(), payload);
        let jsonl: Value = serde_json::from_str(
            std::str::from_utf8(&std::fs::read(&files[0]).unwrap())
                .unwrap()
                .trim(),
        )
        .unwrap();
        assert_eq!(jsonl["part"], "c_01.pdf");
        assert_eq!(jsonl["content_hash"], expected_hash);
    }

    #[tokio::test]
    async fn record_terminal_revocation_fences_outcomes_generations_epochs_and_clients() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().to_path_buf(),
            config_dir: temp.path().join("config"),
            stream: "desktop".to_owned(),
            ..Config::default()
        };
        config.ensure_dirs().unwrap();
        let peer = PrivateLinkPeer::start().await;
        let session = start_private_link_session(&config.config_dir, peer.credential(), "desktop")
            .await
            .unwrap();
        let cap = session.capability();
        let clock = Arc::new(MutableClock::new(0.0, 0.0));

        // (c) Reject non-Forbidden outcomes without mutation, including LocalRejected/Success 403.
        let client = UploadClient::new(&config, cap.clone(), clock.clone());
        let captured = client.capture_association();
        for outcome in [
            LinkOutcome::LocalRejected {
                status: hyper::StatusCode::FORBIDDEN,
            },
            LinkOutcome::Success {
                status: hyper::StatusCode::FORBIDDEN,
                body: Vec::new(),
            },
            LinkOutcome::TransportUnavailable,
        ] {
            assert!(!client.record_terminal_revocation(&captured, &outcome));
            assert!(!client.is_revoked());
            assert!(!cap.facts().is_terminally_revoked());
        }

        // (f) Cross-client CapturedAssociation holding the same capability is refused.
        let other_client = UploadClient::new(&config, cap.clone(), clock.clone());
        let other_captured = other_client.capture_association();
        assert!(!client.record_terminal_revocation(&other_captured, &LinkOutcome::Forbidden));
        assert!(!client.is_revoked());
        assert!(!other_client.is_revoked());
        assert!(!cap.facts().is_terminally_revoked());

        // (d) Isolated installation_generation mismatch (re-installing same capability).
        let stale_gen = client.capture_association();
        client.install_capability(cap.clone());
        assert!(!client.record_terminal_revocation(&stale_gen, &LinkOutcome::Forbidden));
        assert!(!client.is_revoked());
        assert!(!cap.facts().is_terminally_revoked());

        // (e) Isolated association_epoch mismatch on the installed capability.
        let stale_epoch = client.capture_association();
        cap.facts().begin_owner_generation();
        assert!(!client.record_terminal_revocation(&stale_epoch, &LinkOutcome::Forbidden));
        assert!(!client.is_revoked());
        assert!(!cap.facts().is_terminally_revoked());

        // (a) Positive twin: matching association wakes enabled revocation_notified() and latches.
        let current = client.capture_association();
        let facts = cap.facts();
        let notified = facts.revocation_notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        assert!(client.record_terminal_revocation(&current, &LinkOutcome::Forbidden));
        assert!(client.is_revoked());
        assert!(facts.is_terminally_revoked());
        tokio::time::timeout(Duration::from_secs(1), notified)
            .await
            .expect("revocation_notified should wake on initial terminal revocation");

        // (b) Repeat call in the same epoch returns true idempotently without spurious wake.
        let repeat_notified = facts.revocation_notified();
        tokio::pin!(repeat_notified);
        repeat_notified.as_mut().enable();
        assert!(client.record_terminal_revocation(&current, &LinkOutcome::Forbidden));
        assert!(client.is_revoked());
        assert!(facts.is_terminally_revoked());
        assert!(
            tokio::time::timeout(Duration::from_millis(50), repeat_notified)
                .await
                .is_err(),
            "repeat revocation in same epoch must not re-wake revocation_notified"
        );

        session.shutdown().await.unwrap();
        peer.shutdown().await;
    }

    #[test]
    fn parse_upload_body_handles_valid_and_malformed_metadata_ack_without_failing_200() {
        let valid = json!({
            "status": "ok",
            "segment": "120000_300",
            "metadata_ack": {
                "ack_kind": "metadata_activity",
                "collection": { "kind": "folder", "device_cid": "dev-1", "folder_id": "photos" },
                "segment": { "day": "20260715", "stream": "folder", "segment": "120000_300" },
                "events_accepted": 2,
                "pending_pixels_remaining": 1,
                "releases_pending_pixels": false
            }
        });
        let ok = parse_upload_body(valid);
        assert!(ok.success);
        let ack = ok.metadata_ack.expect("valid metadata_ack parsed");
        assert!(!ack.releases_pending_pixels);
        assert_eq!(ack.events_accepted, 2);

        // A server bug claiming releases_pending_pixels=true must be ignored
        // rather than failing an already-accepted 200 folder segment.
        let malformed = json!({
            "status": "ok",
            "segment": "120000_300",
            "metadata_ack": {
                "ack_kind": "metadata_activity",
                "collection": { "kind": "folder", "device_cid": "dev-1", "folder_id": "photos" },
                "segment": { "day": "20260715", "stream": "folder", "segment": "120000_300" },
                "events_accepted": 2,
                "pending_pixels_remaining": 0,
                "releases_pending_pixels": true
            }
        });
        let still_ok = parse_upload_body(malformed);
        assert!(still_ok.success);
        assert!(still_ok.metadata_ack.is_none());
    }

    #[test]
    fn classify_photo_upload_response_enforces_strict_receipt_and_conflict_rules() {
        use solstone_folder_sync::photo_contract::{
            META_PHOTO_VERSION, MetaPhotoUpload, PhotoCollectionRef, PhotoDeliveryMode,
            RenditionKind,
        };

        let submitted = MetaPhotoUpload {
            v: META_PHOTO_VERSION,
            asset_id: "cand-1".to_owned(),
            cloud_id: None,
            collection: PhotoCollectionRef::Folder {
                device_cid: "dev-1".to_owned(),
                folder_id: "photos".to_owned(),
            },
            wanted_revision: "wrev-1".to_owned(),
            delivery_mode: PhotoDeliveryMode::Preview512,
            rendition_kind: RenditionKind::Preview,
            sender_original_sha256: None,
            submitter_local_id: Some("cand-1".to_owned()),
            rendition: None,
        };

        let receipt_body = serde_json::to_vec(&json!({
            "status": "ok",
            "segment": "120000_1",
            "pixel_receipt_ack": {
                "ack_kind": "pixel_receipt",
                "collection": { "kind": "folder", "device_cid": "dev-1", "folder_id": "photos" },
                "candidate_id": "cand-1",
                "wanted_revision": "wrev-1",
                "rendition": { "rendition_kind": "preview" },
                "receipt_id": "rcpt-1",
                "coordinate": { "day": "20260715", "stream": "photos", "segment": "120000_1" },
                "client_class": "delivered"
            }
        }))
        .unwrap();
        assert!(matches!(
            classify_photo_upload_response(StatusCode::OK, &receipt_body, &submitted),
            PhotoUploadOutcome::Receipt(ack) if ack.candidate_id == "cand-1" && ack.wanted_revision == "wrev-1"
        ));

        // Swapped ACK naming a different candidate/wanted_revision/collection must HOLD.
        for swapped in [
            json!({
                "status": "ok",
                "pixel_receipt_ack": {
                    "ack_kind": "pixel_receipt",
                    "collection": { "kind": "folder", "device_cid": "dev-1", "folder_id": "photos" },
                    "candidate_id": "cand-2",
                    "wanted_revision": "wrev-2",
                    "rendition": { "rendition_kind": "preview" },
                    "client_class": "delivered"
                }
            }),
            json!({
                "status": "ok",
                "pixel_receipt_ack": {
                    "ack_kind": "pixel_receipt",
                    "collection": { "kind": "folder", "device_cid": "dev-1", "folder_id": "other" },
                    "candidate_id": "cand-1",
                    "wanted_revision": "wrev-1",
                    "rendition": { "rendition_kind": "preview" },
                    "client_class": "delivered"
                }
            }),
        ] {
            let body = serde_json::to_vec(&swapped).unwrap();
            assert!(matches!(
                classify_photo_upload_response(StatusCode::OK, &body, &submitted),
                PhotoUploadOutcome::Hold {
                    status_code: Some(200),
                    reason_code: Some(code),
                } if code == "mismatched_pixel_receipt_ack"
            ));
        }

        // Duplicate response carrying canonical Original rendition metadata for a Preview upload
        // must succeed and preserve the canonical rendition metadata verbatim.
        let duplicate_body = serde_json::to_vec(&json!({
            "status": "duplicate",
            "pixel_receipt_ack": {
                "ack_kind": "pixel_receipt",
                "collection": { "kind": "folder", "device_cid": "dev-1", "folder_id": "photos" },
                "candidate_id": "cand-1",
                "wanted_revision": "wrev-1",
                "rendition": { "rendition_kind": "original", "revision": "orig-rev-1" },
                "receipt_id": "rcpt-canonical",
                "client_class": "delivered"
            }
        }))
        .unwrap();
        assert!(matches!(
            classify_photo_upload_response(StatusCode::OK, &duplicate_body, &submitted),
            PhotoUploadOutcome::Receipt(ack)
                if ack.rendition.rendition_kind == RenditionKind::Original
                    && ack.rendition.revision.as_deref() == Some("orig-rev-1")
        ));

        // 200 without pixel_receipt_ack (or carrying metadata_ack instead) must HOLD, never deliver.
        let metadata_only_200 = serde_json::to_vec(&json!({
            "status": "ok",
            "segment": "120000_1",
            "metadata_ack": {
                "ack_kind": "metadata_activity",
                "collection": { "kind": "folder", "device_cid": "dev-1", "folder_id": "photos" },
                "segment": { "day": "20260715", "segment": "120000_1" },
                "events_accepted": 1,
                "pending_pixels_remaining": 1,
                "releases_pending_pixels": false
            }
        }))
        .unwrap();
        assert!(matches!(
            classify_photo_upload_response(StatusCode::OK, &metadata_only_200, &submitted),
            PhotoUploadOutcome::Hold {
                status_code: Some(200),
                ..
            }
        ));

        // 409 photo_not_wanted clears the lease; 409 journal_write_failed holds for retry.
        let not_wanted = serde_json::to_vec(&json!({
            "error": "conflict",
            "reason_code": "photo_not_wanted"
        }))
        .unwrap();
        assert!(matches!(
            classify_photo_upload_response(StatusCode::CONFLICT, &not_wanted, &submitted),
            PhotoUploadOutcome::NotWanted {
                reason_code: Some(code)
            } if code == "photo_not_wanted"
        ));

        let write_failed = serde_json::to_vec(&json!({
            "error": "conflict",
            "reason_code": "journal_write_failed"
        }))
        .unwrap();
        assert!(matches!(
            classify_photo_upload_response(StatusCode::CONFLICT, &write_failed, &submitted),
            PhotoUploadOutcome::Hold {
                status_code: Some(409),
                reason_code: Some(code)
            } if code == "journal_write_failed"
        ));

        // 503 holds; 400 raises attention.
        let unavailable = serde_json::to_vec(&json!({
            "reason_code": "photo_selection_pending"
        }))
        .unwrap();
        assert!(matches!(
            classify_photo_upload_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &unavailable,
                &submitted
            ),
            PhotoUploadOutcome::Hold {
                status_code: Some(503),
                ..
            }
        ));

        let bad_req = serde_json::to_vec(&json!({
            "reason_code": "envelope_invalid"
        }))
        .unwrap();
        assert!(matches!(
            classify_photo_upload_response(StatusCode::BAD_REQUEST, &bad_req, &submitted),
            PhotoUploadOutcome::Attention {
                status_code: Some(400),
                ..
            }
        ));

        assert_eq!(
            photo_envelope_window(Some("2026-07-15T09:14:22Z")),
            ("20260715".to_owned(), "091422_1".to_owned())
        );
    }
}
