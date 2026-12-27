// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// scripts/install.sh accepts only an archive built for the machine it runs on,
// so every fixture is named for the host architecture.

use std::collections::{BTreeMap, hash_map::DefaultHasher};
use std::fs;
use std::hash::{Hash, Hasher};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sha2::{Digest, Sha256};

use crate::release_rail_tests::{command_path, workspace_root};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const ARCH: &str = std::env::consts::ARCH;

fn copy_tree(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn add_window_payload(root: &Path) {
    fs::write(root.join("bin/solstone-linux-window"), b"fixture-window\n").unwrap();
    fs::set_permissions(
        root.join("bin/solstone-linux-window"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    fs::create_dir_all(root.join("share/applications")).unwrap();
    fs::copy(
        workspace_root().join("packaging/org.solpbc.solstone.Window.desktop"),
        root.join("share/applications/org.solpbc.solstone.Window.desktop"),
    )
    .unwrap();
    fs::copy(
        workspace_root().join("crates/solstone-linux-window/assets/Comfortaa-OFL.txt"),
        root.join("Comfortaa-OFL.txt"),
    )
    .unwrap();
}

/// The two libraries the package brings for a computer without them.
fn add_carried_files(runtime: &Path) {
    for name in [
        "fallback/libatomic.so.1/libatomic.so.1",
        "fallback/libenchant-2.so.2/libenchant-2.so.2",
        "licenses/libatomic1.copyright",
        "licenses/libenchant-2-2.copyright",
        "licenses/sources-carried",
    ] {
        let path = runtime.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, name).unwrap();
    }
}

// Use the release launcher itself so its verification runs both before and after
// the installer moves the fixture into its content-addressed slot.
fn add_journal_payload(root: &Path) {
    let runtime = root.join("opt/solstone-webkit");
    fs::create_dir_all(runtime.join("bin")).unwrap();
    let viewer = runtime.join("bin/journal");
    fs::write(&viewer, b"#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&viewer, fs::Permissions::from_mode(0o755)).unwrap();
    let sources = b"fixture engine source notice\n";
    fs::create_dir_all(runtime.join("licenses")).unwrap();
    fs::write(runtime.join("licenses/sources"), sources).unwrap();
    add_carried_files(&runtime);
    let inventory = serde_json::json!({
        "webkit": "fixture",
        "files": {"licenses/sources": format!("{:x}", Sha256::digest(sources))}
    });
    fs::write(runtime.join("runtime.json"), inventory.to_string()).unwrap();

    let output = Command::new("python3")
        .current_dir(workspace_root().join("journal-viewer"))
        .args(["-B", "-c", "import sys\nfrom pathlib import Path\nfrom release import launcher\nsys.stdout.write(launcher(Path(sys.argv[1])))"])
        .arg(&runtime)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", output_text(&output));
    let launcher = root.join("bin/solstone-linux-journal");
    fs::write(&launcher, output.stdout).unwrap();
    fs::set_permissions(launcher, fs::Permissions::from_mode(0o755)).unwrap();

    // The tile window rides the same engine, with its own launcher.
    fs::write(runtime.join("bin/tile"), b"#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(runtime.join("bin/tile"), fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(runtime.join("tile")).unwrap();
    fs::write(
        runtime.join("tile/libsol_block_primary.so"),
        b"fixture guard\n",
    )
    .unwrap();
    fs::copy(
        workspace_root().join("tile-viewer/nsswitch.conf"),
        runtime.join("tile/nsswitch.conf"),
    )
    .unwrap();
    let output = Command::new("python3")
        .current_dir(workspace_root().join("tile-viewer"))
        .args(["-B", "-c", "import sys\nfrom pathlib import Path\nfrom release import launcher\nsys.stdout.buffer.write(launcher(Path(sys.argv[1])))"])
        .arg(&runtime)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", output_text(&output));
    let launcher = root.join("bin/solstone-linux-tile");
    fs::write(&launcher, output.stdout).unwrap();
    fs::set_permissions(launcher, fs::Permissions::from_mode(0o755)).unwrap();
}

fn stage_release_fixture(temp: &Path) -> String {
    let root_name = format!("solstone-linux-{VERSION}-linux-{ARCH}");
    let root = temp.join(&root_name);
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::write(root.join("bin/solstone-linux"), b"fixture-binary\n").unwrap();
    fs::set_permissions(
        root.join("bin/solstone-linux"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    add_window_payload(&root);
    add_journal_payload(&root);
    fs::copy(workspace_root().join("LICENSE"), root.join("LICENSE")).unwrap();
    fs::copy(
        workspace_root().join("packaging/INSTALL-NOTES"),
        root.join("INSTALL-NOTES"),
    )
    .unwrap();
    fs::copy(
        workspace_root().join("RUST_DEPENDENCY_NOTICES.txt"),
        root.join("RUST_DEPENDENCY_NOTICES.txt"),
    )
    .unwrap();
    copy_tree(
        &workspace_root().join("contrib/icons/hicolor"),
        &root.join("share/icons/hicolor"),
    );
    copy_tree(
        &workspace_root().join("packaging/activity-helpers"),
        &root.join("share/solstone-linux/activity-helpers"),
    );

    root_name
}

fn release_fixture(temp: &Path) -> PathBuf {
    archive_tree(temp, &stage_release_fixture(temp))
}

fn archive_tree(temp: &Path, root_name: &str) -> PathBuf {
    let archive = temp.join(format!("{root_name}.tar.gz"));
    let status = Command::new("tar")
        .args(["-czf"])
        .arg(&archive)
        .arg(root_name)
        .current_dir(temp)
        .status()
        .unwrap();
    assert!(status.success());
    archive
}

#[derive(Debug, Eq, PartialEq)]
struct SnapshotEntry {
    mode: u32,
    size: u64,
    modified_ns: i128,
    content_hash: u64,
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, SnapshotEntry> {
    fn visit(root: &Path, path: &Path, entries: &mut BTreeMap<PathBuf, SnapshotEntry>) {
        let metadata = fs::symlink_metadata(path).unwrap();
        let mut hasher = DefaultHasher::new();
        if metadata.is_file() {
            fs::read(path).unwrap().hash(&mut hasher);
        } else if metadata.file_type().is_symlink() {
            fs::read_link(path).unwrap().hash(&mut hasher);
        }
        entries.insert(
            path.strip_prefix(root).unwrap().to_owned(),
            SnapshotEntry {
                mode: metadata.mode(),
                size: metadata.size(),
                modified_ns: i128::from(metadata.mtime()) * 1_000_000_000
                    + i128::from(metadata.mtime_nsec()),
                content_hash: hasher.finish(),
            },
        );
        if metadata.is_dir() {
            let mut children = fs::read_dir(path)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect::<Vec<_>>();
            children.sort();
            for child in children {
                visit(root, &child, entries);
            }
        }
    }

    let mut entries = BTreeMap::new();
    visit(root, root, &mut entries);
    entries
}

fn git_status() -> Vec<u8> {
    Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(workspace_root())
        .output()
        .unwrap()
        .stdout
}

fn write_os_release(path: &Path) {
    fs::write(
        path,
        "ID=ubuntu\nID_LIKE=debian\nVERSION=\"24.04.4 LTS (Noble Numbat)\"\n",
    )
    .unwrap();
}

fn installer_command(archive: &Path, os_release: &Path) -> Command {
    let mut command = Command::new(command_path("bash"));
    command
        .arg(workspace_root().join("scripts/install.sh"))
        .env("SOLSTONE_INSTALL_OS_RELEASE", os_release)
        .arg(archive);
    command
}

fn output_text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

// installer dry-run prints a complete plan while leaving repository and
// isolated user roots byte-, metadata-, and path-identical.
#[test]
fn installer_dry_run_is_write_free() {
    let temp = tempfile::tempdir().unwrap();
    let archive = release_fixture(temp.path());
    let home = temp.path().join("home");
    let xdg_config = temp.path().join("xdg-config");
    let xdg_data = temp.path().join("xdg-data");
    let task_tmp = temp.path().join("tmp");
    let bin = temp.path().join("path");
    for path in [&home, &xdg_config, &xdg_data, &task_tmp, &bin] {
        fs::create_dir_all(path).unwrap();
    }
    let os_release = temp.path().join("os-release");
    write_os_release(&os_release);

    for allowed in ["tar", "gzip", "uname", "grep"] {
        symlink(command_path(allowed), bin.join(allowed)).unwrap();
    }
    let tripwire = temp.path().join("tripwire");
    for forbidden in ["install", "mkdir", "cp", "mv", "chmod", "rm", "sudo"] {
        let stub = bin.join(forbidden);
        fs::write(
            &stub,
            "#!/usr/bin/env bash\nprintf '%s\\n' \"$0\" > \"$TRIPWIRE\"\nexit 97\n",
        )
        .unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let before = snapshot(temp.path());
    let git_before = git_status();
    let output = installer_command(&archive, &os_release)
        .arg("--dry-run")
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("TMPDIR", &task_tmp)
        .env("TRIPWIRE", &tripwire)
        .env("PATH", &bin)
        .output()
        .unwrap();

    assert!(output.status.success(), "{}", output_text(&output));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(&format!("solstone-linux {VERSION} install plan")));
    assert!(!stdout.contains("solstone-linux 24.04.4 LTS (Noble Numbat) install plan"));
    assert!(stdout.contains("install journal window:"));
    assert!(stdout.contains("install binary:"));
    assert!(stdout.contains("install icons:"));
    assert!(stdout.contains("install docs:"));
    assert!(stdout.contains("dry-run: no filesystem changes made"));
    assert!(!tripwire.exists());
    assert_eq!(snapshot(temp.path()), before);
    assert_eq!(git_status(), git_before);
}

// a real portable install writes the expected bytes and executable/data
// modes into an isolated explicit prefix.
#[test]
fn installer_installs_archive_into_prefix() {
    let temp = tempfile::tempdir().unwrap();
    let archive = release_fixture(temp.path());
    let home = temp.path().join("home");
    let prefix = temp.path().join("prefix");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&prefix).unwrap();
    let os_release = temp.path().join("os-release");
    write_os_release(&os_release);

    let output = installer_command(&archive, &os_release)
        .args(["--prefix"])
        .arg(&prefix)
        .env("HOME", &home)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", output_text(&output));
    assert_eq!(
        fs::read(prefix.join("bin/solstone-linux")).unwrap(),
        b"fixture-binary\n"
    );
    assert_eq!(
        fs::metadata(prefix.join("bin/solstone-linux"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
    let launcher = prefix.join("bin/solstone-linux-journal");
    let slot_bin = launcher.canonicalize().unwrap();
    assert!(launcher.is_symlink());
    assert!(slot_bin.starts_with(prefix.join("lib/solstone-linux/journal")));
    assert!(
        Command::new(&launcher)
            .arg("--verify-runtime")
            .status()
            .unwrap()
            .success()
    );
    let tile = prefix.join("bin/solstone-linux-tile");
    assert!(tile.is_symlink());
    assert_eq!(
        tile.canonicalize().unwrap().parent(),
        slot_bin.parent(),
        "the tile launcher shares the journal window's slot"
    );
    assert!(
        Command::new(&tile)
            .arg("--verify-runtime")
            .status()
            .unwrap()
            .success()
    );
    let runtime = slot_bin
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("opt/solstone-webkit");
    fs::write(runtime.join("licenses/sources"), b"changed notice").unwrap();
    assert!(
        !Command::new(&tile)
            .arg("--verify-runtime")
            .status()
            .unwrap()
            .success()
    );
    assert!(
        !Command::new(&launcher)
            .arg("--verify-runtime")
            .status()
            .unwrap()
            .success()
    );
    let icon = prefix.join("share/icons/hicolor/scalable/apps/solstone-observer.svg");
    assert!(icon.is_file());
    assert_eq!(
        fs::metadata(icon).unwrap().permissions().mode() & 0o777,
        0o644
    );
    assert!(prefix.join("share/doc/solstone-linux/LICENSE").is_file());
    assert!(
        prefix
            .join("share/doc/solstone-linux/INSTALL-NOTES")
            .is_file()
    );
    let notices_path = prefix.join("share/doc/solstone-linux/RUST_DEPENDENCY_NOTICES.txt");
    assert!(notices_path.is_file());
    assert_eq!(
        fs::read(&notices_path).unwrap(),
        fs::read(workspace_root().join("RUST_DEPENDENCY_NOTICES.txt")).unwrap()
    );
    assert_eq!(
        fs::metadata(&notices_path).unwrap().permissions().mode() & 0o777,
        0o644
    );
    let ofl_path = prefix.join("share/doc/solstone-linux/Comfortaa-OFL.txt");
    assert!(ofl_path.is_file());
    assert_eq!(
        fs::read(&ofl_path).unwrap(),
        fs::read(workspace_root().join("crates/solstone-linux-window/assets/Comfortaa-OFL.txt"))
            .unwrap()
    );
    assert_eq!(
        fs::metadata(&ofl_path).unwrap().permissions().mode() & 0o777,
        0o644
    );
}

// a real install merges its icons into the shared hicolor theme without
// modifying unrelated application icons or the theme index.
#[test]
fn installer_preserves_foreign_hicolor_files() {
    let temp = tempfile::tempdir().unwrap();
    let archive = release_fixture(temp.path());
    let home = temp.path().join("home");
    let prefix = temp.path().join("prefix");
    let hicolor = prefix.join("share/icons/hicolor");
    let foreign_icon = hicolor.join("48x48/apps/unrelated-app.png");
    let index_theme = hicolor.join("index.theme");
    fs::create_dir_all(foreign_icon.parent().unwrap()).unwrap();
    fs::write(&foreign_icon, b"foreign-icon-bytes\n").unwrap();
    fs::write(&index_theme, b"foreign-theme-index\n").unwrap();
    fs::create_dir_all(&home).unwrap();
    let os_release = temp.path().join("os-release");
    write_os_release(&os_release);

    let output = installer_command(&archive, &os_release)
        .args(["--prefix"])
        .arg(&prefix)
        .env("HOME", &home)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", output_text(&output));
    assert_eq!(fs::read(&foreign_icon).unwrap(), b"foreign-icon-bytes\n");
    assert_eq!(fs::read(&index_theme).unwrap(), b"foreign-theme-index\n");
    assert!(
        hicolor
            .join("scalable/apps/solstone-observer.svg")
            .is_file()
    );
    assert!(hicolor.join("48x48/apps/solstone-observer.png").is_file());
}

#[test]
fn installer_rejects_archive_missing_dependency_notices() {
    let temp = tempfile::tempdir().unwrap();
    let root_name = stage_release_fixture(temp.path());
    fs::remove_file(
        temp.path()
            .join(&root_name)
            .join("RUST_DEPENDENCY_NOTICES.txt"),
    )
    .unwrap();
    let archive = archive_tree(temp.path(), &root_name);

    let home = temp.path().join("home");
    let prefix = temp.path().join("prefix");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&prefix).unwrap();
    let os_release = temp.path().join("os-release");
    write_os_release(&os_release);

    let before = snapshot(temp.path());

    let output = installer_command(&archive, &os_release)
        .args(["--prefix"])
        .arg(&prefix)
        .env("HOME", &home)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("archive is missing") && stderr.contains("RUST_DEPENDENCY_NOTICES.txt"),
        "expected missing notice error, actual: {stderr}"
    );
    assert_eq!(snapshot(temp.path()), before);
}

// an archive built for the other architecture is refused by name before
// anything is read or written.
#[test]
fn installer_rejects_archive_for_another_architecture() {
    let temp = tempfile::tempdir().unwrap();
    let archive = release_fixture(temp.path());
    let other = if ARCH == "aarch64" {
        "x86_64"
    } else {
        "aarch64"
    };
    let foreign = temp
        .path()
        .join(format!("solstone-linux-{VERSION}-linux-{other}.tar.gz"));
    fs::rename(&archive, &foreign).unwrap();
    let home = temp.path().join("home");
    let prefix = temp.path().join("prefix");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&prefix).unwrap();
    let os_release = temp.path().join("os-release");
    write_os_release(&os_release);

    let before = snapshot(temp.path());

    let output = installer_command(&foreign, &os_release)
        .args(["--prefix"])
        .arg(&prefix)
        .env("HOME", &home)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&format!(
            "this archive is for {other}, but this computer is {ARCH}"
        )),
        "expected architecture refusal, actual: {stderr}"
    );
    assert_eq!(snapshot(temp.path()), before);
}

#[cfg(feature = "full-tests")]
#[test]
fn journal_launcher_disables_webkit_gst_gl_sink_in_portable_and_fixed_layouts() {
    let temp = tempfile::tempdir_in("/var/tmp").unwrap();
    let root = temp.path().join("prefix");
    let runtime = root.join("opt/solstone-webkit");
    fs::create_dir_all(runtime.join("bin")).unwrap();
    fs::create_dir_all(runtime.join("licenses")).unwrap();
    fs::create_dir_all(root.join("bin")).unwrap();
    let home = temp.path().join("home");
    let state = temp.path().join("state");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&state).unwrap();

    let viewer = runtime.join("bin/journal");
    fs::write(
        &viewer,
        b"#!/bin/sh\nprintf '%s\\n' \"${WEBKIT_GST_DISABLE_GL_SINK-UNSET}\"\n",
    )
    .unwrap();
    fs::set_permissions(&viewer, fs::Permissions::from_mode(0o755)).unwrap();
    let sources = b"fixture engine source notice\n";
    fs::write(runtime.join("licenses/sources"), sources).unwrap();
    add_carried_files(&runtime);
    let inventory = serde_json::json!({
        "webkit": "fixture",
        "files": {"licenses/sources": format!("{:x}", Sha256::digest(sources))}
    });
    fs::write(runtime.join("runtime.json"), inventory.to_string()).unwrap();

    let generate = || {
        Command::new("python3")
        .current_dir(workspace_root().join("journal-viewer"))
        .args([
            "-B",
            "-c",
            "import sys\nfrom pathlib import Path\nfrom release import launcher\nsys.stdout.write(launcher(Path(sys.argv[1])))",
        ])
        .arg(&runtime)
        .output()
        .unwrap()
    };
    let generated = generate();
    assert!(generated.status.success(), "{}", output_text(&generated));
    let launcher = root.join("bin/solstone-linux-journal");
    fs::write(&launcher, &generated.stdout).unwrap();
    fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();

    // A withdrawn generation must fail the non-mutating check before
    // touching the loader or reporting any sandbox problem.
    let floor_dir = state.join("solstone-linux/journal-window");
    fs::create_dir_all(&floor_dir).unwrap();
    let floor = floor_dir.join("minimum-generation");
    fs::write(&floor, b"2147483648\n").unwrap();
    let rejected = Command::new(&launcher)
        .arg("--check")
        .env("XDG_STATE_HOME", &state)
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(1));
    assert!(rejected.stdout.is_empty() && rejected.stderr.is_empty());
    assert!(!floor_dir.join("lock").exists());
    assert_eq!(fs::read(&floor).unwrap(), b"2147483648\n");
    fs::remove_file(floor).unwrap();

    // 1) Portable layout ($root != /opt/solstone-webkit -> bwrap branch). It needs
    // the host's own helpers, and refuses to start the viewer without them.
    let host_has_helpers = Path::new("/usr/bin/xdg-dbus-proxy").exists();
    for ambient in [None, Some("0")] {
        let mut cmd = Command::new(&launcher);
        cmd.env("HOME", &home)
            .env("XDG_STATE_HOME", &state)
            .env_remove("WEBKIT_GST_DISABLE_GL_SINK");
        if let Some(value) = ambient {
            cmd.env("WEBKIT_GST_DISABLE_GL_SINK", value);
        }
        let output = cmd.output().unwrap();
        if !host_has_helpers {
            assert_eq!(output.status.code(), Some(1), "{}", output_text(&output));
            assert!(output.stdout.is_empty(), "{}", output_text(&output));
            eprintln!("skipped the portable GL sink check: this host has no xdg-dbus-proxy");
            continue;
        }
        assert!(
            output.status.success(),
            "portable launcher failed (ambient={ambient:?}): {}",
            output_text(&output)
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "1\n",
            "portable launcher must pass WEBKIT_GST_DISABLE_GL_SINK=1 (ambient={ambient:?})"
        );
    }

    // 2) Fixed system layout (/usr/bin/solstone-linux-journal + /opt/solstone-webkit).
    // Build a shadow /usr/bin whose bwrap fails loud (exit 99), proving the fixed
    // exec branch runs without relying on any system-installed package.
    let shadow = temp.path().join("shadow-usr-bin");
    fs::create_dir_all(&shadow).unwrap();
    for entry in fs::read_dir("/usr/bin").unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == "solstone-linux-journal" || name == "bwrap" || name == "xdg-dbus-proxy" {
            continue;
        }
        symlink(
            Path::new("/tmp/host-usr-bin").join(&name),
            shadow.join(&name),
        )
        .unwrap();
    }
    let proxy = shadow.join("xdg-dbus-proxy");
    fs::write(&proxy, b"#!/bin/sh\nexit 99\n").unwrap();
    fs::set_permissions(&proxy, fs::Permissions::from_mode(0o755)).unwrap();
    // Use a linked executable for ldd. A stale display name must not be
    // diagnosed as a sandbox refusal, even on a system with both helpers.
    let saved = fs::read(&viewer).unwrap();
    fs::copy("/usr/bin/true", &viewer).unwrap();
    let check = generate();
    assert!(check.status.success());
    fs::write(&launcher, check.stdout).unwrap();
    let path = temp.path().join("wayland-1");
    let _socket = std::os::unix::net::UnixListener::bind(&path).unwrap();
    symlink("/tmp/host-usr-bin/bwrap", shadow.join("bwrap")).unwrap();
    let mut cmd = Command::new("/usr/bin/bwrap");
    cmd.args([
        "--dev-bind",
        "/",
        "/",
        "--tmpfs",
        "/tmp",
        "--ro-bind",
        "/usr/bin",
        "/tmp/host-usr-bin",
        "--ro-bind",
    ])
    .arg(&shadow)
    .args(["/usr/bin", "--"])
    .arg(&launcher)
    .arg("--check")
    .env_remove("DISPLAY")
    .env("WAYLAND_DISPLAY", "wayland-1")
    .env("XDG_RUNTIME_DIR", temp.path())
    .env("XDG_STATE_HOME", &state);
    let active = cmd.output().unwrap();
    assert!(active.status.success(), "{}", output_text(&active));
    fs::remove_file(path).unwrap();
    let stale = cmd.output().unwrap();
    assert_eq!(stale.status.code(), Some(4));
    assert!(stale.stdout.is_empty());
    fs::write(&viewer, saved).unwrap();
    fs::write(&launcher, &generated.stdout).unwrap();
    fs::remove_file(shadow.join("bwrap")).unwrap();
    let trap_bwrap = shadow.join("bwrap");
    fs::write(&trap_bwrap, b"#!/bin/sh\nexit 99\n").unwrap();
    fs::set_permissions(&trap_bwrap, fs::Permissions::from_mode(0o755)).unwrap();
    let shadow_launcher = shadow.join("solstone-linux-journal");
    fs::write(&shadow_launcher, &generated.stdout).unwrap();
    fs::set_permissions(&shadow_launcher, fs::Permissions::from_mode(0o755)).unwrap();

    for (ambient, has_proxy) in [(None, true), (Some("0"), true), (None, false)] {
        if !has_proxy {
            fs::remove_file(&proxy).unwrap();
        }
        let mut cmd = Command::new("/usr/bin/bwrap");
        cmd.args([
            "--ro-bind",
            "/",
            "/",
            "--dev-bind",
            "/dev",
            "/dev",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
            "--ro-bind",
            "/usr/bin",
            "/tmp/host-usr-bin",
            "--tmpfs",
            "/opt",
            "--ro-bind",
        ])
        .arg(&runtime)
        .arg("/opt/solstone-webkit")
        .arg("--ro-bind")
        .arg(&shadow)
        .arg("/usr/bin")
        .arg("--bind")
        .arg(&state)
        .arg(&state)
        .arg("/usr/bin/solstone-linux-journal")
        .env("HOME", &home)
        .env("XDG_STATE_HOME", &state)
        .env_remove("WEBKIT_GST_DISABLE_GL_SINK");
        if let Some(value) = ambient {
            cmd.env("WEBKIT_GST_DISABLE_GL_SINK", value);
        }
        let output = cmd.output().unwrap();
        if !has_proxy {
            // WebKit would abort without it, so the viewer must not start.
            assert_eq!(output.status.code(), Some(1), "{}", output_text(&output));
            assert!(output.stdout.is_empty(), "{}", output_text(&output));
            continue;
        }
        assert!(
            output.status.success(),
            "fixed-layout launcher failed (ambient={ambient:?}): {}",
            output_text(&output)
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "1\n",
            "fixed-layout launcher must pass WEBKIT_GST_DISABLE_GL_SINK=1 (ambient={ambient:?})"
        );
    }
}

#[cfg(feature = "full-tests")]
fn write_tile_launcher(runtime: &Path, launcher: &Path) {
    let generated = Command::new("python3")
        .current_dir(workspace_root().join("tile-viewer"))
        .args([
            "-B",
            "-c",
            "import sys\nfrom pathlib import Path\nfrom release import launcher\nsys.stdout.buffer.write(launcher(Path(sys.argv[1])))",
        ])
        .arg(runtime)
        .output()
        .unwrap();
    assert!(generated.status.success(), "{}", output_text(&generated));
    fs::write(launcher, &generated.stdout).unwrap();
    fs::set_permissions(launcher, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(feature = "full-tests")]
#[test]
fn a_tile_check_names_every_library_the_loader_cannot_find() {
    let temp = tempfile::tempdir_in("/var/tmp").unwrap();
    let root = temp.path().join("prefix");
    let runtime = root.join("opt/solstone-webkit");
    for directory in ["bin", "tile", "licenses"] {
        fs::create_dir_all(runtime.join(directory)).unwrap();
    }
    fs::create_dir_all(root.join("bin")).unwrap();
    let source = temp.path().join("stub.c");
    fs::write(&source, "int main(void) { return 0; }\n").unwrap();
    let part = temp.path().join("part.c");
    fs::write(&part, "int sol_stub_part(void) { return 0; }\n").unwrap();
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    let build = |arguments: &[&std::ffi::OsStr]| {
        let made = Command::new(&cc).args(arguments).output().unwrap();
        assert!(made.status.success(), "{}", output_text(&made));
    };
    let shared = |name: &str, output: &Path| {
        build(&[
            "-shared".as_ref(),
            "-fPIC".as_ref(),
            format!("-Wl,-soname,{name}").as_ref(),
            "-o".as_ref(),
            output.as_ref(),
            part.as_ref(),
        ]);
    };
    shared(
        "libsol_block_primary.so",
        &runtime.join("tile/libsol_block_primary.so"),
    );
    // Linked here, and nowhere the loader looks.
    let (one, two) = (temp.path().join("one.so"), temp.path().join("two.so"));
    shared("libsolone.so.1", &one);
    shared("libsoltwo.so.1", &two);
    build(&[
        "-Wl,--no-as-needed".as_ref(),
        "-o".as_ref(),
        runtime.join("bin/tile").as_ref(),
        source.as_ref(),
        one.as_ref(),
        two.as_ref(),
    ]);
    fs::copy(
        workspace_root().join("tile-viewer/nsswitch.conf"),
        runtime.join("tile/nsswitch.conf"),
    )
    .unwrap();
    let sources = b"fixture engine source notice\n";
    fs::write(runtime.join("licenses/sources"), sources).unwrap();
    add_carried_files(&runtime);
    let inventory = serde_json::json!({
        "webkit": "fixture",
        "files": {"licenses/sources": format!("{:x}", Sha256::digest(sources))}
    });
    fs::write(runtime.join("runtime.json"), inventory.to_string()).unwrap();
    let launcher = root.join("bin/solstone-linux-tile");
    write_tile_launcher(&runtime, &launcher);

    let check = Command::new(&launcher)
        .arg("--check")
        .env("XDG_STATE_HOME", temp.path())
        .output()
        .unwrap();
    // The computer that runs this may lack bwrap or refuse its sandbox. Those have
    // lines of their own.
    let named = String::from_utf8_lossy(&check.stdout);
    assert!(!named.lines().any(|line| line == "blocked"));
    let named: Vec<_> = named
        .lines()
        .filter(|line| line.contains("libsol"))
        .collect();
    assert_eq!(
        named,
        ["missing libsolone.so.1", "missing libsoltwo.so.1"],
        "{}",
        output_text(&check)
    );
    assert!(!check.status.success());
}

#[cfg(feature = "full-tests")]
#[test]
fn tile_launcher_disables_webkit_gst_gl_sink_under_worst_case_argv() {
    let temp = tempfile::tempdir_in("/var/tmp").unwrap();
    let root = temp.path().join("prefix");
    let runtime = root.join("opt/solstone-webkit");
    fs::create_dir_all(runtime.join("bin")).unwrap();
    fs::create_dir_all(runtime.join("tile")).unwrap();
    fs::create_dir_all(runtime.join("licenses")).unwrap();
    fs::create_dir_all(root.join("bin")).unwrap();
    let state = temp.path().join("state");
    fs::create_dir_all(&state).unwrap();

    let tile_src = temp.path().join("stub_tile.c");
    fs::write(
        &tile_src,
        r#"#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(int argc, char **argv) {
    const char expected[] = "hosts: files dns\n";
    char content[sizeof expected];
    FILE *resolver = fopen("/etc/nsswitch.conf", "rb");
    if (!resolver || fread(content, 1, sizeof content, resolver) != sizeof expected - 1 ||
        ferror(resolver) || memcmp(content, expected, sizeof expected - 1)) return 42;
    fclose(resolver);
    const char *v = getenv("WEBKIT_GST_DISABLE_GL_SINK");
    if (argc == 2 && strcmp(argv[1], "--probe") == 0) {
        if (v && strcmp(v, "1") == 0) {
            puts("sealed");
            return 0;
        }
        puts("missing");
        return 1;
    }
    printf("%s\n", v ? v : "UNSET");
    return 0;
}
"#,
    )
    .unwrap();
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    let tile_bin = runtime.join("bin/tile");
    let cc_tile = Command::new(&cc)
        .args(["-O2", "-o"])
        .arg(&tile_bin)
        .arg(&tile_src)
        .output()
        .unwrap();
    assert!(cc_tile.status.success(), "{}", output_text(&cc_tile));

    let guard_src = temp.path().join("stub_guard.c");
    fs::write(&guard_src, "int sol_stub_guard(void) { return 0; }\n").unwrap();
    let guard_so = runtime.join("tile/libsol_block_primary.so");
    let cc_guard = Command::new(&cc)
        .args(["-shared", "-fPIC", "-o"])
        .arg(&guard_so)
        .arg(&guard_src)
        .output()
        .unwrap();
    assert!(cc_guard.status.success(), "{}", output_text(&cc_guard));

    fs::copy(
        workspace_root().join("tile-viewer/nsswitch.conf"),
        runtime.join("tile/nsswitch.conf"),
    )
    .unwrap();
    let sources = b"fixture engine source notice\n";
    fs::write(runtime.join("licenses/sources"), sources).unwrap();
    add_carried_files(&runtime);
    let inventory = serde_json::json!({
        "webkit": "fixture",
        "files": {"licenses/sources": format!("{:x}", Sha256::digest(sources))}
    });
    fs::write(runtime.join("runtime.json"), inventory.to_string()).unwrap();

    let launcher = root.join("bin/solstone-linux-tile");
    write_tile_launcher(&runtime, &launcher);

    let uid = rustix::process::getuid().as_raw();
    let run_dir = format!("/run/user/{uid}");
    let driver = r#"
import os, socket, subprocess, sys
launcher, state_dir, run_dir, ambient, layout = sys.argv[1:]
def check_layout():
    if layout == "host":
        return
    path = "/etc/nsswitch.conf"
    if layout == "regular":
        assert not os.path.islink(path)
    else:
        assert os.readlink(path) == "/etc/authselect/" + layout
    with open(path) as f:
        assert f.read() == "hosts: files\n"
check_layout()
sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
sock.bind("/tmp/.X11-unix/X99")
sock.listen(1)
xauth = "/tmp/test-xauth"
with open(xauth, "wb") as f:
    f.write(b"cookie")
env = {
    "XDG_RUNTIME_DIR": run_dir,
    "XDG_STATE_HOME": state_dir,
    "DISPLAY": ":99",
    "XAUTHORITY": xauth,
    "LANG": "en_US.UTF-8",
    "LC_ALL": "en_US.UTF-8",
    "LC_MESSAGES": "en_US.UTF-8",
    "LC_CTYPE": "en_US.UTF-8",
    "XDG_SESSION_TYPE": "x11",
    "XDG_CURRENT_DESKTOP": "KDE",
    "GTK_THEME": "Adwaita",
}
if ambient != "UNSET":
    env["WEBKIT_GST_DISABLE_GL_SINK"] = ambient
subprocess.run([launcher, "--verify-runtime"], env=env, check=True)
no_display = subprocess.run([launcher, "--check"], env={**env, "DISPLAY": ""}, capture_output=True, text=True)
assert no_display.returncode == (3 if layout == "nsswitch.conf.extra" else 4) and not no_display.stdout, no_display
check = subprocess.run([launcher, "--check"], env=env, capture_output=True, text=True)
opened = subprocess.run([launcher], env=env, capture_output=True, text=True)
sock.close()
print(f"check={check.returncode} open_rc={opened.returncode} open_out={opened.stdout.strip()}")
check_layout()
if layout == "nsswitch.conf.extra":
    assert check.returncode == opened.returncode == 3 and not opened.stdout
elif check.returncode != 0 or opened.returncode != 0 or opened.stdout.strip() != "1":
    sys.exit(1)
"#;

    let host_resolver = temp.path().join("host-resolver");
    fs::write(&host_resolver, "hosts: files\n").unwrap();
    for (layout, ambient) in [
        ("regular", "UNSET"),
        ("nsswitch.conf", "UNSET"),
        ("nsswitch.conf.extra", "UNSET"),
        ("host", "UNSET"),
        ("host", "0"),
    ] {
        let mut sandbox = Command::new("/usr/bin/bwrap");
        sandbox
            .args([
                "--ro-bind",
                "/",
                "/",
                "--dev-bind",
                "/dev",
                "/dev",
                "--proc",
                "/proc",
                "--tmpfs",
                "/run",
                "--dir",
                &run_dir,
                "--tmpfs",
                "/tmp",
                "--dir",
                "/tmp/.X11-unix",
                "--bind",
            ])
            .arg(&state)
            .arg(&state);
        if layout != "host" {
            sandbox.args([
                "--tmpfs",
                "/etc",
                "--ro-bind",
                "/etc/passwd",
                "/etc/passwd",
                "--ro-bind",
                "/etc/group",
                "/etc/group",
                "--ro-bind",
                "/etc/ld.so.cache",
                "/etc/ld.so.cache",
            ]);
            if layout == "regular" {
                sandbox
                    .arg("--ro-bind")
                    .arg(&host_resolver)
                    .arg("/etc/nsswitch.conf");
            } else {
                for file in ["nsswitch.conf", "nsswitch.conf.extra"] {
                    sandbox
                        .arg("--ro-bind")
                        .arg(&host_resolver)
                        .arg(format!("/etc/authselect/{file}"));
                }
                sandbox
                    .arg("--symlink")
                    .arg(format!("/etc/authselect/{layout}"))
                    .arg("/etc/nsswitch.conf");
            }
        }
        let output = sandbox
            .args(["--", "python3", "-E", "-c", driver])
            .arg(&launcher)
            .arg(&state)
            .arg(&run_dir)
            .arg(ambient)
            .arg(layout)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "tile launcher worst-case argv test failed (layout={layout}, ambient={ambient}): {}",
            output_text(&output)
        );
    }
}
