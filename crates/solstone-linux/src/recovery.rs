// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::segment::clamp_duration;
use claxon::{FlacReader, FlacReaderOptions};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    ffi::OsStr,
    fs::{self, File, FileTimes},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub(crate) const METADATA_FILENAME: &str = ".metadata";
pub(crate) const CAPTURE_ZONE_FILENAME: &str = ".capture_zone";

pub(crate) fn is_segment_sidecar(name: &OsStr) -> bool {
    name == METADATA_FILENAME
        || name == CAPTURE_ZONE_FILENAME
        || matches!(
            name.to_str(),
            Some(".audio.flac.pending" | ".mic_audio.flac.pending" | ".sys_audio.flac.pending")
        )
}

pub trait MediaDurationProbe {
    fn duration(&self, path: &Path) -> Option<f64>;
}

pub struct ClaxonMediaDurationProbe;

impl MediaDurationProbe for ClaxonMediaDurationProbe {
    fn duration(&self, path: &Path) -> Option<f64> {
        if !path.is_file()
            || !path
                .extension()
                .is_some_and(|suffix| suffix.eq_ignore_ascii_case("flac"))
        {
            return None;
        }
        let reader = FlacReader::open_ext(
            path,
            FlacReaderOptions {
                metadata_only: true,
                read_vorbis_comment: false,
            },
        )
        .ok()?;
        let info = reader.streaminfo();
        // Claxon represents an unknown total as None; that candidate is unreadable for this probe.
        stream_duration(info.samples, info.sample_rate)
    }
}

fn stream_duration(samples: Option<u64>, sample_rate: u32) -> Option<f64> {
    if sample_rate == 0 {
        return None;
    }
    Some(samples? as f64 / f64::from(sample_rate))
}

fn is_zero_sample_flac(path: &Path) -> bool {
    if !path
        .extension()
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case("flac"))
    {
        return false;
    }
    let Ok(mut reader) = FlacReader::open(path) else {
        return false;
    };
    if reader.streaminfo().samples == Some(0) {
        return true;
    }
    if reader.streaminfo().samples.is_none() {
        return matches!(reader.blocks().read_next_or_eof(Vec::new()), Ok(None));
    }
    false
}

#[derive(Serialize)]
struct SegmentMetadataFile {
    start_timestamp: f64,
}

