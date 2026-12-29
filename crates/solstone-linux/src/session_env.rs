// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::{collections::HashMap, io, time::Duration};

pub const EXIT_TEMPFAIL: i32 = 75;
const SESSION_TIMEOUT: Duration = Duration::from_secs(5);
const NEEDED: [&str; 3] = ["DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"];

#[derive(Clone, Debug)]
pub struct Output {
    pub success: bool,
    pub stdout: String,
}

pub trait Runner {
    fn which(&self, program: &str) -> Option<String>;
    fn run(
        &self,
        program: &str,
        args: &[&str],
        timeout: Duration,
        environment: &HashMap<String, String>,
    ) -> io::Result<Output>;
}

fn missing(environment: &HashMap<String, String>, name: &str) -> bool {
    environment.get(name).is_none_or(String::is_empty)
}

pub fn recover_session_env(
    environment: &mut HashMap<String, String>,
    uid: u32,
    runner: &dyn Runner,
) {
    let missing_names: Vec<_> = NEEDED
        .into_iter()
        .filter(|name| missing(environment, name))
        .collect();
    if missing_names.is_empty() {
        return;
    }

    if missing(environment, "XDG_RUNTIME_DIR") {
        environment.insert("XDG_RUNTIME_DIR".into(), format!("/run/user/{uid}"));
    }
    let Some(systemctl) = runner.which("systemctl") else {
        return;
    };
    let Ok(output) = runner.run(
        &systemctl,
        &["--user", "show-environment"],
        SESSION_TIMEOUT,
        environment,
    ) else {
        return;
    };
    if !output.success {
        return;
    }

    for line in output.stdout.lines() {
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        if missing_names.contains(&key) && !value.is_empty() {
            environment.insert(key.into(), value.into());
        }
    }
}

/// The user manager's environment, as `systemctl --user show-environment`
/// reports it. Empty when the manager cannot be asked.
pub fn manager_environment(runner: &dyn Runner) -> HashMap<String, String> {
    try_manager_environment(runner).unwrap_or_default()
}

pub(crate) fn try_manager_environment(runner: &dyn Runner) -> io::Result<HashMap<String, String>> {
    let systemctl = runner.which("systemctl").ok_or(io::ErrorKind::NotFound)?;
    let output = runner.run(
        &systemctl,
        &["--user", "show-environment"],
        SESSION_TIMEOUT,
        &HashMap::new(),
    )?;
    if !output.success {
        return Err(io::Error::other("systemctl --user show-environment failed"));
    }
    Ok(parse_environment(&output.stdout))
}

/// `KEY=VALUE` lines; a line without `=` is skipped.
pub fn parse_environment(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| !key.is_empty())
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

pub fn check_session_ready(
    environment: &HashMap<String, String>,
    runner: &dyn Runner,
) -> Option<&'static str> {
    check_session_ready_following(environment, runner, true)
}

