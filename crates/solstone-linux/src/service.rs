// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::session_env::{Output, Runner};
use rustix::fs::StatxAttributes;
use solstone_i18n::{message, text};
use std::{
    collections::{HashMap, HashSet},
    env,
    ffi::OsString,
    fs, io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::Duration,
};

const UNIT_TEMPLATE: &str = include_str!("solstone-linux.service.in");
const FALLBACK_PATH: &str = "/usr/local/bin:/usr/bin:/bin";
const SYSTEMCTL_TIMEOUT: Duration = Duration::from_secs(15);
const DESKTOP_ENTRY: &str = include_str!("../../../i18n/generated/autostart.desktop");

/// Present only when the owner turned start at login off. Read when no unit is
/// installed, so the choice outlives `uninstall-service` and a rolled-back update.
const LOGIN_START_OFF_MARKER: &str = "start-at-login-off";
/// Whether the app was running when its service was removed. Kept in the runtime
/// directory, so it lasts no longer than the login it describes.
const RUN_STATE_AT_REMOVAL: &str = "run-state-at-removal";
const WAS_RUNNING: &str = "running";
const WAS_STOPPED: &str = "stopped";
/// What the autostart entry hands the user manager. The window hands over the same
/// list when it starts an app that has no autostart entry.
const SESSION_VARIABLES: [&str; 7] = [
    "DISPLAY",
    "XAUTHORITY",
    "XDG_SESSION_TYPE",
    "LANGUAGE",
    "LC_ALL",
    "LC_MESSAGES",
    "LANG",
];

pub struct ServicePaths {
    pub home: PathBuf,
    pub binary: PathBuf,
    pub path: Option<String>,
    pub runtime: Option<PathBuf>,
}

/// Strips the Linux `/proc/self/exe` `" (deleted)"` suffix added when an in-place
/// package upgrade (`dpkg` / `rpm`) replaces the running binary on disk.
pub fn normalize_executable_path(executable: &Path) -> PathBuf {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    if !executable.exists()
        && let Some(stripped) = executable
            .as_os_str()
            .as_bytes()
            .strip_suffix(b" (deleted)")
        && !stripped.is_empty()
    {
        return PathBuf::from(OsString::from_vec(stripped.to_vec()));
    }
    executable.to_path_buf()
}

pub fn current_executable() -> io::Result<PathBuf> {
    env::current_exe().map(|executable| normalize_executable_path(&executable))
}

impl ServicePaths {
    pub fn for_window() -> io::Result<Self> {
        let executable = current_executable()?;
        let binary = executable
            .parent()
            .ok_or_else(|| io::Error::other(text!("linux.cli.missingexecutabledirectory")))?
            .join("solstone-linux");
        Self::from_environment(
            env::var_os("HOME"),
            binary,
            env::var("PATH").ok(),
            env::var_os("XDG_RUNTIME_DIR"),
        )
    }
    pub fn production() -> io::Result<Self> {
        Self::from_environment(
            env::var_os("HOME"),
            current_executable()?,
            env::var("PATH").ok(),
            env::var_os("XDG_RUNTIME_DIR"),
        )
    }
    fn from_environment(
        home: Option<OsString>,
        binary: PathBuf,
        path: Option<String>,
        runtime: Option<OsString>,
    ) -> io::Result<Self> {
        let home = home
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    text!("linux.service.homeisnotsetcannotlocateuserservicefiles"),
                )
            })?;
        Ok(Self {
            home,
            binary,
            path,
            runtime: runtime.filter(|value| !value.is_empty()).map(PathBuf::from),
        })
    }
    fn unit(&self) -> PathBuf {
        self.home
            .join(".config/systemd/user/solstone-linux.service")
    }
    fn desktop(&self) -> PathBuf {
        self.home.join(".config/autostart/solstone-linux.desktop")
    }
    fn login_start_off(&self) -> PathBuf {
        self.home
            .join(".local/share/solstone-linux")
            .join(LOGIN_START_OFF_MARKER)
    }
    fn run_state_at_removal(&self) -> Option<PathBuf> {
        self.runtime
            .as_ref()
            .map(|runtime| runtime.join("solstone-linux").join(RUN_STATE_AT_REMOVAL))
    }
}

fn service_path(binary: &Path, raw: Option<&str>) -> io::Result<String> {
    let binary_dir = binary
        .parent()
        .ok_or_else(|| {
            io::Error::other(text!("linux.service.currentexecutablehasnoparentdirectory"))
        })?
        .to_string_lossy();
    let raw = raw
        .filter(|value| !value.is_empty())
        .unwrap_or(FALLBACK_PATH);
    let mut seen = HashSet::new();
    Ok(std::iter::once(binary_dir.as_ref())
        .chain(raw.split(':'))
        .filter(|entry| seen.insert((*entry).to_owned()))
        .collect::<Vec<_>>()
        .join(":"))
}

fn systemctl(runner: &dyn Runner, args: &[&str]) -> io::Result<Output> {
    let program = runner.which("systemctl").ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            text!("linux.service.systemctlnotfound"),
        )
    })?;
    runner.run(&program, args, SYSTEMCTL_TIMEOUT, &HashMap::new())
}

/// Quit from the window. Stops the user service and does not disable it.
pub fn stop_for_window(runner: &dyn Runner) -> io::Result<()> {
    let result = systemctl(runner, &["--user", "stop", "solstone-linux.service"])?;
    if result.success {
        Ok(())
    } else {
        Err(io::Error::other(text!("linux.service.systemctlstopfailed")))
    }
}

fn systemctl_nonfatal(
    runner: &dyn Runner,
    args: &[&str],
    operation: &str,
    output: &mut dyn io::Write,
) {
    match systemctl(runner, args) {
        Ok(result) if result.success => {}
        Ok(_) => {
            let _ = writeln!(
                output,
                "{}",
                message!("linux.service.warningsystemctlxfailedrunsystemctluserxtoi", "operation" => operation)
            );
        }
        Err(error) => {
            let _ = writeln!(
                output,
                "{}",
                message!("linux.service.warningsystemctlxfailedxrunsystemctluserxaf", "operation" => operation, "error" => error)
            );
        }
    }
}

fn service_is_active(runner: &dyn Runner) -> bool {
    matches!(
        systemctl(
            runner,
            &["--user", "is-active", "--quiet", "solstone-linux.service"],
        ),
        Ok(result) if result.success
    )
}

/// Whether the app starts at login. What is installed answers: the service is enabled,
/// or the desktop runs the autostart entry. With no unit installed, the owner's saved
/// choice answers, and it is on unless they turned it off.
///
/// A service disabled by hand under a live entry stays on. An enable that failed at
/// install leaves the same state, and the desktop still starts the app from the entry.
pub fn starts_at_login(paths: &ServicePaths, runner: &dyn Runner) -> bool {
    if !paths.unit().exists() {
        return !paths.login_start_off().exists();
    }
    autostart_entry_is_live(paths) || service_is_enabled(paths, runner)
}

fn service_is_enabled(paths: &ServicePaths, runner: &dyn Runner) -> bool {
    let answer = systemctl(runner, &["--user", "is-enabled", "solstone-linux.service"])
        .map(|result| result.stdout.trim().to_owned())
        .unwrap_or_default();
    match answer.as_str() {
        "enabled" => true,
        "disabled" => false,
        // No user manager to ask, so its link on disk answers.
        _ => paths
            .unit()
            .with_file_name("default.target.wants")
            .join("solstone-linux.service")
            .symlink_metadata()
            .is_ok(),
    }
}

/// A desktop's own startup settings turn an entry off by marking it, not removing it.
fn autostart_entry_is_live(paths: &ServicePaths) -> bool {
    let Ok(entry) = fs::read_to_string(paths.desktop()) else {
        return false;
    };
    !entry.lines().any(|line| {
        line.split_once('=').is_some_and(|(key, value)| {
            matches!(
                (key.trim(), value.trim()),
                ("Hidden", "true") | ("X-GNOME-Autostart-enabled", "false")
            )
        })
    })
}

