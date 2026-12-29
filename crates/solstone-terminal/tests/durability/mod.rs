// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::fs;
use std::time::Duration;

use crate::support::{TestDirectory, golden_capture};
use solstone_terminal::segment::{AppendOutcome, SegmentState};
use solstone_terminal::serialize::serialize_frame;
use solstone_terminal::storage::{FaultPlan, SegmentMetadata, StorageStage};
use time::{Date, Month, PrimitiveDateTime, Time, UtcOffset};

#[test]
fn append_flush_sync_precede_state_commit() {
    for stage in [
        StorageStage::Append,
        StorageStage::Flush,
        StorageStage::JsonFsync,
        StorageStage::Metadata,
    ] {
        let (temporary, mut segment) = segment_with_faults(&format!("{stage:?}"), [stage]);
        let capture = golden_capture("main");

        assert!(
            segment
                .append_capture(&capture, 0.25, Duration::from_secs(1))
                .is_err()
        );

        assert_eq!(segment.metadata().last_durable_frame_id, 0);
        assert_eq!(segment.metadata().durable_frame_count, 0);
        assert_eq!(jsonl_bytes(&segment), b"");
        assert_metadata_uncommitted(&segment);
        drop(temporary);
    }
}

#[test]
fn append_failure_retries_identical_observation() {
    assert_failure_rolls_back_and_retries(StorageStage::Append);
}

#[test]
fn flush_failure_rolls_back_and_retries() {
    assert_failure_rolls_back_and_retries(StorageStage::Flush);
}

#[test]
fn fsync_failure_rolls_back_and_retries() {
    assert_failure_rolls_back_and_retries(StorageStage::JsonFsync);
}

#[test]
fn metadata_failure_rolls_back_and_retries() {
    assert_failure_rolls_back_and_retries(StorageStage::Metadata);
}

#[test]
fn metadata_failure_on_second_append_rolls_back_exact_cached_metadata_and_retries() {
    let (_temporary, mut segment) = segment_with_faults("metadata-second-append", []);
    let first = golden_capture("main");
    let expected_first = serialize_frame(&first, 1, 0.25).expect("first frame");
    assert_eq!(
        segment
            .append_capture(&first, 0.25, Duration::from_secs(1))
            .expect("first append populates cached metadata"),
        AppendOutcome::Appended { frame_id: 1 }
    );
    let meta_after_first = fs::read(segment.metadata_path()).expect("metadata after first append");

    // Inject a path-scoped FailAfterRename fault on the 2nd append so .incomplete.meta
    // is overwritten on disk with frame 2's bytes before the fault fires; rollback must
    // actively restore the exact cached frame 1 metadata bytes.
    struct FaultResetGuard;
    impl Drop for FaultResetGuard {
        fn drop(&mut self) {
            solstone_terminal::storage::set_atomic_write_fault(None);
        }
    }
    let mut second = first.clone();
    second.panes[0].content.push_str("second-frame");
    let meta_path = segment.metadata_path().to_path_buf();
    let _reset = FaultResetGuard;
    solstone_terminal::storage::set_atomic_write_fault_for_path(
        &meta_path,
        Some(solstone_terminal::storage::AtomicWriteFault::FailAfterRename),
    );
    let err = segment
        .append_capture(&second, 0.5, Duration::from_secs(2))
        .expect_err("second append must fail on injected metadata atomic-write fault");
    drop(_reset);
    assert!(
        err.is_recoverable_append(),
        "metadata write failure must roll back cleanly: {err}"
    );
    assert_eq!(
        jsonl_bytes(&segment),
        expected_first,
        "second append JSONL bytes must be truncated back to frame 1 offset"
    );
    assert_eq!(
        fs::read(segment.metadata_path()).expect("rolled back metadata"),
        meta_after_first,
        "rolled back .incomplete.meta must match exact cached frame 1 metadata bytes"
    );
    assert_eq!(segment.metadata().last_durable_frame_id, 1);

    // Retry of the 2nd append succeeds cleanly after rollback.
    assert_eq!(
        segment
            .append_capture(&second, 0.5, Duration::from_secs(2))
            .expect("retry of second append succeeds"),
        AppendOutcome::Appended { frame_id: 2 }
    );
    let expected_second = serialize_frame(&second, 2, 0.5).expect("second frame");
    let mut combined = expected_first;
    combined.extend_from_slice(&expected_second);
    assert_eq!(jsonl_bytes(&segment), combined);
    assert_eq!(segment.metadata().last_durable_frame_id, 2);
}

