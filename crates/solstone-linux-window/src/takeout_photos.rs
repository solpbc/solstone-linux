// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Isolated GTK4 component and headless presentation projection for one-time
//! in-place Google Takeout Photos imports in the Linux desktop Import pane.

#![forbid(unsafe_code)]

use gtk::{gio, prelude::*};
use solstone_linux::takeout_photos_model::{
    TakeoutEmptySelectionKind, TakeoutFailureReason, TakeoutInputKind, TakeoutInterruptReason,
    TakeoutInterruptStage, TakeoutPhotosAvailability, TakeoutPhotosDocument, TakeoutPhotosPhase,
    TakeoutPreparingIssue, TakeoutReceiptCounts, TakeoutScanningStage, classify_empty_selection,
    format_byte_size, is_valid_review_id, parse_state,
};
use std::{cell::RefCell, rc::Rc};

/// Scoped CSS rules to append to the deck stylesheet at Phase 2 integration.
pub const TAKEOUT_PHOTOS_CSS: &str = "\
.sol-takeout-photos-card {\
  background-color: rgba(254, 252, 248, 0.92);\
  border: 1px solid rgba(58, 46, 36, 0.12);\
  border-radius: 14px;\
  padding: 13px 14px;\
}\
window.sol-dark .sol-takeout-photos-card {\
  background-color: rgba(43, 35, 28, 0.92);\
  border-color: rgba(255, 244, 230, 0.14);\
}\
.sol-takeout-photos-card.sol-tp-review {\
  background-color: rgba(232, 145, 58, 0.11);\
  border-color: rgba(232, 145, 58, 0.42);\
}\
window.sol-dark .sol-takeout-photos-card.sol-tp-review {\
  background-color: rgba(232, 145, 58, 0.14);\
  border-color: rgba(232, 145, 58, 0.45);\
}\
.sol-takeout-photos-card.sol-tp-attention {\
  border-color: rgba(159, 45, 45, 0.65);\
}\
window.sol-dark .sol-takeout-photos-card.sol-tp-attention {\
  border-color: rgba(240, 113, 103, 0.65);\
}\
.sol-tp-heading { font-weight: 600; }\
.sol-tp-item-row {\
  padding: 5px 8px;\
  border-radius: 8px;\
  border: 1px solid rgba(58, 46, 36, 0.10);\
}\
window.sol-dark .sol-tp-item-row {\
  border-color: rgba(255, 244, 230, 0.12);\
}\
";

pub type TakeoutStringResolver = Rc<dyn Fn(&str, &[(&str, String)]) -> String>;
pub type TakeoutActionCallback = Rc<dyn Fn(&str, &str)>;
pub type TakeoutOpenImportCallback = Rc<dyn Fn(String)>;
pub type TakeoutOpenUpdatesCallback = Rc<dyn Fn()>;

#[derive(Clone)]
pub struct TakeoutPhotosStrings {
    resolve: TakeoutStringResolver,
}

impl TakeoutPhotosStrings {
    pub fn new(resolve: TakeoutStringResolver) -> Self {
        Self { resolve }
    }

