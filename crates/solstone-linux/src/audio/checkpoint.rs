// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Private to an open segment. Each drain appends a length, the exact
//! interleaved PCM the encoder would use, and a digest to detect a torn tail.
use super::writer::encode;
use crate::{chunking::to_i16, encoding::audio_output_plan};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

pub(crate) const NAME: &str = ".audio-v1.pcm";

#[derive(Default)]
pub(crate) struct Checkpoint {
    samples: usize,
    bytes: u64,
}

impl Checkpoint {
    pub(crate) fn save(&mut self, dir: &Path, frames: &[f32], muted: bool) -> io::Result<()> {
        let new = &frames[self.samples..];
        if new.is_empty() {
            return Ok(());
        }
        let size = u32::try_from(new.len() * 2).map_err(io::Error::other)?;
        let mut block = Vec::with_capacity(new.len() * 2 + 37);
        if self.bytes == 0 {
            block.push(u8::from(muted));
        }
        block.extend_from_slice(&size.to_le_bytes());
        block.extend(new.iter().flat_map(|&v| to_i16(v).to_le_bytes()));
        block.extend_from_slice(&Sha256::digest(&block));

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
            .open(dir.join(NAME))?;
        // A previous write could have stopped partway through. Retry from
        // the last synced offset, including when shutdown follows an error.
        file.set_len(self.bytes)?;
        if let Err(error) = file.write_all(&block) {
            // Leave the remaining space available for compressed output.
            let _ = file.set_len(self.bytes);
            return Err(error);
        }
        file.sync_data()?;
        if self.bytes == 0 {
            for name in [".metadata", ".capture_zone"] {
                if dir.join(name).try_exists()? {
                    File::open(dir.join(name))?.sync_all()?;
                }
            }
            // Segment, stream, day, captures and its parent may all be new.
            for parent in dir
                .ancestors()
                .take(5)
                .filter(|p| !p.as_os_str().is_empty())
            {
                File::open(parent)?.sync_all()?;
            }
        }
        self.bytes += block.len() as u64;
        self.samples = frames.len();
        Ok(())
    }
}

pub(crate) fn retire(dir: &Path) -> io::Result<()> {
    let directory = File::open(dir)?;
    directory.sync_all()?;
    // The first checkpoint may have failed before creating a file.
    match fs::remove_file(dir.join(NAME)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        result => result?,
    }
    directory.sync_all()
}

pub(crate) fn read(bytes: &[u8]) -> (bool, Vec<i16>) {
    let Some(&layout) = bytes.first() else {
        return (false, Vec::new());
    };
    let mut samples = Vec::new();
    let mut start = 0;
    let mut offset = 1;
    while let Some(length) = bytes.get(offset..offset + 4) {
        let len = u32::from_le_bytes(length.try_into().unwrap()) as usize;
        let end = offset + 4 + len;
        let Some(digest) = bytes.get(end..end + 32) else {
            break;
        };
        if layout > 1
            || len == 0
            || !len.is_multiple_of(4)
            || Sha256::digest(&bytes[start..end])[..] != *digest
        {
            // The length itself may be torn. Never skip past an unverified block.
            break;
        }
        samples.extend(
            bytes[offset + 4..end]
                .chunks_exact(2)
                .map(|pair| i16::from_le_bytes([pair[0], pair[1]])),
        );
        offset = end + 32;
        start = offset;
    }
    if start != bytes.len() {
        tracing::warn!("Incomplete last audio drain");
    }
    (layout == 1, samples)
}