/// `require_display` is false when logind answers: the app then finds the desktop
/// session itself and waits for one, so a missing display is not a reason to exit.
pub fn check_session_ready_following(
    environment: &HashMap<String, String>,
    runner: &dyn Runner,
    require_display: bool,
) -> Option<&'static str> {
    if require_display && missing(environment, "DISPLAY") && missing(environment, "WAYLAND_DISPLAY")
    {
        return Some("no display server (DISPLAY/WAYLAND_DISPLAY not set)");
    }
    if missing(environment, "DBUS_SESSION_BUS_ADDRESS") {
        return Some("no DBus session bus (DBUS_SESSION_BUS_ADDRESS not set)");
    }
    if let Some(pactl) = runner.which("pactl")
        && !runner
            .run(&pactl, &["info"], SESSION_TIMEOUT, environment)
            .is_ok_and(|output| output.success)
    {
        return Some("audio server not responding (pactl info failed)");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        collections::VecDeque,
    };

    struct FakeRunner {
        found: Option<String>,
        results: RefCell<VecDeque<io::Result<Output>>>,
        calls: Cell<usize>,
        programs: RefCell<Vec<String>>,
        environments: RefCell<Vec<HashMap<String, String>>>,
    }

    impl FakeRunner {
        fn new(found: Option<&str>, results: Vec<io::Result<Output>>) -> Self {
            Self {
                found: found.map(str::to_owned),
                results: RefCell::new(results.into()),
                calls: Cell::new(0),
                programs: RefCell::new(Vec::new()),
                environments: RefCell::new(Vec::new()),
            }
        }
        fn success(stdout: &str) -> Self {
            Self::new(
                Some("/usr/bin/systemctl"),
                vec![Ok(Output {
                    success: true,
                    stdout: stdout.into(),
                })],
            )
        }
    }

    impl Runner for FakeRunner {
        fn which(&self, _: &str) -> Option<String> {
            self.found.clone()
        }
        fn run(
            &self,
            program: &str,
            _: &[&str],
            _: Duration,
            environment: &HashMap<String, String>,
        ) -> io::Result<Output> {
            self.calls.set(self.calls.get() + 1);
            self.programs.borrow_mut().push(program.to_owned());
            self.environments.borrow_mut().push(environment.clone());
            self.results
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| Err(io::Error::new(io::ErrorKind::NotFound, "missing")))
        }
    }

    fn ready_env() -> HashMap<String, String> {
        HashMap::from([
            ("DISPLAY".into(), ":0".into()),
            ("DBUS_SESSION_BUS_ADDRESS".into(), "unix:path=/bus".into()),
        ])
    }

    // tests/test_session_env.py::TestCheckSessionReady::test_no_display_server
    #[test]
    fn no_display_server() {
        let env = HashMap::from([("DBUS_SESSION_BUS_ADDRESS".into(), "bus".into())]);
        assert!(
            check_session_ready(&env, &FakeRunner::new(None, vec![]))
                .unwrap()
                .contains("display server")
        );
    }
    // tests/test_session_env.py::TestCheckSessionReady::test_no_dbus
    #[test]
    fn no_dbus() {
        let env = HashMap::from([("DISPLAY".into(), ":0".into())]);
        assert!(
            check_session_ready(&env, &FakeRunner::new(None, vec![]))
                .unwrap()
                .contains("DBus")
        );
    }
    // tests/test_session_env.py::TestCheckSessionReady::test_ready_with_display_and_dbus
    #[test]
    fn ready_without_pactl() {
        assert_eq!(
            check_session_ready(&ready_env(), &FakeRunner::new(None, vec![])),
            None
        );
    }
    // only missing and empty values are recovered; existing values win.
    #[test]
    fn recovers_only_missing() {
        let mut env = HashMap::from([
            ("DISPLAY".into(), ":existing".into()),
            ("WAYLAND_DISPLAY".into(), String::new()),
        ]);
        let runner = FakeRunner::success(
            "DISPLAY=:new\nWAYLAND_DISPLAY=wayland-0\nDBUS_SESSION_BUS_ADDRESS=bus\n",
        );
        recover_session_env(&mut env, 1000, &runner);
        assert_eq!(env["DISPLAY"], ":existing");
        assert_eq!(env["WAYLAND_DISPLAY"], "wayland-0");
        assert_eq!(env["DBUS_SESSION_BUS_ADDRESS"], "bus");
    }
    // empty systemctl values are not assigned.
    #[test]
    fn ignores_empty_output_value() {
        let mut env = HashMap::new();
        recover_session_env(&mut env, 1000, &FakeRunner::success("DISPLAY=\n"));
        assert!(!env.contains_key("DISPLAY"));
    }
    // all-present environment short-circuits without systemctl.
    #[test]
    fn all_present_short_circuits() {
        let mut env = HashMap::from([
            ("DISPLAY".into(), ":0".into()),
            ("WAYLAND_DISPLAY".into(), "wayland".into()),
            ("DBUS_SESSION_BUS_ADDRESS".into(), "bus".into()),
        ]);
        let runner = FakeRunner::new(Some("/usr/bin/systemctl"), vec![]);
        recover_session_env(&mut env, 1000, &runner);
        assert_eq!(runner.calls.get(), 0);
        assert!(!env.contains_key("XDG_RUNTIME_DIR"));
    }
    // runtime directory is synthesized before systemctl and never overwritten.
    #[test]
    fn runtime_dir_fallback() {
        let mut env = HashMap::new();
        let runner = FakeRunner::success("");
        recover_session_env(&mut env, 1234, &runner);
        assert_eq!(env["XDG_RUNTIME_DIR"], "/run/user/1234");
        assert_eq!(
            runner.environments.borrow()[0]["XDG_RUNTIME_DIR"],
            "/run/user/1234"
        );
        env.insert("XDG_RUNTIME_DIR".into(), "/custom".into());
        recover_session_env(&mut env, 999, &FakeRunner::success(""));
        assert_eq!(env["XDG_RUNTIME_DIR"], "/custom");
        env.insert("XDG_RUNTIME_DIR".into(), String::new());
        recover_session_env(&mut env, 4321, &FakeRunner::success(""));
        assert_eq!(env["XDG_RUNTIME_DIR"], "/run/user/4321");
    }
    // non-zero systemctl status is a silent recovery failure.
    #[test]
    fn systemctl_nonzero() {
        let mut env = HashMap::new();
        let runner = FakeRunner::new(
            Some("/usr/bin/systemctl"),
            vec![Ok(Output {
                success: false,
                stdout: "DISPLAY=:0".into(),
            })],
        );
        recover_session_env(&mut env, 1, &runner);
        assert_eq!(runner.calls.get(), 1);
        assert_eq!(runner.programs.borrow().as_slice(), ["/usr/bin/systemctl"]);
        assert!(!env.contains_key("DISPLAY"));
    }
    // missing systemctl binary in PATH skips run after synthesizing XDG_RUNTIME_DIR.
    #[test]
    fn systemctl_missing() {
        let mut env = HashMap::new();
        let runner = FakeRunner::new(
            None,
            vec![Err(io::Error::new(io::ErrorKind::NotFound, "missing"))],
        );
        recover_session_env(&mut env, 1234, &runner);
        assert_eq!(runner.calls.get(), 0);
        assert_eq!(env["XDG_RUNTIME_DIR"], "/run/user/1234");
        assert!(!env.contains_key("DISPLAY"));
    }
    // systemctl timeout is a silent recovery failure.
    #[test]
    fn systemctl_timeout() {
        let mut env = HashMap::new();
        let runner = FakeRunner::new(
            Some("/usr/bin/systemctl"),
            vec![Err(io::Error::new(io::ErrorKind::TimedOut, "timeout"))],
        );
        recover_session_env(&mut env, 1, &runner);
        assert_eq!(runner.calls.get(), 1);
        assert_eq!(runner.programs.borrow().as_slice(), ["/usr/bin/systemctl"]);
        assert!(!env.contains_key("DISPLAY"));
    }
    // pactl failure reports the audio readiness message.
    #[test]
    fn pactl_failure() {
        let runner = FakeRunner::new(
            Some("/bin/pactl"),
            vec![Ok(Output {
                success: false,
                stdout: String::new(),
            })],
        );
        assert_eq!(
            check_session_ready(&ready_env(), &runner),
            Some("audio server not responding (pactl info failed)")
        );
    }
    // with logind answering, a missing display waits in the app instead of exiting.
    #[test]
    fn followed_session_needs_no_display_at_startup() {
        let env = HashMap::from([("DBUS_SESSION_BUS_ADDRESS".into(), "bus".into())]);
        let runner = FakeRunner::new(None, vec![]);
        assert_eq!(check_session_ready_following(&env, &runner, false), None);
        assert!(check_session_ready_following(&env, &runner, true).is_some());
    }
    // pactl timeout reports the same audio readiness message.
    #[test]
    fn pactl_timeout() {
        let runner = FakeRunner::new(
            Some("/bin/pactl"),
            vec![Err(io::Error::new(io::ErrorKind::TimedOut, "timeout"))],
        );
        assert_eq!(
            check_session_ready(&ready_env(), &runner),
            Some("audio server not responding (pactl info failed)")
        );
    }
}
