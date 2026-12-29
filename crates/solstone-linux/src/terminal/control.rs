// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The owner's terminal and desktop-capture commands.
//!
//! With a daemon running, each goes through the request protocol, so it applies
//! without a restart and works with no session bus. With none, the command takes
//! the locks in the daemon's order and writes the config the daemon will read.

use solstone_i18n::{message, text};
use std::borrow::Cow;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use crate::config::{Config, ConfigPaths, load_config, resolve_config_paths, set_guided_field};
use crate::control_request::{self, Applier, Command, Outcome, WaitResult};
use crate::private_link::{CaptureRootLock, PrivateStateLock};
use crate::session_env::Runner;
use crate::shell_model::count_line;
use crate::tray::TrayCommand;

use super::legacy_find::{self, LegacyFindings, LegacyRootSources};
use super::state::{EngineState, TerminalState};
use super::supervisor::{LegacyProbe, TerminalSwitches};
use super::takeover::{self, StepError, TakeoverHost};
use super::takeover_continuity;
use super::takeover_state::{self, Continuity, Phase, Stored, TakeoverState};

/// Exit code for a refused `terminal on`.
pub const REFUSED: i32 = 2;
/// Exit code for a request that could not be answered in time; safe to retry.
pub const TEMPORARY: i32 = 75;
/// The move needs the owner's agreement and it was not given.
pub const NEEDS_CONSENT: i32 = 3;

fn legacy_refusal() -> &'static str {
    text!("linux.terminal.control.solstonetmuxisstillinstalled")
}

fn running(config: &Config) -> bool {
    CaptureRootLock::is_held(&config.base_dir)
}

/// The config directory the daemon reads: the user manager's absolute
/// `XDG_CONFIG_HOME`, else `~/.config`. An explicit path always wins.
fn daemon_paths(paths: &ConfigPaths, runner: &dyn Runner) -> std::io::Result<ConfigPaths> {
    if paths.config_dir.is_some() {
        return Ok(paths.clone());
    }
    let manager = crate::session_env::try_manager_environment(runner)?;
    if manager
        .get("XDG_CONFIG_HOME")
        .is_some_and(|value| value.starts_with(['\'', '"', '$']))
    {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let config_dir = manager
        .get("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
        .join("solstone-linux");
    Ok(ConfigPaths {
        base_dir: paths.base_dir.clone(),
        config_dir: Some(config_dir),
    })
}

// Without systemctl, a standalone command has only its own environment.
fn cli_paths(paths: &ConfigPaths, runner: &dyn Runner) -> std::io::Result<ConfigPaths> {
    if runner.which("systemctl").is_none() {
        return Ok(paths.clone());
    }
    daemon_paths(paths, runner)
}

pub fn window_paths() -> std::io::Result<ConfigPaths> {
    daemon_paths(&ConfigPaths::default(), &crate::cli::SystemRunner)
}

// The app can own the capture root well before it owns the bus. During
// that gap the window may still save switches. Take this lock briefly
// for offline edits and initial setup, then for the rest of the run
// before opening any input. Never wait for the capture root under it.
fn switch_lock(config: &Config) -> std::io::Result<std::fs::File> {
    // The config and capture roots can be the same directory. Keep the
    // handoff independent of the short config-directory merge lock.
    CaptureRootLock::open_switch_lock(&config.base_dir).map_err(std::io::Error::other)
}

pub(crate) fn own_switches(config: &Config) -> std::io::Result<std::fs::File> {
    wait_for_switches(config, control_request::SETTING_BOUND)
}

fn wait_for_switches(config: &Config, bound: Duration) -> std::io::Result<std::fs::File> {
    let lock = switch_lock(config)?;
    let deadline = std::time::Instant::now() + bound;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(std::fs::TryLockError::WouldBlock) if std::time::Instant::now() < deadline => {
                std::thread::sleep(WAIT_POLL)
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            Err(std::fs::TryLockError::Error(error)) => return Err(error),
        }
    }
}

/// None means the choice must go to the running app or be tried again.
pub fn save_window_switch(
    which: crate::config::OwnerSwitch,
    on: bool,
) -> std::io::Result<Option<ConfigPaths>> {
    save_offline_switch(
        &ConfigPaths::default(),
        &crate::cli::SystemRunner,
        which,
        on,
    )
}

fn save_offline_switch(
    paths: &ConfigPaths,
    runner: &dyn Runner,
    which: crate::config::OwnerSwitch,
    on: bool,
) -> std::io::Result<Option<ConfigPaths>> {
    use crate::private_link::PrivateStateLockLiveness;
    let config = resolve_config_paths(paths);
    // Pin a stopped app until the save finishes. If it is already starting,
    // a foreground run may have chosen a different settings directory.
    let idle = CaptureRootLock::try_acquire(&config.base_dir).map_err(std::io::Error::other)?;
    let lock = switch_lock(&config)?;
    match lock.try_lock() {
        Ok(()) => {
            let target = daemon_paths(paths, runner)?;
            if idle.is_none()
                && !matches!(
                    PrivateStateLock::try_probe(&resolve_config_paths(&target).config_dir),
                    Ok(PrivateStateLockLiveness::LiveOwner
                        | PrivateStateLockLiveness::LiveOwnerNotReady)
                )
            {
                return Ok(None);
            }
            crate::config::set_owner_switch(&target, which, on)?;
            Ok(Some(target))
        }
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(error)) => Err(error),
    }
}

fn write_without_daemon(paths: &ConfigPaths, field: &str, value: bool) -> Result<(), String> {
    let config = resolve_config_paths(paths);
    let capture = CaptureRootLock::try_acquire(&config.base_dir)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| text!("linux.control.thesolstoneappisstartingtryagain").to_owned())?;
    let mut state =
        PrivateStateLock::acquire(&config.config_dir).map_err(|error| error.to_string())?;
    state.adopt_capture_root(capture);
    let _switches = own_switches(&config).map_err(|error| error.to_string())?;
    if field == "terminal" {
        return write_terminal(paths, &config.state_dir(), value, None)
            .map(|_| ())
            .map_err(|error| error.to_string());
    }
    set_guided_field(paths, field, Value::Bool(value))
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn report(outcome: Outcome, output: &mut dyn Write, errors: &mut dyn Write) -> i32 {
    let target: &mut dyn Write = if outcome.code == 0 { output } else { errors };
    let _ = writeln!(target, "{}", outcome.line);
    outcome.code
}

fn send(
    state_dir: &std::path::Path,
    command: &Command,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    match control_request::request(state_dir, command) {
        Ok(WaitResult::Answered(outcome)) => report(outcome, output, errors),
        Ok(WaitResult::TimedOut { .. }) => {
            let _ = writeln!(
                errors,
                "{}",
                text!("linux.terminal.control.solstoneappdidnotanswer")
            );
            TEMPORARY
        }
        Err(error) => {
            let _ = writeln!(
                errors,
                "{}",
                message!("linux.terminal.control.couldnotreachsolstoneapp", "error" => error)
            );
            1
        }
    }
}

/// One owner on/off choice, as a request to the daemon or a saved field.
struct OwnerSwitch<'a> {
    command: Command,
    field: &'a str,
    value: bool,
    confirmation: &'a str,
}

fn set_owner_switch(
    paths: ConfigPaths,
    switch: OwnerSwitch<'_>,
    runner: &dyn Runner,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let config = resolve_config_paths(&paths);
    if running(&config) {
        return send(&config.state_dir(), &switch.command, output, errors);
    }
    match cli_paths(&paths, runner)
        .map_err(|error| error.to_string())
        .and_then(|target| write_without_daemon(&target, switch.field, switch.value))
    {
        Ok(()) => {
            let confirmation = switch.confirmation;
            let _ = writeln!(
                output,
                "{}",
                message!("linux.terminal.control.confirmationsolstoneappisnt", "confirmation" => confirmation)
            );
            0
        }
        Err(error) => {
            let _ = writeln!(
                errors,
                "{}",
                message!("linux.terminal.control.couldnotsavethaterror", "error" => error)
            );
            1
        }
    }
}

pub fn set_terminal(
    paths: ConfigPaths,
    enabled: bool,
    consent: &mut Consent<'_>,
    runner: &dyn Runner,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let sources = LegacyRootSources::current(runner);
    set_terminal_with_sources(paths, enabled, consent, &sources, runner, output, errors)
}

/// How the owner agrees to moving an old install in.
pub struct Consent<'a> {
    pub yes: bool,
    pub tty: bool,
    pub read_answer: &'a mut dyn FnMut() -> Option<String>,
}

impl Consent<'_> {
    fn granted(&mut self, output: &mut dyn Write) -> bool {
        if self.yes {
            return true;
        }
        if !self.tty {
            return false;
        }
        let _ = write!(output, "{} ", consent_question());
        let _ = output.flush();
        (self.read_answer)()
            .is_some_and(|answer| matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
    }
}

fn consent_question() -> &'static str {
    text!("linux.terminal.control.thismovessolstonetmuxinto")
}
fn consent_needed() -> &'static str {
    text!("linux.terminal.control.movingsolstonetmuxneedsok")
}

/// `terminal adopt-tmux`: moves an old install in, or hands that to the daemon.
pub fn adopt_tmux(
    paths: ConfigPaths,
    consent: &mut Consent<'_>,
    runner: &dyn Runner,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let sources = LegacyRootSources::current(runner);
    adopt_tmux_with(
        paths,
        consent,
        false,
        &sources,
        runner,
        control_request::LONGEST_BOUND,
        output,
        errors,
    )
}

fn unusable_record_line(path: &std::path::Path) -> String {
    message!("linux.terminal.control.recordmovingsolstonetmuxcan", "value1" => path.display())
}

#[allow(clippy::too_many_arguments)]
fn adopt_tmux_with(
    paths: ConfigPaths,
    consent: &mut Consent<'_>,
    terminal_on: bool,
    sources: &LegacyRootSources,
    runner: &dyn Runner,
    bound: Duration,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let config = resolve_config_paths(&paths);
    let state_dir = config.state_dir();
    match takeover_state::load(&state_dir) {
        Stored::Unusable(path) => {
            let _ = writeln!(errors, "{}", unusable_record_line(&path));
            return 1;
        }
        Stored::Present(state) if state.is_done() => {
            let _ = writeln!(
                output,
                "{}",
                text!("linux.terminal.control.solstonetmuxhasalreadymoved")
            );
            return 0;
        }
        Stored::Present(_) => {}
        Stored::Absent => {
            if !legacy_find::find(sources).found() {
                let _ = writeln!(
                    output,
                    "{}",
                    text!("linux.terminal.control.nosolstonetmuxmove")
                );
                return 0;
            }
            if !consent.granted(output) {
                let _ = writeln!(errors, "{}", consent_needed());
                return NEEDS_CONSENT;
            }
        }
    }
    if running(&config) {
        adopt_through_daemon(&state_dir, terminal_on, bound, output, errors)
    } else {
        adopt_with_no_daemon(&paths, terminal_on, sources, runner, output, errors)
    }
}

