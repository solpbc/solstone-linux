// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Transfer the signed window runtime over a dedicated, bounded-lifetime stream.
//! The sender reads the installed tree. The receiver never opens a caller path.
//! Both run unprivileged. The installer remains responsible for update eligibility.

pub mod admission;
pub mod channel;
pub mod display;
mod generation;
pub mod journal;
pub mod setup;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use minisign::PublicKey;
use rustix::fs::{Mode, OFlags, ResolveFlags, openat2};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use solstone_core_installed_payload::{platform_pin, verify_prehashed_signature_with};
use tempfile::TempDir;

const MAX_SIGNATURE: usize = 16384;
const MAX_CATALOGUE: usize = 4194304;
const MAX_PROOF: usize = 6 + MAX_SIGNATURE + MAX_CATALOGUE;
const MAX_RUNTIME: u64 = 384 * 1024 * 1024;
const MAX_FILES: usize = 512;
const LAUNCHER: &str = "bin/solstone-linux-journal";
const RUNTIME: &str = "opt/solstone-webkit/";
const ARCH: &str = std::env::consts::ARCH;
const FLOOR: &str = include_str!("../../../journal-viewer/engine/security-generation");
const EXECUTABLES: &[&str] = &[
    "bin/journal",
    "bin/tile",
    "libexec/webkitgtk-6.0/WebKitWebProcess",
    "libexec/webkitgtk-6.0/WebKitNetworkProcess",
    "libexec/webkitgtk-6.0/WebKitGPUProcess",
];
const REQUIRED: &[&str] = &[
    "runtime.json",
    "tile/libsol_block_primary.so",
    "tile/nsswitch.conf",
    "lib/libwebkitgtk-6.0.so.4",
    "lib/libjavascriptcoregtk-6.0.so.1",
    "lib/webkitgtk-6.0/injected-bundle/libwebkitgtkinjectedbundle.so",
];

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn require(ok: bool) -> io::Result<()> {
    if ok { Ok(()) } else { Err(invalid()) }
}

#[derive(Deserialize)]
struct Catalogue {
    schema_version: u32,
    lane: String,
    components: Components,
}
#[derive(Deserialize)]
struct Components {
    desktop: Desktop,
}
#[derive(Deserialize)]
struct Desktop {
    version: String,
    arches: BTreeMap<String, Variants>,
}
#[derive(Deserialize)]
struct Variants {
    tree: Tree,
}
#[derive(Deserialize)]
struct Tree {
    sha256: String,
    native_target: String,
    archive_inventory: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    kind: String,
    path: String,
    size: u64,
    sha256: Option<String>,
}

struct Inventory {
    version_dir: String,
    wrapper: String,
    files: BTreeMap<String, Entry>,
    setup: Vec<Entry>,
}

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn decimal(bytes: &[u8]) -> io::Result<u32> {
    require(!bytes.is_empty() && bytes[0] != b'0' && bytes.iter().all(u8::is_ascii_digit))?;
    std::str::from_utf8(bytes)
        .map_err(|_| invalid())?
        .parse()
        .map_err(|_| invalid())
}