#[test]
fn rollback_failure_poisons_segment() {
    let (_temporary, mut segment) =
        segment_with_faults("poison", [StorageStage::Flush, StorageStage::Rollback]);
    let capture = golden_capture("main");
    let expected = serialize_frame(&capture, 1, 0.25).expect("expected frame");

    let error = segment
        .append_capture(&capture, 0.25, Duration::from_secs(1))
        .expect_err("append and rollback must fail");

    assert!(error.to_string().contains("rollback failed"));
    assert!(segment.is_poisoned());
    assert_eq!(segment.metadata().last_durable_frame_id, 0);
    assert_eq!(jsonl_bytes(&segment), expected);
    assert!(
        segment
            .append_capture(&capture, 0.25, Duration::from_secs(2))
            .is_err()
    );
}

#[test]
fn session_handle_lives_until_segment_close() {
    let (_temporary, mut segment) = segment_with_faults("handles", []);
    let first = golden_capture("main");
    segment
        .append_capture(&first, 0.25, Duration::from_secs(1))
        .expect("first append");
    assert_eq!(segment.open_handle_count(), 1);

    let mut changed = first.clone();
    changed.panes[0].content.push_str("changed");
    segment
        .append_capture(&changed, 0.5, Duration::from_secs(2))
        .expect("second append");
    assert_eq!(segment.open_handle_count(), 1);

    segment
        .finalize(Duration::from_secs(3))
        .expect("finalize segment");
    assert_eq!(segment.open_handle_count(), 0);
}

fn assert_failure_rolls_back_and_retries(stage: StorageStage) {
    let (_temporary, mut segment) = segment_with_faults(&format!("{stage:?}"), [stage]);
    let capture = golden_capture("main");
    let expected = serialize_frame(&capture, 1, 0.25).expect("expected frame");

    assert!(
        segment
            .append_capture(&capture, 0.25, Duration::from_secs(1))
            .is_err()
    );
    assert_eq!(jsonl_bytes(&segment), b"");
    assert_metadata_uncommitted(&segment);

    assert_eq!(
        segment
            .append_capture(&capture, 0.25, Duration::from_secs(1))
            .expect("identical retry"),
        AppendOutcome::Appended { frame_id: 1 }
    );
    assert_eq!(jsonl_bytes(&segment), expected);
    assert_eq!(segment.metadata().last_durable_frame_id, 1);
}

fn assert_metadata_uncommitted(segment: &SegmentState) {
    let bytes = fs::read(segment.metadata_path()).expect("metadata bytes");
    let metadata: SegmentMetadata =
        serde_json::from_slice(&bytes).expect("valid metadata after rollback");
    assert_eq!(metadata.last_durable_frame_id, 0);
    assert_eq!(metadata.durable_frame_count, 0);
    assert!(!metadata.has_durable_frames);
}

fn jsonl_bytes(segment: &SegmentState) -> Vec<u8> {
    fs::read(segment.incomplete_dir().join("tmux_main_screen.jsonl"))
        .expect("real JSONL file after attempted append")
}

fn segment_with_faults<const N: usize>(
    label: &str,
    faults: [StorageStage; N],
) -> (TestDirectory, SegmentState) {
    let temporary = TestDirectory::new(label);
    let stream = temporary.path().join("stream");
    let date = Date::from_calendar_date(2026, Month::July, 28).expect("date");
    let time = Time::from_hms(12, 0, 0).expect("time");
    let wall = PrimitiveDateTime::new(date, time).assume_utc();
    let segment = SegmentState::create_with_faults(
        &stream,
        "120000",
        wall,
        Duration::ZERO,
        UtcOffset::UTC,
        None,
        Duration::from_secs(300),
        FaultPlan::at(faults),
    )
    .expect("create segment");
    (temporary, segment)
}
