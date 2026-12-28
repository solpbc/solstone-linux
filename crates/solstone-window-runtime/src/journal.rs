// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! A journal uses the actual Unix stream for both commands and reservation
//! descriptors. The kernel identifies its host through that same stream.
use crate::{display, invalid, require};
use nix::sys::socket::{getsockopt, sockopt::PeerPidfd};
use rustix::event::{PollFd, PollFlags, poll};
use rustix::process::{Signal, getuid, pidfd_send_signal};
use std::collections::BTreeMap;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

type Settings = BTreeMap<String, String>;

const DATA: &str = "SOLSTONE_JOURNAL_DATA_DIR";
const CACHE: &str = "SOLSTONE_JOURNAL_CACHE_DIR";
const TEXT: &[&str] = &[
    "SOLSTONE_JOURNAL_LANGUAGE",
    "SOLSTONE_JOURNAL_NEW_NAME",
    "SOLSTONE_JOURNAL_OFFLINE",
    "SOLSTONE_JOURNAL_RETRY",
    "SOLSTONE_JOURNAL_LEAVE_FULL_SCREEN",
    "SOLSTONE_JOURNAL_TITLE",
];

fn validate(settings: &Settings) -> io::Result<()> {
    require(settings.contains_key("HOME"))?;
    if let Some(data) = settings.get(DATA) {
        require(Some(data) != settings.get(CACHE))?;
    }
    require(settings.contains_key(DATA) == settings.contains_key(CACHE))?;
    for (key, value) in settings {
        require(value.len() <= 4096 && !value.contains('\0'))?;
        match key.as_str() {
            "HOME" | "XDG_STATE_HOME" | DATA | CACHE => require(
                value.starts_with("/home/")
                    && value
                        .split('/')
                        .skip(1)
                        .all(|v| !matches!(v, "" | "." | "..")),
            )?,
            "SOLSTONE_JOURNAL_RESERVE" | "SOLSTONE_JOURNAL_TILES" => require(value == "1")?,
            key => require(TEXT.contains(&key))?,
        }
    }
    Ok(())
}

pub(super) fn settings(command: &Command) -> io::Result<Settings> {
    let mut settings = Settings::new();
    settings.insert("HOME".into(), std::env::var("HOME").map_err(|_| invalid())?);
    if let Some(state) = std::env::var_os("XDG_STATE_HOME").filter(|v| !v.is_empty()) {
        settings.insert(
            "XDG_STATE_HOME".into(),
            state.into_string().map_err(|_| invalid())?,
        );
    }
    for (key, value) in command.get_envs() {
        if let (Some(key), Some(value)) = (key.to_str(), value)
            && key.starts_with("SOLSTONE_JOURNAL_")
        {
            settings.insert(
                key.to_owned(),
                value.to_str().ok_or_else(invalid)?.to_owned(),
            );
        }
    }
    validate(&settings)?;
    Ok(settings)
}

pub(super) fn configure(cmd: &mut Command, settings: Settings) -> io::Result<()> {
    validate(&settings)?;
    let runtime = format!("/run/user/{}", getuid().as_raw());
    cmd.envs(settings).env("XDG_RUNTIME_DIR", &runtime).env(
        "DBUS_SESSION_BUS_ADDRESS",
        format!("unix:path={runtime}/bus"),
    );
    Ok(())
}

pub struct Host(OwnedFd);

impl Host {
    /// Pin the same-account window process on its own control stream.
    pub fn peer(socket: &UnixStream) -> io::Result<Self> {
        crate::channel::peer(socket, getuid().as_raw())?;
        let fd =
            getsockopt(socket, PeerPidfd).map_err(|e| io::Error::from_raw_os_error(e as i32))?;
        require(rustix::io::fcntl_getfd(&fd)?.contains(rustix::io::FdFlags::CLOEXEC))?;
        Ok(Self(fd))
    }

    pub fn exited(&self, timeout: Duration) -> io::Result<bool> {
        let mut fds = [PollFd::new(&self.0, PollFlags::IN)];
        Ok(poll(&mut fds, Some(&timeout.try_into().map_err(|_| invalid())?))? != 0)
    }

    pub fn kill(&self) -> io::Result<()> {
        pidfd_send_signal(&self.0, Signal::KILL)?;
        Ok(())
    }
}

/// The caller sets the same variables on `launch` as on the ordinary viewer.
/// Send the reservation, when present, before waiting for a navigation reply.
pub fn connect(wrapper: &Path, launch: &Command) -> io::Result<(Host, UnixStream)> {
    let channel = display::connect(wrapper, launch, crate::channel::Role::Journal)?;
    let host = Host::peer(&channel)?;
    let timeout = Some(Duration::from_secs(8));
    channel.set_read_timeout(timeout)?;
    channel.set_write_timeout(timeout)?;
    Ok((host, channel))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journal_settings_do_not_change_execution_or_mix_storage() {
        let mut values = Settings::from([("HOME".into(), "/home/one".into())]);
        validate(&values).unwrap();
        values.insert(DATA.into(), "/home/one/data".into());
        assert!(validate(&values).is_err());
        values.insert(CACHE.into(), "/home/one/data".into());
        assert!(validate(&values).is_err());
        values.insert(CACHE.into(), "/home/one/cache".into());
        values.insert("SOLSTONE_JOURNAL_RESERVE".into(), "1".into());
        validate(&values).unwrap();
        for (key, value) in [
            ("LD_PRELOAD", "lib"),
            ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/other"),
            ("SOLSTONE_JOURNAL_RESERVE", "0"),
            ("SOLSTONE_JOURNAL_TILES", "2"),
            (DATA, "/home/one/../two"),
            (CACHE, "/outside"),
            ("SOLSTONE_JOURNAL_TITLE", "bad\0value"),
        ] {
            let mut bad = values.clone();
            bad.insert(key.to_owned(), value.to_owned());
            assert!(validate(&bad).is_err());
        }
    }

    #[cfg(feature = "full-tests")]
    #[test]
    fn kernel_tracks_the_peer_without_consuming_commands() {
        use std::io::{Read, Write};
        let (mut caller, mut host) = UnixStream::pair().unwrap();
        host.write_all(b"+").unwrap();
        let process = match Host::peer(&caller) {
            Err(e) if e.raw_os_error() == Some(nix::libc::ENOPROTOOPT) => return,
            other => other.unwrap(),
        };
        assert!(!process.exited(Duration::ZERO).unwrap());
        let mut reply = [0];
        caller.read_exact(&mut reply).unwrap();
        assert_eq!(reply, [b'+']);
    }
}
