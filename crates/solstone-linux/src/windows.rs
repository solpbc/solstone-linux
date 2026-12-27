// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Why the journal window, tiles and glow can't open on this computer, and what
//! the owner can do about it. Their launchers' `--check` says what is wrong.

use solstone_i18n::{message, text};
use std::{fs, path::Path, process::Command, time::Duration};

/// At least twice the slowest cold check measured on a supported distribution
/// (3.5 s).
const CHECK_TIMEOUT: Duration = Duration::from_secs(8);
/// What they need from the system, with the packages that bring it.
const LIBRARIES: &str = include_str!("../../../packaging/window-libraries.tsv");
/// Turns on the AppArmor rules our package brings. One that is there already stays.
const RULES: &str = "sudo ln -s /usr/share/solstone-linux/apparmor/solstone-linux-* /etc/apparmor.d/; \
     sudo apparmor_parser -r /etc/apparmor.d/solstone-linux-*";
/// Changes an install in the home folder to the package. The journal stays paired.
/// Every Ubuntu has `wget`, and not every one has `curl`. `sudo` comes before the
/// app is removed: someone who can't use it keeps what they have.
const SWITCH: &str = "wget -O solstone-install.sh https://solstone.app/install.sh \
     && sudo -v && sh solstone-install.sh --uninstall --components desktop \
     && sh solstone-install.sh --components desktop --route package";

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
    /// Ubuntu keeps WebKit from starting its sandbox without a rule for it.
    pub(crate) blocked: Option<Install>,
}

/// Where the app that Ubuntu blocks is installed. Only the package has rules, for
/// files no other program can replace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Install {
    Home,
    Package,
}

/// Whether glow and tiles can open. Blocks while their launcher checks its files.
pub(crate) fn tiles() -> Result<(), Obstacle> {
    check("solstone-linux-tile")
}

/// Whether glow, tiles and the journal window can open.
pub(crate) fn all() -> Result<(), Obstacle> {
    let (tiles, journal) = std::thread::scope(|scope| {
        let tiles = scope.spawn(tiles);
        let journal = check("solstone-linux-journal");
        (
            tiles.join().unwrap_or_else(|_| Err(Obstacle::default())),
            journal,
        )
    });
    match (tiles, journal) {
        (Ok(()), Ok(())) => Ok(()),
        (Ok(()), Err(journal)) => Err(Obstacle {
            affected: Affected::Journal,
            ..journal
        }),
        (Err(tiles), Ok(())) => Err(tiles),
        (Err(mut tiles), Err(journal)) => {
            tiles.affected = Affected::All;
            tiles.missing.extend(journal.missing);
            tiles.missing.sort();
            tiles.missing.dedup();
            tiles.blocked = tiles.blocked.or(journal.blocked);
            Err(tiles)
        }
    }
}

fn check(program: &str) -> Result<(), Obstacle> {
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
    match crate::bounded_process::run(launcher, Some(limit), 64 * 1024) {
        Ok(output) if output.status.success() && !output.timed_out => Ok(()),
        Ok(output) => Err(obstacle(
            &String::from_utf8_lossy(&output.stdout),
            ubuntu_restricts().then(|| {
                if Path::new(launcher.get_program()).starts_with("/usr/bin") {
                    Install::Package
                } else {
                    Install::Home
                }
            }),
        )),
        Err(_) => Err(Obstacle::default()),
    }
}

/// Ubuntu's setting, or its rule for `bwrap`, which systems made from it can have
/// without the setting.
fn ubuntu_restricts() -> bool {
    fs::read_to_string("/proc/sys/kernel/apparmor_restrict_unprivileged_userns")
        .is_ok_and(|value| value.trim() == "1")
        || Path::new("/etc/apparmor.d/bwrap-userns-restrict").exists()
}

/// `restricted`: the install, where Ubuntu's rules apply. Other systems can block a
/// sandbox too, and our package wouldn't help there.
fn obstacle(stdout: &str, restricted: Option<Install>) -> Obstacle {
    let mut missing: Vec<String> = Vec::new();
    for name in stdout
        .lines()
        .filter_map(|line| line.strip_prefix("missing "))
    {
        // The loader names a library again for everything that needs it.
        if !missing.iter().any(|listed| listed == name) {
            missing.push(name.to_owned());
        }
    }
    Obstacle {
        affected: Affected::default(),
        missing,
        blocked: restricted.filter(|_| stdout.lines().any(|line| line == "blocked")),
    }
}

