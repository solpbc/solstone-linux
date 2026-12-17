// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One writer owns the live directory. Only renamed, immutable sends are visible
//! to delivery. No receipt or draft is shared with the ordinary audio spool.
use super::{ensure, save, sync, write};
use crate::tile_view::b64_encode;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Serialize)]
struct Part<'a> {
    v: u8,
    source: &'static str,
    id: &'a str,
    index: u64,
    items: [Item; 1],
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Item {
    Voice { at_ms: u64, data: String },
    Writing { data: String },
}
#[derive(Serialize)]
struct Writing<'a> {
    typing_ms: &'a [[u64; 2]],
    text: &'a str,
}
#[derive(Serialize)]
struct Finish<'a> {
    v: u8,
    source: &'static str,
    id: &'a str,
    owner: bool,
    opened_at: &'a str,
    duration_ms: u64,
    parts: u64,
    parts_sha256: String,
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    id: String,
    opened_at: String,
    duration_ms: u64,
    typing_ms: Vec<[u64; 2]>,
    typing: bool,
    text: String,
    // Start and committed sample count for each uninterrupted microphone run.
    voice: Vec<[u64; 2]>,
    #[serde(default)]
    marked: bool,
}
pub(super) struct Draft {
    dir: PathBuf,
    state: Snapshot,
    stream: Option<File>,
    resume_ms: u64,
}

fn id() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    let h = format!("{:032x}", u128::from_be_bytes(bytes));
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    ))
}

