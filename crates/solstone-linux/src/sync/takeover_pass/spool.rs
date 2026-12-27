// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The old writer owns a root lock. Keep that lock for local work only.
//! A directory name can be reused, including during a repeated clock hour.

use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, unlinkat};
use sha2::{Digest, Sha256};
use solstone_terminal::legacy::{Guard, LegacySegment};
use tokio_util::bytes::Bytes;

use crate::private_file::{
    FileStamp, PrivateFileError, open_directory_at, open_regular_readonly_at,
};
use crate::upload::{MAX_MULTIPART_PART_BYTES, MAX_SEGMENT_REQUEST_BODY_BYTES};

type Identity = (u64, u64);

fn identity(meta: &fs::Metadata) -> Identity {
    (meta.dev(), meta.ino())
}

pub(super) struct Spool<'a> {
    root: &'a Path,
    // Keep the inode allocated without holding its advisory lock.
    lock: File,
    root_id: Identity,
}

impl<'a> Spool<'a> {
    pub fn new(root: &'a Path, guard: &Guard) -> Option<Self> {
        let lock = crate::private_file::open_regular_readonly(guard.lock()?.path()).ok()?;
        if identity(&lock.metadata().ok()?) != identity(&guard.lock()?.file().metadata().ok()?) {
            return None;
        }
        let root_id = identity(&root.symlink_metadata().ok()?);
        Some(Self {
            root,
            lock,
            root_id,
        })
    }

    pub fn reopen(&self) -> Option<Guard> {
        let root = self.root.symlink_metadata().ok()?;
        if !root.is_dir() || identity(&root) != self.root_id {
            return None;
        }
        let expected = identity(&self.lock.metadata().ok()?);
        let path = self
            .root
            .join(solstone_terminal::instance_lock::LOCK_FILENAME);
        if identity(&path.symlink_metadata().ok()?) != expected {
            return None;
        }
        let guard = Guard::reopen(self.root)?;
        let lock = guard.lock()?;
        (identity(&lock.file().metadata().ok()?) == expected
            && identity(&lock.path().symlink_metadata().ok()?) == expected)
            .then_some(guard)
    }
}

pub(super) struct Pending {
    pub segment: LegacySegment,
    stamp: Stamp,
}

#[derive(PartialEq, Eq)]
struct Stamp {
    parents: [Identity; 3],
    oversized: bool,
    dir: FileStamp,
    files: Vec<FileStamp>,
    zone: Option<FileStamp>,
}

struct OpenSegment {
    parents: [Identity; 3],
    stream: File,
    dir: File,
    zone: String,
}

impl OpenSegment {
    fn open(guard: &Guard, segment: &LegacySegment) -> Option<Self> {
        let root = open_directory_at(rustix::fs::CWD, guard.root()).ok()?;
        let captures = open_directory_at(root, Path::new("captures")).ok()?;
        let day = open_directory_at(&captures, Path::new(&segment.day)).ok()?;
        let stream = open_directory_at(&day, Path::new(segment.dir.parent()?.file_name()?)).ok()?;
        let dir = open_directory_at(&stream, Path::new(&segment.segment)).ok()?;
        let zone = format!("{}.zone.json", segment.segment);
        let parents = [
            identity(&captures.metadata().ok()?),
            identity(&day.metadata().ok()?),
            identity(&stream.metadata().ok()?),
        ];
        Some(Self {
            parents,
            stream,
            dir,
            zone,
        })
    }

    fn stamp(&self, segment: &LegacySegment) -> Option<Stamp> {
        let dir = FileStamp::from_metadata(&self.dir.metadata().ok()?);
        let mut names = Vec::new();
        for entry in rustix::fs::Dir::read_from(&self.dir).ok()? {
            let entry = entry.ok()?;
            let name = entry.file_name().to_str().ok()?;
            if !matches!(name, "." | "..") {
                names.push(name.to_owned());
            }
        }
        names.sort();
        if names != segment.files || names.is_empty() {
            return None;
        }
        let mut files = Vec::new();
        let mut total = 0_u64;
        let mut oversized = false;
        for name in names {
            let file = open_regular_readonly_at(&self.dir, Path::new(&name)).ok()?;
            let meta = file.metadata().ok()?;
            total = total.saturating_add(meta.len());
            oversized |=
                meta.len() > MAX_MULTIPART_PART_BYTES || total > MAX_SEGMENT_REQUEST_BODY_BYTES;
            files.push(FileStamp::from_metadata(&meta));
        }
        let zone = match open_regular_readonly_at(&self.stream, Path::new(&self.zone)) {
            Ok(file) => Some(FileStamp::from_metadata(&file.metadata().ok()?)),
            Err(PrivateFileError::Io {
                kind: io::ErrorKind::NotFound,
                ..
            }) => None,
            Err(_) => return None,
        };
        Some(Stamp {
            parents: self.parents,
            oversized,
            dir,
            files,
            zone,
        })
    }
}

pub(super) struct Payload {
    pub files: Vec<(PathBuf, Bytes)>,
    pub proof: Vec<(String, u64, String)>,
}

impl Pending {
    pub fn new(guard: &Guard, segment: LegacySegment) -> Option<Self> {
        let stamp = OpenSegment::open(guard, &segment)?.stamp(&segment)?;
        Some(Self { segment, stamp })
    }

    pub fn oversized(&self) -> bool {
        self.stamp.oversized
    }

    fn checked(&self, guard: &Guard) -> Option<OpenSegment> {
        let open = OpenSegment::open(guard, &self.segment)?;
        (open.stamp(&self.segment)? == self.stamp).then_some(open)
    }

    // Only one due segment is in memory. Never reopen spool paths on retry.
    pub fn prepare(&self, spool: &Spool<'_>) -> Option<Payload> {
        let guard = spool.reopen()?;
        let open = self.checked(&guard)?;
        let mut remaining = MAX_SEGMENT_REQUEST_BODY_BYTES;
        let mut files = Vec::new();
        let mut proof = Vec::new();
        for name in &self.segment.files {
            let file = open_regular_readonly_at(&open.dir, Path::new(name)).ok()?;
            let limit = remaining.min(MAX_MULTIPART_PART_BYTES);
            if file.metadata().ok()?.len() > limit {
                return None;
            }
            let mut bytes = Vec::new();
            let len = file.take(limit + 1).read_to_end(&mut bytes).ok()? as u64;
            if len > limit {
                return None;
            }
            remaining -= len;
            proof.push((name.clone(), len, format!("{:x}", Sha256::digest(&bytes))));
            files.push((self.segment.dir.join(name), Bytes::from(bytes)));
        }
        self.checked(&guard)?;
        Some(Payload { files, proof })
    }

    pub fn remove(&self, guard: &Guard, payload: &Payload) -> Option<()> {
        let open = self.checked(guard)?;
        for (name, len, sha) in &payload.proof {
            let file = open_regular_readonly_at(&open.dir, Path::new(name)).ok()?;
            let mut digest = Sha256::new();
            if io::copy(&mut file.take(len + 1), &mut digest).ok()? != *len
                || format!("{:x}", digest.finalize()) != *sha
            {
                return None;
            }
        }
        let open = self.checked(guard)?;
        for name in &self.segment.files {
            unlinkat(&open.dir, name.as_str(), AtFlags::empty()).ok()?;
        }
        unlinkat(
            &open.stream,
            self.segment.segment.as_str(),
            AtFlags::REMOVEDIR,
        )
        .ok()?;
        if self.stamp.zone.is_some() {
            unlinkat(&open.stream, open.zone.as_str(), AtFlags::empty()).ok()?;
        }
        Some(())
    }
}
