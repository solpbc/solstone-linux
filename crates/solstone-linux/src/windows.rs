// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Why the journal window, tiles and glow can't open on this computer, and what
//! the owner can do about it. Their launchers' `--check` says what is wrong.

pub(crate) mod setup;

use solstone_i18n::{message, text};
use solstone_window_runtime::channel::Role;
use std::{io, path::PathBuf};
use std::{os::unix::process::ExitStatusExt, path::Path, process::Command, time::Duration};

/// At least twice the slowest cold check measured on a supported distribution
/// (3.5 s).
const CHECK_TIMEOUT: Duration = Duration::from_secs(8);
/// What they need from the system, with the packages that bring it.
const LIBRARIES: &str = include_str!("../../../packaging/window-libraries.tsv");

/// The windows that can't open. The journal's has a launcher of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Affected {
    #[default]
    GlowAndTiles,
    Journal,
    All,
}

/// What stops them from opening here. With nothing missing and nothing blocked,
/// the cause isn't known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Obstacle {
    pub(crate) affected: Affected,
    /// Libraries and helper programs this computer doesn't have.
    pub(crate) missing: Vec<String>,
    /// The check failed. It does not identify a particular policy.
    pub(crate) blocked: bool,
    pub(crate) service_failed: bool,
    /// Technical details for local doctor only, never raw launcher output.
    pub(crate) detail: Option<String>,
}

/// Whether glow and tiles can open. Blocks while their launcher checks its files.
pub(crate) fn tiles() -> Result<(), Obstacle> {
    check(Role::Tile)
}

fn launcher(role: Role) -> &'static str {
    match role {
        Role::Tile => "solstone-linux-tile",
        Role::Journal => "solstone-linux-journal",
    }
}

fn registered(role: Role) -> Option<PathBuf> {
    if !role.registered() {
        return None;
    }
    installed_wrapper()
}

fn installed_wrapper() -> Option<PathBuf> {
    home_wrapper().filter(|wrapper| solstone_window_runtime::has_proof(wrapper))
}

fn home_wrapper() -> Option<PathBuf> {
    let executable = crate::service::current_executable().ok()?;
    let wrapper = executable.parent()?.parent()?;
    (executable.parent()? == wrapper.join("bin") && home_layout(wrapper))
        .then(|| wrapper.to_owned())
}

// Only for diagnostics. Admission always requires the signed installer proof.
fn home_layout(wrapper: &Path) -> bool {
    let Some(directory) = wrapper.parent() else {
        return false;
    };
    let Some((version, digest)) = directory
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.rsplit_once('-'))
    else {
        return false;
    };
    !version.is_empty()
        && digest.len() == 12
        && digest.bytes().all(|b| b.is_ascii_hexdigit())
        && wrapper.ends_with(format!(
            "solstone-linux-{version}-linux-{}",
            std::env::consts::ARCH
        ))
}

#[cfg(test)]
#[test]
fn recognize_home_layout_without_relying_on_the_proof() {
    let wrapper = format!("solstone-linux-2.0.84-linux-{}", std::env::consts::ARCH);
    assert!(home_layout(
        &Path::new("/prefix/2.0.84-abcdef012345").join(&wrapper)
    ));
    for parent in [
        "/usr",
        "/prefix/2.0.83-abcdef012345",
        "/prefix/2.0.84-invalid",
    ] {
        assert!(!home_layout(&Path::new(parent).join(&wrapper)));
    }
    assert!(!home_layout(Path::new("/usr")));
}

fn route<T>(candidate: Option<T>, check: Result<(), Obstacle>) -> Result<Option<T>, Obstacle> {
    match (candidate, check) {
        (_, Ok(())) => Ok(None),
        (Some(candidate), Err(reason)) if reason.blocked => Ok(Some(candidate)),
        (_, Err(reason)) => Err(reason),
    }
}

/// The tile opener checks before claiming a slot. Permission to try a
/// registered launch does not establish that it can show a tile.
pub(crate) fn can_try_tile() -> Result<(), Obstacle> {
    route(registered(Role::Tile), ordinary(Role::Tile)).map(|_| ())
}