const WAIT_POLL: Duration = Duration::from_millis(100);

fn adopt_through_daemon(
    state_dir: &std::path::Path,
    terminal_on: bool,
    bound: Duration,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let deadline = std::time::Instant::now() + bound;
    let command = Command::AdoptTmux { terminal_on };
    let temporary = |errors: &mut dyn Write| {
        let _ = writeln!(
            errors,
            "{}",
            text!("linux.terminal.control.solstoneappisstillmoving")
        );
        TEMPORARY
    };
    loop {
        match control_request::daemon_advertises(state_dir, &command) {
            control_request::Advertised::Supported => break,
            control_request::Advertised::Unsupported => {
                let _ = writeln!(
                    errors,
                    "{}",
                    text!("linux.terminal.control.solstoneappneedsrestartingbefore")
                );
                return TEMPORARY;
            }
            control_request::Advertised::NotYet => {}
        }
        if std::time::Instant::now() >= deadline {
            let _ = writeln!(
                errors,
                "{}",
                text!("linux.terminal.control.solstoneappdidnotanswer2")
            );
            return TEMPORARY;
        }
        std::thread::sleep(WAIT_POLL);
    }
    let accepted = match control_request::submit(state_dir, &command) {
        Ok(id) => control_request::wait(
            state_dir,
            &id,
            deadline.saturating_duration_since(std::time::Instant::now()),
            WAIT_POLL,
        ),
        Err(error) => {
            let _ = writeln!(
                errors,
                "{}",
                message!("linux.terminal.control.couldnotreachsolstoneapp", "error" => error)
            );
            return 1;
        }
    };
    match accepted {
        WaitResult::Answered(outcome) if outcome.code != 0 => {
            return report(outcome, output, errors);
        }
        WaitResult::Answered(_) => {}
        WaitResult::TimedOut { withdrawn: true } => {
            let _ = writeln!(
                errors,
                "{}",
                text!("linux.terminal.control.solstoneappdidnotanswer2")
            );
            return TEMPORARY;
        }
        WaitResult::TimedOut { withdrawn: false } => return temporary(errors),
    }
    loop {
        if let Stored::Present(state) = takeover_state::load(state_dir)
            && state.phase >= Phase::Recovered
            && state.settings_applied
            && state.terminal_settled
        {
            let _ = writeln!(
                output,
                "{}",
                text!("linux.terminal.control.solstonetmuxhasmoved")
            );
            return 0;
        }
        if std::time::Instant::now() >= deadline {
            return temporary(errors);
        }
        std::thread::sleep(WAIT_POLL);
    }
}

fn adopt_with_no_daemon(
    paths: &ConfigPaths,
    terminal_on: bool,
    sources: &LegacyRootSources,
    runner: &dyn Runner,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let failed = |errors: &mut dyn Write, error: String| {
        let _ = writeln!(
            errors,
            "{}",
            message!("linux.terminal.control.couldnotmovesolstonetmux", "error" => error)
        );
        1
    };
    let target = match cli_paths(paths, runner) {
        Ok(paths) => paths,
        Err(error) => return failed(errors, error.to_string()),
    };
    let config = resolve_config_paths(&target);
    let capture = match CaptureRootLock::try_acquire(&config.base_dir) {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            let _ = writeln!(
                errors,
                "{}",
                text!("linux.terminal.control.solstoneappisstartingtry")
            );
            return TEMPORARY;
        }
        Err(error) => return failed(errors, error.to_string()),
    };
    let mut lock = match PrivateStateLock::acquire(&config.config_dir) {
        Ok(lock) => lock,
        Err(error) => return failed(errors, error.to_string()),
    };
    lock.adopt_capture_root(capture);
    let _switches = match own_switches(&config) {
        Ok(lock) => lock,
        Err(error) => return failed(errors, error.to_string()),
    };
    let state_dir = config.state_dir();
    let host = TakeoverHost::new(runner, sources.clone());
    let step = |result: Result<(), StepError>, errors: &mut dyn Write| match result {
        Ok(()) => None,
        Err(StepError::Temporary(text)) => {
            let _ = writeln!(errors, "{}", waiting_for_with_retry(&text, true));
            Some(TEMPORARY)
        }
        Err(StepError::Refused(text)) => {
            let _ = writeln!(errors, "{}", waiting_for_with_retry(&text, false));
            Some(1)
        }
    };
    let mut state = match takeover_state::load(&state_dir) {
        Stored::Present(state) => *state,
        Stored::Unusable(path) => {
            let _ = writeln!(errors, "{}", unusable_record_line(&path));
            return 1;
        }
        Stored::Absent => match takeover::prepare(&host) {
            Ok(state) => state,
            Err(error) => return step(Err(error), errors).unwrap_or(1),
        },
    };
    state.owner_turned_on |= terminal_on;
    if let Err(error) = takeover_state::save(&state_dir, &state) {
        return failed(errors, error.to_string());
    }
    if terminal_on && let Err(error) = clear_pending_off(&target, &state_dir) {
        return failed(errors, error.to_string());
    }
    if state.phase == Phase::Consented {
        if let Some(code) = step(takeover::stop_for_good(&host, &mut state), errors) {
            return code;
        }
        if let Err(error) = takeover_state::save(&state_dir, &state) {
            let _ = writeln!(
                errors,
                "{}",
                message!("linux.terminal.control.couldnotrecordmoveyet", "error" => error)
            );
            return TEMPORARY;
        }
    }
    crate::source_intake::carry_tmux_roots(&state_dir, &state.data_roots);
    if let Some(code) = step(takeover::recover_roots(&mut state), errors) {
        return code;
    }
    if let Err(error) = takeover_state::save(&state_dir, &state) {
        let _ = writeln!(
            errors,
            "{}",
            message!("linux.terminal.control.couldnotrecordmoveyet", "error" => error)
        );
        return TEMPORARY;
    }
    let _ = writeln!(
        output,
        "{}",
        text!("linux.terminal.control.solstonetmuxhasmovedsolstone")
    );
    0
}

// An explicit On supersedes a failed Off only after consent is saved.
fn clear_pending_off(paths: &ConfigPaths, state_dir: &std::path::Path) -> std::io::Result<()> {
    let mut choices = TERMINAL_CHOICE.lock().unwrap_or_else(|p| p.into_inner());
    clear_saved_off(paths)?;
    choices.entry(state_dir.to_owned()).or_default().pending_off = false;
    Ok(())
}

fn clear_saved_off(paths: &ConfigPaths) -> std::io::Result<()> {
    if crate::config::terminal_off_pending(paths)? {
        // Leave the switch off until recovery has finished.
        set_guided_field(paths, "terminal", Value::Bool(false))?;
    }
    Ok(())
}

// Only the final choice, never the service stop or recovery, takes this lock.
// A preparation can read the old service before a move record exists.
// Remember Off across that gap without blocking settings on the service.
#[derive(Clone, Copy, Default)]
pub(super) struct Choice {
    generation: u64,
    pub(super) pending_off: bool,
}
pub(super) static TERMINAL_CHOICE: Mutex<std::collections::BTreeMap<std::path::PathBuf, Choice>> =
    Mutex::new(std::collections::BTreeMap::new());

pub(crate) fn write_terminal(
    paths: &ConfigPaths,
    state_dir: &std::path::Path,
    enabled: bool,
    live: Option<&dyn crate::window_control::LiveSettings>,
) -> std::io::Result<Config> {
    write_terminal_using(paths, state_dir, enabled, live, revoke_start)
}

pub(super) fn revoke_start(state_dir: &std::path::Path) -> std::io::Result<()> {
    if takeover_state::update(state_dir, |state| {
        if !state.terminal_settled {
            state.service_was_on = false;
            state.owner_turned_on = false;
        }
    })?
    .is_none()
        && takeover_state::load(state_dir) != Stored::Absent
    {
        return Err(std::io::Error::other(
            "cannot read the pending terminal move",
        ));
    }
    Ok(())
}

pub(super) fn write_terminal_using(
    paths: &ConfigPaths,
    state_dir: &std::path::Path,
    enabled: bool,
    live: Option<&dyn crate::window_control::LiveSettings>,
    revoke: impl FnOnce(&std::path::Path) -> std::io::Result<()>,
) -> std::io::Result<Config> {
    let mut choices = TERMINAL_CHOICE.lock().unwrap_or_else(|p| p.into_inner());
    let choice = choices.entry(state_dir.to_owned()).or_default();
    if !enabled {
        choice.generation += 1;
        choice.pending_off = true;
        if let Some(live) = live {
            live.terminal(false);
        }
        // Revoke the pending start before saving Off. On error the runner
        // must retry this choice before it can settle the move.
        if let Err(error) = revoke(state_dir) {
            crate::config::save_pending_terminal_off(paths)?;
            return Err(error);
        }
    }
    let saved = set_guided_field(paths, "terminal", Value::Bool(enabled))?;
    choice.pending_off = false;
    if enabled && let Some(live) = live {
        live.terminal(true);
    }
    Ok(saved)
}

fn set_terminal_with_sources(
    paths: ConfigPaths,
    enabled: bool,
    consent: &mut Consent<'_>,
    sources: &LegacyRootSources,
    runner: &dyn Runner,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    if enabled {
        let state_dir = resolve_config_paths(&paths).state_dir();
        let stored = takeover_state::load(&state_dir);
        // A move that has not reached the app yet is finished first.
        let unfinished = stored
            .present()
            .is_some_and(|state| state.phase < Phase::Recovered);
        if unfinished || (stored == Stored::Absent && legacy_find::find(sources).found()) {
            return adopt_tmux_with(
                paths,
                consent,
                true,
                sources,
                runner,
                control_request::LONGEST_BOUND,
                output,
                errors,
            );
        }
    }
    let (command, confirmation) = if enabled {
        (Command::TerminalOn, text!("linux.terminal.control.ison"))
    } else {
        (Command::TerminalOff, text!("linux.terminal.control.isoff"))
    };
    set_owner_switch(
        paths,
        OwnerSwitch {
            command,
            field: "terminal",
            value: enabled,
            confirmation,
        },
        runner,
        output,
        errors,
    )
}

pub fn set_desktop_capture(
    paths: ConfigPaths,
    enabled: bool,
    runner: &dyn Runner,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let (command, confirmation) = if enabled {
        (
            Command::DesktopCaptureOn,
            text!("linux.terminal.control.screenison"),
        )
    } else {
        (
            Command::DesktopCaptureOff,
            text!("linux.terminal.control.screenisoff"),
        )
    };
    set_owner_switch(
        paths,
        OwnerSwitch {
            command,
            field: "desktop_capture",
            value: enabled,
            confirmation,
        },
        runner,
        output,
        errors,
    )
}