    pub fn live() -> Self {
        Self::new(Rc::new(|key, args| {
            let count_arg = args
                .iter()
                .find(|(k, _)| *k == "count")
                .and_then(|(_, v)| v.parse::<i64>().ok());
            if let Some(count) = count_arg {
                let display_args: Vec<(&str, solstone_i18n::Value<'_>)> = args
                    .iter()
                    .filter(|(k, _)| *k != "count")
                    .map(|(k, v)| (*k, solstone_i18n::Value::String(v.as_str())))
                    .collect();
                solstone_i18n::cardinal(key, count, &display_args)
            } else {
                let render_args: Vec<(&str, solstone_i18n::Value<'_>)> = args
                    .iter()
                    .map(|(k, v)| (*k, solstone_i18n::Value::String(v.as_str())))
                    .collect();
                solstone_i18n::render(solstone_i18n::locale(), key, &render_args)
            }
        }))
    }

    pub fn text(&self, key: &str) -> String {
        (self.resolve)(key, &[])
    }

    pub fn msg(&self, key: &str, args: &[(&str, String)]) -> String {
        (self.resolve)(key, args)
    }

    pub fn plural(&self, key: &str, count: u64) -> String {
        (self.resolve)(
            key,
            &[("count", count.to_string()), ("display", count.to_string())],
        )
    }

    pub fn plural_with(&self, key: &str, count: u64, extra: &[(&str, String)]) -> String {
        let mut args = vec![("count", count.to_string()), ("display", count.to_string())];
        args.extend(extra.iter().cloned());
        (self.resolve)(key, &args)
    }

    pub fn cardinal_with(&self, key: &str, count: u64, extra: &[(&str, String)]) -> String {
        let mut args = vec![("count", count.to_string())];
        args.extend(extra.iter().cloned());
        (self.resolve)(key, &args)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutButtonStyle {
    Primary,
    Secondary,
    Quiet,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakeoutUiAction {
    /// Opens GTK multi-file chooser (.zip/.tgz/.tar.gz) and sends JSON path array in `id`.
    PickArchives(&'static str),
    /// Opens GTK folder chooser and sends single path string in `id`.
    PickFolder,
    /// Dispatches a backend action directly via `ControlClient::takeout_photos_action(action, id)`.
    Backend { action: &'static str, id: String },
    /// UI shell navigation callback opening `/app/import/<import_id>`.
    OpenImport(String),
    /// UI shell navigation callback opening the Linux updates pane.
    OpenUpdates,
    /// Local UI confirmation toggle for mid-transfer cancel when receipts > 0.
    PromptCancelConfirm,
    /// Dismisses local cancel confirmation without cancelling.
    KeepGoing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeoutButtonSpec {
    pub label: String,
    pub style: TakeoutButtonStyle,
    pub enabled: bool,
    pub action: TakeoutUiAction,
    pub a11y_label: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakeoutCardTone {
    Normal,
    Review,
    Attention,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeoutInputItemSpec {
    pub id: String,
    pub display_name: String,
    pub size_display: Option<String>,
    pub remove_button: Option<TakeoutButtonSpec>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TakeoutCardProjection {
    pub tone: TakeoutCardTone,
    pub heading: String,
    pub lines: Vec<String>,
    pub input_items: Vec<TakeoutInputItemSpec>,
    pub detail_summary: Option<String>,
    pub detail_rows: Vec<String>,
    pub progress_fraction: Option<f64>,
    pub progress_indeterminate: bool,
    pub empty_selection: Option<TakeoutEmptySelectionKind>,
    pub buttons: Vec<TakeoutButtonSpec>,
}

/// Encodes multi-file picker paths as a JSON array string matching Linux D-Bus `takeout_photos_action`.
pub fn encode_archive_paths_id(paths: &[String]) -> String {
    serde_json::to_string(paths).unwrap_or_else(|_| "[]".to_owned())
}

fn append_recap_lines(
    lines: &mut Vec<String>,
    strings: &TakeoutPhotosStrings,
    receipts: &TakeoutReceiptCounts,
    include_zero: bool,
) {
    if !receipts.any_known() {
        return;
    }
    if !receipts.any_positive() {
        if include_zero {
            lines.push(strings.text("linux.window.takeoutphotos.recap.none"));
        }
        return;
    }
    if let Some(r) = receipts.received.filter(|&n| n > 0) {
        lines.push(strings.plural("linux.window.takeoutphotos.recap.received", r));
    }
    if let Some(m) = receipts.matched_on_receipt.filter(|&n| n > 0) {
        lines.push(strings.plural("linux.window.takeoutphotos.recap.matched", m));
    }
    if let Some(s) = receipts.suppressed_at_receipt.filter(|&n| n > 0) {
        lines.push(strings.plural("linux.window.takeoutphotos.recap.suppressed", s));
    }
    if let Some(l) = receipts.left_out_at_receipt.filter(|&n| n > 0) {
        lines.push(strings.plural("linux.window.takeoutphotos.recap.leftout", l));
    }
}

fn availability_line_key(avail: TakeoutPhotosAvailability) -> &'static str {
    match avail {
        TakeoutPhotosAvailability::Unpaired => "linux.window.takeoutphotos.availability.unpaired",
        TakeoutPhotosAvailability::MarkUnconfirmed => {
            "linux.window.takeoutphotos.availability.markunconfirmed"
        }
        TakeoutPhotosAvailability::JournalOffline => {
            "linux.window.takeoutphotos.availability.offline"
        }
        TakeoutPhotosAvailability::FeatureDisabled => {
            "linux.window.takeoutphotos.availability.featuredisabled"
        }
        TakeoutPhotosAvailability::JournalUnsupported => {
            "linux.window.takeoutphotos.unsupported.body"
        }
        TakeoutPhotosAvailability::ServiceUnavailable
        | TakeoutPhotosAvailability::StoreUnreadable
        | TakeoutPhotosAvailability::Ready => {
            "linux.window.takeoutphotos.availability.serviceunavailable"
        }
    }
}

/// Pure headless projection of the idle card (shown when `doc.phase == Idle`).
pub fn project_idle_card(
    doc: &TakeoutPhotosDocument,
    strings: &TakeoutPhotosStrings,
    setup: Option<JournalSetup>,
) -> Option<TakeoutCardProjection> {
    if doc.is_active_run() {
        return None;
    }
    if setup.is_some() || doc.availability == TakeoutPhotosAvailability::Unpaired {
        let key = if setup == Some(JournalSetup::Above) {
            "linux.window.takeoutphotos.setupabove"
        } else {
            availability_line_key(TakeoutPhotosAvailability::Unpaired)
        };
        return Some(TakeoutCardProjection {
            tone: TakeoutCardTone::Normal,
            heading: strings.text("linux.window.takeoutphotos.heading"),
            lines: vec![strings.text(key)],
            input_items: Vec::new(),
            detail_summary: None,
            detail_rows: Vec::new(),
            progress_fraction: None,
            progress_indeterminate: false,
            empty_selection: None,
            buttons: Vec::new(),
        });
    }
    let blocked = !doc.service_available || doc.availability != TakeoutPhotosAvailability::Ready;
    let effective = doc.effective_availability();
    let mut lines = vec![strings.text("linux.window.takeoutphotos.prescan.disclosure")];
    let mut buttons = Vec::new();

    if blocked {
        if effective == TakeoutPhotosAvailability::JournalUnsupported {
            lines.push(strings.text("linux.window.takeoutphotos.unsupported.heading"));
            lines.push(strings.text("linux.window.takeoutphotos.unsupported.body"));
            buttons.push(TakeoutButtonSpec {
                label: strings.text("linux.window.takeoutphotos.action.openupdates"),
                style: TakeoutButtonStyle::Secondary,
                enabled: true,
                action: TakeoutUiAction::OpenUpdates,
                a11y_label: None,
            });
        } else {
            lines.push(strings.text(availability_line_key(effective)));
            if matches!(
                effective,
                TakeoutPhotosAvailability::JournalOffline
                    | TakeoutPhotosAvailability::ServiceUnavailable
            ) {
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.action.tryagain"),
                    style: TakeoutButtonStyle::Secondary,
                    enabled: true,
                    action: TakeoutUiAction::Backend {
                        action: "retry_run",
                        id: String::new(),
                    },
                    a11y_label: None,
                });
            }
        }
    }

    buttons.push(TakeoutButtonSpec {
        label: strings.text("linux.window.takeoutphotos.action.choosearchives"),
        style: TakeoutButtonStyle::Secondary,
        enabled: !blocked,
        action: TakeoutUiAction::PickArchives("pick_archives"),
        a11y_label: None,
    });
    buttons.push(TakeoutButtonSpec {
        label: strings.text("linux.window.takeoutphotos.action.choosefolder"),
        style: TakeoutButtonStyle::Secondary,
        enabled: !blocked,
        action: TakeoutUiAction::PickFolder,
        a11y_label: None,
    });
    lines.push(strings.text("linux.window.takeoutphotos.picker.helper"));

    let detail_rows = [
        "linux.window.takeoutphotos.how.b1",
        "linux.window.takeoutphotos.how.b2",
        "linux.window.takeoutphotos.how.b3",
        "linux.window.takeoutphotos.how.b4",
        "linux.window.takeoutphotos.how.b5",
        "linux.window.takeoutphotos.how.b6",
        "linux.window.takeoutphotos.how.b7",
    ]
    .into_iter()
    .map(|k| strings.text(k))
    .collect();

    Some(TakeoutCardProjection {
        tone: TakeoutCardTone::Normal,
        heading: strings.text("linux.window.takeoutphotos.heading"),
        lines,
        input_items: Vec::new(),
        detail_summary: Some(strings.text("linux.window.takeoutphotos.how.trigger")),
        detail_rows,
        progress_fraction: None,
        progress_indeterminate: false,
        empty_selection: None,
        buttons,
    })
}

/// Pure headless projection of the active-run card (shown when `doc.phase != Idle`).
pub fn project_active_card(
    doc: &TakeoutPhotosDocument,
    strings: &TakeoutPhotosStrings,
    confirming_cancel: bool,
) -> Option<TakeoutCardProjection> {
    match &doc.phase {
        TakeoutPhotosPhase::Idle => None,
        TakeoutPhotosPhase::Preparing {
            input_kind,
            items,
            total_bytes,
            has_tgz,
            unknown_total_parts,
            blocking_issue,
            ..
        } => {
            let mut lines = Vec::new();
            if let Some(mark) = &doc.destination_mark {
                lines.push(format!(
                    "{}: {}",
                    strings.text("linux.window.takeoutphotos.destination"),
                    mark.words
                ));
            }
            lines.push(strings.text("linux.window.takeoutphotos.prescan.disclosure"));
            if *input_kind == TakeoutInputKind::Folder {
                if let Some(folder) = items
                    .first()
                    .map(|i| i.display_name.trim())
                    .filter(|name| !name.is_empty())
                {
                    lines.push(strings.msg(
                        "linux.window.takeoutphotos.preparing.folder",
                        &[("folder", folder.to_owned())],
                    ));
                }
            } else if !items.is_empty()
                && let Some(bytes) = *total_bytes
            {
                let size = format_byte_size(bytes);
                lines.push(strings.plural_with(
                    "linux.window.takeoutphotos.preparing.archives",
                    items.len() as u64,
                    &[("size", size)],
                ));
            }
            if *has_tgz && !items.is_empty() {
                lines.push(strings.text("linux.window.takeoutphotos.preparing.tgznote"));
            }
            if *input_kind == TakeoutInputKind::Archives
                && *unknown_total_parts
                && blocking_issue.is_none()
            {
                let mut part_nums: Vec<u32> = items.iter().filter_map(|i| i.part_number).collect();
                part_nums.sort_unstable();
                if !part_nums.is_empty() {
                    let parts = part_nums
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    lines.push(strings.cardinal_with(
                        "linux.window.takeoutphotos.preparing.unknowntotal",
                        part_nums.len() as u64,
                        &[("parts", parts)],
                    ));
                }
            }

            let mut buttons = Vec::new();
            let mut tone = TakeoutCardTone::Normal;
            if let Some(issue) = blocking_issue {
                tone = TakeoutCardTone::Attention;
                match issue {
                    TakeoutPreparingIssue::MissingParts(nums) => {
                        let list = nums
                            .iter()
                            .map(u32::to_string)
                            .collect::<Vec<_>>()
                            .join(", ");
                        let singular = nums.len() == 1;
                        lines.push(strings.msg(
                            if singular {
                                "linux.window.takeoutphotos.issue.gap.headingsingular"
                            } else {
                                "linux.window.takeoutphotos.issue.gap.headingplural"
                            },
                            &[("missing", list.clone())],
                        ));
                        lines.push(strings.msg(
                            if singular {
                                "linux.window.takeoutphotos.issue.gap.bodysingular"
                            } else {
                                "linux.window.takeoutphotos.issue.gap.bodyplural"
                            },
                            &[("missing", list)],
                        ));
                        buttons.push(TakeoutButtonSpec {
                            label: strings
                                .text("linux.window.takeoutphotos.action.addmissingparts"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickArchives("add_more_parts"),
                            a11y_label: None,
                        });
                    }
                    TakeoutPreparingIssue::MixedSeries => {
                        lines.push(strings.text("linux.window.takeoutphotos.issue.mixed.heading"));
                        lines.push(strings.text("linux.window.takeoutphotos.issue.mixed.body"));
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosearchives"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickArchives("pick_archives"),
                            a11y_label: None,
                        });
                    }
                    TakeoutPreparingIssue::CloudPlaceholder { count } => {
                        lines.push(
                            strings
                                .plural("linux.window.takeoutphotos.issue.cloud.heading", *count),
                        );
                        lines.push(strings.text("linux.window.takeoutphotos.issue.cloud.body"));
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosearchives"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickArchives("pick_archives"),
                            a11y_label: None,
                        });
                    }
                    TakeoutPreparingIssue::NotPhotosExport {
                        suggested_ordinary_kind,
                    } => {
                        lines.push(
                            strings.text("linux.window.takeoutphotos.issue.notphotos.heading"),
                        );
                        if let Some(kind) = suggested_ordinary_kind {
                            lines.push(strings.msg(
                                "linux.window.takeoutphotos.issue.notphotos.bodysuggested",
                                &[("kind", kind.clone())],
                            ));
                        } else {
                            lines.push(
                                strings.text("linux.window.takeoutphotos.issue.notphotos.body"),
                            );
                        }
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosearchives"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickArchives("pick_archives"),
                            a11y_label: None,
                        });
                    }
                    TakeoutPreparingIssue::UnsupportedLocation => {
                        lines.push(
                            strings.text("linux.window.takeoutphotos.issue.location.heading"),
                        );
                        lines.push(strings.text("linux.window.takeoutphotos.issue.location.body"));
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosefolder"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickFolder,
                            a11y_label: None,
                        });
                    }
                    TakeoutPreparingIssue::UnreadableInput => {
                        lines.push(
                            strings.text("linux.window.takeoutphotos.issue.unreadable.heading"),
                        );
                        lines
                            .push(strings.text("linux.window.takeoutphotos.issue.unreadable.body"));
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosearchives"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickArchives("pick_archives"),
                            a11y_label: None,
                        });
                    }
                    TakeoutPreparingIssue::PickerLimit => {
                        lines.push(
                            strings.text("linux.window.takeoutphotos.issue.pickerlimit.heading"),
                        );
                        lines.push(
                            strings.text("linux.window.takeoutphotos.issue.pickerlimit.body"),
                        );
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosearchives"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickArchives("pick_archives"),
                            a11y_label: None,
                        });
                    }
                }
                let dismiss_key = if matches!(issue, TakeoutPreparingIssue::PickerLimit) {
                    "linux.window.takeoutphotos.action.close"
                } else {
                    "linux.window.takeoutphotos.action.cancel"
                };
                buttons.push(TakeoutButtonSpec {
                    label: strings.text(dismiss_key),
                    style: TakeoutButtonStyle::Quiet,
                    enabled: true,
                    action: TakeoutUiAction::Backend {
                        action: "dismiss_run",
                        id: String::new(),
                    },
                    a11y_label: None,
                });
            } else {
                let effective = doc.effective_availability();
                if effective != TakeoutPhotosAvailability::Ready {
                    lines.push(strings.text(availability_line_key(effective)));
                    if effective == TakeoutPhotosAvailability::JournalUnsupported {
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.openupdates"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::OpenUpdates,
                            a11y_label: None,
                        });
                    }
                }
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.action.scanexport"),
                    style: TakeoutButtonStyle::Primary,
                    enabled: doc.can_start_scan(),
                    action: TakeoutUiAction::Backend {
                        action: "start_scan",
                        id: String::new(),
                    },
                    a11y_label: None,
                });
                if *input_kind == TakeoutInputKind::Archives {
                    buttons.push(TakeoutButtonSpec {
                        label: strings.text("linux.window.takeoutphotos.action.addmoreparts"),
                        style: TakeoutButtonStyle::Secondary,
                        enabled: true,
                        action: TakeoutUiAction::PickArchives("add_more_parts"),
                        a11y_label: None,
                    });
                } else {
                    buttons.push(TakeoutButtonSpec {
                        label: strings
                            .text("linux.window.takeoutphotos.action.chooseanotherfolder"),
                        style: TakeoutButtonStyle::Secondary,
                        enabled: true,
                        action: TakeoutUiAction::PickFolder,
                        a11y_label: None,
                    });
                }
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.action.cancel"),
                    style: TakeoutButtonStyle::Quiet,
                    enabled: true,
                    action: TakeoutUiAction::Backend {
                        action: "dismiss_run",
                        id: String::new(),
                    },
                    a11y_label: None,
                });
            }

            let input_items = items
                .iter()
                .map(|item| TakeoutInputItemSpec {
                    id: item.id.clone(),
                    display_name: item.display_name.clone(),
                    size_display: item.size_bytes.map(format_byte_size),
                    remove_button: (*input_kind == TakeoutInputKind::Archives).then(|| {
                        TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.remove"),
                            style: TakeoutButtonStyle::Quiet,
                            enabled: true,
                            action: TakeoutUiAction::Backend {
                                action: "remove_input_item",
                                id: item.id.clone(),
                            },
                            a11y_label: Some(strings.msg(
                                "linux.window.takeoutphotos.action.removea11y",
                                &[("name", item.display_name.clone())],
                            )),
                        }
                    }),
                })
                .collect();

            Some(TakeoutCardProjection {
                tone,
                heading: strings.text("linux.window.takeoutphotos.heading"),
                lines,
                input_items,
                detail_summary: None,
                detail_rows: Vec::new(),
                progress_fraction: None,
                progress_indeterminate: false,
                empty_selection: None,
                buttons,
            })
        }
        TakeoutPhotosPhase::Scanning {
            stage,
            input_kind,
            parts_done,
            parts_total,
            items_checked,
            photos_found,
            unsupported_format_skipped,
            unreadable_skipped,
            fraction,
            can_cancel,
            ..
        } => {
            let selecting = *stage == TakeoutScanningStage::SelectingInJournal;
            let mut lines = vec![strings.text(if selecting {
                "linux.window.takeoutphotos.scan.selectingdetail"
            } else {
                "linux.window.takeoutphotos.scan.localdetail"
            })];
            let mut counters = Vec::new();
            if !selecting && *input_kind == TakeoutInputKind::Archives && *parts_total > 1 {
                counters.push(strings.msg(
                    "linux.window.takeoutphotos.scan.partcounter",
                    &[
                        ("done", parts_done.to_string()),
                        ("total", parts_total.to_string()),
                    ],
                ));
            }
            counters
                .push(strings.plural("linux.window.takeoutphotos.scan.photosfound", *photos_found));
            if *items_checked > *photos_found {
                counters.push(strings.plural(
                    "linux.window.takeoutphotos.scan.photoschecked",
                    *items_checked,
                ));
            }
            lines.push(counters.join(" · "));
            if *unsupported_format_skipped > 0 {
                lines.push(strings.plural(
                    "linux.window.takeoutphotos.scan.unsupportedskipped",
                    *unsupported_format_skipped,
                ));
            }
            if *unreadable_skipped > 0 {
                lines.push(strings.plural(
                    "linux.window.takeoutphotos.scan.unreadableskipped",
                    *unreadable_skipped,
                ));
            }
            let mut buttons = Vec::new();
            if *can_cancel {
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.action.cancelscan"),
                    style: TakeoutButtonStyle::Quiet,
                    enabled: true,
                    action: TakeoutUiAction::Backend {
                        action: "cancel_run",
                        id: String::new(),
                    },
                    a11y_label: None,
                });
            }
            Some(TakeoutCardProjection {
                tone: TakeoutCardTone::Normal,
                heading: strings.text(if selecting {
                    "linux.window.takeoutphotos.scan.selectingheading"
                } else {
                    "linux.window.takeoutphotos.scan.localheading"
                }),
                lines,
                input_items: Vec::new(),
                detail_summary: None,
                detail_rows: Vec::new(),
                progress_fraction: *fraction,
                progress_indeterminate: fraction.is_none(),
                empty_selection: None,
                buttons,
            })
        }
        TakeoutPhotosPhase::ReadyToReview {
            review_id,
            can_cancel,
            resuming,
            ..
        } => {
            let open_enabled = doc.can_open_review();
            let valid_id = review_id
                .as_deref()
                .filter(|id| is_valid_review_id(id))
                .unwrap_or("")
                .to_owned();
            let mut buttons = vec![TakeoutButtonSpec {
                label: strings.text("linux.window.takeoutphotos.action.openreview"),
                style: TakeoutButtonStyle::Primary,
                enabled: open_enabled,
                action: TakeoutUiAction::Backend {
                    action: "open_review",
                    id: valid_id,
                },
                a11y_label: None,
            }];
            if *can_cancel {
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.action.cancelimport"),
                    style: TakeoutButtonStyle::Quiet,
                    enabled: true,
                    action: TakeoutUiAction::Backend {
                        action: "cancel_run",
                        id: String::new(),
                    },
                    a11y_label: None,
                });
            }
            Some(TakeoutCardProjection {
                tone: TakeoutCardTone::Review,
                heading: strings.text(if *resuming {
                    "linux.window.takeoutphotos.review.headingresuming"
                } else {
                    "linux.window.takeoutphotos.review.heading"
                }),
                lines: vec![strings.text(if *resuming {
                    "linux.window.takeoutphotos.review.bodyresuming"
                } else {
                    "linux.window.takeoutphotos.review.body"
                })],
                input_items: Vec::new(),
                detail_summary: None,
                detail_rows: Vec::new(),
                progress_fraction: None,
                progress_indeterminate: false,
                empty_selection: None,
                buttons,
            })
        }
        TakeoutPhotosPhase::Transferring {
            has_tgz,
            chosen_total,
            receipts,
            pending_to_deliver,
            skipped_unsupported_format,
            skipped_unreadable,
            can_cancel,
            ..
        } => {
            let received = receipts.received.unwrap_or(0);
            let matched = receipts.matched_on_receipt.unwrap_or(0);
            let suppressed = receipts.suppressed_at_receipt.unwrap_or(0);
            let left_out = receipts.left_out_at_receipt.unwrap_or(0);
            let done = receipts.done_total();
            let mixed = matched > 0 || suppressed > 0 || left_out > 0;
            let frac = if *chosen_total > 0 {
                Some((done as f64 / *chosen_total as f64).clamp(0.0, 1.0))
            } else {
                Some(0.0)
            };

            let mut lines = vec![strings.cardinal_with(
                if mixed {
                    "linux.window.takeoutphotos.transfer.progressfinished"
                } else {
                    "linux.window.takeoutphotos.transfer.progressarrived"
                },
                *chosen_total,
                &[
                    (
                        "doneDisplay",
                        (if mixed { done } else { received }).to_string(),
                    ),
                    ("totalDisplay", chosen_total.to_string()),
                ],
            )];
            if mixed && received > 0 {
                lines.push(strings.plural("linux.window.takeoutphotos.transfer.arrived", received));
            }
            if matched > 0 {
                lines.push(strings.plural("linux.window.takeoutphotos.transfer.linked", matched));
            }
            if suppressed > 0 {
                lines.push(
                    strings.plural("linux.window.takeoutphotos.recap.suppressed", suppressed),
                );
            }
            if left_out > 0 {
                lines.push(strings.plural("linux.window.takeoutphotos.recap.leftout", left_out));
            }
            lines.push(strings.text("linux.window.takeoutphotos.transfer.availability"));
            if *has_tgz {
                lines.push(strings.text("linux.window.takeoutphotos.transfer.tgznote"));
            }
            if *skipped_unsupported_format > 0 {
                lines.push(strings.plural(
                    "linux.window.takeoutphotos.transfer.unsupportedskipped",
                    *skipped_unsupported_format,
                ));
            }
            if *skipped_unreadable > 0 {
                lines.push(strings.plural(
                    "linux.window.takeoutphotos.transfer.unreadableskipped",
                    *skipped_unreadable,
                ));
            }

            let mut buttons = Vec::new();
            if confirming_cancel && receipts.any_positive() {
                lines.push(strings.text("linux.window.takeoutphotos.cancelconfirm.heading"));
                lines.push(strings.text("linux.window.takeoutphotos.cancelconfirm.untouched"));
                if received > 0 {
                    lines.push(strings.plural(
                        "linux.window.takeoutphotos.cancelconfirm.received",
                        received,
                    ));
                }
                if matched > 0 {
                    lines.push(
                        strings.plural("linux.window.takeoutphotos.cancelconfirm.matched", matched),
                    );
                }
                let rem = pending_to_deliver.unwrap_or_else(|| chosen_total.saturating_sub(done));
                if rem > 0 {
                    lines.push(
                        strings.plural("linux.window.takeoutphotos.cancelconfirm.remaining", rem),
                    );
                }
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.cancelconfirm.stop"),
                    style: TakeoutButtonStyle::Danger,
                    enabled: true,
                    action: TakeoutUiAction::Backend {
                        action: "cancel_run",
                        id: String::new(),
                    },
                    a11y_label: None,
                });
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.cancelconfirm.keepgoing"),
                    style: TakeoutButtonStyle::Secondary,
                    enabled: true,
                    action: TakeoutUiAction::KeepGoing,
                    a11y_label: None,
                });
            } else if *can_cancel {
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.action.cancelimport"),
                    style: TakeoutButtonStyle::Quiet,
                    enabled: true,
                    action: if receipts.any_positive() {
                        TakeoutUiAction::PromptCancelConfirm
                    } else {
                        TakeoutUiAction::Backend {
                            action: "cancel_run",
                            id: String::new(),
                        }
                    },
                    a11y_label: None,
                });
            }

            Some(TakeoutCardProjection {
                tone: TakeoutCardTone::Normal,
                heading: strings.text("linux.window.takeoutphotos.transfer.heading"),
                lines,
                input_items: Vec::new(),
                detail_summary: None,
                detail_rows: Vec::new(),
                progress_fraction: frac,
                progress_indeterminate: false,
                empty_selection: None,
                buttons,
            })
        }
        TakeoutPhotosPhase::Interrupted {
            input_kind,
            stage_before_interrupt,
            reason,
            error_message,
            chosen_total,
            receipts,
            remaining_count,
            auto_resumes_when_online,
            can_resume_in_place,
            ..
        } => {
            let mut lines = Vec::new();
            let mut buttons = Vec::new();
            let mut tone = TakeoutCardTone::Normal;
            let resume_pick = if *input_kind == Some(TakeoutInputKind::Folder) {
                TakeoutUiAction::PickFolder
            } else {
                TakeoutUiAction::PickArchives("relocate_export")
            };

            if *stage_before_interrupt == TakeoutInterruptStage::Scanning
                && matches!(
                    reason,
                    TakeoutInterruptReason::JournalOffline | TakeoutInterruptReason::AppRestarted
                )
            {
                lines.push(strings.text("linux.window.takeoutphotos.interrupted.scanbody"));
                if *can_resume_in_place {
                    buttons.push(TakeoutButtonSpec {
                        label: strings.text("linux.window.takeoutphotos.action.scanagain"),
                        style: TakeoutButtonStyle::Secondary,
                        enabled: true,
                        action: TakeoutUiAction::Backend {
                            action: "rescan_to_resume",
                            id: String::new(),
                        },
                        a11y_label: None,
                    });
                }
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.action.dismiss"),
                    style: TakeoutButtonStyle::Quiet,
                    enabled: true,
                    action: TakeoutUiAction::Backend {
                        action: "dismiss_run",
                        id: String::new(),
                    },
                    a11y_label: None,
                });
                return Some(TakeoutCardProjection {
                    tone,
                    heading: strings.text("linux.window.takeoutphotos.interrupted.scanheading"),
                    lines,
                    input_items: Vec::new(),
                    detail_summary: None,
                    detail_rows: Vec::new(),
                    progress_fraction: None,
                    progress_indeterminate: false,
                    empty_selection: None,
                    buttons,
                });
            }

            let heading = match reason {
                TakeoutInterruptReason::JournalOffline => {
                    append_recap_lines(&mut lines, strings, receipts, true);
                    lines.push(strings.text(if *auto_resumes_when_online {
                        "linux.window.takeoutphotos.interrupted.offlineautobody"
                    } else if *can_resume_in_place {
                        "linux.window.takeoutphotos.interrupted.offlinemanualinplacebody"
                    } else {
                        "linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody"
                    }));
                    if !*auto_resumes_when_online {
                        buttons.push(if *can_resume_in_place {
                            TakeoutButtonSpec {
                                label: strings
                                    .text("linux.window.takeoutphotos.action.rescantoresume"),
                                style: TakeoutButtonStyle::Secondary,
                                enabled: true,
                                action: TakeoutUiAction::Backend {
                                    action: "rescan_to_resume",
                                    id: String::new(),
                                },
                                a11y_label: None,
                            }
                        } else {
                            TakeoutButtonSpec {
                                label: strings
                                    .text("linux.window.takeoutphotos.action.chooseexporttoresume"),
                                style: TakeoutButtonStyle::Secondary,
                                enabled: true,
                                action: resume_pick,
                                a11y_label: None,
                            }
                        });
                    }
                    strings.text(if *auto_resumes_when_online {
                        "linux.window.takeoutphotos.interrupted.offlineautoheading"
                    } else {
                        "linux.window.takeoutphotos.interrupted.offlinemanualheading"
                    })
                }
                TakeoutInterruptReason::AppRestarted => {
                    let h = if let (Some(total), true) = (*chosen_total, receipts.any_known()) {
                        append_recap_lines(&mut lines, strings, receipts, true);
                        let rem = remaining_count
                            .unwrap_or_else(|| total.saturating_sub(receipts.done_total()));
                        lines.push(strings.plural(
                            if *can_resume_in_place {
                                "linux.window.takeoutphotos.interrupted.restartbodyinplace"
                            } else {
                                "linux.window.takeoutphotos.interrupted.restartbodyrechoose"
                            },
                            rem,
                        ));
                        strings.cardinal_with(
                            "linux.window.takeoutphotos.interrupted.restartheadingcounts",
                            total,
                            &[
                                ("doneDisplay", receipts.done_total().to_string()),
                                ("totalDisplay", total.to_string()),
                            ],
                        )
                    } else {
                        lines.push(
                            strings
                                .text("linux.window.takeoutphotos.interrupted.restartbodyunknown"),
                        );
                        strings.text("linux.window.takeoutphotos.interrupted.restartheadingplain")
                    };
                    if *can_resume_in_place {
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.rescantoresume"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::Backend {
                                action: "rescan_to_resume",
                                id: String::new(),
                            },
                            a11y_label: None,
                        });
                    } else {
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosearchives"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickArchives("relocate_export"),
                            a11y_label: None,
                        });
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosefolder"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickFolder,
                            a11y_label: None,
                        });
                    }
                    h
                }
                TakeoutInterruptReason::SourceMissing => {
                    tone = TakeoutCardTone::Attention;
                    append_recap_lines(&mut lines, strings, receipts, true);
                    lines.push(strings.text("linux.window.takeoutphotos.interrupted.missingbody"));
                    buttons.push(TakeoutButtonSpec {
                        label: strings.text("linux.window.takeoutphotos.action.locateexport"),
                        style: TakeoutButtonStyle::Secondary,
                        enabled: true,
                        action: resume_pick,
                        a11y_label: None,
                    });
                    strings.text("linux.window.takeoutphotos.interrupted.missingheading")
                }
                TakeoutInterruptReason::SourceChanged => {
                    tone = TakeoutCardTone::Attention;
                    if *stage_before_interrupt == TakeoutInterruptStage::Transferring {
                        append_recap_lines(&mut lines, strings, receipts, true);
                        lines
                            .push(strings.text(
                                "linux.window.takeoutphotos.interrupted.changedtransferbody",
                            ));
                    } else {
                        lines.push(
                            strings.text("linux.window.takeoutphotos.interrupted.changedscanbody"),
                        );
                    }
                    let fresh_action = if *input_kind == Some(TakeoutInputKind::Folder) {
                        TakeoutUiAction::PickFolder
                    } else {
                        TakeoutUiAction::PickArchives("pick_archives")
                    };
                    buttons.push(TakeoutButtonSpec {
                        label: strings.text("linux.window.takeoutphotos.action.startfreshscan"),
                        style: TakeoutButtonStyle::Secondary,
                        enabled: true,
                        action: fresh_action,
                        a11y_label: None,
                    });
                    strings.text("linux.window.takeoutphotos.interrupted.changedheading")
                }
                TakeoutInterruptReason::JournalError => {
                    tone = TakeoutCardTone::Attention;
                    append_recap_lines(&mut lines, strings, receipts, true);
                    if let Some(msg) = error_message {
                        lines.push(strings.msg(
                            if *can_resume_in_place {
                                "linux.window.takeoutphotos.interrupted.errorbodyinplacemsg"
                            } else {
                                "linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg"
                            },
                            &[("errorMessage", msg.clone())],
                        ));
                    } else {
                        lines.push(strings.text(if *can_resume_in_place {
                            "linux.window.takeoutphotos.interrupted.errorbodyinplace"
                        } else {
                            "linux.window.takeoutphotos.interrupted.errorbodyrechoose"
                        }));
                    }
                    buttons.push(if *can_resume_in_place {
                        TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.rescantoresume"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::Backend {
                                action: "rescan_to_resume",
                                id: String::new(),
                            },
                            a11y_label: None,
                        }
                    } else {
                        TakeoutButtonSpec {
                            label: strings
                                .text("linux.window.takeoutphotos.action.chooseexporttoresume"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: resume_pick,
                            a11y_label: None,
                        }
                    });
                    strings.text("linux.window.takeoutphotos.interrupted.restartheadingplain")
                }
            };

            buttons.push(TakeoutButtonSpec {
                label: strings.text("linux.window.takeoutphotos.action.stophere"),
                style: TakeoutButtonStyle::Quiet,
                enabled: true,
                action: TakeoutUiAction::Backend {
                    action: "dismiss_run",
                    id: String::new(),
                },
                a11y_label: None,
            });

            Some(TakeoutCardProjection {
                tone,
                heading,
                lines,
                input_items: Vec::new(),
                detail_summary: None,
                detail_rows: Vec::new(),
                progress_fraction: None,
                progress_indeterminate: false,
                empty_selection: None,
                buttons,
            })
        }
        TakeoutPhotosPhase::Cancelled {
            receipts,
            import_id,
            ..
        } => {
            let partial = receipts.any_positive();
            let mut lines = Vec::new();
            if partial {
                if let Some(r) = receipts.received.filter(|&n| n > 0) {
                    lines.push(strings.plural("linux.window.takeoutphotos.cancelled.received", r));
                }
                if let Some(m) = receipts.matched_on_receipt.filter(|&n| n > 0) {
                    lines.push(strings.plural("linux.window.takeoutphotos.recap.matched", m));
                }
                if let Some(s) = receipts.suppressed_at_receipt.filter(|&n| n > 0) {
                    lines.push(strings.plural("linux.window.takeoutphotos.recap.suppressed", s));
                }
                if let Some(l) = receipts.left_out_at_receipt.filter(|&n| n > 0) {
                    lines.push(strings.plural("linux.window.takeoutphotos.recap.leftout", l));
                }
                lines.push(strings.text("linux.window.takeoutphotos.cancelled.nomore"));
            } else {
                lines.push(strings.text("linux.window.takeoutphotos.cancelled.bodynone"));
            }
            let mut buttons = Vec::new();
            if let Some(id) = import_id {
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.action.viewinjournal"),
                    style: TakeoutButtonStyle::Secondary,
                    enabled: true,
                    action: TakeoutUiAction::OpenImport(id.clone()),
                    a11y_label: None,
                });
            }
            buttons.push(TakeoutButtonSpec {
                label: strings.text("linux.window.takeoutphotos.action.done"),
                style: TakeoutButtonStyle::Quiet,
                enabled: true,
                action: TakeoutUiAction::Backend {
                    action: "dismiss_run",
                    id: String::new(),
                },
                a11y_label: None,
            });
            Some(TakeoutCardProjection {
                tone: TakeoutCardTone::Normal,
                heading: strings.text(if partial {
                    "linux.window.takeoutphotos.cancelled.stoppedheading"
                } else {
                    "linux.window.takeoutphotos.cancelled.heading"
                }),
                lines,
                input_items: Vec::new(),
                detail_summary: None,
                detail_rows: Vec::new(),
                progress_fraction: None,
                progress_indeterminate: false,
                empty_selection: None,
                buttons,
            })
        }
        TakeoutPhotosPhase::Completed {
            import_id,
            scanned_total,
            receipts,
            locally_collapsed_copies,
            skipped_unsupported_format,
            skipped_unreadable,
            left_out_total,
            earliest_date,
            latest_date,
        } => {
            let received = receipts.received.unwrap_or(0);
            let matched = receipts.matched_on_receipt.unwrap_or(0);
            let suppressed = receipts.suppressed_at_receipt.unwrap_or(0);
            let left_out = receipts.left_out_at_receipt.unwrap_or(0);

            if !receipts.any_positive() {
                let kind = classify_empty_selection(
                    *scanned_total,
                    *skipped_unsupported_format,
                    *skipped_unreadable,
                );
                let mut lines = Vec::new();
                let heading = match kind {
                    TakeoutEmptySelectionKind::NoPhotosFound => {
                        lines.push(strings.text("linux.window.takeoutphotos.empty.nophotos.body"));
                        strings.text("linux.window.takeoutphotos.empty.nophotos.heading")
                    }
                    TakeoutEmptySelectionKind::NoEligiblePhotos => {
                        lines
                            .push(strings.text("linux.window.takeoutphotos.empty.noeligible.body"));
                        if *skipped_unsupported_format > 0 {
                            lines.push(strings.plural(
                                "linux.window.takeoutphotos.transfer.unsupportedskipped",
                                *skipped_unsupported_format,
                            ));
                        }
                        if *skipped_unreadable > 0 {
                            lines.push(strings.plural(
                                "linux.window.takeoutphotos.transfer.unreadableskipped",
                                *skipped_unreadable,
                            ));
                        }
                        strings.text("linux.window.takeoutphotos.empty.noeligible.heading")
                    }
                    TakeoutEmptySelectionKind::NoMemorablePhotos => {
                        lines.push(strings.plural(
                            "linux.window.takeoutphotos.empty.nomemorable.body",
                            scanned_total.unwrap_or(0),
                        ));
                        if *skipped_unsupported_format > 0 {
                            lines.push(strings.plural(
                                "linux.window.takeoutphotos.transfer.unsupportedskipped",
                                *skipped_unsupported_format,
                            ));
                        }
                        if *skipped_unreadable > 0 {
                            lines.push(strings.plural(
                                "linux.window.takeoutphotos.transfer.unreadableskipped",
                                *skipped_unreadable,
                            ));
                        }
                        if *locally_collapsed_copies > 0 {
                            lines.push(strings.plural(
                                "linux.window.takeoutphotos.completed.localdups",
                                *locally_collapsed_copies,
                            ));
                        }
                        strings.text("linux.window.takeoutphotos.empty.nomemorable.heading")
                    }
                };
                return Some(TakeoutCardProjection {
                    tone: TakeoutCardTone::Normal,
                    heading,
                    lines,
                    input_items: Vec::new(),
                    detail_summary: None,
                    detail_rows: Vec::new(),
                    progress_fraction: None,
                    progress_indeterminate: false,
                    empty_selection: Some(kind),
                    buttons: vec![TakeoutButtonSpec {
                        label: strings.text("linux.window.takeoutphotos.action.done"),
                        style: TakeoutButtonStyle::Secondary,
                        enabled: true,
                        action: TakeoutUiAction::Backend {
                            action: "dismiss_run",
                            id: String::new(),
                        },
                        a11y_label: None,
                    }],
                });
            }

            let mut lines = Vec::new();
            let heading = if received == 0 && matched == 0 {
                if suppressed > 0 && left_out == 0 {
                    lines.push(strings.plural(
                        "linux.window.takeoutphotos.completed.stayedout.allsuppressed",
                        suppressed,
                    ));
                } else if left_out > 0 && suppressed == 0 {
                    lines.push(strings.plural(
                        "linux.window.takeoutphotos.completed.stayedout.allleftout",
                        left_out,
                    ));
                } else {
                    lines.push(
                        strings.plural("linux.window.takeoutphotos.recap.suppressed", suppressed),
                    );
                    lines
                        .push(strings.plural("linux.window.takeoutphotos.recap.leftout", left_out));
                }
                strings.text("linux.window.takeoutphotos.completed.stayedout.heading")
            } else if received == 0 && matched > 0 {
                if suppressed == 0 && left_out == 0 {
                    lines.push(strings.plural(
                        "linux.window.takeoutphotos.completed.matched.allbody",
                        matched,
                    ));
                } else {
                    lines.push(strings.plural(
                        "linux.window.takeoutphotos.completed.matched.partialbody",
                        matched,
                    ));
                    if suppressed > 0 {
                        lines.push(strings.plural(
                            "linux.window.takeoutphotos.completed.othersuppressed",
                            suppressed,
                        ));
                    }
                    if left_out > 0 {
                        lines.push(strings.plural(
                            "linux.window.takeoutphotos.completed.otherleftout",
                            left_out,
                        ));
                    }
                }
                strings.text("linux.window.takeoutphotos.completed.matched.heading")
            } else {
                if received > 1
                    && let (Some(e), Some(l)) = (earliest_date.as_deref(), latest_date.as_deref())
                    && e != l
                {
                    lines.push(strings.msg(
                        "linux.window.takeoutphotos.completed.received.span",
                        &[
                            ("display", received.to_string()),
                            ("earliest", e.to_owned()),
                            ("latest", l.to_owned()),
                        ],
                    ));
                } else if let Some(date) = earliest_date.as_deref().or(latest_date.as_deref()) {
                    lines.push(strings.plural_with(
                        "linux.window.takeoutphotos.completed.received.single",
                        received,
                        &[("date", date.to_owned())],
                    ));
                } else {
                    lines.push(strings.plural(
                        "linux.window.takeoutphotos.completed.received.plain",
                        received,
                    ));
                }
                if matched > 0 {
                    lines.push(
                        strings
                            .plural("linux.window.takeoutphotos.completed.othermatched", matched),
                    );
                }
                if suppressed > 0 {
                    lines.push(strings.plural(
                        "linux.window.takeoutphotos.completed.othersuppressed",
                        suppressed,
                    ));
                }
                if left_out > 0 {
                    lines.push(strings.plural(
                        "linux.window.takeoutphotos.completed.otherleftout",
                        left_out,
                    ));
                }
                lines.push(strings.cardinal_with(
                    "linux.window.takeoutphotos.completed.availability",
                    received,
                    &[],
                ));
                strings.text("linux.window.takeoutphotos.completed.received.heading")
            };

            lines.push(strings.text(if received > 0 {
                "linux.window.takeoutphotos.completed.maincopyreceived"
            } else {
                "linux.window.takeoutphotos.completed.maincopyplain"
            }));

            let mut detail_rows = Vec::new();
            if matched > 0 {
                detail_rows
                    .push(strings.plural("linux.window.takeoutphotos.details.linked", matched));
            }
            if suppressed > 0 {
                detail_rows.push(
                    strings.plural("linux.window.takeoutphotos.details.suppressed", suppressed),
                );
            }
            if left_out > 0 {
                detail_rows.push(strings.plural(
                    "linux.window.takeoutphotos.details.leftoutreceipt",
                    left_out,
                ));
            }
            if *locally_collapsed_copies > 0 {
                detail_rows.push(strings.plural(
                    "linux.window.takeoutphotos.details.localdups",
                    *locally_collapsed_copies,
                ));
            }
            if *skipped_unsupported_format > 0 {
                detail_rows.push(strings.plural(
                    "linux.window.takeoutphotos.details.unsupported",
                    *skipped_unsupported_format,
                ));
            }
            if *left_out_total > 0 {
                detail_rows.push(strings.plural(
                    "linux.window.takeoutphotos.details.otherleftout",
                    *left_out_total,
                ));
            }
            if *skipped_unreadable > 0 {
                detail_rows.push(strings.plural(
                    "linux.window.takeoutphotos.details.unreadable",
                    *skipped_unreadable,
                ));
            }

            let mut buttons = Vec::new();
            if let Some(id) = import_id {
                buttons.push(TakeoutButtonSpec {
                    label: strings.text("linux.window.takeoutphotos.action.viewinjournal"),
                    style: TakeoutButtonStyle::Primary,
                    enabled: true,
                    action: TakeoutUiAction::OpenImport(id.clone()),
                    a11y_label: None,
                });
            }
            buttons.push(TakeoutButtonSpec {
                label: strings.text("linux.window.takeoutphotos.action.done"),
                style: TakeoutButtonStyle::Secondary,
                enabled: true,
                action: TakeoutUiAction::Backend {
                    action: "dismiss_run",
                    id: String::new(),
                },
                a11y_label: None,
            });

            Some(TakeoutCardProjection {
                tone: TakeoutCardTone::Normal,
                heading,
                lines,
                input_items: Vec::new(),
                detail_summary: (!detail_rows.is_empty())
                    .then(|| strings.text("linux.window.takeoutphotos.details.summary")),
                detail_rows,
                progress_fraction: None,
                progress_indeterminate: false,
                empty_selection: None,
                buttons,
            })
        }
        TakeoutPhotosPhase::Failed {
            input_kind,
            has_tgz,
            reason,
            error_message,
            receipts,
            import_id,
            can_retry,
        } => {
            let partial = receipts.any_positive();
            let mut lines = Vec::new();
            let mut buttons = Vec::new();
            let add_view_import = |btns: &mut Vec<TakeoutButtonSpec>| {
                if let Some(id) = import_id {
                    btns.push(TakeoutButtonSpec {
                        label: strings.text("linux.window.takeoutphotos.action.viewinjournal"),
                        style: TakeoutButtonStyle::Secondary,
                        enabled: true,
                        action: TakeoutUiAction::OpenImport(id.clone()),
                        a11y_label: None,
                    });
                }
            };

            let heading = match reason {
                TakeoutFailureReason::JournalUnsupported => {
                    lines.push(strings.text("linux.window.takeoutphotos.unsupported.body"));
                    buttons.push(TakeoutButtonSpec {
                        label: strings.text("linux.window.takeoutphotos.action.openupdates"),
                        style: TakeoutButtonStyle::Secondary,
                        enabled: true,
                        action: TakeoutUiAction::OpenUpdates,
                        a11y_label: None,
                    });
                    strings.text("linux.window.takeoutphotos.unsupported.heading")
                }
                TakeoutFailureReason::EncryptedArchive => {
                    lines.push(strings.text("linux.window.takeoutphotos.failed.encrypted.body"));
                    buttons.push(TakeoutButtonSpec {
                        label: strings.text("linux.window.takeoutphotos.action.choosefolder"),
                        style: TakeoutButtonStyle::Secondary,
                        enabled: true,
                        action: TakeoutUiAction::PickFolder,
                        a11y_label: None,
                    });
                    strings.text("linux.window.takeoutphotos.failed.encrypted.heading")
                }
                TakeoutFailureReason::CorruptArchive | TakeoutFailureReason::UnreadableArchive => {
                    if partial {
                        append_recap_lines(&mut lines, strings, receipts, false);
                    }
                    let is_folder = *input_kind == Some(TakeoutInputKind::Folder);
                    if is_folder {
                        lines.push(strings.text(if partial {
                            "linux.window.takeoutphotos.failed.folder.bodypartial"
                        } else {
                            "linux.window.takeoutphotos.failed.folder.body"
                        }));
                        buttons.push(TakeoutButtonSpec {
                            label: strings
                                .text("linux.window.takeoutphotos.action.chooseanotherfolder"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickFolder,
                            a11y_label: None,
                        });
                        add_view_import(&mut buttons);
                        strings.text("linux.window.takeoutphotos.failed.folder.heading")
                    } else {
                        lines.push(strings.text(if partial {
                            "linux.window.takeoutphotos.failed.archive.bodypartial"
                        } else {
                            "linux.window.takeoutphotos.failed.archive.body"
                        }));
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosearchives"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickArchives("pick_archives"),
                            a11y_label: None,
                        });
                        add_view_import(&mut buttons);
                        strings.text("linux.window.takeoutphotos.failed.archive.heading")
                    }
                }
                TakeoutFailureReason::InsufficientSpace => {
                    if partial {
                        append_recap_lines(&mut lines, strings, receipts, false);
                    }
                    lines.push(strings.text(if partial {
                        "linux.window.takeoutphotos.failed.space.bodypartial"
                    } else {
                        "linux.window.takeoutphotos.failed.space.body"
                    }));
                    if *can_retry {
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.tryagain"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::Backend {
                                action: "retry_run",
                                id: String::new(),
                            },
                            a11y_label: None,
                        });
                    }
                    add_view_import(&mut buttons);
                    strings.text("linux.window.takeoutphotos.failed.space.heading")
                }
                TakeoutFailureReason::Limit => {
                    if partial {
                        append_recap_lines(&mut lines, strings, receipts, false);
                    }
                    if *has_tgz {
                        lines.push(strings.text(if partial {
                            "linux.window.takeoutphotos.failed.limittgz.bodypartial"
                        } else {
                            "linux.window.takeoutphotos.failed.limittgz.body"
                        }));
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosefolder"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickFolder,
                            a11y_label: None,
                        });
                        add_view_import(&mut buttons);
                        strings.text("linux.window.takeoutphotos.failed.limittgz.heading")
                    } else {
                        lines.push(strings.text(if partial {
                            "linux.window.takeoutphotos.failed.limit.bodypartial"
                        } else {
                            "linux.window.takeoutphotos.failed.limit.body"
                        }));
                        if *input_kind == Some(TakeoutInputKind::Folder) {
                            buttons.push(TakeoutButtonSpec {
                                label: strings
                                    .text("linux.window.takeoutphotos.action.chooseanotherfolder"),
                                style: TakeoutButtonStyle::Secondary,
                                enabled: true,
                                action: TakeoutUiAction::PickFolder,
                                a11y_label: None,
                            });
                        } else {
                            buttons.push(TakeoutButtonSpec {
                                label: strings
                                    .text("linux.window.takeoutphotos.action.choosearchives"),
                                style: TakeoutButtonStyle::Secondary,
                                enabled: true,
                                action: TakeoutUiAction::PickArchives("pick_archives"),
                                a11y_label: None,
                            });
                        }
                        add_view_import(&mut buttons);
                        strings.text("linux.window.takeoutphotos.failed.limit.heading")
                    }
                }
                TakeoutFailureReason::NoPhotos => {
                    lines.push(strings.text("linux.window.takeoutphotos.issue.notphotos.body"));
                    if *input_kind == Some(TakeoutInputKind::Folder) {
                        buttons.push(TakeoutButtonSpec {
                            label: strings
                                .text("linux.window.takeoutphotos.action.chooseanotherfolder"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickFolder,
                            a11y_label: None,
                        });
                    } else {
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.choosearchives"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::PickArchives("pick_archives"),
                            a11y_label: None,
                        });
                    }
                    strings.text("linux.window.takeoutphotos.issue.notphotos.heading")
                }
                TakeoutFailureReason::SelectionFailed
                | TakeoutFailureReason::SourceChanged
                | TakeoutFailureReason::Other => {
                    if partial {
                        append_recap_lines(&mut lines, strings, receipts, false);
                    }
                    if let Some(msg) = error_message {
                        lines.push(strings.msg(
                            if partial {
                                "linux.window.takeoutphotos.failed.generic.bodypartialmsg"
                            } else {
                                "linux.window.takeoutphotos.failed.generic.bodymsg"
                            },
                            &[("errorMessage", msg.clone())],
                        ));
                    } else {
                        lines.push(strings.text(if partial {
                            "linux.window.takeoutphotos.failed.generic.bodypartial"
                        } else {
                            "linux.window.takeoutphotos.failed.generic.body"
                        }));
                    }
                    if *can_retry {
                        buttons.push(TakeoutButtonSpec {
                            label: strings.text("linux.window.takeoutphotos.action.tryagain"),
                            style: TakeoutButtonStyle::Secondary,
                            enabled: true,
                            action: TakeoutUiAction::Backend {
                                action: "retry_run",
                                id: String::new(),
                            },
                            a11y_label: None,
                        });
                    }
                    add_view_import(&mut buttons);
                    strings.text("linux.window.takeoutphotos.failed.generic.heading")
                }
            };

            buttons.push(TakeoutButtonSpec {
                label: strings.text("linux.window.takeoutphotos.action.close"),
                style: TakeoutButtonStyle::Quiet,
                enabled: true,
                action: TakeoutUiAction::Backend {
                    action: "dismiss_run",
                    id: String::new(),
                },
                a11y_label: None,
            });

            let tone = match reason {
                TakeoutFailureReason::NoPhotos | TakeoutFailureReason::JournalUnsupported => {
                    TakeoutCardTone::Normal
                }
                _ => TakeoutCardTone::Attention,
            };

            Some(TakeoutCardProjection {
                tone,
                heading,
                lines,
                input_items: Vec::new(),
                detail_summary: None,
                detail_rows: Vec::new(),
                progress_fraction: None,
                progress_indeterminate: false,
                empty_selection: None,
                buttons,
            })
        }
    }
}

