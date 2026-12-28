// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{
    Error, ReleaseArch, Result,
    authority_vocabulary::{
        LEGACY_COMMANDS, LEGACY_ENVIRONMENT, LEGACY_OPTIONS, LEGACY_ORIGINS, PYTHON_SETUP,
    },
    digest,
    elf64::{Elf64Linkage, parse_elf64},
};
use flate2::read::GzDecoder;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs::{self, File},
    io::{Cursor, Read},
    os::unix::fs::MetadataExt,
    path::{Component, Path},
};
use tar::{Archive, EntryType};
use xz2::read::XzDecoder;

const MAX_MEMBER_BYTES: u64 = 256 * 1024 * 1024;
const INSTALL_NOTES: &[u8] = include_bytes!("../../../packaging/INSTALL-NOTES");
const RUST_DEPENDENCY_NOTICES: &[u8] = include_bytes!("../../../RUST_DEPENDENCY_NOTICES.txt");
const MARK_FONT_LICENSE: &[u8] =
    include_bytes!("../../solstone-linux-window/assets/Comfortaa-OFL.txt");
const DESKTOP_ENTRY: &[u8] =
    include_bytes!("../../../packaging/org.solpbc.solstone.Window.desktop");
const DEB_COPYRIGHT_HEADER: &str = concat!(
    "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\n",
    "Upstream-Name: solstone-linux\n",
    "Source: https://github.com/solpbc/solstone-linux\n",
    "Copyright: 2026 sol pbc\n",
    "License: AGPL-3.0-only\n",
);

/// The deb's `copyright`: the app's licence, the mark font's licence and the
/// dependency notices. Minimized images keep this one file of
/// `/usr/share/doc` and drop the rest, so every licence the package carries
/// must be in it. Line endings are normalized the way cargo-deb copies the file.
pub fn deb_copyright() -> Vec<u8> {
    let mut text = String::from(DEB_COPYRIGHT_HEADER);
    for (index, part) in [
        include_str!("../../../LICENSE"),
        include_str!("../../solstone-linux-window/assets/Comfortaa-OFL.txt"),
        include_str!("../../../RUST_DEPENDENCY_NOTICES.txt"),
    ]
    .into_iter()
    .enumerate()
    {
        if index > 0 {
            text.push('\n');
        }
        for line in part.lines() {
            text.push_str(line);
            text.push('\n');
        }
    }
    text.into_bytes()
}
const PACKAGE_NOTE_PHRASES: &[&str] = &["observer key", "pipx"];

// Derived with:
// cargo build --locked --release -p solstone-linux
// SOLSTONE_ELF_DERIVE=<workspace>/target/release/solstone-linux \
//   cargo test --locked -p rust-release-manifest elf64::tests::derive_requested_release_binary -- --nocapture
// Source commit: eacc273a1e97b8ad365feec745c082dae7f86607.
// The machine and interpreter are the candidate architecture's own
// (ReleaseArch::elf_machine and ReleaseArch::interpreter).
const EXPECTED_ELF_TYPE: u16 = 3;
const EXPECTED_NEEDED: [&str; 8] = [
    "libgstreamer-1.0.so.0",
    "libgobject-2.0.so.0",
    "libglib-2.0.so.0",
    "libgio-2.0.so.0",
    "libpulse.so.0",
    "libgcc_s.so.1",
    "libm.so.6",
    "libc.so.6",
];
// Closed GTK4/Pango/gdk-pixbuf/Cairo/GLib and Rust/C runtime surface, plus the
// architecture's own dynamic loader. The optimized candidate's actual imports are
// checked against this set; no other native library is admitted just because GTK4
// is present. Pango is here because the window calls it directly (the mark card's
// heading weight), and gdk-pixbuf because the window converts a screenshot the
// journal can't keep (`--convert-screenshot`); the deb and rpm GTK4 dependency
// already requires both. PulseAudio is here because the window's glow sessions
// list microphones and record through it directly (`audio/pulse.rs`
// `glow_devices` and `glow_input`); the daemon already links it, so the deb and
// rpm runtime dependencies and every proof image already carry libpulse.
const WINDOW_ALLOWED_NEEDED: [&str; 11] = [
    "libgtk-4.so.1",
    "libpango-1.0.so.0",
    "libgdk_pixbuf-2.0.so.0",
    "libpulse.so.0",
    "libcairo.so.2",
    "libgio-2.0.so.0",
    "libgobject-2.0.so.0",
    "libglib-2.0.so.0",
    "libgcc_s.so.1",
    "libm.so.6",
    "libc.so.6",
];

// glibc's aarch64 toolchain also records the dynamic loader as the daemon's
// last DT_NEEDED entry (measured on the native aarch64 candidate of 6a6f615,
// 2026-10-21); the x86_64 daemon carries no such entry.
fn expected_daemon_needed(arch: ReleaseArch) -> Vec<String> {
    let mut needed = EXPECTED_NEEDED.map(str::to_owned).to_vec();
    if arch == ReleaseArch::Aarch64 {
        needed.push(arch.interpreter_soname().to_owned());
    }
    needed
}