/// Pause or resume when the daemon has no bus name to reach.
pub fn control_without_bus(
    paths: ConfigPaths,
    command: Command,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let config = resolve_config_paths(&paths);
    if !running(&config) {
        let _ = writeln!(
            errors,
            "{}",
            text!("linux.panel.thesolstoneappisnotrunningsothereisnothing")
        );
        return 1;
    }
    send(&config.state_dir(), &command, output, errors)
}

/// The words for a stored reason code. `None` for one this app doesn't know.
fn new_history_reason(code: &str) -> Option<&'static str> {
    Some(match code {
        "paired_device_not_found" => text!("linux.terminal.reason.paireddevicenotfound"),
        "migration_target_conflict" => text!("linux.terminal.reason.targetconflict"),
        "migration_protocol_unsupported" => text!("linux.terminal.reason.protocolunsupported"),
        "migration_forbidden" => text!("linux.terminal.reason.forbidden"),
        "migration_request_invalid" => text!("linux.terminal.reason.requestinvalid"),
        "migration_replay_forbidden" => text!("linux.terminal.reason.replayforbidden"),
        "migration_self_replacement" => text!("linux.terminal.reason.selfreplacement"),
        "migration_operation_conflict" => text!("linux.terminal.reason.operationconflict"),
        "journal_too_old" => text!("linux.terminal.reason.journaltooold"),
        "no_old_pairing" => text!("linux.terminal.reason.nooldpairing"),
        "two_old_pairings" => text!("linux.terminal.reason.twooldpairings"),
        "different_journal" => text!("linux.terminal.reason.differentjournal"),
        _ => return None,
    })
}

/// The words for the stored last answer, or for why a step stopped: a code, a
/// fixed English sentence, or a sentence already in the owner's language.
/// Uses a neutral non-retry fallback for unrecognized codes because stored
/// answers can come from either transient or refused steps.
fn waiting_for(answer: &str) -> Cow<'_, str> {
    waiting_for_with_retry(answer, false)
}

fn waiting_for_with_retry(answer: &str, retrying: bool) -> Cow<'_, str> {
    match answer {
        takeover_continuity::JOURNAL_UNREACHABLE => {
            Cow::Borrowed(text!("linux.terminal.reason.journalunreachable"))
        }
        takeover::STILL_RUNNING => Cow::Borrowed(text!("linux.terminal.takeover.stillrunning")),
        takeover::WOULD_NOT_STOP => Cow::Borrowed(text!("linux.terminal.takeover.wouldnotstop")),
        takeover::STILL_STOPPING => Cow::Borrowed(text!("linux.terminal.takeover.stillstopping")),
        _ if answer.starts_with("status ") => match answer
            .strip_prefix("status ")
            .map(str::trim)
            .filter(|code| !code.is_empty() && code.bytes().all(|b| b.is_ascii_digit()))
        {
            Some(code) => Cow::Owned(message!(
                "linux.terminal.reason.httpstatuscode",
                "code" => code
            )),
            None => Cow::Borrowed(text!("linux.terminal.reason.httpstatus")),
        },
        // A code is ASCII with no spaces.
        _ if answer.contains(' ') || !answer.is_ascii() => Cow::Borrowed(answer),
        _ => match new_history_reason(answer) {
            Some(reason) => Cow::Borrowed(reason),
            None if retrying => Cow::Borrowed(text!("linux.terminal.reason.other")),
            None => Cow::Owned(message!(
                "linux.terminal.reason.unknowncode",
                "code" => answer
            )),
        },
    }
}

fn takeover_lines(config: &Config, include_held: bool) -> Vec<String> {
    let state = match takeover_state::load(&config.state_dir()) {
        Stored::Absent => return Vec::new(),
        Stored::Unusable(path) => return vec![format!("  {}", unusable_record_line(&path))],
        Stored::Present(state) => state,
    };
    let mut lines = Vec::new();
    let phase = match state.phase {
        Phase::Consented => Some(text!("linux.terminal.control.stopold")),
        Phase::Stopped => Some(text!("linux.terminal.control.bringold")),
        Phase::Recovered => Some(text!("linux.terminal.control.finishing")),
        Phase::Done => None,
    };
    if let Some(phase) = phase {
        lines.push(message!("linux.terminal.control.movingsolstonetmuxphase", "phase" => phase));
    }
    match &state.continuity {
        Some(Continuity::Adopted) => {
            lines
                .push(text!("linux.control.terminalhistorycontinuedundertheoldpairing").to_owned());
        }
        Some(Continuity::Continued) => {
            lines.push(text!("linux.control.terminalhistorycontinued").to_owned());
        }
        Some(Continuity::NewStream {
            reason,
            needs_attention,
        }) => {
            lines.push(match new_history_reason(reason) {
                Some(reason) => {
                    message!("linux.terminal.control.newterminalhistoryfromhere", "reason" => reason)
                }
                None => text!("linux.terminal.control.newterminalhistory").to_owned(),
            });
            if *needs_attention {
                lines
                    .push(text!("linux.control.thisneedsattentionpleasecontactsupport").to_owned());
            }
        }
        None => {}
    }
    if !state.service_was_on && !state.owner_turned_on && state.terminal_settled {
        lines.push(text!("linux.control.solstonefortmuxhadbeenstoppedso").to_owned());
    }
    if let Some(answer) = &state.last_answer {
        lines.push(
            message!("linux.terminal.control.waitinganswer", "answer" => waiting_for(answer)),
        );
    }
    for path in &state.conflicting_credentials {
        lines.push(
            message!("linux.terminal.control.morethanoneoldpairing", "value1" => path.display()),
        );
    }
    let record_path = takeover_state::state_path(&config.state_dir());
    for (root, record) in &state.roots {
        // `problem` is the system's own English, kept in the record for support.
        if let Some(problem) = record.problem.as_deref() {
            let error = crate::copy::bound_error_text(problem, 200);
            if error.is_empty() {
                lines.push(message!(
                    "linux.terminal.control.couldntusefolder",
                    "folder" => root.display()
                ));
            } else {
                lines.push(message!(
                    "linux.terminal.control.couldntusefoldererror",
                    "folder" => root.display(),
                    "error" => error,
                    "record" => record_path.display()
                ));
            }
        }
        if record.waiting != 0 {
            lines.push(count_line(
                "linux.terminal.control.tmuxsegmentscount",
                record.waiting as u64,
            ));
        }
        if include_held && record.held != 0 {
            lines.push(count_line(
                "linux.terminal.control.oldsegmentsheldcount",
                record.held as u64,
            ));
        }
        for path in &record.problem_paths {
            lines.push(message!("linux.terminal.control.problem", "value1" => path.display()));
        }
    }
    lines
}

/// The terminal lines of `doctor` and `terminal status` (includes held counts).
pub fn status_lines(config: &Config, say_if_stopped: bool) -> Vec<String> {
    status_lines_with_options(config, say_if_stopped, true)
}

/// The terminal lines of `status` (omits held/quarantined segment lines).
pub fn status_lines_for_status(config: &Config, say_if_stopped: bool) -> Vec<String> {
    status_lines_with_options(config, say_if_stopped, false)
}

pub fn status_lines_with_options(
    config: &Config,
    say_if_stopped: bool,
    include_held: bool,
) -> Vec<String> {
    let daemon = running(config);
    let state = TerminalState::read(&config.state_dir());
    let engine_running = daemon
        && state
            .as_ref()
            .is_some_and(|s| s.state == EngineState::Running);
    let (current_identity, current_pairing) =
        crate::private_link::current_identity_and_pairing_from_config(&config.config_dir);
    let counts = super::layout::count_segments_for_pairing(
        &config.captures_dir(),
        engine_running,
        current_identity.as_deref(),
        current_pairing.as_deref(),
    );
    let on = if daemon {
        state
            .as_ref()
            .map_or(config.terminal, |state| state.terminal)
    } else {
        config.terminal
    };
    let status_word = if on {
        text!("linux.copy.on")
    } else {
        text!("linux.copy.off")
    };
    let mut lines = vec![message!(
        "linux.ui.terminalterminalstatus",
        "terminal-status" => status_word
    )];
    lines.extend(takeover_lines(config, include_held));
    match (daemon, &state) {
        (false, _) => {
            if say_if_stopped {
                lines.push(text!("linux.control.thesolstoneappisntrunning").to_owned());
            }
        }
        (true, Some(state)) => {
            lines.push(format!("  {}", state.engine_line()));
            if let Some(tmux) = &state.tmux_path {
                lines.push(message!("linux.terminal.control.tmux", "value1" => tmux.display()));
            }
            for key in &state.ignored_settings {
                lines.push(message!("linux.terminal.control.ignoredsettingkey", "key" => key));
            }
        }
        (true, None) => {}
    }
    if counts.waiting != 0 {
        lines.push(count_line(
            "linux.terminal.control.segmentswaitingcount",
            counts.waiting,
        ));
    }
    if counts.awaiting_recovery != 0 {
        lines.push(count_line(
            "linux.terminal.control.segmentsunfinishedcount",
            counts.awaiting_recovery,
        ));
    }
    if include_held && counts.held != 0 {
        lines.push(count_line(
            "linux.terminal.control.segmentsheldcount",
            counts.held,
        ));
    }
    lines
}

/// The config whose `terminal` choice status reports. With no daemon running that
/// is the config the daemon will read, which `terminal on` wrote to.
pub fn config_for_status(paths: &ConfigPaths, config: &Config, runner: &dyn Runner) -> Config {
    if running(config) {
        return config.clone();
    }
    daemon_paths(paths, runner).map_or_else(|_| config.clone(), |target| load_config(target).config)
}

/// Whether screen and audio can run, for `status`.
pub fn desktop_lines(config: &Config) -> Vec<String> {
    if !config.desktop_capture && !config.audio_capture {
        return vec![text!("linux.terminal.control.screenoffstatus").to_owned()];
    }
    let mut lines = Vec::new();
    let no_desktop = crate::desktop_session::doctor_resolver()
        .ok()
        .map(|mut resolver| resolver.resolve(std::time::Instant::now()).presence)
        == Some(crate::desktop_session::SessionPresence::NoDesktop);
    if no_desktop {
        lines.push(text!("linux.control.screenandaudioneedyourdesktopsession").to_owned());
    }
    lines.extend(session_bus_line(config));
    lines
}

/// The line for a daemon that started without a session bus, for `status` and `doctor`.
pub fn session_bus_line(config: &Config) -> Option<String> {
    (running(config)
        && config
            .state_dir()
            .join(crate::desktop_component::NO_BUS_MARKER)
            .exists())
    .then(|| no_bus_line().to_owned())
}

/// Said by `status` and `doctor` when the daemon started without a session bus.
pub fn no_bus_line() -> &'static str {
    text!("linux.terminal.control.screenaudiorestartappafter")
}

pub fn terminal_status(paths: ConfigPaths, output: &mut dyn Write) -> i32 {
    let config = load_config(paths).config;
    for line in status_lines(&config, true) {
        if writeln!(output, "{line}").is_err() {
            return 1;
        }
    }
    0
}