// Only called after startup has checked every directory entry. Rebuild
// both legs even when a previous close finished just one of them.
pub(crate) fn recover(dir: &Path) -> io::Result<bool> {
    if super::writer::publish_ready(dir)? {
        return Ok(true);
    }
    let path = dir.join(NAME);
    if !path.try_exists()? {
        return Ok(false);
    }
    let (muted, samples) = read(&fs::read(path)?);
    if !samples.is_empty() {
        encode(&samples, &audio_output_plan(muted), dir).map_err(io::Error::other)?;
    } else {
        retire(dir)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::{
        ClaxonMediaDurationProbe, recover_incomplete_segments, write_segment_metadata,
    };
    use crate::sync::{collect_waiting_segments, eligible_files};

    #[test]
    fn interrupted_drain_and_interrupted_split_close_recover_once() {
        for muted in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let dir = root.path().join("20260101/desk/120000.incomplete");
            fs::create_dir_all(&dir).unwrap();
            write_segment_metadata(&dir, 1.);
            let mut checkpoint = Checkpoint::default();
            let frames = [0., 0., 0.002, -0.003, 0.001, 0.004];
            checkpoint.save(&dir, &frames[..4], muted).unwrap();
            checkpoint.save(&dir, &frames, muted).unwrap();
            checkpoint.save(&dir, &frames, muted).unwrap();
            let path = dir.join(NAME);
            assert_eq!(path.metadata().unwrap().len(), 1 + 2 * 36 + 12);
            OpenOptions::new()
                .append(true)
                .open(path)
                .unwrap()
                .write_all(if muted { &[4, 0, 0, 0, 1] } else { &[0; 512] })
                .unwrap();
            let scan =
                || recover_incomplete_segments(root.path(), 300, 1000., &ClaxonMediaDurationProbe);
            let waiting = || {
                collect_waiting_segments(root.path(), None, None)
                    .unwrap()
                    .total
            };
            if muted {
                fs::write(dir.join("mic_audio.flac"), b"partial").unwrap();
                fs::create_dir(dir.join(".sys_audio.flac.pending")).unwrap();
                assert_eq!(scan(), 0);
                assert!(dir.join(NAME).exists());
                fs::remove_dir(dir.join(".sys_audio.flac.pending")).unwrap();
            }
            assert_eq!(waiting(), 0);
            assert_eq!(scan(), 1);
            assert_eq!(scan(), 0);
            assert_eq!(waiting(), 1);
            let done = dir.with_file_name("120000_1");
            assert!(!done.join(NAME).exists());
            assert_eq!(
                eligible_files(&done).unwrap().len(),
                if muted { 2 } else { 1 }
            );
            let decoded = |name| {
                claxon::FlacReader::open(done.join(name))
                    .unwrap()
                    .samples()
                    .map(|s| s.unwrap() as i16)
                    .collect::<Vec<_>>()
            };
            let [a, b, c, d, e, f] = frames.map(to_i16);
            if muted {
                assert_eq!(decoded("mic_audio.flac"), [a, c, e]);
                assert_eq!(decoded("sys_audio.flac"), [b, d, f]);
            } else {
                assert_eq!(decoded("audio.flac"), [a, b, c, d, e, f]);
            }
        }
    }

    #[test]
    fn interrupted_publication_keeps_longer_flac_over_older_checkpoint() {
        for muted in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let dir = root.path();
            let plan = audio_output_plan(muted);
            let frames = [0.1, 0.2, 0.3, 0.4];
            encode(&frames.map(to_i16), &plan, dir).unwrap();
            let last = plan.files.last().unwrap().filename;
            let ready = dir.join(format!(".{last}.ready"));
            fs::rename(dir.join(last), ready).unwrap();
            Checkpoint::default()
                .save(dir, &frames[..2], muted)
                .unwrap();
            assert!(recover(dir).unwrap());
            assert!(!recover(dir).unwrap());
            for file in &plan.files {
                let reader = claxon::FlacReader::open(dir.join(file.filename)).unwrap();
                assert_eq!(reader.streaminfo().samples, Some(2));
            }
        }
    }

    #[test]
    fn failed_second_leg_without_checkpoint_never_queues_the_first() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("20260101/desk/120000.incomplete");
        fs::create_dir_all(&dir).unwrap();
        write_segment_metadata(&dir, 1.);
        let blocked = dir.join(".sys_audio.flac.pending");
        fs::create_dir(&blocked).unwrap();
        assert!(encode(&[1, 2, 3, 4], &audio_output_plan(true), &dir).is_err());
        fs::remove_dir(blocked).unwrap();
        assert!(!dir.join("mic_audio.flac").exists());
        assert_eq!(
            recover_incomplete_segments(root.path(), 300, 1000., &ClaxonMediaDurationProbe),
            0
        );
        assert_eq!(
            collect_waiting_segments(root.path(), None, None)
                .unwrap()
                .total,
            0
        );
    }

    #[test]
    fn shutdown_retry_replaces_only_the_partial_append() {
        let temp = tempfile::tempdir().unwrap();
        let mut saved = Checkpoint::default();
        let frames = [0.1, 0.2, 0.3, 0.4];
        saved.save(temp.path(), &frames[..2], false).unwrap();
        let path = temp.path().join(NAME);
        OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(&[0xff; 80])
            .unwrap();
        saved.save(temp.path(), &frames, false).unwrap();
        assert_eq!(read(&fs::read(path).unwrap()).1, frames.map(to_i16));
    }
}