fn inventory(bytes: &[u8], key: &PublicKey) -> io::Result<Inventory> {
    let split = bytes
        .iter()
        .take(6)
        .position(|&b| b == b'\n')
        .ok_or_else(invalid)?;
    let length = decimal(&bytes[..split])? as usize;
    require(length <= MAX_SIGNATURE)?;
    let (signature, catalogue) = bytes[split + 1..]
        .split_at_checked(length)
        .ok_or_else(invalid)?;
    require(!catalogue.is_empty() && catalogue.len() <= MAX_CATALOGUE)?;
    verify_prehashed_signature_with(
        key,
        catalogue,
        Path::new("platform.json.minisig"),
        signature,
    )
    .map_err(|_| invalid())?;
    let signed: Catalogue = serde_json::from_slice(catalogue)?;
    require(signed.schema_version == 2 && signed.lane == "release")?;
    let mut desktop = signed.components.desktop;
    let version = desktop.version;
    require(
        !version.is_empty()
            && version.len() <= 64
            && version.split('.').count() == 3
            && version
                .split('.')
                .all(|s| s.parse::<u32>().is_ok_and(|n| n.to_string() == s)),
    )?;
    let tree = desktop.arches.remove(ARCH).ok_or_else(invalid)?.tree;
    require(tree.native_target == format!("linux-{ARCH}") && digest(&tree.sha256))?;
    let wrapper = format!("solstone-linux-{version}-linux-{ARCH}");
    let prefix = format!("{wrapper}/");
    let version_dir = format!("{version}-{}", &tree.sha256[..12]);
    let mut setup = Vec::new();
    let mut total = 0u64;
    let mut files = BTreeMap::new();
    let mut names = BTreeSet::new();
    for entry in tree.archive_inventory {
        let Some(name) = entry.path.strip_prefix(&prefix) else {
            continue;
        };
        if name == setup::PACKAGE {
            setup.push(entry);
            continue;
        }
        if name != LAUNCHER && !name.starts_with(RUNTIME) {
            continue;
        }
        require(
            name.len() <= 512
                && name.split('/').all(|s| {
                    !matches!(s, "" | "." | "..")
                        && s.len() <= 255
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-._@".contains(&b))
                }),
        )?;
        require(names.insert(name.to_string()))?;
        if entry.kind == "dir" && name != LAUNCHER {
            continue;
        }
        require(entry.kind == "file" && entry.sha256.as_deref().is_some_and(digest))?;
        total = total.checked_add(entry.size).ok_or_else(invalid)?;
        require(total <= MAX_RUNTIME && files.len() < MAX_FILES)?;
        require(files.insert(name.to_owned(), entry).is_none())?;
    }
    for name in names {
        for (end, _) in name.match_indices('/') {
            require(!files.contains_key(&name[..end]))?;
        }
    }
    require(
        files
            .get(LAUNCHER)
            .is_some_and(|e| e.size > 0 && e.size <= 1024 * 1024),
    )?;
    for name in EXECUTABLES.iter().chain(REQUIRED) {
        require(
            files
                .get(&format!("{RUNTIME}{name}"))
                .is_some_and(|e| e.size > 0),
        )?;
    }
    Ok(Inventory {
        version_dir,
        setup,
        wrapper,
        files,
    })
}

fn regular(root: &File, relative: &str) -> io::Result<File> {
    let file = File::from(openat2(
        root,
        relative,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
    )?);
    require(file.metadata()?.is_file())?;
    Ok(file)
}

/// Use the resolved wrapper containing the running app, even during a switch.
/// Close the write side after sending. No commands share this stream.
fn send(wrapper: &Path, output: &mut impl Write) -> io::Result<u32> {
    admit_launcher(&transmit(
        wrapper,
        output,
        &platform_pin().map_err(|_| invalid())?,
    )?)
}

/// Check the installer proof before treating an ordinary refusal as
/// service-eligible. Transfer and verification recheck the selected version.
pub fn has_proof(wrapper: &Path) -> bool {
    platform_pin().is_ok_and(|key| installed(wrapper, &key).is_ok())
}

fn installed(wrapper: &Path, key: &PublicKey) -> io::Result<(File, Vec<u8>, Inventory)> {
    let dir = wrapper.parent().ok_or_else(invalid)?;
    let version = dir
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(invalid)?;
    let root = File::open(dir.parent().ok_or_else(invalid)?)?;
    let mut proof = Vec::new();
    regular(&root, &format!(".{version}.windows"))?
        .take(MAX_PROOF as u64 + 1)
        .read_to_end(&mut proof)?;
    require(proof.len() <= MAX_PROOF)?;
    let signed = inventory(&proof, key)?;
    require(version == signed.version_dir && wrapper.ends_with(&signed.wrapper))?;
    Ok((root, proof, signed))
}