/// The owner's choice. It decides the next login and never starts or stops the app.
/// systemd is asked first, so a refusal leaves everything as it was.
pub fn set_start_at_login(
    paths: &ServicePaths,
    runner: &dyn Runner,
    on: bool,
    output: &mut dyn io::Write,
) -> io::Result<()> {
    let installed = paths.unit().exists();
    if !on {
        if installed {
            systemctl_checked(runner, &["--user", "disable", "solstone-linux.service"])?;
        }
        remove_if_present(&paths.desktop())?;
        return save_login_start(paths, false);
    }
    if !installed && !write_service_files(paths, false, output) {
        // `output` says why.
        return Err(io::Error::other(paths.unit().display().to_string()));
    }
    let enabled = systemctl_checked(runner, &["--user", "daemon-reload"])
        .and_then(|()| systemctl_checked(runner, &["--user", "enable", "solstone-linux.service"]));
    if let Err(error) = enabled {
        if !installed {
            remove_if_present(&paths.unit())?;
        }
        return Err(error);
    }
    write_autostart_entry(paths)?;
    save_login_start(paths, true)
}

/// `solstone-linux start-at-login [on|off]`. With no choice given it says what holds.
pub fn run_start_at_login(
    paths: &ServicePaths,
    runner: &dyn Runner,
    choice: Option<bool>,
    output: &mut dyn io::Write,
    errors: &mut dyn io::Write,
) -> i32 {
    let changed = choice.map_or(Ok(()), |on| set_start_at_login(paths, runner, on, output));
    // A change can fail after systemd took it, so what holds now is what gets said.
    let at_login = starts_at_login(paths, runner);
    if choice.is_some_and(|on| on != at_login) {
        let _ = writeln!(errors, "{}", crate::copy::start_at_login_unchanged());
    } else if at_login && !paths.unit().exists() {
        let _ = writeln!(output, "{}", crate::copy::start_at_login_not_set_up());
    } else {
        let _ = writeln!(output, "{}", crate::copy::start_at_login_state(at_login));
    }
    match changed {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(errors, "{}", message!("linux.cli.errorx", "error" => error));
            1
        }
    }
}

