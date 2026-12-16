// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#![forbid(unsafe_code)]

use solstone_linux::takeout_photos_model::*;

const VALID_IMPORT_ID: &str = "20261211_183000";

fn valid_review_id() -> String {
    "a".repeat(64)
}

#[test]
fn fails_closed_on_empty_malformed_and_unknown_states() {
    for raw in [
        "",
        "  ",
        "{bad json",
        "{}",
        r#"{"service_available":true,"availability":"future_state","phase":{"kind":"idle"}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"future_phase"}}"#,
    ] {
        let doc = parse_state(raw);
        assert!(!doc.service_available);
        assert_eq!(
            doc.availability,
            TakeoutPhotosAvailability::ServiceUnavailable
        );
        assert_eq!(doc.phase, TakeoutPhotosPhase::Idle);
        assert!(!doc.can_start_scan());
        assert!(!doc.can_open_review());
    }
}

#[test]
fn validates_review_id_and_import_id_strictly() {
    assert!(is_valid_review_id(&valid_review_id()));
    assert!(!is_valid_review_id(&"A".repeat(64)));
    assert!(!is_valid_review_id(&"a".repeat(63)));
    assert!(!is_valid_review_id(&"a".repeat(65)));
    assert!(!is_valid_review_id(&format!("{}g", "a".repeat(63))));

    assert!(is_valid_import_id(VALID_IMPORT_ID));
    assert!(!is_valid_import_id("bad"));
}

#[test]
fn enforces_scan_start_positive_and_negative_twins() {
    let mk = |service_avail: bool, avail: &str, issue: &str, can_start: bool| {
        format!(
            r#"{{"service_available":{service_avail},"availability":"{avail}","phase":{{"kind":"preparing","source":"manual","input_kind":"archives","items":[{{"id":"1","display_name":"takeout-001.zip","size_bytes":1024,"part_number":1,"is_tgz":false}}],"total_bytes":1024,"has_tgz":false,"unknown_total_parts":true,"blocking_issue":{issue},"can_start_scan":{can_start}}}}}"#
        )
    };

    // Positive twin
    assert!(parse_state(&mk(true, "ready", "null", true)).can_start_scan());

    // Negative twins
    for raw in [
        mk(false, "ready", "null", true),
        mk(true, "journal_offline", "null", true),
        mk(true, "journal_unsupported", "null", true),
        mk(true, "unpaired", "null", true),
        mk(true, "mark_unconfirmed", "null", true),
        mk(true, "service_unavailable", "null", true),
        mk(true, "ready", "null", false),
        mk(
            true,
            "ready",
            r#"{"kind":"missing_parts","missing_numbers":[2]}"#,
            true,
        ),
        mk(true, "ready", r#"{"kind":"picker_limit"}"#, true),
        mk(true, "ready", r#"{"kind":"future_issue"}"#, true),
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[],"total_bytes":null,"has_tgz":false,"unknown_total_parts":false,"blocking_issue":null,"can_start_scan":true}}"#.to_owned(),
    ] {
        assert!(!parse_state(&raw).can_start_scan(), "must block: {raw}");
    }

    let picker_limit = parse_state(
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"preparing","source":"manual","input_kind":"archives","items":[],"total_bytes":null,"has_tgz":false,"unknown_total_parts":false,"blocking_issue":{"kind":"picker_limit"},"can_start_scan":false}}"#,
    );
    assert!(matches!(
        &picker_limit.phase,
        TakeoutPhotosPhase::Preparing {
            input_kind: TakeoutInputKind::Archives,
            items,
            total_bytes: None,
            blocking_issue: Some(TakeoutPreparingIssue::PickerLimit),
            can_start_scan: false,
            ..
        } if items.is_empty()
    ));
    assert!(!picker_limit.can_start_scan());
    assert_eq!(tile_signal(&picker_limit), None);
}

