// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Keep exclusion evidence outside either scanner's resettable setup.
use super::save;
use std::{fs, io, path::Path, time::SystemTime};

type Ranges = Vec<(i64, Option<i64>)>;
fn read(root: &Path) -> io::Result<Ranges> {
    match fs::read(root.join("visibility")) {
        Ok(b) => Ok(serde_json::from_slice(&b)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e),
    }
}
pub(super) fn set(root: &Path, visible: bool) -> io::Result<()> {
    let ms = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis() as i64;
    transition(root, visible, ms)
}
fn transition(root: &Path, visible: bool, ms: i64) -> io::Result<()> {
    let mut ranges = read(root)?;
    match (visible, ranges.last_mut()) {
        (true, Some((_, None))) => return Err(io::ErrorKind::AlreadyExists.into()),
        (true, _) => ranges.push((ms, None)),
        (false, Some((start, end @ None))) if ms >= *start => *end = Some(ms),
        (false, Some((_, None))) => return Err(io::ErrorKind::InvalidData.into()),
        (false, _) => return Ok(()),
    }
    save(&root.join("visibility"), &ranges)
}
pub(crate) fn excluded(scanner: &Path, ms: i64) -> bool {
    let Some(parent) = scanner.parent() else {
        return true;
    };
    let Ok(ranges) = read(&parent.join("glow")) else {
        return true;
    };
    ranges
        .iter()
        .any(|&(start, end)| ms >= start - start.rem_euclid(1000) && end.is_none_or(|e| ms <= e))
}

#[test]
fn glow_visibility_survives_new_scanner_and_interruption() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("glow");
    let s = d.path().join("screenshots");
    let f = d.path().join("folders");
    super::ensure(&root).unwrap();
    transition(&root, true, 4100).unwrap();
    assert!(!excluded(&s, 3999));
    assert!(excluded(&s, 4000));
    assert!(excluded(&f, 8301));
    transition(&root, false, 8200).unwrap();
    for dir in [&s, &f] {
        assert!(excluded(dir, 6500));
        assert!(excluded(dir, 8200));
        assert!(!excluded(dir, 8201));
    }
    fs::write(root.join("visibility"), b"{").unwrap();
    assert!(excluded(&f, 9300));
}
