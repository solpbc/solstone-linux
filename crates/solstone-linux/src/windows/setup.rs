// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Read-only checks for a remedy. Registration and launch both independently
//! validate their inputs. Neither the distro name nor a failed launch suffices.
use super::{Role, WindowFailures, home_wrapper};
use crate::bounded_process;
use solstone_window_runtime::{display, setup::Setup};
use std::{fs, os::unix::fs::FileTypeExt, process::Command, time::Duration};

const PACKAGE: &str = "solstone-window-service";
const DEPENDENCIES: &[&str] = &[
    "systemd",
    "python3",
    "util-linux",
    "bubblewrap",
    "xdg-dbus-proxy",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Availability {
    Unavailable,
    Offer,
    Repair,
    ServiceFailed,
    NewerPackage,
    MissingTools,
    Damaged,
}

fn run(cmd: &mut Command) -> Option<bounded_process::Output> {
    let output = bounded_process::run(
        cmd.env_clear()
            .env("LC_ALL", "C")
            .env("PATH", "/usr/bin:/bin"),
        Some(Duration::from_secs(2)),
        512 * 1024,
    )
    .ok()?;
    (!output.timed_out && !output.truncated).then_some(output)
}

fn query(cmd: &mut Command) -> Option<String> {
    let output = run(cmd)?;
    output.status.success().then_some(())?;
    String::from_utf8(output.stdout).ok()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Namespaces {
    Allowed,
    UidMap,
    Nested,
    Unknown,
}

fn classify(code: Option<i32>, stdout: &[u8], stderr: &[u8]) -> Namespaces {
    if !stdout.is_empty() {
        return Namespaces::Unknown;
    }
    match (code, stderr) {
        (Some(0), b"") => Namespaces::Allowed,
        (Some(1), b"bwrap: setting up uid map: Permission denied\n") => Namespaces::UidMap,
        (Some(1), b"bwrap: No permissions to create a new namespace, likely because the kernel does not allow non-privileged user namespaces. See <https://deb.li/bubblewrap> or <file:///usr/share/doc/bubblewrap/README.Debian.gz>.\n") => Namespaces::Nested,
        _ => Namespaces::Unknown,
    }
}

fn namespaces(nested: bool) -> Namespaces {
    let mut cmd = Command::new("/usr/bin/bwrap");
    if nested {
        cmd.args(["--dev-bind", "/", "/", "--", "/usr/bin/bwrap"]);
    }
    cmd.args(["--ro-bind", "/", "/", "--", "/usr/bin/true"]);
    let Some(output) = run(&mut cmd) else {
        return Namespaces::Unknown;
    };
    classify(output.status.code(), &output.stdout, &output.stderr)
}

fn supported(os: &str, version: &str, namespaces: impl Fn(bool) -> Namespaces) -> bool {
    let field = |key: &str| {
        os.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.trim_matches('"'))
    };
    let version = version
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse::<u32>().ok());
    match (field("ID"), field("VERSION_ID"), version) {
        (Some("ubuntu"), Some("24.04"), Some(255)) => namespaces(false) == Namespaces::UidMap,
        (Some("ubuntu"), Some("26.04" | "26.10"), Some(257..))
        | (Some("linuxmint"), Some("27" | "27.0"), Some(257..)) => {
            namespaces(false) == Namespaces::Allowed && namespaces(true) == Namespaces::Nested
        }
        _ => false,
    }
}

fn local_account(passwd: &str, uid: u32, gid: u32, home: &str) -> bool {
    let uid = uid.to_string();
    let mut accounts = passwd
        .lines()
        .map(|row| row.split(':').collect::<Vec<_>>())
        .filter(|fields| fields.get(2) == Some(&uid.as_str()));
    let Some(row) = accounts.next() else {
        return false;
    };
    matches!(row.as_slice(),[name,_,_,group,_,dir,shell]
        if !name.is_empty() && *dir == home && home.starts_with("/home/")
        && group.parse::<u32>() == Ok(gid) && (1..=i32::MAX as u32).contains(&gid)
        && gid != 65534 && !matches!(*shell,"/bin/false"|"/usr/sbin/nologin"))
        && accounts.next().is_none()
}

fn packages() -> Option<String> {
    query(
        Command::new("/usr/bin/dpkg-query")
            .args(["-W", r"-f=${Package}\t${db:Status-Status}\t${Version}\n"]),
    )
}