fn transmit(wrapper: &Path, output: &mut impl Write, key: &PublicKey) -> io::Result<Vec<u8>> {
    let (root, proof, signed) = installed(wrapper, key)?;
    let version = &signed.version_dir;
    output.write_all(&(proof.len() as u32).to_be_bytes())?;
    output.write_all(&proof)?;
    let mut launcher = Vec::new();
    for (name, entry) in &signed.files {
        let path = format!("{version}/{}", entry.path);
        let file = regular(&root, &path)?;
        require(file.metadata()?.len() == entry.size)?;
        if name == LAUNCHER {
            // Bind the account floor to exactly the bytes sent, even during an update.
            copy_checked(&mut &file, &mut launcher, entry)?;
            output.write_all(&launcher)?;
        } else {
            require(io::copy(&mut file.take(entry.size), output)? == entry.size)?;
        }
    }
    output.flush()?;
    Ok(launcher)
}

pub struct Staged {
    directory: TempDir,
    pub version_dir: String,
    pub generation: u32,
}

impl Staged {
    pub fn path(&self) -> &Path {
        self.directory.path()
    }
}

/// The parent must be private to this verifier. Mount the completed tree
/// read-only before handing it to a different account. Drop removes the copy.
pub fn receive(input: &mut impl Read, parent: &Path) -> io::Result<Staged> {
    stage(input, parent, &platform_pin().map_err(|_| invalid())?)
}

fn stage(input: &mut impl Read, parent: &Path, key: &PublicKey) -> io::Result<Staged> {
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let length = u32::from_be_bytes(size) as usize;
    require(length <= MAX_PROOF)?;
    let mut proof = vec![0; length];
    input.read_exact(&mut proof)?;
    let mut signed = inventory(&proof, key)?;
    let launcher = signed.files.remove(LAUNCHER).ok_or_else(invalid)?;
    let mut text = Vec::new();
    copy_checked(input, &mut text, &launcher)?;
    let generation = admit_launcher(&text)?;
    let directory = tempfile::tempdir_in(parent)?;
    let mut buffer = vec![0; 128 * 1024];
    for (name, entry) in signed.files {
        let relative = name.strip_prefix(RUNTIME).ok_or_else(invalid)?;
        let path = directory.path().join(relative);
        let dir = path.parent().ok_or_else(invalid)?;
        fs::create_dir_all(dir)?;
        let mut file = File::create_new(&path)?;
        copy_buffered(input, &mut file, &entry, &mut buffer)?;
        file.sync_data()?;
        file.set_permissions(Permissions::from_mode(if EXECUTABLES.contains(&relative) {
            0o555
        } else {
            0o444
        }))?;
        for ancestor in dir.ancestors().take_while(|p| *p != directory.path()) {
            fs::set_permissions(ancestor, Permissions::from_mode(0o755))?;
        }
    }
    require(input.read(&mut [0])? == 0)?;
    fs::set_permissions(directory.path(), Permissions::from_mode(0o755))?;
    Ok(Staged {
        directory,
        version_dir: signed.version_dir,
        generation,
    })
}

fn admit_launcher(bytes: &[u8]) -> io::Result<u32> {
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let mut markers = text
        .lines()
        .filter(|line| line.starts_with("# solstone-window-service="));
    let field = markers
        .next()
        .and_then(|line| line.strip_prefix("# solstone-window-service=1 generation="))
        .ok_or_else(invalid)?;
    let generation = decimal(field.as_bytes())?;
    require(
        markers.next().is_none()
            && generation >= decimal(FLOOR.trim().as_bytes())?
            && generation <= i32::MAX as u32,
    )?;
    Ok(generation)
}

fn copy_checked(input: &mut impl Read, output: &mut impl Write, entry: &Entry) -> io::Result<()> {
    copy_buffered(input, output, entry, &mut [0; 8192])
}

fn copy_buffered(
    input: &mut impl Read,
    output: &mut impl Write,
    entry: &Entry,
    buf: &mut [u8],
) -> io::Result<()> {
    let mut left = entry.size;
    let mut hash = Sha256::new();
    while left != 0 {
        let len = buf.len().min(left as usize);
        input.read_exact(&mut buf[..len])?;
        hash.update(&buf[..len]);
        output.write_all(&buf[..len])?;
        left -= len as u64;
    }
    require(format!("{:x}", hash.finalize()) == entry.sha256.as_deref().ok_or_else(invalid)?)
}

#[cfg(test)]
mod tests;