fn systemctl_checked(runner: &dyn Runner, args: &[&str]) -> io::Result<()> {
    let result = systemctl(runner, args)?;
    if result.success {
        Ok(())
    } else {
        Err(io::Error::other(result.stdout.trim().to_owned()))
    }
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn write_note(path: &Path, value: &str) -> io::Result<()> {
    let directory = path.parent().unwrap_or(Path::new("."));
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    fs::write(path, value)
}

fn save_login_start(paths: &ServicePaths, on: bool) -> io::Result<()> {
    if on {
        remove_if_present(&paths.login_start_off())
    } else {
        write_note(&paths.login_start_off(), "")
    }
}

fn write_autostart_entry(paths: &ServicePaths) -> io::Result<()> {
    let entry = paths.desktop();
    fs::create_dir_all(entry.parent().unwrap_or(Path::new(".")))?;
    // Icon matches tray.rs::KsniTray::id(); no native icon files are installed.
    fs::write(entry, DESKTOP_ENTRY)
}

/// Earlier releases enabled the service under the graphical session. It starts with
/// the account now, so that enablement goes before `enable` adds the new one.
fn remove_graphical_enablement(paths: &ServicePaths, output: &mut dyn io::Write) {
    let link = paths
        .unit()
        .parent()
        .unwrap_or(Path::new("."))
        .join("graphical-session.target.wants")
        .join("solstone-linux.service");
    match fs::remove_file(&link) {
        Ok(()) => {
            let _ = writeln!(
                output,
                "{}",
                message!("linux.service.removed", "value1" => link.display())
            );
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            let _ = writeln!(
                output,
                "{}",
                message!("linux.service.warningcouldnotremoveerror", "value1" => link.display(), "error" => error)
            );
        }
    }
}

fn write_service_files(paths: &ServicePaths, at_login: bool, output: &mut dyn io::Write) -> bool {
    let path = match service_path(&paths.binary, paths.path.as_deref()) {
        Ok(path) => path,
        Err(error) => {
            let _ = writeln!(output, "{}", message!("linux.cli.errorx", "error" => error));
            return false;
        }
    };
    let unit = UNIT_TEMPLATE
        .replace("{BINARY}", &paths.binary.to_string_lossy())
        .replace("{PATH}", &path)
        .replace(
            "{DESCRIPTION}",
            &text!("linux.metadata.service")
                .replace('%', "%%")
                .replace(['\n', '\r', '\0'], " "),
        );
    let unit_path = paths.unit();
    let desktop_path = paths.desktop();
    let write_result = (|| -> io::Result<()> {
        // The entry goes first, so a unit never stands without one unless the owner
        // turned start at login off.
        if at_login {
            write_autostart_entry(paths)?;
            writeln!(
                output,
                "{}",
                message!("linux.service.wrotex", "value1" => desktop_path.display())
            )?;
        }
        fs::create_dir_all(unit_path.parent().unwrap_or(Path::new(".")))?;
        fs::write(&unit_path, unit)?;
        writeln!(
            output,
            "{}",
            message!("linux.service.wrotex", "value1" => unit_path.display())
        )?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = writeln!(
            output,
            "{}",
            message!("linux.service.errorwritingservicefilesx", "error" => error)
        );
        return false;
    }
    if crate::browser::ENABLED
        && let Err(error) = crate::browser::registration::write_all(
            &paths.home,
            &crate::browser::registration::stable_binary(&paths.binary),
            crate::browser::DEV_ENABLED,
        )
    {
        let _ = writeln!(
            output,
            "{}",
            message!("linux.service.warningcouldnotwriteeverybrowserregistrationx", "error" => error)
        );
    }
    remove_graphical_enablement(paths, output);
    true
}

pub fn install(paths: &ServicePaths, runner: &dyn Runner, output: &mut dyn io::Write) -> i32 {
    // An update keeps the app's run state. A running app is stopped before its
    // replacement starts (a restart after `enable --now` would race a freshly-created
    // service during desktop initialization). An app the owner quit stays quit: its
    // unit is rewritten and nothing starts it. Only a first install, with no unit yet,
    // starts it now. An update keeps the start at login choice the same way.
    let was_active = service_is_active(runner);
    let first_install = !paths.unit().exists();
    let at_login = starts_at_login(paths, runner);
    let state_at_removal = take_run_state_at_removal(paths);
    if !write_service_files(paths, at_login, output) {
        return 1;
    }
    systemctl_nonfatal(
        runner,
        &["--user", "daemon-reload"],
        "daemon-reload",
        output,
    );
    if was_active {
        systemctl_nonfatal(
            runner,
            &["--user", "stop", "solstone-linux.service"],
            "stop solstone-linux.service",
            output,
        );
    }
    // With start at login off, a missing unit can be an update rolling back, so an app
    // that was stopped when its service was removed stays stopped.
    let stay_stopped = !at_login && state_at_removal.as_deref() == Some(WAS_STOPPED);
    let start_now = was_active || (first_install && !stay_stopped);
    let command: Option<(&[&str], &str)> = match (at_login, start_now) {
        (true, true) => Some((
            &["--user", "enable", "--now", "solstone-linux.service"],
            "enable --now solstone-linux.service",
        )),
        (true, false) => Some((
            &["--user", "enable", "solstone-linux.service"],
            "enable solstone-linux.service",
        )),
        (false, true) => Some((
            &["--user", "start", "solstone-linux.service"],
            "start solstone-linux.service",
        )),
        (false, false) => None,
    };
    let status: (&[&str], &str) = (
        &["--user", "--no-pager", "status", "solstone-linux.service"],
        "--no-pager status solstone-linux.service",
    );
    for (args, operation) in command.into_iter().chain([status]) {
        systemctl_nonfatal(runner, args, operation, output);
    }
    if at_login {
        // An update rolling back removes the service and installs it again.
        let new = first_install && state_at_removal.is_none();
        keep_running_after_logout(paths, runner, new, output);
    } else {
        let _ = writeln!(output, "{}", crate::copy::start_at_login_state(false));
    }
    0
}

/// systemd stops an account's services after its last session ends, and starts them
/// after a restart only once the account logs in, unless lingering is on for the
/// account. On a computer with no desktop, that last session is often the SSH login
/// that installed the app. A new install turns lingering on; a later one leaves the
/// owner's setting alone and says what it means.
fn keep_running_after_logout(
    paths: &ServicePaths,
    runner: &dyn Runner,
    new: bool,
    output: &mut dyn io::Write,
) {
    if has_desktop(runner) || !stops_after_logout(paths, runner) {
        return;
    }
    // A home that is a mount of its own is usually mounted at boot, but can also be opened
    // by a login, as `pam_mount` does. This can't tell, so the owner chooses.
    if new && !has_attribute(&paths.home, StatxAttributes::MOUNT_ROOT) {
        let accepted = loginctl(runner, &["--no-ask-password", "enable-linger"]).is_some();
        if accepted && !stops_after_logout(paths, runner) {
            let _ = writeln!(output, "{}", text!("linux.service.keepsrunningafterlogout"));
            return;
        }
    }
    let _ = writeln!(output, "{}", text!("linux.service.stopsafterlogout"));
}

/// Whether this computer runs a graphical login screen. logind can't say: over SSH it
/// describes the SSH login, on a computer with a desktop too.
fn has_desktop(runner: &dyn Runner) -> bool {
    systemctl(runner, &["is-active", "--quiet", "display-manager.service"])
        .is_ok_and(|answer| answer.success)
}

/// Whether lingering is off where it would keep the app running. No usable answer from
/// logind is `false`.
fn stops_after_logout(paths: &ServicePaths, runner: &dyn Runner) -> bool {
    let uid = rustix::process::geteuid().as_raw().to_string();
    !opens_at_login(&paths.home)
        && loginctl(runner, &["show-user", &uid, "--property=Linger"])
            .is_some_and(|answer| answer.trim() == "Linger=no")
}

/// Whether the home folder stays closed until its owner logs in, as fscrypt, eCryptfs and
/// systemd-homed keep it. With lingering on, systemd would start the account's services at
/// boot, find none in a closed home, and not look again at login.
fn opens_at_login(home: &Path) -> bool {
    const ECRYPTFS_MAGIC: u32 = 0xf15f;
    // The accounts systemd-homed gives out.
    const HOMED_UIDS: std::ops::RangeInclusive<u32> = 60001..=60513;
    HOMED_UIDS.contains(&rustix::process::geteuid().as_raw())
        || has_attribute(home, StatxAttributes::ENCRYPTED)
        || rustix::fs::statfs(home).is_ok_and(|system| system.f_type as u32 == ECRYPTFS_MAGIC)
}

fn has_attribute(home: &Path, attribute: StatxAttributes) -> bool {
    use rustix::fs::{AtFlags, CWD, StatxFlags, statx};
    statx(CWD, home, AtFlags::empty(), StatxFlags::empty())
        .is_ok_and(|home| home.stx_attributes.contains(attribute))
}

fn loginctl(runner: &dyn Runner, args: &[&str]) -> Option<String> {
    let program = runner.which("loginctl")?;
    runner
        .run(&program, args, SYSTEMCTL_TIMEOUT, &HashMap::new())
        .ok()
        .filter(|answer| answer.success)
        .map(|answer| answer.stdout)
}

/// What `uninstall-service` noted about the app it last removed. Read once.
fn take_run_state_at_removal(paths: &ServicePaths) -> Option<String> {
    let note = paths.run_state_at_removal()?;
    let state = fs::read_to_string(&note).ok()?;
    let _ = fs::remove_file(note);
    Some(state)
}

/// Keep what the removal would forget: the owner's start at login choice, and whether
/// the app was running.
fn remember_before_removal(paths: &ServicePaths, runner: &dyn Runner) -> io::Result<()> {
    if !paths.unit().exists() {
        return Ok(());
    }
    let at_login = starts_at_login(paths, runner);
    if let Some(note) = paths.run_state_at_removal() {
        // Only a clean stop counts as stopped. The owner didn't quit an app that is still
        // starting or that crashed.
        let state = match service_states(runner) {
            Some((load, active)) if load == "not-found" || active == "inactive" => WAS_STOPPED,
            _ => WAS_RUNNING,
        };
        // Only the run state is lost if this fails; the choice below still has to hold.
        let _ = write_note(&note, state);
    }
    save_login_start(paths, at_login)
}

pub fn uninstall(paths: &ServicePaths, runner: &dyn Runner, output: &mut dyn io::Write) -> i32 {
    let remembered = remember_before_removal(paths, runner);
    if let Err(error) = &remembered {
        let _ = writeln!(output, "{}", message!("linux.cli.errorx", "error" => error));
    }
    for (args, operation) in [
        (
            &["--user", "stop", "solstone-linux.service"][..],
            "stop solstone-linux.service",
        ),
        (
            &["--user", "disable", "solstone-linux.service"][..],
            "disable solstone-linux.service",
        ),
    ] {
        systemctl_nonfatal(runner, args, operation, output);
    }
    for path in [paths.unit(), paths.desktop()] {
        if let Err(error) = fs::remove_file(&path)
            && error.kind() != io::ErrorKind::NotFound
        {
            let _ = writeln!(
                output,
                "{}",
                message!("linux.service.errorremovingxx", "value1" => path.display(), "error" => error)
            );
            return 1;
        }
    }
    if crate::browser::ENABLED
        && let Err(error) = crate::browser::registration::remove_all(&paths.home)
    {
        let _ = writeln!(
            output,
            "{}",
            message!("linux.service.warningcouldnotremoveeverybrowserregistration", "error" => error)
        );
    }
    systemctl_nonfatal(
        runner,
        &["--user", "daemon-reload"],
        "daemon-reload",
        output,
    );
    i32::from(remembered.is_err())
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ServicePresence {
    Absent,
    Inactive,
    Active,
    Uncertain,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum WindowStart {
    Started,
    AlreadyActive,
    Uncertain,
    Failed,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum MatchingRestart {
    Restarted,
    NotMatching,
    Uncertain,
    Failed,
}

pub fn classify_user_service(runner: &dyn Runner) -> ServicePresence {
    let Some((load_state, active_state)) = service_states(runner) else {
        return ServicePresence::Uncertain;
    };
    match (load_state.as_str(), active_state.as_str()) {
        ("not-found", _) => ServicePresence::Absent,
        ("loaded", "inactive" | "failed") => ServicePresence::Inactive,
        ("loaded", "active" | "activating" | "deactivating" | "reloading") => {
            ServicePresence::Active
        }
        _ => ServicePresence::Uncertain,
    }
}

/// systemd's `LoadState` and `ActiveState`, or nothing when it doesn't answer.
fn service_states(runner: &dyn Runner) -> Option<(String, String)> {
    let out = systemctl(
        runner,
        &[
            "--user",
            "show",
            "-p",
            "LoadState",
            "-p",
            "ActiveState",
            "--no-pager",
            "solstone-linux.service",
        ],
    )
    .ok()
    .filter(|out| out.success)?;
    let value = |name: &str| {
        out.stdout
            .lines()
            .filter_map(|line| line.strip_prefix(name))
            .next_back()
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    Some((value("LoadState="), value("ActiveState=")))
}

pub fn start_for_window(
    paths: &ServicePaths,
    runner: &dyn Runner,
    output: &mut dyn io::Write,
) -> WindowStart {
    let presence = classify_user_service(runner);
    match presence {
        ServicePresence::Active => return WindowStart::AlreadyActive,
        ServicePresence::Uncertain => return WindowStart::Uncertain,
        ServicePresence::Inactive | ServicePresence::Absent => {}
    }
    // Starting the app leaves the start at login choice alone.
    let at_login = starts_at_login(paths, runner);
    // An install made under the graphical session moves to the account here.
    if !write_service_files(paths, at_login, output) {
        return WindowStart::Failed;
    }
    systemctl_nonfatal(
        runner,
        &["--user", "daemon-reload"],
        "daemon-reload",
        output,
    );
    let result = if at_login {
        systemctl(
            runner,
            &["--user", "enable", "--now", "solstone-linux.service"],
        )
    } else {
        // No autostart entry handed the session over at login, so this does. The app
        // can start without it.
        let mut import = vec!["--user", "import-environment"];
        import.extend(SESSION_VARIABLES);
        let _ = systemctl(runner, &import);
        systemctl(runner, &["--user", "start", "solstone-linux.service"])
    };
    let enabling = at_login && presence == ServicePresence::Absent;
    match result {
        Ok(out) if out.success => WindowStart::Started,
        Ok(out) => {
            let _ = writeln!(output, "{}", out.stdout);
            let warning = if enabling {
                text!("linux.service.warningsystemctlenablenowfailedrunsystemctlus")
            } else {
                text!("linux.service.warningsystemctlstartfailedrunsystemctluserst")
            };
            let _ = writeln!(output, "{warning}");
            WindowStart::Failed
        }
        Err(error) => {
            let warning = if enabling {
                message!("linux.service.warningsystemctlenablenowfailedxrunsystemctl", "error" => error)
            } else {
                message!("linux.service.warningsystemctlstartfailedxrunsystemctluser", "error" => error)
            };
            let _ = writeln!(output, "{warning}");
            WindowStart::Uncertain
        }
    }
}

pub fn restart_matching_pid(
    runner: &dyn Runner,
    expected_pid: u32,
    output: &mut dyn io::Write,
) -> MatchingRestart {
    restart_matching_pid_guarded(runner, expected_pid, output, &|| true)
}

pub fn restart_matching_pid_guarded(
    runner: &dyn Runner,
    expected_pid: u32,
    output: &mut dyn io::Write,
    owner_matches: &dyn Fn() -> bool,
) -> MatchingRestart {
    match user_service_pid(runner) {
        Err(_) => MatchingRestart::Uncertain,
        Ok(pid) if expected_pid == 0 || pid != expected_pid => MatchingRestart::NotMatching,
        Ok(_) if !owner_matches() => MatchingRestart::NotMatching,
        Ok(_) => match systemctl(runner, &["--user", "restart", "solstone-linux.service"]) {
            Ok(out) if out.success => MatchingRestart::Restarted,
            Ok(out) => {
                let _ = writeln!(
                    output,
                    "{}",
                    message!("linux.service.systemctlcouldnotrestartsolstonelinuxservicex", "value1" => out.stdout)
                );
                MatchingRestart::Failed
            }
            Err(error) => {
                let _ = writeln!(
                    output,
                    "{}",
                    message!("linux.service.servicerestartfailedx", "error" => error)
                );
                MatchingRestart::Uncertain
            }
        },
    }
}

pub fn user_service_pid(runner: &dyn Runner) -> io::Result<u32> {
    let out = systemctl(
        runner,
        &[
            "--user",
            "show",
            "-p",
            "MainPID",
            "--no-pager",
            "solstone-linux.service",
        ],
    )?;
    if !out.success {
        return Err(io::Error::other(text!(
            "linux.service.servicepidunavailable"
        )));
    }
    out.stdout
        .lines()
        .find_map(|line| line.strip_prefix("MainPID="))
        .and_then(|pid| pid.trim().parse().ok())
        .ok_or_else(|| io::Error::other(text!("linux.service.invalidservicepid")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        os::unix::fs::PermissionsExt,
    };

    struct FakeRunner {
        found: bool,
        success: bool,
        active: bool,
        stdout: String,
        error: bool,
        calls: RefCell<Vec<Vec<String>>>,
    }
    impl FakeRunner {
        fn ok() -> Self {
            Self {
                found: true,
                success: true,
                active: true,
                stdout: String::new(),
                error: false,
                calls: RefCell::new(Vec::new()),
            }
        }
    }
    impl Runner for FakeRunner {
        fn which(&self, _: &str) -> Option<String> {
            self.found.then(|| "/usr/bin/systemctl".into())
        }
        fn run(
            &self,
            _: &str,
            args: &[&str],
            _: Duration,
            _: &HashMap<String, String>,
        ) -> io::Result<Output> {
            // A computer with a desktop, where nothing more is asked about logging out.
            if args.contains(&"display-manager.service") {
                return Ok(Output {
                    success: true,
                    stdout: String::new(),
                });
            }
            self.calls
                .borrow_mut()
                .push(args.iter().map(|value| (*value).into()).collect());
            if self.error {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "fake timeout"));
            }
            let active_query = args == ["--user", "is-active", "--quiet", "solstone-linux.service"];
            let is_show = args.contains(&"show");
            Ok(Output {
                success: if active_query {
                    self.active
                } else if is_show && !self.stdout.is_empty() {
                    true
                } else {
                    self.success
                },
                stdout: self.stdout.clone(),
            })
        }
    }
    fn fixture(t: &tempfile::TempDir, path: Option<&str>) -> ServicePaths {
        let binary = t.path().join("bin/solstone-linux");
        fs::create_dir_all(binary.parent().unwrap()).unwrap();
        fs::write(&binary, b"binary").unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        ServicePaths {
            home: t.path().join("home"),
            binary,
            path: path.map(str::to_owned),
            runtime: None,
        }
    }

    /// A user manager that remembers what it was told.
    #[derive(Default)]
    struct FakeSystemd {
        active: Cell<bool>,
        failed: Cell<bool>,
        enabled: Cell<bool>,
        installed: Cell<bool>,
        lingering: Cell<bool>,
        desktop: Cell<bool>,
        refuses: Option<&'static str>,
        calls: RefCell<Vec<String>>,
    }
    impl FakeSystemd {
        /// The verbs that change something, since the last time this was asked.
        fn changes(&self) -> Vec<String> {
            self.calls
                .borrow_mut()
                .drain(..)
                .filter(|call| {
                    !["show", "is-active", "is-enabled", "status", "daemon-reload"]
                        .iter()
                        .any(|read| call.starts_with(read))
                })
                .collect()
        }
    }
    impl Runner for FakeSystemd {
        fn which(&self, _: &str) -> Option<String> {
            Some("/usr/bin/systemctl".into())
        }
        fn run(
            &self,
            _: &str,
            args: &[&str],
            _: Duration,
            _: &HashMap<String, String>,
        ) -> io::Result<Output> {
            let words: Vec<&str> = args
                .iter()
                .copied()
                .filter(|word| {
                    ![
                        "--user",
                        "--no-pager",
                        "--quiet",
                        "--no-ask-password",
                        "solstone-linux.service",
                    ]
                    .contains(word)
                })
                .collect();
            self.calls.borrow_mut().push(words.join(" "));
            if self.refuses == Some(words[0]) {
                return Ok(Output {
                    success: false,
                    stdout: "refused".into(),
                });
            }
            let mut success = true;
            let mut stdout = String::new();
            match words[0] {
                "is-active" if words.contains(&"display-manager.service") => {
                    success = self.desktop.get();
                }
                "is-active" => success = self.active.get(),
                "is-enabled" => {
                    success = self.enabled.get();
                    stdout = if success { "enabled\n" } else { "disabled\n" }.into();
                }
                "show" => {
                    let load = if self.installed.get() {
                        "loaded"
                    } else {
                        "not-found"
                    };
                    let active = if self.active.get() {
                        "active"
                    } else if self.failed.get() {
                        "failed"
                    } else {
                        "inactive"
                    };
                    stdout = format!("LoadState={load}\nActiveState={active}\n");
                }
                "enable" => {
                    self.enabled.set(true);
                    if words.contains(&"--now") {
                        self.active.set(true);
                    }
                }
                "disable" => self.enabled.set(false),
                "start" => self.active.set(true),
                "stop" => self.active.set(false),
                "show-user" => {
                    let linger = if self.lingering.get() { "yes" } else { "no" };
                    stdout = format!("Linger={linger}\n");
                }
                "enable-linger" => self.lingering.set(true),
                _ => {}
            }
            Ok(Output { success, stdout })
        }
    }

    /// An installed app, running, that starts at login.
    fn installed(t: &tempfile::TempDir) -> (ServicePaths, FakeSystemd) {
        let mut paths = fixture(t, None);
        paths.runtime = Some(t.path().join("runtime"));
        let systemd = FakeSystemd::default();
        systemd.desktop.set(true);
        assert_eq!(install(&paths, &systemd, &mut Vec::new()), 0);
        systemd.installed.set(true);
        assert_eq!(systemd.changes(), ["enable --now"]);
        assert!(starts_at_login(&paths, &systemd));
        (paths, systemd)
    }
    fn turn(paths: &ServicePaths, systemd: &FakeSystemd, on: bool) {
        set_start_at_login(paths, systemd, on, &mut Vec::new()).unwrap();
        assert_eq!(starts_at_login(paths, systemd), on);
    }

    /// Whether installing leaves lingering on, when it starts off.
    fn lingers_after_install(desktop: bool, prepare: impl Fn(&ServicePaths)) -> bool {
        let t = tempfile::tempdir().unwrap();
        let mut paths = fixture(&t, None);
        paths.runtime = Some(t.path().join("runtime"));
        fs::create_dir_all(&paths.home).unwrap();
        prepare(&paths);
        let systemd = FakeSystemd::default();
        systemd.desktop.set(desktop);
        assert_eq!(install(&paths, &systemd, &mut Vec::new()), 0);
        systemd.lingering.get()
    }

    #[test]
    fn a_new_app_with_no_desktop_keeps_running_after_logout() {
        assert!(lingers_after_install(false, |_| ()));
        assert!(!lingers_after_install(true, |_| ()));
    }

    #[test]
    fn only_a_new_app_changes_what_happens_after_logout() {
        // One that is already installed.
        assert!(!lingers_after_install(false, |paths| {
            fs::create_dir_all(paths.unit().parent().unwrap()).unwrap();
            fs::write(paths.unit(), "[Service]\n").unwrap();
        }));
        // An update rolling back, which removed the service first.
        assert!(!lingers_after_install(false, |paths| {
            write_note(&paths.run_state_at_removal().unwrap(), WAS_RUNNING).unwrap();
        }));
        // One whose owner turned start at login off.
        assert!(!lingers_after_install(false, |paths| {
            write_note(&paths.login_start_off(), "").unwrap();
        }));
    }

    #[test]
    fn a_system_that_refuses_lingering_still_installs() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let systemd = FakeSystemd {
            refuses: Some("enable-linger"),
            ..Default::default()
        };
        assert_eq!(install(&paths, &systemd, &mut Vec::new()), 0);
        assert!(!systemd.lingering.get());
        assert!(systemd.active.get());
    }

    #[test]
    fn the_choice_never_starts_or_stops_the_app() {
        for running in [true, false] {
            let t = tempfile::tempdir().unwrap();
            let (paths, systemd) = installed(&t);
            systemd.active.set(running);
            turn(&paths, &systemd, false);
            assert_eq!(systemd.changes(), ["disable"]);
            assert!(!paths.desktop().exists());
            assert!(paths.login_start_off().is_file());
            assert_eq!(systemd.active.get(), running);
            turn(&paths, &systemd, true);
            assert_eq!(systemd.changes(), ["enable"]);
            assert!(paths.desktop().is_file());
            assert!(!paths.login_start_off().exists());
            assert_eq!(systemd.active.get(), running);
        }
    }

    #[test]
    fn an_update_keeps_start_at_login_off() {
        for (running, expected) in [(true, vec!["stop", "start"]), (false, vec![])] {
            let t = tempfile::tempdir().unwrap();
            let (paths, systemd) = installed(&t);
            systemd.active.set(running);
            turn(&paths, &systemd, false);
            systemd.changes();
            assert_eq!(install(&paths, &systemd, &mut Vec::new()), 0);
            assert_eq!(systemd.changes(), expected);
            assert!(!paths.desktop().exists());
            assert!(!starts_at_login(&paths, &systemd));
            assert_eq!(systemd.active.get(), running);
        }
    }

    // A failed update removes the new version's service and installs the old one again.
    #[test]
    fn a_rolled_back_update_keeps_off_and_the_run_state() {
        for running in [true, false] {
            let t = tempfile::tempdir().unwrap();
            let (paths, systemd) = installed(&t);
            systemd.active.set(running);
            turn(&paths, &systemd, false);
            assert_eq!(uninstall(&paths, &systemd, &mut Vec::new()), 0);
            systemd.changes();
            assert_eq!(install(&paths, &systemd, &mut Vec::new()), 0);
            assert!(!starts_at_login(&paths, &systemd));
            assert_eq!(systemd.active.get(), running);
            // The note about the run state is used up.
            assert!(!paths.run_state_at_removal().unwrap().exists());
        }
    }

    // The owner didn't quit an app that crashed, so a rollback brings it back.
    #[test]
    fn a_rolled_back_update_restarts_an_app_that_crashed() {
        let t = tempfile::tempdir().unwrap();
        let (paths, systemd) = installed(&t);
        turn(&paths, &systemd, false);
        systemd.active.set(false);
        systemd.failed.set(true);
        uninstall(&paths, &systemd, &mut Vec::new());
        systemd.changes();
        install(&paths, &systemd, &mut Vec::new());
        assert_eq!(systemd.changes(), ["start"]);
    }

    #[test]
    fn a_choice_that_cannot_be_saved_before_removal_is_a_failure() {
        let t = tempfile::tempdir().unwrap();
        let (paths, systemd) = installed(&t);
        systemd.enabled.set(false);
        fs::remove_file(paths.desktop()).unwrap();
        fs::create_dir_all(paths.home.join(".local/share")).unwrap();
        fs::write(paths.home.join(".local/share/solstone-linux"), b"").unwrap();
        assert_eq!(uninstall(&paths, &systemd, &mut Vec::new()), 1);
        assert!(!paths.unit().exists());
    }

    // The terminal says what holds, not what was asked for.
    #[test]
    fn the_terminal_reports_the_state_that_holds() {
        let run = |paths: &ServicePaths, systemd: &FakeSystemd, choice| {
            let (mut output, mut errors) = (Vec::new(), Vec::new());
            let code = run_start_at_login(paths, systemd, choice, &mut output, &mut errors);
            (code, String::from_utf8(output).unwrap(), errors.is_empty())
        };
        let line = |text: &str| format!("{text}\n");
        let on = line(crate::copy::start_at_login_state(true));
        let off = line(crate::copy::start_at_login_state(false));

        let t = tempfile::tempdir().unwrap();
        let fresh = fixture(&t, None);
        let not_set_up = line(crate::copy::start_at_login_not_set_up());
        assert_eq!(
            run(&fresh, &FakeSystemd::default(), None),
            (0, not_set_up, true)
        );

        let t = tempfile::tempdir().unwrap();
        let (paths, mut systemd) = installed(&t);
        assert_eq!(run(&paths, &systemd, None), (0, on.clone(), true));
        assert_eq!(run(&paths, &systemd, Some(false)), (0, off.clone(), true));
        assert_eq!(run(&paths, &systemd, None), (0, off, true));
        // systemd enables the service, then the entry can't be written.
        fs::create_dir_all(paths.desktop()).unwrap();
        assert_eq!(run(&paths, &systemd, Some(true)), (1, on, false));
        fs::remove_dir(paths.desktop()).unwrap();
        turn(&paths, &systemd, false);
        systemd.refuses = Some("enable");
        assert_eq!(run(&paths, &systemd, Some(true)), (1, String::new(), false));
    }

    // The state is read before the removal, whatever an older marker says.
    #[test]
    fn a_removal_saves_what_was_true_not_an_older_choice() {
        let t = tempfile::tempdir().unwrap();
        let (paths, systemd) = installed(&t);
        // Turned off by hand, so there is no marker yet.
        systemd.enabled.set(false);
        fs::remove_file(paths.desktop()).unwrap();
        uninstall(&paths, &systemd, &mut Vec::new());
        assert!(!starts_at_login(&paths, &systemd));
        install(&paths, &systemd, &mut Vec::new());
        assert!(!starts_at_login(&paths, &systemd));
        // Turned back on by hand, so the marker is stale.
        systemd.enabled.set(true);
        uninstall(&paths, &systemd, &mut Vec::new());
        assert!(starts_at_login(&paths, &systemd));
    }

    #[test]
    fn a_manager_that_does_not_answer_is_not_taken_for_off() {
        let t = tempfile::tempdir().unwrap();
        let (paths, _) = installed(&t);
        fs::remove_file(paths.desktop()).unwrap();
        let wants = paths.unit().with_file_name("default.target.wants");
        fs::create_dir_all(&wants).unwrap();
        std::os::unix::fs::symlink(paths.unit(), wants.join("solstone-linux.service")).unwrap();
        let mut silent = FakeRunner::ok();
        silent.error = true;
        assert!(starts_at_login(&paths, &silent));
        uninstall(&paths, &silent, &mut Vec::new());
        assert!(!paths.login_start_off().exists());
    }

    #[test]
    fn starting_the_app_leaves_start_at_login_off() {
        for present in [true, false] {
            let t = tempfile::tempdir().unwrap();
            let (paths, systemd) = installed(&t);
            turn(&paths, &systemd, false);
            systemd.active.set(false);
            if !present {
                uninstall(&paths, &systemd, &mut Vec::new());
                systemd.installed.set(false);
            }
            systemd.changes();
            assert_eq!(
                start_for_window(&paths, &systemd, &mut Vec::new()),
                WindowStart::Started
            );
            let changes = systemd.changes();
            assert!(changes[0].starts_with("import-environment DISPLAY"));
            assert_eq!(changes[1..], ["start"]);
            assert!(!starts_at_login(&paths, &systemd));
        }
    }

    // The window hands over what the autostart entry would have.
    #[test]
    fn the_window_and_the_autostart_entry_hand_over_the_same_session() {
        assert!(DESKTOP_ENTRY.contains(&format!(
            "import-environment {} ",
            SESSION_VARIABLES.join(" ")
        )));
    }

    #[test]
    fn a_choice_made_before_the_app_is_installed_holds() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let systemd = FakeSystemd::default();
        assert!(starts_at_login(&paths, &systemd));
        turn(&paths, &systemd, false);
        assert!(systemd.changes().is_empty());
        // A first install still starts the app now, and only now.
        install(&paths, &systemd, &mut Vec::new());
        assert_eq!(systemd.changes(), ["start"]);
        assert!(!starts_at_login(&paths, &systemd));
    }

    #[test]
    fn a_refused_change_leaves_everything_as_it_was() {
        for (verb, on) in [("disable", false), ("enable", true)] {
            let t = tempfile::tempdir().unwrap();
            let (paths, mut systemd) = installed(&t);
            turn(&paths, &systemd, !on);
            systemd.refuses = Some(verb);
            let entry = paths.desktop().exists();
            let marker = paths.login_start_off().exists();
            assert!(set_start_at_login(&paths, &systemd, on, &mut Vec::new()).is_err());
            assert_eq!(starts_at_login(&paths, &systemd), !on);
            assert_eq!(paths.desktop().exists(), entry);
            assert_eq!(paths.login_start_off().exists(), marker);
        }
        // Nothing installed, and systemd won't enable it: no unit is left behind.
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let systemd = FakeSystemd {
            refuses: Some("enable"),
            ..FakeSystemd::default()
        };
        assert!(set_start_at_login(&paths, &systemd, true, &mut Vec::new()).is_err());
        assert!(!paths.unit().exists());
    }

    #[test]
    fn a_service_disabled_by_hand_counts_once_the_autostart_entry_is_off_too() {
        let t = tempfile::tempdir().unwrap();
        let (paths, systemd) = installed(&t);
        systemd.enabled.set(false);
        assert!(starts_at_login(&paths, &systemd));
        for off in ["Hidden=true", "X-GNOME-Autostart-enabled=false"] {
            fs::write(paths.desktop(), format!("[Desktop Entry]\n{off}\n")).unwrap();
            assert!(!starts_at_login(&paths, &systemd));
        }
        fs::remove_file(paths.desktop()).unwrap();
        assert!(!starts_at_login(&paths, &systemd));
        systemd.enabled.set(true);
        assert!(starts_at_login(&paths, &systemd));
    }

    #[test]
    fn an_entry_that_cannot_be_written_leaves_no_unit() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        fs::create_dir_all(paths.desktop()).unwrap();
        assert_eq!(install(&paths, &FakeRunner::ok(), &mut Vec::new()), 1);
        assert!(!paths.unit().exists());
    }

    // tests/test_cli.py::test_cmd_install_service_uses_environment_path
    #[test]
    fn environment_path_binary_first_and_deduplicated() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, Some("/usr/local/bin:/tmp/.x/bin:/usr/bin:/tmp/.x/bin"));
        install(&paths, &FakeRunner::ok(), &mut Vec::new());
        let unit = fs::read_to_string(paths.unit()).unwrap();
        assert!(unit.contains(&format!(
            "Environment=PATH={}:{}",
            paths.binary.parent().unwrap().display(),
            "/usr/local/bin:/tmp/.x/bin:/usr/bin"
        )));
    }
    // tests/test_cli.py::test_cmd_install_service_uses_default_path_when_missing
    // tests/test_cli.py::test_cmd_install_service_uses_default_path_when_empty
    #[test]
    fn unset_or_empty_path_uses_fallback() {
        for raw in [None, Some("")] {
            let t = tempfile::tempdir().unwrap();
            let paths = fixture(&t, raw);
            install(&paths, &FakeRunner::ok(), &mut Vec::new());
            assert!(fs::read_to_string(paths.unit()).unwrap().contains(&format!(
                "Environment=PATH={}:{FALLBACK_PATH}",
                paths.binary.parent().unwrap().display()
            )));
        }
    }

    #[test]
    fn installed_unit_has_a_bounded_cleanup_backstop() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        install(&paths, &FakeRunner::ok(), &mut Vec::new());

        let unit = fs::read_to_string(paths.unit()).unwrap();
        assert!(unit.contains("TimeoutStopSec=90"));
    }
    // tests/test_cli.py::test_cmd_install_service_always_rewrites
    #[test]
    fn always_rewrites_and_repeats_rust_sequence() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let runner = FakeRunner::ok();
        assert_eq!(install(&paths, &runner, &mut Vec::new()), 0);
        fs::write(paths.unit(), b"changed").unwrap();
        assert_eq!(install(&paths, &runner, &mut Vec::new()), 0);
        assert!(
            fs::read_to_string(paths.unit())
                .unwrap()
                .starts_with("[Unit]")
        );
        // An existing owner is stopped before its replacement starts. A restart after
        // `enable --now` would race a newly-created service during desktop initialization.
        let calls = runner.calls.borrow();
        assert_eq!(calls.len(), 10);
        assert_eq!(
            calls[0],
            ["--user", "is-active", "--quiet", "solstone-linux.service"],
        );
        assert_eq!(calls[1], ["--user", "daemon-reload"],);
        assert_eq!(calls[2], ["--user", "stop", "solstone-linux.service"]);
        assert_eq!(
            calls[3],
            &["--user", "enable", "--now", "solstone-linux.service"],
        );
        assert_eq!(
            calls[4],
            &["--user", "--no-pager", "status", "solstone-linux.service"],
        );
        assert_eq!(&calls[..5], &calls[5..]);
        assert!(
            calls
                .iter()
                .all(|call| !call.iter().any(|argument| argument == "restart"))
        );
    }

    #[test]
    fn first_install_starts_once_without_stopping_or_restarting() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let runner = FakeRunner {
            found: true,
            success: true,
            active: false,
            stdout: String::new(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };

        assert_eq!(install(&paths, &runner, &mut Vec::new()), 0);

        let calls = runner.calls.borrow();
        assert_eq!(calls.len(), 4);
        assert_eq!(
            calls[0],
            ["--user", "is-active", "--quiet", "solstone-linux.service"],
        );
        assert_eq!(calls[1], ["--user", "daemon-reload"]);
        assert_eq!(
            calls[2],
            ["--user", "enable", "--now", "solstone-linux.service"],
        );
        assert_eq!(
            calls[3],
            ["--user", "--no-pager", "status", "solstone-linux.service"],
        );
        assert!(calls.iter().all(|call| {
            !call
                .iter()
                .any(|argument| argument == "stop" || argument == "restart")
        }));
    }
    #[test]
    fn an_update_leaves_an_app_the_owner_quit_stopped() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        install(&paths, &FakeRunner::ok(), &mut Vec::new());
        let runner = FakeRunner {
            found: true,
            success: true,
            active: false,
            stdout: String::new(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };

        assert_eq!(install(&paths, &runner, &mut Vec::new()), 0);

        let calls = runner.calls.borrow();
        assert_eq!(
            calls.as_slice(),
            [
                vec!["--user", "is-active", "--quiet", "solstone-linux.service"],
                vec!["--user", "daemon-reload"],
                vec!["--user", "enable", "solstone-linux.service"],
                vec!["--user", "--no-pager", "status", "solstone-linux.service"],
            ]
        );
    }
    // tests/test_cli.py::test_cmd_install_service_writes_autostart_entry
    #[test]
    fn writes_reference_autostart_entry() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        install(&paths, &FakeRunner::ok(), &mut Vec::new());
        let value = fs::read_to_string(paths.desktop()).unwrap();
        for expected in [
            "Type=Application",
            "solstone-linux.service",
            "import-environment",
            "DISPLAY",
            "XAUTHORITY",
            "XDG_SESSION_TYPE",
            "Icon=solstone-observer",
        ] {
            assert!(value.contains(expected));
        }
    }
    #[test]
    fn without_an_autostart_entry_only_an_enabled_service_starts_at_login() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        fs::create_dir_all(paths.unit().parent().unwrap()).unwrap();
        fs::write(paths.unit(), b"unit").unwrap();
        let mut runner = FakeRunner::ok();
        runner.stdout = "enabled\n".into();
        assert!(starts_at_login(&paths, &runner));
        assert_eq!(
            runner.calls.borrow()[0],
            ["--user", "is-enabled", "solstone-linux.service"]
        );
        for other in ["disabled\n", "static\n", ""] {
            runner.stdout = other.into();
            assert!(!starts_at_login(&paths, &runner));
        }
        runner.stdout = "enabled\n".into();
        runner.error = true;
        assert!(!starts_at_login(&paths, &runner));
    }

    #[test]
    fn stop_for_window_stops_and_does_not_disable() {
        let runner = FakeRunner::ok();
        stop_for_window(&runner).unwrap();
        let calls = runner.calls.borrow().clone();
        assert_eq!(
            calls,
            vec![vec![
                "--user".to_string(),
                "stop".to_string(),
                "solstone-linux.service".to_string()
            ]]
        );
    }

    #[test]
    fn stop_for_window_reports_a_runner_error_and_does_not_disable() {
        let mut runner = FakeRunner::ok();
        runner.error = true;
        assert!(stop_for_window(&runner).is_err());
        let calls = runner.calls.borrow().clone();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].iter().all(|arg| arg != "disable"));
    }

    #[test]
    fn stop_for_window_reports_a_failed_stop_and_does_not_disable() {
        let mut runner = FakeRunner::ok();
        runner.success = false;
        assert!(stop_for_window(&runner).is_err());
        assert_eq!(runner.calls.borrow().len(), 1);
        assert!(runner.calls.borrow()[0].iter().all(|arg| arg != "disable"));
    }

    // missing systemctl is non-fatal after files are written.
    #[test]
    fn systemctl_missing_is_nonfatal() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let runner = FakeRunner {
            found: false,
            success: true,
            active: false,
            stdout: String::new(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };
        let mut output = Vec::new();
        assert_eq!(install(&paths, &runner, &mut output), 0);
        assert!(paths.unit().exists() && paths.desktop().exists());
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("systemctl daemon-reload failed"));
        assert!(output.contains("after systemd is available"));
        assert!(runner.calls.borrow().is_empty());
    }
    // present but failing systemctl is non-fatal after files are written.
    #[test]
    fn systemctl_nonzero_is_nonfatal() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let runner = FakeRunner {
            found: true,
            success: false,
            active: false,
            stdout: String::new(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };
        let mut output = Vec::new();
        assert_eq!(install(&paths, &runner, &mut output), 0);
        assert!(paths.unit().exists() && paths.desktop().exists());
        assert_eq!(runner.calls.borrow().len(), 4);
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains("systemctl enable --now solstone-linux.service failed"));
        assert!(output.contains("to inspect the error"));
    }
    // missing HOME cannot redirect service writes or removals into the current directory.
    #[test]
    fn production_paths_require_home() {
        let error = ServicePaths::from_environment(
            None,
            PathBuf::from("/usr/bin/solstone-linux"),
            None,
            None,
        )
        .err()
        .expect("missing HOME must fail");
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(error.to_string().contains("HOME is not set"));
    }
    // uninstall is ordered, idempotent, and preserves all owner data.
    #[test]
    fn uninstall_fake_tree_preserves_owner_data() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        fs::create_dir_all(paths.unit().parent().unwrap()).unwrap();
        fs::create_dir_all(paths.desktop().parent().unwrap()).unwrap();
        fs::write(paths.unit(), b"unit").unwrap();
        fs::write(paths.desktop(), b"desktop").unwrap();
        let sentinels = [
            ".config/solstone-linux/config.json",
            ".config/solstone-linux/restore_token",
            ".local/share/solstone-linux/state/facts",
            ".local/share/solstone-linux/captures/day/seg/file",
        ];
        for path in sentinels {
            let path = paths.home.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, path.to_string_lossy().as_bytes()).unwrap();
        }
        let runner = FakeRunner::ok();
        for _ in 0..2 {
            assert_eq!(uninstall(&paths, &runner, &mut Vec::new()), 0);
        }
        assert!(!paths.unit().exists() && !paths.desktop().exists());
        for path in sentinels {
            let path = paths.home.join(path);
            assert_eq!(fs::read(&path).unwrap(), path.to_string_lossy().as_bytes());
        }
        let calls = runner.calls.borrow();
        assert_eq!(&calls[0][1..], &["stop", "solstone-linux.service"]);
        assert_eq!(&calls[1][1..], &["disable", "solstone-linux.service"]);
        assert_eq!(&calls[2][1..], &["daemon-reload"]);
    }

    #[test]
    fn start_for_window_absent_flow() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let runner = FakeRunner {
            found: true,
            success: true,
            active: false,
            stdout: "LoadState=not-found\nActiveState=inactive\n".into(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };
        let mut out = Vec::new();
        assert_eq!(
            start_for_window(&paths, &runner, &mut out),
            WindowStart::Started
        );
        let calls = runner.calls.borrow();
        assert!(
            calls
                .iter()
                .all(|c| !c.iter().any(|arg| arg == "stop" || arg == "restart"))
        );
        let unit_content = fs::read_to_string(paths.unit()).unwrap();
        assert!(unit_content.contains(&format!("ExecStart={} run", paths.binary.display())));
    }

    #[test]
    fn start_for_window_inactive_and_failed_enables_without_restarting() {
        for state in ["inactive", "failed"] {
            let t = tempfile::tempdir().unwrap();
            let paths = fixture(&t, None);
            let runner = FakeRunner {
                found: true,
                success: true,
                active: false,
                stdout: format!("LoadState=loaded\nActiveState={state}\n"),
                error: false,
                calls: RefCell::new(Vec::new()),
            };
            let mut out = Vec::new();
            assert_eq!(
                start_for_window(&paths, &runner, &mut out),
                WindowStart::Started
            );
            let calls = runner.calls.borrow();
            assert_eq!(calls.len(), 3);
            assert_eq!(calls[1], ["--user", "daemon-reload"]);
            assert_eq!(
                calls[2],
                ["--user", "enable", "--now", "solstone-linux.service"]
            );
            assert!(
                calls
                    .iter()
                    .all(|c| !c.iter().any(|arg| arg == "stop" || arg == "restart"))
            );
        }
    }

    #[test]
    fn start_for_window_active_and_uncertain_do_not_start_stop_or_restart() {
        for (load, active, expected) in [
            ("loaded", "active", WindowStart::AlreadyActive),
            ("loaded", "activating", WindowStart::AlreadyActive),
            ("loaded", "deactivating", WindowStart::AlreadyActive),
            ("loaded", "reloading", WindowStart::AlreadyActive),
            ("something-else", "active", WindowStart::Uncertain),
            ("not-found-bad", "unknown", WindowStart::Uncertain),
        ] {
            let t = tempfile::tempdir().unwrap();
            let paths = fixture(&t, None);
            let runner = FakeRunner {
                found: true,
                success: true,
                active: true,
                stdout: format!("LoadState={load}\nActiveState={active}\n"),
                error: false,
                calls: RefCell::new(Vec::new()),
            };
            let mut out = Vec::new();
            assert_eq!(start_for_window(&paths, &runner, &mut out), expected);
            let calls = runner.calls.borrow();
            assert_eq!(calls.len(), 1);
            assert!(calls.iter().all(|c| {
                !c.iter()
                    .any(|arg| arg == "start" || arg == "stop" || arg == "restart")
            }));
        }
    }

    #[test]
    fn restart_rechecks_the_bus_owner_after_the_service_pid_probe() {
        let runner = FakeRunner {
            found: true,
            success: true,
            active: true,
            stdout: "MainPID=1234\n".into(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };
        let result = restart_matching_pid_guarded(&runner, 1234, &mut Vec::new(), &|| {
            assert_eq!(runner.calls.borrow().len(), 1);
            false
        });
        assert_eq!(result, MatchingRestart::NotMatching);
        assert_eq!(runner.calls.borrow().len(), 1);
    }

    #[test]
    fn restart_matching_pid_requires_exact_nonzero_match() {
        let runner = FakeRunner {
            found: true,
            success: true,
            active: true,
            stdout: "MainPID=1234\n".into(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };
        let mut out = Vec::new();
        assert_eq!(
            restart_matching_pid(&runner, 1234, &mut out),
            MatchingRestart::Restarted
        );
        let calls = runner.calls.borrow();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1], ["--user", "restart", "solstone-linux.service"]);

        let runner = FakeRunner {
            found: true,
            success: true,
            active: true,
            stdout: "MainPID=5678\n".into(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };
        let mut out = Vec::new();
        assert_eq!(
            restart_matching_pid(&runner, 1234, &mut out),
            MatchingRestart::NotMatching
        );
        assert_eq!(runner.calls.borrow().len(), 1);

        let runner = FakeRunner {
            found: true,
            success: true,
            active: true,
            stdout: "MainPID=0\n".into(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };
        let mut out = Vec::new();
        assert_eq!(
            restart_matching_pid(&runner, 0, &mut out),
            MatchingRestart::NotMatching
        );
        assert_eq!(runner.calls.borrow().len(), 1);

        let runner = FakeRunner {
            found: true,
            success: false,
            active: true,
            stdout: "MainPID=1234\n".into(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };
        let mut out = Vec::new();
        assert_eq!(
            restart_matching_pid(&runner, 1234, &mut out),
            MatchingRestart::Failed
        );
        assert_eq!(runner.calls.borrow().len(), 2);

        let runner = FakeRunner {
            found: true,
            success: true,
            active: true,
            stdout: "MainPID=1234\n".into(),
            error: true,
            calls: RefCell::new(Vec::new()),
        };
        let mut out = Vec::new();
        assert_eq!(
            restart_matching_pid(&runner, 1234, &mut out),
            MatchingRestart::Uncertain
        );
        assert_eq!(runner.calls.borrow().len(), 1);
    }

    #[test]
    fn install_moves_an_old_graphical_enablement_to_the_account() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let wants = paths
            .unit()
            .parent()
            .unwrap()
            .join("graphical-session.target.wants");
        fs::create_dir_all(&wants).unwrap();
        fs::write(wants.join("solstone-linux.service"), "").unwrap();
        let runner = FakeRunner::ok();
        assert_eq!(install(&paths, &runner, &mut Vec::new()), 0);
        assert!(!wants.join("solstone-linux.service").exists());
        assert!(
            runner
                .calls
                .borrow()
                .iter()
                .any(|call| call == &["--user", "enable", "--now", "solstone-linux.service"])
        );
    }

    #[test]
    fn the_window_start_moves_an_inactive_old_unit_too() {
        let t = tempfile::tempdir().unwrap();
        let paths = fixture(&t, None);
        let wants = paths
            .unit()
            .parent()
            .unwrap()
            .join("graphical-session.target.wants");
        fs::create_dir_all(&wants).unwrap();
        fs::write(wants.join("solstone-linux.service"), "").unwrap();
        fs::write(
            paths.unit(),
            "[Install]\nWantedBy=graphical-session.target\n",
        )
        .unwrap();
        fs::create_dir_all(paths.desktop().parent().unwrap()).unwrap();
        fs::write(paths.desktop(), "[Desktop Entry]\n").unwrap();
        let runner = FakeRunner {
            found: true,
            success: true,
            active: false,
            stdout: "LoadState=loaded\nActiveState=inactive\n".into(),
            error: false,
            calls: RefCell::new(Vec::new()),
        };
        assert_eq!(
            start_for_window(&paths, &runner, &mut Vec::new()),
            WindowStart::Started
        );
        assert!(!wants.join("solstone-linux.service").exists());
        assert_eq!(fs::read_to_string(paths.desktop()).unwrap(), DESKTOP_ENTRY);
        assert!(
            paths
                .home
                .join(".config/google-chrome/NativeMessagingHosts/app.solstone.browser.json")
                .is_file()
        );
    }

    #[test]
    fn normalize_executable_path_strips_deleted_suffix_unless_file_exists_on_disk() {
        let t = tempfile::tempdir().unwrap();
        let live = t.path().join("bin/solstone-linux");
        fs::create_dir_all(live.parent().unwrap()).unwrap();
        fs::write(&live, b"binary").unwrap();
        let deleted = t.path().join("bin/solstone-linux (deleted)");
        assert_eq!(normalize_executable_path(&deleted), live);

        let literal_deleted = t.path().join("bin/literal (deleted)");
        fs::write(&literal_deleted, b"binary").unwrap();
        assert_eq!(normalize_executable_path(&literal_deleted), literal_deleted);
    }
}