#[test]
fn ready_to_review_requires_valid_review_id() {
    let rid = valid_review_id();
    let ok = parse_state(&format!(
        r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"ready_to_review","review_id":"{rid}","input_kind":"archives","has_tgz":false,"can_cancel":true,"resuming":false}}}}"#
    ));
    assert!(ok.can_open_review());

    for bad in [
        "null",
        r#""""#,
        r#""not-hex""#,
        &format!(r#""{}""#, "A".repeat(64)),
    ] {
        let raw = format!(
            r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"ready_to_review","review_id":{bad},"input_kind":"folder","has_tgz":false,"can_cancel":true}}}}"#
        );
        assert!(!parse_state(&raw).can_open_review());
    }
}

#[test]
fn forces_can_retry_false_on_limit_and_handles_null_counts() {
    let limit = parse_state(&format!(
        r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"failed","input_kind":"archives","has_tgz":true,"reason":"limit","received_count":0,"matched_on_receipt":4,"import_id":"{VALID_IMPORT_ID}","can_retry":true}}}}"#
    ));
    match &limit.phase {
        TakeoutPhotosPhase::Failed {
            has_tgz,
            reason,
            receipts,
            import_id,
            can_retry,
            ..
        } => {
            assert!(*has_tgz);
            assert_eq!(*reason, TakeoutFailureReason::Limit);
            assert!(!*can_retry);
            assert!(receipts.any_positive());
            assert_eq!(receipts.matched_on_receipt, Some(4));
            assert_eq!(import_id.as_deref(), Some(VALID_IMPORT_ID));
        }
        other => panic!("expected Failed, got {other:?}"),
    }

    let corrupt = parse_state(
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","reason":"other","received_count":null,"can_retry":false}}"#,
    );
    match &corrupt.phase {
        TakeoutPhotosPhase::Failed {
            receipts,
            can_retry,
            ..
        } => {
            assert!(!receipts.any_known());
            assert!(!*can_retry);
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn classifies_three_way_empty_selection_and_negative_twin() {
    assert_eq!(
        classify_empty_selection(None, 0, 0),
        TakeoutEmptySelectionKind::NoPhotosFound
    );
    assert_eq!(
        classify_empty_selection(Some(0), 0, 0),
        TakeoutEmptySelectionKind::NoPhotosFound
    );
    // HEIC-only: all 10 checked photo files skipped locally
    assert_eq!(
        classify_empty_selection(Some(10), 10, 0),
        TakeoutEmptySelectionKind::NoEligiblePhotos
    );
    // Negative twin: some eligible JPEGs checked and excluded
    assert_eq!(
        classify_empty_selection(Some(10), 3, 1),
        TakeoutEmptySelectionKind::NoMemorablePhotos
    );
}

#[test]
fn maps_tile_signals_with_non_transfer_scanning_and_restart_nulls() {
    let scan = parse_state(
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"scanning","stage":"reading_local","input_kind":"archives","has_tgz":false,"parts_done":1,"parts_total":2,"items_checked":50,"photos_found":42,"can_cancel":true}}"#,
    );
    let sig = tile_signal(&scan).expect("scanning signal");
    assert_eq!(sig.priority, TakeoutTilePriority::Scanning);
    assert_eq!(sig.word_key, "linux.window.takeoutphotos.tile.scanningword");

    let restart = parse_state(
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"app_restarted","chosen_total":null,"received_count":null,"matched_on_receipt":null,"remaining_count":null,"auto_resumes_when_online":false,"can_resume_in_place":false,"can_relocate":true}}"#,
    );
    let rsig = tile_signal(&restart).expect("restart signal");
    assert_eq!(rsig.priority, TakeoutTilePriority::Paused);
    assert!(restart.is_active_run());
    assert_eq!(
        restart.effective_availability(),
        TakeoutPhotosAvailability::Ready
    );
    assert_eq!(format_byte_size(1_610_612_736), "1.5 GB");
}

