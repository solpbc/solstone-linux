// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The desktop-only installation shares the journal's user timer. A journal
//! installation, including one with the desktop, keeps its own controls.

use solstone_core_update::{
    RealPackageProbe, RealPlatformCatalogue, UnattendedInstallerRunner, auth,
    automatic::{self, Choice, DesktopActivation, DesktopUpdater, RealSystemctl, Systemctl},
};
use solstone_i18n::text;
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    On,
    Off,
    Status,
}

#[derive(Debug, PartialEq, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Report {
    On,
    Off,
    Paused,
    Inactive,
    Unavailable,
    Failed,
}

impl Report {
    fn message(self) -> &'static str {
        match self {
            Self::On => text!("linux.cli.autoon"),
            Self::Off => text!("linux.cli.autooff"),
            Self::Paused => text!("linux.cli.autopaused"),
            Self::Inactive => text!("linux.cli.autoinactive"),
            Self::Unavailable => text!("linux.cli.autounavailable"),
            Self::Failed => text!("linux.cli.autofailed"),
        }
    }
}

fn owner() -> bool {
    use rustix::process::{getegid, geteuid, getgid, getuid};
    !getuid().is_root() && getuid() == geteuid() && getgid() == getegid()
}

fn absent(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

struct Install {
    home: PathBuf,
    data: PathBuf,
    executable: PathBuf,
}

impl Install {
    fn open(executable: PathBuf) -> Option<Self> {
        let home = PathBuf::from(env::var_os("HOME")?);
        let data = solstone_core_update::owner_data_dir()?;
        if !owner()
            || !home.is_absolute()
            || !absent(&home.join(".local/solstone-journal/install-receipt"))
        {
            return None;
        }
        Some(Self {
            home,
            data,
            executable,
        })
    }

    fn updater(&self) -> DesktopUpdater<'_> {
        DesktopUpdater {
            executable: &self.executable,
            data_dir: &self.data,
            etc_dir: Path::new("/etc"),
            version: env!("CARGO_PKG_VERSION"),
        }
    }

    fn active(&self) -> bool {
        self.updater().timer_installed(&self.home)
            && RealSystemctl
                .user(&["is-enabled", automatic::TIMER_UNIT])
                .unwrap_or(false)
            && RealSystemctl
                .user(&["is-active", automatic::TIMER_UNIT])
                .unwrap_or(false)
    }

    fn control(&self, action: Action, activation: DesktopActivation) -> Result<Report, Report> {
        let updater = self.updater();
        let failure = |error: automatic::SwitchRefusal| {
            if error.code == "not-eligible" {
                Report::Unavailable
            } else {
                Report::Failed
            }
        };
        match action {
            Action::Off => {
                updater
                    .disable(&self.home, &RealSystemctl)
                    .map_err(failure)?;
                let dir = automatic::unit_dir(&self.home);
                return if absent(&dir.join(automatic::SERVICE_UNIT))
                    && absent(&dir.join(automatic::TIMER_UNIT))
                    && automatic::read_choice(&self.data) == Choice::Off
                    && !RealSystemctl
                        .user(&["is-active", automatic::TIMER_UNIT])
                        .unwrap_or(true)
                {
                    Ok(Report::Off)
                } else {
                    Err(Report::Failed)
                };
            }
            Action::On => updater
                .enable("en-US", &self.home, &RealSystemctl, activation)
                .map_err(failure)?,
            Action::Status => {}
        }
        let status = updater.status().map_err(|_| Report::Failed)?;
        if !status.eligible {
            return Err(Report::Unavailable);
        }
        let report = if status.choice == Choice::On {
            if !self.active() {
                Report::Inactive
            } else if status.paused {
                Report::Paused
            } else {
                Report::On
            }
        } else {
            Report::Off
        };
        if matches!(action, Action::On)
            && report != Report::On
            && !(activation == DesktopActivation::Restore && report == Report::Paused)
        {
            return Err(Report::Failed);
        }
        Ok(report)
    }

    fn run(&self) -> i32 {
        // The journal runner echoes installer diagnostics. The background
        // desktop operation reports only structured state to this account.
        let Ok(null) = fs::File::options().write(true).open("/dev/null") else {
            return 1;
        };
        if rustix::stdio::dup2_stderr(null).is_err() || !self.updater().timer_installed(&self.home)
        {
            return 1;
        }
        let run = automatic::UnattendedRun {
            catalogue: &RealPlatformCatalogue,
            copy_fetch: &automatic::RealInstallerCopyFetch,
            runner: &UnattendedInstallerRunner,
            probe: &RealPackageProbe,
            meter: &automatic::NetworkManagerMeter,
            floor: &NoJournal,
            executable: &self.executable,
            data_dir: &self.data,
            etc_dir: Path::new("/etc"),
            now_unix: auth::current_now_unix(),
        };
        let outcome = run.run_desktop(env!("CARGO_PKG_VERSION"));
        i32::from(outcome.failure || outcome.result == "not-eligible")
    }
}

struct NoJournal;

impl automatic::SecurityFloor for NoJournal {
    fn linux_floor(&self) -> Option<String> {
        None
    }
}

pub(crate) fn command(action: Action, json: bool, activation: DesktopActivation) -> i32 {
    let result = env::current_exe()
        .ok()
        .and_then(Install::open)
        .ok_or(Report::Unavailable)
        .and_then(|install| install.control(action, activation));
    let status = result.unwrap_or_else(|error| error);
    if json {
        println!(
            "{}",
            serde_json::json!({"success": result.is_ok(), "status": status})
        );
    } else if result.is_ok() {
        println!("{}", status.message());
    } else {
        eprintln!("{}", status.message());
    }
    i32::from(result.is_err())
}