fn make_gtk_button(label: &str, a11y_label: Option<&str>) -> gtk::Button {
    if let Some(a11y) = a11y_label {
        let escaped = gtk::glib::markup_escape_text(a11y);
        let interface = format!(
            r#"<interface><object class="GtkButton" id="button">
              <accessibility><property name="label">{escaped}</property></accessibility>
            </object></interface>"#
        );
        let btn: gtk::Button = gtk::Builder::from_string(&interface)
            .object("button")
            .expect("takeout photos labeled button interface names its object");
        if !label.is_empty() {
            btn.set_child(Some(&gtk::Label::new(Some(label))));
        }
        btn.set_tooltip_text(Some(a11y));
        btn
    } else {
        gtk::Button::with_label(label)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JournalSetup {
    Above,
    Here,
}

/// Live GTK4 widget pairing an active-run box (above discovery) and idle card box (below discovery).
#[derive(Clone)]
pub struct TakeoutPhotosWidget {
    active_box: gtk::Box,
    idle_box: gtk::Box,
    strings: TakeoutPhotosStrings,
    on_action: TakeoutActionCallback,
    on_open_import: TakeoutOpenImportCallback,
    on_open_updates: TakeoutOpenUpdatesCallback,
    doc: Rc<RefCell<TakeoutPhotosDocument>>,
    setup: Rc<std::cell::Cell<Option<JournalSetup>>>,
    confirming_cancel: Rc<RefCell<bool>>,
    chooser: Rc<RefCell<Option<gtk::FileChooserNative>>>,
}

/// Computes the next document and cancel-confirmation state from an incoming
/// raw JSON snapshot and returns whether the widget tree needs to re-render.
fn transition_state(
    cur_doc: &TakeoutPhotosDocument,
    cur_confirming: bool,
    raw: Option<&str>,
) -> (TakeoutPhotosDocument, bool, bool) {
    let next_doc = raw
        .map(parse_state)
        .unwrap_or_else(TakeoutPhotosDocument::fail_closed);
    let next_confirming =
        cur_confirming && matches!(next_doc.phase, TakeoutPhotosPhase::Transferring { .. });
    let should_render = next_doc != *cur_doc || next_confirming != cur_confirming;
    (next_doc, next_confirming, should_render)
}

impl TakeoutPhotosWidget {
    pub fn new(
        strings: TakeoutPhotosStrings,
        on_action: TakeoutActionCallback,
        on_open_import: TakeoutOpenImportCallback,
        on_open_updates: TakeoutOpenUpdatesCallback,
    ) -> Self {
        let active_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        active_box.set_visible(false);
        let idle_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        idle_box.set_visible(true);
        let widget = Self {
            active_box,
            idle_box,
            strings,
            on_action,
            on_open_import,
            on_open_updates,
            doc: Rc::new(RefCell::new(TakeoutPhotosDocument::fail_closed())),
            setup: Rc::default(),
            confirming_cancel: Rc::new(RefCell::new(false)),
            chooser: Rc::new(RefCell::new(None)),
        };
        widget.render();
        widget
    }

    pub fn active_widget(&self) -> &gtk::Box {
        &self.active_box
    }

    pub fn idle_widget(&self) -> &gtk::Box {
        &self.idle_box
    }

    pub fn update(&self, raw: Option<&str>, setup: Option<JournalSetup>) {
        let (next_doc, next_confirming, should_render) =
            transition_state(&self.doc.borrow(), *self.confirming_cancel.borrow(), raw);
        // Pairing can change while the service keeps reporting the same idle failure.
        if self.setup.replace(setup) == setup && !should_render {
            return;
        }
        *self.doc.borrow_mut() = next_doc;
        *self.confirming_cancel.borrow_mut() = next_confirming;
        self.render();
    }

    fn clear_box(container: &gtk::Box) {
        while let Some(child) = container.first_child() {
            container.remove(&child);
        }
    }

    fn render(&self) {
        let doc = self.doc.borrow().clone();
        let confirming = *self.confirming_cancel.borrow();

        Self::clear_box(&self.active_box);
        if let Some(proj) = project_active_card(&doc, &self.strings, confirming) {
            self.active_box.append(&self.build_card(&proj));
            self.active_box.set_visible(true);
        } else {
            self.active_box.set_visible(false);
        }

        Self::clear_box(&self.idle_box);
        if let Some(proj) = project_idle_card(&doc, &self.strings, self.setup.get()) {
            self.idle_box.append(&self.build_card(&proj));
            if self.setup.get() == Some(JournalSetup::Here)
                || (self.setup.get().is_none()
                    && doc.availability == TakeoutPhotosAvailability::Unpaired)
            {
                self.idle_box
                    .append(&crate::welcome::journal_gate_buttons());
            }
            self.idle_box.set_visible(true);
        } else {
            self.idle_box.set_visible(false);
        }
    }

    fn build_card(&self, proj: &TakeoutCardProjection) -> gtk::Box {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("sol-takeout-photos-card");
        match proj.tone {
            TakeoutCardTone::Normal => {}
            TakeoutCardTone::Review => card.add_css_class("sol-tp-review"),
            TakeoutCardTone::Attention => card.add_css_class("sol-tp-attention"),
        }

        let heading = gtk::Label::new(Some(&proj.heading));
        crate::format::wrap_label(&heading);
        heading.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        heading.set_xalign(0.0);
        heading.set_halign(gtk::Align::Fill);
        heading.set_hexpand(true);
        heading.set_max_width_chars(56);
        heading.add_css_class("sol-ink");
        heading.add_css_class("sol-tp-heading");
        card.append(&heading);

        if proj.progress_fraction.is_some() || proj.progress_indeterminate {
            let bar = gtk::ProgressBar::new();
            bar.add_css_class("sol-import-progress");
            if let Some(frac) = proj.progress_fraction {
                bar.set_fraction(frac.clamp(0.0, 1.0));
            } else {
                bar.pulse();
            }
            card.append(&bar);
        }

        for line in &proj.lines {
            let lbl = gtk::Label::new(Some(line));
            crate::format::wrap_label(&lbl);
            lbl.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            lbl.set_xalign(0.0);
            lbl.set_halign(gtk::Align::Fill);
            lbl.set_hexpand(true);
            lbl.set_max_width_chars(56);
            lbl.add_css_class("sol-quiet");
            card.append(&lbl);
        }

        if !proj.input_items.is_empty() {
            let list = gtk::Box::new(gtk::Orientation::Vertical, 4);
            for item in &proj.input_items {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                row.add_css_class("sol-tp-item-row");
                let name = gtk::Label::new(Some(&item.display_name));
                name.set_xalign(0.0);
                name.set_hexpand(true);
                name.set_width_chars(1);
                name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
                name.add_css_class("sol-ink");
                row.append(&name);
                if let Some(size) = &item.size_display {
                    let size_lbl = gtk::Label::new(Some(size));
                    size_lbl.add_css_class("sol-quiet");
                    row.append(&size_lbl);
                }
                if let Some(spec) = &item.remove_button {
                    let btn = make_gtk_button(&spec.label, spec.a11y_label.as_deref());
                    btn.add_css_class("sol-action");
                    btn.set_sensitive(spec.enabled);
                    let this = self.clone();
                    let action = spec.action.clone();
                    btn.connect_clicked(move |_| this.handle_action(&action));
                    row.append(&btn);
                }
                list.append(&row);
            }
            card.append(&list);
        }

        if let Some(summary) = &proj.detail_summary {
            let expander = gtk::Expander::new(Some(summary));
            let inner = gtk::Box::new(gtk::Orientation::Vertical, 4);
            for row in &proj.detail_rows {
                let lbl = gtk::Label::new(Some(row));
                crate::format::wrap_label(&lbl);
                lbl.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                lbl.set_xalign(0.0);
                lbl.set_halign(gtk::Align::Fill);
                lbl.set_hexpand(true);
                lbl.set_max_width_chars(56);
                lbl.add_css_class("sol-quiet");
                inner.append(&lbl);
            }
            // GTK tries to focus a collapsed expander's detached child
            // when tabbing past it. Attach the notes only while expanded.
            expander.connect_expanded_notify(move |e| {
                e.set_child(e.is_expanded().then_some(&inner));
            });
            card.append(&expander);
        }

        if !proj.buttons.is_empty() {
            // Retry and both file pickers can appear together in a narrow pane.
            let row = gtk::Box::new(gtk::Orientation::Vertical, 8);
            row.set_halign(gtk::Align::Start);
            for spec in &proj.buttons {
                let btn = make_gtk_button(&spec.label, spec.a11y_label.as_deref());
                btn.add_css_class("sol-action");
                if spec.style == TakeoutButtonStyle::Primary {
                    btn.add_css_class("sol-primary");
                }
                btn.set_sensitive(spec.enabled);
                let this = self.clone();
                let action = spec.action.clone();
                btn.connect_clicked(move |_| this.handle_action(&action));
                row.append(&btn);
            }
            card.append(&row);
        }

        card
    }

    fn handle_action(&self, action: &TakeoutUiAction) {
        match action {
            TakeoutUiAction::PickArchives(verb) => self.open_archive_chooser(verb),
            TakeoutUiAction::PickFolder => self.open_folder_chooser(),
            TakeoutUiAction::Backend { action, id } => (self.on_action)(action, id),
            TakeoutUiAction::OpenImport(import_id) => (self.on_open_import)(import_id.clone()),
            TakeoutUiAction::OpenUpdates => (self.on_open_updates)(),
            TakeoutUiAction::PromptCancelConfirm => {
                *self.confirming_cancel.borrow_mut() = true;
                self.render();
            }
            TakeoutUiAction::KeepGoing => {
                *self.confirming_cancel.borrow_mut() = false;
                self.render();
            }
        }
    }

    fn open_archive_chooser(&self, verb: &'static str) {
        let title = self
            .strings
            .text("linux.window.takeoutphotos.action.choosearchives");
        let accept = self
            .strings
            .text("linux.window.takeoutphotos.action.choosearchives");
        let cancel = self
            .strings
            .text("linux.window.takeoutphotos.action.cancel");
        let window = self
            .active_box
            .root()
            .or_else(|| self.idle_box.root())
            .and_then(|r| r.downcast::<gtk::Window>().ok());
        let chooser = gtk::FileChooserNative::new(
            Some(&title),
            window.as_ref(),
            gtk::FileChooserAction::Open,
            Some(&accept),
            Some(&cancel),
        );
        chooser.set_select_multiple(true);
        let filter = gtk::FileFilter::new();
        filter.add_pattern("*.zip");
        filter.add_pattern("*.tgz");
        filter.add_pattern("*.tar.gz");
        chooser.add_filter(&filter);

        let on_action = Rc::clone(&self.on_action);
        let slot = Rc::clone(&self.chooser);
        chooser.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                let files = dialog.files();
                let paths: Option<Vec<_>> = (0..files.n_items())
                    .map(|idx| {
                        files
                            .item(idx)?
                            .downcast::<gio::File>()
                            .ok()?
                            .path()?
                            .into_os_string()
                            .into_string()
                            .ok()
                    })
                    .collect();
                // A failed path conversion must reject the whole pick. Never
                // replace a filename with a lossy approximation or skip a part.
                let encoded =
                    paths.map_or_else(|| "null".to_owned(), |p| encode_archive_paths_id(&p));
                (on_action)(verb, &encoded);
            }
            slot.borrow_mut().take();
        });
        *self.chooser.borrow_mut() = Some(chooser.clone());
        chooser.show();
    }

    fn open_folder_chooser(&self) {
        let title = self
            .strings
            .text("linux.window.takeoutphotos.action.choosefolder");
        let accept = self
            .strings
            .text("linux.window.takeoutphotos.action.choosefolder");
        let cancel = self
            .strings
            .text("linux.window.takeoutphotos.action.cancel");
        let window = self
            .active_box
            .root()
            .or_else(|| self.idle_box.root())
            .and_then(|r| r.downcast::<gtk::Window>().ok());
        let chooser = gtk::FileChooserNative::new(
            Some(&title),
            window.as_ref(),
            gtk::FileChooserAction::SelectFolder,
            Some(&accept),
            Some(&cancel),
        );
        let on_action = Rc::clone(&self.on_action);
        let slot = Rc::clone(&self.chooser);
        chooser.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                let path = dialog
                    .file()
                    .and_then(|file| file.path())
                    .and_then(|path| path.into_os_string().into_string().ok())
                    .unwrap_or_default();
                (on_action)("pick_folder", &path);
            }
            slot.borrow_mut().take();
        });
        *self.chooser.borrow_mut() = Some(chooser.clone());
        chooser.show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_IMPORT_ID: &str = "20261211_183000";

    fn valid_review_id() -> String {
        "a".repeat(64)
    }

    fn echo_strings() -> TakeoutPhotosStrings {
        let live = TakeoutPhotosStrings::live();
        TakeoutPhotosStrings::new(Rc::new(move |key, args| {
            let rendered = live.msg(key, args);
            assert_ne!(rendered, key, "unresolved live catalog key {key}");
            if args.is_empty() {
                format!("[{key}]")
            } else {
                let mut pairs: Vec<String> = args.iter().map(|(k, v)| format!("{k}={v}")).collect();
                pairs.sort();
                format!("[{key}|{}]", pairs.join(","))
            }
        }))
    }

    #[test]
    fn idle_and_preparing_scan_guards_and_linux_open_updates_callback() {
        let strings = echo_strings();

        let unsupported = parse_state(
            r#"{"service_available":false,"availability":"journal_unsupported","phase":{"kind":"idle"}}"#,
        );
        let idle = project_idle_card(&unsupported, &strings, None).expect("idle card");
        assert!(
            idle.buttons
                .iter()
                .any(|b| b.action == TakeoutUiAction::OpenUpdates && b.enabled)
        );
        assert!(
            idle.buttons
                .iter()
                .filter(|b| matches!(
                    b.action,
                    TakeoutUiAction::PickArchives(_) | TakeoutUiAction::PickFolder
                ))
                .all(|b| !b.enabled)
        );

        let ready = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[{"id":"1","display_name":"takeout-001.zip","size_bytes":2048,"part_number":1,"is_tgz":false}],"total_bytes":2048,"has_tgz":false,"unknown_total_parts":true,"blocking_issue":null,"can_start_scan":true}}"#,
        );
        let active = project_active_card(&ready, &strings, false).expect("preparing card");
        assert!(active.buttons.iter().any(|b| {
            b.enabled
                && b.action
                    == TakeoutUiAction::Backend {
                        action: "start_scan",
                        id: String::new(),
                    }
        }));

        let offline = parse_state(
            r#"{"service_available":true,"availability":"journal_offline","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[{"id":"1","display_name":"takeout-001.zip","size_bytes":2048,"part_number":1,"is_tgz":false}],"total_bytes":2048,"has_tgz":false,"unknown_total_parts":true,"blocking_issue":null,"can_start_scan":true}}"#,
        );
        let blocked = project_active_card(&offline, &strings, false).expect("offline preparing");
        assert!(blocked.buttons.iter().any(|b| {
            !b.enabled
                && b.action
                    == TakeoutUiAction::Backend {
                        action: "start_scan",
                        id: String::new(),
                    }
        }));
    }

    #[test]
    fn ready_to_review_dispatches_exact_review_id_and_fails_closed_when_absent() {
        let strings = echo_strings();
        let rid = valid_review_id();
        let valid = parse_state(&format!(
            r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"ready_to_review","review_id":"{rid}","input_kind":"archives","has_tgz":false,"can_cancel":true,"resuming":false}}}}"#
        ));
        let card = project_active_card(&valid, &strings, false).expect("review card");
        assert_eq!(card.tone, TakeoutCardTone::Review);
        assert!(card.buttons.iter().any(|b| {
            b.enabled
                && b.action
                    == TakeoutUiAction::Backend {
                        action: "open_review",
                        id: rid.clone(),
                    }
        }));

        let invalid = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"ready_to_review","review_id":"bad","input_kind":"folder","has_tgz":false,"can_cancel":true,"resuming":false}}"#,
        );
        let blocked = project_active_card(&invalid, &strings, false).expect("blocked review");
        assert!(blocked.buttons.iter().any(|b| {
            !b.enabled
                && b.action
                    == TakeoutUiAction::Backend {
                        action: "open_review",
                        id: String::new(),
                    }
        }));
    }

    #[test]
    fn limit_failure_omits_retry_preserves_partial_receipts_and_uses_shell_open_import() {
        let strings = echo_strings();
        let tgz_limit = parse_state(&format!(
            r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"failed","input_kind":"archives","has_tgz":true,"reason":"limit","received_count":0,"matched_on_receipt":5,"import_id":"{VALID_IMPORT_ID}","can_retry":true}}}}"#
        ));
        let card = project_active_card(&tgz_limit, &strings, false).expect("limit card");
        assert_eq!(card.tone, TakeoutCardTone::Attention);
        assert!(!card.buttons.iter().any(|b| {
            matches!(
                &b.action,
                TakeoutUiAction::Backend {
                    action: "retry_run",
                    ..
                }
            )
        }));
        assert!(
            card.buttons
                .iter()
                .any(|b| b.action == TakeoutUiAction::PickFolder)
        );
        assert!(
            card.buttons
                .iter()
                .any(|b| b.action == TakeoutUiAction::OpenImport(VALID_IMPORT_ID.to_owned()))
        );
        assert!(
            card.lines
                .iter()
                .any(|l| l.contains("linux.window.takeoutphotos.recap.matched"))
        );
    }

    #[test]
    fn empty_selection_heic_only_and_negative_twin_and_json_path_encoding() {
        let strings = echo_strings();

        let heic_only = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"completed","scanned_total":10,"received_count":0,"matched_on_receipt":0,"skipped_unsupported_format":10,"skipped_unreadable":0}}"#,
        );
        let heic_card = project_active_card(&heic_only, &strings, false).expect("heic card");
        assert_eq!(
            heic_card.empty_selection,
            Some(TakeoutEmptySelectionKind::NoEligiblePhotos)
        );

        let mixed_zero = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"completed","scanned_total":10,"received_count":0,"matched_on_receipt":0,"skipped_unsupported_format":3,"skipped_unreadable":1}}"#,
        );
        let mixed_card = project_active_card(&mixed_zero, &strings, false).expect("mixed card");
        assert_eq!(
            mixed_card.empty_selection,
            Some(TakeoutEmptySelectionKind::NoMemorablePhotos)
        );

        let encoded = encode_archive_paths_id(&[
            "/tmp/takeout-001.zip".to_owned(),
            "/tmp/takeout-002.zip".to_owned(),
        ]);
        assert_eq!(
            encoded,
            r#"["/tmp/takeout-001.zip","/tmp/takeout-002.zip"]"#
        );

        let prep = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[{"id":"part-1","display_name":"takeout-001.zip","size_bytes":2048,"part_number":1,"is_tgz":false}],"total_bytes":2048,"has_tgz":false,"unknown_total_parts":true,"blocking_issue":null,"can_start_scan":true}}"#,
        );
        let prep_card = project_active_card(&prep, &strings, false).expect("preparing card");
        assert_eq!(prep_card.input_items.len(), 1);
        let rm = prep_card.input_items[0]
            .remove_button
            .as_ref()
            .expect("archive item exposes remove button");
        assert_eq!(
            rm.action,
            TakeoutUiAction::Backend {
                action: "remove_input_item",
                id: "part-1".to_owned(),
            }
        );
        assert!(
            rm.a11y_label
                .as_deref()
                .unwrap_or("")
                .contains("takeout-001.zip")
        );
    }

    #[test]
    fn picker_limit_and_zero_item_preparing_omit_empty_summaries_and_offer_exact_actions() {
        let strings = echo_strings();

        // picker_limit with empty items, null/0 total_bytes, and has_tgz: true
        for total_bytes_json in ["null", "0"] {
            let raw = format!(
                r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"preparing","source":"manual","input_kind":"archives","items":[],"total_bytes":{total_bytes_json},"has_tgz":true,"unknown_total_parts":false,"blocking_issue":{{"kind":"picker_limit"}},"can_start_scan":true}}}}"#
            );
            let doc = parse_state(&raw);
            assert!(!doc.can_start_scan());
            let card = project_active_card(&doc, &strings, false).expect("picker_limit card");
            assert_eq!(card.tone, TakeoutCardTone::Attention);
            assert!(
                card.lines
                    .iter()
                    .any(|l| l == "[linux.window.takeoutphotos.issue.pickerlimit.heading]")
            );
            assert!(
                card.lines
                    .iter()
                    .any(|l| l == "[linux.window.takeoutphotos.issue.pickerlimit.body]")
            );
            assert!(!card.lines.iter().any(|l| l.contains("preparing.archives")
                || l.contains("preparing.folder")
                || l.contains("preparing.tgznote")));
            assert_eq!(card.buttons.len(), 2);
            assert_eq!(
                card.buttons[0].action,
                TakeoutUiAction::PickArchives("pick_archives")
            );
            assert_eq!(
                card.buttons[0].label,
                "[linux.window.takeoutphotos.action.choosearchives]"
            );
            assert_eq!(
                card.buttons[1].action,
                TakeoutUiAction::Backend {
                    action: "dismiss_run",
                    id: String::new(),
                }
            );
            assert_eq!(
                card.buttons[1].label,
                "[linux.window.takeoutphotos.action.close]"
            );
        }

        // Zero-item unreadable_input (archives) and unsupported_location (folder) omit empty summaries
        let unreadable = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[],"total_bytes":null,"has_tgz":true,"unknown_total_parts":false,"blocking_issue":{"kind":"unreadable_input"},"can_start_scan":false}}"#,
        );
        let unreadable_card =
            project_active_card(&unreadable, &strings, false).expect("unreadable card");
        assert!(
            !unreadable_card
                .lines
                .iter()
                .any(|l| l.contains("preparing.archives")
                    || l.contains("preparing.folder")
                    || l.contains("preparing.tgznote"))
        );

        let unsupported = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"folder","items":[],"total_bytes":null,"has_tgz":true,"unknown_total_parts":false,"blocking_issue":{"kind":"unsupported_location"},"can_start_scan":false}}"#,
        );
        let unsupported_card =
            project_active_card(&unsupported, &strings, false).expect("unsupported card");
        assert!(
            !unsupported_card
                .lines
                .iter()
                .any(|l| l.contains("preparing.folder")
                    || l.contains("preparing.archives")
                    || l.contains("preparing.tgznote"))
        );

        // Positive twins: non-empty archives with total_bytes & has_tgz, and non-empty folder render summaries
        let tgz_archive = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[{"id":"1","display_name":"takeout-001.tgz","size_bytes":2048,"part_number":1,"is_tgz":true}],"total_bytes":2048,"has_tgz":true,"unknown_total_parts":false,"blocking_issue":null,"can_start_scan":true}}"#,
        );
        let tgz_card = project_active_card(&tgz_archive, &strings, false).expect("tgz card");
        assert!(
            tgz_card
                .lines
                .iter()
                .any(|l| l.contains("preparing.archives"))
        );
        assert!(
            tgz_card
                .lines
                .iter()
                .any(|l| l.contains("preparing.tgznote"))
        );

        let folder = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"folder","items":[{"id":"f1","display_name":"Takeout","size_bytes":null,"part_number":null,"is_tgz":false}],"total_bytes":null,"has_tgz":false,"unknown_total_parts":false,"blocking_issue":null,"can_start_scan":true}}"#,
        );
        let folder_card = project_active_card(&folder, &strings, false).expect("folder card");
        assert!(
            folder_card
                .lines
                .iter()
                .any(|l| l.contains("preparing.folder") && l.contains("Takeout"))
        );
    }

    #[test]
    fn live_catalog_renders_all_takeout_photos_card_states_without_raw_keys() {
        let strings = TakeoutPhotosStrings::live();
        let rid = valid_review_id();
        let samples = [
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"idle"}}"#.to_owned(),
            r#"{"service_available":true,"availability":"journal_unsupported","phase":{"kind":"idle"}}"#.to_owned(),
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[{"id":"1","display_name":"takeout-001.zip","size_bytes":2048,"part_number":1,"is_tgz":false}],"total_bytes":2048,"has_tgz":false,"unknown_total_parts":true,"blocking_issue":null,"can_start_scan":true}}"#.to_owned(),
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[{"id":"1","display_name":"takeout-001.zip","size_bytes":2048,"part_number":1,"is_tgz":false}],"total_bytes":2048,"has_tgz":false,"unknown_total_parts":true,"blocking_issue":{"kind":"missing_parts","missing_numbers":[2]},"can_start_scan":false}}"#.to_owned(),
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[],"total_bytes":null,"has_tgz":false,"unknown_total_parts":false,"blocking_issue":{"kind":"picker_limit"},"can_start_scan":false}}"#.to_owned(),
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[],"total_bytes":null,"has_tgz":false,"unknown_total_parts":false,"blocking_issue":{"kind":"unreadable_input"},"can_start_scan":false}}"#.to_owned(),
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"folder","items":[],"total_bytes":null,"has_tgz":false,"unknown_total_parts":false,"blocking_issue":{"kind":"unsupported_location"},"can_start_scan":false}}"#.to_owned(),
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"scanning","stage":"reading_local","input_kind":"archives","has_tgz":false,"parts_done":1,"parts_total":2,"items_checked":10,"photos_found":8,"unsupported_format_skipped":1,"unreadable_skipped":1,"fraction":0.5,"can_cancel":true}}"#.to_owned(),
            format!(r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"ready_to_review","review_id":"{rid}","input_kind":"archives","has_tgz":false,"can_cancel":true,"resuming":false}}}}"#),
            format!(r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"transferring","run_id":"r1","import_id":"{VALID_IMPORT_ID}","has_tgz":false,"chosen_total":10,"received_count":4,"matched_on_receipt":0,"suppressed_at_receipt":0,"left_out_at_receipt":0,"pending_to_deliver":6,"skipped_unsupported_format":1,"skipped_unreadable":1,"can_cancel":true}}}}"#),
            format!(r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"transferring","run_id":"r1","import_id":"{VALID_IMPORT_ID}","has_tgz":true,"chosen_total":10,"received_count":4,"matched_on_receipt":2,"suppressed_at_receipt":1,"left_out_at_receipt":1,"pending_to_deliver":2,"skipped_unsupported_format":1,"skipped_unreadable":1,"can_cancel":true}}}}"#),
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","input_kind":"archives","stage_before_interrupt":"transferring","reason":"app_restarted","chosen_total":10,"received_count":4,"matched_on_receipt":1,"remaining_count":5,"can_resume_in_place":true,"can_cancel":true}}"#.to_owned(),
            format!(r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"completed","import_id":"{VALID_IMPORT_ID}","scanned_total":10,"received_count":4,"matched_on_receipt":1,"suppressed_at_receipt":1,"left_out_at_receipt":1,"locally_collapsed_copies":1,"skipped_unsupported_format":1,"skipped_unreadable":1,"left_out_total":1,"earliest_date":"2025-01-01","latest_date":"2025-12-31"}}}}"#),
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"completed","scanned_total":4,"received_count":0,"matched_on_receipt":0,"skipped_unsupported_format":4,"skipped_unreadable":0}}"#.to_owned(),
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":true,"reason":"limit","can_retry":false}}"#.to_owned(),
        ];
        for raw in samples {
            let doc = parse_state(&raw);
            for card in [
                project_idle_card(&doc, &strings, None),
                project_active_card(&doc, &strings, false),
                project_active_card(&doc, &strings, true),
            ]
            .into_iter()
            .flatten()
            {
                assert!(
                    !card.heading.starts_with("linux.window.takeoutphotos."),
                    "raw key in heading: {}",
                    card.heading
                );
                for line in &card.lines {
                    assert!(
                        !line.starts_with("linux.window.takeoutphotos."),
                        "raw key in line: {line}"
                    );
                }
                for row in &card.detail_rows {
                    assert!(
                        !row.starts_with("linux.window.takeoutphotos."),
                        "raw key in detail row: {row}"
                    );
                }
                for btn in &card.buttons {
                    assert!(
                        !btn.label.starts_with("linux.window.takeoutphotos."),
                        "raw key in button: {}",
                        btn.label
                    );
                }
            }
        }
    }

    #[test]
    fn scanning_interrupt_surfaces_attention_only_for_actionable_reasons() {
        let strings = TakeoutPhotosStrings::live();
        for reason in ["source_missing", "source_changed", "journal_error"] {
            let raw = format!(
                r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"interrupted","input_kind":"archives","stage_before_interrupt":"scanning","reason":"{reason}","can_resume_in_place":true,"can_cancel":true}}}}"#
            );
            let doc = parse_state(&raw);
            let card = project_active_card(&doc, &strings, false).expect("card");
            assert_eq!(
                card.tone,
                TakeoutCardTone::Attention,
                "scanning + {reason} must render Attention card"
            );
        }
        for reason in ["journal_offline", "app_restarted"] {
            let raw = format!(
                r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"interrupted","input_kind":"archives","stage_before_interrupt":"scanning","reason":"{reason}","can_resume_in_place":true,"can_cancel":true}}}}"#
            );
            let doc = parse_state(&raw);
            let card = project_active_card(&doc, &strings, false).expect("card");
            assert_eq!(
                card.tone,
                TakeoutCardTone::Normal,
                "scanning + {reason} must stay calm"
            );
        }
        for reason in ["no_photos", "journal_unsupported"] {
            let raw = format!(
                r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"{reason}","can_retry":false}}}}"#
            );
            let doc = parse_state(&raw);
            let card = project_active_card(&doc, &strings, false).expect("card");
            assert_eq!(
                card.tone,
                TakeoutCardTone::Normal,
                "failed + {reason} must render Normal tone instead of Attention"
            );
        }
    }

    #[test]
    fn pairing_disambiguates_the_same_idle_service_failure() {
        let strings = echo_strings();
        let doc = parse_state(
            r#"{"service_available":false,"availability":"service_unavailable","destination_mark":null,"phase":{"kind":"idle"}}"#,
        );
        for setup in [JournalSetup::Above, JournalSetup::Here] {
            let card = project_idle_card(&doc, &strings, Some(setup)).unwrap();
            assert!(card.buttons.is_empty());
            assert!(card.detail_summary.is_none());
        }
        let failed = project_idle_card(&doc, &strings, None).unwrap();
        assert!(failed.buttons.iter().any(|b| b.enabled
            && matches!(
                b.action,
                TakeoutUiAction::Backend {
                    action: "retry_run",
                    ..
                }
            )));
        let ready = parse_state(
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"idle"}}"#,
        );
        let available = project_idle_card(&ready, &strings, None).unwrap();
        assert!(
            available
                .buttons
                .iter()
                .any(|b| b.enabled && matches!(b.action, TakeoutUiAction::PickFolder))
        );
    }

    #[test]
    fn transition_state_skips_unchanged_updates_and_preserves_cancel_guard() {
        let initial = TakeoutPhotosDocument::fail_closed();
        // (a) Identical None against initial fail_closed skips render.
        let (doc, confirming, render) = transition_state(&initial, false, None);
        assert_eq!(doc, initial);
        assert!(!confirming);
        assert!(!render);

        let idle_raw =
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"idle"}}"#;
        let (idle_doc, confirming, render) = transition_state(&initial, false, Some(idle_raw));
        assert!(render);
        assert!(!confirming);

        // Identical idle raw skips render.
        let (same_idle, confirming, render) = transition_state(&idle_doc, false, Some(idle_raw));
        assert_eq!(same_idle, idle_doc);
        assert!(!confirming);
        assert!(!render);

        // (d) Availability delta triggers render.
        let unsupported_raw = r#"{"service_available":true,"availability":"journal_unsupported","phase":{"kind":"idle"}}"#;
        let (_, _, render) = transition_state(&idle_doc, false, Some(unsupported_raw));
        assert!(render);

        // (b) Transferring with confirming_cancel=true receiving identical raw keeps confirming and skips render.
        let transferring_raw = format!(
            r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"transferring","run_id":"r1","import_id":"{VALID_IMPORT_ID}","has_tgz":false,"chosen_total":10,"received_count":4,"matched_on_receipt":0,"suppressed_at_receipt":0,"left_out_at_receipt":0,"pending_to_deliver":6,"skipped_unsupported_format":0,"skipped_unreadable":0,"can_cancel":true}}}}"#
        );
        let (transferring_doc, _, render) =
            transition_state(&idle_doc, false, Some(&transferring_raw));
        assert!(render);

        let (same_transfer, confirming, render) =
            transition_state(&transferring_doc, true, Some(&transferring_raw));
        assert_eq!(same_transfer, transferring_doc);
        assert!(confirming);
        assert!(!render);

        // Progress/receipt delta while Transferring triggers render and keeps confirming_cancel=true.
        let progressed_raw = format!(
            r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"transferring","run_id":"r1","import_id":"{VALID_IMPORT_ID}","has_tgz":false,"chosen_total":10,"received_count":5,"matched_on_receipt":0,"suppressed_at_receipt":0,"left_out_at_receipt":0,"pending_to_deliver":5,"skipped_unsupported_format":0,"skipped_unreadable":0,"can_cancel":true}}}}"#
        );
        let (_, confirming, render) =
            transition_state(&transferring_doc, true, Some(&progressed_raw));
        assert!(confirming);
        assert!(render);

        // (c) Leaving Transferring while confirming_cancel=true clears confirming and triggers render.
        let completed_raw = format!(
            r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"completed","import_id":"{VALID_IMPORT_ID}","scanned_total":10,"received_count":10,"matched_on_receipt":0,"suppressed_at_receipt":0,"left_out_at_receipt":0,"locally_collapsed_copies":0,"skipped_unsupported_format":0,"skipped_unreadable":0,"left_out_total":0}}}}"#
        );
        let (completed_doc, confirming, render) =
            transition_state(&transferring_doc, true, Some(&completed_raw));
        assert!(!confirming);
        assert!(render);

        // Repeat of completed_raw skips render (preserving any open Details expander).
        let (_, confirming, render) = transition_state(&completed_doc, false, Some(&completed_raw));
        assert!(!confirming);
        assert!(!render);
    }
}
