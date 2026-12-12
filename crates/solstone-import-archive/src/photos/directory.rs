// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Enumerate only the granted product. Retain relative names and stamps,
//! opening at most one chain of directories and one file at a time.
use super::*;
use std::{fs::File, io::Read, path::Path};
use transport::{Error, progress, ready};
use worker::{review, stamp};

fn changed<T>(_: T) -> ScanError {
    ScanError::Changed
}

#[cfg(unix)]
mod platform {
    use super::*;
    use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, open, openat, statat};

    pub struct Folder(File);
    impl Folder {
        pub fn root(path: &Path) -> Result<Self, ScanError> {
            let dir = open(
                path,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(changed)?;
            let root = Self(dir.into());
            root.local()?;
            Ok(root)
        }
        fn local(&self) -> Result<(), ScanError> {
            #[cfg(target_os = "macos")]
            {
                use std::os::macos::fs::MetadataExt;
                if self.0.metadata().map_err(changed)?.st_flags() & 0x4000_0000 != 0 {
                    return Err(ScanError::Unreadable);
                }
            }
            Ok(())
        }
        pub fn visit(
            &self,
            mut visitor: impl FnMut(&str) -> Result<(), ScanError>,
        ) -> Result<(), ScanError> {
            for entry in Dir::read_from(&self.0).map_err(changed)? {
                let entry = entry.map_err(changed)?;
                let name = entry.file_name().to_str().map_err(changed)?;
                if !matches!(name, "." | "..") {
                    visitor(name)?;
                }
            }
            Ok(())
        }
        pub fn directory(&self, name: &str) -> Result<bool, ScanError> {
            let st = statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW).map_err(changed)?;
            #[cfg(target_os = "macos")]
            if st.st_flags & 0x4000_0000 != 0 {
                return Err(ScanError::Unreadable);
            }
            match FileType::from_raw_mode(st.st_mode) {
                FileType::Directory => Ok(true),
                FileType::RegularFile => Ok(false),
                _ => Err(ScanError::UnsafePath),
            }
        }
        fn open(&self, name: &str, flags: OFlags) -> Result<File, ScanError> {
            let fd = openat(
                &self.0,
                name,
                flags | OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(changed)?;
            Ok(fd.into())
        }
        pub fn child(&self, name: &str) -> Result<Self, ScanError> {
            let sub = Self(self.open(name, OFlags::DIRECTORY)?);
            sub.local()?;
            Ok(sub)
        }
        pub fn file(&self, name: &str) -> Result<File, ScanError> {
            self.open(name, OFlags::empty())
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        fs::{self, OpenOptions},
        os::windows::fs::{MetadataExt, OpenOptionsExt},
        path::PathBuf,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_NO_RECALL,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };

    fn local(m: &fs::Metadata) -> Result<bool, ScanError> {
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || solstone_folder_sync::files::is_placeholder(m)
        {
            return Err(ScanError::UnsafePath);
        }
        Ok(m.is_dir())
    }

    fn open(path: &Path, dir: bool) -> Result<File, ScanError> {
        if local(&fs::symlink_metadata(path).map_err(changed)?)? != dir {
            return Err(ScanError::Changed);
        }
        let mut flags = FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL;
        if dir {
            flags |= FILE_FLAG_BACKUP_SEMANTICS
        }
        let f = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(flags)
            .open(path)
            .map_err(changed)?;
        if local(&f.metadata().map_err(changed)?)? != dir {
            return Err(ScanError::Changed);
        }
        Ok(f)
    }

    pub struct Folder {
        path: PathBuf,
        _guard: File,
    }
    impl Folder {
        pub fn root(path: &Path) -> Result<Self, ScanError> {
            Ok(Self {
                path: path.into(),
                _guard: open(path, true)?,
            })
        }
        pub fn visit(
            &self,
            mut visitor: impl FnMut(&str) -> Result<(), ScanError>,
        ) -> Result<(), ScanError> {
            for e in fs::read_dir(&self.path).map_err(changed)? {
                visitor(
                    e.map_err(changed)?
                        .file_name()
                        .to_str()
                        .ok_or(ScanError::UnsafePath)?,
                )?;
            }
            Ok(())
        }
        pub fn directory(&self, name: &str) -> Result<bool, ScanError> {
            local(&fs::symlink_metadata(self.path.join(name)).map_err(changed)?)
        }
        pub fn child(&self, name: &str) -> Result<Self, ScanError> {
            Self::root(&self.path.join(name))
        }
        pub fn file(&self, name: &str) -> Result<File, ScanError> {
            open(&self.path.join(name), false)
        }
    }
}

use platform::Folder;

struct Listing<'a> {
    host: &'a dyn Host,
    budget: usize,
    entries: usize,
    digest: Sha256,
    product: bool,
}

