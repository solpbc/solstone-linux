// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::tile_view::{b64_decode, b64_encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt::Write;

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Bundle {
    v: u8,
    stars: String,
    garden: String,
    words: Vec<String>,
}

pub(super) struct Scene {
    pub name: &'static str,
    pub commands: String,
    pub words: Vec<String>,
}

fn words_ok(words: &[String]) -> bool {
    let mut unique = HashSet::new();
    words.len() <= 256
        && words.iter().all(|w| {
            (1..=48).contains(&w.encode_utf16().count())
                && w.trim() == w
                && w.to_lowercase() == *w
                && !w.chars().any(char::is_control)
                && unique.insert(w)
        })
}

fn pinned(data: &str, size: usize, pin: &str) -> Option<Vec<u8>> {
    let bytes = b64_decode(data)?;
    (bytes.len() == size
        && b64_encode(&bytes) == data
        && format!("{:x}", Sha256::digest(&bytes)) == pin)
        .then_some(bytes)
}

// Only the two byte-identical packages below are accepted. Both have this
// fixed resource order. No paths, media types or permissions from the page.
impl Bundle {
    pub fn scene(&self, garden: bool) -> Option<Scene> {
        if self.v != 1 || !words_ok(&self.words) {
            return None;
        }
        let a = pinned(
            &self.stars,
            57981,
            "5ae48a7311bd0ed2b7ad4ed96a34d693f980d6043e11a24968618a3715883c0d",
        )?;
        let b = pinned(
            &self.garden,
            77970,
            "702d5a5f7bd6a31a3c2da582d728149e05526330b12937d54718a04f40d6072b",
        )?;
        let (name, raw) = if garden { ("garden", b) } else { ("stars", a) };
        let mut rest = raw.as_slice();
        let header = block(&mut rest)?;
        let mut commands = format!(
            "title {} {} 01711220{:x}\n",
            b64_encode(name.as_bytes()),
            b64_encode(b"glow"),
            Sha256::digest(header)
        );
        for (path, mime) in [
            ("/", "text/html; charset=utf-8"),
            ("/glow.js", "text/javascript; charset=utf-8"),
            ("/icon.png", "image/png"),
            ("/style.css", "text/css; charset=utf-8"),
        ] {
            let data = block(&mut rest)?.get(36..)?;
            writeln!(
                commands,
                "res {} {} 01551220{:x} - {}\nchunk {}",
                b64_encode(path.as_bytes()),
                b64_encode(mime.as_bytes()),
                Sha256::digest(data),
                data.len(),
                b64_encode(data)
            )
            .ok()?;
        }
        if !rest.is_empty() {
            return None;
        }
        commands.push_str("show");
        Some(Scene {
            name,
            commands,
            words: self.words.clone(),
        })
    }
}

fn block<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let mut size = 0usize;
    for shift in [0, 7, 14] {
        let byte = input.split_off_first()?;
        size |= usize::from(byte & 127) << shift;
        if byte & 128 == 0 {
            return input.split_off(..size);
        }
    }
    None
}

#[test]
fn glow_word_rules() {
    assert!(words_ok(&[]));
    assert!(words_ok(&["park".into(), "散歩".into()]));
    for bad in ["park", " sky", "PaRk", "a\nb", &"🌻".repeat(25)] {
        assert!(!words_ok(&["park".into(), bad.into()]));
    }
}
