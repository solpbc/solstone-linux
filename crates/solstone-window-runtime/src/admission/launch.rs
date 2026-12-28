// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::{BASE, PROGRAM, Role, Service, unprivileged};
use crate::{channel, display, require};
use rustix::fs::{Mode, OFlags, openat};
use rustix::mount::{UnmountFlags, mount_bind, unmount};
use std::fs::{self, File, Permissions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

const DISPLAYS: &str = "/run/solstone-displays";

fn pin_display(dir: &File, number: u8, uid: u32) -> io::Result<File> {
    require(number < 100)?;
    // One generated component only. O_PATH with NOFOLLOW opens a link itself,
    // which must then fail the socket check. RestrictSUIDSGID excludes openat2.
    let socket = File::from(openat(
        dir,
        format!("X{number}"),
        OFlags::PATH | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    )?);
    let m = socket.metadata()?;
    require(
        m.dev() == dir.metadata()?.dev()
            && m.file_type().is_socket()
            && (m.uid() == uid || m.uid() == 0),
    )?;
    Ok(socket)
}

fn bind_display(number: u8, uid: u32) -> io::Result<()> {
    let dir = File::open(DISPLAYS)?;
    let meta = dir.metadata()?;
    require(meta.is_dir() && meta.uid() == 0 && meta.mode() & 0o1000 != 0)?;
    let socket = pin_display(&dir, number, uid)?;
    drop(dir);
    let private = "/tmp/.X11-unix";
    fs::create_dir(private)?;
    fs::set_permissions(private, Permissions::from_mode(0o755))?;
    let target = format!("{private}/X{number}");
    File::create_new(&target)?;
    mount_bind(format!("/proc/self/fd/{}", socket.as_raw_fd()), &target)?;
    require(fs::metadata(&target)?.ino() == socket.metadata()?.ino())?;
    drop(socket);
    unmount(DISPLAYS, UnmountFlags::empty())?;
    Ok(())
}

impl Service {
    fn namespace_init(self) -> io::Result<()> {
        require(std::process::id() == 1)
    }

    pub fn activate(self) -> io::Result<()> {
        self.namespace_init()?;
        let number = self.admit()?;
        bind_display(number, self.owner.uid)?;
        mount_bind(format!("{BASE}/tree"), "/opt/solstone-webkit")?;
        if self.role == Role::Tile {
            mount_bind(
                "/opt/solstone-webkit/tile/nsswitch.conf",
                "/etc/nsswitch.conf",
            )?;
        }
        unmount(BASE, UnmountFlags::empty())?;
        let uid = self.owner.uid.to_string();
        let gid = self.owner.gid.to_string();
        Err(Command::new("/usr/bin/setpriv")
            .env_clear()
            .args([
                "--reuid",
                &uid,
                "--regid",
                &gid,
                "--clear-groups",
                "--bounding-set=-all",
                "--no-new-privs",
                PROGRAM,
                "host",
                &number.to_string(),
                match self.role {
                    Role::Tile => "tile",
                    Role::Journal => "journal",
                },
                &uid,
                &gid,
                &self.verifier.uid.to_string(),
                &self.verifier.gid.to_string(),
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .exec())
    }

    pub fn activate_255(self) -> io::Result<()> {
        require(std::process::id() > 1)?;
        let number = self.admit()?;
        bind_display(number, self.owner.uid)?;
        Err(Command::new("/usr/bin/python3")
            .env_clear()
            .args([
                "-IS",
                "/usr/lib/solstone-windows/v1/legacy.py",
                "outer",
                &number.to_string(),
                match self.role {
                    Role::Tile => "tile",
                    Role::Journal => "journal",
                },
                &self.owner.uid.to_string(),
                &self.owner.gid.to_string(),
                &self.verifier.uid.to_string(),
                &self.verifier.gid.to_string(),
            ])
            .stdout(Stdio::null())
            .exec())
    }

    pub fn host(self, number: u8, legacy: bool) -> io::Result<()> {
        if legacy {
            require(std::process::id() > 1 && fs::read_to_string("/proc/1/comm")? == "bwrap\n")?;
        } else {
            self.namespace_init()?;
        }
        require(
            number < 100 && unprivileged(&fs::read_to_string("/proc/self/status")?, self.owner),
        )?;
        let transport = UnixStream::from(rustix::io::dup(io::stdin())?);
        let window = channel::handoff(transport)?;
        display::launch(window, number, self.role, legacy)
    }
}

#[cfg(all(test, feature = "full-tests"))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;
    #[test]
    fn pinned_display_survives_replacement_without_following_links() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("X1");
        let socket = UnixListener::bind(&path).unwrap();
        let dir = File::open(temp.path()).unwrap();
        let uid = rustix::process::getuid().as_raw();
        let chosen = pin_display(&dir, 1, uid).unwrap();
        let original = path.metadata().unwrap().ino();
        if uid != 0 {
            assert!(pin_display(&dir, 1, uid + 1).is_err());
        }
        fs::rename(&path, temp.path().join("X2")).unwrap();
        symlink("X2", &path).unwrap();
        assert!(pin_display(&dir, 1, uid).is_err());
        fs::remove_file(&path).unwrap();
        fs::write(path, b"file").unwrap();
        assert!(pin_display(&dir, 1, uid).is_err());
        assert_eq!(chosen.metadata().unwrap().ino(), original);
        drop(socket);
    }
}