/// Choose the ordinary launcher whenever it works. Check against the same
/// display environment as this launch, without changing daemon globals.
pub(crate) fn service_for(
    command: &Command,
    role: Role,
    budget: Duration,
) -> io::Result<Option<PathBuf>> {
    let Some(wrapper) = registered(role) else {
        return Ok(None);
    };
    let program = wrapper.join("bin").join(launcher(role));
    if command.get_program() != program.as_os_str() {
        return Ok(None);
    }
    let mut probe = Command::new(program);
    for (key, value) in command.get_envs() {
        if let Some(value) = value {
            probe.env(key, value);
        } else {
            probe.env_remove(key);
        }
    }
    let result = answer(probe.arg("--check"), budget.min(CHECK_TIMEOUT));
    route(Some(wrapper), result).map_err(|_| io::ErrorKind::NotConnected.into())
}

#[cfg(all(test, feature = "full-tests"))]
pub(crate) fn test_service(
    script: &str,
) -> Option<(
    std::process::Child,
    solstone_window_runtime::journal::Host,
    std::os::unix::net::UnixStream,
)> {
    use solstone_window_runtime::journal::Host;
    use std::io::Read;
    use std::os::unix::net::UnixListener;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("service");
    let listener = UnixListener::bind(&path).unwrap();
    let mut child = Command::new("python3")
        .arg("-ISc")
        .arg(format!(
            r#"
import os, signal, socket, sys
signal.alarm(10)
s = socket.socket(socket.AF_UNIX)
s.connect(sys.argv[1])
os.write(1,b'+')
{script}
signal.pause()
"#
        ))
        .arg(path)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdout.take().unwrap().read_exact(&mut [0]).unwrap();
    let (stream, _) = listener.accept().unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    match Host::peer(&stream) {
        Err(e) if e.raw_os_error() == Some(rustix::io::Errno::NOPROTOOPT.raw_os_error()) => {
            child.kill().unwrap();
            child.wait().unwrap();
            None
        }
        result => Some((child, result.unwrap(), stream)),
    }
}

#[cfg(test)]
#[test]
fn only_the_registered_role_and_explicit_denial_select_service() {
    assert_eq!(route(Some(1), Ok(())), Ok(None));
    assert_eq!(route(Some(1), classify(Some(3), b"blocked\n")), Ok(Some(1)));
    assert!(route(None::<u8>, classify(Some(3), b"blocked\n")).is_err());
    for result in [
        classify(Some(1), b"blocked\n"),
        classify(Some(3), b"blocked\nextra\n"),
        classify(Some(1), b"missing bwrap\n"),
        Err(Obstacle::default()),
    ] {
        assert!(route(Some(1), result).is_err());
    }
}

/// Failures from separate checks need not have the same cause or remedy.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WindowFailures(Vec<Obstacle>);