fn wav(samples: &[u8], offset: Option<u64>) -> Vec<u8> {
    let n = samples.len() as u32;
    let extra = if offset.is_some() { 28 } else { 0 };
    let mut out = Vec::with_capacity(44 + extra + samples.len());
    out.extend(b"RIFF");
    out.extend((36 + extra as u32 + n).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(16000u32.to_le_bytes());
    out.extend(32000u32.to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(n.to_le_bytes());
    out.extend(samples);
    if let Some(offset) = offset {
        out.extend(b"LIST\x14\0\0\0glw1samp\x08\0\0\0");
        out.extend(offset.to_le_bytes());
    }
    out
}

impl Draft {
    pub(super) fn open(root: &Path, opened_at: String) -> io::Result<Self> {
        let dir = root.join("live");
        let state = Snapshot {
            id: id()?,
            opened_at,
            duration_ms: 0,
            typing_ms: vec![],
            typing: false,
            text: String::new(),
            voice: vec![],
            marked: true,
        };
        fs::create_dir(&dir)?;
        sync(root)?;
        save(&dir.join("snapshot"), &state)?;
        Ok(Self {
            dir,
            state,
            stream: None,
            resume_ms: 0,
        })
    }

    pub(super) fn checkpoint(&mut self, ms: u64) -> io::Result<()> {
        let s = &mut self.state;
        s.duration_ms = s.duration_ms.max(ms);
        if s.typing {
            s.typing_ms.last_mut().unwrap()[1] = s.duration_ms;
        }
        save(&self.dir.join("snapshot"), s)
    }

    pub(super) fn mode(&mut self, ms: u64, typing: bool) -> io::Result<()> {
        if self.state.typing == typing {
            return Ok(());
        }
        self.stream = None;
        if typing {
            self.state.typing_ms.push([ms, ms]);
        } else {
            self.state.typing_ms.last_mut().unwrap()[1] = ms;
        }
        self.state.typing = typing;
        self.checkpoint(ms)
    }

    pub(super) fn begin_edit(&self) -> io::Result<()> {
        fs::rename(self.dir.join("snapshot"), self.dir.join("editing"))?;
        sync(&self.dir)
    }
    pub(super) fn replace(&mut self, ms: u64, text: String) -> io::Result<()> {
        if !self.state.typing {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Invalidate before replacing. A failed replacement must never cause
        // the previous thought to be published as the final one on recovery.
        if !self.dir.join("editing").try_exists()? {
            self.begin_edit()?;
        }
        self.state.text = text;
        self.checkpoint(ms)?;
        fs::remove_file(self.dir.join("editing"))?;
        sync(&self.dir)
    }

    pub(super) fn stop_audio(&mut self, elapsed: std::time::Duration) {
        self.stream = None;
        self.resume_ms = 0;
        let end = (elapsed.as_nanos() / 62500) as u64;
        // A device can lead the host clock across a hole. Keep file indices
        // stable on disk, including a completely excluded last callback.
        for [start, count] in self.state.voice.iter_mut().rev() {
            let keep = end.saturating_sub(*start * 16);
            if *count <= keep && *start * 16 <= end {
                break;
            }
            *count = keep.min(*count);
        }
    }

    pub(super) fn gap(&mut self, missing: usize) {
        self.stream = None;
        if let Some(&[at, count]) = self.state.voice.last() {
            self.resume_ms = at + (count + missing as u64) / 16;
        }
    }

    pub(super) fn samples(&mut self, elapsed: std::time::Duration, pcm: &[i16]) -> io::Result<()> {
        let ms = elapsed.as_millis() as u64;
        if self.state.typing || pcm.is_empty() {
            return Ok(());
        }
        let s = &mut self.state;
        if self.stream.is_none() {
            let at = ms
                .saturating_sub((pcm.len() as u64).div_ceil(16))
                .max(s.typing_ms.last().map_or(0, |m| m[1]))
                .max(self.resume_ms);
            let f = File::options()
                .create_new(true)
                .write(true)
                .open(self.dir.join(format!("mic-{}", s.voice.len())))?;
            s.voice.push([at, 0]);
            self.stream = Some(f);
        }
        let [_, count] = s.voice.last_mut().unwrap();
        let bytes: Vec<u8> = pcm.iter().flat_map(|x| x.to_le_bytes()).collect();
        let f = self.stream.as_mut().unwrap();
        f.write_all(&bytes)?;
        f.sync_data()?;
        *count += pcm.len() as u64;
        self.checkpoint(ms)
    }
}

pub(super) fn recover(root: &Path) -> io::Result<()> {
    let live = root.join("live");
    if live.join("editing").try_exists()? {
        // The final replacement is unknown. Never publish the previous text
        // or let the damaged entry prevent the next session from opening.
        fs::rename(live, root.join(format!("interrupted-{}", id()?)))?;
        sync(root)?;
        return Err(io::ErrorKind::InvalidData.into());
    }
    if live.try_exists()?
        && !live.join("snapshot").try_exists()?
        && fs::read_dir(&live)?.next().is_none()
    {
        fs::remove_dir(live)?;
        return sync(root);
    }
    freeze(root)
}

pub(super) fn freeze(root: &Path) -> io::Result<()> {
    let live = root.join("live");
    if !live.try_exists()? {
        return Ok(());
    }
    if live.join("editing").try_exists()? {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let s: Snapshot = serde_json::from_reader(File::open(live.join("snapshot"))?)?;
    let id = &s.id;
    if id.len() != 36 || !id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-') {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if !s.text.is_empty() || (s.duration_ms >= 3000 && s.voice.iter().any(|v| v[1] > 0)) {
        let stage = root.join("packing");
        ensure(&stage)?;
        let mut aggregate = Sha256::new();
        let mut index = 0u64;
        let mut part = |item: Item| -> io::Result<()> {
            let body = serde_json::to_vec(&Part {
                v: 1,
                source: "glow",
                id,
                index,
                items: [item],
            })?;
            if body.len() > 4 * 1024 * 1024 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            aggregate.update(Sha256::digest(&body));
            write(&stage.join(index.to_string()), &body)?;
            index += 1;
            Ok(())
        };
        for (i, &[start, count]) in s.voice.iter().enumerate() {
            let mut f = File::open(live.join(format!("mic-{i}")))?;
            let mut offset = 0;
            while offset < count {
                let n = (count - offset).min(60 * 16000);
                let mut bytes = vec![0; (n * 2) as usize];
                f.read_exact(&mut bytes)?;
                part(Item::Voice {
                    at_ms: start + offset / 16,
                    data: b64_encode(&wav(&bytes, s.marked.then_some(offset))),
                })?;
                offset += n;
            }
        }
        if !s.typing_ms.is_empty() {
            let record = serde_json::to_vec(&Writing {
                typing_ms: &s.typing_ms,
                text: &s.text,
            })?;
            for chunk in record.chunks(2 * 1024 * 1024) {
                part(Item::Writing {
                    data: b64_encode(chunk),
                })?;
            }
        }
        let finish = Finish {
            v: 1,
            source: "glow",
            id,
            owner: true,
            opened_at: &s.opened_at,
            duration_ms: s
                .voice
                .iter()
                .map(|[at, count]| at + count / 16)
                .fold(s.duration_ms, u64::max),
            parts: index,
            parts_sha256: format!("{:x}", aggregate.finalize()),
        };
        save(&stage.join("finish"), &finish)?;
        let ready = root.join(format!("ready-{id}"));
        if !ready.try_exists()? {
            fs::rename(&stage, &ready)?;
        } else if fs::read(ready.join("finish"))? != serde_json::to_vec(&finish)? {
            return Err(io::ErrorKind::InvalidData.into());
        } else {
            fs::remove_dir_all(stage)?;
        }
        sync(root)?;
    }
    retire(root, &live)
}

pub(super) fn retire(root: &Path, dir: &Path) -> io::Result<()> {
    let gone = root.join(format!("done-{}", id()?));
    fs::rename(dir, &gone)?;
    sync(root)?;
    fs::remove_dir_all(gone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile_view::b64_decode;
    use serde_json::Value;
    const WHEN: &str = "2026-12-12T23:59:59.999-07:00";
    fn open(root: &Path) -> Draft {
        Draft::open(root, WHEN.into()).unwrap()
    }
    fn send(root: &Path) -> Option<PathBuf> {
        fs::read_dir(root)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .starts_with("ready-")
            })
    }
    fn value(p: PathBuf) -> Value {
        serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
    }
    #[test]
    fn glow_crash_at_cutoff_and_discard() {
        for (ms, voice, text, kept) in [
            (2999, true, "", false),
            (3000, true, "", true),
            (8000, false, "", false),
            (0, false, "🌻", true),
        ] {
            let d = tempfile::tempdir().unwrap();
            let mut draft = open(d.path());
            if voice {
                draft
                    .samples(std::time::Duration::from_millis(100), &[0; 1599])
                    .unwrap();
            }
            draft.mode(ms.min(200), true).unwrap();
            draft.replace(ms, "old".into()).unwrap();
            draft.replace(ms, text.into()).unwrap();
            draft.checkpoint(ms).unwrap();
            drop(draft);
            freeze(d.path()).unwrap();
            assert_eq!(send(d.path()).is_some(), kept);
            assert!(!d.path().join("live").exists());
        }
    }
    #[test]
    fn glow_recording_and_gap() {
        assert_eq!(
            b64_encode(&wav(&[254, 255], Some(960000))),
            "UklGRkIAAABXQVZFZm10IBAAAAABAAEAgD4AAAB9AAACABAAZGF0YQIAAAD+/0xJU1QUAAAAZ2x3MXNhbXAIAAAAAKYOAAAAAAA="
        );
        let d = tempfile::tempdir().unwrap();
        let mut draft = open(d.path());
        for i in 1..=120 {
            draft
                .samples(std::time::Duration::from_secs(i), &vec![i as i16; 16000])
                .unwrap();
        }
        draft
            .samples(std::time::Duration::from_millis(120001), &[-2])
            .unwrap();
        draft.gap(320);
        draft
            .samples(std::time::Duration::from_millis(120021), &[42; 16])
            .unwrap();
        drop(draft);
        freeze(d.path()).unwrap();
        let dir = send(d.path()).unwrap();
        assert_eq!(value(dir.join("finish"))["parts"], 4);
        for minute in 0..2 {
            let item = value(dir.join(minute.to_string()));
            let data = b64_decode(item["items"][0]["data"].as_str().unwrap()).unwrap();
            let pcm: Vec<u8> = (1..=60)
                .flat_map(|s| i16::to_le_bytes(s + 60 * minute).repeat(16000))
                .collect();
            assert_eq!(data, wav(&pcm, Some(minute as u64 * 960000)));
        }
        let tail = value(dir.join("2"));
        assert_eq!(
            tail["items"][0]["data"],
            b64_encode(&wav(&[254, 255], Some(1920000)))
        );
        assert_eq!(value(dir.join("3"))["items"][0]["at_ms"], 120020);
        assert_eq!(wav(&[254, 255], None).len(), 46);
    }

    #[test]
    fn glow_loss_with_hole_trims_all_future_samples() {
        use std::time::Duration;
        let d = tempfile::tempdir().unwrap();
        let mut draft = open(d.path());
        draft.samples(Duration::from_millis(10), &[1; 192]).unwrap();
        draft.gap(16);
        draft.samples(Duration::from_millis(11), &[2; 16]).unwrap();
        draft.stop_audio(Duration::from_millis(11));
        draft.mode(11, true).unwrap();
        draft.checkpoint(3000).unwrap();
        drop(draft);
        let path = d.path().join("live/mic-0");
        fs::write(&path, [1; 351]).unwrap();
        assert!(freeze(d.path()).is_err());
        assert!(send(d.path()).is_none());
        assert!(path.exists());
        fs::write(path, [1; 384]).unwrap();
        freeze(d.path()).unwrap();
        let dir = send(d.path()).unwrap();
        assert_eq!(value(dir.join("finish"))["parts"], 2);
        assert_eq!(
            value(dir.join("0"))["items"][0]["data"],
            b64_encode(&wav(&[1; 352], Some(0)))
        );
    }

    #[test]
    fn old_live_and_ready_keep_identical_retries() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = open(d.path());
        draft.state.id = "db54e2b0-708d-4074-bab8-fd5578e77180".into();
        draft.state.marked = false;
        draft
            .samples(std::time::Duration::from_secs(3), &[123; 48000])
            .unwrap();
        let live = d.path().join("live");
        let mut old = value(live.join("snapshot"));
        old.as_object_mut().unwrap().remove("marked");
        drop(draft);
        let bytes = fs::read(live.join("mic-0")).unwrap();
        freeze(d.path()).unwrap();
        let ready = send(d.path()).unwrap();
        let part = fs::read(ready.join("0")).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&part)),
            "952f304aea33dbda335e1f22492446a149f116ed318b54494c93d1c11bb63e80"
        );
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(fs::read(ready.join("finish")).unwrap())
            ),
            "b03f22109d3d05ad0689c4013e7e17b92154961647bf24af991227367e91e085"
        );
        fs::create_dir(&live).unwrap();
        save(&live.join("snapshot"), &old).unwrap();
        fs::write(live.join("mic-0"), bytes).unwrap();
        recover(d.path()).unwrap();
        assert_eq!(fs::read(ready.join("0")).unwrap(), part);
        assert!(!live.exists());
        drop(open(d.path()));
    }

    #[test]
    fn glow_published_writing_vector() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = Draft::open(d.path(), "2026-12-12T23:59:58.000-07:00".into()).unwrap();
        draft.state.id = "db54e2b0-708d-4074-bab8-fd5578e77180".into();
        draft.mode(10, true).unwrap();
        draft.replace(20, "café".into()).unwrap();
        drop(draft);
        freeze(d.path()).unwrap();
        let dir = send(d.path()).unwrap();
        let hash = |name: &str| format!("{:x}", Sha256::digest(fs::read(dir.join(name)).unwrap()));
        assert_eq!(
            hash("0"),
            "d3dfe0d0d3f060921a425dcc86fe338c8b8786d4c70f12076009d88dc314a9ab"
        );
        assert_eq!(
            hash("finish"),
            "6f88330e0e2d7cb085d615e57f77e6bea1d62b6f2b0dc502c7d25187959ded31"
        );
    }

    #[test]
    fn glow_interrupted_edit_cannot_publish() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = open(d.path());
        draft.mode(0, true).unwrap();
        draft.replace(1, "before".into()).unwrap();
        save(&draft.dir.join("editing"), &true).unwrap();
        drop(draft);
        assert!(freeze(d.path()).is_err());
        assert!(send(d.path()).is_none());
    }
    #[test]
    fn glow_frozen_midnight_long_writing_and_microphone() {
        let d = tempfile::tempdir().unwrap();
        let mut draft = open(d.path());
        let text = format!("{}🌻", "x".repeat((2 << 20) - 52));
        draft
            .samples(std::time::Duration::from_millis(60001), &vec![-1; 960015])
            .unwrap();
        draft.mode(60001, true).unwrap();
        draft
            .samples(std::time::Duration::from_millis(60100), &[1; 100])
            .unwrap();
        draft.replace(61000, text.clone()).unwrap();
        draft.mode(62000, false).unwrap();
        draft
            .samples(std::time::Duration::from_millis(63000), &[9; 16000])
            .unwrap();
        draft.mode(63000, true).unwrap();
        drop(draft);
        freeze(d.path()).unwrap();
        let dir = send(d.path()).unwrap();
        let f = value(dir.join("finish"));
        assert_eq!(f["opened_at"], WHEN);
        assert_eq!(f["parts"], 5);
        let mut hashes = vec![];
        let mut record = vec![];
        for i in 0..5 {
            let raw = fs::read(dir.join(i.to_string())).unwrap();
            assert!(raw.len() < 4 << 20);
            hashes.extend(Sha256::digest(&raw));
            let body: Value = serde_json::from_slice(&raw).unwrap();
            assert_eq!(body["index"], i);
            let item = &body["items"][0];
            let bytes = b64_decode(item["data"].as_str().unwrap()).unwrap();
            if i < 3 {
                assert_eq!(item["at_ms"], [0, 60000, 62000][i]);
                assert_eq!(
                    &bytes[bytes.len() - 8..],
                    &[0_u64, 960000, 0][i].to_le_bytes()
                );
                assert_eq!(bytes.len(), 72 + [1920000, 30, 32000][i]);
                assert_eq!(&bytes[..4], b"RIFF");
            } else {
                if i == 3 {
                    assert!(std::str::from_utf8(&bytes).is_err())
                }
                record.extend(bytes);
            }
        }
        assert_eq!(format!("{:x}", Sha256::digest(hashes)), f["parts_sha256"]);
        assert_eq!(
            serde_json::from_slice::<Value>(&record).unwrap(),
            json!({"text":text,"typing_ms":[[60001,62000],[63000,63000]]})
        );
        retire(d.path(), &dir).unwrap();
        assert!(send(d.path()).is_none());
    }
}
