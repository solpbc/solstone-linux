// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! A private, pairing-scoped connection to the installed GTK journal window.
mod channel;

use std::{
    io::{self, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ViewerStorage {
    pub(crate) data_dir: PathBuf,
    pub(crate) cache_dir: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ViewerLaunchConfig {
    pub(crate) port: Option<u16>,
    pub(crate) title: String,
    pub(crate) storage: Option<ViewerStorage>,
    /// The paired journal has tiles on: the dashboard may open a tile here.
    pub(crate) tiles: bool,
}

/// A view by its number in the journal's menu, and what lets the journal window
/// take the focus from the window where the key was pressed. Never logged.
pub(crate) struct NumberedView {
    number: u8,
    token: Option<String>,
}

impl NumberedView {
    pub(crate) fn new(number: u8, token: &str) -> Option<Self> {
        (1..=9).contains(&number).then(|| Self {
            number,
            token: focus_token(token).map(str::to_owned),
        })
    }

    pub(crate) fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    /// What follows a command on its line.
    fn suffix(view: Option<&Self>) -> String {
        match view {
            None => String::new(),
            Some(Self {
                number,
                token: None,
            }) => format!(" {number}"),
            Some(Self {
                number,
                token: Some(token),
            }) => format!(" {number} {token}"),
        }
    }
}

/// A desktop's focus token, when it can't end or lengthen a command's line.
pub(crate) fn focus_token(raw: &str) -> Option<&str> {
    ((1..=256).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_graphic())).then_some(raw)
}

impl ViewerLaunchConfig {
    fn same_process_identity(&self, other: &Self) -> bool {
        self.port == other.port && self.title == other.title && self.storage == other.storage
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PresentOutcome {
    Presented,
    NotOpen,
    Refused,
}

/// The desktop call has twenty seconds, including five for a fresh browser
/// bootstrap on failure. Never spend that reserve on a service transfer.
pub(crate) struct LaunchGuard<'a> {
    current: &'a dyn Fn() -> bool,
    until: Instant,
}

impl<'a> LaunchGuard<'a> {
    pub(crate) fn new(current: &'a dyn Fn() -> bool) -> Self {
        Self {
            current,
            until: Instant::now() + Duration::from_secs(13),
        }
    }

    fn remaining(&self) -> io::Result<Duration> {
        if !(self.current)() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        self.until
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| io::ErrorKind::TimedOut.into())
    }
}

enum ViewerProcess {
    Child(Child),
    Service(solstone_window_runtime::journal::Host),
}

impl ViewerProcess {
    fn exited(&mut self) -> io::Result<bool> {
        match self {
            Self::Child(child) => Ok(child.try_wait()?.is_some()),
            Self::Service(host) => host.exited(Duration::ZERO),
        }
    }

    #[cfg(all(test, feature = "full-tests"))]
    fn id(&self) -> u32 {
        let Self::Child(child) = self else {
            panic!("expected fixture child")
        };
        child.id()
    }
}

impl Drop for ViewerProcess {
    fn drop(&mut self) {
        match self {
            Self::Child(child) => {
                let _ = child.kill();
                let _ = child.wait();
            }
            Self::Service(host) => {
                let _ = host.kill();
            }
        }
    }
}

pub(crate) struct JournalViewer {
    process: ViewerProcess,
    channel: UnixStream,
    config: ViewerLaunchConfig,
    pub(super) events: Option<UnixStream>,
    pub(super) refresh: Option<Arc<tokio::sync::Notify>>,
}

impl JournalViewer {
    fn start(
        program: &Path,
        config: &ViewerLaunchConfig,
        listener: Option<io::Result<std::net::TcpListener>>,
        guard: &LaunchGuard<'_>,
    ) -> io::Result<Self> {
        // Started by the running app, which may predate the desktop's display.
        let mut command = Command::new(program);
        command
            .envs(crate::desktop_session::display_environment_for_children())
            .env("SOLSTONE_JOURNAL_LANGUAGE", solstone_i18n::locale())
            .env(
                "SOLSTONE_JOURNAL_NEW_NAME",
                solstone_i18n::text!("linux.window.choosenewdownloadname"),
            )
            .env("SOLSTONE_JOURNAL_OFFLINE", crate::copy::journal_offline())
            .env("SOLSTONE_JOURNAL_RETRY", crate::copy::action_retry())
            .env(
                "SOLSTONE_JOURNAL_LEAVE_FULL_SCREEN",
                crate::copy::journal_leave_full_screen(),
            )
            .env("SOLSTONE_JOURNAL_TITLE", &config.title);
        if config.tiles {
            command.env("SOLSTONE_JOURNAL_TILES", "1");
        } else {
            command.env_remove("SOLSTONE_JOURNAL_TILES");
        }
        if let Some(storage) = &config.storage {
            command
                .env("SOLSTONE_JOURNAL_DATA_DIR", &storage.data_dir)
                .env("SOLSTONE_JOURNAL_CACHE_DIR", &storage.cache_dir);
        } else {
            command
                .env_remove("SOLSTONE_JOURNAL_DATA_DIR")
                .env_remove("SOLSTONE_JOURNAL_CACHE_DIR");
        }
        let reservation = listener.and_then(|result| match result {
            Ok(socket) => Some(socket),
            Err(error) => {
                tracing::warn!(%error, "Closing the journal window will release its page");
                None
            }
        });
        command.env_remove("SOLSTONE_JOURNAL_RESERVE");
        if reservation.is_some() {
            command.env("SOLSTONE_JOURNAL_RESERVE", "1");
        }
        let route = crate::windows::service_for(
            &command,
            solstone_window_runtime::channel::Role::Journal,
            guard.remaining()?.min(Duration::from_secs(5)),
        )?;
        let (process, channel) = if let Some(wrapper) = route {
            // The bounded transfer takes at most six seconds, plus a second for settings.
            if guard.remaining()? < Duration::from_secs(7) {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let (host, stream) = solstone_window_runtime::journal::connect(&wrapper, &command)?;
            (ViewerProcess::Service(host), stream)
        } else {
            guard.remaining()?;
            let (channel, peer) = UnixStream::pair()?;
            let timeout = Some(Duration::from_secs(8));
            channel.set_read_timeout(timeout)?;
            channel.set_write_timeout(timeout)?;
            let child = command
                .stdin(Stdio::from(OwnedFd::from(peer.try_clone()?)))
                .stdout(Stdio::from(OwnedFd::from(peer)))
                .stderr(Stdio::null())
                .spawn()?;
            (ViewerProcess::Child(child), channel)
        };
        guard.remaining()?;
        let mut viewer = Self {
            process,
            channel,
            config: config.clone(),
            events: None,
            refresh: None,
        };
        if let Some(listener) = reservation {
            viewer.refresh = Some(Arc::new(tokio::sync::Notify::new()));
            viewer.events = Some(channel::reserve(&viewer.channel, listener)?);
        }
        Ok(viewer)
    }

    pub(crate) fn open(
        slot: &mut Option<Self>,
        url: &str,
        config: &ViewerLaunchConfig,
        view: Option<&NumberedView>,
        guard: &LaunchGuard<'_>,
    ) -> io::Result<()> {
        let executable = crate::service::current_executable()?;
        let parent = executable.parent().ok_or(io::ErrorKind::InvalidInput)?;
        Self::launch(
            slot,
            &parent.join("solstone-linux-journal"),
            url,
            config,
            config.port.map(channel::listener),
            view,
            guard,
        )
    }

    #[cfg(all(test, feature = "full-tests"))]
    pub(crate) fn open_program(
        slot: &mut Option<Self>,
        program: &Path,
        url: &str,
        config: &ViewerLaunchConfig,
    ) -> io::Result<()> {
        Self::launch(
            slot,
            program,
            url,
            config,
            None,
            None,
            &LaunchGuard::new(&|| true),
        )
    }

    fn launch(
        slot: &mut Option<Self>,
        program: &Path,
        url: &str,
        config: &ViewerLaunchConfig,
        listener: Option<io::Result<std::net::TcpListener>>,
        view: Option<&NumberedView>,
        guard: &LaunchGuard<'_>,
    ) -> io::Result<()> {
        if let Some(viewer) = slot {
            let needs_restart = !viewer.config.same_process_identity(config)
                || viewer.process.exited()?
                || (viewer.config.tiles != config.tiles && viewer.set_tiles(config.tiles).is_err());
            if needs_restart {
                *slot = None;
            }
        }
        if slot.is_none() {
            *slot = Some(Self::start(program, config, listener, guard)?);
        }
        let viewer = slot.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        let result = viewer.navigate(url, view, guard);
        if result.is_err() {
            *slot = None;
        }
        result
    }

    pub(crate) fn present_if_open(
        slot: &mut Option<Self>,
        config: &ViewerLaunchConfig,
        view: Option<&NumberedView>,
    ) -> PresentOutcome {
        let Some(viewer) = slot.as_mut() else {
            return PresentOutcome::NotOpen;
        };
        if !viewer.config.same_process_identity(config) {
            return PresentOutcome::NotOpen;
        }
        match viewer.process.exited() {
            Ok(false) => {}
            Ok(true) | Err(_) => {
                *slot = None;
                return PresentOutcome::NotOpen;
            }
        }
        if viewer.config.tiles != config.tiles && viewer.set_tiles(config.tiles).is_err() {
            *slot = None;
            return PresentOutcome::NotOpen;
        }
        match viewer.present(view) {
            Ok(b'+') => PresentOutcome::Presented,
            Ok(b'-') => {
                *slot = None;
                PresentOutcome::Refused
            }
            Ok(_) | Err(_) => {
                *slot = None;
                PresentOutcome::NotOpen
            }
        }
    }

    pub(crate) fn config_tiles(&self) -> bool {
        self.config.tiles
    }

    pub(crate) fn is_alive(&mut self) -> bool {
        matches!(self.process.exited(), Ok(false))
    }

    pub(crate) fn set_tiles(&mut self, tiles: bool) -> io::Result<()> {
        writeln!(self.channel, "tiles {}", u8::from(tiles))?;
        let mut reply = [0];
        self.channel.read_exact(&mut reply)?;
        if reply[0] == b'+' {
            self.config.tiles = tiles;
            Ok(())
        } else {
            Err(io::ErrorKind::ConnectionAborted.into())
        }
    }

    fn present(&mut self, view: Option<&NumberedView>) -> io::Result<u8> {
        writeln!(self.channel, "present{}", NumberedView::suffix(view))?;
        let mut reply = [0];
        self.channel.read_exact(&mut reply)?;
        Ok(reply[0])
    }

    fn navigate(
        &mut self,
        url: &str,
        view: Option<&NumberedView>,
        guard: &LaunchGuard<'_>,
    ) -> io::Result<()> {
        // A fixed-size reply acknowledges the committed destination, not merely spawn.
        self.channel
            .set_write_timeout(Some(guard.remaining()?.min(Duration::from_secs(1))))?;
        writeln!(self.channel, "{url}{}", NumberedView::suffix(view))?;
        let mut reply = [0];
        self.channel
            .set_read_timeout(Some(guard.remaining()?.min(Duration::from_secs(8))))?;
        self.channel.read_exact(&mut reply)?;
        guard.remaining()?;
        self.channel
            .set_read_timeout(Some(Duration::from_secs(8)))?;
        self.channel
            .set_write_timeout(Some(Duration::from_secs(8)))?;
        if reply[0] == b'+' {
            Ok(())
        } else {
            Err(io::ErrorKind::ConnectionAborted.into())
        }
    }
}

impl Drop for JournalViewer {
    fn drop(&mut self) {
        let _ = self.channel.shutdown(std::net::Shutdown::Both);
    }
}

#[cfg(all(test, feature = "full-tests"))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn service_receives_reservation_and_only_current_navigation() {
        use std::os::unix::process::ExitStatusExt;
        let Some((mut child, host, channel)) = crate::windows::test_service(
            r#"
import struct
data, ancillary, flags, addr = s.recvmsg(1, socket.CMSG_SPACE(8))
assert data == b'R' and not flags
[(level, kind, fds)] = ancillary
assert (level, kind) == (socket.SOL_SOCKET,socket.SCM_RIGHTS)
first, second = struct.unpack('ii', fds)
listener = socket.socket(fileno=first)
assert listener.getsockopt(socket.SOL_SOCKET, socket.SO_ACCEPTCONN)
assert listener.getsockname()[0] == '127.0.0.1'
os.write(second,struct.pack('!H',listener.getsockname()[1]))
assert s.makefile('rb').readline() == b'current\n'
s.sendall(b'+')
"#,
        ) else {
            return;
        };
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut events = channel::reserve(&channel, listener).unwrap();
        let mut viewer = JournalViewer {
            process: ViewerProcess::Service(host),
            channel,
            config: ViewerLaunchConfig {
                port: Some(port),
                title: String::new(),
                storage: None,
                tiles: false,
            },
            events: None,
            refresh: None,
        };
        let expired = LaunchGuard {
            current: &|| true,
            until: Instant::now(),
        };
        for (guard, kind) in [
            (expired, io::ErrorKind::TimedOut),
            (LaunchGuard::new(&|| false), io::ErrorKind::Interrupted),
        ] {
            assert_eq!(
                viewer.navigate("stale", None, &guard).unwrap_err().kind(),
                kind
            );
        }
        viewer
            .navigate("current", None, &LaunchGuard::new(&|| true))
            .unwrap();
        let mut reply = [0; 2];
        events.read_exact(&mut reply).unwrap();
        assert_eq!(u16::from_be_bytes(reply), port);
        assert!(viewer.is_alive());
        drop(viewer);
        assert_eq!(child.wait().unwrap().signal(), Some(9));
    }

    fn write_fake_viewer(dir: &Path, log_path: &Path, reply: char) -> PathBuf {
        let script = dir.join("fake-viewer.sh");
        let body = format!(
            "#!/bin/sh\n\
             set -eu\n\
             while IFS= read -r line; do\n\
               printf '%s\\t%s\\t%s\\t%s\\t%s\\n' \"$$\" \"${{SOLSTONE_JOURNAL_TITLE-UNSET}}\" \"${{SOLSTONE_JOURNAL_DATA_DIR-UNSET}}\" \"${{SOLSTONE_JOURNAL_CACHE_DIR-UNSET}}\" \"$line\" >> '{}'\n\
               printf '{reply}'\n\
               if [ '{reply}' = '-' ]; then exit 0; fi\n\
             done\n",
            log_path.display()
        );
        fs::write(&script, body).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    fn process_alive(pid: i32) -> bool {
        let Some(pid) = rustix::process::Pid::from_raw(pid) else {
            return false;
        };
        matches!(
            rustix::process::test_kill_process(pid),
            Ok(()) | Err(rustix::io::Errno::PERM)
        )
    }

    #[test]
    fn a_numbered_view_and_its_token_travel_on_the_line_that_shows_the_window() {
        let temp = tempfile::tempdir().unwrap();
        let log = temp.path().join("numbered.log");
        let program = write_fake_viewer(temp.path(), &log, '+');
        let config = ViewerLaunchConfig {
            port: None,
            tiles: false,
            title: "your journal".into(),
            storage: None,
        };
        let view = |number, token: &str| NumberedView::new(number, token);
        let mut slot = None;
        let mut open = |config: &ViewerLaunchConfig, view: Option<NumberedView>| {
            let url = "http://127.0.0.1:4100/_bridge/bootstrap?t=1";
            JournalViewer::launch(
                &mut slot,
                &program,
                url,
                config,
                None,
                view.as_ref(),
                &LaunchGuard::new(&|| true),
            )
            .unwrap();
            slot.as_ref().unwrap().process.id()
        };
        let first = open(&config, view(3, "token-1"));
        // Another name for the journal replaces the window. The new one gets the number.
        let renamed = ViewerLaunchConfig {
            title: "amber fox".into(),
            ..config
        };
        assert_ne!(open(&renamed, view(4, "")), first);
        for (number, token) in [
            (5, "token-2"),
            (6, "two\nlines"),
            (7, "two words"),
            (8, "caf\u{e9}"),
            (9, &"t".repeat(257)),
        ] {
            let view = view(number, token);
            assert_eq!(
                JournalViewer::present_if_open(&mut slot, &renamed, view.as_ref()),
                PresentOutcome::Presented
            );
        }
        let lines: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(|line| line.split('\t').nth(4).unwrap().to_owned())
            .collect();
        assert_eq!(
            lines,
            [
                "http://127.0.0.1:4100/_bridge/bootstrap?t=1 3 token-1",
                "http://127.0.0.1:4100/_bridge/bootstrap?t=1 4",
                "present 5 token-2",
                "present 6",
                "present 7",
                "present 8",
                "present 9",
            ]
        );
        assert!(view(0, "").is_none() && view(10, "").is_none());
    }

    #[test]
    fn denied_reservation_keeps_the_cold_window_and_eof() {
        let temp = tempfile::tempdir().unwrap();
        let program = temp.path().join("cold");
        fs::write(&program, "#!/bin/sh\nset -eu\ntest -z \"${SOLSTONE_JOURNAL_RESERVE-}\"\nread -r url\nprintf +\nif read -r line; then exit 1; fi\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let config = ViewerLaunchConfig {
            port: Some(4200),
            title: "your journal".into(),
            storage: None,
            tiles: false,
        };
        let mut slot = None;
        JournalViewer::launch(
            &mut slot,
            &program,
            "http://127.0.0.1:4200/_bridge/bootstrap?t=test",
            &config,
            Some(Err(io::ErrorKind::PermissionDenied.into())),
            None,
            &LaunchGuard::new(&|| true),
        )
        .unwrap();
        let mut viewer = slot.take().unwrap();
        assert!(viewer.events.is_none());
        viewer.channel.shutdown(std::net::Shutdown::Both).unwrap();
        let ViewerProcess::Child(child) = &mut viewer.process else {
            panic!("expected child")
        };
        assert!(child.wait().unwrap().success());
    }

    #[test]
    fn viewer_passes_title_and_storage_and_restarts_on_change() {
        let temp = tempfile::tempdir().unwrap();
        let log = temp.path().join("viewer.log");
        let script = write_fake_viewer(temp.path(), &log, '+');
        let storage_a = ViewerStorage {
            data_dir: temp.path().join("a-data"),
            cache_dir: temp.path().join("a-cache"),
        };
        let storage_b = ViewerStorage {
            data_dir: temp.path().join("b-data"),
            cache_dir: temp.path().join("b-cache"),
        };

        let mut slot = None;
        let cfg_a = ViewerLaunchConfig {
            port: None,
            tiles: false,
            title: "your journal".into(),
            storage: Some(storage_a.clone()),
        };
        JournalViewer::open_program(
            &mut slot,
            &script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=1",
            &cfg_a,
        )
        .unwrap();
        JournalViewer::open_program(
            &mut slot,
            &script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=2",
            &cfg_a,
        )
        .unwrap();

        let lines: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(lines.len(), 2);
        let first_cols: Vec<&str> = lines[0].split('\t').collect();
        let second_cols: Vec<&str> = lines[1].split('\t').collect();
        assert_eq!(first_cols[0], second_cols[0], "same config reuses child");
        assert_eq!(first_cols[1], "your journal");
        assert_eq!(first_cols[2], storage_a.data_dir.to_string_lossy());
        assert_eq!(first_cols[3], storage_a.cache_dir.to_string_lossy());
        let first_pid: i32 = first_cols[0].parse().unwrap();
        assert!(process_alive(first_pid), "fake viewer stays blocked open");

        // Changing title stops the previous child and spawns a new one.
        let cfg_mark = ViewerLaunchConfig {
            port: None,
            tiles: false,
            title: "amber·fox".into(),
            storage: Some(storage_a),
        };
        JournalViewer::open_program(
            &mut slot,
            &script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=3",
            &cfg_mark,
        )
        .unwrap();
        assert!(!process_alive(first_pid), "title change reaped old child");

        // Changing storage stops the second child and spawns a third.
        let lines: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        let mark_cols: Vec<&str> = lines[2].split('\t').collect();
        assert_eq!(mark_cols[1], "amber·fox");
        let second_pid: i32 = mark_cols[0].parse().unwrap();
        assert_ne!(second_pid, first_pid);

        let cfg_b = ViewerLaunchConfig {
            port: None,
            tiles: false,
            title: "amber·fox".into(),
            storage: Some(storage_b.clone()),
        };
        JournalViewer::open_program(
            &mut slot,
            &script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=4",
            &cfg_b,
        )
        .unwrap();
        assert!(
            !process_alive(second_pid),
            "storage change reaped old child"
        );

        let lines: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        let b_cols: Vec<&str> = lines[3].split('\t').collect();
        assert_eq!(b_cols[2], storage_b.data_dir.to_string_lossy());
        assert_eq!(b_cols[3], storage_b.cache_dir.to_string_lossy());
        let third_pid: i32 = b_cols[0].parse().unwrap();

        // Storage None omits SOLSTONE_JOURNAL_DATA_DIR and SOLSTONE_JOURNAL_CACHE_DIR.
        let cfg_ephemeral = ViewerLaunchConfig {
            port: None,
            tiles: false,
            title: "your journal".into(),
            storage: None,
        };
        JournalViewer::open_program(
            &mut slot,
            &script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=5",
            &cfg_ephemeral,
        )
        .unwrap();
        assert!(!process_alive(third_pid));
        let lines: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        let eph_cols: Vec<&str> = lines[4].split('\t').collect();
        assert_eq!(eph_cols[2], "UNSET");
        assert_eq!(eph_cols[3], "UNSET");
        let fourth_pid: i32 = eph_cols[0].parse().unwrap();

        drop(slot);
        assert!(!process_alive(fourth_pid));
    }

    #[test]
    fn present_if_open_handles_empty_matching_refused_eof_and_config_changes() {
        let temp = tempfile::tempdir().unwrap();
        let cfg = ViewerLaunchConfig {
            port: None,
            tiles: false,
            title: "your journal".into(),
            storage: Some(ViewerStorage {
                data_dir: temp.path().join("a-data"),
                cache_dir: temp.path().join("a-cache"),
            }),
        };

        // Empty slot returns NotOpen without spawning.
        let mut slot = None;
        assert_eq!(
            JournalViewer::present_if_open(&mut slot, &cfg, None),
            PresentOutcome::NotOpen
        );
        assert!(slot.is_none());

        // Matching config writes exact "present", keeps PID, returns Presented.
        let log = temp.path().join("present.log");
        let script = write_fake_viewer(temp.path(), &log, '+');
        JournalViewer::open_program(
            &mut slot,
            &script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=1",
            &cfg,
        )
        .unwrap();
        let first_pid = slot.as_ref().unwrap().process.id() as i32;
        assert_eq!(
            JournalViewer::present_if_open(&mut slot, &cfg, None),
            PresentOutcome::Presented
        );
        assert_eq!(slot.as_ref().unwrap().process.id() as i32, first_pid);
        assert!(process_alive(first_pid));
        let recorded: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(|line| line.split('\t').nth(4).unwrap().to_owned())
            .collect();
        assert_eq!(
            recorded,
            vec!["http://127.0.0.1:4100/_bridge/bootstrap?t=1", "present"]
        );

        // Changed title or storage returns NotOpen without writing "present",
        // while changed tiles updates in-place on the same PID.
        let changed_configs = [
            ViewerLaunchConfig {
                port: Some(4200),
                ..cfg.clone()
            },
            ViewerLaunchConfig {
                title: "amber·fox".into(),
                ..cfg.clone()
            },
            ViewerLaunchConfig {
                storage: None,
                ..cfg.clone()
            },
        ];
        for changed in &changed_configs {
            assert_eq!(
                JournalViewer::present_if_open(&mut slot, changed, None),
                PresentOutcome::NotOpen
            );
            assert!(process_alive(first_pid));
        }
        let after_mismatch: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(|line| line.split('\t').nth(4).unwrap().to_owned())
            .collect();
        assert_eq!(
            after_mismatch.len(),
            2,
            "title/storage mismatch must not write present"
        );

        let tiles_on_cfg = ViewerLaunchConfig {
            tiles: true,
            ..cfg.clone()
        };
        assert_eq!(
            JournalViewer::present_if_open(&mut slot, &tiles_on_cfg, None),
            PresentOutcome::Presented
        );
        assert_eq!(
            slot.as_ref().unwrap().process.id() as i32,
            first_pid,
            "tiles flip updates live viewer in-place without restarting"
        );
        let after_tiles_sync: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(|line| line.split('\t').nth(4).unwrap().to_owned())
            .collect();
        assert_eq!(
            after_tiles_sync,
            vec![
                "http://127.0.0.1:4100/_bridge/bootstrap?t=1",
                "present",
                "tiles 1",
                "present",
            ]
        );

        // open_program with title change still reaps and replaces the child.
        JournalViewer::open_program(
            &mut slot,
            &script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=2",
            &changed_configs[0],
        )
        .unwrap();
        assert!(
            !process_alive(first_pid),
            "open_program must reap stale-title child"
        );
        drop(slot);

        // Failing set_tiles on present_if_open clears slot and returns NotOpen;
        // on open_program clears slot and respawns cleanly.
        let fail_tiles_script = temp.path().join("fail-tiles.sh");
        fs::write(
            &fail_tiles_script,
            "#!/bin/sh\n\
             set -eu\n\
             while IFS= read -r line; do\n\
               case \"$line\" in\n\
                 tiles\\ *) printf '-'; exit 0 ;;\n\
                 *) printf '+' ;;\n\
               esac\n\
             done\n",
        )
        .unwrap();
        fs::set_permissions(&fail_tiles_script, fs::Permissions::from_mode(0o755)).unwrap();
        let mut fail_slot = None;
        JournalViewer::open_program(
            &mut fail_slot,
            &fail_tiles_script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=ft1",
            &cfg,
        )
        .unwrap();
        let ft_pid = fail_slot.as_ref().unwrap().process.id() as i32;
        assert_eq!(
            JournalViewer::present_if_open(&mut fail_slot, &tiles_on_cfg, None),
            PresentOutcome::NotOpen
        );
        assert!(fail_slot.is_none());
        assert!(!process_alive(ft_pid));

        JournalViewer::open_program(
            &mut fail_slot,
            &fail_tiles_script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=ft2",
            &cfg,
        )
        .unwrap();
        let ft_pid_2 = fail_slot.as_ref().unwrap().process.id() as i32;
        JournalViewer::open_program(
            &mut fail_slot,
            &fail_tiles_script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=ft3",
            &tiles_on_cfg,
        )
        .unwrap();
        let ft_pid_3 = fail_slot.as_ref().unwrap().process.id() as i32;
        assert_ne!(ft_pid_3, ft_pid_2);
        assert!(!process_alive(ft_pid_2));
        drop(fail_slot);

        // Fake viewer replying '-' on "present" returns Refused, clears slot, and reaps child.
        let refuse_script = temp.path().join("refuse-on-present.sh");
        fs::write(
            &refuse_script,
            "#!/bin/sh\n\
             set -eu\n\
             while IFS= read -r line; do\n\
               if [ \"$line\" = 'present' ]; then printf '-'; exit 0; fi\n\
               printf '+'\n\
             done\n",
        )
        .unwrap();
        fs::set_permissions(&refuse_script, fs::Permissions::from_mode(0o755)).unwrap();
        let mut refuse_slot = None;
        JournalViewer::open_program(
            &mut refuse_slot,
            &refuse_script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=refuse",
            &cfg,
        )
        .unwrap();
        let refuse_pid = refuse_slot.as_ref().unwrap().process.id() as i32;
        assert_eq!(
            JournalViewer::present_if_open(&mut refuse_slot, &cfg, None),
            PresentOutcome::Refused
        );
        assert!(refuse_slot.is_none());
        assert!(!process_alive(refuse_pid));

        // EOF on "present" returns NotOpen, clears slot, and reaps child.
        let eof_script = temp.path().join("eof-on-present.sh");
        fs::write(
            &eof_script,
            "#!/bin/sh\n\
             set -eu\n\
             while IFS= read -r line; do\n\
               if [ \"$line\" = 'present' ]; then exit 0; fi\n\
               printf '+'\n\
             done\n",
        )
        .unwrap();
        fs::set_permissions(&eof_script, fs::Permissions::from_mode(0o755)).unwrap();
        let mut eof_slot = None;
        JournalViewer::open_program(
            &mut eof_slot,
            &eof_script,
            "http://127.0.0.1:4100/_bridge/bootstrap?t=eof",
            &cfg,
        )
        .unwrap();
        let eof_pid = eof_slot.as_ref().unwrap().process.id() as i32;
        assert_eq!(
            JournalViewer::present_if_open(&mut eof_slot, &cfg, None),
            PresentOutcome::NotOpen
        );
        assert!(eof_slot.is_none());
        assert!(!process_alive(eof_pid));
    }
}