/// Called off the GTK thread, only when opening the Updates pane.
pub fn desktop_status() -> Option<&'static str> {
    let app = env::current_exe().ok()?.with_file_name("solstone-linux");
    let install = Install::open(app)?;
    match install.control(Action::Status, DesktopActivation::Manual) {
        Err(Report::Unavailable) => None,
        Ok(report) | Err(report) => Some(report.message()),
    }
}

fn flags(args: &[OsString], expected: &[&str]) -> bool {
    args.len() == expected.len() * 2
        && args.chunks_exact(2).zip(expected).all(|(pair, key)| {
            pair[0] == *key && !pair[1].is_empty() && !pair[1].as_encoded_bytes().starts_with(b"--")
        })
}

fn verify(args: &[OsString], data: &Path) -> i32 {
    let Some((mode, rest)) = args.split_first() else {
        return 2;
    };
    if mode == "--verify-minisig" && flags(rest, &["--pubkey", "--file", "--sig"]) {
        return auth::run_verify_minisig_cli(args).0;
    }
    if rest.len() < 2 || rest.last().is_none_or(|dir| dir != data.as_os_str()) {
        return 2;
    }
    if mode == "--verify-trust" && flags(rest, &["--trust", "--state-dir"]) {
        return auth::run_verify_trust_cli(args).0;
    }
    if mode == "--commit-offer"
        && flags(
            rest,
            &[
                "--trust",
                "--offer",
                "--lane",
                "--arch",
                "--path",
                "--file",
                "--state-dir",
            ],
        )
        && rest[5] == "release"
        && rest[9]
            .as_encoded_bytes()
            .starts_with(b"solstone-journal/release/")
    {
        return auth::run_commit_offer_cli(args).0;
    }
    if mode == "--verify-target"
        && (flags(
            rest,
            &[
                "--trust",
                "--offer",
                "--lane",
                "--arch",
                "--path",
                "--file",
                "--state-dir",
            ],
        ) || flags(
            rest,
            &[
                "--trust",
                "--offer",
                "--lane",
                "--arch",
                "--path",
                "--file",
                "--coordinate",
                "--state-dir",
            ],
        ))
    {
        return auth::run_verify_target_cli(args).0;
    }
    2
}

pub(crate) fn internal(args: &[OsString]) -> Option<i32> {
    match args {
        [flag] if flag == "--unattended" => Some(
            env::current_exe()
                .ok()
                .and_then(Install::open)
                .map_or(1, |install| install.run()),
        ),
        [flag, action, fresh] if flag == "--automatic" && action == "on" && fresh == "--fresh" => {
            Some(command(Action::On, true, DesktopActivation::Fresh))
        }
        [flag, action, mode] if flag == "--automatic" && action == "on" && mode == "--restore" => {
            Some(command(Action::On, true, DesktopActivation::Restore))
        }
        [flag, ..]
            if matches!(
                flag.to_str(),
                Some("--verify-minisig" | "--verify-trust" | "--verify-target" | "--commit-offer")
            ) =>
        {
            Some(if owner() {
                solstone_core_update::owner_data_dir().map_or(1, |data| verify(args, &data))
            } else {
                1
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn strings(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn update_controls_have_no_implicit_action() {
        let parse = |args: &[&str]| {
            crate::cli::Args::try_parse_from(
                ["solstone-linux", "update"]
                    .into_iter()
                    .chain(args.iter().copied()),
            )
        };
        for action in ["on", "off", "status"] {
            assert!(parse(&["--automatic", action]).is_ok());
            assert!(parse(&["--automatic", action, "--json"]).is_ok());
        }
        for bad in [
            &[][..],
            &["--automatic"],
            &["--automatic", "off", "--fresh"],
            &["--unattended", "--json"],
            &["--automatic", "status", "--automatic", "on"],
        ] {
            assert!(parse(bad).is_err());
            assert_eq!(internal(&strings(bad)), None);
        }
    }

    #[test]
    fn trust_and_target_require_unique_flags_and_the_owner_directory() {
        let data = Path::new("/account");
        for args in [
            &["--verify-trust", "--trust", "t", "--state-dir", "/other"][..],
            &[
                "--verify-trust",
                "--verify-trust",
                "--trust",
                "t",
                "--state-dir",
                "/account",
            ],
            &[
                "--verify-trust",
                "--trust",
                "t",
                "--state-dir",
                "/other",
                "--state-dir",
                "/account",
            ],
            &[
                "--verify-target",
                "--trust",
                "t",
                "--trust",
                "t",
                "--state-dir",
                "/account",
            ],
            &[
                "--verify-minisig",
                "--pubkey",
                "p",
                "--file",
                "f",
                "--file",
                "s",
            ],
        ] {
            assert_eq!(verify(&strings(args), data), 2);
        }
    }

    #[test]
    fn output_is_a_fixed_set_of_values() {
        for (state, code) in [
            (Report::On, "on"),
            (Report::Off, "off"),
            (Report::Paused, "paused"),
            (Report::Inactive, "inactive"),
            (Report::Failed, "failed"),
            (Report::Unavailable, "unavailable"),
        ] {
            assert_eq!(serde_json::json!(state), code);
            assert!(!state.message().is_empty());
        }
    }
}