fn window_needed_allowed(arch: ReleaseArch, library: &str) -> bool {
    WINDOW_ALLOWED_NEEDED.contains(&library) || library == arch.interpreter_soname()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PayloadRole {
    Executable,
    WindowExecutable,
    DesktopEntry,
    License,
    MarkFontLicense,
    InstallNotes,
    DependencyNotices,
    Icon,
    ActivityHelper,
    JournalRuntime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PayloadAuthority {
    pub(crate) source: &'static str,
    pub(crate) installed: &'static str,
    pub(crate) mode: u32,
    pub(crate) role: PayloadRole,
}

macro_rules! runtime {
    ($path:literal, $mode:literal) => {
        PayloadAuthority {
            source: concat!("packaging/journal-root/", $path),
            installed: concat!("/", $path),
            mode: $mode,
            role: PayloadRole::JournalRuntime,
        }
    };
}

pub(crate) fn journal_archive_path(authority: PayloadAuthority) -> String {
    authority
        .installed
        .trim_start_matches("/usr/")
        .trim_start_matches('/')
        .to_owned()
}

pub(crate) const PAYLOAD_AUTHORITY: [PayloadAuthority; 111] = [
    PayloadAuthority {
        source: "target/release/solstone-linux",
        installed: "/usr/bin/solstone-linux",
        mode: 0o755,
        role: PayloadRole::Executable,
    },
    PayloadAuthority {
        source: "target/release/solstone-linux-window",
        installed: "/usr/bin/solstone-linux-window",
        mode: 0o755,
        role: PayloadRole::WindowExecutable,
    },
    PayloadAuthority {
        source: "packaging/org.solpbc.solstone.Window.desktop",
        installed: "/usr/share/applications/org.solpbc.solstone.Window.desktop",
        mode: 0o644,
        role: PayloadRole::DesktopEntry,
    },
    PayloadAuthority {
        source: "LICENSE",
        installed: "/usr/share/doc/solstone-linux/LICENSE",
        mode: 0o644,
        role: PayloadRole::License,
    },
    PayloadAuthority {
        source: "crates/solstone-linux-window/assets/Comfortaa-OFL.txt",
        installed: "/usr/share/doc/solstone-linux/Comfortaa-OFL.txt",
        mode: 0o644,
        role: PayloadRole::MarkFontLicense,
    },
    PayloadAuthority {
        source: "packaging/INSTALL-NOTES",
        installed: "/usr/share/doc/solstone-linux/INSTALL-NOTES",
        mode: 0o644,
        role: PayloadRole::InstallNotes,
    },
    PayloadAuthority {
        source: "RUST_DEPENDENCY_NOTICES.txt",
        installed: "/usr/share/doc/solstone-linux/RUST_DEPENDENCY_NOTICES.txt",
        mode: 0o644,
        role: PayloadRole::DependencyNotices,
    },
    icon(
        "contrib/icons/hicolor/16x16/apps/solstone-observer.png",
        "/usr/share/icons/hicolor/16x16/apps/solstone-observer.png",
    ),
    icon(
        "contrib/icons/hicolor/24x24/apps/solstone-observer.png",
        "/usr/share/icons/hicolor/24x24/apps/solstone-observer.png",
    ),
    icon(
        "contrib/icons/hicolor/32x32/apps/solstone-observer.png",
        "/usr/share/icons/hicolor/32x32/apps/solstone-observer.png",
    ),
    icon(
        "contrib/icons/hicolor/48x48/apps/solstone-observer.png",
        "/usr/share/icons/hicolor/48x48/apps/solstone-observer.png",
    ),
    icon(
        "contrib/icons/hicolor/64x64/apps/solstone-observer.png",
        "/usr/share/icons/hicolor/64x64/apps/solstone-observer.png",
    ),
    icon(
        "contrib/icons/hicolor/128x128/apps/solstone-observer.png",
        "/usr/share/icons/hicolor/128x128/apps/solstone-observer.png",
    ),
    icon(
        "contrib/icons/hicolor/256x256/apps/solstone-observer.png",
        "/usr/share/icons/hicolor/256x256/apps/solstone-observer.png",
    ),
    icon(
        "contrib/icons/hicolor/512x512/apps/solstone-observer.png",
        "/usr/share/icons/hicolor/512x512/apps/solstone-observer.png",
    ),
    icon(
        "contrib/icons/hicolor/scalable/apps/solstone-observer.svg",
        "/usr/share/icons/hicolor/scalable/apps/solstone-observer.svg",
    ),
    icon(
        "contrib/icons/hicolor/scalable/status/solstone-error.svg",
        "/usr/share/icons/hicolor/scalable/status/solstone-error.svg",
    ),
    icon(
        "contrib/icons/hicolor/scalable/status/solstone-paused.svg",
        "/usr/share/icons/hicolor/scalable/status/solstone-paused.svg",
    ),
    icon(
        "contrib/icons/hicolor/scalable/status/solstone-recording.svg",
        "/usr/share/icons/hicolor/scalable/status/solstone-recording.svg",
    ),
    icon(
        "contrib/icons/hicolor/scalable/status/solstone-syncing.svg",
        "/usr/share/icons/hicolor/scalable/status/solstone-syncing.svg",
    ),
    icon(
        "contrib/icons/hicolor/scalable/status/solstone-attention.svg",
        "/usr/share/icons/hicolor/scalable/status/solstone-attention.svg",
    ),
    icon(
        "contrib/icons/hicolor/scalable/status/solstone-offline.svg",
        "/usr/share/icons/hicolor/scalable/status/solstone-offline.svg",
    ),
    activity_helper(
        "packaging/activity-helpers/solstone-activity@solpbc.org/metadata.json",
        "/usr/share/solstone-linux/activity-helpers/solstone-activity@solpbc.org/metadata.json",
    ),
    activity_helper(
        "packaging/activity-helpers/solstone-activity@solpbc.org/extension.js",
        "/usr/share/solstone-linux/activity-helpers/solstone-activity@solpbc.org/extension.js",
    ),
    activity_helper(
        "packaging/activity-helpers/solstone-activity-kwin/metadata.json",
        "/usr/share/solstone-linux/activity-helpers/solstone-activity-kwin/metadata.json",
    ),
    activity_helper(
        "packaging/activity-helpers/solstone-activity-kwin/contents/code/main.js",
        "/usr/share/solstone-linux/activity-helpers/solstone-activity-kwin/contents/code/main.js",
    ),
    runtime!(
        "usr/share/solstone-linux/apparmor/solstone-linux-journal",
        0o644
    ),
    runtime!(
        "usr/share/solstone-linux/apparmor/solstone-linux-tile",
        0o644
    ),
    runtime!("usr/share/solstone-linux/window-service.deb", 0o644),
    runtime!("opt/solstone-webkit/bin/journal", 0o755),
    runtime!("opt/solstone-webkit/bin/tile", 0o755),
    runtime!(
        "opt/solstone-webkit/fallback/libatomic.so.1/libatomic.so.1",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/fallback/libenchant-2.so.2/libenchant-2.so.2",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/fallback/libjpeg.so.8/libjpeg.so.8",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/fallback/libmanette-0.2.so.0/libmanette-0.2.so.0",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/fallback/libxml2.so.2/libxml2.so.2",
        0o644
    ),
    runtime!("opt/solstone-webkit/lib/libicudata.so.70", 0o644),
    runtime!("opt/solstone-webkit/lib/libicui18n.so.70", 0o644),
    runtime!("opt/solstone-webkit/lib/libicuuc.so.70", 0o644),
    runtime!(
        "opt/solstone-webkit/lib/libjavascriptcoregtk-6.0.so.1",
        0o644
    ),
    runtime!("opt/solstone-webkit/lib/libwebkitgtk-6.0.so.4", 0o644),
    runtime!(
        "opt/solstone-webkit/lib/webkitgtk-6.0/injected-bundle/libwebkitgtkinjectedbundle.so",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/libexec/webkitgtk-6.0/WebKitGPUProcess",
        0o755
    ),
    runtime!(
        "opt/solstone-webkit/libexec/webkitgtk-6.0/WebKitNetworkProcess",
        0o755
    ),
    runtime!(
        "opt/solstone-webkit/libexec/webkitgtk-6.0/WebKitWebProcess",
        0o755
    ),
    runtime!("opt/solstone-webkit/licenses/libatomic1.copyright", 0o644),
    runtime!(
        "opt/solstone-webkit/licenses/libenchant-2-2.copyright",
        0o644
    ),
    runtime!("opt/solstone-webkit/licenses/libicu70.copyright", 0o644),
    runtime!(
        "opt/solstone-webkit/licenses/libjpeg-turbo8.copyright",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/licenses/libmanette-0.2-0.copyright",
        0o644
    ),
    runtime!("opt/solstone-webkit/licenses/libxml2.copyright", 0o644),
    runtime!("opt/solstone-webkit/licenses/sources", 0o644),
    runtime!("opt/solstone-webkit/licenses/sources-carried", 0o644),
    runtime!("opt/solstone-webkit/licenses/webkit-notices.tar.gz", 0o644),
    runtime!("opt/solstone-webkit/runtime.json", 0o644),
    runtime!(
        "opt/solstone-webkit/share/locale/ar/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/as/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/bg/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/ca/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/cs/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/da/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/de/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/el/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/en_CA/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/en_GB/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/eo/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/es/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/et/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/eu/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/fi/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/fr/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/gl/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/gu/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/he/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/hi/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/hr/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/hu/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/id/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/it/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/ja/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/ka/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/kk/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/kn/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/ko/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/lt/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/lv/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/ml/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/mr/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/nb/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/nl/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/or/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/pa/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/pl/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/pt/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/pt_BR/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/ro/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/ru/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/sl/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/sr/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/sr@latin/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/sv/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/ta/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/te/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/tr/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/uk/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/vi/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!(
        "opt/solstone-webkit/share/locale/zh_CN/LC_MESSAGES/WebKitGTK-6.0.mo",
        0o644
    ),
    runtime!("opt/solstone-webkit/tile/libsol_block_primary.so", 0o644),
    runtime!("opt/solstone-webkit/tile/nsswitch.conf", 0o644),
    runtime!("usr/bin/solstone-linux-journal", 0o755),
    runtime!("usr/bin/solstone-linux-tile", 0o755),
];

const fn activity_helper(source: &'static str, installed: &'static str) -> PayloadAuthority {
    PayloadAuthority {
        source,
        installed,
        mode: 0o644,
        role: PayloadRole::ActivityHelper,
    }
}

pub(crate) fn activity_helper_archive_path(source: &str) -> String {
    let rest = source
        .strip_prefix("packaging/activity-helpers/")
        .unwrap_or(source);
    format!("share/solstone-linux/activity-helpers/{rest}")
}

const fn icon(source: &'static str, installed: &'static str) -> PayloadAuthority {
    PayloadAuthority {
        source,
        installed,
        mode: 0o644,
        role: PayloadRole::Icon,
    }
}

#[derive(Clone, Debug)]
struct Member {
    path: String,
    mode: u32,
    bytes: Vec<u8>,
}

#[derive(Clone, Copy)]
enum Format {
    Tar,
    Deb,
    Rpm,
}

impl Format {
    fn name(self) -> &'static str {
        match self {
            Self::Tar => "tar",
            Self::Deb => "deb",
            Self::Rpm => "rpm",
        }
    }
}

fn audit_error(artifact: &Path, class: &str, token: &str, member: &str) -> Error {
    let artifact = artifact
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("<non-utf8>");
    let escape = |value: &str| {
        value
            .chars()
            .flat_map(char::escape_default)
            .collect::<String>()
    };
    Error::new(format!(
        "package audit: artifact={} class={} token={} member={} tool=rust-release-manifest",
        escape(artifact),
        escape(class),
        escape(token),
        escape(member)
    ))
}

fn regular_artifact(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| audit_error(path, "UnreadableArtifact", "metadata", "artifact"))?;
    if !metadata.file_type().is_file() || metadata.nlink() != 1 {
        return Err(audit_error(
            path,
            "InvalidArtifact",
            "regular-file-required",
            "artifact",
        ));
    }
    Ok(())
}