#[test]
fn shell_import_tile_rolls_up_takeout_photos_with_worst_signal_wins() {
    use solstone_linux::shell_model::{ImportTileState, import_tile_model_with_photos};

    let scanning_json = r#"{"service_available":true,"availability":"ready","phase":{"kind":"scanning","stage":"reading_local","input_kind":"archives","has_tgz":false,"parts_done":1,"parts_total":2,"items_checked":10,"photos_found":8,"can_cancel":true}}"#;
    let scanning_tile = import_tile_model_with_photos(None, &[], false, 0, Some(scanning_json));
    assert_eq!(scanning_tile.state, ImportTileState::Waiting);
    assert!(scanning_tile.state_label.is_some());

    let review_json = format!(
        r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"ready_to_review","review_id":"{}","input_kind":"archives","has_tgz":false,"can_cancel":true,"resuming":false}}}}"#,
        "a".repeat(64)
    );
    let review_tile = import_tile_model_with_photos(None, &[], false, 0, Some(&review_json));
    assert_eq!(review_tile.state, ImportTileState::ReadyToReview);

    let failed_json = r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"limit","can_retry":false}}"#;
    let failed_tile = import_tile_model_with_photos(None, &[], false, 0, Some(failed_json));
    assert_eq!(failed_tile.state, ImportTileState::NeedsAttention);
}

#[test]
fn tile_signal_keys_resolve_in_live_catalog_across_all_active_arms() {
    let rid = valid_review_id();
    let cases = [
        (
            "failed-actionable",
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"limit","can_retry":false}}"#.to_owned(),
            TakeoutTilePriority::NeedsAttention,
        ),
        (
            "interrupted-source-missing",
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"scanning","reason":"source_missing","can_resume_in_place":false,"can_cancel":true}}"#.to_owned(),
            TakeoutTilePriority::NeedsAttention,
        ),
        (
            "interrupted-source-changed",
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"scanning","reason":"source_changed","can_resume_in_place":false,"can_cancel":true}}"#.to_owned(),
            TakeoutTilePriority::NeedsAttention,
        ),
        (
            "interrupted-journal-error",
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"scanning","reason":"journal_error","can_resume_in_place":true,"can_cancel":true}}"#.to_owned(),
            TakeoutTilePriority::NeedsAttention,
        ),
        (
            "interrupted-journal-offline",
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"journal_offline","can_resume_in_place":true,"can_cancel":true}}"#.to_owned(),
            TakeoutTilePriority::Paused,
        ),
        (
            "interrupted-app-restarted",
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"app_restarted","can_resume_in_place":false,"can_cancel":true}}"#.to_owned(),
            TakeoutTilePriority::Paused,
        ),
        (
            "ready-to-review",
            format!(
                r#"{{"service_available":true,"availability":"ready","phase":{{"kind":"ready_to_review","review_id":"{rid}","input_kind":"archives","has_tgz":false,"can_cancel":true,"resuming":false}}}}"#
            ),
            TakeoutTilePriority::ReadyToReview,
        ),
        (
            "transferring",
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"transferring","input_kind":"archives","has_tgz":false,"chosen_total":5,"received_count":2,"can_cancel":true}}"#.to_owned(),
            TakeoutTilePriority::Sending,
        ),
        (
            "scanning",
            r#"{"service_available":true,"availability":"ready","phase":{"kind":"scanning","stage":"reading_local","input_kind":"archives","has_tgz":false,"parts_done":1,"parts_total":2,"items_checked":50,"photos_found":42,"can_cancel":true}}"#.to_owned(),
            TakeoutTilePriority::Scanning,
        ),
    ];

    for (label, raw, expected_priority) in cases {
        let doc = parse_state(&raw);
        let sig = tile_signal(&doc).unwrap_or_else(|| panic!("expected signal for {label}"));
        assert_eq!(sig.priority, expected_priority, "{label}");

        let word = solstone_i18n::render("en-US", sig.word_key, &[]);
        assert_ne!(word, sig.word_key, "{label} word_key unresolved");

        let subline = if let (Some(done), Some(total)) = (sig.done_count, sig.total_count) {
            let done_s = done.to_string();
            let total_s = total.to_string();
            solstone_i18n::cardinal(
                sig.subline_key,
                total as i64,
                &[
                    ("doneDisplay", solstone_i18n::Value::String(&done_s)),
                    ("totalDisplay", solstone_i18n::Value::String(&total_s)),
                ],
            )
        } else {
            solstone_i18n::render("en-US", sig.subline_key, &[])
        };
        assert_ne!(subline, sig.subline_key, "{label} subline_key unresolved");
    }
}