fn version<'a>(packages: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
    packages.lines().find_map(|line| {
        let mut fields = line.split('\t');
        if fields.next()? != name {
            return None;
        }
        Some((fields.next()?, fields.next()?))
    })
}

fn completed() -> bool {
    use std::os::unix::fs::MetadataExt;
    let uid = rustix::process::getuid().as_raw();
    fs::symlink_metadata(format!("/var/lib/solstone-windows/{uid}.ready"))
        .is_ok_and(|m| m.is_file() && m.uid() == 0 && m.mode() & 0o7777 == 0o644 && m.len() == 0)
}

pub(crate) fn registered() -> bool {
    completed()
        && Role::Tile.registered()
        && Role::Journal.registered()
        && packages().is_some_and(|rows| matches!(version(&rows, PACKAGE), Some(("installed", _))))
}

fn choice(failures: &WindowFailures, tile: bool, journal: bool, complete: bool) -> Availability {
    if failures.0.is_empty() || failures.0.iter().any(|e| !e.blocked && !e.service_failed) {
        return Availability::Unavailable;
    }
    if failures
        .0
        .iter()
        .any(|e| e.detail.as_deref() == Some("account-state"))
    {
        return Availability::ServiceFailed;
    }
    if tile && journal && complete {
        return if failures.0.iter().any(|e| e.service_failed) {
            Availability::ServiceFailed
        } else {
            Availability::Unavailable
        };
    }
    if tile || journal || complete {
        Availability::Repair
    } else {
        Availability::Offer
    }
}

pub(crate) fn prepare(failures: &WindowFailures) -> Result<(Availability, Setup), Availability> {
    let wrapper = home_wrapper().ok_or(Availability::Unavailable)?;
    if !solstone_window_runtime::has_proof(&wrapper)
        && failures.0.iter().all(|e| e.missing.is_empty())
    {
        return Err(Availability::Damaged);
    }
    let choice = choice(
        failures,
        Role::Tile.registered(),
        Role::Journal.registered(),
        completed(),
    );
    if !matches!(choice, Availability::Offer | Availability::Repair) {
        return Err(choice);
    }
    compatible().ok_or(Availability::Unavailable)?;
    let rows = prerequisites().ok_or(Availability::MissingTools)?;
    let setup = Setup::prepare(&wrapper).map_err(|_| Availability::Damaged)?;
    if !can_install(&setup, &rows).ok_or(Availability::MissingTools)? {
        return Err(Availability::NewerPackage);
    }
    Ok((choice, setup))
}

fn compatible() -> Option<()> {
    let os = fs::read_to_string("/etc/os-release").ok()?;
    let version_text = query(Command::new("/usr/bin/systemctl").arg("--version"))?;
    let home = std::env::var("HOME").ok()?;
    if !supported(&os, &version_text, namespaces)
        || !local_account(
            &fs::read_to_string("/etc/passwd").ok()?,
            rustix::process::getuid().as_raw(),
            rustix::process::getgid().as_raw(),
            &home,
        )
        || !fs::metadata("/run/systemd/system").ok()?.is_dir()
        || !fs::metadata("/run/dbus/system_bus_socket")
            .ok()?
            .file_type()
            .is_socket()
    {
        return None;
    }
    display::preflight(
        Command::new("window").envs(crate::desktop_session::display_environment_for_children()),
    )
    .ok()?;
    Some(())
}

fn prerequisites() -> Option<String> {
    for tool in [
        "pkexec",
        "dpkg",
        "systemd-sysusers",
        "setpriv",
        "timeout",
        "python3",
        "xdg-dbus-proxy",
    ] {
        rustix::fs::access(format!("/usr/bin/{tool}"), rustix::fs::Access::EXEC_OK).ok()?;
    }
    let rows = packages()?;
    if !DEPENDENCIES
        .iter()
        .all(|name| matches!(version(&rows, name), Some(("installed", _))))
    {
        return None;
    }
    Some(rows)
}