fn normalized_path(path: &Path) -> Option<String> {
    if path.is_absolute() {
        return None;
    }
    let mut normalized = String::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(value) => {
                if !normalized.is_empty() {
                    normalized.push('/');
                }
                normalized.push_str(value.to_str()?);
            }
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!normalized.is_empty()).then_some(normalized)
}

fn tar_inventory<R: Read>(artifact: &Path, reader: R) -> Result<Vec<Member>> {
    let mut archive = Archive::new(reader);
    let mut seen = BTreeSet::new();
    let mut members = Vec::new();
    for entry in archive
        .entries()
        .map_err(|error| audit_error(artifact, "MalformedContainer", &error.to_string(), "tar"))?
    {
        let mut entry = entry.map_err(|error| {
            audit_error(artifact, "MalformedContainer", &error.to_string(), "tar")
        })?;
        let kind = entry.header().entry_type();
        if kind == EntryType::Directory {
            continue;
        }
        if kind != EntryType::Regular {
            return Err(audit_error(
                artifact,
                "UnsupportedMember",
                "non-regular",
                "tar",
            ));
        }
        let path = entry
            .path()
            .map_err(|_| audit_error(artifact, "MalformedContainer", "invalid-path", "tar"))?;
        let path = normalized_path(&path)
            .ok_or_else(|| audit_error(artifact, "PayloadClosure", "path-traversal", "tar"))?;
        if !seen.insert(path.clone()) {
            return Err(audit_error(artifact, "PayloadClosure", "duplicate", &path));
        }
        let mode = entry
            .header()
            .mode()
            .map_err(|_| audit_error(artifact, "MalformedContainer", "mode", &path))?;
        if entry.size() > MAX_MEMBER_BYTES {
            return Err(audit_error(artifact, "LimitExceeded", "member-size", &path));
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|error| {
            audit_error(artifact, "MalformedContainer", &error.to_string(), &path)
        })?;
        members.push(Member { path, mode, bytes });
    }
    Ok(members)
}

fn tar_members(path: &Path) -> Result<Vec<Member>> {
    let reader = GzDecoder::new(
        File::open(path)
            .map_err(|error| audit_error(path, "UnreadableArtifact", &error.to_string(), "tar"))?,
    );
    let mut members = tar_inventory(path, reader)?;
    let root = members
        .first()
        .and_then(|member| member.path.split('/').next())
        .ok_or_else(|| audit_error(path, "PayloadClosure", "missing-root", "tar"))?
        .to_owned();
    for member in &mut members {
        member.path = member
            .path
            .strip_prefix(&format!("{root}/"))
            .ok_or_else(|| audit_error(path, "PayloadClosure", "multiple-roots", &member.path))?
            .to_owned();
    }
    Ok(members)
}

fn compressed_tar(path: &Path, name: &str, bytes: Vec<u8>) -> Result<Vec<Member>> {
    let reader: Box<dyn Read> = if name.ends_with(".gz") {
        Box::new(GzDecoder::new(Cursor::new(bytes)))
    } else if name.ends_with(".xz") {
        Box::new(XzDecoder::new(Cursor::new(bytes)))
    } else if name.ends_with(".zst") {
        Box::new(
            zstd::stream::read::Decoder::new(Cursor::new(bytes)).map_err(|error| {
                audit_error(path, "MalformedContainer", &error.to_string(), name)
            })?,
        )
    } else {
        return Err(audit_error(path, "UnsupportedCompression", name, "deb"));
    };
    tar_inventory(path, reader)
}

fn forbidden_dependency(value: &str) -> Option<&str> {
    value
        .split(|character: char| !(character.is_ascii_alphanumeric() || ".+-".contains(character)))
        .find(|token| {
            matches!(
                token.to_ascii_lowercase().as_str(),
                "python" | "python2" | "python3" | "pip" | "pip3" | "pipx" | "sol" | "journal"
            )
        })
}

/// The app runs with no desktop, so the window's libraries may only be recommended.
fn hard_window_dependency(value: &str) -> Option<&str> {
    value
        .split(|character: char| !(character.is_ascii_alphanumeric() || ".+-_".contains(character)))
        .find(|token| {
            let token = token.to_ascii_lowercase();
            ["libgtk-4", "gtk4", "libpango", "libcairo"]
                .iter()
                .any(|name| token.starts_with(name))
        })
}

fn valid_deb_dependency_field(value: &str) -> bool {
    !value.is_empty()
        && !value.chars().any(char::is_control)
        && value.split(',').all(|group| {
            !group.trim().is_empty()
                && group.split('|').all(|alternative| {
                    let alternative = alternative.trim();
                    let name = alternative
                        .split_once(char::is_whitespace)
                        .map_or(alternative, |(name, _)| name);
                    !name.is_empty()
                        && !name.starts_with('-')
                        && name.chars().all(|character| {
                            character.is_ascii_alphanumeric()
                                || matches!(character, '+' | '-' | '.' | ':' | '_')
                        })
                        && alternative.matches('(').count() == alternative.matches(')').count()
                })
        })
}