impl WindowFailures {
    fn combine(tiles: Result<(), Obstacle>, journal: Result<(), Obstacle>) -> Result<(), Self> {
        match (tiles, journal) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(tiles), Err(journal)) if tiles == journal => Err(Self(vec![Obstacle {
                affected: Affected::All,
                ..tiles
            }])),
            (tiles, journal) => Err(Self(
                tiles
                    .err()
                    .into_iter()
                    .chain(journal.err().map(|error| Obstacle {
                        affected: Affected::Journal,
                        ..error
                    }))
                    .collect(),
            )),
        }
    }

    /// Keep a second, unrelated diagnosis alongside the policy result.
    pub(crate) fn inline(&self, setup: setup::Availability) -> Option<String> {
        use setup::Availability;
        if setup == Availability::Damaged && !self.0.iter().any(Obstacle::known) {
            return Some(text!("linux.windows.damaged").to_owned());
        }
        if !self.0.iter().any(Obstacle::known) {
            return None;
        }
        let mut notices = Vec::new();
        for problem in &self.0 {
            if !problem.blocked && !problem.service_failed {
                if let Some(detail) = Self(vec![problem.clone()]).explain("", true) {
                    notices.push(detail);
                }
                continue;
            }
            let summary = match problem.affected {
                Affected::All => text!("linux.windows.inlineall"),
                Affected::Journal => text!("linux.windows.inlinejournal"),
                Affected::GlowAndTiles => text!("linux.windows.glowandtiles"),
            };
            let detail = match setup {
                Availability::Offer | Availability::Repair => text!("linux.windows.offer"),
                Availability::ServiceFailed if problem.service_failed => {
                    text!("linux.windows.servicefailed")
                }
                Availability::NewerPackage => text!("linux.windows.newer"),
                Availability::Damaged => text!("linux.windows.damaged"),
                Availability::MissingTools => text!("linux.windows.missingtools"),
                _ => text!("linux.windows.unavailable"),
            };
            notices.push(format!("{summary} {detail}"));
        }
        Some(notices.join("\n"))
    }

    /// The installer prints only problems with known remedies. Doctor also
    /// names a window that failed for a reason we couldn't identify.
    pub(crate) fn explain(&self, indent: &str, include_unknown: bool) -> Option<String> {
        self.explain_for(Manager::here(), indent, include_unknown)
    }

    fn explain_for(
        &self,
        manager: Option<Manager>,
        indent: &str,
        include_unknown: bool,
    ) -> Option<String> {
        let messages: Vec<_> = self
            .0
            .iter()
            .filter_map(|problem| {
                if let Some(message) = problem.explain_for(manager, indent) {
                    return Some(message);
                }
                if !include_unknown {
                    return None;
                }
                let mut message = match problem.affected {
                    Affected::All => message!("linux.doctor.windows.other", "url" => "support.solstone.app"),
                    Affected::Journal => message!("linux.doctor.windows.otherjournal", "url" => "support.solstone.app"),
                    Affected::GlowAndTiles => message!("linux.doctor.windows.othertiles", "url" => "support.solstone.app"),
                }.to_string();
                if let Some(detail) = &problem.detail {
                    message.push_str(&format!("\n{indent}--check [{detail}]"));
                }
                Some(message)
            })
            .collect();
        (!messages.is_empty()).then(|| messages.join(&format!("\n{indent}")))
    }
}

pub(crate) fn all() -> Result<(), WindowFailures> {
    std::thread::scope(|scope| {
        let tiles = scope.spawn(tiles);
        let journal = check(Role::Journal);
        WindowFailures::combine(
            tiles.join().unwrap_or_else(|_| Err(Obstacle::default())),
            journal,
        )
    })
}

fn check(role: Role) -> Result<(), Obstacle> {
    let result = ordinary(role);
    if !matches!(&result, Err(e) if e.blocked) || !role.registered() {
        return result;
    }
    let mut command = Command::new(launcher(role));
    command.envs(crate::desktop_session::display_environment_for_children());
    let Some(wrapper) = installed_wrapper() else {
        return result;
    };
    let probe = solstone_window_runtime::display::probe(&wrapper, &command, role);
    if probe
        .as_ref()
        .is_err_and(solstone_window_runtime::channel::account_state_error)
    {
        return Err(Obstacle {
            service_failed: true,
            detail: Some("account-state".into()),
            ..Default::default()
        });
    }
    registered_result(probe.is_ok())
}

fn registered_result(ready: bool) -> Result<(), Obstacle> {
    ready.then_some(()).ok_or_else(|| Obstacle {
        service_failed: true,
        detail: Some("window-service".into()),
        ..Obstacle::default()
    })
}

fn ordinary(role: Role) -> Result<(), Obstacle> {
    let program = launcher(role);
    let Some(program) = crate::service::current_executable()
        .ok()
        .and_then(|executable| Some(executable.parent()?.join(program)))
    else {
        return Err(Obstacle::default());
    };
    answer(
        Command::new(program)
            .arg("--check")
            .envs(crate::desktop_session::display_environment_for_children()),
        CHECK_TIMEOUT,
    )
}

fn answer(launcher: &mut Command, limit: Duration) -> Result<(), Obstacle> {
    let output =
        crate::bounded_process::run(launcher, Some(limit), 64 * 1024).map_err(|error| {
            Obstacle {
                detail: Some(format!("launch={:?}", error.kind())),
                ..Obstacle::default()
            }
        })?;
    check_output(output)
}