/// Applies saved live settings (`terminal`, `desktop_capture`, `journal_notice_alerts`) to the running app.
pub struct DaemonLiveSettings {
    pub terminal: TerminalSwitches,
    pub terminal_sync: super::TerminalSync,
    pub commands: Mutex<Sender<TrayCommand>>,
    pub(crate) audio_status: Arc<dyn Fn() -> bool + Send + Sync>,
    pub(crate) inputs: Arc<dyn Fn(bool, bool) + Send + Sync>,
    pub(crate) notices: crate::notices::NoticesHandle,
}

impl DaemonLiveSettings {
    fn send(&self, command: TrayCommand) {
        let sender = self.commands.lock().unwrap_or_else(|p| p.into_inner());
        if sender.send(command).is_err() {
            tracing::warn!("The solstone app is stopping; that change applies at the next start");
        }
    }
}

impl crate::window_control::LiveSettings for DaemonLiveSettings {
    fn terminal(&self, enabled: bool) {
        self.terminal_sync.set_enabled(enabled);
        self.terminal.set_enabled(enabled);
    }

    fn terminal_settings(&self, settings: Value) {
        self.terminal
            .set_settings(super::settings::TerminalSettings::from_saved(Some(
                &settings,
            )));
    }

    fn recheck_terminal(&self) {
        self.terminal.recheck();
    }

    fn desktop_capture(&self, enabled: bool) {
        self.desktop_inputs(enabled, enabled);
    }

    fn audio_available(&self) -> Option<bool> {
        Some((self.audio_status)())
    }

    fn desktop_inputs(&self, screen: bool, audio: bool) {
        (self.inputs)(screen, audio);
        self.send(TrayCommand::SetDesktopCapture(screen, audio));
    }

    fn journal_notice_alerts(&self, enabled: bool) {
        self.notices.set_alerts_enabled(enabled);
    }

    fn pause(&self, minutes: Option<u64>) -> bool {
        // Directly as well: the observer can be inside a portal prompt for minutes.
        self.terminal.set_paused(true);
        let sender = self
            .commands
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        crate::tray::Control::request(&sender, Some(minutes.unwrap_or(0).saturating_mul(60)))
    }

    fn resume(&self) -> bool {
        let sender = self
            .commands
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        crate::tray::Control::request(&sender, None)
    }
}

/// Reads what an old install is, without changing anything.
pub type TakeoverPrepare = Arc<dyn Fn() -> Result<TakeoverState, StepError> + Send + Sync>;

/// Applies requests inside the running daemon.
pub struct DaemonApplier {
    pub paths: ConfigPaths,
    pub live: Arc<dyn crate::window_control::LiveSettings>,
    pub legacy: LegacyProbe,
    pub state_dir: PathBuf,
    pub prepare: TakeoverPrepare,
    pub wake_takeover: Arc<dyn Fn() + Send + Sync>,
}

impl DaemonApplier {
    /// Records the owner's agreement; the takeover's own thread does the work.
    fn adopt(&self, terminal_on: bool) -> Outcome {
        let choices = || TERMINAL_CHOICE.lock().unwrap_or_else(|p| p.into_inner());
        let before = choices()
            .get(&self.state_dir)
            .copied()
            .unwrap_or_default()
            .generation;
        match takeover_state::load(&self.state_dir) {
            Stored::Unusable(path) => Outcome::failed(1, unusable_record_line(&path)),
            Stored::Present(_) => {
                if terminal_on {
                    let mut current = choices();
                    let choice = current.entry(self.state_dir.clone()).or_default();
                    if choice.generation != before {
                        return Outcome::ok(text!("linux.terminal.control.moving"));
                    }
                    if !matches!(
                        takeover_state::update(&self.state_dir, |state| {
                            state.owner_turned_on = true;
                        }),
                        Ok(Some(()))
                    ) {
                        return Outcome::failed(
                            1,
                            unusable_record_line(&takeover_state::state_path(&self.state_dir)),
                        );
                    }
                    if let Err(error) = clear_saved_off(&self.paths) {
                        return Outcome::failed(
                            1,
                            message!("linux.terminal.control.couldnotsavethaterror", "error" => error),
                        );
                    }
                    choice.pending_off = false;
                }
                (self.wake_takeover)();
                Outcome::ok(text!("linux.terminal.control.moving"))
            }
            Stored::Absent => {
                if !(self.legacy)().found() {
                    return Outcome::failed(1, text!("linux.terminal.control.nosolstonetmuxmove"));
                }
                let mut state = match (self.prepare)() {
                    Ok(state) => state,
                    Err(StepError::Refused(text)) => return Outcome::failed(1, text),
                    Err(StepError::Temporary(text)) => return Outcome::failed(TEMPORARY, text),
                };
                let mut current = choices();
                state.owner_turned_on = terminal_on;
                let choice = current.entry(self.state_dir.clone()).or_default();
                if choice.generation != before {
                    state.owner_turned_on = false;
                    state.service_was_on = false;
                }
                if let Err(error) = takeover_state::save_if_absent(&self.state_dir, &state) {
                    return Outcome::failed(
                        1,
                        message!("linux.terminal.control.couldnotsavethaterror", "error" => error),
                    );
                }
                if state.owner_turned_on {
                    if let Err(error) = clear_saved_off(&self.paths) {
                        return Outcome::failed(
                            1,
                            message!("linux.terminal.control.couldnotsavethaterror", "error" => error),
                        );
                    }
                    choice.pending_off = false;
                }
                drop(current);
                (self.wake_takeover)();
                Outcome::ok(text!("linux.terminal.control.moving"))
            }
        }
    }

    fn save(&self, field: &str, value: bool) -> Result<(), Outcome> {
        set_guided_field(&self.paths, field, Value::Bool(value))
            .map(|_| ())
            .map_err(|error| {
                Outcome::failed(
                    1,
                    message!("linux.terminal.control.couldnotsavethaterror", "error" => error),
                )
            })
    }
}

impl Applier for DaemonApplier {
    fn apply(&self, command: &Command) -> Outcome {
        let result = match command {
            Command::TerminalOn | Command::TerminalOff => {
                let enabled = matches!(command, Command::TerminalOn);
                if enabled && (self.legacy)().found() {
                    return Outcome::failed(REFUSED, legacy_refusal());
                }
                write_terminal(
                    &self.paths,
                    &self.state_dir,
                    enabled,
                    Some(self.live.as_ref()),
                )
                .map(|_| {
                    if enabled {
                        text!("linux.terminal.control.ison")
                    } else {
                        text!("linux.terminal.control.isoff")
                    }
                })
                .map_err(|error| {
                    Outcome::failed(
                        1,
                        message!("linux.terminal.control.couldnotsavethaterror","error"=>error),
                    )
                })
            }
            Command::DesktopCaptureOn => self.save("desktop_capture", true).map(|()| {
                self.live.desktop_capture(true);
                text!("linux.terminal.control.screenison")
            }),
            Command::DesktopCaptureOff => self.save("desktop_capture", false).map(|()| {
                self.live.desktop_capture(false);
                text!("linux.terminal.control.screenisoff")
            }),
            Command::Pause { minutes } => {
                if self.live.pause(*minutes) {
                    Ok("paused.")
                } else {
                    Err(Outcome::failed(
                        TEMPORARY,
                        text!("linux.terminal.control.solstoneappdidnotanswer"),
                    ))
                }
            }
            Command::Resume => {
                if self.live.resume() {
                    Ok("resumed.")
                } else {
                    Err(Outcome::failed(
                        TEMPORARY,
                        text!("linux.terminal.control.solstoneappdidnotanswer"),
                    ))
                }
            }
            Command::AdoptTmux { terminal_on } => return self.adopt(*terminal_on),
        };
        match result {
            Ok(line) => Outcome::ok(line),
            Err(outcome) => outcome,
        }
    }
}

/// What holds the engine back. Once the old spool is recovered the move no longer
/// does; with an unreadable record, only a service that may still be running does.
/// `sources` is only asked for when the record leaves something to find: building
/// them asks the user manager for its environment.
pub fn engine_hold(
    state_dir: &std::path::Path,
    sources: impl FnOnce() -> LegacyRootSources,
) -> LegacyFindings {
    match takeover_state::load(state_dir) {
        Stored::Present(state) if state.phase >= Phase::Recovered && state.settings_applied => {
            LegacyFindings::default()
        }
        Stored::Unusable(_) => LegacyFindings {
            units: legacy_find::find(&sources()).units,
            ..LegacyFindings::default()
        },
        Stored::Present(_) | Stored::Absent => legacy_find::find(&sources()),
    }
}

/// The real legacy find, for the daemon.
pub fn production_legacy_probe(state_dir: PathBuf) -> LegacyProbe {
    Arc::new(move || {
        engine_hold(&state_dir, || {
            LegacyRootSources::current(&crate::cli::SystemRunner)
        })
    })
}

enum ManagerEnvCache {
    Uncached,
    Cached(std::collections::HashMap<String, String>),
    PeriodicFailed,
}

/// Fresh and periodic legacy probes for the terminal supervisor sharing a
/// cached user-manager environment.
///
/// The fresh probe (startup, before engine starts, interactive recheck) queries
/// `systemctl --user show-environment` and refreshes the cache on success or
/// arms one retry on error. The periodic 30 s probe reuses the cached manager
/// environment (or stops after one retry on persistent failure) while still
/// scanning every filesystem root on each tick. Both evaluate strictly inside
/// [`engine_hold`]'s lazy closure so settled takeovers spawn zero subprocesses.
pub fn production_supervisor_legacy_probes(state_dir: PathBuf) -> (LegacyProbe, LegacyProbe) {
    supervisor_legacy_probes_with_runner(state_dir, Arc::new(crate::cli::SystemRunner))
}

fn supervisor_legacy_probes_with_runner(
    state_dir: PathBuf,
    runner: Arc<dyn Runner + Send + Sync>,
) -> (LegacyProbe, LegacyProbe) {
    let cache = Arc::new(Mutex::new(ManagerEnvCache::Uncached));

    let fresh_cache = Arc::clone(&cache);
    let fresh_runner = Arc::clone(&runner);
    let fresh_state_dir = state_dir.clone();
    let fresh: LegacyProbe = Arc::new(move || {
        engine_hold(&fresh_state_dir, || {
            let manager = match crate::session_env::try_manager_environment(fresh_runner.as_ref()) {
                Ok(map) => {
                    *fresh_cache.lock().unwrap_or_else(|p| p.into_inner()) =
                        ManagerEnvCache::Cached(map.clone());
                    map
                }
                Err(_) => {
                    *fresh_cache.lock().unwrap_or_else(|p| p.into_inner()) =
                        ManagerEnvCache::Uncached;
                    std::collections::HashMap::new()
                }
            };
            LegacyRootSources::from_manager_environment(manager)
        })
    });

    let periodic: LegacyProbe = Arc::new(move || {
        engine_hold(&state_dir, || {
            let cached = {
                let guard = cache.lock().unwrap_or_else(|p| p.into_inner());
                match &*guard {
                    ManagerEnvCache::Cached(map) => Some(map.clone()),
                    ManagerEnvCache::PeriodicFailed => Some(std::collections::HashMap::new()),
                    ManagerEnvCache::Uncached => None,
                }
            };
            let manager = match cached {
                Some(map) => map,
                None => match crate::session_env::try_manager_environment(runner.as_ref()) {
                    Ok(map) => {
                        *cache.lock().unwrap_or_else(|p| p.into_inner()) =
                            ManagerEnvCache::Cached(map.clone());
                        map
                    }
                    Err(_) => {
                        *cache.lock().unwrap_or_else(|p| p.into_inner()) =
                            ManagerEnvCache::PeriodicFailed;
                        std::collections::HashMap::new()
                    }
                },
            };
            LegacyRootSources::from_manager_environment(manager)
        })
    });

    (fresh, periodic)
}

