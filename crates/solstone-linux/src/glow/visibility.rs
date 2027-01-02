// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Keep exclusion evidence outside either scanner's resettable setup.
use super::save;
use std::{fs, io, path::Path, time::SystemTime};

type Ranges = Vec<(i64, Option<i64>)>;

#[cfg(test)]
mod read_counter {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};

    fn map() -> &'static Mutex<HashMap<PathBuf, usize>> {
        static COUNTS: OnceLock<Mutex<HashMap<PathBuf, usize>>> = OnceLock::new();
        COUNTS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub(crate) fn record(path: &Path) {
        let mut counts = map().lock().unwrap_or_else(|p| p.into_inner());
        *counts.entry(path.to_path_buf()).or_default() += 1;
    }

    pub(crate) fn count(scanner: &Path) -> usize {
        let Some(parent) = scanner.parent() else {
            return 0;
        };
        let path = parent.join("glow").join("visibility");
        map()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&path)
            .copied()
            .unwrap_or(0)
    }

    pub(crate) fn reset(scanner: &Path) {
        if let Some(parent) = scanner.parent() {
            let path = parent.join("glow").join("visibility");
            map()
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&path);
        }
    }
}

#[cfg(test)]
pub(crate) fn test_read_count(scanner: &Path) -> usize {
    read_counter::count(scanner)
}

#[cfg(test)]
pub(crate) fn reset_test_read_count(scanner: &Path) {
    read_counter::reset(scanner);
}

fn read(root: &Path) -> io::Result<Ranges> {
    let path = root.join("visibility");
    #[cfg(test)]
    read_counter::record(&path);
    match fs::read(&path) {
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

/// One read of `<parent>/glow/visibility`, reusable across a scan or filter loop.
/// Fail-closed: missing parent, read error, or invalid JSON excludes every timestamp.
#[derive(Clone, Debug)]
pub(crate) struct VisibilitySnapshot {
    ranges: Option<Ranges>,
}

impl VisibilitySnapshot {
    pub(crate) fn load(scanner: &Path) -> Self {
        let Some(parent) = scanner.parent() else {
            return Self { ranges: None };
        };
        let ranges = read(&parent.join("glow")).ok();
        Self { ranges }
    }

    /// `false` when what was saved can't be read, so everything is excluded to be safe.
    pub(crate) fn is_known(&self) -> bool {
        self.ranges.is_some()
    }

    pub(crate) fn is_excluded(&self, ms: i64) -> bool {
        let Some(ranges) = &self.ranges else {
            return true;
        };
        ranges.iter().any(|&(start, end)| {
            ms >= start - start.rem_euclid(1000) && end.is_none_or(|e| ms <= e)
        })
    }
}

#[cfg(test)]
fn excluded(scanner: &Path, ms: i64) -> bool {
    VisibilitySnapshot::load(scanner).is_excluded(ms)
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

#[test]
fn visibility_snapshot_covers_missing_ranges_malformed_unreadable_and_no_parent() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("glow");
    let s = d.path().join("screenshots");

    // Missing file -> empty ranges (not excluded).
    let missing = VisibilitySnapshot::load(&s);
    assert!(!missing.is_excluded(0));
    assert!(!missing.is_excluded(1_700_000_000_000));

    // Closed range with sub-second floor and active open range.
    super::ensure(&root).unwrap();
    transition(&root, true, 4_750).unwrap();
    transition(&root, false, 8_200).unwrap();
    transition(&root, true, 12_500).unwrap();
    let active = VisibilitySnapshot::load(&s);
    assert!(!active.is_excluded(3_999));
    assert!(active.is_excluded(4_000)); // floor(4750, 1000) == 4000
    assert!(active.is_excluded(8_200));
    assert!(!active.is_excluded(8_201));
    assert!(!active.is_excluded(11_999));
    assert!(active.is_excluded(12_000));
    assert!(active.is_excluded(99_999));

    // Malformed JSON -> fail-closed (true).
    fs::write(root.join("visibility"), b"{bad").unwrap();
    assert!(VisibilitySnapshot::load(&s).is_excluded(1_000));

    // Non-NotFound read error (directory at visibility path) -> fail-closed (true).
    fs::remove_file(root.join("visibility")).unwrap();
    fs::create_dir(root.join("visibility")).unwrap();
    assert!(VisibilitySnapshot::load(&s).is_excluded(1_000));

    // Path with no parent -> fail-closed (true).
    assert!(VisibilitySnapshot::load(Path::new("/")).is_excluded(1_000));
}
