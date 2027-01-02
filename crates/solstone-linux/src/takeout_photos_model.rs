// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pure state model, wire parser, guards, and tile rollup for one-time
//! in-place Google Takeout Photos imports in the Linux desktop window.
//!
//! Host-testable without GTK or D-Bus.

#![forbid(unsafe_code)]

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutPhotosAvailability {
    Ready,
    FeatureDisabled,
    ServiceUnavailable,
    Unpaired,
    MarkUnconfirmed,
    JournalOffline,
    JournalUnsupported,
    StoreUnreadable,
}

impl TakeoutPhotosAvailability {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "ready" => Some(Self::Ready),
            "feature_disabled" => Some(Self::FeatureDisabled),
            "service_unavailable" => Some(Self::ServiceUnavailable),
            "unpaired" => Some(Self::Unpaired),
            "mark_unconfirmed" => Some(Self::MarkUnconfirmed),
            "journal_offline" => Some(Self::JournalOffline),
            "journal_unsupported" => Some(Self::JournalUnsupported),
            "store_unreadable" => Some(Self::StoreUnreadable),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalMarkChip {
    pub hex: String,
    pub rotated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalMarkSummary {
    pub words: String,
    pub chips: Vec<JournalMarkChip>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutInputKind {
    Archives,
    Folder,
}

impl TakeoutInputKind {
    fn parse(raw: Option<&str>) -> Option<Self> {
        match raw {
            Some("archives") => Some(Self::Archives),
            Some("folder") => Some(Self::Folder),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutPreparingSource {
    Manual,
    Discovery,
    Drop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeoutInputItem {
    pub id: String,
    pub display_name: String,
    pub size_bytes: Option<u64>,
    pub part_number: Option<u32>,
    pub is_tgz: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakeoutPreparingIssue {
    MissingParts(Vec<u32>),
    MixedSeries,
    CloudPlaceholder {
        count: u64,
    },
    UnreadableInput,
    NotPhotosExport {
        suggested_ordinary_kind: Option<String>,
    },
    UnsupportedLocation,
    PickerLimit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutScanningStage {
    ReadingLocal,
    SelectingInJournal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutInterruptStage {
    Scanning,
    Transferring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutInterruptReason {
    JournalOffline,
    AppRestarted,
    SourceMissing,
    SourceChanged,
    JournalError,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutCancelStage {
    Scanning,
    Selection,
    Transferring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutFailureReason {
    UnreadableArchive,
    EncryptedArchive,
    CorruptArchive,
    NoPhotos,
    Limit,
    SelectionFailed,
    JournalUnsupported,
    InsufficientSpace,
    SourceChanged,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TakeoutReceiptCounts {
    pub received: Option<u64>,
    pub matched_on_receipt: Option<u64>,
    pub suppressed_at_receipt: Option<u64>,
    pub left_out_at_receipt: Option<u64>,
}

impl TakeoutReceiptCounts {
    pub fn any_known(&self) -> bool {
        self.received.is_some()
            || self.matched_on_receipt.is_some()
            || self.suppressed_at_receipt.is_some()
            || self.left_out_at_receipt.is_some()
    }

    pub fn any_positive(&self) -> bool {
        self.received.unwrap_or(0) > 0
            || self.matched_on_receipt.unwrap_or(0) > 0
            || self.suppressed_at_receipt.unwrap_or(0) > 0
            || self.left_out_at_receipt.unwrap_or(0) > 0
    }

    pub fn done_total(&self) -> u64 {
        self.received
            .unwrap_or(0)
            .saturating_add(self.matched_on_receipt.unwrap_or(0))
            .saturating_add(self.suppressed_at_receipt.unwrap_or(0))
            .saturating_add(self.left_out_at_receipt.unwrap_or(0))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TakeoutPhotosPhase {
    Idle,
    Preparing {
        source: TakeoutPreparingSource,
        input_kind: TakeoutInputKind,
        items: Vec<TakeoutInputItem>,
        total_bytes: Option<u64>,
        has_tgz: bool,
        unknown_total_parts: bool,
        blocking_issue: Option<TakeoutPreparingIssue>,
        can_start_scan: bool,
    },
    Scanning {
        stage: TakeoutScanningStage,
        input_kind: TakeoutInputKind,
        has_tgz: bool,
        parts_done: u64,
        parts_total: u64,
        items_checked: u64,
        photos_found: u64,
        unsupported_format_skipped: u64,
        unreadable_skipped: u64,
        fraction: Option<f64>,
        can_cancel: bool,
    },
    ReadyToReview {
        review_id: Option<String>,
        input_kind: TakeoutInputKind,
        has_tgz: bool,
        can_cancel: bool,
        resuming: bool,
    },
    Transferring {
        run_id: Option<String>,
        import_id: Option<String>,
        has_tgz: bool,
        chosen_total: u64,
        receipts: TakeoutReceiptCounts,
        pending_to_deliver: Option<u64>,
        skipped_unsupported_format: u64,
        skipped_unreadable: u64,
        can_cancel: bool,
    },
    Interrupted {
        run_id: Option<String>,
        import_id: Option<String>,
        input_kind: Option<TakeoutInputKind>,
        stage_before_interrupt: TakeoutInterruptStage,
        reason: TakeoutInterruptReason,
        error_message: Option<String>,
        chosen_total: Option<u64>,
        receipts: TakeoutReceiptCounts,
        remaining_count: Option<u64>,
        auto_resumes_when_online: bool,
        can_resume_in_place: bool,
        can_relocate: bool,
    },
    Cancelled {
        stage_before_cancel: TakeoutCancelStage,
        receipts: TakeoutReceiptCounts,
        import_id: Option<String>,
    },
    Completed {
        import_id: Option<String>,
        scanned_total: Option<u64>,
        receipts: TakeoutReceiptCounts,
        locally_collapsed_copies: u64,
        skipped_unsupported_format: u64,
        skipped_unreadable: u64,
        left_out_total: u64,
        earliest_date: Option<String>,
        latest_date: Option<String>,
    },
    Failed {
        input_kind: Option<TakeoutInputKind>,
        has_tgz: bool,
        reason: TakeoutFailureReason,
        error_message: Option<String>,
        receipts: TakeoutReceiptCounts,
        import_id: Option<String>,
        can_retry: bool,
    },
}

impl TakeoutPhotosPhase {
    /// Count sealed photos genuinely queued to deliver to the journal.
    /// Counts `Transferring` remaining and `Interrupted(Transferring)` only when
    /// `auto_resumes_when_online` is true; all other phases return `0`.
    #[must_use]
    pub fn sealed_waiting(&self) -> u64 {
        match self {
            Self::Transferring {
                chosen_total,
                receipts,
                pending_to_deliver,
                ..
            } => pending_to_deliver
                .unwrap_or_else(|| chosen_total.saturating_sub(receipts.done_total())),
            Self::Interrupted {
                stage_before_interrupt: TakeoutInterruptStage::Transferring,
                auto_resumes_when_online: true,
                chosen_total,
                receipts,
                remaining_count,
                ..
            } => remaining_count.unwrap_or_else(|| {
                chosen_total
                    .unwrap_or(0)
                    .saturating_sub(receipts.done_total())
            }),
            _ => 0,
        }
    }

    /// True when a Takeout Photos transfer was interrupted without auto-resume
    /// while chosen photos remain undelivered (`sealed_waiting()` leaves them out).
    /// After a restart nothing says how many are left, so some may be.
    #[must_use]
    pub fn holds_back(&self) -> bool {
        match self {
            Self::Interrupted {
                stage_before_interrupt: TakeoutInterruptStage::Transferring,
                auto_resumes_when_online: false,
                chosen_total,
                receipts,
                remaining_count,
                ..
            } => remaining_count
                .or_else(|| chosen_total.map(|n| n.saturating_sub(receipts.done_total())))
                .is_none_or(|left| left > 0),
            _ => false,
        }
    }

    /// True when a Takeout Photos run failed in a way that leaves photos
    /// undelivered (excluding empty exports and unsupported journals).
    #[must_use]
    pub fn has_refused(&self) -> bool {
        matches!(
            self,
            Self::Failed { reason, .. }
                if !matches!(
                    reason,
                    TakeoutFailureReason::NoPhotos | TakeoutFailureReason::JournalUnsupported
                )
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TakeoutPhotosDocument {
    pub service_available: bool,
    pub availability: TakeoutPhotosAvailability,
    pub destination_mark: Option<JournalMarkSummary>,
    pub phase: TakeoutPhotosPhase,
}

impl TakeoutPhotosDocument {
    pub fn fail_closed() -> Self {
        Self {
            service_available: false,
            availability: TakeoutPhotosAvailability::ServiceUnavailable,
            destination_mark: None,
            phase: TakeoutPhotosPhase::Idle,
        }
    }

    pub fn is_active_run(&self) -> bool {
        !matches!(self.phase, TakeoutPhotosPhase::Idle)
    }

    pub fn effective_availability(&self) -> TakeoutPhotosAvailability {
        if self.service_available {
            self.availability
        } else if self.availability == TakeoutPhotosAvailability::Ready {
            TakeoutPhotosAvailability::ServiceUnavailable
        } else {
            self.availability
        }
    }

    pub fn can_start_scan(&self) -> bool {
        if !self.service_available || self.availability != TakeoutPhotosAvailability::Ready {
            return false;
        }
        matches!(
            &self.phase,
            TakeoutPhotosPhase::Preparing {
                items,
                blocking_issue: None,
                can_start_scan: true,
                ..
            } if !items.is_empty()
        )
    }

    pub fn can_open_review(&self) -> bool {
        if !self.service_available || self.availability != TakeoutPhotosAvailability::Ready {
            return false;
        }
        matches!(
            &self.phase,
            TakeoutPhotosPhase::ReadyToReview {
                review_id: Some(id),
                ..
            } if is_valid_review_id(id)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum TakeoutEmptySelectionKind {
    NoPhotosFound,
    NoEligiblePhotos,
    NoMemorablePhotos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutTilePriority {
    NeedsAttention,
    ReadyToReview,
    Sending,
    Scanning,
    Paused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeoutPhotosTileSignal {
    pub priority: TakeoutTilePriority,
    pub word_key: &'static str,
    pub subline_key: &'static str,
    pub done_count: Option<u64>,
    pub total_count: Option<u64>,
}

/// Validates a 64-lowercase-hex public review identifier (never a path or filename).
pub fn is_valid_review_id(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Validates a journal import identifier (`YYYYMMDD_HHMMSS`).
pub fn is_valid_import_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 15
        && bytes[8] == b'_'
        && bytes[..8].iter().all(u8::is_ascii_digit)
        && bytes[9..].iter().all(u8::is_ascii_digit)
}

pub fn classify_empty_selection(
    scanned_total: Option<u64>,
    skipped_unsupported_format: u64,
    skipped_unreadable: u64,
) -> TakeoutEmptySelectionKind {
    let scanned = scanned_total.unwrap_or(0);
    if scanned == 0 {
        return TakeoutEmptySelectionKind::NoPhotosFound;
    }
    if skipped_unsupported_format.saturating_add(skipped_unreadable) >= scanned {
        TakeoutEmptySelectionKind::NoEligiblePhotos
    } else {
        TakeoutEmptySelectionKind::NoMemorablePhotos
    }
}

pub fn tile_signal(doc: &TakeoutPhotosDocument) -> Option<TakeoutPhotosTileSignal> {
    match &doc.phase {
        TakeoutPhotosPhase::Failed { reason, .. } => match reason {
            TakeoutFailureReason::NoPhotos | TakeoutFailureReason::JournalUnsupported => None,
            _ => Some(TakeoutPhotosTileSignal {
                priority: TakeoutTilePriority::NeedsAttention,
                word_key: "linux.import.attention",
                subline_key: "linux.window.takeoutphotos.tile.attention",
                done_count: None,
                total_count: None,
            }),
        },
        TakeoutPhotosPhase::Interrupted { reason, .. } => match reason {
            TakeoutInterruptReason::SourceMissing
            | TakeoutInterruptReason::SourceChanged
            | TakeoutInterruptReason::JournalError => Some(TakeoutPhotosTileSignal {
                priority: TakeoutTilePriority::NeedsAttention,
                word_key: "linux.import.attention",
                subline_key: "linux.window.takeoutphotos.tile.attention",
                done_count: None,
                total_count: None,
            }),
            TakeoutInterruptReason::JournalOffline | TakeoutInterruptReason::AppRestarted => {
                Some(TakeoutPhotosTileSignal {
                    priority: TakeoutTilePriority::Paused,
                    word_key: "linux.import.paused",
                    subline_key: "linux.window.takeoutphotos.tile.paused",
                    done_count: None,
                    total_count: None,
                })
            }
        },
        TakeoutPhotosPhase::ReadyToReview { .. } => Some(TakeoutPhotosTileSignal {
            priority: TakeoutTilePriority::ReadyToReview,
            word_key: "linux.import.readytoreview",
            subline_key: "linux.window.takeoutphotos.tile.review",
            done_count: None,
            total_count: None,
        }),
        TakeoutPhotosPhase::Transferring {
            chosen_total,
            receipts,
            ..
        } => {
            let mixed = receipts.matched_on_receipt.unwrap_or(0) > 0
                || receipts.suppressed_at_receipt.unwrap_or(0) > 0
                || receipts.left_out_at_receipt.unwrap_or(0) > 0;
            let done = if mixed {
                receipts.done_total()
            } else {
                receipts.received.unwrap_or(0)
            };
            Some(TakeoutPhotosTileSignal {
                priority: TakeoutTilePriority::Sending,
                word_key: "linux.import.sending",
                subline_key: "linux.window.takeoutphotos.tile.sending",
                done_count: Some(done),
                total_count: Some(*chosen_total),
            })
        }
        TakeoutPhotosPhase::Scanning { .. } => Some(TakeoutPhotosTileSignal {
            priority: TakeoutTilePriority::Scanning,
            word_key: "linux.window.takeoutphotos.tile.scanningword",
            subline_key: "linux.window.takeoutphotos.tile.scanning",
            done_count: None,
            total_count: None,
        }),
        TakeoutPhotosPhase::Idle
        | TakeoutPhotosPhase::Preparing { .. }
        | TakeoutPhotosPhase::Cancelled { .. }
        | TakeoutPhotosPhase::Completed { .. } => None,
    }
}

/// Parses raw JSON from `ControlClient::takeout_photos_state()`.
/// Fails closed on empty, malformed, or unknown availability/phase shapes.
pub fn parse_state(raw: &str) -> TakeoutPhotosDocument {
    if raw.trim().is_empty() {
        return TakeoutPhotosDocument::fail_closed();
    }
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(raw) else {
        return TakeoutPhotosDocument::fail_closed();
    };
    let Some(service_available) = root.get("service_available").and_then(Value::as_bool) else {
        return TakeoutPhotosDocument::fail_closed();
    };
    let Some(availability) = root
        .get("availability")
        .and_then(Value::as_str)
        .and_then(TakeoutPhotosAvailability::parse)
    else {
        return TakeoutPhotosDocument::fail_closed();
    };
    let Some(phase) = root.get("phase").and_then(parse_phase) else {
        return TakeoutPhotosDocument::fail_closed();
    };
    let destination_mark = root.get("destination_mark").and_then(parse_mark);
    TakeoutPhotosDocument {
        service_available,
        availability,
        destination_mark,
        phase,
    }
}

pub fn format_byte_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut idx = 0usize;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        let raw = if value >= 10.0 {
            format!("{value:.1}")
        } else {
            format!("{value:.2}")
        };
        let trimmed = raw
            .trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', crate::shell_model::decimal_mark());
        format!("{trimmed} {}", UNITS[idx])
    }
}

fn non_empty_str(val: Option<&Value>) -> Option<String> {
    let s = val?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn parse_mark(val: &Value) -> Option<JournalMarkSummary> {
    let obj = val.as_object()?;
    let words = non_empty_str(obj.get("words"))?;
    let chips = obj
        .get("chips")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|entry| {
                    let c = entry.as_object()?;
                    let hex = non_empty_str(c.get("hex"))?;
                    Some(JournalMarkChip {
                        hex,
                        rotated: c.get("rotated").and_then(Value::as_bool).unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(JournalMarkSummary { words, chips })
}

fn parse_blocking_issue(val: &Value) -> Option<TakeoutPreparingIssue> {
    let obj = val.as_object()?;
    match obj.get("kind")?.as_str()? {
        "missing_parts" => {
            let nums = obj
                .get("missing_numbers")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_u64)
                        .filter_map(|n| u32::try_from(n).ok())
                        .filter(|&n| n > 0)
                        .collect()
                })
                .unwrap_or_default();
            Some(TakeoutPreparingIssue::MissingParts(nums))
        }
        "mixed_series" => Some(TakeoutPreparingIssue::MixedSeries),
        "cloud_placeholder" => Some(TakeoutPreparingIssue::CloudPlaceholder {
            count: obj.get("count").and_then(Value::as_u64).unwrap_or(1).max(1),
        }),
        "unreadable_input" => Some(TakeoutPreparingIssue::UnreadableInput),
        "not_photos_export" => Some(TakeoutPreparingIssue::NotPhotosExport {
            suggested_ordinary_kind: non_empty_str(obj.get("suggested_ordinary_kind")),
        }),
        "unsupported_location" => Some(TakeoutPreparingIssue::UnsupportedLocation),
        "picker_limit" => Some(TakeoutPreparingIssue::PickerLimit),
        _ => None,
    }
}

fn parse_receipts(obj: &serde_json::Map<String, Value>) -> TakeoutReceiptCounts {
    TakeoutReceiptCounts {
        received: obj.get("received_count").and_then(Value::as_u64),
        matched_on_receipt: obj.get("matched_on_receipt").and_then(Value::as_u64),
        suppressed_at_receipt: obj.get("suppressed_at_receipt").and_then(Value::as_u64),
        left_out_at_receipt: obj.get("left_out_at_receipt").and_then(Value::as_u64),
    }
}

fn parse_import_id(obj: &serde_json::Map<String, Value>) -> Option<String> {
    non_empty_str(obj.get("import_id")).filter(|id| is_valid_import_id(id))
}

pub(crate) fn parse_phase(val: &Value) -> Option<TakeoutPhotosPhase> {
    let obj = val.as_object()?;
    match obj.get("kind")?.as_str()? {
        "idle" => Some(TakeoutPhotosPhase::Idle),
        "preparing" => {
            let source = match obj.get("source").and_then(Value::as_str) {
                Some("discovery") => TakeoutPreparingSource::Discovery,
                Some("drop") => TakeoutPreparingSource::Drop,
                _ => TakeoutPreparingSource::Manual,
            };
            let input_kind = TakeoutInputKind::parse(obj.get("input_kind").and_then(Value::as_str))
                .unwrap_or(TakeoutInputKind::Archives);
            let items: Vec<TakeoutInputItem> = obj
                .get("items")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|entry| {
                            let item = entry.as_object()?;
                            Some(TakeoutInputItem {
                                id: non_empty_str(item.get("id"))?,
                                display_name: non_empty_str(item.get("display_name"))?,
                                size_bytes: item.get("size_bytes").and_then(Value::as_u64),
                                part_number: item
                                    .get("part_number")
                                    .and_then(Value::as_u64)
                                    .and_then(|n| u32::try_from(n).ok()),
                                is_tgz: item
                                    .get("is_tgz")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let has_raw_blocking_issue = obj.get("blocking_issue").is_some_and(|v| !v.is_null());
            let blocking_issue = obj.get("blocking_issue").and_then(parse_blocking_issue);
            let can_start_scan = obj
                .get("can_start_scan")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                && !has_raw_blocking_issue
                && !items.is_empty();
            Some(TakeoutPhotosPhase::Preparing {
                source,
                input_kind,
                items,
                total_bytes: obj.get("total_bytes").and_then(Value::as_u64),
                has_tgz: obj.get("has_tgz").and_then(Value::as_bool).unwrap_or(false),
                unknown_total_parts: obj
                    .get("unknown_total_parts")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                blocking_issue,
                can_start_scan,
            })
        }
        "scanning" => {
            let stage = match obj.get("stage").and_then(Value::as_str) {
                Some("selecting_in_journal") => TakeoutScanningStage::SelectingInJournal,
                _ => TakeoutScanningStage::ReadingLocal,
            };
            let fraction = obj
                .get("fraction")
                .and_then(Value::as_f64)
                .filter(|f| f.is_finite())
                .map(|f| f.clamp(0.0, 1.0));
            Some(TakeoutPhotosPhase::Scanning {
                stage,
                input_kind: TakeoutInputKind::parse(obj.get("input_kind").and_then(Value::as_str))
                    .unwrap_or(TakeoutInputKind::Archives),
                has_tgz: obj.get("has_tgz").and_then(Value::as_bool).unwrap_or(false),
                parts_done: obj.get("parts_done").and_then(Value::as_u64).unwrap_or(0),
                parts_total: obj.get("parts_total").and_then(Value::as_u64).unwrap_or(0),
                items_checked: obj
                    .get("items_checked")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                photos_found: obj.get("photos_found").and_then(Value::as_u64).unwrap_or(0),
                unsupported_format_skipped: obj
                    .get("unsupported_format_skipped")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                unreadable_skipped: obj
                    .get("unreadable_skipped")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                fraction,
                can_cancel: obj
                    .get("can_cancel")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            })
        }
        "ready_to_review" => {
            let inferred_resuming =
                parse_import_id(obj).is_some() || parse_receipts(obj).any_positive();
            Some(TakeoutPhotosPhase::ReadyToReview {
                review_id: non_empty_str(obj.get("review_id")).filter(|id| is_valid_review_id(id)),
                input_kind: TakeoutInputKind::parse(obj.get("input_kind").and_then(Value::as_str))
                    .unwrap_or(TakeoutInputKind::Archives),
                has_tgz: obj.get("has_tgz").and_then(Value::as_bool).unwrap_or(false),
                can_cancel: obj
                    .get("can_cancel")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
                resuming: obj
                    .get("resuming")
                    .and_then(Value::as_bool)
                    .unwrap_or(inferred_resuming),
            })
        }
        "transferring" => Some(TakeoutPhotosPhase::Transferring {
            run_id: non_empty_str(obj.get("run_id")),
            import_id: parse_import_id(obj),
            has_tgz: obj.get("has_tgz").and_then(Value::as_bool).unwrap_or(false),
            chosen_total: obj.get("chosen_total").and_then(Value::as_u64).unwrap_or(0),
            receipts: TakeoutReceiptCounts {
                received: Some(
                    obj.get("received_count")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                ),
                matched_on_receipt: Some(
                    obj.get("matched_on_receipt")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                ),
                suppressed_at_receipt: Some(
                    obj.get("suppressed_at_receipt")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                ),
                left_out_at_receipt: Some(
                    obj.get("left_out_at_receipt")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                ),
            },
            pending_to_deliver: obj.get("pending_to_deliver").and_then(Value::as_u64),
            skipped_unsupported_format: obj
                .get("skipped_unsupported_format")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            skipped_unreadable: obj
                .get("skipped_unreadable")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            can_cancel: obj
                .get("can_cancel")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        }),
        "interrupted" => {
            let stage = match obj.get("stage_before_interrupt").and_then(Value::as_str) {
                Some("scanning") => TakeoutInterruptStage::Scanning,
                _ => TakeoutInterruptStage::Transferring,
            };
            let reason = match obj.get("reason").and_then(Value::as_str) {
                Some("journal_offline") => TakeoutInterruptReason::JournalOffline,
                Some("app_restarted") => TakeoutInterruptReason::AppRestarted,
                Some("source_missing") => TakeoutInterruptReason::SourceMissing,
                Some("source_changed") => TakeoutInterruptReason::SourceChanged,
                _ => TakeoutInterruptReason::JournalError,
            };
            Some(TakeoutPhotosPhase::Interrupted {
                run_id: non_empty_str(obj.get("run_id")),
                import_id: parse_import_id(obj),
                input_kind: TakeoutInputKind::parse(obj.get("input_kind").and_then(Value::as_str)),
                stage_before_interrupt: stage,
                reason,
                error_message: non_empty_str(obj.get("error_message")),
                chosen_total: obj.get("chosen_total").and_then(Value::as_u64),
                receipts: parse_receipts(obj),
                remaining_count: obj.get("remaining_count").and_then(Value::as_u64),
                auto_resumes_when_online: obj
                    .get("auto_resumes_when_online")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                can_resume_in_place: obj
                    .get("can_resume_in_place")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                can_relocate: obj
                    .get("can_relocate")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            })
        }
        "cancelled" => {
            let stage = match obj.get("stage_before_cancel").and_then(Value::as_str) {
                Some("selection") => TakeoutCancelStage::Selection,
                Some("transferring") => TakeoutCancelStage::Transferring,
                _ => TakeoutCancelStage::Scanning,
            };
            Some(TakeoutPhotosPhase::Cancelled {
                stage_before_cancel: stage,
                receipts: TakeoutReceiptCounts {
                    received: Some(
                        obj.get("received_count")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    ),
                    matched_on_receipt: Some(
                        obj.get("matched_on_receipt")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    ),
                    suppressed_at_receipt: Some(
                        obj.get("suppressed_at_receipt")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    ),
                    left_out_at_receipt: Some(
                        obj.get("left_out_at_receipt")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    ),
                },
                import_id: parse_import_id(obj),
            })
        }
        "completed" => Some(TakeoutPhotosPhase::Completed {
            import_id: parse_import_id(obj),
            scanned_total: obj.get("scanned_total").and_then(Value::as_u64),
            receipts: TakeoutReceiptCounts {
                received: Some(
                    obj.get("received_count")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                ),
                matched_on_receipt: Some(
                    obj.get("matched_on_receipt")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                ),
                suppressed_at_receipt: Some(
                    obj.get("suppressed_at_receipt")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                ),
                left_out_at_receipt: Some(
                    obj.get("left_out_at_receipt")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                ),
            },
            locally_collapsed_copies: obj
                .get("locally_collapsed_copies")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            skipped_unsupported_format: obj
                .get("skipped_unsupported_format")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            skipped_unreadable: obj
                .get("skipped_unreadable")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            left_out_total: obj
                .get("left_out_total")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            earliest_date: non_empty_str(obj.get("earliest_date")),
            latest_date: non_empty_str(obj.get("latest_date")),
        }),
        "failed" => {
            let reason = match obj.get("reason").and_then(Value::as_str) {
                Some("unreadable_archive") => TakeoutFailureReason::UnreadableArchive,
                Some("encrypted_archive") => TakeoutFailureReason::EncryptedArchive,
                Some("corrupt_archive") => TakeoutFailureReason::CorruptArchive,
                Some("no_photos") => TakeoutFailureReason::NoPhotos,
                Some("limit") => TakeoutFailureReason::Limit,
                Some("selection_failed") => TakeoutFailureReason::SelectionFailed,
                Some("journal_unsupported") => TakeoutFailureReason::JournalUnsupported,
                Some("insufficient_space") => TakeoutFailureReason::InsufficientSpace,
                Some("source_changed") => TakeoutFailureReason::SourceChanged,
                _ => TakeoutFailureReason::Other,
            };
            let can_retry = if reason == TakeoutFailureReason::Limit {
                false
            } else {
                obj.get("can_retry")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            };
            Some(TakeoutPhotosPhase::Failed {
                input_kind: TakeoutInputKind::parse(obj.get("input_kind").and_then(Value::as_str)),
                has_tgz: obj.get("has_tgz").and_then(Value::as_bool).unwrap_or(false),
                reason,
                error_message: non_empty_str(obj.get("error_message")),
                receipts: parse_receipts(obj),
                import_id: parse_import_id(obj),
                can_retry,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_signal_is_calm_for_no_photos_and_journal_unsupported_and_surfaces_real_faults() {
        for reason in ["no_photos", "journal_unsupported"] {
            let raw = format!(
                r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"{reason}","can_retry":false}}}}"#
            );
            let doc = parse_state(&raw);
            assert_eq!(
                tile_signal(&doc),
                None,
                "{reason} must not alarm on the Home tile"
            );
        }

        let raw_fault = r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"corrupt_archive","can_retry":false}}"#;
        let doc_fault = parse_state(raw_fault);
        let sig = tile_signal(&doc_fault).expect("corrupt archive must surface attention");
        assert_eq!(sig.priority, TakeoutTilePriority::NeedsAttention);
    }

    #[test]
    fn sealed_waiting_counts_only_transferring_and_auto_resuming_interrupted_transferring() {
        let transferring = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"transferring","chosen_total":10,"received_count":3,"pending_to_deliver":4}}"#,
        );
        assert_eq!(transferring.phase.sealed_waiting(), 4);

        let transferring_fallback = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"transferring","chosen_total":10,"received_count":3,"matched_on_receipt":2}}"#,
        );
        assert_eq!(transferring_fallback.phase.sealed_waiting(), 5);

        let interrupted_scanning = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"scanning","reason":"journal_offline","remaining_count":9,"auto_resumes_when_online":true}}"#,
        );
        assert_eq!(interrupted_scanning.phase.sealed_waiting(), 0);

        let interrupted_transferring_manual = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"source_missing","remaining_count":9,"auto_resumes_when_online":false}}"#,
        );
        assert_eq!(interrupted_transferring_manual.phase.sealed_waiting(), 0);

        let interrupted_transferring_auto = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"journal_offline","remaining_count":6,"auto_resumes_when_online":true}}"#,
        );
        assert_eq!(interrupted_transferring_auto.phase.sealed_waiting(), 6);

        let scanning = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"scanning","stage":"reading_local","photos_found":12}}"#,
        );
        assert_eq!(scanning.phase.sealed_waiting(), 0);
    }

    #[test]
    fn phase_has_refused_and_holds_back_classify_failures_and_manual_interrupts() {
        for reason in [
            "unreadable_archive",
            "encrypted_archive",
            "corrupt_archive",
            "limit",
            "selection_failed",
            "insufficient_space",
            "source_changed",
            "other",
        ] {
            let doc = parse_state(&format!(
                r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"failed","reason":"{reason}"}}}}"#
            ));
            assert!(doc.phase.has_refused(), "{reason} must report refused");
            assert!(!doc.phase.holds_back(), "{reason} is refused, not held");
        }
        for reason in ["no_photos", "journal_unsupported"] {
            let doc = parse_state(&format!(
                r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"failed","reason":"{reason}"}}}}"#
            ));
            assert!(!doc.phase.has_refused(), "{reason} must not report refused");
            assert!(!doc.phase.holds_back());
        }

        // Non-resuming interrupted transfer with remaining photos holds back.
        let manual_remaining = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"source_missing","remaining_count":4,"auto_resumes_when_online":false}}"#,
        );
        assert!(manual_remaining.phase.holds_back());
        assert!(!manual_remaining.phase.has_refused());

        // Fallback calculation from chosen_total - done_total when remaining_count is absent.
        let manual_computed = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"source_changed","chosen_total":10,"received_count":7,"auto_resumes_when_online":false}}"#,
        );
        assert!(manual_computed.phase.holds_back());

        let manual_done = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"source_changed","chosen_total":10,"received_count":10,"auto_resumes_when_online":false}}"#,
        );
        assert!(!manual_done.phase.holds_back());

        // What the controller says of a transfer the app was restarted in: no counts.
        let restarted = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"app_restarted","auto_resumes_when_online":false,"can_resume_in_place":false,"can_relocate":true}}"#,
        );
        assert!(restarted.phase.holds_back());

        // Auto-resuming transfer is already in sealed_waiting, not uncounted hold.
        let auto_resume = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"journal_offline","remaining_count":5,"auto_resumes_when_online":true}}"#,
        );
        assert!(!auto_resume.phase.holds_back());

        // Interrupted scanning has no chosen photos queued for delivery.
        let interrupted_scan = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"scanning","reason":"source_missing","remaining_count":5,"auto_resumes_when_online":false}}"#,
        );
        assert!(!interrupted_scan.phase.holds_back());
    }
}