/// Whether turning terminal on from the window must first ask to move an old
/// install in.
pub fn window_move_needed() -> bool {
    let config = resolve_config_paths(&ConfigPaths::default());
    takeover_state::load(&config.state_dir()) == Stored::Absent
        && legacy_find::find(&LegacyRootSources::current(&crate::cli::SystemRunner)).found()
}

/// The window's agreement, through the same request a shell would send. Returns
/// the line to show when it could not be handed over.
pub fn window_request_move() -> Option<String> {
    let config = resolve_config_paths(&ConfigPaths::default());
    if !running(&config) {
        return Some(text!("linux.control.thesolstoneappisntrunningstart").to_owned());
    }
    match control_request::request(
        &config.state_dir(),
        &Command::AdoptTmux { terminal_on: true },
    ) {
        Ok(WaitResult::Answered(outcome)) if outcome.code == 0 => None,
        Ok(WaitResult::Answered(outcome)) => Some(outcome.line),
        Ok(WaitResult::TimedOut { .. }) => {
            Some(text!("linux.control.thesolstoneappdidnotanswerin").to_owned())
        }
        Err(error) => {
            Some(message!("linux.terminal.control.couldnotreachsolstoneapp", "error" => error))
        }
    }
}

/// The real read of an old install, for the daemon.
pub fn production_takeover_prepare() -> TakeoverPrepare {
    Arc::new(|| {
        let runner = crate::cli::SystemRunner;
        let sources = LegacyRootSources::current(&runner);
        takeover::prepare(&TakeoverHost::new(&runner, sources))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_env::Output;
    use std::collections::HashMap;
    use std::fs;
    use std::io;
    use std::path::Path;
    use std::sync::Mutex as StdMutex;
    use std::time::Duration;

    struct NoSystemctl;
    impl Runner for NoSystemctl {
        fn which(&self, _: &str) -> Option<String> {
            None
        }
        fn run(
            &self,
            _: &str,
            _: &[&str],
            _: Duration,
            _: &HashMap<String, String>,
        ) -> io::Result<Output> {
            Err(io::Error::other("no systemctl"))
        }
    }

    fn paths(root: &Path) -> ConfigPaths {
        ConfigPaths {
            base_dir: Some(root.join("data")),
            config_dir: Some(root.join("config")),
        }
    }

    fn sources(home: &Path, env: Vec<HashMap<String, String>>) -> LegacyRootSources {
        LegacyRootSources {
            environments: env,
            home: home.to_owned(),
        }
    }

    fn turn_on(root: &Path, sources: &LegacyRootSources) -> (i32, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let mut no_answer = || None;
        let mut consent = Consent {
            yes: false,
            tty: false,
            read_answer: &mut no_answer,
        };
        let code = set_terminal_with_sources(
            paths(root),
            true,
            &mut consent,
            sources,
            &NoSystemctl,
            &mut out,
            &mut err,
        );
        (code, String::from_utf8(err).unwrap())
    }

    fn snapshot_config(root: &Path) -> Option<Vec<u8>> {
        fs::read(root.join("config/config.json")).ok()
    }

    #[derive(Default)]
    struct RecordingApplier(StdMutex<Vec<Command>>);

    impl control_request::Applier for RecordingApplier {
        fn apply(&self, command: &Command) -> Outcome {
            self.0.lock().unwrap().push(command.clone());
            Outcome::ok("applied")
        }
    }

    /// A daemon on `root`'s capture root, answering requests.
    fn running_daemon(
        root: &Path,
    ) -> (
        CaptureRootLock,
        control_request::RequestServer,
        std::sync::Arc<RecordingApplier>,
    ) {
        let config = resolve_config_paths(&paths(root));
        fs::create_dir_all(&config.base_dir).unwrap();
        let lock = CaptureRootLock::try_acquire(&config.base_dir)
            .unwrap()
            .unwrap();
        let applier = std::sync::Arc::new(RecordingApplier::default());
        let server = control_request::RequestServer::spawn(
            &config.state_dir(),
            applier.clone(),
            Duration::from_millis(10),
        )
        .unwrap();
        (lock, server, applier)
    }

    #[test]
    fn a_shell_with_another_config_home_still_reaches_the_daemon() {
        let temp = tempfile::tempdir().unwrap();
        let (_lock, server, applier) = running_daemon(temp.path());
        let shell_config = temp.path().join("shell-config");
        let shell_paths = ConfigPaths {
            base_dir: Some(temp.path().join("data")),
            config_dir: Some(shell_config.clone()),
        };
        let mut out = Vec::new();
        let mut err = Vec::new();
        let mut no_answer = || None;
        let mut consent = Consent {
            yes: false,
            tty: false,
            read_answer: &mut no_answer,
        };
        let code = set_terminal_with_sources(
            shell_paths,
            true,
            &mut consent,
            &sources(&temp.path().join("home"), Vec::new()),
            &NoSystemctl,
            &mut out,
            &mut err,
        );
        server.stop();
        assert_eq!(code, 0, "{}", String::from_utf8_lossy(&err));
        assert_eq!(*applier.0.lock().unwrap(), [Command::TerminalOn]);
        assert!(!shell_config.join("config.json").exists());
    }

    #[test]
    fn pause_reaches_a_daemon_with_no_bus_name() {
        let temp = tempfile::tempdir().unwrap();
        let (_lock, server, applier) = running_daemon(temp.path());
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = control_without_bus(
            paths(temp.path()),
            Command::Pause { minutes: Some(5) },
            &mut out,
            &mut err,
        );
        server.stop();
        assert_eq!(code, 0, "{}", String::from_utf8_lossy(&err));
        assert_eq!(
            *applier.0.lock().unwrap(),
            [Command::Pause { minutes: Some(5) }]
        );
    }

    #[test]
    fn pause_with_no_daemon_says_so() {
        let temp = tempfile::tempdir().unwrap();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = control_without_bus(paths(temp.path()), Command::Resume, &mut out, &mut err);
        assert_eq!(code, 1);
        assert!(!err.is_empty());
    }

    #[test]
    fn turn_on_asks_first_for_each_sign_of_an_old_install_and_changes_nothing() {
        // The user unit alone.
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let unit = home.join(".config/systemd/user/solstone-tmux.service");
        fs::create_dir_all(unit.parent().unwrap()).unwrap();
        fs::write(&unit, "[Unit]\n").unwrap();
        let before = snapshot_config(temp.path());
        let (code, _) = turn_on(temp.path(), &sources(&home, Vec::new()));
        assert_eq!(code, NEEDS_CONSENT);
        assert_eq!(snapshot_config(temp.path()), before);
        fs::remove_file(&unit).unwrap();

        // Only a legacy credential.
        let credentials = home.join(".config/solstone-tmux/credentials.json");
        fs::create_dir_all(credentials.parent().unwrap()).unwrap();
        fs::write(&credentials, "{}").unwrap();
        assert_eq!(
            turn_on(temp.path(), &sources(&home, Vec::new())).0,
            NEEDS_CONSENT
        );
        fs::remove_file(&credentials).unwrap();

        // Captures under an XDG_DATA_HOME only the user manager knows.
        let data = temp.path().join("manager-data");
        fs::create_dir_all(data.join("solstone-tmux/captures/20261108")).unwrap();
        let manager = HashMap::from([(
            "XDG_DATA_HOME".to_owned(),
            data.to_string_lossy().into_owned(),
        )]);
        assert_eq!(
            turn_on(temp.path(), &sources(&home, vec![manager])).0,
            NEEDS_CONSENT
        );
        assert_eq!(snapshot_config(temp.path()), before);
    }

    #[test]
    fn with_no_daemon_the_switch_is_saved_for_the_next_start() {
        let temp = tempfile::tempdir().unwrap();
        let (code, err) = turn_on(temp.path(), &sources(temp.path(), Vec::new()));
        assert_eq!(code, 0, "{err}");
        assert!(load_config(paths(temp.path())).config.terminal);
    }

    #[test]
    fn a_cli_write_that_creates_the_config_keeps_the_marker_rule() {
        let temp = tempfile::tempdir().unwrap();
        let config = resolve_config_paths(&paths(temp.path()));
        fs::create_dir_all(&config.base_dir).unwrap();
        fs::write(config.desktop_capture_marker_path(), b"").unwrap();
        assert_eq!(turn_on(temp.path(), &sources(temp.path(), Vec::new())).0, 0);
        let loaded = load_config(paths(temp.path())).config;
        assert!(loaded.terminal);
        assert!(!loaded.desktop_capture);
        assert!(
            config.desktop_capture_marker_path().exists(),
            "only the daemon removes the marker"
        );
    }

    #[derive(Default)]
    struct Recording {
        calls: StdMutex<Vec<String>>,
    }
    impl crate::window_control::LiveSettings for Recording {
        fn terminal(&self, enabled: bool) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("terminal {enabled}"));
        }
        fn desktop_capture(&self, enabled: bool) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("desktop {enabled}"));
        }
        fn pause(&self, minutes: Option<u64>) -> bool {
            self.calls
                .lock()
                .unwrap()
                .push(format!("pause {minutes:?}"));
            true
        }
        fn resume(&self) -> bool {
            self.calls.lock().unwrap().push("resume".to_owned());
            true
        }
    }

    fn applier(root: &Path, live: Arc<Recording>, found: bool) -> DaemonApplier {
        DaemonApplier {
            paths: paths(root),
            live,
            legacy: Arc::new(move || {
                let mut findings = legacy_find::LegacyFindings::default();
                if found {
                    findings.credentials.push("/x/credentials.json".into());
                }
                findings
            }),
            state_dir: root.join("takeover-state"),
            prepare: Arc::new(|| Ok(TakeoverState::default())),
            wake_takeover: Arc::new(|| {}),
        }
    }

    #[test]
    fn applied_switches_are_saved_and_take_effect_live() {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("config")).unwrap();
        let live = Arc::new(Recording::default());
        let applier = applier(temp.path(), live.clone(), false);
        assert_eq!(applier.apply(&Command::TerminalOn).code, 0);
        assert_eq!(applier.apply(&Command::DesktopCaptureOff).code, 0);
        assert_eq!(applier.apply(&Command::Pause { minutes: Some(5) }).code, 0);
        assert_eq!(applier.apply(&Command::Resume).code, 0);
        let saved = load_config(paths(temp.path())).config;
        assert!(saved.terminal, "a restart keeps it on");
        assert!(!saved.desktop_capture);
        assert_eq!(
            *live.calls.lock().unwrap(),
            ["terminal true", "desktop false", "pause Some(5)", "resume"]
        );
    }

    fn adopt(root: &Path, sources: &LegacyRootSources, yes: bool) -> (i32, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let mut no_answer = || None;
        let mut consent = Consent {
            yes,
            tty: false,
            read_answer: &mut no_answer,
        };
        let code = adopt_tmux_with(
            paths(root),
            &mut consent,
            false,
            sources,
            &NoSystemctl,
            Duration::from_secs(5),
            &mut out,
            &mut err,
        );
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn old_install(home: &Path) -> PathBuf {
        let credentials = home.join(".config/solstone-tmux/credentials.json");
        fs::create_dir_all(credentials.parent().unwrap()).unwrap();
        fs::write(&credentials, "{}").unwrap();
        fs::create_dir_all(home.join(".local/share/solstone-tmux/captures")).unwrap();
        credentials
    }

    #[test]
    fn with_no_agreement_nothing_changes() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let credentials = old_install(&home);
        let (code, _, _) = adopt(temp.path(), &sources(&home, Vec::new()), false);
        assert_eq!(code, NEEDS_CONSENT);
        assert!(credentials.exists());
        let state_dir = resolve_config_paths(&paths(temp.path())).state_dir();
        assert_eq!(takeover_state::load(&state_dir), Stored::Absent);
    }

    #[test]
    fn nothing_to_move_is_success() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        assert_eq!(adopt(temp.path(), &sources(&home, Vec::new()), true).0, 0);
    }

    #[test]
    fn with_no_daemon_it_records_and_recovers_and_leaves_the_rest_for_the_daemon() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        old_install(&home);
        let (code, _, err) = adopt(temp.path(), &sources(&home, Vec::new()), true);
        assert_eq!(code, 0, "{err}");
        let state_dir = resolve_config_paths(&paths(temp.path())).state_dir();
        let Stored::Present(state) = takeover_state::load(&state_dir) else {
            panic!("no record");
        };
        assert_eq!(state.phase, Phase::Recovered);
        assert!(!state.settings_applied);
        assert!(!state.terminal_settled);
        assert!(!load_config(paths(temp.path())).config.terminal);
    }

    #[test]
    fn a_running_daemon_is_handed_the_move() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        old_install(&home);
        let config = resolve_config_paths(&paths(temp.path()));
        fs::create_dir_all(&config.base_dir).unwrap();
        let _lock = CaptureRootLock::try_acquire(&config.base_dir)
            .unwrap()
            .unwrap();
        let state_dir = config.state_dir();
        struct Finishing(PathBuf);
        impl control_request::Applier for Finishing {
            fn apply(&self, command: &Command) -> Outcome {
                assert!(matches!(command, Command::AdoptTmux { .. }));
                let state = TakeoverState {
                    phase: Phase::Recovered,
                    settings_applied: true,
                    terminal_settled: true,
                    ..TakeoverState::default()
                };
                takeover_state::save(&self.0, &state).unwrap();
                Outcome::ok("moving")
            }
        }
        let server = control_request::RequestServer::spawn(
            &state_dir,
            Arc::new(Finishing(state_dir.clone())),
            Duration::from_millis(10),
        )
        .unwrap();
        let (code, _, err) = adopt(temp.path(), &sources(&home, Vec::new()), true);
        server.stop();
        assert_eq!(code, 0, "{err}");
    }

    #[test]
    fn the_daemon_records_consent_and_answers_at_once() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let woken = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut applier = applier(temp.path(), live, true);
        let flag = woken.clone();
        applier.wake_takeover = Arc::new(move || {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        assert_eq!(
            applier
                .apply(&Command::AdoptTmux { terminal_on: true })
                .code,
            0
        );
        assert!(woken.load(std::sync::atomic::Ordering::SeqCst));
        assert!(matches!(
            takeover_state::load(&applier.state_dir),
            Stored::Present(_)
        ));
    }

    #[test]
    fn an_unreadable_record_holds_the_engine_only_while_the_service_exists() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        old_install(&home);
        let state_dir = temp.path().join("state");
        fs::create_dir_all(&state_dir).unwrap();
        fs::write(takeover_state::state_path(&state_dir), b"{").unwrap();
        let sources = sources(&home, Vec::new());
        assert!(!engine_hold(&state_dir, || sources.clone()).found());
        let unit = home.join(".config/systemd/user/solstone-tmux.service");
        fs::create_dir_all(unit.parent().unwrap()).unwrap();
        fs::write(&unit, "[Unit]\n").unwrap();
        assert!(engine_hold(&state_dir, || sources.clone()).found());
    }

    #[test]
    fn once_recovered_the_old_install_no_longer_holds_the_engine() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        old_install(&home);
        let state_dir = temp.path().join("state");
        fs::create_dir_all(&state_dir).unwrap();
        let sources = sources(&home, Vec::new());
        assert!(engine_hold(&state_dir, || sources.clone()).found());
        let mut state = TakeoverState {
            phase: Phase::Recovered,
            ..TakeoverState::default()
        };
        takeover_state::save(&state_dir, &state).unwrap();
        assert!(
            engine_hold(&state_dir, || sources.clone()).found(),
            "the engine waits for the carried settings"
        );
        state.settings_applied = true;
        takeover_state::save(&state_dir, &state).unwrap();
        // Finished, it no longer asks the user manager for anything.
        assert!(!engine_hold(&state_dir, || unreachable!("sources built")).found());
    }

    #[test]
    fn off_while_preparing_the_first_move_cancels_both_start_flags() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let mut a = applier(temp.path(), live, true);
        let paths = a.paths.clone();
        let dir = a.state_dir.clone();
        a.prepare = Arc::new(move || {
            write_terminal(&paths, &dir, false, None).unwrap();
            Ok(TakeoverState {
                service_was_on: true,
                ..Default::default()
            })
        });
        assert_eq!(a.adopt(true).code, 0);
        let Stored::Present(state) = takeover_state::load(&a.state_dir) else {
            panic!()
        };
        assert!(!state.service_was_on && !state.owner_turned_on);
    }

    #[test]
    fn offline_explicit_on_alone_replaces_a_failed_off() {
        for on in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let paths = paths(temp.path());
            let dir = resolve_config_paths(&paths).state_dir();
            crate::config::save_pending_terminal_off(&paths).unwrap();
            takeover_state::save(
                &dir,
                &TakeoverState {
                    phase: Phase::Stopped,
                    service_was_on: true,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(
                adopt_with_no_daemon(
                    &paths,
                    on,
                    &LegacyRootSources::default(),
                    &NoSystemctl,
                    &mut Vec::new(),
                    &mut Vec::new()
                ),
                0
            );
            TERMINAL_CHOICE.lock().unwrap().remove(&dir);
            assert_eq!(crate::config::terminal_off_pending(&paths).unwrap(), !on);
            assert_eq!(
                takeover_state::load(&dir)
                    .present()
                    .unwrap()
                    .owner_turned_on,
                on
            );
            assert!(!load_config(paths).config.terminal);
        }
    }

    #[test]
    fn turning_terminal_off_during_a_move_keeps_it_off() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let applier = applier(temp.path(), live, false);
        let state = TakeoverState {
            service_was_on: true,
            owner_turned_on: true,
            ..TakeoverState::default()
        };
        takeover_state::save(&applier.state_dir, &state).unwrap();
        assert_eq!(applier.apply(&Command::TerminalOff).code, 0);
        let Stored::Present(after) = takeover_state::load(&applier.state_dir) else {
            panic!("no record");
        };
        assert!(!after.service_was_on && !after.owner_turned_on);
    }

    #[test]
    fn the_daemon_refuses_terminal_on_beside_an_old_install() {
        let temp = tempfile::tempdir().unwrap();
        let live = Arc::new(Recording::default());
        let applier = applier(temp.path(), live.clone(), true);
        assert_eq!(applier.apply(&Command::TerminalOn).code, REFUSED);
        assert!(live.calls.lock().unwrap().is_empty());
        assert!(!load_config(paths(temp.path())).config.terminal);
    }

    #[test]
    fn a_retained_incomplete_is_reported_as_held_while_the_engine_runs() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let stream = config.captures_dir().join("20261108/_tmux");
        fs::create_dir_all(stream.join("101500.incomplete")).unwrap();
        let lines = status_lines(&config, true).join("\n");
        assert!(lines.contains("1 segment held"), "{lines}");
        assert!(!lines.contains("waiting for terminal"), "{lines}");
    }

    /// What every status command prints for `state`, which printing leaves as it was.
    fn lines_for(state: &TakeoverState) -> Vec<String> {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        takeover_state::save(&config.state_dir(), state).unwrap();
        let lines = status_lines(&config, true);
        assert_eq!(status_lines_for_status(&config, true), lines);
        assert_eq!(
            takeover_state::load(&config.state_dir()).present(),
            Some(state)
        );
        lines
    }

    #[test]
    fn every_stored_reason_is_said_in_its_own_words() {
        let line = |code: &str| {
            lines_for(&TakeoverState {
                phase: Phase::Done,
                continuity: Some(Continuity::NewStream {
                    reason: code.to_owned(),
                    needs_attention: false,
                }),
                ..TakeoverState::default()
            })
            .remove(1)
        };
        let reasons = [
            (
                "paired_device_not_found",
                text!("linux.terminal.reason.paireddevicenotfound"),
            ),
            (
                "migration_target_conflict",
                text!("linux.terminal.reason.targetconflict"),
            ),
            (
                "migration_protocol_unsupported",
                text!("linux.terminal.reason.protocolunsupported"),
            ),
            (
                "migration_forbidden",
                text!("linux.terminal.reason.forbidden"),
            ),
            (
                "migration_request_invalid",
                text!("linux.terminal.reason.requestinvalid"),
            ),
            (
                "migration_replay_forbidden",
                text!("linux.terminal.reason.replayforbidden"),
            ),
            (
                "migration_self_replacement",
                text!("linux.terminal.reason.selfreplacement"),
            ),
            (
                "migration_operation_conflict",
                text!("linux.terminal.reason.operationconflict"),
            ),
            (
                "journal_too_old",
                text!("linux.terminal.reason.journaltooold"),
            ),
            (
                "no_old_pairing",
                text!("linux.terminal.reason.nooldpairing"),
            ),
            (
                "two_old_pairings",
                text!("linux.terminal.reason.twooldpairings"),
            ),
            (
                "different_journal",
                text!("linux.terminal.reason.differentjournal"),
            ),
        ];
        for (code, words) in reasons {
            assert_eq!(
                line(code),
                message!("linux.terminal.control.newterminalhistoryfromhere", "reason" => words),
                "{code}"
            );
        }
        let words: std::collections::HashSet<_> = reasons.iter().map(|(_, words)| words).collect();
        assert_eq!(words.len(), reasons.len());
        assert_eq!(
            line("a_later_reason"),
            text!("linux.terminal.control.newterminalhistory")
        );
    }

    #[test]
    fn a_stored_answer_is_said_in_words() {
        for (stored, words) in [
            (
                "journal unreachable",
                Cow::Borrowed(text!("linux.terminal.reason.journalunreachable")),
            ),
            (
                "status 503",
                Cow::Owned(message!(
                    "linux.terminal.reason.httpstatuscode",
                    "code" => "503"
                )),
            ),
            (
                "a_later_answer",
                Cow::Owned(message!(
                    "linux.terminal.reason.unknowncode",
                    "code" => "a_later_answer"
                )),
            ),
            (
                "solstone for tmux is still running.",
                Cow::Borrowed(text!("linux.terminal.takeover.stillrunning")),
            ),
            (
                "solstone for tmux would not stop.",
                Cow::Borrowed(text!("linux.terminal.takeover.wouldnotstop")),
            ),
            (
                "solstone for tmux is still stopping.",
                Cow::Borrowed(text!("linux.terminal.takeover.stillstopping")),
            ),
        ] {
            // Some read the same in English, so check it isn't the stored text itself.
            assert!(
                !std::ptr::eq(waiting_for(stored).as_ref(), stored),
                "{stored}"
            );
            let lines = lines_for(&TakeoverState {
                last_answer: Some(stored.to_owned()),
                ..TakeoverState::default()
            });
            assert!(
                lines.contains(
                    &message!("linux.terminal.control.waitinganswer", "answer" => words.as_ref())
                ),
                "{lines:?}"
            );
        }
        assert_eq!(
            waiting_for_with_retry("a_later_answer", true).as_ref(),
            text!("linux.terminal.reason.other")
        );
        // These were put in the owner's language before they were stored.
        for sentence in [
            message!("linux.terminal.takeoverrunner.couldnotturnterminalerror", "error" => "denied"),
            "无法开启终端".to_owned(),
        ] {
            assert_eq!(waiting_for(&sentence).as_ref(), sentence);
        }
    }

    #[test]
    fn a_folder_that_could_not_be_used_reports_the_error_and_record() {
        let root = PathBuf::from("/home/ana/.local/share/solstone-tmux");
        let problem =
            solstone_terminal::legacy::LegacyError::UnreadableRoot(root.clone()).to_string();
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let state = TakeoverState {
            phase: Phase::Recovered,
            roots: [(
                root.clone(),
                takeover_state::RootRecord {
                    problem: Some(problem.clone()),
                    ..takeover_state::RootRecord::default()
                },
            )]
            .into(),
            ..TakeoverState::default()
        };
        takeover_state::save(&config.state_dir(), &state).unwrap();
        let lines = status_lines(&config, true);
        let record_path = takeover_state::state_path(&config.state_dir());
        assert_eq!(
            lines[1..3],
            [
                message!(
                    "linux.terminal.control.movingsolstonetmuxphase",
                    "phase" => text!("linux.terminal.control.finishing")
                ),
                message!(
                    "linux.terminal.control.couldntusefoldererror",
                    "folder" => root.display(),
                    "error" => crate::copy::bound_error_text(&problem, 200),
                    "record" => record_path.display()
                ),
            ]
        );
    }

    struct ManagerEnvRunner {
        xdg_config_home: PathBuf,
        calls: std::sync::atomic::AtomicUsize,
    }

    impl ManagerEnvRunner {
        fn new(xdg_config_home: PathBuf) -> Self {
            Self {
                xdg_config_home,
                calls: std::sync::atomic::AtomicUsize::new(0),
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    impl Runner for ManagerEnvRunner {
        fn which(&self, program: &str) -> Option<String> {
            (program == "systemctl").then(|| "/usr/bin/systemctl".into())
        }

        fn run(
            &self,
            _: &str,
            args: &[&str],
            _: Duration,
            _: &HashMap<String, String>,
        ) -> io::Result<Output> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if args == ["--user", "show-environment"] {
                return Ok(Output {
                    success: true,
                    stdout: format!("XDG_CONFIG_HOME={}\n", self.xdg_config_home.display()),
                });
            }
            Err(io::Error::other("unexpected systemctl invocation"))
        }
    }

    #[test]
    fn window_saves_in_the_manager_directory_and_cannot_bypass_live_control() {
        use crate::config::OwnerSwitch;
        let t = tempfile::tempdir().unwrap();
        let runner = ManagerEnvRunner::new(t.path().join("manager"));
        let mut p = paths(t.path());
        p.config_dir = None;
        let config = resolve_config_paths(&p);
        let path = runner.xdg_config_home.join("solstone-linux/config.json");
        assert!(
            save_offline_switch(&p, &runner, OwnerSwitch::Audio, true)
                .unwrap()
                .is_some()
        );
        let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["audio_capture"], true);
        assert_eq!(saved["screen_capture"], false);
        assert!(save_offline_switch(&p, &NoSystemctl, OwnerSwitch::Audio, false).is_err());
        let guard = own_switches(&config).unwrap();
        assert_eq!(
            wait_for_switches(&config, Duration::ZERO)
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
        assert!(
            save_offline_switch(&p, &runner, OwnerSwitch::Audio, false)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap(),
            saved
        );
        drop(guard);
        fs::write(&path, b"{").unwrap();
        assert!(save_offline_switch(&p, &runner, OwnerSwitch::Audio, false).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{");
    }

    #[test]
    fn shared_config_and_capture_directory_allows_offline_and_live_off() {
        use crate::config::OwnerSwitch;
        let t = tempfile::tempdir().unwrap();
        let mut p = paths(t.path());
        p.config_dir = p.base_dir.clone();
        crate::config::set_owner_switch(&p, OwnerSwitch::Screen, true).unwrap();
        assert!(
            save_offline_switch(&p, &NoSystemctl, OwnerSwitch::Screen, false)
                .unwrap()
                .is_some()
        );
        assert!(!load_config(p.clone()).config.desktop_capture);
        let (_root, config, ..) = crate::cli::prepare_run_config(p.clone()).unwrap();
        let _switches = own_switches(&config).unwrap();
        crate::config::set_owner_switch(&p, OwnerSwitch::Audio, true).unwrap();
        crate::config::set_owner_switch(&p, OwnerSwitch::Audio, false).unwrap();
        assert!(!load_config(p).config.audio_capture);
    }

    #[test]
    fn window_waits_for_a_foreground_run_using_another_settings_directory() {
        use crate::config::OwnerSwitch;
        let t = tempfile::tempdir().unwrap();
        let foreground = paths(t.path());
        let manager = ManagerEnvRunner::new(t.path().join("manager"));
        let mut window = foreground.clone();
        window.config_dir = None;
        let target = daemon_paths(&window, &manager).unwrap();
        for paths in [&target, &foreground] {
            crate::config::set_owner_switch(paths, OwnerSwitch::Screen, true).unwrap();
        }
        let (run, ..) = crate::cli::prepare_run_config(foreground.clone()).unwrap();
        assert!(
            save_offline_switch(&window, &manager, OwnerSwitch::Screen, false)
                .unwrap()
                .is_none()
        );
        for paths in [&target, &foreground] {
            assert!(load_config(paths.clone()).config.desktop_capture);
        }
        drop(run);
        let (_run, ..) = crate::cli::prepare_run_config(target.clone()).unwrap();
        assert!(
            save_offline_switch(&window, &manager, OwnerSwitch::Screen, false)
                .unwrap()
                .is_some()
        );
        assert!(!load_config(target).config.desktop_capture);
    }

    #[test]
    fn window_off_revokes_a_move_and_retains_an_unwritable_moves_veto() {
        use crate::config::OwnerSwitch;
        let t = tempfile::tempdir().unwrap();
        let p = paths(t.path());
        let dir = resolve_config_paths(&p).state_dir();
        takeover_state::save(
            &dir,
            &TakeoverState {
                service_was_on: true,
                owner_turned_on: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            save_offline_switch(&p, &NoSystemctl, OwnerSwitch::Terminal, false)
                .unwrap()
                .is_some()
        );
        let Stored::Present(state) = takeover_state::load(&dir) else {
            panic!()
        };
        assert!(!state.service_was_on && !state.owner_turned_on);
        fs::write(takeover_state::state_path(&dir), b"{").unwrap();
        assert!(save_offline_switch(&p, &NoSystemctl, OwnerSwitch::Terminal, false).is_err());
        assert!(crate::config::terminal_off_pending(&p).unwrap());
        assert!(
            save_offline_switch(&p, &NoSystemctl, OwnerSwitch::Screen, true)
                .unwrap()
                .is_some()
        );
        assert!(crate::config::terminal_off_pending(&p).unwrap());
        assert!(
            save_offline_switch(&p, &NoSystemctl, OwnerSwitch::Terminal, true)
                .unwrap()
                .is_some()
        );
        assert!(!crate::config::terminal_off_pending(&p).unwrap());
    }

    fn write_terminal_config(config_dir: &Path, terminal: bool) {
        fs::create_dir_all(config_dir).unwrap();
        fs::write(
            config_dir.join("config.json"),
            format!("{{\"terminal\":{terminal}}}"),
        )
        .unwrap();
    }

    #[test]
    fn config_for_status_preserves_explicit_paths_and_reads_disk() {
        for (disk_terminal, in_memory_terminal, manager_terminal) in
            [(true, false, false), (false, true, true)]
        {
            let temp = tempfile::tempdir().unwrap();
            let explicit = paths(temp.path());
            let explicit_base = temp.path().join("data");
            let explicit_config = temp.path().join("config");
            let manager_xdg = temp.path().join("manager-xdg");
            write_terminal_config(&explicit_config, disk_terminal);
            write_terminal_config(&manager_xdg.join("solstone-linux"), manager_terminal);

            // Seed in-memory terminal opposite to disk so returning config.clone() fails.
            let mut config = resolve_config_paths(&explicit);
            config.terminal = in_memory_terminal;
            let runner = ManagerEnvRunner::new(manager_xdg);

            let resolved = config_for_status(&explicit, &config, &runner);
            assert_eq!(resolved.base_dir, explicit_base);
            assert_eq!(resolved.config_dir, explicit_config);
            assert_eq!(resolved.terminal, disk_terminal);
            assert_eq!(runner.calls(), 0);
        }
    }

    #[test]
    fn config_for_status_uses_manager_config_dir_while_keeping_explicit_base_dir() {
        let temp = tempfile::tempdir().unwrap();
        let explicit_base = temp.path().join("data");
        let manager_xdg = temp.path().join("manager-xdg");
        let manager_config = manager_xdg.join("solstone-linux");
        write_terminal_config(&manager_config, true);

        let partial = ConfigPaths {
            base_dir: Some(explicit_base.clone()),
            config_dir: None,
        };
        let mut config = resolve_config_paths(&partial);
        config.terminal = false;
        let runner = ManagerEnvRunner::new(manager_xdg);

        let resolved = config_for_status(&partial, &config, &runner);
        assert_eq!(resolved.base_dir, explicit_base);
        assert_eq!(resolved.config_dir, manager_config);
        assert!(resolved.terminal);
        assert_eq!(runner.calls(), 1);
    }

    #[test]
    fn config_for_status_returns_running_config_without_consulting_runner() {
        let temp = tempfile::tempdir().unwrap();
        let explicit_base = temp.path().join("data");
        fs::create_dir_all(&explicit_base).unwrap();
        let _lock = CaptureRootLock::try_acquire(&explicit_base)
            .unwrap()
            .unwrap();

        let manager_xdg = temp.path().join("manager-xdg");
        write_terminal_config(&manager_xdg.join("solstone-linux"), false);

        let partial = ConfigPaths {
            base_dir: Some(explicit_base.clone()),
            config_dir: None,
        };
        let mut config = resolve_config_paths(&partial);
        config.terminal = true;
        config.stream = "running-in-memory".into();
        let expected_config_dir = config.config_dir.clone();
        let runner = ManagerEnvRunner::new(manager_xdg);

        let resolved = config_for_status(&partial, &config, &runner);
        assert_eq!(resolved.base_dir, explicit_base);
        assert_eq!(resolved.config_dir, expected_config_dir);
        assert!(resolved.terminal);
        assert_eq!(resolved.stream, "running-in-memory");
        assert_eq!(runner.calls(), 0);
    }

    #[test]
    fn status_lines_for_status_omits_held_and_legacy_held_while_doctor_keeps_them() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let cred = spl_transport::credential::Credential {
            instance_id: "inst-42".to_string(),
            ca_fp_prefix: vec![0xaa, 0xbb],
            endpoints: vec![],
            local_endpoints: None,
            client_cert_pem: "cert-terminal-test".to_string(),
            client_key_pem: String::new(),
            ca_chain_pem: vec![],
            home_label: "home".into(),
            home_attestation: None,
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };
        fs::create_dir_all(&config.config_dir).unwrap();
        crate::private_link::persist_credential(&config.config_dir, &cred).unwrap();
        let identity_key = crate::private_link::journal_identity_key(&cred);
        let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);

        let stream = config.captures_dir().join("20261108/_tmux");
        let refused = stream.join("102000_300");
        fs::create_dir_all(&refused).unwrap();
        fs::write(refused.join("tmux.jsonl"), b"{}\n").unwrap();
        fs::write(
            refused.join(".ingest_retry.json"),
            serde_json::json!({
                "identity_key": identity_key,
                "pairing_id": pairing_id,
                "status_code": 413,
                "refused": true,
            })
            .to_string(),
        )
        .unwrap();

        let doctor = status_lines(&config, true).join("\n");
        assert!(
            doctor.contains("held"),
            "doctor keeps held reporting for pairing-matched refused segment: {doctor}"
        );

        let status = status_lines_for_status(&config, true).join("\n");
        assert!(
            !status.contains("held"),
            "status must omit terminal counts.held and refused segments: {status}"
        );
        assert!(
            !status.contains("waiting"),
            "pairing-matched refused terminal segment must not count as waiting in status: {status}"
        );

        // Also verify .incomplete stays out of status while doctor reports it as held.
        fs::create_dir_all(stream.join("101500.incomplete")).unwrap();
        let status_with_incomplete = status_lines_for_status(&config, true).join("\n");
        assert!(
            !status_with_incomplete.contains("held") && !status_with_incomplete.contains("waiting"),
            "incomplete + refused terminal segments must stay out of status: {status_with_incomplete}"
        );

        // Legacy takeover_lines record.held is omitted in status and retained in doctor.
        let legacy_root = temp.path().join("legacy-root");
        fs::create_dir_all(&legacy_root).unwrap();
        let mut roots = std::collections::BTreeMap::new();
        roots.insert(
            legacy_root,
            takeover_state::RootRecord {
                recovered: true,
                problem: None,
                held: 2,
                problem_paths: Vec::new(),
                waiting: 0,
            },
        );
        let state = TakeoverState {
            phase: Phase::Recovered,
            roots,
            ..TakeoverState::default()
        };
        takeover_state::save(&config.state_dir(), &state).unwrap();
        let doctor_legacy = status_lines(&config, true).join("\n");
        assert!(
            doctor_legacy.contains("2") && doctor_legacy.contains("held"),
            "doctor keeps legacy record.held: {doctor_legacy}"
        );
        let status_legacy = status_lines_for_status(&config, true).join("\n");
        assert!(
            !status_legacy.contains("held"),
            "status must omit legacy takeover record.held: {status_legacy}"
        );
    }

    #[test]
    fn supervisor_legacy_probes_cache_manager_env_cap_err_retries_and_stay_lazy_on_done() {
        use std::collections::VecDeque;
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct ScriptedRunner {
            calls: AtomicUsize,
            outcomes: StdMutex<VecDeque<io::Result<Output>>>,
        }

        impl ScriptedRunner {
            fn new(outcomes: Vec<io::Result<Output>>) -> Arc<Self> {
                Arc::new(Self {
                    calls: AtomicUsize::new(0),
                    outcomes: StdMutex::new(outcomes.into()),
                })
            }

            fn calls(&self) -> usize {
                self.calls.load(Ordering::Acquire)
            }
        }

        impl Runner for ScriptedRunner {
            fn which(&self, program: &str) -> Option<String> {
                (program == "systemctl").then(|| "/usr/bin/systemctl".to_owned())
            }

            fn run(
                &self,
                _: &str,
                _: &[&str],
                _: Duration,
                _: &HashMap<String, String>,
            ) -> io::Result<Output> {
                self.calls.fetch_add(1, Ordering::AcqRel);
                self.outcomes
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or_else(|| Err(io::Error::other("no scripted outcome")))
            }
        }

        // (a) Fresh caches manager env; periodic detects new files under that root with 0 extra
        // spawns; a subsequent Fresh updates the cached root for the next periodic scan.
        let temp = tempfile::tempdir().unwrap();
        let state_dir = temp.path().join("state");
        let mgr_cfg_1 = temp.path().join("mgr-config-1");
        let mgr_cfg_2 = temp.path().join("mgr-config-2");
        fs::create_dir_all(&state_dir).unwrap();
        fs::create_dir_all(&mgr_cfg_1).unwrap();
        fs::create_dir_all(&mgr_cfg_2).unwrap();

        let runner = ScriptedRunner::new(vec![
            Ok(Output {
                success: true,
                stdout: format!("XDG_CONFIG_HOME={}\n", mgr_cfg_1.display()),
            }),
            Ok(Output {
                success: true,
                stdout: format!("XDG_CONFIG_HOME={}\n", mgr_cfg_2.display()),
            }),
        ]);
        let (fresh, periodic) =
            supervisor_legacy_probes_with_runner(state_dir.clone(), runner.clone());

        let cred_1 = mgr_cfg_1.join("solstone-tmux/credentials.json");
        let cred_2 = mgr_cfg_2.join("solstone-tmux/credentials.json");

        assert!(!fresh().credentials.contains(&cred_1));
        assert_eq!(runner.calls(), 1);

        fs::create_dir_all(cred_1.parent().unwrap()).unwrap();
        fs::write(&cred_1, b"{}").unwrap();
        let findings = periodic();
        assert!(
            findings.credentials.contains(&cred_1),
            "periodic must scan files under cached manager root"
        );
        assert_eq!(runner.calls(), 1, "periodic must reuse cached manager env");

        fs::remove_file(&cred_1).unwrap();
        assert!(!fresh().credentials.contains(&cred_1));
        assert_eq!(runner.calls(), 2, "fresh must refresh manager env");

        fs::create_dir_all(cred_2.parent().unwrap()).unwrap();
        fs::write(&cred_2, b"{}").unwrap();
        let findings_2 = periodic();
        assert!(findings_2.credentials.contains(&cred_2));
        assert_eq!(
            runner.calls(),
            2,
            "periodic must use refreshed manager root"
        );

        // (b) Ok(empty map) caches cleanly without retrying on periodic.
        let empty_state = temp.path().join("state-empty");
        fs::create_dir_all(&empty_state).unwrap();
        let empty_runner = ScriptedRunner::new(vec![Ok(Output {
            success: true,
            stdout: String::new(),
        })]);
        let (empty_fresh, empty_periodic) =
            supervisor_legacy_probes_with_runner(empty_state, empty_runner.clone());
        let _ = empty_fresh();
        assert_eq!(empty_runner.calls(), 1);
        let _ = empty_periodic();
        let _ = empty_periodic();
        assert_eq!(
            empty_runner.calls(),
            1,
            "empty successful manager env must stay cached on periodic ticks"
        );

        // (c) Persistent Err caps periodic retries to 1 until next Fresh.
        let err_state = temp.path().join("state-err");
        fs::create_dir_all(&err_state).unwrap();
        let err_runner = ScriptedRunner::new(vec![
            Err(io::Error::other("bus unavailable 1")),
            Err(io::Error::other("bus unavailable 2")),
            Ok(Output {
                success: true,
                stdout: format!("XDG_CONFIG_HOME={}\n", mgr_cfg_2.display()),
            }),
        ]);
        let (err_fresh, err_periodic) =
            supervisor_legacy_probes_with_runner(err_state, err_runner.clone());
        let _ = err_fresh();
        assert_eq!(err_runner.calls(), 1);
        let _ = err_periodic();
        assert_eq!(
            err_runner.calls(),
            2,
            "first periodic after Fresh Err retries once"
        );
        let _ = err_periodic();
        let _ = err_periodic();
        assert_eq!(
            err_runner.calls(),
            2,
            "subsequent periodic ticks must not retry after PeriodicFailed"
        );
        let recovered = err_fresh();
        assert_eq!(
            err_runner.calls(),
            3,
            "next Fresh must re-query and recover"
        );
        assert!(recovered.credentials.contains(&cred_2));

        // (d) Settled takeover (Phase::Done + settings_applied) keeps both probes at 0 spawns.
        let done_state = temp.path().join("state-done");
        fs::create_dir_all(&done_state).unwrap();
        takeover_state::save(
            &done_state,
            &TakeoverState {
                phase: Phase::Done,
                settings_applied: true,
                ..TakeoverState::default()
            },
        )
        .unwrap();
        let done_runner = ScriptedRunner::new(vec![]);
        let (done_fresh, done_periodic) =
            supervisor_legacy_probes_with_runner(done_state, done_runner.clone());
        assert!(!done_fresh().found());
        assert!(!done_periodic().found());
        assert_eq!(
            done_runner.calls(),
            0,
            "settled takeover must not invoke systemctl on fresh or periodic probes"
        );
    }
}