pub(crate) fn md5_digest(bytes: &[u8]) -> String {
    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const TABLE: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = bytes.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());
    let mut state = [0x67452301_u32, 0xefcdab89, 0x98badcfe, 0x10325476];
    for chunk in padded.chunks_exact(64) {
        let mut words = [0_u32; 16];
        for (word, bytes) in words.iter_mut().zip(chunk.chunks_exact(4)) {
            *word = u32::from_le_bytes(bytes.try_into().expect("four-byte chunk"));
        }
        let [mut a, mut b, mut c, mut d] = state;
        for index in 0..64 {
            let (mixed, word) = match index {
                0..=15 => ((b & c) | (!b & d), index),
                16..=31 => ((d & b) | (!d & c), (5 * index + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * index + 5) % 16),
                _ => (c ^ (b | !d), (7 * index) % 16),
            };
            let next = a
                .wrapping_add(mixed)
                .wrapping_add(TABLE[index])
                .wrapping_add(words[word])
                .rotate_left(SHIFTS[index])
                .wrapping_add(b);
            a = d;
            d = c;
            c = b;
            b = next;
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }
    state
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn verify_deb_md5sums(path: &Path, member: &Member, data: &[Member]) -> Result<()> {
    let text = std::str::from_utf8(&member.bytes)
        .map_err(|_| audit_error(path, "MalformedMetadata", "non-utf8-md5sums", "deb:md5sums"))?;
    let mut declared = BTreeMap::new();
    for line in text.lines() {
        let Some((sum, member_path)) = line.split_once("  ") else {
            return Err(audit_error(
                path,
                "MalformedMetadata",
                "md5sums-grammar",
                "deb:md5sums",
            ));
        };
        if sum.len() != 32
            || !sum.bytes().all(|byte| byte.is_ascii_hexdigit())
            || member_path.is_empty()
            || normalized_path(Path::new(member_path)).as_deref() != Some(member_path)
        {
            return Err(audit_error(
                path,
                "MalformedMetadata",
                "md5sums-grammar",
                "deb:md5sums",
            ));
        }
        if declared
            .insert(member_path.to_owned(), sum.to_ascii_lowercase())
            .is_some()
        {
            return Err(audit_error(
                path,
                "MalformedMetadata",
                "md5sums-duplicate",
                member_path,
            ));
        }
    }
    let actual = data
        .iter()
        .map(|member| (member.path.clone(), md5_digest(&member.bytes)))
        .collect::<BTreeMap<_, _>>();
    if declared != actual {
        let offending = declared
            .keys()
            .chain(actual.keys())
            .find(|member| declared.get(*member) != actual.get(*member))
            .map(String::as_str)
            .unwrap_or("deb:md5sums");
        return Err(audit_error(
            path,
            "MalformedMetadata",
            "md5sums-mismatch",
            offending,
        ));
    }
    Ok(())
}

fn deb_members(path: &Path) -> Result<Vec<Member>> {
    let mut archive = ar::Archive::new(
        File::open(path)
            .map_err(|error| audit_error(path, "UnreadableArtifact", &error.to_string(), "deb"))?,
    );
    let mut names = BTreeSet::new();
    let mut marker = None;
    let mut control = None;
    let mut data = None;
    while let Some(entry) = archive.next_entry() {
        let mut entry = entry
            .map_err(|error| audit_error(path, "MalformedContainer", &error.to_string(), "ar"))?;
        let name = std::str::from_utf8(entry.header().identifier())
            .map_err(|_| audit_error(path, "MalformedContainer", "non-utf8-name", "ar"))?
            .trim_end_matches('/')
            .to_owned();
        if !names.insert(name.clone()) {
            return Err(audit_error(path, "MalformedContainer", "duplicate", &name));
        }
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|error| audit_error(path, "MalformedContainer", &error.to_string(), &name))?;
        if name == "debian-binary" {
            marker = Some(bytes);
        } else if name.starts_with("control.tar.") {
            control = Some((name, bytes));
        } else if name.starts_with("data.tar.") {
            data = Some((name, bytes));
        } else {
            return Err(audit_error(
                path,
                "MalformedContainer",
                "extra-ar-member",
                &name,
            ));
        }
    }
    if marker.as_deref() != Some(b"2.0\n") || names.len() != 3 {
        return Err(audit_error(path, "MalformedContainer", "ar-closure", "deb"));
    }
    let (control_name, control_bytes) =
        control.ok_or_else(|| audit_error(path, "MalformedContainer", "missing-control", "deb"))?;
    let control = compressed_tar(path, &control_name, control_bytes)?;
    for member in &control {
        let name = member.path.trim_start_matches("./");
        if matches!(
            name,
            "preinst" | "postinst" | "prerm" | "postrm" | "config" | "triggers"
        ) {
            return Err(audit_error(
                path,
                "MaintainerScript",
                name,
                &format!("deb:control/{name}"),
            ));
        }
    }
    let control_member = control
        .iter()
        .find(|member| member.path.trim_start_matches("./") == "control")
        .ok_or_else(|| audit_error(path, "MalformedMetadata", "missing-control", "deb"))?;
    let md5sums = control
        .iter()
        .find(|member| member.path.trim_start_matches("./") == "md5sums")
        .ok_or_else(|| audit_error(path, "MalformedMetadata", "missing-md5sums", "deb"))?;
    let control_body = std::str::from_utf8(&control_member.bytes)
        .map_err(|_| audit_error(path, "MalformedMetadata", "non-utf8-control", "deb"))?;
    let mut fields = BTreeMap::new();
    let mut current = None;
    let mut paragraph_ended = false;
    for line in control_body.lines() {
        if line.is_empty() {
            paragraph_ended = true;
            current = None;
            continue;
        }
        if paragraph_ended {
            return Err(audit_error(
                path,
                "MalformedMetadata",
                "control-paragraph",
                "deb",
            ));
        }
        if line.starts_with([' ', '\t']) {
            let name = current.as_ref().ok_or_else(|| {
                audit_error(path, "MalformedMetadata", "control-continuation", "deb")
            })?;
            let value: &mut String = fields
                .get_mut(name)
                .expect("current field is inserted before continuations");
            value.push('\n');
            value.push_str(line);
            continue;
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| audit_error(path, "MalformedMetadata", "control-line", "deb"))?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(audit_error(
                path,
                "MalformedMetadata",
                "control-field",
                "deb",
            ));
        }
        if fields
            .insert(name.to_owned(), value.trim().to_owned())
            .is_some()
        {
            return Err(audit_error(
                path,
                "MalformedMetadata",
                "duplicate-field",
                name,
            ));
        }
        current = Some(name.to_owned());
    }
    for required in ["Package", "Version", "Architecture"] {
        if !fields.contains_key(required) {
            return Err(audit_error(
                path,
                "MalformedMetadata",
                "missing-field",
                required,
            ));
        }
    }
    for dependency_field in [
        "Depends",
        "Pre-Depends",
        "Recommends",
        "Suggests",
        "Enhances",
        "Breaks",
        "Conflicts",
        "Replaces",
        "Provides",
    ] {
        if let Some(value) = fields.get(dependency_field) {
            if !valid_deb_dependency_field(value) {
                return Err(audit_error(
                    path,
                    "MalformedMetadata",
                    "dependency-grammar",
                    &format!("deb:control/{dependency_field}"),
                ));
            }
            if let Some(token) = forbidden_dependency(value) {
                return Err(audit_error(
                    path,
                    "ForbiddenDependency",
                    token,
                    &format!("deb:control/{dependency_field}"),
                ));
            }
            if matches!(dependency_field, "Depends" | "Pre-Depends")
                && let Some(token) = hard_window_dependency(value)
            {
                return Err(audit_error(
                    path,
                    "HardWindowDependency",
                    token,
                    &format!("deb:control/{dependency_field}"),
                ));
            }
        }
    }
    let (data_name, data_bytes) =
        data.ok_or_else(|| audit_error(path, "MalformedContainer", "missing-data", "deb"))?;
    let data = compressed_tar(path, &data_name, data_bytes)?;
    verify_deb_md5sums(path, md5sums, &data)?;
    Ok(data)
}

fn rpm_members(path: &Path) -> Result<Vec<Member>> {
    let package = rpm::Package::open(path)
        .map_err(|error| audit_error(path, "MalformedContainer", &error.to_string(), "rpm"))?;
    for (field, dependencies) in [
        ("Requires", package.metadata.get_requires()),
        ("Provides", package.metadata.get_provides()),
        ("Recommends", package.metadata.get_recommends()),
        ("Suggests", package.metadata.get_suggests()),
        ("Supplements", package.metadata.get_supplements()),
        ("Enhances", package.metadata.get_enhances()),
        ("Conflicts", package.metadata.get_conflicts()),
        ("Obsoletes", package.metadata.get_obsoletes()),
    ] {
        for dependency in dependencies.map_err(|error| {
            audit_error(
                path,
                "MalformedMetadata",
                &error.to_string(),
                &format!("rpm:{field}"),
            )
        })? {
            if let Some(token) = forbidden_dependency(&dependency.name) {
                return Err(audit_error(
                    path,
                    "ForbiddenDependency",
                    token,
                    &format!("rpm:{field}"),
                ));
            }
            if field == "Requires"
                && let Some(token) = hard_window_dependency(&dependency.name)
            {
                return Err(audit_error(
                    path,
                    "HardWindowDependency",
                    token,
                    "rpm:Requires",
                ));
            }
        }
    }
    for (name, present) in [
        ("pre", package.metadata.get_pre_install_script().is_ok()),
        ("post", package.metadata.get_post_install_script().is_ok()),
        ("preun", package.metadata.get_pre_uninstall_script().is_ok()),
        (
            "postun",
            package.metadata.get_post_uninstall_script().is_ok(),
        ),
        ("pretrans", package.metadata.get_pre_trans_script().is_ok()),
        (
            "posttrans",
            package.metadata.get_post_trans_script().is_ok(),
        ),
        (
            "preuntrans",
            package.metadata.get_pre_untrans_script().is_ok(),
        ),
        (
            "postuntrans",
            package.metadata.get_post_untrans_script().is_ok(),
        ),
        ("verifyscript", package.metadata.get_verify_script().is_ok()),
    ] {
        if present {
            return Err(audit_error(path, "MaintainerScript", name, "rpm:script"));
        }
    }
    if !package
        .metadata
        .get_triggers()
        .map_err(|error| audit_error(path, "MalformedMetadata", &error.to_string(), "rpm:trigger"))?
        .is_empty()
        || !package
            .metadata
            .get_file_triggers()
            .map_err(|error| {
                audit_error(
                    path,
                    "MalformedMetadata",
                    &error.to_string(),
                    "rpm:file-trigger",
                )
            })?
            .is_empty()
        || !package
            .metadata
            .get_trans_file_triggers()
            .map_err(|error| {
                audit_error(
                    path,
                    "MalformedMetadata",
                    &error.to_string(),
                    "rpm:trans-trigger",
                )
            })?
            .is_empty()
    {
        return Err(audit_error(
            path,
            "MaintainerScript",
            "trigger",
            "rpm:trigger",
        ));
    }
    // dnf's `tsflags=nodocs` (the default in Fedora container images) skips
    // every %doc file, so a licence flagged %doc never reaches the computer.
    for entry in package
        .metadata
        .get_file_entries()
        .map_err(|error| audit_error(path, "MalformedMetadata", &error.to_string(), "rpm:files"))?
    {
        let installed = entry.path();
        if entry.flags().contains(rpm::FileFlags::DOC)
            && PAYLOAD_AUTHORITY.iter().any(|authority| {
                matches!(
                    authority.role,
                    PayloadRole::License
                        | PayloadRole::MarkFontLicense
                        | PayloadRole::DependencyNotices
                ) && Path::new(authority.installed) == installed
            })
        {
            return Err(audit_error(
                path,
                "DocOnlyLicense",
                "%doc",
                &installed.to_string_lossy(),
            ));
        }
    }
    let mut seen = BTreeSet::new();
    let mut members = Vec::new();
    for file in package
        .files()
        .map_err(|error| audit_error(path, "MalformedContainer", &error.to_string(), "rpm:cpio"))?
    {
        let file = file.map_err(|error| {
            audit_error(path, "MalformedContainer", &error.to_string(), "rpm:cpio")
        })?;
        if file.metadata.file_type() != rpm::FileType::Regular {
            return Err(audit_error(
                path,
                "UnsupportedMember",
                "non-regular",
                "rpm:cpio",
            ));
        }
        let member = file
            .metadata
            .path()
            .to_str()
            .ok_or_else(|| audit_error(path, "MalformedContainer", "non-utf8-path", "rpm"))?
            .to_owned();
        if !seen.insert(member.clone()) {
            return Err(audit_error(path, "PayloadClosure", "duplicate", &member));
        }
        members.push(Member {
            path: member,
            mode: u32::from(file.metadata.permissions()),
            bytes: file.into_content().unwrap_or_default(),
        });
    }
    Ok(members)
}