fn check_output(output: crate::bounded_process::Output) -> Result<(), Obstacle> {
    if !output.timed_out && !output.truncated {
        match classify(output.status.code(), &output.stdout) {
            Ok(()) => return Ok(()),
            Err(problem) if problem.known() => return Err(problem),
            Err(_) => {}
        }
    }
    let mut detail = if output.timed_out {
        "timeout".to_owned()
    } else if let Some(code) = output.status.code() {
        format!("exit={code}")
    } else {
        format!("signal={}", output.status.signal().unwrap_or_default())
    };
    if output.truncated {
        detail.push_str(" truncated");
    }
    // System tools can print private paths or terminal control sequences.
    // Keep only a fixed category, even in local output.
    if !output.stderr.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        detail.push_str(if stderr.contains("Permission denied") {
            " stderr=EACCES"
        } else if stderr.contains("Operation not permitted") {
            " stderr=EPERM"
        } else if stderr.contains("No such file or directory") {
            " stderr=ENOENT"
        } else if stderr.contains("error while loading shared libraries") {
            " stderr=loader"
        } else {
            " stderr=other"
        });
    }
    Err(Obstacle {
        detail: Some(detail),
        ..Obstacle::default()
    })
}

fn classify(code: Option<i32>, stdout: &[u8]) -> Result<(), Obstacle> {
    if code == Some(0) && stdout.is_empty() {
        return Ok(());
    }
    if !matches!(code, Some(1 | 3)) || !stdout.ends_with(b"\n") {
        return Err(Obstacle::default());
    }
    let Ok(lines) = std::str::from_utf8(stdout) else {
        return Err(Obstacle::default());
    };
    if code == Some(3) && lines == "blocked\n" {
        return Err(Obstacle {
            blocked: true,
            ..Obstacle::default()
        });
    }
    let mut missing = Vec::new();
    for line in lines.lines() {
        let Some(name) = line.strip_prefix("missing ") else {
            return Err(Obstacle::default());
        };
        if name.is_empty()
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".+-_".contains(&c))
        {
            return Err(Obstacle::default());
        }
        missing.push(name.to_owned());
    }
    missing.sort();
    missing.dedup();
    Err(Obstacle {
        missing,
        ..Obstacle::default()
    })
}

impl Obstacle {
    fn summary(&self) -> &str {
        match self.affected {
            Affected::GlowAndTiles => text!("linux.windows.glowandtiles"),
            Affected::Journal => text!("linux.windows.journalonly"),
            Affected::All => text!("linux.windows.cantopen"),
        }
    }

    fn known(&self) -> bool {
        self.blocked || self.service_failed || !self.missing.is_empty()
    }

    /// For a desktop notification, which can't be copied from. Nothing when the
    /// cause isn't known.
    pub(crate) fn notice(&self) -> Option<String> {
        self.known().then(Self::tile_notice)
    }

    pub(crate) fn tile_notice() -> String {
        message!("linux.windows.notice", "command" => "solstone-linux doctor").to_string()
    }

    /// What is wrong and the command that fixes it, on lines that start with
    /// `indent` after the first. Nothing when the cause isn't known.
    pub(crate) fn explain(&self, indent: &str) -> Option<String> {
        self.explain_for(Manager::here(), indent)
    }

