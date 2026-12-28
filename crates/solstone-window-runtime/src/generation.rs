// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The unprivileged sender shares the ordinary journal and tile launchers'
//! lock and decimal minimum. The system service has its own independent floor.
use super::{invalid, require};
use rustix::fs::OFlags;
use std::fs::{DirBuilder, File, TryLockError};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(super) fn record(generation: u32, deadline: Instant) -> io::Result<()> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".local/state")))
        .ok_or_else(invalid)?;
    require(state.is_absolute())?;
    advance(
        &state.join("solstone-linux/journal-window"),
        generation,
        deadline,
    )
}

fn advance(dir: &Path, generation: u32, deadline: Instant) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let flags = (OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY).bits() as i32;
    let lock = File::options()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(flags)
        .open(dir.join("lock"))?;
    require(lock.metadata()?.is_file())?;
    acquire(&lock, deadline)?;
    let path = dir.join("minimum-generation");
    let previous = match File::options().read(true).custom_flags(flags).open(&path) {
        Ok(file) => {
            require(file.metadata()?.is_file())?;
            let mut line = String::new();
            file.take(20).read_to_string(&mut line)?;
            let digits = line.strip_suffix('\n').ok_or_else(invalid)?;
            require(digits.len() <= 18 && digits.bytes().all(|b| b.is_ascii_digit()))?;
            digits.parse::<u32>().map_err(|_| invalid())?
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
        Err(e) => return Err(e),
    };
    require(previous <= generation)?;
    if previous < generation {
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        writeln!(temp, "{generation}")?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        File::open(dir)?.sync_all()?;
    }
    Ok(())
}

pub(super) fn acquire(lock: &File, deadline: Instant) -> io::Result<()> {
    // Both probes may finish at once. Bound even a lock held by a stalled launcher.
    loop {
        let left = deadline
            .checked_duration_since(Instant::now())
            .ok_or(io::ErrorKind::TimedOut)?;
        match lock.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::WouldBlock) => std::thread::sleep(left.min(Duration::from_millis(5))),
            Err(TryLockError::Error(err)) => return Err(err),
        }
    }
}

#[cfg(all(test, feature = "full-tests"))]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn concurrent_first_probes_share_the_ordinary_floor() {
        let dir = tempfile::tempdir().unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let start = || advance(dir.path(), 4, deadline).unwrap();
        std::thread::scope(|s| {
            s.spawn(start);
            start();
        });
        let path = dir.path().join("minimum-generation");
        assert_eq!(fs::read(&path).unwrap(), b"4\n");
        assert!(advance(dir.path(), 3, deadline).is_err());
        start();
        let lock = File::open(dir.path().join("lock")).unwrap();
        lock.try_lock().unwrap();
        assert_eq!(
            advance(dir.path(), 5, Instant::now() + Duration::from_millis(20))
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
        drop(lock);
        assert_eq!(fs::read(&path).unwrap(), b"4\n");
        for bad in ["4", "4\n1\n", "\n", "+3\n", "-1\n", "garbage\n"] {
            fs::write(&path, bad).unwrap();
            assert!(advance(dir.path(), 6, deadline).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), bad);
        }
    }
}