/// Written once when a segment opens. Recovery reads only the start.
pub fn write_segment_metadata(segment_dir: &Path, start_timestamp: f64) {
    let document = SegmentMetadataFile { start_timestamp };
    let Ok(mut text) = serde_json::to_string(&document) else {
        tracing::warn!("Failed to write segment metadata");
        return;
    };
    text.push('\n');
    if let Err(error) = fs::write(segment_dir.join(METADATA_FILENAME), text) {
        tracing::warn!("Failed to write segment metadata: {error}");
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureZone {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz: Option<String>,
    pub utc_offset_seconds: i32,
}

pub fn write_capture_zone(segment_dir: &Path, zone: &CaptureZone) {
    let Ok(mut text) = serde_json::to_string(zone) else {
        tracing::warn!("Failed to write capture zone");
        return;
    };
    text.push('\n');
    if let Err(error) = fs::write(segment_dir.join(CAPTURE_ZONE_FILENAME), text) {
        tracing::warn!("Failed to write capture zone: {error}");
    }
}

pub fn read_capture_zone(segment_dir: &Path) -> Option<CaptureZone> {
    let text = fs::read_to_string(segment_dir.join(CAPTURE_ZONE_FILENAME)).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    serde_json::from_str(&text).ok()
}

pub fn read_segment_start(segment_dir: &Path) -> Option<f64> {
    let value: Value =
        serde_json::from_str(&fs::read_to_string(segment_dir.join(METADATA_FILENAME)).ok()?)
            .ok()?;
    // Wrong-typed timestamps deliberately degrade to the filesystem fallback; Rust keeps this boundary typed.
    value.get("start_timestamp")?.as_f64()
}

fn metadata_mtime(metadata: &fs::Metadata) -> f64 {
    use std::os::unix::fs::MetadataExt;
    metadata.mtime() as f64 + metadata.mtime_nsec() as f64 / 1e9
}

fn metadata_ctime(metadata: &fs::Metadata) -> f64 {
    use std::os::unix::fs::MetadataExt;
    metadata.ctime() as f64 + metadata.ctime_nsec() as f64 / 1e9
}

fn filesystem_duration(mtime: f64, ctime: f64, ceiling: u64) -> u64 {
    // Pinned by Python: filesystem fallback is mtime minus ctime, never now minus ctime.
    clamp_duration(mtime - ctime, ceiling)
}

fn readable_media_duration(paths: &[PathBuf], probe: &dyn MediaDurationProbe) -> Option<f64> {
    paths
        .iter()
        .filter_map(|path| probe.duration(path))
        .reduce(f64::max)
}

// Only startup calls this, with the exclusive capture-root lock still
// held and before any local writers or delivery workers start.
pub(crate) fn recover_incomplete_segments(
    root: &Path,
    ceiling: u64,
    now: f64,
    probe: &dyn MediaDurationProbe,
) -> u64 {
    if !root.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
        return 0;
    }
    let Some(days) = read_sorted_entries(root, "captures root") else {
        return 0;
    };
    let mut recovered = 0;
    for day in days {
        if !day.metadata().is_ok_and(|meta| meta.is_dir()) {
            continue;
        }
        let Some(streams) = read_sorted_entries(&day.path(), "day directory") else {
            continue;
        };
        for stream in streams {
            if !stream.metadata().is_ok_and(|meta| meta.is_dir()) {
                continue;
            }
            // The terminal engine's own recovery repairs its segments.
            if stream.file_name() == crate::terminal::STREAM_DIR {
                continue;
            }
            let Some(segments) = read_sorted_entries(&stream.path(), "stream directory") else {
                continue;
            };
            for segment in segments {
                if !segment.metadata().is_ok_and(|meta| meta.is_dir())
                    || !segment
                        .file_name()
                        .to_string_lossy()
                        .ends_with(".incomplete")
                {
                    continue;
                }
                tracing::info!(
                    "Recovering incomplete segment: {}",
                    segment.file_name().to_string_lossy()
                );
                if recover_segment(&segment.path(), ceiling, now, probe) {
                    recovered += 1;
                }
            }
        }
    }
    if recovered > 0 {
        tracing::info!("Recovered {recovered} incomplete segment(s)");
    }
    recovered
}

fn read_sorted_entries(path: &Path, label: &str) -> Option<Vec<fs::DirEntry>> {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::error!("Failed to read {label} {}: {error}", path.display());
            return None;
        }
    };
    let mut collected = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => collected.push(entry),
            Err(error) => tracing::error!(
                "Failed to read entry in {label} {}: {error}",
                path.display()
            ),
        }
    }
    collected.sort_by_key(|entry| entry.file_name());
    Some(collected)
}

fn rename_unoccupied(from: &Path, to: &Path) -> std::io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    Ok(renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)?)
}

fn mark_failed(segment_dir: &Path, now: f64) -> bool {
    let Some(prefix) = segment_dir
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".incomplete"))
    else {
        return false;
    };
    let failed = segment_dir.with_file_name(format!("{prefix}.failed"));
    match rename_unoccupied(segment_dir, &failed) {
        Ok(()) => {
            let stamp = SystemTime::UNIX_EPOCH + Duration::from_secs_f64(now.max(0.0));
            match File::open(&failed)
                .and_then(|directory| directory.set_times(FileTimes::new().set_modified(stamp)))
            {
                Ok(()) => {}
                Err(error) => tracing::warn!(
                    "Failed to stamp quarantine time for {}: {error}",
                    failed.display()
                ),
            }
            tracing::warn!(
                "Marked as failed: {} -> {}",
                segment_dir.display(),
                failed.display()
            );
        }
        Err(error) => tracing::error!(
            "Failed to mark {} as failed: {error}",
            segment_dir.display()
        ),
    }
    false
}