    fn explain_for(&self, manager: Option<Manager>, indent: &str) -> Option<String> {
        if !self.known() {
            return None;
        }
        let mut said = self.summary().to_owned();
        if !self.missing.is_empty() {
            said.push(' ');
            said.push_str(&message!(
                "linux.windows.missing",
                "names" => self.missing.join(", ")
            ));
        }
        if self.missing.is_empty() {
            let detail = if self.service_failed {
                text!("linux.windows.servicefailed")
            } else {
                text!("linux.windows.blocked")
            };
            said.push_str(&format!("\n{indent}{detail}"));
            return Some(said);
        }
        let command =
            manager.and_then(|manager| manager.install(&manager.packages(&self.missing)?));
        if command.is_none() {
            said.push_str(&format!(
                "\n{indent}{}",
                text!("linux.windows.unknownpackage")
            ));
        }
        if let Some(command) = command {
            said.push_str(&format!(
                "\n{indent}{}\n{indent}{command}",
                text!("linux.windows.fix")
            ));
        }
        Some(said)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Manager {
    Apt,
    Zypper,
    Dnf,
    Pacman,
}

impl Manager {
    fn here() -> Option<Self> {
        [
            ("apt-get", Self::Apt),
            ("zypper", Self::Zypper),
            ("dnf", Self::Dnf),
            ("pacman", Self::Pacman),
        ]
        .into_iter()
        .find(|(program, _)| Path::new("/usr/bin").join(program).exists())
        .map(|(_, manager)| manager)
    }

    /// The packages that bring `names`, or nothing when one isn't in the table.
    fn packages(self, names: &[String]) -> Option<Vec<String>> {
        let mut packages = Vec::new();
        for name in names {
            let row = LIBRARIES
                .lines()
                .map(|line| line.split('\t').collect::<Vec<_>>())
                .find(|row| row.first().is_some_and(|first| first == name))?;
            let [_, debian, arch] = row[..] else {
                return None;
            };
            let package = match self {
                Self::Apt => debian.to_owned(),
                Self::Pacman => arch.to_owned(),
                // Both find a library by its name.
                Self::Zypper | Self::Dnf if name.contains(".so.") => format!("'{name}()(64bit)'"),
                Self::Zypper | Self::Dnf => debian.to_owned(),
            };
            if !packages.contains(&package) {
                packages.push(package);
            }
        }
        Some(packages)
    }

    fn install(self, packages: &[String]) -> Option<String> {
        if packages.is_empty() {
            return None;
        }
        let packages = packages.join(" ");
        Some(match self {
            // A new system has no package index yet and finds nothing without one. An
            // old index still helps when one of its sources doesn't answer.
            Self::Apt => format!("sudo apt update; sudo apt install {packages}"),
            Self::Zypper => format!("sudo zypper install {packages}"),
            Self::Dnf => format!("sudo dnf install {packages}"),
            Self::Pacman => format!("sudo pacman -S --needed {packages}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lacking(names: &[&str], blocked: bool) -> Obstacle {
        let mut missing: Vec<_> = names.iter().map(|name| name.to_string()).collect();
        missing.dedup();
        Obstacle {
            missing,
            blocked,
            ..Obstacle::default()
        }
    }

    #[test]
    fn inline_results_preserve_both_causes_and_hide_an_inconclusive_check() {
        let notice = |a, b| {
            WindowFailures::combine(a, b)
                .err()
                .and_then(|f| f.inline(setup::Availability::Unavailable))
        };
        assert_eq!(notice(Err(Obstacle::default()), Ok(())), None);
        let blocked = classify(Some(3), b"blocked\n");
        let missing = classify(Some(1), b"missing libtest.so\n");
        for result in [
            notice(blocked.clone(), missing.clone()),
            notice(missing, blocked),
        ] {
            let result = result.unwrap();
            assert!(result.contains("libtest.so"));
            assert!(result.contains(text!("linux.windows.unavailable")));
        }
    }

    #[test]
    fn a_diagnostic_needs_a_complete_consistent_answer() {
        assert_eq!(classify(Some(0), b""), Ok(()));
        assert_eq!(classify(Some(3), b"blocked\n"), Err(lacking(&[], true)));
        for code in [1, 3] {
            assert_eq!(
                classify(Some(code), b"missing bwrap\nmissing bwrap\n"),
                Err(lacking(&["bwrap"], false))
            );
        }
        for (code, bytes) in [
            (Some(0), &b"blocked\n"[..]),
            (None, b"blocked\n"),
            (Some(1), b"blocked\n"),
            (Some(3), b"blocked"),
            (Some(3), b""),
            (Some(3), b"missing x\nblocked\n"),
            (Some(3), b"missing \xff\n"),
            (Some(4), b"blocked\n"),
        ] {
            assert_eq!(classify(code, bytes), Err(Obstacle::default()));
        }
    }

    #[test]
    fn an_interrupted_answer_is_not_a_refusal() {
        use std::os::unix::process::ExitStatusExt;
        for (truncated, timed_out) in [(true, false), (false, true)] {
            let output = crate::bounded_process::Output {
                timed_out,
                truncated,
                status: std::process::ExitStatus::from_raw(3 << 8),
                stdout: b"blocked\n".to_vec(),
                stderr: vec![],
            };
            let failure = check_output(output).unwrap_err();
            assert!(!failure.known());
            assert!(failure.detail.unwrap().contains(if timed_out {
                "timeout"
            } else {
                "truncated"
            }));
        }
    }

    #[test]
    fn the_installer_skips_only_the_unknown_problem() {
        let unknown = Obstacle {
            detail: Some("timeout".into()),
            ..Obstacle::default()
        };
        let known = lacking(&["bwrap"], false);
        for (tiles, journal, affected) in [
            (unknown.clone(), known.clone(), Affected::Journal),
            (known.clone(), unknown.clone(), Affected::GlowAndTiles),
        ] {
            let errors = WindowFailures::combine(Err(tiles), Err(journal)).unwrap_err();
            assert_eq!(errors.0.len(), 2);
            let summary = Obstacle {
                affected,
                ..known.clone()
            };
            assert_eq!(
                errors.explain_for(Some(Manager::Apt), "", false),
                summary.explain_for(Some(Manager::Apt), "")
            );
            let doctor = errors
                .explain_for(Some(Manager::Apt), "      ", true)
                .unwrap();
            for problem in errors.0 {
                assert_eq!(doctor.contains(problem.summary()), problem.known());
            }
            let expected = if affected == Affected::Journal {
                message!("linux.doctor.windows.othertiles", "url" => "support.solstone.app")
            } else {
                message!("linux.doctor.windows.otherjournal", "url" => "support.solstone.app")
            };
            assert!(doctor.contains(&expected.to_string()));
            assert!(doctor.contains("--check [timeout]"));
            assert!(
                !doctor.contains(
                    &message!("linux.doctor.windows.other", "url" => "support.solstone.app")
                        .to_string()
                )
            );
        }
        let errors = WindowFailures::combine(Err(unknown.clone()), Err(unknown)).unwrap_err();
        assert_eq!(errors.explain_for(Some(Manager::Apt), "", false), None);
        assert_eq!(errors.0.len(), 1);
        assert_eq!(errors.0[0].affected, Affected::All);
        assert_eq!(WindowFailures::combine(Ok(()), Ok(())), Ok(()));
    }

    #[test]
    fn one_command_brings_everything_that_is_missing() {
        let both = lacking(
            &["xdg-dbus-proxy", "libwebpmux.so.3", "libwebpdemux.so.2"],
            false,
        );
        for (manager, command) in [
            (
                Manager::Apt,
                "sudo apt update; sudo apt install xdg-dbus-proxy libwebpmux3 libwebpdemux2",
            ),
            (
                Manager::Dnf,
                "sudo dnf install xdg-dbus-proxy 'libwebpmux.so.3()(64bit)' 'libwebpdemux.so.2()(64bit)'",
            ),
            (
                Manager::Zypper,
                "sudo zypper install xdg-dbus-proxy 'libwebpmux.so.3()(64bit)' 'libwebpdemux.so.2()(64bit)'",
            ),
            (
                Manager::Pacman,
                "sudo pacman -S --needed xdg-dbus-proxy libwebp",
            ),
        ] {
            let said = both.explain_for(Some(manager), "").unwrap();
            assert_eq!(said.lines().last(), Some(command));
            for name in &both.missing {
                assert!(said.lines().next().unwrap().contains(name.as_str()));
            }
        }
    }

    #[test]
    fn sandbox_failure_never_recommends_switching_installs_or_changing_policy() {
        let blocked = lacking(&[], true);
        let said = blocked.explain_for(Some(Manager::Apt), "").unwrap();
        assert!(said.contains(text!("linux.windows.blocked")));
        assert!(!said.contains("sudo") && !said.contains("--uninstall"));
        let unknown_library = lacking(&["libnew.so.9", "bwrap"], true);
        let said = unknown_library.explain_for(Some(Manager::Apt), "").unwrap();
        assert!(said.contains("libnew.so.9") && !said.contains("sudo"));
    }

    #[test]
    fn unknown_errors_keep_only_safe_details_in_local_doctor() {
        use std::os::unix::process::ExitStatusExt;
        for (status, stderr, expected) in [
            (
                1 << 8,
                &b"/home/private/secret: Permission denied\x1b[31m"[..],
                "exit=1 stderr=EACCES",
            ),
            (4 << 8, b"", "exit=4"),
            (9, b"secret", "signal=9 stderr=other"),
        ] {
            let error = check_output(crate::bounded_process::Output {
                status: std::process::ExitStatus::from_raw(status),
                stderr: stderr.to_vec(),
                stdout: vec![],
                timed_out: false,
                truncated: false,
            })
            .unwrap_err();
            assert!(
                error.explain_for(Some(Manager::Apt), "").is_none() && error.notice().is_none()
            );
            let issues = WindowFailures::combine(Err(error), Err(lacking(&[], true))).unwrap_err();
            let doctor = issues.explain_for(Some(Manager::Apt), "", true).unwrap();
            assert!(doctor.contains(expected));
            assert!(
                !doctor.contains("secret") && !doctor.contains("/home") && !doctor.contains('\x1b')
            );
            let installer = issues.explain_for(Some(Manager::Apt), "", false).unwrap();
            assert!(!installer.contains("--check") && !installer.contains("secret"));
        }
    }

    #[test]
    fn an_unlisted_library_is_named_without_a_command() {
        let said = lacking(&["libnew.so.9", "bwrap"], false)
            .explain_for(Some(Manager::Apt), "")
            .unwrap();
        assert!(
            said.contains("libnew.so.9") && !said.contains("sudo"),
            "{said}"
        );
        let said = lacking(&["bwrap"], false).explain_for(None, "").unwrap();
        assert!(said.contains("bwrap") && !said.contains("sudo"), "{said}");
    }

    #[test]
    fn an_unknown_cause_is_an_obstacle_with_nothing_to_say() {
        let unknown = classify(Some(3), b"refused sockets\n").unwrap_err();
        assert_eq!(unknown, Obstacle::default());
        assert_eq!(unknown.notice(), None);
        assert_eq!(unknown.explain_for(Some(Manager::Apt), ""), None);
    }

    #[cfg(feature = "full-tests")]
    #[test]
    fn failed_or_slow_checks_are_inconclusive() {
        let launcher = |script: &str| {
            answer(
                Command::new("sh").args(["-c", script]),
                Duration::from_millis(500),
            )
        };
        assert_eq!(launcher("exit 0"), Ok(()));
        let start = std::time::Instant::now();
        let slow = launcher("echo missing bwrap; exec sleep 5").unwrap_err();
        assert_eq!(slow.detail.as_deref(), Some("timeout"));
        assert!(start.elapsed() < Duration::from_secs(4));
        let long = launcher("echo missing bwrap; head -c 70000 /dev/zero >&2; exit 3").unwrap_err();
        assert!(!long.known() && long.detail.unwrap().contains("truncated"));
        let absent = answer(
            &mut Command::new("/nonexistent/launcher"),
            Duration::from_millis(500),
        )
        .unwrap_err();
        assert_eq!(absent.detail.as_deref(), Some("launch=NotFound"));
    }

    /// An owner told to install a package by hand would have got it with ours.
    #[test]
    fn the_deb_recommends_every_package_in_the_table() {
        let manifest: toml::Table = include_str!("../Cargo.toml").parse().unwrap();
        let recommends = manifest["package"]["metadata"]["deb"]["recommends"]
            .as_str()
            .unwrap();
        let recommended: Vec<&str> = recommends
            .split(',')
            .filter_map(|item| item.split_whitespace().next())
            .collect();
        for line in LIBRARIES.lines().filter(|line| !line.starts_with('#')) {
            let row: Vec<&str> = line.split('\t').collect();
            assert_eq!(row.len(), 3, "{line}");
            assert!(recommended.contains(&row[1]), "{line}");
        }
    }
}