fn expected_path(format: Format, authority: PayloadAuthority) -> String {
    match format {
        Format::Deb | Format::Rpm => authority.installed.trim_start_matches('/').to_owned(),
        Format::Tar => match authority.role {
            PayloadRole::Executable => "bin/solstone-linux".to_owned(),
            PayloadRole::WindowExecutable => "bin/solstone-linux-window".to_owned(),
            PayloadRole::DesktopEntry => {
                "share/applications/org.solpbc.solstone.Window.desktop".to_owned()
            }
            PayloadRole::License => "LICENSE".to_owned(),
            PayloadRole::MarkFontLicense => "Comfortaa-OFL.txt".to_owned(),
            PayloadRole::InstallNotes => "INSTALL-NOTES".to_owned(),
            PayloadRole::DependencyNotices => "RUST_DEPENDENCY_NOTICES.txt".to_owned(),
            PayloadRole::Icon => authority
                .source
                .strip_prefix("contrib/icons/")
                .map(|value| format!("share/icons/{value}"))
                .unwrap_or_default(),
            PayloadRole::JournalRuntime => journal_archive_path(authority),
            PayloadRole::ActivityHelper => activity_helper_archive_path(authority.source),
        },
    }
}

fn inspect_payload(
    arch: ReleaseArch,
    path: &Path,
    format: Format,
    members: Vec<Member>,
) -> Result<(Vec<u8>, BTreeMap<String, String>)> {
    let mut by_path = members
        .into_iter()
        .map(|member| {
            (
                member
                    .path
                    .trim_start_matches("./")
                    .trim_start_matches('/')
                    .to_owned(),
                member,
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut executable = None;
    let mut nonbinary = BTreeMap::new();
    if matches!(format, Format::Deb) {
        let expected = "usr/share/doc/solstone-linux/copyright";
        let copyright = by_path
            .remove(expected)
            .ok_or_else(|| audit_error(path, "PayloadClosure", "missing", expected))?;
        if copyright.mode & 0o7777 != 0o644 {
            return Err(audit_error(
                path,
                "PayloadClosure",
                &format!("mode:{:04o}", copyright.mode),
                expected,
            ));
        }
        if copyright.bytes != deb_copyright() {
            return Err(audit_error(path, "DivergentPayload", "copyright", expected));
        }
    }
    for authority in PAYLOAD_AUTHORITY {
        let expected = expected_path(format, authority);
        let member = by_path
            .remove(&expected)
            .ok_or_else(|| audit_error(path, "PayloadClosure", "missing", &expected))?;
        if !matches!(
            authority.role,
            PayloadRole::Executable | PayloadRole::WindowExecutable | PayloadRole::JournalRuntime
        ) && member.mode & 0o111 != 0
        {
            return Err(audit_error(
                path,
                "ExtraExecutable",
                &format!("mode:{:04o}", member.mode & 0o7777),
                &expected,
            ));
        }
        if member.mode & 0o7777 != authority.mode {
            return Err(audit_error(
                path,
                "PayloadClosure",
                &format!("mode:{:04o}", member.mode),
                &expected,
            ));
        }
        match authority.role {
            PayloadRole::Executable => executable = Some(member.bytes),
            PayloadRole::WindowExecutable => {
                inspect_window_elf(arch, path, &member.bytes)?;
                nonbinary.insert(authority.source.to_owned(), digest(&member.bytes));
            }
            PayloadRole::DesktopEntry => {
                if member.bytes != DESKTOP_ENTRY {
                    return Err(audit_error(
                        path,
                        "DivergentPayload",
                        "desktop-entry",
                        &expected,
                    ));
                }
                nonbinary.insert(authority.source.to_owned(), digest(&member.bytes));
            }
            PayloadRole::MarkFontLicense => {
                if member.bytes != MARK_FONT_LICENSE {
                    return Err(audit_error(
                        path,
                        "DivergentPayload",
                        "mark-font-license",
                        &expected,
                    ));
                }
                nonbinary.insert(authority.source.to_owned(), digest(&member.bytes));
            }
            PayloadRole::DependencyNotices => {
                if member.bytes != RUST_DEPENDENCY_NOTICES {
                    return Err(audit_error(path, "DivergentPayload", "notices", &expected));
                }
                nonbinary.insert(authority.source.to_owned(), digest(&member.bytes));
            }
            PayloadRole::InstallNotes => {
                let notes = std::str::from_utf8(&member.bytes)
                    .map_err(|_| audit_error(path, "StaleInstallNotes", "non-utf8", &expected))?;
                let normalized = notes.to_ascii_lowercase();
                for token in LEGACY_ENVIRONMENT
                    .iter()
                    .chain(LEGACY_OPTIONS)
                    .chain(LEGACY_ORIGINS)
                    .chain(LEGACY_COMMANDS)
                    .chain(PYTHON_SETUP)
                    .chain(PACKAGE_NOTE_PHRASES)
                {
                    let token = token.to_ascii_lowercase();
                    if normalized.contains(&token) {
                        return Err(audit_error(path, "StaleInstallNotes", &token, &expected));
                    }
                }
                if member.bytes != INSTALL_NOTES {
                    return Err(audit_error(path, "StaleInstallNotes", "digest", &expected));
                }
                nonbinary.insert(authority.source.to_owned(), digest(&member.bytes));
            }
            _ => {
                nonbinary.insert(authority.source.to_owned(), digest(&member.bytes));
            }
        }
    }
    if let Some((extra, member)) = by_path.into_iter().next() {
        let lower = extra.to_ascii_lowercase();
        let is_interpreter = member.bytes.starts_with(b"#!")
            || lower.ends_with(".py")
            || lower.contains("python")
            || parse_elf64(&member.bytes).is_ok();
        let class = if is_interpreter {
            "BundledSidecar"
        } else if member.mode & 0o111 != 0 {
            "ExtraExecutable"
        } else {
            "ExtraPayload"
        };
        let token = if member.bytes.starts_with(b"#!") {
            "shebang"
        } else if lower.contains("python") || lower.ends_with(".py") {
            "python"
        } else if parse_elf64(&member.bytes).is_ok() {
            "elf"
        } else if member.mode & 0o111 != 0 {
            "executable-bit"
        } else {
            "undeclared"
        };
        return Err(audit_error(path, class, token, &extra));
    }
    Ok((
        executable.ok_or_else(|| {
            audit_error(path, "PayloadClosure", "missing-executable", format.name())
        })?,
        nonbinary,
    ))
}

fn inspect_elf(arch: ReleaseArch, path: &Path, bytes: &[u8]) -> Result<Elf64Linkage> {
    let parsed = parse_elf64(bytes).map_err(|error| {
        audit_error(
            path,
            "MalformedElf",
            &error.to_string(),
            "/usr/bin/solstone-linux",
        )
    })?;
    let expected_needed = expected_daemon_needed(arch);
    if parsed.elf_type != EXPECTED_ELF_TYPE
        || parsed.machine != arch.elf_machine()
        || parsed.interpreter != arch.interpreter()
        || parsed.needed != expected_needed
        || parsed.soname.is_some()
        || parsed.rpath.is_some()
        || parsed.runpath.is_some()
    {
        return Err(audit_error(
            path,
            "UnexpectedImport",
            &format!("{parsed:?}"),
            "/usr/bin/solstone-linux",
        ));
    }
    Ok(parsed)
}

fn inspect_window_elf(arch: ReleaseArch, path: &Path, bytes: &[u8]) -> Result<()> {
    let member = "/usr/bin/solstone-linux-window";
    let parsed = parse_elf64(bytes)
        .map_err(|error| audit_error(path, "MalformedElf", &error.to_string(), member))?;
    if parsed.elf_type != EXPECTED_ELF_TYPE
        || parsed.machine != arch.elf_machine()
        || parsed.interpreter != arch.interpreter()
        || !parsed
            .needed
            .iter()
            .any(|library| library == "libgtk-4.so.1")
        || parsed
            .needed
            .iter()
            .any(|library| !window_needed_allowed(arch, library))
        || !parsed.needed.iter().any(|library| library == "libc.so.6")
        || parsed.needed.iter().collect::<BTreeSet<_>>().len() != parsed.needed.len()
        || parsed.soname.is_some()
        || parsed.rpath.is_some()
        || parsed.runpath.is_some()
    {
        return Err(audit_error(
            path,
            "UnexpectedImport",
            &format!("{parsed:?}"),
            member,
        ));
    }
    Ok(())
}

/// Audit one candidate's three packages for the architecture named by the
/// portable archive's own root directory.
pub fn audit_packages(
    tar: &Path,
    deb: &Path,
    rpm: &Path,
    expected_executable_sha256: &str,
) -> Result<()> {
    regular_artifact(tar)?;
    let (_, arch) = crate::tar_root_identity(tar).map_err(|error| {
        audit_error(
            tar,
            "PackageIdentity",
            &error.to_string(),
            "filename-and-metadata",
        )
    })?;
    audit_packages_for_arch(arch, tar, deb, rpm, expected_executable_sha256)
}

pub fn audit_packages_for_arch(
    arch: ReleaseArch,
    tar: &Path,
    deb: &Path,
    rpm: &Path,
    expected_executable_sha256: &str,
) -> Result<()> {
    if expected_executable_sha256.len() != 64
        || !expected_executable_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err(audit_error(
            tar,
            "ProvenanceDigest",
            "expected-lowercase-sha256",
            "command-line",
        ));
    }
    for artifact in [tar, deb, rpm] {
        regular_artifact(artifact)?;
    }
    let (tar_version, tar_arch) = crate::tar_root_identity(tar).map_err(|error| {
        audit_error(
            tar,
            "PackageIdentity",
            &error.to_string(),
            "filename-and-metadata",
        )
    })?;
    let deb_identity = crate::deb_identity(deb)
        .map_err(|error| audit_error(deb, "PackageIdentity", &error.to_string(), "control"))?;
    let rpm_identity = crate::rpm_identity(rpm)
        .map_err(|error| audit_error(rpm, "PackageIdentity", &error.to_string(), "header"))?;
    if deb_identity.name != "solstone-linux"
        || rpm_identity.name != deb_identity.name
        || deb_identity.version != tar_version
        || rpm_identity.version != tar_version
        || deb_identity.release.as_deref() != Some("1")
        || rpm_identity.release != deb_identity.release
        || tar_arch != arch
        || deb_identity.arch != arch.deb_arch()
        || rpm_identity.arch != arch.rpm_arch()
    {
        return Err(audit_error(
            deb,
            "PackageIdentity",
            "name-version-release-architecture",
            "control/header/filename",
        ));
    }
    let inspected = [
        (tar, Format::Tar, tar_members(tar)?),
        (deb, Format::Deb, deb_members(deb)?),
        (rpm, Format::Rpm, rpm_members(rpm)?),
    ]
    .into_iter()
    .map(|(path, format, members)| {
        inspect_payload(arch, path, format, members).map(|result| (path, result))
    })
    .collect::<Result<Vec<_>>>()?;
    let baseline = digest(&inspected[0].1.0);
    if baseline != expected_executable_sha256 {
        return Err(audit_error(
            inspected[0].0,
            "DivergentExecutable",
            &format!("sha256:{baseline}"),
            "executable",
        ));
    }
    for (path, (binary, nonbinary)) in &inspected {
        let binary_digest = digest(binary);
        if binary_digest != baseline {
            return Err(audit_error(
                path,
                "DivergentExecutable",
                &format!("sha256:{binary_digest}"),
                "executable",
            ));
        }
        if nonbinary != &inspected[0].1.1 {
            return Err(audit_error(
                path,
                "DivergentPayload",
                "nonbinary-digest",
                "payload",
            ));
        }
        inspect_elf(arch, path, binary)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;
    use xz2::write::XzEncoder;

    fn artifact(format: Format) -> &'static Path {
        match format {
            Format::Tar => Path::new("fixture.tar.gz"),
            Format::Deb => Path::new("fixture.deb"),
            Format::Rpm => Path::new("fixture.rpm"),
        }
    }

    fn fixture_members(format: Format) -> Vec<Member> {
        let mut members = PAYLOAD_AUTHORITY
            .into_iter()
            .map(|authority| {
                let bytes = match authority.role {
                    PayloadRole::Executable => crate::elf64::pinned_elf64_for_test(),
                    PayloadRole::WindowExecutable => crate::elf64::window_elf64_for_test(),
                    PayloadRole::DesktopEntry => DESKTOP_ENTRY.to_vec(),
                    PayloadRole::InstallNotes => INSTALL_NOTES.to_vec(),
                    PayloadRole::License => b"license\n".to_vec(),
                    PayloadRole::MarkFontLicense => MARK_FONT_LICENSE.to_vec(),
                    PayloadRole::DependencyNotices => RUST_DEPENDENCY_NOTICES.to_vec(),
                    PayloadRole::Icon => authority.source.as_bytes().to_vec(),
                    PayloadRole::JournalRuntime | PayloadRole::ActivityHelper => {
                        authority.source.as_bytes().to_vec()
                    }
                };
                Member {
                    path: expected_path(format, authority),
                    mode: authority.mode,
                    bytes,
                }
            })
            .collect::<Vec<_>>();
        if matches!(format, Format::Deb) {
            members.push(Member {
                path: "usr/share/doc/solstone-linux/copyright".into(),
                mode: 0o644,
                bytes: deb_copyright(),
            });
        }
        members
    }

    fn exact(format: Format, class: &str, token: &str, member: &str, error: Error) {
        assert_eq!(
            error.to_string(),
            format!(
                "package audit: artifact={} class={class} token={token} member={member} tool=rust-release-manifest",
                artifact(format).file_name().unwrap().to_str().unwrap()
            )
        );
    }

    #[test]
    fn clean_payload_control_passes_in_all_formats() {
        for format in [Format::Tar, Format::Deb, Format::Rpm] {
            let (executable, nonbinary) = inspect_payload(
                ReleaseArch::X86_64,
                artifact(format),
                format,
                fixture_members(format),
            )
            .unwrap();
            inspect_elf(ReleaseArch::X86_64, artifact(format), &executable).unwrap();
            assert_eq!(nonbinary.len(), PAYLOAD_AUTHORITY.len() - 1);
        }
    }

    #[test]
    fn deb_copyright_is_required_mode_locked_and_byte_exact() {
        let expected = "usr/share/doc/solstone-linux/copyright";
        let mut missing = fixture_members(Format::Deb);
        missing.retain(|member| member.path != expected);
        exact(
            Format::Deb,
            "PayloadClosure",
            "missing",
            expected,
            inspect_payload(
                ReleaseArch::X86_64,
                artifact(Format::Deb),
                Format::Deb,
                missing,
            )
            .unwrap_err(),
        );

        let mut changed = fixture_members(Format::Deb);
        changed
            .iter_mut()
            .find(|member| member.path == expected)
            .unwrap()
            .bytes
            .push(b' ');
        exact(
            Format::Deb,
            "DivergentPayload",
            "copyright",
            expected,
            inspect_payload(
                ReleaseArch::X86_64,
                artifact(Format::Deb),
                Format::Deb,
                changed,
            )
            .unwrap_err(),
        );

        let mut executable = fixture_members(Format::Deb);
        executable
            .iter_mut()
            .find(|member| member.path == expected)
            .unwrap()
            .mode = 0o755;
        exact(
            Format::Deb,
            "PayloadClosure",
            "mode:0755",
            expected,
            inspect_payload(
                ReleaseArch::X86_64,
                artifact(Format::Deb),
                Format::Deb,
                executable,
            )
            .unwrap_err(),
        );
    }

    #[test]
    fn deb_md5sums_are_closed_and_digest_bound() {
        assert_eq!(md5_digest(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_digest(b"abc"), "900150983cd24fb0d6963f7d28e17f72");

        let data = vec![
            Member {
                path: "usr/bin/solstone-linux".to_owned(),
                mode: 0o755,
                bytes: b"binary".to_vec(),
            },
            Member {
                path: "usr/share/doc/solstone-linux/LICENSE".to_owned(),
                mode: 0o644,
                bytes: b"license".to_vec(),
            },
        ];
        let valid = Member {
            path: "md5sums".to_owned(),
            mode: 0o644,
            bytes: format!(
                "{}  usr/bin/solstone-linux\n{}  usr/share/doc/solstone-linux/LICENSE\n",
                md5_digest(b"binary"),
                md5_digest(b"license")
            )
            .into_bytes(),
        };
        verify_deb_md5sums(artifact(Format::Deb), &valid, &data).unwrap();
        for (bytes, token, member) in [
            (
                b"not-an-md5-line\n".to_vec(),
                "md5sums-grammar",
                "deb:md5sums",
            ),
            (
                format!(
                    "{}  usr/bin/solstone-linux\n{}  usr/bin/solstone-linux\n",
                    md5_digest(b"binary"),
                    md5_digest(b"binary")
                )
                .into_bytes(),
                "md5sums-duplicate",
                "usr/bin/solstone-linux",
            ),
            (
                format!(
                    "{}  usr/bin/solstone-linux\n{}  usr/share/doc/solstone-linux/LICENSE\n",
                    md5_digest(b"different"),
                    md5_digest(b"license")
                )
                .into_bytes(),
                "md5sums-mismatch",
                "usr/bin/solstone-linux",
            ),
        ] {
            let mutated = Member {
                bytes,
                ..valid.clone()
            };
            exact(
                Format::Deb,
                "MalformedMetadata",
                token,
                member,
                verify_deb_md5sums(artifact(Format::Deb), &mutated, &data).unwrap_err(),
            );
        }
    }

    #[test]
    fn extra_payload_is_rejected_in_all_formats() {
        for format in [Format::Tar, Format::Deb, Format::Rpm] {
            let mut members = fixture_members(format);
            members.push(Member {
                path: "usr/share/solstone-linux/extra".to_owned(),
                mode: 0o644,
                bytes: b"extra".to_vec(),
            });
            let error = inspect_payload(ReleaseArch::X86_64, artifact(format), format, members)
                .unwrap_err();
            exact(
                format,
                "ExtraPayload",
                "undeclared",
                "usr/share/solstone-linux/extra",
                error,
            );
        }
    }

    #[test]
    fn python_shebang_and_elf_sidecars_are_rejected_in_all_formats() {
        for (name, bytes, token) in [
            ("usr/libexec/helper.py", b"print('x')".to_vec(), "python"),
            (
                "usr/libexec/helper",
                b"#!/usr/bin/python3\n".to_vec(),
                "shebang",
            ),
            (
                "usr/libexec/helper-elf",
                crate::elf64::pinned_elf64_for_test(),
                "elf",
            ),
        ] {
            for format in [Format::Tar, Format::Deb, Format::Rpm] {
                let mut members = fixture_members(format);
                members.push(Member {
                    path: name.to_owned(),
                    mode: 0o644,
                    bytes: bytes.clone(),
                });
                let error = inspect_payload(ReleaseArch::X86_64, artifact(format), format, members)
                    .unwrap_err();
                exact(format, "BundledSidecar", token, name, error);
            }
        }
    }

    #[test]
    fn extra_executable_and_wrong_mode_are_rejected_in_all_formats() {
        for format in [Format::Tar, Format::Deb, Format::Rpm] {
            let mut members = fixture_members(format);
            let icon = members
                .iter_mut()
                .find(|member| member.path.contains("16x16"))
                .unwrap();
            icon.mode = 0o755;
            let member = icon.path.clone();
            let error = inspect_payload(ReleaseArch::X86_64, artifact(format), format, members)
                .unwrap_err();
            exact(format, "ExtraExecutable", "mode:0755", &member, error);

            let mut members = fixture_members(format);
            let license = members
                .iter_mut()
                .find(|member| member.path.ends_with("LICENSE"))
                .unwrap();
            license.mode = 0o600;
            let member = license.path.clone();
            let error = inspect_payload(ReleaseArch::X86_64, artifact(format), format, members)
                .unwrap_err();
            exact(format, "PayloadClosure", "mode:0600", &member, error);
        }
    }

    #[test]
    fn missing_notes_and_executable_are_rejected_in_all_formats() {
        for (role, member) in [
            (PayloadRole::InstallNotes, "missing"),
            (PayloadRole::MarkFontLicense, "missing"),
            (PayloadRole::DependencyNotices, "missing"),
            (PayloadRole::Executable, "missing"),
        ] {
            for format in [Format::Tar, Format::Deb, Format::Rpm] {
                let mut members = fixture_members(format);
                let authority = PAYLOAD_AUTHORITY
                    .iter()
                    .find(|authority| authority.role == role)
                    .unwrap();
                let expected = expected_path(format, *authority);
                members.retain(|candidate| candidate.path != expected);
                let error = inspect_payload(ReleaseArch::X86_64, artifact(format), format, members)
                    .unwrap_err();
                exact(format, "PayloadClosure", member, &expected, error);
            }
        }
    }

    #[test]
    fn substitute_notices_bytes_are_rejected_in_all_formats() {
        for format in [Format::Tar, Format::Deb, Format::Rpm] {
            let mut members = fixture_members(format);
            let notices = members
                .iter_mut()
                .find(|member| member.path.ends_with("RUST_DEPENDENCY_NOTICES.txt"))
                .unwrap();
            notices.bytes = b"different notices\n".to_vec();
            let member = notices.path.clone();
            let error = inspect_payload(ReleaseArch::X86_64, artifact(format), format, members)
                .unwrap_err();
            exact(format, "DivergentPayload", "notices", &member, error);
        }
    }

    #[test]
    fn stale_notes_bytes_and_each_legacy_token_are_rejected_in_all_formats() {
        for mutation in [
            b"different notes".as_slice(),
            b"--server-url",
            b"localhost:5015",
            b"SOLSTONE_TOKEN",
            b"observer key",
            b"pip install",
            b"pipx",
        ] {
            for format in [Format::Tar, Format::Deb, Format::Rpm] {
                let mut members = fixture_members(format);
                let notes = members
                    .iter_mut()
                    .find(|member| member.path.ends_with("INSTALL-NOTES"))
                    .unwrap();
                notes.bytes = mutation.to_vec();
                let member = notes.path.clone();
                let error = inspect_payload(ReleaseArch::X86_64, artifact(format), format, members)
                    .unwrap_err();
                let token = std::str::from_utf8(mutation).unwrap().to_ascii_lowercase();
                exact(
                    format,
                    "StaleInstallNotes",
                    if mutation == b"different notes" {
                        "digest"
                    } else {
                        &token
                    },
                    &member,
                    error,
                );
            }
        }
    }

    #[test]
    fn python_sol_and_journal_dependency_tokens_are_anchored() {
        for token in [
            "python", "python2", "python3", "pip", "pip3", "pipx", "sol", "journal",
        ] {
            assert_eq!(forbidden_dependency(token), Some(token));
        }
        for allowed in ["solstone-linux", "libsol", "journald", "libpython-free"] {
            assert_eq!(forbidden_dependency(allowed), None, "{allowed}");
        }
    }

    #[test]
    fn window_accepts_only_its_declared_runtime_surface() {
        for format in [Format::Tar, Format::Deb, Format::Rpm] {
            let mut allowed = WINDOW_ALLOWED_NEEDED.to_vec();
            allowed.push(ReleaseArch::X86_64.interpreter_soname());
            let elf = crate::elf64::linkage_elf64_for_test(
                ReleaseArch::X86_64.interpreter(),
                &allowed,
                None,
                None,
                None,
            );
            inspect_window_elf(ReleaseArch::X86_64, artifact(format), &elf).unwrap();
            for libraries in [
                vec!["libc.so.6"],
                vec!["libgtk-4.so.1"],
                vec!["libgtk-4.so.1", "libc.so.6", "libgtk-4.so.1"],
                vec!["libgtk-4.so.1", "libc.so.6", "libgtk-3.so.0"],
                vec!["libgtk-4.so.1", "libc.so.6", "libwebkitgtk-6.0.so.4"],
            ] {
                let elf = crate::elf64::linkage_elf64_for_test(
                    ReleaseArch::X86_64.interpreter(),
                    &libraries,
                    None,
                    None,
                    None,
                );
                assert!(inspect_window_elf(ReleaseArch::X86_64, artifact(format), &elf).is_err());
            }
        }
    }

    #[test]
    fn window_rejects_unexpected_dynamic_libraries() {
        for format in [Format::Tar, Format::Deb, Format::Rpm] {
            let elf = crate::elf64::linkage_elf64_for_test(
                ReleaseArch::X86_64.interpreter(),
                &["libgtk-4.so.1", "libc.so.6", "libextra-codec.so.1"],
                None,
                None,
                None,
            );
            let error =
                inspect_window_elf(ReleaseArch::X86_64, artifact(format), &elf).unwrap_err();
            assert!(error.to_string().contains("class=UnexpectedImport"));
            assert!(
                error
                    .to_string()
                    .contains("member=/usr/bin/solstone-linux-window")
            );
        }
    }

    #[test]
    fn malformed_and_unexpected_elf_diagnostics_name_every_artifact() {
        for format in [Format::Tar, Format::Deb, Format::Rpm] {
            let error = inspect_elf(ReleaseArch::X86_64, artifact(format), b"not ELF").unwrap_err();
            assert!(error.to_string().starts_with(&format!(
                "package audit: artifact={} class=MalformedElf token=",
                artifact(format).file_name().unwrap().to_str().unwrap()
            )));
            assert!(
                error
                    .to_string()
                    .ends_with(" member=/usr/bin/solstone-linux tool=rust-release-manifest")
            );

            let expected = EXPECTED_NEEDED;
            for elf in [
                crate::elf64::linkage_elf64_for_test(
                    "/unexpected/interpreter",
                    &expected,
                    None,
                    None,
                    None,
                ),
                crate::elf64::linkage_elf64_for_test(
                    ReleaseArch::X86_64.interpreter(),
                    &expected[..expected.len() - 1],
                    None,
                    None,
                    None,
                ),
                crate::elf64::linkage_elf64_for_test(
                    ReleaseArch::X86_64.interpreter(),
                    &[
                        "libgstreamer-1.0.so.0",
                        "libgobject-2.0.so.0",
                        "libglib-2.0.so.0",
                        "libgio-2.0.so.0",
                        "libpulse.so.0",
                        "libgcc_s.so.1",
                        "libm.so.6",
                        "libc.so.6",
                        "libpython3.so",
                    ],
                    None,
                    None,
                    None,
                ),
                crate::elf64::linkage_elf64_for_test(
                    ReleaseArch::X86_64.interpreter(),
                    &expected,
                    Some("solstone-linux"),
                    None,
                    None,
                ),
                crate::elf64::linkage_elf64_for_test(
                    ReleaseArch::X86_64.interpreter(),
                    &expected,
                    None,
                    Some("/tmp"),
                    None,
                ),
                crate::elf64::linkage_elf64_for_test(
                    ReleaseArch::X86_64.interpreter(),
                    &expected,
                    None,
                    None,
                    Some("/tmp"),
                ),
            ] {
                let error = inspect_elf(ReleaseArch::X86_64, artifact(format), &elf).unwrap_err();
                assert!(error.to_string().starts_with(&format!(
                    "package audit: artifact={} class=UnexpectedImport token=",
                    artifact(format).file_name().unwrap().to_str().unwrap()
                )));
                assert!(
                    error
                        .to_string()
                        .ends_with(" member=/usr/bin/solstone-linux tool=rust-release-manifest")
                );
            }
        }
    }

    fn tar_fixture(entries: &[(&str, &[u8], EntryType, u32)]) -> Vec<u8> {
        let mut archive = tar::Builder::new(Vec::new());
        for (path, body, kind, mode) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(*mode);
            header.set_entry_type(*kind);
            header.set_cksum();
            archive
                .append_data(&mut header, *path, *body)
                .expect("fixture tar member");
        }
        archive.into_inner().unwrap()
    }

    #[test]
    fn tar_inventory_rejects_duplicate_links_devices_and_truncation() {
        let artifact = Path::new("fixture.tar.gz");
        let dot_prefixed = tar_fixture(&[("./member", b"a", EntryType::Regular, 0o644)]);
        assert_eq!(
            tar_inventory(artifact, Cursor::new(dot_prefixed))
                .unwrap()
                .into_iter()
                .map(|member| member.path)
                .collect::<Vec<_>>(),
            vec!["member"]
        );
        let duplicate = tar_fixture(&[
            ("./member", b"a", EntryType::Regular, 0o644),
            ("member", b"b", EntryType::Regular, 0o644),
        ]);
        exact(
            Format::Tar,
            "PayloadClosure",
            "duplicate",
            "member",
            tar_inventory(artifact, Cursor::new(duplicate)).unwrap_err(),
        );
        for kind in [
            EntryType::Symlink,
            EntryType::Link,
            EntryType::Char,
            EntryType::Block,
            EntryType::Fifo,
        ] {
            let bytes = tar_fixture(&[("member", b"", kind, 0o644)]);
            exact(
                Format::Tar,
                "UnsupportedMember",
                "non-regular",
                "tar",
                tar_inventory(artifact, Cursor::new(bytes)).unwrap_err(),
            );
        }
        let mut traversal_builder = tar::Builder::new(Vec::new());
        let mut traversal_header = tar::Header::new_gnu();
        traversal_header.set_size(4);
        traversal_header.set_mode(0o644);
        traversal_header.as_mut_bytes()[..9].copy_from_slice(b"../escape");
        traversal_header.set_cksum();
        traversal_builder
            .append(&traversal_header, b"body".as_slice())
            .unwrap();
        let traversal = traversal_builder.into_inner().unwrap();
        exact(
            Format::Tar,
            "PayloadClosure",
            "path-traversal",
            "tar",
            tar_inventory(artifact, Cursor::new(traversal)).unwrap_err(),
        );
        let mut truncated = tar_fixture(&[("member", b"body", EntryType::Regular, 0o644)]);
        truncated.truncate(515);
        let error = tar_inventory(artifact, Cursor::new(truncated)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "package audit: artifact=fixture.tar.gz class=MalformedContainer token=unexpected EOF during skip member=tar tool=rust-release-manifest"
        );
    }

    #[test]
    fn deb_compression_readers_fail_closed_for_gzip_xz_zstd_and_unknown() {
        let artifact = Path::new("fixture.deb");
        let tar = tar_fixture(&[("control", b"body", EntryType::Regular, 0o644)]);

        let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
        gzip.write_all(&tar).unwrap();
        let gzip = gzip.finish().unwrap();
        let mut xz = XzEncoder::new(Vec::new(), 6);
        xz.write_all(&tar).unwrap();
        let xz = xz.finish().unwrap();
        let zstd = zstd::stream::encode_all(Cursor::new(&tar), 3).unwrap();

        for (name, bytes, token) in [
            ("control.tar.gz", gzip, "unexpected end of file"),
            ("control.tar.xz", xz, "premature eof"),
            ("control.tar.zst", zstd, "incomplete frame"),
        ] {
            let truncated = bytes[..bytes.len() / 2].to_vec();
            let error = compressed_tar(artifact, name, truncated).unwrap_err();
            exact(Format::Deb, "MalformedContainer", token, "tar", error);
        }
        exact(
            Format::Deb,
            "UnsupportedCompression",
            "control.tar.bz2",
            "deb",
            compressed_tar(artifact, "control.tar.bz2", Vec::new()).unwrap_err(),
        );
    }

    // The daemon's imports are an exact list per architecture: the aarch64
    // daemon must carry its loader entry and the x86_64 daemon must not.
    #[test]
    fn daemon_imports_are_exact_per_architecture() {
        let path = Path::new("/usr/bin/solstone-linux");
        for arch in ReleaseArch::ALL {
            let elf = crate::elf64::pinned_elf64_for_arch_test(arch);
            assert!(inspect_elf(arch, path, &elf).is_ok(), "{arch:?}");
        }
        let arm_without_loader = crate::elf64::machine_linkage_elf64_for_test(
            ReleaseArch::Aarch64.elf_machine(),
            ReleaseArch::Aarch64.interpreter(),
            &EXPECTED_NEEDED,
            None,
            None,
            None,
        );
        let mut x86_needed = EXPECTED_NEEDED.to_vec();
        x86_needed.push(ReleaseArch::X86_64.interpreter_soname());
        let x86_with_loader = crate::elf64::machine_linkage_elf64_for_test(
            ReleaseArch::X86_64.elf_machine(),
            ReleaseArch::X86_64.interpreter(),
            &x86_needed,
            None,
            None,
            None,
        );
        for (arch, elf) in [
            (ReleaseArch::Aarch64, arm_without_loader),
            (ReleaseArch::X86_64, x86_with_loader),
        ] {
            let error = inspect_elf(arch, path, &elf).unwrap_err();
            assert!(
                error.to_string().contains("class=UnexpectedImport"),
                "{arch:?}"
            );
        }
    }
}
