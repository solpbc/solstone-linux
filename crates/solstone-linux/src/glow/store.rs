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
}
pub(super) struct Draft {
    dir: PathBuf,
    state: Snapshot,
    stream: Option<File>,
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

fn wav(samples: &[u8]) -> Vec<u8> {
    let n = samples.len() as u32;
    let mut out = Vec::with_capacity(44 + samples.len());
    out.extend(b"RIFF");
    out.extend((36 + n).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(16000u32.to_le_bytes());
    out.extend(32000u32.to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(n.to_le_bytes());
    out.extend(samples);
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
        };
        fs::create_dir(&dir)?;
        sync(root)?;
        save(&dir.join("snapshot"), &state)?;
        Ok(Self {
            dir,
            state,
            stream: None,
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

    pub(super) fn samples(&mut self, elapsed: std::time::Duration, pcm: &[i16]) -> io::Result<()> {
        let ms = elapsed.as_millis() as u64;
        let end_sample = (elapsed.as_micros() * 16 / 1000) as u64;
        if self.state.typing || pcm.is_empty() {
            return Ok(());
        }
        let s = &mut self.state;
        if self.stream.is_none() {
            let at = ms
                .saturating_sub((pcm.len() as u64).div_ceil(16))
                .max(s.duration_ms);
            let f = File::options()
                .create_new(true)
                .write(true)
                .open(self.dir.join(format!("mic-{}", s.voice.len())))?;
            s.voice.push([at, 0]);
            self.stream = Some(f);
        }
        let [start, count] = s.voice.last_mut().unwrap();
        let allowed = end_sample
            .saturating_sub(*start * 16)
            .saturating_sub(*count);
        let n = pcm.len().min(allowed as usize);
        let bytes: Vec<u8> = pcm[..n].iter().flat_map(|x| x.to_le_bytes()).collect();
        let f = self.stream.as_mut().unwrap();
        f.write_all(&bytes)?;
        f.sync_data()?;
        *count += n as u64;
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
                    data: b64_encode(&wav(&bytes)),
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
            duration_ms: s.duration_ms,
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
                assert_eq!(bytes.len(), 44 + [1920000, 30, 32000][i]);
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
