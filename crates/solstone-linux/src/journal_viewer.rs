// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! A private, pairing-scoped connection to the installed GTK journal window.
use std::{
    io::{self, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ViewerStorage {
    pub(crate) data_dir: PathBuf,
    pub(crate) cache_dir: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ViewerLaunchConfig {
    pub(crate) title: String,
    pub(crate) storage: Option<ViewerStorage>,
    /// The paired journal has tiles on: the dashboard may open a tile here.
    pub(crate) tiles: bool,
}

pub(crate) struct JournalViewer {
    process: Child,
    channel: UnixStream,
    config: ViewerLaunchConfig,
}

impl JournalViewer {
    fn start(program: &Path, config: &ViewerLaunchConfig) -> io::Result<Self> {
        let (channel, peer) = UnixStream::pair()?;
        let timeout = Some(Duration::from_secs(8));
        channel.set_read_timeout(timeout)?;
        channel.set_write_timeout(timeout)?;
        let input = OwnedFd::from(peer.try_clone()?);
        let output = OwnedFd::from(peer);
        // Started by the running app, which may predate the desktop's display.
        let mut command = Command::new(program);
        command
            .envs(crate::desktop_session::display_environment_for_children())
            .env("SOLSTONE_JOURNAL_LANGUAGE", solstone_i18n::locale())
            .env(
                "SOLSTONE_JOURNAL_NEW_NAME",
                solstone_i18n::text!("linux.window.choosenewdownloadname"),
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
        let process = command
            .stdin(Stdio::from(input))
            .stdout(Stdio::from(output))
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            process,
            channel,
            config: config.clone(),
        })
    }

    pub(crate) fn open(
        slot: &mut Option<Self>,
        url: &str,
        config: &ViewerLaunchConfig,
    ) -> io::Result<()> {
        let executable = crate::service::current_executable()?;
        let parent = executable.parent().ok_or(io::ErrorKind::InvalidInput)?;
        Self::open_program(slot, &parent.join("solstone-linux-journal"), url, config)
    }

    pub(crate) fn open_program(
        slot: &mut Option<Self>,
        program: &Path,
        url: &str,
        config: &ViewerLaunchConfig,
    ) -> io::Result<()> {
        if let Some(viewer) = slot
            && (viewer.config != *config || viewer.process.try_wait()?.is_some())
        {
            *slot = None;
        }
        if slot.is_none() {
            *slot = Some(Self::start(program, config)?);
        }
        let viewer = slot.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        let result = viewer.navigate(url);
        if result.is_err() {
            *slot = None;
        }
        result
    }

    fn navigate(&mut self, url: &str) -> io::Result<()> {
        // A fixed-size reply acknowledges the committed destination, not merely spawn.
        writeln!(self.channel, "{url}")?;
        let mut reply = [0];
        self.channel.read_exact(&mut reply)?;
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
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[cfg(all(test, feature = "full-tests"))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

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
}
