// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! One explicit OS request for a verified copy of the service package.
//! The package manager's result is never a window readiness check.

use super::{LAUNCHER, admit_launcher, copy_checked, digest, installed, invalid, regular, require};
use minisign::PublicKey;
use rustix::fs::{MemfdFlags, SealFlags, fcntl_add_seals, fcntl_get_seals, memfd_create};
use rustix::process::{geteuid, getuid};
use solstone_core_installed_payload::platform_pin;
use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::Path;
use std::process::{Child, Command, Stdio};

pub(super) const PACKAGE: &str = "share/solstone-linux/window-service.deb";
const LIMIT: u64 = 16 * 1024 * 1024;

pub struct Setup {
    pub(super) package: File,
    initiator: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Cancelled,
    Unavailable,
    Failed,
    CheckWindows,
}

fn identity(uid: u32, effective: u32) -> io::Result<u32> {
    require(uid >= 1000 && uid == effective && uid != 65534 && uid <= i32::MAX as u32)?;
    Ok(uid)
}

fn account() -> io::Result<u32> {
    identity(getuid().as_raw(), geteuid().as_raw())
}

impl Setup {
    /// Verify locally. No OS prompt, executable or package manager is started.
    pub fn prepare(wrapper: &Path) -> io::Result<Self> {
        Self::from_tree(wrapper, &platform_pin().map_err(|_| invalid())?, account()?)
    }

    pub(super) fn from_tree(wrapper: &Path, key: &PublicKey, initiator: u32) -> io::Result<Self> {
        let (root, _, signed) = installed(wrapper, key)?;
        let [entry] = signed.setup.as_slice() else {
            return Err(invalid());
        };
        require(
            entry.kind == "file"
                && (1..=LIMIT).contains(&entry.size)
                && entry.sha256.as_deref().is_some_and(digest),
        )?;
        let read = |item: &super::Entry| {
            let f = regular(&root, &format!("{}/{}", signed.version_dir, item.path))?;
            require(f.metadata()?.len() == item.size)?;
            Ok::<_, io::Error>(f)
        };
        let launcher = signed.files.get(LAUNCHER).ok_or_else(invalid)?;
        let mut source = read(launcher)?;
        let mut text = Vec::new();
        copy_checked(&mut source, &mut text, launcher)?;
        require(source.read(&mut [0])? == 0)?;
        admit_launcher(&text)?;

        let mut package = File::from(memfd_create(
            "window-service.deb",
            MemfdFlags::ALLOW_SEALING | MemfdFlags::CLOEXEC,
        )?);
        require(io::copy(&mut read(entry)?.take(entry.size + 1), &mut package)? == entry.size)?;
        let seals = SealFlags::WRITE | SealFlags::GROW | SealFlags::SHRINK | SealFlags::SEAL;
        fcntl_add_seals(&package, seals)?;
        require(
            fcntl_get_seals(&package)?.contains(seals) && package.metadata()?.len() == entry.size,
        )?;
        package.rewind()?;
        copy_checked(&mut package, &mut io::sink(), entry)?;
        package.rewind()?;
        Ok(Self { package, initiator })
    }

    /// Independent read position for dpkg-deb to report the sealed version.
    pub fn package_reader(&self) -> io::Result<File> {
        use std::os::fd::AsRawFd;
        File::open(format!("/proc/self/fd/{}", self.package.as_raw_fd()))
    }

    fn command(self, uid: u32) -> io::Result<Command> {
        require(uid == self.initiator)?;
        let mut cmd = Command::new("/usr/bin/pkexec");
        cmd.env_clear()
            .current_dir("/")
            .args([
                "--disable-internal-agent",
                "/usr/bin/dpkg",
                "--refuse-downgrade",
                "--install",
                "/proc/self/fd/0",
            ])
            .stdin(self.package)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(cmd)
    }

    /// Call only on explicit consent, off the UI thread. Authorization is
    /// handled entirely by the system's graphical agent.
    pub fn authorize(self) -> io::Result<Authorization> {
        let mut cmd = self.command(account()?)?;
        match cmd.spawn() {
            Ok(child) => Ok(Authorization::Pending(Pending(child))),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
                ) =>
            {
                Ok(Authorization::Finished(Outcome::Unavailable))
            }
            Err(e) => Err(e),
        }
    }
}

pub enum Authorization {
    Finished(Outcome),
    Pending(Pending),
}

/// Give the UI's child watch sole responsibility for reaping the OS
/// transaction. Never interrupt a package manager or wait on a UI thread.
pub struct Pending(Child);

impl Pending {
    pub fn id(&self) -> i32 {
        self.0.id() as i32
    }

    pub fn finished(&self, status: i32) -> Outcome {
        use std::os::unix::process::ExitStatusExt;
        outcome(std::process::ExitStatus::from_raw(status).code())
    }
}

fn outcome(code: Option<i32>) -> Outcome {
    match code {
        Some(0) => Outcome::CheckWindows,
        Some(126) => Outcome::Cancelled,
        Some(127) => Outcome::Unavailable,
        _ => Outcome::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_initiating_account_can_request_graphical_install() {
        for (real, effective) in [(0, 0), (1001, 0), (0, 1001), (1001, 1002), (65534, 65534)] {
            assert!(identity(real, effective).is_err());
        }
        let setup = || Setup {
            package: File::open("/dev/null").unwrap(),
            initiator: identity(1001, 1001).unwrap(),
        };
        assert!(setup().command(1002).is_err());
        let cmd = setup().command(1001).unwrap();
        assert_eq!(cmd.get_program(), "/usr/bin/pkexec");
        assert!(cmd.get_args().eq([
            "--disable-internal-agent",
            "/usr/bin/dpkg",
            "--refuse-downgrade",
            "--install",
            "/proc/self/fd/0"
        ]));
        assert_eq!(cmd.get_envs().count(), 0);
        assert_eq!(outcome(Some(0)), Outcome::CheckWindows);
        assert_eq!(outcome(Some(126)), Outcome::Cancelled);
        assert_eq!(outcome(Some(127)), Outcome::Unavailable);
        for code in [None, Some(1), Some(2)] {
            assert_eq!(outcome(code), Outcome::Failed);
        }
    }
}