impl Obstacle {
    fn known(&self) -> bool {
        self.blocked.is_some() || !self.missing.is_empty()
    }

    /// For a desktop notification, which can't be copied from. Nothing when the
    /// cause isn't known.
    pub(crate) fn notice(&self) -> Option<String> {
        self.known().then(|| {
            message!("linux.windows.notice", "command" => "solstone-linux doctor").to_string()
        })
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
        let mut said = match self.affected {
            Affected::GlowAndTiles => text!("linux.windows.glowandtiles"),
            Affected::Journal => text!("linux.windows.journalonly"),
            Affected::All => text!("linux.windows.cantopen"),
        }
        .to_owned();
        if !self.missing.is_empty() {
            said.push(' ');
            said.push_str(&message!(
                "linux.windows.missing",
                "names" => self.missing.join(", ")
            ));
        }
        let packages = manager.and_then(|manager| manager.packages(&self.missing));
        if self.blocked != Some(Install::Home) && packages.is_none() {
            said.push_str(&format!(
                "\n{indent}{}",
                text!("linux.windows.unknownpackage")
            ));
        }
        let install = manager
            .zip(packages)
            .and_then(|(manager, packages)| manager.install(&packages));
        let command = match self.blocked {
            // The package brings the libraries too.
            Some(Install::Home) => {
                said.push_str(&format!("\n{indent}{}", text!("linux.windows.homefolder")));
                Some(SWITCH.to_owned())
            }
            Some(Install::Package) => {
                said.push_str(&format!("\n{indent}{}", text!("linux.windows.blocked")));
                Some(
                    install
                        .map_or_else(|| RULES.to_owned(), |install| format!("{install}; {RULES}")),
                )
            }
            None => install,
        };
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

    fn lacking(names: &[&str], blocked: Option<Install>) -> Obstacle {
        let mut stdout: String = names
            .iter()
            .map(|name| format!("missing {name}\n"))
            .collect();
        if blocked.is_some() {
            stdout.push_str("blocked\n");
        }
        obstacle(&stdout, blocked)
    }

    #[test]
    fn one_command_brings_everything_that_is_missing() {
        let both = lacking(
            &["xdg-dbus-proxy", "libwebpmux.so.3", "libwebpdemux.so.2"],
            None,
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
    fn where_ubuntu_blocks_them_one_command_still_brings_everything() {
        let command = |install| {
            lacking(&["libwebpmux.so.3", "libwebpmux.so.3"], Some(install))
                .explain_for(Some(Manager::Apt), "  ")
                .unwrap()
                .lines()
                .last()
                .unwrap()
                .to_owned()
        };
        assert_eq!(command(Install::Home), format!("  {SWITCH}"));
        assert_eq!(
            command(Install::Package),
            format!("  sudo apt update; sudo apt install libwebpmux3; {RULES}")
        );
        // Where Ubuntu's rules don't apply, neither command would help.
        assert_eq!(obstacle("blocked\n", None), Obstacle::default());
    }

    #[test]
    fn an_unlisted_library_is_named_without_a_command() {
        let said = lacking(&["libnew.so.9", "bwrap"], None)
            .explain_for(Some(Manager::Apt), "")
            .unwrap();
        assert!(
            said.contains("libnew.so.9") && !said.contains("sudo"),
            "{said}"
        );
        let said = lacking(&["bwrap"], None).explain_for(None, "").unwrap();
        assert!(said.contains("bwrap") && !said.contains("sudo"), "{said}");
    }

    #[test]
    fn an_unknown_cause_is_an_obstacle_with_nothing_to_say() {
        let unknown = obstacle("refused sockets\n", Some(Install::Home));
        assert_eq!(unknown, Obstacle::default());
        assert_eq!(unknown.notice(), None);
        assert_eq!(unknown.explain(""), None);
        let launcher = |script: &str| {
            answer(
                Command::new("sh").args(["-c", script]),
                Duration::from_millis(500),
            )
        };
        assert_eq!(launcher("exit 0"), Ok(()));
        for script in ["exit 4", "exec sleep 5"] {
            assert_eq!(launcher(script), Err(Obstacle::default()), "{script}");
        }
        assert_eq!(
            answer(
                &mut Command::new("/nonexistent/launcher"),
                Duration::from_millis(500)
            ),
            Err(Obstacle::default())
        );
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