fn recover_segment(
    segment_dir: &Path,
    ceiling: u64,
    now: f64,
    probe: &dyn MediaDurationProbe,
) -> bool {
    let name = segment_dir.file_name().unwrap().to_string_lossy();
    let prefix = name.strip_suffix(".incomplete").unwrap();
    let Ok(entries) = fs::read_dir(segment_dir) else {
        return mark_failed(segment_dir, now);
    };
    // Establish ownership of the entire candidate before even removing
    // empty files. Delivery would follow a linked sibling.
    let mut payloads = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else { return false };
        let Ok(meta) = entry.metadata() else {
            return false;
        };
        if meta.is_symlink() || !(meta.is_file() || meta.is_dir()) {
            tracing::warn!(path = %entry.path().display(), "Leaving interrupted segment with an unexpected entry");
            return false;
        }
        if !is_segment_sidecar(&entry.file_name()) {
            payloads.push((entry.path(), meta));
        }
    }
    match crate::audio::checkpoint::recover(segment_dir) {
        // Rescan for the newly finished files, using the same validation
        // and duration rules as an interruption just after encoding.
        Ok(true) => return recover_segment(segment_dir, ceiling, now, probe),
        Ok(false) => {}
        Err(error) => {
            tracing::error!(%error, "Keeping unfinished audio for next startup");
            return false;
        }
    }
    let mut contents = Vec::new();
    let mut last_write: Option<f64> = None;
    for (path, meta) in payloads {
        if meta.is_file() {
            let empty = meta.len() == 0
                || is_zero_sample_flac(&path)
                || (path
                    .extension()
                    .is_some_and(|suffix| suffix.eq_ignore_ascii_case("flac"))
                    && probe.duration(&path) == Some(0.0));
            if empty {
                if fs::remove_file(&path).is_err() {
                    return mark_failed(segment_dir, now);
                }
                continue;
            }
            let stamp = metadata_mtime(&meta);
            last_write = Some(last_write.map_or(stamp, |prev| prev.max(stamp)));
        }
        contents.push(path);
    }
    if contents.is_empty() {
        tracing::warn!("Empty incomplete segment: {name}");
        let _ = fs::remove_file(segment_dir.join(CAPTURE_ZONE_FILENAME));
        return mark_failed(segment_dir, now);
    }
    // A restart (and even a directory change) can be hours after
    // the last frame. Only surviving payloads provide an end time.
    let mut duration = if let Some(start) = read_segment_start(segment_dir) {
        clamp_duration(last_write.unwrap_or(start) - start, ceiling)
    } else {
        let Ok(metadata) = fs::metadata(segment_dir) else {
            return false;
        };
        filesystem_duration(
            metadata_mtime(&metadata),
            metadata_ctime(&metadata),
            ceiling,
        )
    };
    if let Some(readable) = readable_media_duration(&contents, probe) {
        duration = duration.min((readable as u64).max(1));
    }
    let final_dir = segment_dir.with_file_name(format!("{prefix}_{duration}"));
    match rename_unoccupied(segment_dir, &final_dir) {
        Ok(()) => {
            if let Err(error) = File::open(final_dir.parent().unwrap()).and_then(|d| d.sync_all()) {
                tracing::error!(%error, "Could not sync recovered segment directory");
            }
            let _ = fs::remove_file(final_dir.join(METADATA_FILENAME));
            tracing::info!("Recovered: {name} -> {}", final_dir.display());
            true
        }
        Err(error) => {
            tracing::warn!("Failed to rename {name}: {error}");
            error.kind() != std::io::ErrorKind::StorageFull && mark_failed(segment_dir, now)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoMedia;
    impl MediaDurationProbe for NoMedia {
        fn duration(&self, _: &Path) -> Option<f64> {
            None
        }
    }
    struct FixedMedia(f64);
    impl MediaDurationProbe for FixedMedia {
        fn duration(&self, path: &Path) -> Option<f64> {
            path.is_file().then_some(self.0)
        }
    }

    fn incomplete(root: &Path, name: &str, now: f64) -> PathBuf {
        let path = root
            .join("20260403/archon")
            .join(format!("{name}.incomplete"));
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("screen.webm"), b"x").unwrap();
        File::open(path.join("screen.webm"))
            .unwrap()
            .set_times(
                FileTimes::new()
                    .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs_f64(now)),
            )
            .unwrap();
        let directory = File::open(&path).unwrap();
        directory
            .set_times(
                FileTimes::new()
                    .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs_f64(now - 300.0)),
            )
            .unwrap();
        path
    }
    fn names(root: &Path) -> Vec<String> {
        fs::read_dir(root.join("20260403/archon"))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    }
    fn age(path: &Path, now: f64) {
        File::open(path)
            .unwrap()
            .set_times(
                FileTimes::new()
                    .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs_f64(now - 300.0)),
            )
            .unwrap();
    }

    // tests/test_sync.py::TestRecovery::test_recovers_old_incomplete
    #[test]
    fn recovers_old() {
        let t = tempfile::tempdir().unwrap();
        incomplete(t.path(), "140000", 1000.0);
        assert_eq!(
            recover_incomplete_segments(t.path(), 300, 1000.0, &NoMedia),
            1
        );
        assert!(
            names(t.path())
                .iter()
                .any(|name| name.starts_with("140000_"))
        );
    }
    // tests/test_sync.py::TestRecovery::test_recovers_with_metadata
    #[test]
    fn metadata_duration() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        write_segment_metadata(&path, 940.0);
        age(&path, 1000.0);
        recover_incomplete_segments(t.path(), 300, 1000.0, &NoMedia);
        assert!(path.with_file_name("140000_60").exists());
    }
    // tests/test_sync.py::TestRecovery::test_recovery_metadata_duration_clamps_to_window_ceiling
    #[test]
    fn metadata_ceiling() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        write_segment_metadata(&path, 0.0);
        age(&path, 1000.0);
        recover_incomplete_segments(t.path(), 60, 1000.0, &NoMedia);
        assert!(path.with_file_name("140000_60").exists());
    }
    // tests/test_sync.py::TestRecovery::test_recovery_filesystem_fallback_duration_clamps_to_window_ceiling
    #[test]
    fn filesystem_ceiling() {
        assert_eq!(filesystem_duration(1000.0, 0.0, 60), 60);
    }
    // tests/test_sync.py::TestRecovery::test_recovery_bounds_duration_by_readable_flac
    #[test]
    fn real_flac_bounds_duration() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/testdata/silence-4s-16khz.flac"
            ),
            path.join("audio.flac"),
        )
        .unwrap();
        write_segment_metadata(&path, 0.0);
        age(&path, 1000.0);
        recover_incomplete_segments(t.path(), 300, 1000.0, &ClaxonMediaDurationProbe);
        assert!(path.with_file_name("140000_4").exists());
    }
    // tests/test_sync.py::TestRecovery::test_recovery_webm_only_uses_ceiling_clamped_elapsed
    #[test]
    fn webm_uses_ceiling() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        write_segment_metadata(&path, 0.0);
        age(&path, 1000.0);
        recover_incomplete_segments(t.path(), 60, 1000.0, &NoMedia);
        assert!(path.with_file_name("140000_60").exists());
    }
    #[test]
    fn restart_time_and_directory_age_do_not_change_the_last_screen_write() {
        for now in [800.0, 1002.0, 5000.0] {
            let t = tempfile::tempdir().unwrap();
            let path = incomplete(t.path(), "140000", 1000.0);
            write_segment_metadata(&path, 984.5);
            let final_dir = path.with_file_name("140000_15");
            assert_eq!(recover_incomplete_segments(t.path(), 300, now, &NoMedia), 1);
            assert_eq!(fs::read(final_dir.join("screen.webm")).unwrap(), b"x");
            assert_eq!(recover_incomplete_segments(t.path(), 300, now, &NoMedia), 0);
        }
    }

    #[test]
    fn malformed_start_preserves_filesystem_fallback_even_on_immediate_restart() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        fs::write(path.join(METADATA_FILENAME), b"{").unwrap();
        assert_eq!(
            recover_incomplete_segments(t.path(), 60, 1000.0, &NoMedia),
            1
        );
        assert!(path.with_file_name("140000_1").join("screen.webm").exists());
    }

    #[test]
    fn a_double_collision_leaves_the_start_and_both_destinations_intact() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        write_segment_metadata(&path, 984.0);
        let occupied = path.with_file_name("140000_16");
        let failed = path.with_file_name("140000.failed");
        fs::create_dir(&occupied).unwrap();
        fs::create_dir(&failed).unwrap();
        fs::write(path.join(CAPTURE_ZONE_FILENAME), b"zone").unwrap();
        for now in [1001.0, 6000.0] {
            assert_eq!(recover_incomplete_segments(t.path(), 300, now, &NoMedia), 0);
            assert_eq!(read_segment_start(&path), Some(984.0));
            assert_eq!(fs::read(path.join("screen.webm")).unwrap(), b"x");
            assert_eq!(fs::read(path.join(CAPTURE_ZONE_FILENAME)).unwrap(), b"zone");
            assert_eq!(fs::read_dir(&occupied).unwrap().count(), 0);
            assert_eq!(fs::read_dir(&failed).unwrap().count(), 0);
        }
    }

    // tests/test_sync.py::TestRecovery::test_marks_empty_as_failed
    #[test]
    fn empty_is_failed() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        fs::remove_file(path.join("screen.webm")).unwrap();
        age(&path, 1000.0);
        assert_eq!(
            recover_incomplete_segments(t.path(), 300, 1000.0, &NoMedia),
            0
        );
        assert!(path.with_file_name("140000.failed").exists());
    }

    #[test]
    fn zero_byte_and_zero_sample_media_are_removed_and_empty_segment_fails() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        fs::write(path.join("screen.webm"), b"").unwrap();
        fs::write(path.join("audio.flac"), b"").unwrap();
        age(&path, 1000.0);
        assert_eq!(
            recover_incomplete_segments(t.path(), 300, 1000.0, &ClaxonMediaDurationProbe),
            0
        );
        let failed = path.with_file_name("140000.failed");
        assert!(failed.exists());
        assert!(!failed.join("screen.webm").exists());
        assert!(!failed.join("audio.flac").exists());

        // A valid zero-sample FLAC header alongside a real screen file is dropped
        // without aborting recovery of the sibling media.
        let t2 = tempfile::tempdir().unwrap();
        let path2 = incomplete(t2.path(), "150000", 1000.0);
        let encoder = flac_bound::FlacEncoder::new()
            .unwrap()
            .sample_rate(16_000)
            .bits_per_sample(16)
            .channels(1)
            .init_file(&path2.join("audio.flac"))
            .unwrap();
        encoder.finish().unwrap();
        assert!(path2.join("audio.flac").metadata().unwrap().len() > 0);
        write_segment_metadata(&path2, 940.0);
        age(&path2, 1000.0);
        assert_eq!(
            recover_incomplete_segments(t2.path(), 300, 1000.0, &ClaxonMediaDurationProbe),
            1
        );
        let recovered = path2.with_file_name("150000_60");
        assert!(recovered.exists());
        assert!(!recovered.join("audio.flac").exists());
        assert!(recovered.join("screen.webm").exists());
    }
    // tests/test_sync.py::TestRecovery::test_mark_failed_stamps_quarantine_mtime
    #[test]
    fn failed_stamp() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        fs::remove_file(path.join("screen.webm")).unwrap();
        age(&path, 1000.0);
        recover_incomplete_segments(t.path(), 300, 1000.0, &NoMedia);
        let stamp = metadata_mtime(&fs::metadata(path.with_file_name("140000.failed")).unwrap());
        assert!((stamp - 1000.0).abs() < 0.01);
    }
    // tests/test_sync.py::TestRecovery::test_metadata_removed_on_recovery
    #[test]
    fn metadata_removed() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        write_segment_metadata(&path, 940.0);
        age(&path, 1000.0);
        recover_incomplete_segments(t.path(), 300, 1000.0, &NoMedia);
        assert!(
            !path
                .with_file_name("140000_60")
                .join(METADATA_FILENAME)
                .exists()
        );
    }
    // tests/test_sync.py::TestRecovery::test_no_captures_dir
    #[test]
    fn no_root() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(
            recover_incomplete_segments(&t.path().join("missing"), 300, 1000.0, &NoMedia),
            0
        );
    }
    // both duration paths and subsecond media floor at one.
    #[test]
    fn floors() {
        assert_eq!(clamp_duration(0.5, 300), 1);
        assert_eq!(filesystem_duration(0.5, 0.0, 300), 1);
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        write_segment_metadata(&path, 999.5);
        age(&path, 1000.0);
        recover_incomplete_segments(t.path(), 300, 1000.0, &FixedMedia(0.5));
        assert!(path.with_file_name("140000_1").exists());
    }
    // failed rename quarantines that segment and scanning continues.
    #[test]
    fn rename_failure_continues() {
        let t = tempfile::tempdir().unwrap();
        let first = incomplete(t.path(), "120000", 1000.0);
        write_segment_metadata(&first, 940.0);
        age(&first, 1000.0);
        let collision = first.with_file_name("120000_60");
        fs::create_dir(&collision).unwrap();
        fs::write(collision.join("occupied"), b"x").unwrap();
        let second = incomplete(t.path(), "130000", 1000.0);
        write_segment_metadata(&second, 940.0);
        age(&second, 1000.0);
        assert_eq!(
            recover_incomplete_segments(t.path(), 300, 1000.0, &NoMedia),
            1
        );
        assert!(first.with_file_name("120000.failed").exists());
        assert!(second.with_file_name("130000_60").exists());
    }
    // subdirectories count as content.
    #[test]
    fn subdirectory_is_content() {
        let t = tempfile::tempdir().unwrap();
        let path = incomplete(t.path(), "140000", 1000.0);
        fs::remove_file(path.join("screen.webm")).unwrap();
        fs::create_dir(path.join("nested")).unwrap();
        write_segment_metadata(&path, 940.0);
        assert!(recover_segment(&path, 300, 1000.0, &NoMedia));
    }
    // media candidates use max duration and swallow individual failures.
    #[test]
    fn probe_max_and_errors() {
        struct Probe;
        impl MediaDurationProbe for Probe {
            fn duration(&self, path: &Path) -> Option<f64> {
                match path.file_name()?.to_str()? {
                    "a.flac" => Some(2.0),
                    "b.flac" => Some(4.0),
                    _ => None,
                }
            }
        }
        let paths = vec!["bad.flac", "a.flac", "b.flac"]
            .into_iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        assert_eq!(readable_media_duration(&paths, &Probe), Some(4.0));
    }
    // Claxon accepts case-insensitive FLAC suffixes and rejects directories.
    #[test]
    fn probe_file_filter() {
        let t = tempfile::tempdir().unwrap();
        let upper = t.path().join("A.FLAC");
        fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/testdata/silence-4s-16khz.flac"
            ),
            &upper,
        )
        .unwrap();
        assert_eq!(ClaxonMediaDurationProbe.duration(&upper), Some(4.0));
        let dir = t.path().join("D.flac");
        fs::create_dir(&dir).unwrap();
        assert_eq!(ClaxonMediaDurationProbe.duration(&dir), None);
    }
    // zero sample rates are rejected by the probe contract.
    #[test]
    fn zero_rate_guard() {
        assert_eq!(stream_duration(Some(64_000), 0), None);
        assert_eq!(stream_duration(None, 16_000), None);
    }

    #[test]
    fn linked_tree_and_mixed_files_stay_untouched_beside_a_recoverable_neighbor() {
        use std::os::unix::fs::symlink;
        let t = tempfile::tempdir().unwrap();
        let captures = t.path().join("captures");
        let foreign = incomplete(&t.path().join("other"), "140000", 1000.0);
        let mixed = incomplete(&captures, "130000", 1000.0);
        let good = incomplete(&captures, "150000", 1000.0);
        symlink(t.path().join("other/20260403"), captures.join("20260404")).unwrap();
        symlink(foreign.join("screen.webm"), mixed.join("sibling.webm")).unwrap();
        fs::write(mixed.join("empty"), b"").unwrap();
        write_segment_metadata(&good, 990.0);
        assert_eq!(
            recover_incomplete_segments(&captures, 300, 1000.0, &NoMedia),
            1
        );
        assert_eq!(fs::read(foreign.join("screen.webm")).unwrap(), b"x");
        assert!(mixed.join("empty").is_file());
        assert!(mixed.join("sibling.webm").is_symlink());
        assert!(
            good.with_file_name("150000_10")
                .join("screen.webm")
                .is_file()
        );
    }

    // in-flight legacy sidecars from the previous writer still recover.
    #[test]
    fn legacy_sidecar_reads_and_recovers() {
        const LEGACY: &[u8] = b"{\"start_timestamp\":1700000000.00000000}";
        assert_eq!(LEGACY.len(), 39);

        let t = tempfile::tempdir().unwrap();
        let now = 1_700_000_060.0;
        let path = incomplete(t.path(), "140000", now);
        fs::write(path.join(METADATA_FILENAME), LEGACY).unwrap();
        age(&path, now);
        assert_eq!(read_segment_start(&path), Some(1_700_000_000.0));
        assert_eq!(recover_incomplete_segments(t.path(), 300, now, &NoMedia), 1);
        assert!(path.with_file_name("140000_60").exists());

        let extra = t.path().join("extra");
        fs::create_dir(&extra).unwrap();
        fs::write(
            extra.join(METADATA_FILENAME),
            br#"{"start_timestamp":1700000000.00000000,"unknown":true,"also":1}"#,
        )
        .unwrap();
        assert_eq!(read_segment_start(&extra), Some(1_700_000_000.0));
    }

    #[test]
    fn metadata_document_byte_shape() {
        let t = tempfile::tempdir().unwrap();
        write_segment_metadata(t.path(), 1234.5);
        assert_eq!(
            fs::read_to_string(t.path().join(METADATA_FILENAME)).unwrap(),
            "{\"start_timestamp\":1234.5}\n"
        );
    }

    #[test]
    fn capture_zone_serialization_and_read() {
        let t = tempfile::tempdir().unwrap();
        let zone = CaptureZone {
            tz: None,
            utc_offset_seconds: 0,
        };
        write_capture_zone(t.path(), &zone);
        let raw = fs::read_to_string(t.path().join(CAPTURE_ZONE_FILENAME)).unwrap();
        assert_eq!(raw, "{\"utc_offset_seconds\":0}\n");
        assert_eq!(read_capture_zone(t.path()), Some(zone));

        let zone_with_tz = CaptureZone {
            tz: Some("America/Denver".into()),
            utc_offset_seconds: -25200,
        };
        write_capture_zone(t.path(), &zone_with_tz);
        assert_eq!(read_capture_zone(t.path()), Some(zone_with_tz));
    }

    #[test]
    fn recovery_preserves_capture_zone_with_media() {
        let t = tempfile::tempdir().unwrap();
        let now = 1_700_000_060.0;
        let path = incomplete(t.path(), "140000", now);
        write_segment_metadata(&path, 1_700_000_000.0);
        let zone = CaptureZone {
            tz: Some("Asia/Kolkata".into()),
            utc_offset_seconds: 19800,
        };
        write_capture_zone(&path, &zone);
        age(&path, now);

        assert_eq!(recover_incomplete_segments(t.path(), 300, now, &NoMedia), 1);
        let final_dir = path.with_file_name("140000_60");
        assert!(final_dir.exists());
        assert!(!final_dir.join(METADATA_FILENAME).exists());
        assert_eq!(read_capture_zone(&final_dir), Some(zone));
    }

    #[test]
    fn recovery_cleans_up_zone_only_incomplete() {
        let t = tempfile::tempdir().unwrap();
        let now = 1_700_000_060.0;
        let path = incomplete(t.path(), "140000", now);
        fs::remove_file(path.join("screen.webm")).unwrap();
        let zone = CaptureZone {
            tz: Some("America/Denver".into()),
            utc_offset_seconds: -25200,
        };
        write_capture_zone(&path, &zone);
        age(&path, now);

        assert_eq!(recover_incomplete_segments(t.path(), 300, now, &NoMedia), 0);
        assert!(!path.exists());
        assert!(!path.with_file_name("140000_60").exists());
        let failed_dir = path.with_file_name("140000.failed");
        assert!(failed_dir.exists());
        assert!(!failed_dir.join(CAPTURE_ZONE_FILENAME).exists());
    }

    #[test]
    fn activity_files_recover_and_keep_distinct_names() {
        let t = tempfile::tempdir().unwrap();
        let now = 1_700_000_060.0;
        let path = t.path().join("20260403/archon/120000.incomplete");
        fs::create_dir_all(&path).unwrap();
        let first = "120000_1_desktop_activity.jsonl";
        let second = "120000_2_desktop_activity.jsonl";
        fs::write(path.join(first), b"{\"v\":1}\n").unwrap();
        fs::write(path.join(second), b"{\"v\":1}\n").unwrap();
        age(&path, now);

        assert_eq!(recover_incomplete_segments(t.path(), 300, now, &NoMedia), 1);
        let parent = t.path().join("20260403/archon");
        let dirs: Vec<_> = fs::read_dir(&parent)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        assert_eq!(dirs.len(), 1);
        let final_dir = &dirs[0];
        assert!(
            final_dir
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("120000_")
        );
        assert!(
            !final_dir
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with(".incomplete")
        );
        assert!(final_dir.join(first).is_file());
        assert!(final_dir.join(second).is_file());
        assert_eq!(fs::read(final_dir.join(first)).unwrap(), b"{\"v\":1}\n");
        assert_eq!(fs::read(final_dir.join(second)).unwrap(), b"{\"v\":1}\n");
    }

    #[test]
    fn startup_recovery_leaves_the_terminal_folder_to_its_engine() {
        let temp = tempfile::tempdir().unwrap();
        let captures = temp.path().join("captures");
        let stream = captures.join("20261108/_tmux");
        let incomplete = stream.join("101500.incomplete");
        fs::create_dir_all(&incomplete).unwrap();
        fs::write(incomplete.join("tmux_main_screen.jsonl"), b"{}\n").unwrap();
        fs::write(stream.join("101500.incomplete.meta"), b"{}").unwrap();
        let recovered = recover_incomplete_segments(&captures, 300, 4_000_000_000.0, &NoMedia);
        assert_eq!(recovered, 0);
        assert!(
            incomplete.is_dir(),
            "it stays for the engine's own recovery"
        );
        assert!(stream.join("101500.incomplete.meta").exists());
    }
}