fn checked(f: &File) -> Result<Vec<u8>, ScanError> {
    stamp(&f.metadata().map_err(changed)?).map_err(changed)
}
fn read(f: &File, expected: &[u8], limit: u64, host: &dyn Host) -> Result<Vec<u8>, ScanError> {
    if checked(f)? != expected {
        return Err(ScanError::Changed);
    }
    let mut bytes = Vec::new();
    let mut reader = f.take(limit + 1);
    let mut buf = [0; 65536];
    loop {
        if host.cancelled() {
            return Err(ScanError::Cancelled);
        }
        let n = reader.read(&mut buf).map_err(changed)?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    if bytes.len() as u64 > limit || checked(f)? != expected {
        return Err(ScanError::Changed);
    }
    Ok(bytes)
}

type Location = (String, Vec<u8>);
impl Listing<'_> {
    fn visit(
        &mut self,
        folder: &Folder,
        prefix: &str,
        in_product: bool,
        scan: &mut Option<Scan<Location>>,
    ) -> Result<(), ScanError> {
        let mut names = Vec::new();
        folder.visit(|name| {
            if self.host.cancelled() {
                return Err(ScanError::Cancelled);
            }
            self.entries += 1;
            if self.entries > MAX_ENTRIES {
                return Err(ScanError::Limit);
            }
            self.budget = self
                .budget
                .checked_sub(128 + name.len() + prefix.len())
                .ok_or(ScanError::Limit)?;
            names.push(name.to_owned());
            Ok(())
        })?;
        names.sort();
        for name in names {
            if self.host.cancelled() {
                return Err(ScanError::Cancelled);
            }
            let product = in_product || crate::listing::is_photos_root(&name);
            if !product && !(prefix.is_empty() && name == "Takeout") {
                continue;
            }
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            relative(&path)?;
            if folder.directory(&name)? {
                self.product |= product;
                self.visit(&folder.child(&name)?, &path, product, scan)?;
            } else if in_product {
                let f = folder.file(&name)?;
                let id = checked(&f)?;
                self.digest.update(path.as_bytes());
                self.digest.update([0]);
                self.digest.update(&id);
                if let Some(scan) = scan {
                    let size = f.metadata().map_err(changed)?.len();
                    scan.member(&path, size, (path.clone(), id.clone()), |limit| {
                        read(&f, &id, limit, self.host)
                    })?;
                }
            }
        }
        Ok(())
    }
}

fn reopen(
    folder: &Folder,
    path: &str,
    expected: &[u8],
    host: &dyn Host,
) -> Result<Vec<u8>, ScanError> {
    if let Some((name, rest)) = path.split_once('/') {
        return reopen(&folder.child(name)?, rest, expected, host);
    }
    read(&folder.file(path)?, expected, MAX_STILL, host)
}

pub fn run_directory(root: &Path, host: &dyn Host) -> Result<(), Error> {
    let resume = ready(host)?;
    let cancel = || host.cancelled();
    progress(
        host,
        serde_json::json!({"kind":"scanning","stage":"reading_local","input_kind":"folder"}),
    )?;
    let folder = Folder::root(root)?;
    let product = root
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| crate::listing::is_photos_root(n));
    let visit = |scan: &mut Option<Scan<Location>>| -> Result<[u8; 32], Error> {
        let mut listing = Listing {
            host,
            budget: MAX_INDEX / 2,
            entries: 0,
            digest: Sha256::new(),
            product: product.is_some(),
        };
        listing.visit(&folder, product.unwrap_or(""), product.is_some(), scan)?;
        if !listing.product {
            return Err(Error::Unsupported);
        }
        Ok(listing.digest.finalize().into())
    };
    let mut scan = Some(Scan::default());
    let identity = visit(&mut scan)?;
    let inventory = scan.unwrap().seal(&cancel)?;
    let verify = || {
        if visit(&mut None)? == identity {
            Ok(())
        } else {
            Err(Error::Changed)
        }
    };
    let (mut tx, pending) = review(&inventory, identity, host, &resume, verify)?;
    tx.deliver(pending, |i| {
        Ok(inventory.preview(
            inventory.fingerprint(),
            i,
            |(path, id)| {
                let path = if product.is_some() {
                    path.split_once('/').ok_or(ScanError::UnsafePath)?.1
                } else {
                    path
                };
                reopen(&folder, path, id, host)
            },
            &cancel,
        )?)
    })
}