fn can_install(setup: &Setup, rows: &str) -> Option<bool> {
    if let Some((status, installed)) = version(rows, PACKAGE)
        && !matches!(status, "config-files" | "not-installed")
    {
        let candidate = query(
            Command::new("/usr/bin/dpkg-deb")
                .args(["--field", "-", "Version"])
                .stdin(setup.package_reader().ok()?),
        )?;
        let compare = run(Command::new("/usr/bin/dpkg").args([
            "--compare-versions",
            candidate.trim(),
            "ge",
            installed,
        ]))?;
        match compare.status.code() {
            Some(0) => {}
            Some(1) => return Some(false),
            _ => return None,
        }
    }
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::super::{Affected, Obstacle, registered_result};
    use super::*;

    #[test]
    fn only_observed_permission_failures_on_supported_hosts() {
        let uid = classify(
            Some(1),
            b"",
            b"bwrap: setting up uid map: Permission denied\n",
        );
        let second = classify(Some(1),b"",b"bwrap: No permissions to create a new namespace, likely because the kernel does not allow non-privileged user namespaces. See <https://deb.li/bubblewrap> or <file:///usr/share/doc/bubblewrap/README.Debian.gz>.\n");
        assert_eq!(uid, Namespaces::UidMap);
        assert_eq!(second, Namespaces::Nested);
        for (exit, error) in [
            (Some(1), "Operation not permitted\n"),
            (None, ""),
            (Some(2), "bwrap: setting up uid map: Permission denied\n"),
            (
                Some(1),
                "bwrap: setting up uid map: Permission denied\nextra\n",
            ),
        ] {
            assert_eq!(classify(exit, b"", error.as_bytes()), Namespaces::Unknown);
        }
        let noble = "ID=ubuntu\nVERSION_ID=\"24.04\"";
        assert!(supported(noble, "systemd 255", |_| Namespaces::UidMap));
        assert!(!supported(noble, "systemd 256", |_| Namespaces::UidMap));
        for os in [
            "ID=ubuntu\nVERSION_ID=26.04",
            "ID=linuxmint\nVERSION_ID=\"27\"",
        ] {
            assert!(supported(os, "systemd 259", |nested| if nested {
                Namespaces::Nested
            } else {
                Namespaces::Allowed
            }));
            for state in [Namespaces::Allowed, Namespaces::Nested, Namespaces::Unknown] {
                assert!(!supported(os, "systemd 259", |_| state));
            }
        }
        assert!(!supported(
            "ID=debian\nVERSION_ID=13",
            "systemd 259",
            |_| panic!()
        ));
    }

    #[test]
    fn the_account_and_package_must_be_eligible_here() {
        let row = "normal:x:1001:1002::/home/normal:/bin/bash\n";
        let check = |rows: &str| local_account(rows, 1001, 1002, "/home/normal");
        assert!(check(row));
        assert!(!check(&row.repeat(2)));
        assert!(!check(&row.replace("1002", "1003")));
        assert!(!check(&row.replace("/bin/bash", "/bin/false")));
        let packages = "systemd\tinstalled\t255\nsolstone-window-service\tunpacked\t2.0.1-1\n";
        assert_eq!(version(packages, PACKAGE), Some(("unpacked", "2.0.1-1")));
        assert_eq!(version(packages, "systemd"), Some(("installed", "255")));
        assert_eq!(version(packages, "other"), None);
    }

    #[test]
    fn both_roles_must_work_and_only_missing_registration_is_repairable() {
        let blocked = || {
            Err(Obstacle {
                blocked: true,
                ..Default::default()
            })
        };
        let missing = WindowFailures::combine(blocked(), blocked()).unwrap_err();
        assert_eq!(choice(&missing, false, false, false), Availability::Offer);
        assert_eq!(
            choice(&missing, true, true, true),
            Availability::Unavailable
        );
        let unknown = WindowFailures::combine(blocked(), Err(Obstacle::default())).unwrap_err();
        assert_eq!(
            choice(&unknown, false, false, false),
            Availability::Unavailable
        );
        for tile in [true, false] {
            let roles = |other| {
                if tile {
                    WindowFailures::combine(Ok(()), other)
                } else {
                    WindowFailures::combine(other, Ok(()))
                }
            };
            assert!(roles(registered_result(true)).is_ok());
            assert_eq!(
                choice(&roles(blocked()).unwrap_err(), tile, !tile, false),
                Availability::Repair
            );
            let failed = roles(registered_result(false)).unwrap_err();
            assert_eq!(
                failed.0[0].affected,
                if tile {
                    Affected::Journal
                } else {
                    Affected::GlowAndTiles
                }
            );
            assert_eq!(
                choice(&failed, true, true, true),
                Availability::ServiceFailed
            );
            assert_eq!(choice(&failed, true, true, false), Availability::Repair);
            assert_eq!(choice(&failed, tile, !tile, false), Availability::Repair);
            let mut local = failed;
            local.0[0].detail = Some("account-state".into());
            assert_eq!(
                choice(&local, true, true, false),
                Availability::ServiceFailed
            );
        }
    }
}
