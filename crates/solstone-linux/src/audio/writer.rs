// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::{fs, io, path::Path};

use flac_bound::FlacEncoder;

use crate::{
    chunking::to_i16,
    encoding::{AudioFileSource, AudioOutputPlan},
    observer::AudioWriter,
};

#[derive(Default)]
pub(crate) struct FlacAudioWriter;

impl AudioWriter for FlacAudioWriter {
    fn write(
        &mut self,
        frames: &[f32],
        plan: &AudioOutputPlan,
        directory: &Path,
    ) -> Result<(), String> {
        let samples: Vec<_> = frames.iter().copied().map(to_i16).collect();
        encode(&samples, plan, directory)
    }
}

pub(super) fn encode(
    frames: &[i16],
    plan: &AudioOutputPlan,
    directory: &Path,
) -> Result<(), String> {
    if frames.is_empty() {
        return Ok(());
    }
    for file in &plan.files {
        let samples: Vec<i32> = match file.source {
            AudioFileSource::StereoInterleaved => {
                frames.iter().map(|&sample| i32::from(sample)).collect()
            }
            AudioFileSource::MicrophoneMono => frames
                .chunks_exact(2)
                .map(|frame| i32::from(frame[0]))
                .collect(),
            AudioFileSource::SystemMono => frames
                .chunks_exact(2)
                .map(|frame| i32::from(frame[1]))
                .collect(),
        };
        let temp = directory.join(format!(".{}.pending", file.filename));
        // Never truncate a linked file left next to interrupted audio.
        match std::fs::remove_file(&temp) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        let mut encoder = FlacEncoder::new()
            .ok_or("failed to allocate FLAC encoder")?
            .sample_rate(plan.sample_rate)
            .bits_per_sample(plan.bits_per_sample)
            .channels(file.channels)
            .init_file(&temp)
            .map_err(|error| format!("failed to initialize FLAC encoder: {error:?}"))?;
        let frame_count = u32::try_from(samples.len() / file.channels as usize)
            .map_err(|error| error.to_string())?;
        encoder
            .process_interleaved(&samples, frame_count)
            .map_err(|()| "FLAC encoding failed".to_owned())?;
        encoder
            .finish()
            .map_err(|_| "FLAC finalization failed".to_owned())?;
        let mut reader = claxon::FlacReader::open(&temp).map_err(|e| e.to_string())?;
        if reader.streaminfo().samples != Some(u64::from(frame_count))
            || !reader
                .samples()
                .map(Result::ok)
                .eq(samples.iter().copied().map(Some))
        {
            return Err("incomplete FLAC output".into());
        }
        fs::File::open(&temp)
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())?;
    }
    // Publish only after every output is verified and durable. The last
    // file's name records that the whole set is ready, even if the PCM
    // checkpoint ran out of space and is shorter than the FLACs.
    let last = plan.files.last().unwrap().filename;
    fs::File::open(directory)
        .and_then(|d| d.sync_all())
        .and_then(|()| {
            fs::rename(
                directory.join(format!(".{last}.pending")),
                directory.join(format!(".{last}.ready")),
            )
        })
        .and_then(|()| publish_ready(directory))
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn publish_ready(dir: &Path) -> io::Result<bool> {
    for last in ["audio.flac", "sys_audio.flac"] {
        let ready = dir.join(format!(".{last}.ready"));
        if !ready.try_exists()? {
            continue;
        }
        if last == "sys_audio.flac" {
            let mic = dir.join(".mic_audio.flac.pending");
            if mic.try_exists()? {
                fs::rename(mic, dir.join("mic_audio.flac"))?;
            } else if !dir.join("mic_audio.flac").is_file() {
                return Err(io::Error::other("missing microphone recording"));
            }
        }
        // Sync the ready name and any first leg before dropping PCM.
        super::checkpoint::retire(dir)?;
        fs::rename(ready, dir.join(last))?;
        fs::File::open(dir)?.sync_all()?;
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encoding::audio_output_plan;

    #[test]
    fn writes_stereo_and_split_mono_flac() {
        // tests/test_audio_recorder.py::test_create_flac_and_mono_flac_bytes_nonempty
        let temp = tempfile::tempdir().unwrap();
        let frames = [0.1, 0.2, 0.3, 0.4];
        let mut writer = FlacAudioWriter;
        writer
            .write(&frames, &audio_output_plan(false), temp.path())
            .unwrap();
        assert!(
            std::fs::read(temp.path().join("audio.flac"))
                .unwrap()
                .starts_with(b"fLaC")
        );
        writer
            .write(&frames, &audio_output_plan(true), temp.path())
            .unwrap();
        assert!(
            std::fs::read(temp.path().join("mic_audio.flac"))
                .unwrap()
                .starts_with(b"fLaC")
        );
        assert!(
            std::fs::read(temp.path().join("sys_audio.flac"))
                .unwrap()
                .starts_with(b"fLaC")
        );
    }

    #[test]
    fn empty_frames_writes_no_flac_file() {
        let temp = tempfile::tempdir().unwrap();
        let mut writer = FlacAudioWriter;
        writer
            .write(&[], &audio_output_plan(false), temp.path())
            .unwrap();
        assert!(!temp.path().join("audio.flac").exists());
        writer
            .write(&[], &audio_output_plan(true), temp.path())
            .unwrap();
        assert!(!temp.path().join("mic_audio.flac").exists());
        assert!(!temp.path().join("sys_audio.flac").exists());
    }

    #[test]
    fn single_leg_monitor_only_writes_valid_flac_and_resets_single_leg_failures() {
        use crate::audio::backend::FailureCounter;
        use crate::chunking::{ActiveLegs, AudioLeg, HitGate, LegBlock, StereoAccumulator};

        let legs = ActiveLegs {
            microphone: false,
            system: true,
        };
        let failures = FailureCounter::default();
        failures.set_active_legs(legs);
        assert!(!failures.failed());
        assert!(failures.block_succeeded(AudioLeg::System));
        assert_eq!(failures.count(), 0);

        let mut acc = StereoAccumulator::default();
        acc.set_active_legs(legs);
        let mut gate = HitGate::default();
        let mut all_frames = Vec::new();
        for _ in 0..3 {
            acc.push(LegBlock::new(AudioLeg::System, vec![0.25; 160]));
            let drained = acc.drain();
            assert!(!drained.report.is_imbalanced());
            assert!(gate.observe(&drained));
            all_frames.extend_from_slice(drained.interleaved());
        }
        assert!(gate.is_active());

        let temp = tempfile::tempdir().unwrap();
        let mut writer = FlacAudioWriter;
        writer
            .write(&all_frames, &audio_output_plan(false), temp.path())
            .unwrap();
        let stereo = std::fs::read(temp.path().join("audio.flac")).unwrap();
        assert!(stereo.starts_with(b"fLaC"));
        assert!(stereo.len() > 64);
        writer
            .write(&all_frames, &audio_output_plan(true), temp.path())
            .unwrap();
        assert!(
            std::fs::read(temp.path().join("sys_audio.flac"))
                .unwrap()
                .starts_with(b"fLaC")
        );
    }

    #[test]
    fn quiet_short_audio_decodes_sample_for_sample_in_both_layouts() {
        let temp = tempfile::tempdir().unwrap();
        let frames = [0.002, -0.003, -0.001, 0.0];
        let decode = |name| {
            let mut reader = claxon::FlacReader::open(temp.path().join(name)).unwrap();
            reader
                .samples()
                .map(|v| v.unwrap() as i16)
                .collect::<Vec<_>>()
        };
        for muted in [false, true] {
            FlacAudioWriter
                .write(&frames, &audio_output_plan(muted), temp.path())
                .unwrap();
        }
        let [a, b, c, d] = frames.map(to_i16);
        assert_ne!(a, 0);
        assert_eq!(decode("audio.flac"), [a, b, c, d]);
        assert_eq!(decode("mic_audio.flac"), [a, c]);
        assert_eq!(decode("sys_audio.flac"), [b, d]);
    }
}
