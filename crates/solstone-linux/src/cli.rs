// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{
    capture_stats::compute_status_capture_stats,
    config::{
        Config, ConfigPaths, SettingsExplicit, load_config, sanitize_link_authority,
        save_settings_explicit,
    },
    private_link::{
        PrivateIoOperation, PrivateStateError, PrivateStateLock, PrivateStateLockLiveness,
        load_credential, setup_with_stream,
    },
    session_env::{self, Output, Runner},
    shell_model::count_line,
    streams::stream_name,
    sync_health::{ProcessEpoch, SyncFacts, derive_health, load_facts_with_liveness, save_facts},
};
use clap::{Parser, Subcommand};
use solstone_i18n::{message, text};
use spl_transport::credential::Credential;
use std::{
    collections::HashMap,
    env, fs, io,
    io::{BufRead, IsTerminal, Read, Write},
    os::unix::fs::PermissionsExt,
    process::Command,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Parser)]
#[command(
    name = "solstone-linux",
    about = text!("linux.cli.thesolstoneappforlinuxtakesinwhatyousharew"),
    version
)]
pub struct Args {
    #[arg(short, long)]
    verbose: bool,
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Clone, Debug, PartialEq, Subcommand)]
enum Commands {
    #[command(about = text!("linux.copy.startthesolstoneapp"))]
    Run {
        #[arg(long, help = text!("linux.cli.segmentdurationinsecondsdefault300"))]
        interval: Option<i64>,
    },
    #[command(
        about = text!("linux.cli.pairthisdevicewithyourjournal"),
        long_about = text!("linux.cli.pairthisdevicewithyourjournalexitcodes0pair")
    )]
    Setup {
        #[cfg_attr(not(feature = "spl2"), arg(long, help = crate::journal_mark::mark_help()))]
        #[cfg_attr(feature = "spl2", arg(long, help = text!("linux.pair.terminal")))]
        mark: Option<String>,
        #[arg(long, help = text!("linux.cli.streamnamedefaultstohostnamederived"))]
        stream_name: Option<String>,
    },
    #[command(about = text!("linux.copy.confirmyourjournalsmark"))]
    #[cfg_attr(not(feature = "spl2"), command(long_about = text!("linux.cli.confirmyourjournalsmarkexitcodes0pairedand")))]
    Confirm {
        #[cfg(feature = "spl2")]
        #[arg(long, conflicts_with = "mark", help = text!("linux.pair.restart"))]
        start_over: bool,
        #[cfg_attr(not(feature = "spl2"), arg(long, help = crate::journal_mark::mark_help()))]
        #[cfg_attr(feature = "spl2", arg(long, help = text!("linux.pair.terminal")))]
        mark: Option<String>,
    },
    #[command(about = text!("linux.cli.verifyinstallprerequisites"))]
    Doctor {
        /// For the installer: only what stops the app's windows, and nothing when they open.
        #[arg(long, hide = true)]
        windows: bool,
    },
    #[command(about = text!("linux.cli.automatic"))]
    Update {
        #[arg(long, value_enum)]
        automatic: crate::automatic::Action,
        #[arg(long)]
        json: bool,
    },
    #[command(about = text!("linux.cli.editsettings"))]
    Settings,
    #[command(name = "install-service", about = text!("linux.cli.installsystemduserservice"))]
    InstallService,
    #[command(name = "uninstall-service", about = text!("linux.cli.uninstallsystemduserservice"))]
    UninstallService,
    #[command(about = text!("linux.cli.showstatus"))]
    Status,
    #[command(about = text!("linux.cli.showyourappandjournalversions"))]
    About,
    #[command(
        name = "panel-icon",
        about = text!("linux.cli.setupthegnomepaneliconwherepauseandresumel")
    )]
    PanelIcon,
    #[command(
        name = "activity-helpers",
        about = text!("linux.cli.installgnomeandkwinactivityhelperassets")
    )]
    ActivityHelpers,
    #[command(about = text!("linux.cli.pauseintake"))]
    Pause {
        #[arg(
            long,
            help = text!("linux.cli.howmanyminutestopausefordefaultuntilyouresu")
        )]
        minutes: Option<u64>,
    },
    #[command(about = text!("linux.cli.resumeintake"))]
    Resume,
    #[command(about = text!("linux.cli.terminaloffstatus"), subcommand)]
    Terminal(TerminalAction),
    #[command(subcommand,about=text!("linux.agents.cli.about"),after_help=text!("linux.agents.cli.helpwarning"))]
    Sessions(SessionsAction),
    #[command(
        name = "desktop-capture",
        about = text!("linux.cli.screenaudiodesktopactivityoff")
    )]
    DesktopCapture {
        #[arg(value_enum)]
        state: OnOff,
    },
    #[command(name = "start-at-login", about = text!("linux.cli.startatlogin"))]
    StartAtLogin {
        #[arg(value_enum)]
        state: Option<OnOff>,
    },
    #[cfg(feature = "browser")]
    #[command(
        name = "discard-browser-pages",
        about = text!("linux.cli.discardwaitingbrowserpages")
    )]
    DiscardBrowserPages,
}

#[derive(Clone, Debug, PartialEq, Subcommand)]
enum SessionsAction {
    #[command(about=text!("linux.agents.cli.statusabout"))]
    Status,
    #[command(about=text!("linux.agents.cli.onabout"))]
    On {
        #[arg(value_enum)]
        agent: Agent,
    },
    #[command(about=text!("linux.agents.cli.offabout"))]
    Off {
        #[arg(value_enum)]
        agent: Agent,
    },
    #[command(about=text!("linux.agents.cli.onceabout"))]
    Import {
        #[arg(value_enum)]
        agent: Agent,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, clap::ValueEnum)]
enum Agent {
    ClaudeCode,
    Codex,
}
impl Agent {
    fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude_code",
            Self::Codex => "codex",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Subcommand)]
enum TerminalAction {
    #[command(about = text!("linux.cli.showwhetherterminaliswhat"))]
    Status,
    #[command(about = text!("linux.cli.turnterminal"))]
    On,
    #[command(about = text!("linux.cli.turnterminaloff"))]
    Off,
    #[command(
        name = "adopt-tmux",
        about = text!("linux.cli.moveexistingsolstonetmuxinto")
    )]
    AdoptTmux {
        #[arg(long, help = text!("linux.cli.agreewithoutbeingasked"))]
        yes: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, clap::ValueEnum)]
enum OnOff {
    On,
    Off,
}

pub struct SystemRunner;

fn is_executable_file(path: &str) -> bool {
    fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

impl Runner for SystemRunner {
    fn which(&self, program: &str) -> Option<String> {
        env::var_os("PATH")?
            .to_string_lossy()
            .split(':')
            .map(|directory| format!("{directory}/{program}"))
            .find(|candidate| is_executable_file(candidate))
    }

    fn run(
        &self,
        program: &str,
        args: &[&str],
        timeout: Duration,
        environment: &HashMap<String, String>,
    ) -> io::Result<Output> {
        let output = crate::bounded_process::run(
            Command::new(program).args(args).envs(environment),
            Some(timeout),
            64 * 1024,
        )?;
        if output.timed_out {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                text!("linux.cli.commandtimedout"),
            ));
        }
        if output.truncated {
            return Err(io::Error::other(text!(
                "linux.cli.commandoutputexceededitsbound"
            )));
        }
        Ok(Output {
            success: output.status.success(),
            stdout: if output.status.success() {
                String::from_utf8_lossy(&output.stdout).into_owned()
            } else {
                let mut diagnostic = String::from_utf8_lossy(&output.stdout).into_owned();
                diagnostic.push_str(&String::from_utf8_lossy(&output.stderr));
                diagnostic
            },
        })
    }
}

#[derive(Debug, PartialEq)]
enum RunFailure {
    #[cfg(test)]
    NotReady(&'static str),
    Other,
}

fn exit_code(result: Result<(), RunFailure>) -> i32 {
    match result {
        Ok(()) => 0,
        #[cfg(test)]
        Err(RunFailure::NotReady(_)) => session_env::EXIT_TEMPFAIL,
        Err(RunFailure::Other) => 1,
    }
}

fn effective_command(command: Option<Commands>) -> Commands {
    command.unwrap_or(Commands::Run { interval: None })
}

fn apply_interval(config: &mut Config, interval: Option<i64>) {
    if let Some(interval) = interval.filter(|value| *value != 0) {
        config.segment_interval = interval;
    }
}

#[cfg(test)]
fn session_gate(
    environment: &mut HashMap<String, String>,
    uid: u32,
    runner: &dyn Runner,
) -> Result<(), RunFailure> {
    session_env::recover_session_env(environment, uid, runner);
    session_env::check_session_ready(environment, runner)
        .map_or(Ok(()), |reason| Err(RunFailure::NotReady(reason)))
}

fn process_uid() -> u32 {
    rustix::process::getuid().as_raw()
}

fn apply_session_environment(environment: &HashMap<String, String>) {
    for name in [
        "XDG_RUNTIME_DIR",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "XAUTHORITY",
    ] {
        if let Some(value) = environment.get(name) {
            set_session_environment_variable(name, value);
        }
    }
}

#[allow(unsafe_code)]
fn set_session_environment_variable(name: &str, value: &str) {
    // SAFETY: cmd_run performs session recovery during single-threaded startup,
    // before the observer starts any worker threads.
    unsafe { ::std::env::set_var(name, value) };
}

pub(crate) fn hostname() -> io::Result<String> {
    Ok(fs::read_to_string("/proc/sys/kernel/hostname")?
        .trim()
        .to_owned())
}

fn setup_logging(verbose: bool) {
    let level = if verbose {
        tracing::Level::DEBUG
    } else {
        tracing::Level::INFO
    };
    let _ = tracing_subscriber::fmt().with_max_level(level).try_init();
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub(crate) enum WindowLaunchNotice {
    Silent,
    Runtime { path: String },
    Failed { path: String },
    FailedWithoutDiagnostic,
    Retained { path: String },
}

pub(crate) fn window_launch_notice(
    child_success: bool,
    runtime_unavailable: bool,
    diagnostic_path: Option<&str>,
    notify_success: bool,
) -> WindowLaunchNotice {
    if child_success {
        return WindowLaunchNotice::Silent;
    }
    match diagnostic_path {
        None => WindowLaunchNotice::FailedWithoutDiagnostic,
        Some(path) => {
            if !notify_success {
                WindowLaunchNotice::Retained {
                    path: path.to_string(),
                }
            } else if runtime_unavailable {
                WindowLaunchNotice::Runtime {
                    path: path.to_string(),
                }
            } else {
                WindowLaunchNotice::Failed {
                    path: path.to_string(),
                }
            }
        }
    }
}

/// Open the journal page, including a waiting pairing confirmation.
pub const WINDOW_JOURNAL_ARG: &str = "--journal";
/// Asks the separate window for the steps that create a journal.
pub const WINDOW_CREATE_JOURNAL_ARG: &str = "--create-journal";
/// The window's own argument for opening on its settings tab.
pub const WINDOW_SETTINGS_ARG: &str = "--settings";
/// The window's own argument for opening directly on the screen page.
pub const WINDOW_SCREEN_ARG: &str = "--screen";
/// The window's own argument for opening directly on a specific source page (`--source <slug>`).
pub const WINDOW_SOURCE_ARG: &str = "--source";

#[derive(Debug, PartialEq, Eq)]
enum WindowLinkDispatch {
    Handled,
    LaunchWindow,
}

fn dispatch_window_link<FT, FJ, FS, FStore>(
    link: &str,
    mut handle_tile: FT,
    mut handle_journal: FJ,
    mut save_social_join: FS,
    mut store_pending: FStore,
) -> WindowLinkDispatch
where
    FT: FnMut(&str) -> bool,
    FJ: FnMut() -> bool,
    FS: FnMut(&str),
    FStore: FnMut(&str),
{
    match crate::journal_link::classify(link) {
        crate::journal_link::Incoming::Tile(tile_id) if handle_tile(&tile_id) => {
            return WindowLinkDispatch::Handled;
        }
        crate::journal_link::Incoming::Journal if handle_journal() => {
            return WindowLinkDispatch::Handled;
        }
        crate::journal_link::Incoming::Open(path) => {
            if let Some(space_ref) = crate::journal_link::social_join_space_ref(&path) {
                save_social_join(&space_ref);
            }
        }
        crate::journal_link::Incoming::Tile(_)
        | crate::journal_link::Incoming::Journal
        | crate::journal_link::Incoming::Invalid
        | crate::journal_link::Incoming::Other => {}
    }
    store_pending(link);
    WindowLinkDispatch::LaunchWindow
}

fn open_window_with_argument(argument: &std::ffi::OsStr) -> i32 {
    use std::os::unix::process::CommandExt;
    if let Some(link) = argument
        .to_str()
        .and_then(crate::pending_link::clicked_link)
        && dispatch_window_link(
            &link,
            tile_link_handled,
            journal_link_handled,
            |space_ref| {
                let _ = crate::held_social_join::store_preserving_same(
                    &crate::held_social_join::default_state_dir(),
                    space_ref,
                );
            },
            |pending| {
                if let Err(error) =
                    crate::pending_link::store(&crate::pending_link::default_path(), pending)
                {
                    eprintln!(
                        "{}",
                        message!("linux.cli.couldntkeepthatlinkforthe", "error" => error)
                    );
                }
            },
        ) == WindowLinkDispatch::Handled
    {
        return 0;
    }
    let Ok(current) = crate::service::current_executable() else {
        return launch_window(false, &[], &[]);
    };
    let error = Command::new(current).arg("window").exec();
    eprintln!("{error}");
    launch_window(false, &[], &[])
}

fn journal_open_answer_is_handled(answer: &str) -> bool {
    crate::window_control::decode_control_str(answer)
        .ok()
        .and_then(|model| model.open_journal)
        .as_deref()
        == Some("opened")
}

/// Whether the running daemon opened or focused the journal viewer directly.
fn journal_link_handled() -> bool {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return false;
    };
    runtime.block_on(async {
        let Ok(client) = crate::dbus_client::ControlClient::session().await else {
            return false;
        };
        match client.open_journal().await {
            Ok(answer) => journal_open_answer_is_handled(&answer),
            Err(_) => false,
        }
    })
}

/// Whether the running app took this tile link (`tile_view::answer_is_handled`).
fn tile_link_handled(tile_id: &str) -> bool {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return false;
    };
    runtime.block_on(async {
        let Ok(client) = crate::dbus_client::ControlClient::session().await else {
            return false;
        };
        match client.open_web_tile(tile_id, "", "").await {
            Ok(answer) => crate::tile_view::answer_is_handled(&answer),
            Err(_) => false,
        }
    })
}

// The service may have started at login, before the desktop imported its display, so a
// window it opens is given the desktop's display as the user manager holds it now.
pub(crate) fn spawn_window_from_tray() {
    thread::spawn(|| {
        let display = crate::desktop_session::display_environment_for_children();
        let _ = launch_window(false, &[], &display);
    });
}

/// Home, in front, for a key pressed in the journal window. `token` is what the
/// desktop gave that window to hand its focus on with.
pub(crate) fn show_home(token: &str) {
    let token = crate::journal_viewer::focus_token(token).map(str::to_owned);
    thread::spawn(move || {
        let mut display = crate::desktop_session::display_environment_for_children();
        if let Some(token) = token {
            display.push(("XDG_ACTIVATION_TOKEN", token.clone()));
            display.push(("DESKTOP_STARTUP_ID", token));
        }
        let _ = launch_window(false, &[], &display);
    });
}

pub(crate) fn spawn_journal_window_from_tray() {
    thread::spawn(|| {
        let display = crate::desktop_session::display_environment_for_children();
        let _ = launch_window(false, &[WINDOW_JOURNAL_ARG], &display);
    });
}

pub(crate) fn spawn_create_journal_window_from_tray() {
    thread::spawn(|| {
        let display = crate::desktop_session::display_environment_for_children();
        let _ = launch_window(false, &[WINDOW_CREATE_JOURNAL_ARG], &display);
    });
}

pub(crate) fn spawn_settings_window_from_tray() {
    thread::spawn(|| {
        let display = crate::desktop_session::display_environment_for_children();
        let _ = launch_window(false, &[WINDOW_SETTINGS_ARG], &display);
    });
}

#[allow(dead_code)]
pub(crate) fn spawn_screen_window_from_tray() {
    thread::spawn(|| {
        let display = crate::desktop_session::display_environment_for_children();
        let _ = launch_window(false, &[WINDOW_SCREEN_ARG], &display);
    });
}

pub(crate) fn spawn_source_window_from_tray(slug: &'static str) {
    let Some(tile) = crate::shell_model::TileId::from_slug(slug) else {
        spawn_window_from_tray();
        return;
    };
    let canonical = tile.slug();
    thread::spawn(move || {
        let display = crate::desktop_session::display_environment_for_children();
        let _ = launch_window(false, &[WINDOW_SOURCE_ARG, canonical], &display);
    });
}

/// `display` overrides the display variables this process would hand down. A launch
/// from the desktop passes none: its own environment is the desktop's.
fn launch_window(in_scope: bool, page_args: &[&str], display: &[(&'static str, String)]) -> i32 {
    let current = match crate::service::current_executable() {
        Ok(exe) => exe,
        Err(error) => return handle_window_failure(&error.to_string(), false),
    };
    if !in_scope {
        // A scope runs with this process's environment and survives capture-service restarts.
        // Its descendants (including a newly started browser) may finish independently.
        return match Command::new("systemd-run")
            .args(["--user", "--scope", "--collect", "--quiet", "--"])
            .arg(&current)
            .args(["window", "--in-scope"])
            .args(page_args)
            .envs(display.iter().map(|(name, value)| (*name, value)))
            .status()
        {
            Ok(status) if status.success() => 0,
            Ok(status) if status.code() == Some(80) => 1,
            Ok(status) => handle_window_failure(
                &message!("linux.cli.windowscopeexitedx", "status" => status),
                false,
            ),
            Err(error) => handle_window_failure(&error.to_string(), false),
        };
    }
    let Some(parent) = current.parent() else {
        return handle_window_failure(text!("linux.cli.missingexecutabledirectory"), false);
    };
    let result = crate::bounded_process::run(
        Command::new(parent.join("solstone-linux-window")).args(page_args),
        None,
        64 * 1024,
    );
    match result {
        Ok(output) if output.status.success() => 0,
        Ok(output) => {
            handle_window_failure(
                &String::from_utf8_lossy(&output.stderr),
                matches!(output.status.code(), Some(127 | 78)),
            );
            80
        }
        Err(error) => {
            handle_window_failure(&error.to_string(), false);
            80
        }
    }
}

fn handle_window_failure(stderr_str: &str, runtime_unavailable: bool) -> i32 {
    eprintln!("{stderr_str}");
    let state_dir = Config::default().state_dir();
    let diagnostic_file = state_dir.join("window-launch.err");
    let write_ok = fs::create_dir_all(&state_dir).is_ok()
        && crate::private_file::atomic_write_bytes(&diagnostic_file, stderr_str.as_bytes()).is_ok();

    let diag_path = if write_ok {
        diagnostic_file.to_str()
    } else {
        None
    };

    let body = match window_launch_notice(false, runtime_unavailable, diag_path, true) {
        WindowLaunchNotice::Runtime { path } => crate::copy::launch_runtime_unavailable(&path),
        WindowLaunchNotice::Failed { path } => crate::copy::launch_failed(&path),
        WindowLaunchNotice::FailedWithoutDiagnostic => {
            crate::copy::launch_failed_without_diagnostic().to_string()
        }
        WindowLaunchNotice::Retained { path } => crate::copy::launch_retained_diagnostic(&path),
        WindowLaunchNotice::Silent => String::new(),
    };

    let notif_ok = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()
        .is_some_and(|rt| {
            rt.block_on(async {
                let mut notification = notify_rust::Notification::new();
                notification
                    .appname(text!("linux.metadata.name"))
                    .summary(crate::copy::launch_failure_title())
                    .body(&body);
                matches!(
                    tokio::time::timeout(Duration::from_secs(5), notification.show_async()).await,
                    Ok(Ok(_))
                )
            })
        });

    if let WindowLaunchNotice::Retained { path } =
        window_launch_notice(false, runtime_unavailable, diag_path, notif_ok)
    {
        let retained_file = state_dir.join("window-retained.txt");
        let _ = crate::private_file::atomic_write_bytes(
            &retained_file,
            crate::copy::launch_retained_diagnostic(&path).as_bytes(),
        );
    }

    1
}

fn open_journal_in_scope(
    runner: &dyn Runner,
    start: impl FnOnce(&str, &str) -> bool,
    target: &str,
) -> i32 {
    // gio looks the browser up in a list that some desktops never write: Debian's
    // KDE leaves out the package that does. It then refuses with the link unused.
    if let Some(program) = runner.which("gio") {
        match runner.run(
            &program,
            &["open", "--", target],
            Duration::from_secs(5),
            &HashMap::new(),
        ) {
            Ok(output) if output.success => return 0,
            Ok(_) => {}
            // It may already have handed over the one-time link.
            Err(_) => return 1,
        }
    }
    match runner.which("xdg-open") {
        Some(program) if start(&program, target) => 0,
        _ => 1,
    }
}

/// The page a `window --in-scope <flag>` launch asks for. The tray opens each page
/// this way, so every flag it passes has to be listed here.
fn in_scope_page_arg(arguments: &[std::ffi::OsString]) -> Option<&'static str> {
    match arguments {
        [window, scope, page] if window == "window" && scope == "--in-scope" => [
            WINDOW_JOURNAL_ARG,
            WINDOW_CREATE_JOURNAL_ARG,
            WINDOW_SETTINGS_ARG,
            WINDOW_SCREEN_ARG,
        ]
        .into_iter()
        .find(|known| page == known),
        _ => None,
    }
}

pub fn run() -> i32 {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    if arguments.len() == 2 && arguments[0] == "open-journal-in-scope" {
        let started = std::time::Instant::now();
        return arguments[1].to_str().map_or(1, |target| {
            match crate::browser_launch::open_known_konqueror(target) {
                Some(true) => 0,
                Some(false) => 1,
                None => open_journal_in_scope(
                    &SystemRunner,
                    |program, target| crate::browser_launch::start_opener(program, target, started),
                    target,
                ),
            }
        });
    }
    if arguments.len() == 2 && arguments[0] == "window" && arguments[1] == "--in-scope" {
        return launch_window(true, &[], &[]);
    }
    if let Some(page) = in_scope_page_arg(&arguments) {
        return launch_window(true, &[page], &[]);
    }
    if arguments.len() == 4
        && arguments[0] == "window"
        && arguments[1] == "--in-scope"
        && arguments[2] == WINDOW_SOURCE_ARG
    {
        return match arguments[3]
            .to_str()
            .and_then(crate::shell_model::TileId::from_slug)
        {
            Some(tile) => launch_window(true, &[WINDOW_SOURCE_ARG, tile.slug()], &[]),
            None => 1,
        };
    }
    if arguments.len() == 1 && arguments[0] == "window" {
        return launch_window(false, &[], &[]);
    }
    // The desktop hands a clicked link here. It's parked for the window and this process
    // re-runs without it, so it doesn't sit on a command line for as long as the window is open.
    if arguments.len() == 2 && arguments[0] == "window" {
        return open_window_with_argument(&arguments[1]);
    }
    // A browser's native-messaging launch is recognised from argv alone, before any
    // other startup work: no logging, no config, and no credential lock.
    if crate::browser::ENABLED {
        use crate::browser::argv::{Recognition, recognize};
        match recognize(&arguments, crate::browser::DEV_ENABLED) {
            Recognition::Host(invocation) => return crate::browser::host::run(invocation),
            Recognition::Refused => return crate::browser::host::refuse(&mut io::stdout()),
            Recognition::NotHost => {}
        }
    }
    if arguments.first().is_some_and(|arg| arg == "update")
        && let Some(code) = crate::automatic::internal(&arguments[1..])
    {
        return code;
    }
    let args = Args::parse();
    if let Some(Commands::Update { automatic, json }) = args.command {
        return crate::automatic::command(
            automatic,
            json,
            solstone_core_update::automatic::DesktopActivation::Manual,
        );
    }
    setup_logging(args.verbose);
    match effective_command(args.command) {
        Commands::Update { .. } => unreachable!(),
        Commands::Run { interval } => cmd_run(interval),
        Commands::Setup { mark, stream_name } => cmd_setup(
            SetupOptions { mark, stream_name },
            ConfigPaths::default(),
            &mut setup_input(),
            &mut io::stdout(),
            &mut io::stderr(),
        ),
        Commands::Confirm {
            mark,
            #[cfg(feature = "spl2")]
            start_over,
        } => cmd_confirm(
            mark,
            #[cfg(feature = "spl2")]
            start_over,
            ConfigPaths::default(),
            &mut io::stdout(),
            &mut io::stderr(),
        ),
        Commands::Settings => cmd_settings(ConfigPaths::default(), &mut ConsolePrompt),
        Commands::About => {
            let config = crate::config::resolve_config_paths(&ConfigPaths::default());
            let block = crate::about::AboutBlock::snapshot(
                &config,
                &crate::about::host_facts(),
                crate::about::now(),
            );
            if writeln!(io::stdout(), "{}", block.text).is_ok() {
                0
            } else {
                1
            }
        }
        Commands::Status => cmd_status(ConfigPaths::default(), &SystemRunner, &mut io::stdout()),
        Commands::PanelIcon => cmd_panel_icon(&mut io::stdout(), &mut io::stderr()),
        Commands::ActivityHelpers => crate::activity_helper_install::run_install_activity_helpers(
            &mut io::stdout(),
            &mut io::stderr(),
        ),
        Commands::Pause { minutes } => cmd_control(
            Control::Pause(minutes),
            &mut io::stdout(),
            &mut io::stderr(),
        ),
        Commands::Resume => cmd_control(Control::Resume, &mut io::stdout(), &mut io::stderr()),
        Commands::Sessions(action) => {
            let (op, source) = match action {
                SessionsAction::Status => ("status", ""),
                SessionsAction::On { agent } => ("on", agent.name()),
                SessionsAction::Off { agent } => ("off", agent.name()),
                SessionsAction::Import { agent } => ("once", agent.name()),
            };
            let dir = load_config(ConfigPaths::default()).config.state_dir();
            let Ok(status) = solstone_agent_sessions::dispatch(&dir, "status", "", "") else {
                eprintln!("{}", text!("linux.agents.troublesub"));
                return 1;
            };
            let mut found = false;
            for (key, name) in [("claude_code", "Claude Code"), ("codex", "Codex")] {
                if !source.is_empty() && source != key {
                    continue;
                }
                let s = &status[key];
                let enabled = s["enabled"] == true;
                let busy = s["busy"] == true;
                let pending = s["pending"].as_u64().unwrap_or(0);
                let waiting = pending > 0;
                if s["detected"] != true && !enabled && !busy && !waiting && s["error"] != true {
                    if op == "status" {
                        continue;
                    }
                    eprintln!("{}", message!("linux.agents.cli.notdetected","agent"=>name));
                    return 1;
                }
                found = true;
                if op == "status" {
                    let state = if enabled {
                        text!("linux.copy.on")
                    } else {
                        text!("linux.copy.off")
                    };
                    println!(
                        "{}",
                        message!("linux.agents.cli.statusline","agent"=>name,"state"=>state)
                    );
                    if busy {
                        println!("{}", message!("linux.agents.cli.busyline","agent"=>name))
                    }
                    if waiting {
                        println!(
                            "{}",
                            crate::shell_model::agent_session_waiting_label(pending)
                        )
                    }
                    if s["error"] == true {
                        println!("{}", message!("linux.agents.trouble","agent"=>name))
                    }
                    continue;
                }
                if op == "once" && (enabled || busy) {
                    if busy {
                        eprintln!("{}", message!("linux.agents.cli.busyline","agent"=>name));
                    } else {
                        eprintln!(
                            "{}",
                            message!("linux.agents.cli.statusline","agent"=>name,"state"=>text!("linux.copy.on"))
                        );
                    }
                    return 1;
                }
                if op != "off" {
                    eprintln!("{}", message!("linux.agents.cli.warning","agent"=>name))
                }
                if solstone_agent_sessions::dispatch(&dir, op, key, "").is_err() {
                    eprintln!("{}", text!("linux.agents.troublesub"));
                    return 1;
                }
                poke_agent_sessions_daemon();
                let response = match op {
                    "on" => message!("linux.agents.cli.turnedon","agent"=>name),
                    "off" => message!("linux.agents.cli.turnedoff","agent"=>name),
                    _ => message!("linux.agents.cli.oncestarted","agent"=>name),
                };
                println!("{response}");
            }
            if !found {
                println!("{}", text!("linux.agents.cli.nonefound"))
            }
            0
        }
        Commands::Terminal(action) => {
            let paths = ConfigPaths::default();
            let (output, errors) = (&mut io::stdout(), &mut io::stderr());
            let mut read_answer = || {
                let mut answer = String::new();
                io::stdin().read_line(&mut answer).ok().map(|_| answer)
            };
            let mut consent = crate::terminal::control::Consent {
                yes: matches!(action, TerminalAction::AdoptTmux { yes: true }),
                tty: io::stdin().is_terminal(),
                read_answer: &mut read_answer,
            };
            match action {
                TerminalAction::Status => crate::terminal::control::terminal_status(paths, output),
                TerminalAction::On => crate::terminal::control::set_terminal(
                    paths,
                    true,
                    &mut consent,
                    &SystemRunner,
                    output,
                    errors,
                ),
                TerminalAction::Off => crate::terminal::control::set_terminal(
                    paths,
                    false,
                    &mut consent,
                    &SystemRunner,
                    output,
                    errors,
                ),
                TerminalAction::AdoptTmux { .. } => crate::terminal::control::adopt_tmux(
                    paths,
                    &mut consent,
                    &SystemRunner,
                    output,
                    errors,
                ),
            }
        }
        Commands::DesktopCapture { state } => crate::terminal::control::set_desktop_capture(
            ConfigPaths::default(),
            state == OnOff::On,
            &SystemRunner,
            &mut io::stdout(),
            &mut io::stderr(),
        ),
        Commands::StartAtLogin { state } => match crate::service::ServicePaths::production() {
            Ok(paths) => crate::service::run_start_at_login(
                &paths,
                &SystemRunner,
                state.map(|state| state == OnOff::On),
                &mut io::stdout(),
                &mut io::stderr(),
            ),
            Err(error) => {
                eprintln!("{}", message!("linux.cli.errorx", "error" => error));
                1
            }
        },
        Commands::Doctor { windows: true } => crate::doctor::run_windows(&mut io::stdout()),
        Commands::Doctor { windows: false } => crate::doctor::run_doctor(
            &mut crate::doctor::RealDoctor::new(&SystemRunner),
            &mut io::stdout(),
        ),
        Commands::InstallService => match crate::service::ServicePaths::production() {
            Ok(paths) => crate::service::install(&paths, &SystemRunner, &mut io::stdout()),
            Err(error) => {
                eprintln!("{}", message!("linux.cli.errorx", "error" => error));
                1
            }
        },
        #[cfg(feature = "browser")]
        Commands::DiscardBrowserPages => {
            cmd_discard_browser_pages(ConfigPaths::default(), &mut io::stdout(), &mut io::stderr())
        }
        Commands::UninstallService => match crate::service::ServicePaths::production() {
            Ok(paths) => crate::service::uninstall(&paths, &SystemRunner, &mut io::stdout()),
            Err(error) => {
                eprintln!("{}", message!("linux.cli.errorx", "error" => error));
                1
            }
        },
    }
}

struct SetupOptions {
    mark: Option<String>,
    stream_name: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Pause(Option<u64>),
    Resume,
}

/// Best-effort bounded wake for the running daemon after a local `sessions` CLI edit.
/// If no session bus or running daemon is reachable, the daemon's 15 s stamp fallback
/// picks up the change on disk.
fn poke_agent_sessions_daemon() {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    runtime.block_on(async {
        let _ = tokio::time::timeout(std::time::Duration::from_millis(300), async {
            let client = crate::dbus_client::ControlClient::session().await.ok()?;
            let _ = client.agent_sessions_status().await;
            Some(())
        })
        .await;
    });
}

/// Pause and resume from a terminal.
///
/// This is the control an owner has when no panel icon can be reached at all -- no
/// StatusNotifier host, a desktop that blocks extension installs, or a headless box.
/// It drives the same Observer1 methods the panel icon menu does.
fn cmd_control(control: Control, output: &mut dyn Write, errors: &mut dyn Write) -> i32 {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = write_line(
                errors,
                message!("linux.cli.couldnotstartx", "error" => error),
            );
            return 1;
        }
    };
    let bus_outcome = runtime.block_on(async {
        let connection = zbus::Connection::session().await.ok()?;
        let outcome = match control {
            Control::Pause(minutes) => crate::panel_icon::pause(&connection, minutes).await,
            Control::Resume => crate::panel_icon::resume(&connection).await,
        };
        (outcome != crate::panel_icon::ControlOutcome::NotRunning).then_some(outcome)
    });
    let Some(outcome) = bus_outcome else {
        return crate::terminal::control::control_without_bus(
            ConfigPaths::default(),
            match control {
                Control::Pause(minutes) => crate::control_request::Command::Pause { minutes },
                Control::Resume => crate::control_request::Command::Resume,
            },
            output,
            errors,
        );
    };
    let (message, code) = crate::panel_icon::control_result(&outcome);
    let _ = write_line(if code == 0 { output } else { errors }, message);
    code
}

/// The path an owner can always reach, including where the in-app offer cannot run --
/// dismissed, no notification daemon, or a managed desktop that blocks the offer.
fn cmd_panel_icon(output: &mut dyn Write, errors: &mut dyn Write) -> i32 {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = write_line(
                errors,
                message!("linux.cli.couldnotstartx", "error" => error),
            );
            return 1;
        }
    };
    runtime.block_on(async {
        let connection = match zbus::Connection::session().await {
            Ok(connection) => connection,
            Err(error) => {
                let _ = write_line(
                    errors,
                    message!("linux.cli.nosessionbussothereisnodesktoptosetupx", "error" => error),
                );
                return 1;
            }
        };
        let readiness = crate::panel_icon::probe(&connection).await;
        let _ = write_line(output, crate::panel_icon::command_preamble(readiness));
        let outcome = crate::panel_icon::set_up(&connection, readiness).await;
        let (message, code) = crate::panel_icon::command_result(&outcome);
        let _ = write_line(if code == 0 { output } else { errors }, message);
        code
    })
}

fn write_line(output: &mut dyn Write, value: impl std::fmt::Display) -> io::Result<()> {
    writeln!(output, "{value}")
}

// SOLSTONE_LINUX_MARK_TTY is a test seam, not a trust boundary.
fn open_terminal() -> Option<fs::File> {
    if let Some(path) = env::var_os("SOLSTONE_LINUX_MARK_TTY").filter(|p| !p.is_empty()) {
        return rustix::fs::open(
            &path,
            rustix::fs::OFlags::RDWR | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NONBLOCK,
            rustix::fs::Mode::empty(),
        )
        .map(fs::File::from)
        .ok();
    }
    if cfg!(test) {
        None
    } else {
        rustix::fs::open(
            "/dev/tty",
            rustix::fs::OFlags::RDWR | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NONBLOCK,
            rustix::fs::Mode::empty(),
        )
        .map(fs::File::from)
        .ok()
    }
}

fn setup_input() -> Box<dyn Read> {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        Box::new(crate::journal_mark::TerminalLinkInput::new(
            stdin.lock(),
            open_terminal(),
        ))
    } else {
        Box::new(stdin.lock())
    }
}

fn cmd_setup(
    options: SetupOptions,
    paths: ConfigPaths,
    input: &mut dyn Read,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    use std::os::fd::AsFd;
    let host = hostname().unwrap_or_else(|_| "linux".into());
    let stream = options
        .stream_name
        .filter(|value| !value.is_empty())
        .or_else(|| stream_name(Some(&host), None, None).ok());
    let config = load_config(paths).config;
    let config_root = config.config_dir.clone();
    let state_dir = config.state_dir();
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = write_line(errors, message!("linux.cli.setupfailedx", "error" => error));
            return 1;
        }
    };
    let _runtime_guard = runtime.enter();
    let tty = open_terminal();
    let result = runtime.block_on(setup_with_stream(
        &config_root,
        &state_dir,
        &host,
        stream.as_deref(),
        options.mark.as_deref(),
        tty.as_ref().map(|f| f.as_fd()),
        input,
    ));
    render_setup_result(result, output, errors)
}

fn cmd_confirm(
    mark: Option<String>,
    #[cfg(feature = "spl2")] start_over: bool,
    paths: ConfigPaths,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    use std::os::fd::AsFd;
    let config = load_config(paths).config;
    let config_root = config.config_dir.clone();
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = write_line(errors, message!("linux.cli.errorx", "error" => error));
            return 1;
        }
    };
    let _runtime_guard = runtime.enter();
    #[cfg(feature = "spl2")]
    match runtime.block_on(crate::private_link::direct::command::confirm(
        &config_root,
        mark.as_deref(),
        start_over,
    )) {
        Ok(None) => {}
        Ok(Some(result)) => return result.render(output, errors),
        Err(error) => return pairing_state_error(errors, error),
    }
    let tty = open_terminal();
    runtime.block_on(confirm_async(
        &config_root,
        mark.as_deref(),
        tty.as_ref().map(|f| f.as_fd()),
        output,
        errors,
    ))
}

pub(crate) fn reload_same_pairing(
    config_root: &std::path::Path,
    pairing_id: &str,
) -> Result<Credential, PrivateStateError> {
    match load_credential(config_root)? {
        Some(credential) => {
            if crate::private_link::compute_pairing_id(&credential.client_cert_pem) != pairing_id {
                Err(PrivateStateError::CredentialChanged)
            } else {
                Ok(credential)
            }
        }
        None => Err(PrivateStateError::Io {
            operation: PrivateIoOperation::Read,
            source: io::Error::new(io::ErrorKind::NotFound, text!("linux.cli.credentialabsent")),
        }),
    }
}

pub(crate) fn drop_same_pairing(
    config_root: &std::path::Path,
    pairing_id: &str,
) -> Result<(), PrivateStateError> {
    reload_same_pairing(config_root, pairing_id)?;
    fs::remove_file(config_root.join(crate::private_link::CREDENTIALS_FILENAME)).map_err(
        |source| PrivateStateError::Io {
            operation: PrivateIoOperation::Remove,
            source,
        },
    )?;
    crate::journal_origin::forget_or_warn(config_root, "confirm-drop");
    Ok(())
}

fn pairing_state_error(errors: &mut dyn Write, error: PrivateStateError) -> i32 {
    let line = if matches!(error, PrivateStateError::LockContended) {
        text!("linux.pair.stopapp")
    } else {
        text!("linux.pair.storage")
    };
    let _ = write_line(errors, line);
    1
}

pub(crate) async fn confirm_async<Fd: std::os::fd::AsFd>(
    config_root: &std::path::Path,
    mark: Option<&str>,
    terminal_fd: Option<Fd>,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let mark_words = if let Some(mark_str) = mark {
        match crate::journal_mark::parse_mark_words(mark_str) {
            Some(words) => Some(words),
            None => {
                let _ = write_line(output, crate::journal_mark::mark_usage());
                return 2;
            }
        }
    } else {
        None
    };

    let answer_lock = match crate::journal_mark::AnswerLock::acquire(config_root).await {
        Ok(lock) => lock,
        Err(error) => {
            return pairing_state_error(errors, error);
        }
    };

    if let Err(error) = crate::journal_mark::grandfather_answer_file(config_root) {
        return pairing_state_error(errors, error);
    }

    let credential = match load_credential(config_root) {
        Ok(Some(cred)) => cred,
        Ok(None) => {
            let _ = write_line(output, crate::journal_mark::confirm_unpaired());
            return 1;
        }
        Err(error) => {
            return pairing_state_error(errors, error);
        }
    };

    let pairing_id = crate::private_link::compute_pairing_id(&credential.client_cert_pem);
    if crate::journal_mark::is_pairing_confirmed(config_root, &pairing_id) {
        let _ = write_line(output, crate::journal_mark::confirm_done());
        return 0;
    }

    if mark_words.is_none() && terminal_fd.is_none() {
        let _ = write_line(output, crate::journal_mark::confirm_no_terminal());
        return 1;
    }

    if let Some(words) = mark_words {
        match crate::journal_mark::compare_mark_to_credential(&credential, &words) {
            Err(()) => {
                let _ = write_line(output, crate::journal_mark::confirm_unverifiable_line());
                5
            }
            Ok(true) => {
                if let Err(error) = reload_same_pairing(config_root, &pairing_id) {
                    return pairing_state_error(errors, error);
                }
                if let Err(error) =
                    crate::journal_mark::write_pairing_answer(config_root, &pairing_id)
                {
                    return pairing_state_error(errors, error);
                }
                let _ = write_line(output, crate::journal_mark::success_line());
                0
            }
            Ok(false) => {
                drop(answer_lock);
                crate::journal_mark::retire_client_registration(&credential).await;
                let _reacquired_lock =
                    match crate::journal_mark::AnswerLock::acquire(config_root).await {
                        Ok(lock) => lock,
                        Err(error) => {
                            return pairing_state_error(errors, error);
                        }
                    };
                if let Err(error) = drop_same_pairing(config_root, &pairing_id) {
                    return pairing_state_error(errors, error);
                }
                let _ = write_line(output, crate::journal_mark::not_paired());
                let _ = write_line(output, crate::journal_mark::confirm_mark_mismatch_line());
                1
            }
        }
    } else {
        drop(answer_lock);
        let outcome =
            crate::journal_mark::ask_terminal_question(terminal_fd.unwrap(), &credential).await;
        match outcome {
            crate::journal_mark::QuestionOutcome::Confirmed => {
                let _lock = match crate::journal_mark::AnswerLock::acquire(config_root).await {
                    Ok(lock) => lock,
                    Err(error) => {
                        return pairing_state_error(errors, error);
                    }
                };
                if let Err(error) = reload_same_pairing(config_root, &pairing_id) {
                    return pairing_state_error(errors, error);
                }
                if let Err(error) =
                    crate::journal_mark::write_pairing_answer(config_root, &pairing_id)
                {
                    return pairing_state_error(errors, error);
                }
                let _ = write_line(output, crate::journal_mark::success_line());
                0
            }
            crate::journal_mark::QuestionOutcome::No => {
                crate::journal_mark::retire_client_registration(&credential).await;
                let _lock = match crate::journal_mark::AnswerLock::acquire(config_root).await {
                    Ok(lock) => lock,
                    Err(error) => {
                        return pairing_state_error(errors, error);
                    }
                };
                if let Err(error) = drop_same_pairing(config_root, &pairing_id) {
                    return pairing_state_error(errors, error);
                }
                let _ = write_line(output, crate::journal_mark::not_paired());
                let _ = write_line(output, crate::journal_mark::confirm_mismatch_body());
                1
            }
            crate::journal_mark::QuestionOutcome::Cancel => {
                crate::journal_mark::retire_client_registration(&credential).await;
                let _lock = match crate::journal_mark::AnswerLock::acquire(config_root).await {
                    Ok(lock) => lock,
                    Err(error) => {
                        return pairing_state_error(errors, error);
                    }
                };
                if let Err(error) = drop_same_pairing(config_root, &pairing_id) {
                    return pairing_state_error(errors, error);
                }
                let _ = write_line(output, crate::journal_mark::confirm_cancel_line());
                1
            }
            crate::journal_mark::QuestionOutcome::WalkedAway => {
                let _ = write_line(output, crate::journal_mark::held_both_sentences());
                let _ = write_line(output, crate::journal_mark::run_line());
                5
            }
        }
    }
}

pub(crate) fn render_setup_result(
    result: Result<crate::private_link::SetupOutcome, PrivateStateError>,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    match result {
        #[cfg(feature = "spl2")]
        Ok(crate::private_link::SetupOutcome::Keyed(outcome)) => outcome.render(output, errors),
        Ok(crate::private_link::SetupOutcome::Confirmed) => {
            let _ = write_line(output, crate::journal_mark::success_line());
            0
        }
        Ok(crate::private_link::SetupOutcome::MarkUsage) => {
            let _ = write_line(output, crate::journal_mark::mark_usage());
            2
        }
        Ok(crate::private_link::SetupOutcome::NoTerminal) => {
            let _ = write_line(output, crate::journal_mark::setup_no_terminal());
            1
        }
        Ok(crate::private_link::SetupOutcome::TerminalNo) => {
            let _ = write_line(output, crate::journal_mark::not_paired());
            let _ = write_line(output, crate::journal_mark::mismatch_body());
            1
        }
        Ok(crate::private_link::SetupOutcome::TerminalCancel) => {
            let _ = write_line(output, crate::journal_mark::cancel_line());
            1
        }
        Ok(crate::private_link::SetupOutcome::MarkMismatch) => {
            let _ = write_line(output, crate::journal_mark::not_paired());
            let _ = write_line(output, crate::journal_mark::mark_mismatch_line());
            1
        }
        Ok(crate::private_link::SetupOutcome::SetupUnverifiable) => {
            let _ = write_line(output, crate::journal_mark::couldnt_verify());
            let _ = write_line(output, crate::journal_mark::setup_unverifiable_line());
            1
        }
        Ok(crate::private_link::SetupOutcome::WalkedAwayHeld) => {
            let _ = write_line(output, crate::journal_mark::held_both_sentences());
            let _ = write_line(output, crate::journal_mark::run_line());
            5
        }
        Ok(crate::private_link::SetupOutcome::ReplacementRefused) => {
            let _ = write_line(output, crate::journal_mark::pairing_kept_line());
            1
        }
        Ok(crate::private_link::SetupOutcome::ReplacementWordsWrong) => {
            let _ = write_line(output, crate::journal_mark::mark_words_wrong_line());
            let _ = write_line(output, crate::journal_mark::pairing_kept_line());
            1
        }
        Ok(crate::private_link::SetupOutcome::ReplacementUnverifiable) => {
            let _ = write_line(output, crate::journal_mark::couldnt_verify());
            let _ = write_line(output, crate::journal_mark::pairing_kept_line());
            1
        }
        Ok(crate::private_link::SetupOutcome::ReplacementStopped) => {
            let _ = write_line(output, crate::journal_mark::pairing_kept_stopped_line());
            1
        }
        Err(PrivateStateError::InsecureRelay) => {
            let _ = write_line(errors, text!("linux.pair.insecurerelay"));
            1
        }
        Err(PrivateStateError::PairInputInvalid) => {
            let _ = write_line(errors, crate::journal_mark::setup_bad_link_line());
            1
        }
        Err(PrivateStateError::PairWindowClosed) => {
            let _ = write_line(errors, crate::copy::pairing_expired());
            1
        }
        Err(PrivateStateError::PairingFailed) => {
            let _ = write_line(errors, text!("linux.cli.setupconnectionfailed"));
            1
        }
        Err(PrivateStateError::LockContended) => {
            let _ = write_line(errors, text!("linux.cli.setupappalreadyrunning"));
            1
        }
        Err(
            error @ PrivateStateError::Io {
                operation: crate::private_link::PrivateIoOperation::Lock,
                ..
            },
        ) => pairing_state_error(errors, error),
        Err(error @ (PrivateStateError::Io { .. } | PrivateStateError::InvalidTarget { .. })) => {
            let _ = write_line(errors, text!("linux.cli.setupconfigfailed"));
            let _ = write_line(
                errors,
                message!("linux.cli.configupdateerrorx", "error" => error),
            );
            1
        }
        Err(error) => pairing_state_error(errors, error),
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn dispatch_setup_with_pairer_for_test<R: Read>(
    pairer: &dyn crate::private_link::Pairer,
    config_root: &std::path::Path,
    state_dir: &std::path::Path,
    stream: &str,
    mark: Option<&str>,
    input: R,
    output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let result = crate::private_link::setup_with_pairer_for_test(
        pairer,
        config_root,
        state_dir,
        "linux",
        Some(stream),
        mark,
        input,
    )
    .await;
    render_setup_result(result, output, errors)
}

trait PromptIo {
    fn read_line(&mut self, prompt: &str) -> io::Result<String>;
    fn write_line(&mut self, line: &str) -> io::Result<()>;
}

struct ConsolePrompt;
impl PromptIo for ConsolePrompt {
    fn read_line(&mut self, prompt: &str) -> io::Result<String> {
        print!("{prompt}");
        io::stdout().flush()?;
        let mut value = String::new();
        io::stdin().lock().read_line(&mut value)?;
        Ok(value)
    }
    fn write_line(&mut self, line: &str) -> io::Result<()> {
        println!("{line}");
        Ok(())
    }
}

fn prompt_bool(io: &mut dyn PromptIo, label: &str, current: bool) -> io::Result<Option<bool>> {
    loop {
        let value = io.read_line(&message!("linux.cli.settingsboolprompt", "label" => label, "answer" => if current { "y" } else { "n" }))?;
        match value.trim().to_lowercase().as_str() {
            "" => return Ok(None),
            "y" | "yes" => return Ok(Some(true)),
            "n" | "no" => return Ok(Some(false)),
            _ => io.write_line(text!("linux.cli.enteryorn"))?,
        }
    }
}

fn prompt_positive_int(
    io: &mut dyn PromptIo,
    label: &str,
    current: i64,
) -> io::Result<Option<i64>> {
    loop {
        let value = io.read_line(
            &message!("linux.cli.settingsintprompt", "label" => label, "current" => current),
        )?;
        if value.trim().is_empty() {
            return Ok(None);
        }
        if let Ok(value) = value.trim().parse::<i64>()
            && value > 0
        {
            return Ok(Some(value));
        }
        io.write_line(text!("linux.cli.enterapositiveinteger"))?;
    }
}

fn cmd_settings(paths: ConfigPaths, prompt: &mut dyn PromptIo) -> i32 {
    let loaded = load_config(paths);
    let mut config = loaded.config;
    let mut explicit = SettingsExplicit::NONE;
    let result = (|| -> io::Result<()> {
        if let Some(cursor) =
            prompt_bool(prompt, text!("linux.cli.drawcursor"), config.draw_cursor)?
        {
            config.draw_cursor = cursor;
            explicit.draw_cursor = true;
        }
        if let Some(paused) =
            prompt_bool(prompt, text!("linux.cli.startpaused"), config.start_paused)?
        {
            config.start_paused = paused;
            explicit.start_paused = true;
        }
        if let Some(interval) = prompt_positive_int(
            prompt,
            text!("linux.cli.segmentintervalseconds"),
            config.segment_interval,
        )? {
            config.segment_interval = interval;
            explicit.segment_interval = true;
        }
        save_settings_explicit(&config, explicit)?;
        prompt.write_line(
            &message!("linux.cli.settingssavedtox", "value1" => config.config_path().display()),
        )?;
        // Config is read once at startup and never re-read, so a running sol keeps the
        // old values. Saying only "saved" invites the owner to believe otherwise.
        prompt.write_line(text!(
            "linux.cli.thesetakeeffectthenexttimethesolstoneappsta"
        ))?;
        prompt.write_line("  systemctl --user restart solstone-linux")
    })();
    if let Err(error) = result {
        eprintln!(
            "{}",
            message!("linux.cli.erroreditingsettingsx", "error" => error)
        );
        1
    } else {
        0
    }
}

fn escape_display_version(raw: &str) -> String {
    let mut clean = String::with_capacity(raw.len());
    let mut in_escape = false;
    for ch in raw.chars() {
        if in_escape {
            if ch.is_ascii_alphabetic() {
                in_escape = false;
            }
            continue;
        }
        if ch == '\x1b' {
            in_escape = true;
            continue;
        }
        if ch.is_ascii_control() || ch == '\r' || ch == '\n' {
            continue;
        }
        clean.push(ch);
    }
    clean
}

#[cfg_attr(not(feature = "browser"), allow(dead_code))]
fn cmd_discard_browser_pages(
    paths: ConfigPaths,
    _output: &mut dyn Write,
    errors: &mut dyn Write,
) -> i32 {
    let config = load_config(paths).config;
    let result = discard_browser_pages(&config);
    match result {
        Ok(()) => 0,
        Err(error) => {
            let _ = write_line(
                errors,
                message!("linux.cli.couldnotdiscardthebrowserpagesx", "error" => error),
            );
            1
        }
    }
}

#[cfg_attr(not(feature = "browser"), allow(dead_code))]
fn discard_browser_pages(config: &Config) -> io::Result<()> {
    crate::browser::discard_waiting(&config.base_dir)
}

#[cfg(test)]
#[cfg_attr(not(feature = "browser"), allow(dead_code))]
fn discard_browser_pages_at(
    config: &Config,
    endpoint: &std::path::Path,
    uid: u32,
) -> io::Result<()> {
    crate::browser::discard_waiting_at(&config.base_dir, endpoint, uid)
}

fn live_folders() -> Option<crate::folders::FoldersDocument> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    runtime.block_on(async {
        let client = crate::dbus_client::ControlClient::session().await.ok()?;
        let owner = client.get_owner().await.ok()?;
        let client = client.expect_owner(owner);
        let raw = client.folders_state().await.ok()?;
        crate::folders::decode_document(&raw)
    })
}

/// Only the running app knows what its sources keep back or hold as refused.
/// A hung app gets two seconds; if D-Bus is unreachable, returns `None` so
/// callers fall back to the persisted flags in `sync_health.json`.
pub(crate) fn running_app_held_flags() -> Option<(bool, bool)> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    let ask = async {
        let client = crate::dbus_client::ControlClient::session().await.ok()?;
        let owner = client.get_owner().await.ok()?;
        let json = client.expect_owner(owner).get_control_state().await.ok()?;
        let doc = crate::window_control::decode_control_str(&json).ok()?;
        Some((doc.holds_uncounted, doc.has_refused))
    };
    runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(2), ask)
            .await
            .ok()
            .flatten()
    })
}

/// Applies live `(holds_uncounted, has_refused)` when available, falling back
/// to the persisted flags in `facts` when D-Bus is unavailable or times out.
pub(crate) fn apply_live_owner_held_flags(
    health: &mut crate::sync_health::SyncHealth,
    facts: &SyncFacts,
    live_flags: Option<(bool, bool)>,
) {
    let (holds_uncounted, has_refused) =
        live_flags.unwrap_or((facts.holds_uncounted, facts.has_refused));
    health.holds_uncounted = holds_uncounted;
    health.has_refused = has_refused;
    crate::sync_health::apply_held(health);
}

fn live_vaults(
    config: &crate::config::Config,
) -> Option<(
    Option<crate::shell_model::StateWord>,
    Vec<crate::shared_sources::OtherVault>,
)> {
    let id = crate::shared_sources::pairing_id(config)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    runtime.block_on(async {
        let client = crate::dbus_client::ControlClient::session().await.ok()?;
        let owner = client.get_owner().await.ok()?;
        let client = client.expect_owner(owner);
        let view: crate::shared_sources::VaultView =
            serde_json::from_str(&client.known_vaults().await.ok()?).ok()?;
        if view.pairing_id.as_ref() != Some(&id) {
            return None;
        }
        let word = crate::obsidian::decode_document(&client.obsidian_state().await.ok()?).map(
            |document| {
                crate::shell_model::obsidian_tile(crate::shell_model::ObsidianFacts {
                    state: document.status.state,
                    vaults_found: document.status.vault.is_some(),
                    vault_chosen: document.status.vault.is_some(),
                })
            },
        );
        Some((word, view.rows))
    })
}

fn cmd_status(paths: ConfigPaths, runner: &dyn Runner, output: &mut dyn Write) -> i32 {
    let loaded = load_config(paths.clone());
    let config = loaded.config;
    let stream = if config.stream.is_empty() {
        text!("linux.cli.notset")
    } else {
        &config.stream
    };
    let liveness = PrivateStateLock::try_probe(&config.config_dir)
        .unwrap_or(PrivateStateLockLiveness::NoLiveOwner);
    let mut facts = load_facts_with_liveness(&config.state_dir(), liveness);
    if liveness == PrivateStateLockLiveness::LiveOwner {
        if let Some(link) = facts.link.as_mut() {
            crate::journal_mark::apply_live_owner_journal_mark_held(link, &config.config_dir);
        }
    } else if crate::journal_mark::journal_mark_held_on_disk(&config.config_dir) {
        facts.link = Some(crate::private_link::LinkFactState {
            journal_mark_held: true,
            ..Default::default()
        });
    }

    let disk = crate::private_link::read_disk_credential(&config.config_dir);
    let commit_pending = crate::journal_mark::pairing_commit_pending(&config.config_dir);
    let is_absent = !commit_pending
        && match &disk {
            Ok(crate::private_link::DiskCredential::Absent) => true,
            #[cfg(feature = "spl2")]
            Ok(crate::private_link::DiskCredential::KeyedVacant) => true,
            _ => false,
        };
    let (link_line, version_line) = if !is_absent {
        let version_cred = if commit_pending {
            None
        } else {
            match &disk {
                Ok(crate::private_link::DiskCredential::Legacy(cred)) => Some(cred.as_ref()),
                #[cfg(feature = "spl2")]
                Ok(crate::private_link::DiskCredential::KeyedConfirmed(cred)) => {
                    Some(cred.as_ref())
                }
                _ => None,
            }
        };
        let version_str = match version_cred {
            Some(credential) => {
                let current_key = crate::private_link::journal_identity_key(credential);
                let stored = crate::sync_health::load_paired_journal_version(&config.state_dir());
                match stored {
                    Some(entry) if entry.identity_key == current_key => {
                        let is_current = liveness == PrivateStateLockLiveness::LiveOwner
                            && facts.link.as_ref().is_some_and(|l| {
                                l.journal_version_observed
                                    && l.carrier_proven
                                    && !l.transport_unavailable
                            });
                        if is_current {
                            escape_display_version(&entry.version)
                        } else {
                            message!("linux.shared.cli.versionlastknown", "value1" => escape_display_version(&entry.version))
                        }
                    }
                    _ => text!("linux.shared.health.unknown").to_owned(),
                }
            }
            _ => text!("linux.shared.health.unknown").to_owned(),
        };
        (
            crate::journal_mark::journal_status_row(&config.config_dir),
            Some(message!("linux.cli.journalversionx", "version-str" => version_str)),
        )
    } else {
        (
            crate::journal_mark::journal_row_not_paired().to_owned(),
            None,
        )
    };
    let mut render = || -> io::Result<()> {
        write_line(
            output,
            message!("linux.cli.configx", "value1" => config.config_path().display()),
        )?;
        write_line(output, &link_line)?;
        if let Some(line) = &version_line {
            write_line(output, line)?;
        }
        write_line(output, message!("linux.cli.streamx", "stream" => stream))?;
        write_line(output, "")?;
        let captures = config.captures_dir();
        if captures.exists() {
            let stats = compute_status_capture_stats(&captures);
            write_line(
                output,
                message!("linux.cli.cachex", "value1" => captures.display()),
            )?;
            write_line(
                output,
                message!(
                    "linux.cli.cachesummary",
                    "segments" => count_line("linux.cli.cachesegments", stats.segment_count),
                    "days" => count_line("linux.cli.cachedays", stats.day_count),
                    "size" => crate::shell_model::decimal(stats.size_mb, 1),
                ),
            )?;
            if stats.incomplete_count != 0 {
                write_line(
                    output,
                    count_line("linux.cli.incompletesegments", stats.incomplete_count),
                )?;
            }
        } else {
            write_line(
                output,
                message!("linux.cli.cachexnotcreatedyet", "value1" => captures.display()),
            )?;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64();
        let mut health = derive_health(&facts, now, config.sync_stale_threshold as f64);
        if liveness == PrivateStateLockLiveness::LiveOwner {
            apply_live_owner_held_flags(&mut health, &facts, running_app_held_flags());
        }
        write_line(output, health.cli)?;
        let (current_identity, current_pairing) =
            crate::private_link::current_identity_and_pairing_from_config(&config.config_dir);
        if crate::browser::ENABLED {
            let now_ms = i64::try_from(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis(),
            )
            .unwrap_or(i64::MAX);
            for line in crate::browser::status::status_lines_for_pairing(
                &config.base_dir,
                now_ms,
                current_identity.as_deref(),
                current_pairing.as_deref(),
            ) {
                write_line(output, line)?;
            }
        }
        let (live_word, others) = live_vaults(&config).unwrap_or_else(|| {
            let refused = facts.link.as_ref().is_none_or(|link| {
                link.terminal_revocation || link.journal_mark_held || link.pairing_required
            });
            let rows = if liveness == PrivateStateLockLiveness::LiveOwner {
                crate::shared_sources::visible(&config, refused).rows
            } else {
                Vec::new()
            };
            (None, rows)
        });
        let live = live_word.is_some() || liveness == PrivateStateLockLiveness::LiveOwner;
        let local = solstone_vault::engine::configured_vault(&config.base_dir.join("obsidian"));
        let has_local = local.as_ref().is_some_and(|(_, phase)| phase.is_some());
        let mid_setup = matches!(
            &local,
            Some((
                _,
                Some(solstone_vault::Phase::Checking | solstone_vault::Phase::Confirm { .. })
            ))
        );
        let others = if mid_setup { Vec::new() } else { others };
        let was_off = matches!(&local, Some((_, None)));
        let status = if let Some((vault, Some(phase))) = local {
            use crate::shell_model::StateWord;
            let word = live_word.unwrap_or(match phase {
                _ if !live => StateWord::NotRunning,
                solstone_vault::Phase::Checking => StateWord::Checking,
                solstone_vault::Phase::Confirm { .. } => StateWord::SettingUp,
                solstone_vault::Phase::Active => StateWord::Checking,
            });
            Some(crate::shared_sources::pair(
                crate::shell_model::state_label(word),
                &vault,
            ))
        } else if !others.is_empty() {
            let heading = crate::shared_sources::heading(&others);
            Some(if was_off {
                crate::shared_sources::pair(
                    crate::shell_model::state_label(crate::shell_model::StateWord::Off),
                    &heading,
                )
            } else {
                heading
            })
        } else {
            None
        };
        if let Some(status) = status {
            write_line(output, message!("linux.sharedsources.cli","state"=>status))?;
            if has_local {
                for (index, group) in crate::shared_sources::by_device(&others).iter().enumerate() {
                    let label = if index == 0 {
                        text!("linux.sharedsources.also")
                    } else {
                        ""
                    };
                    write_line(
                        output,
                        format!(
                            "    {}{}",
                            if label.is_empty() {
                                String::new()
                            } else {
                                format!("{label} ")
                            },
                            group[0].line(false)
                        ),
                    )?;
                }
            } else {
                for other in others {
                    write_line(output, format!("    {}", other.line(true)))?;
                }
            }
        }
        let live_folders_doc = if live { live_folders() } else { None };
        let folders_live = live_folders_doc.is_some();
        let folders_doc = live_folders_doc.unwrap_or_else(|| {
            let home = env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| config.base_dir.clone());
            let paired = crate::private_link::pairing_present(&config.config_dir);
            crate::folders::read_disk_document(&config.state_dir().join("folders"), home, paired)
        });
        if !folders_doc.folders.is_empty() {
            let head_word = if live || folders_live {
                crate::folders::word(&folders_doc)
            } else {
                crate::shell_model::StateWord::NotRunning
            };
            write_line(
                output,
                crate::copy::folders::cli_line(crate::shell_model::state_label(head_word)),
            )?;
            for folder in &folders_doc.folders {
                let word = if live || folders_live {
                    crate::folders::folder_word(folder)
                } else {
                    crate::shell_model::StateWord::NotRunning
                };
                let mut parts = vec![
                    folder.name.clone(),
                    crate::shell_model::state_label(word).to_owned(),
                ];
                if let Some(facet) = folder.facet.as_ref() {
                    parts.push(facet.title.clone());
                }
                if folder.items_taken_in > 0 {
                    parts.push(crate::shell_model::format_items(folder.items_taken_in));
                }
                if let Some(ms) = folder.last_taken_in_ms
                    && let Some(rel) = crate::shell_model::relative_unix_now(ms as f64 / 1000.0)
                {
                    parts.push(rel);
                }
                write_line(output, format!("    {}", parts.join(" · ")))?;
            }
        }
        let terminal_config = crate::terminal::control::config_for_status(&paths, &config, runner);
        for line in crate::terminal::control::status_lines_for_status(&terminal_config, false) {
            write_line(output, line)?;
        }
        for line in crate::terminal::control::desktop_lines(&config) {
            write_line(output, line)?;
        }
        if let Some(systemctl) = runner.which("systemctl")
            && let Ok(result) = runner.run(
                &systemctl,
                &["--user", "is-active", "solstone-linux.service"],
                Duration::from_secs(5),
                &HashMap::new(),
            )
        {
            write_line(
                output,
                message!("linux.cli.servicex", "value1" => result.stdout.trim()),
            )?;
        }
        Ok(())
    };
    if render().is_ok() { 0 } else { 1 }
}

fn cmd_run(interval: Option<i64>) -> i32 {
    let paths = ConfigPaths::default();
    let (state_lock, mut config, transport_enabled, process_epoch, force_off) =
        match prepare_run_config(paths) {
            Ok(prepared) => prepared,
            Err(error) => {
                tracing::error!(%error, "{}", run_preparation_error_guidance(&error));
                return 1;
            }
        };
    if let Err(error) = config.ensure_dirs() {
        tracing::error!("Failed to create observer directories: {error}");
        return exit_code(Err(RunFailure::Other));
    }
    if config.stream.is_empty() {
        let host = match hostname() {
            Ok(host) => host,
            Err(error) => {
                tracing::error!("Failed to read hostname: {error}");
                return 1;
            }
        };
        match stream_name(Some(&host), None, None) {
            Ok(stream) => config.stream = stream,
            Err(error) => {
                eprintln!("{}", message!("linux.cli.errorx", "error" => error));
                return 1;
            }
        }
    }
    apply_interval(&mut config, interval);
    let uid = process_uid();
    let mut environment: HashMap<String, String> = env::vars().collect();
    session_env::recover_session_env(&mut environment, uid, &SystemRunner);
    // What the user manager handed over is only a fallback: it names whichever session
    // last imported it. Capture finds its session in logind, and X11 reads the
    // credential this process keeps for that session.
    crate::desktop_session::remember_startup_environment(
        crate::desktop_session::StartupEnvironment {
            display: environment.get("DISPLAY").cloned(),
            wayland_display: environment.get("WAYLAND_DISPLAY").cloned(),
            xauthority: environment.get("XAUTHORITY").cloned(),
            home: environment.get("HOME").map(std::path::PathBuf::from),
        },
    );
    let managed = crate::desktop_session::managed_xauthority_path(
        environment.get("XDG_RUNTIME_DIR").map(String::as_str),
        uid,
    );
    environment.insert("XAUTHORITY".into(), managed.to_string_lossy().into_owned());
    apply_session_environment(&environment);
    let logind_answers = crate::desktop_session::logind_answers(uid);
    // A computer with no desktop runs terminal capture and sync; screen and audio wait
    // for a desktop session of the owner's.
    if let Some(reason) =
        session_env::check_session_ready_following(&environment, &SystemRunner, !logind_answers)
    {
        tracing::info!("No desktop session yet: {reason}");
    }
    crate::run::run_observer(
        config,
        state_lock,
        transport_enabled,
        process_epoch,
        force_off,
    )
}

fn run_preparation_error_guidance(error: &PrivateStateError) -> &'static str {
    match error {
        PrivateStateError::LockContended => {
            text!("linux.cli.linkedprivatestateisalreadyinuse")
        }
        PrivateStateError::CaptureRootInUse => {
            text!("linux.cli.anothercopyofthesolstoneappisalreadyrunning")
        }
        PrivateStateError::HealthInitializationFailed => {
            text!("linux.cli.startupcouldnotcontinuebecausethesolstoneapp")
        }
        _ => {
            text!("linux.cli.startupcouldnotcontinuebecausethesolstoneapp2")
        }
    }
}

/// How long a daemon waits for a command acting in its place to finish.
const CAPTURE_ROOT_WAIT: Duration = Duration::from_secs(300);
const CAPTURE_ROOT_POLL: Duration = Duration::from_secs(1);
/// Each wait for the capture root asks systemd for this much more start time.
const CAPTURE_ROOT_EXTEND_USEC: u32 = 30_000_000;

pub(crate) fn prepare_run_config(
    paths: ConfigPaths,
) -> Result<
    (PrivateStateLock, Config, bool, Option<ProcessEpoch>, bool),
    crate::private_link::PrivateStateError,
> {
    prepare_run_config_waiting(paths, CAPTURE_ROOT_WAIT)
}

/// The capture-root lock comes first, waiting for it if a command acting without a
/// daemon holds it, and only then the private-state lock, the config load, migration,
/// sanitizing and the marker step, so this start reads the config after that command's
/// write and never races it.
pub(crate) fn prepare_run_config_waiting(
    paths: ConfigPaths,
    wait: Duration,
) -> Result<
    (PrivateStateLock, Config, bool, Option<ProcessEpoch>, bool),
    crate::private_link::PrivateStateError,
> {
    let resolved = crate::config::resolve_config_paths(&paths);
    let mut told_waiting = false;
    let capture_lock = crate::private_link::CaptureRootLock::acquire_waiting(
        &resolved.base_dir,
        CAPTURE_ROOT_POLL,
        wait,
        &mut || {
            if !told_waiting {
                told_waiting = true;
                tracing::info!("waiting for another solstone-linux process to release its folder");
            }
            let _ = sd_notify::notify(&[sd_notify::NotifyState::ExtendTimeoutUsec(
                CAPTURE_ROOT_EXTEND_USEC,
            )]);
        },
    )?;
    let config_root = paths
        .config_dir
        .clone()
        .unwrap_or_else(|| Config::default().config_dir);
    let mut state_lock = PrivateStateLock::acquire(&config_root)?;
    state_lock.adopt_capture_root(capture_lock);
    let _switches = crate::terminal::control::own_switches(&resolved).map_err(|source| {
        PrivateStateError::Io {
            operation: crate::private_link::PrivateIoOperation::Lock,
            source,
        }
    })?;
    let loaded = load_config(paths.clone());
    for warning in &loaded.warnings {
        tracing::warn!("{warning}");
    }
    let mut config = loaded.config;
    let marker = crate::config::settle_desktop_capture_marker(&paths);
    let transport_enabled = match sanitize_link_authority(&paths) {
        Ok(sanitized) => {
            config = sanitized;
            true
        }
        Err(error) => {
            tracing::error!(%error, "Could not safely update linked config; capture will continue");
            false
        }
    };
    if marker.forces_desktop_capture_off() {
        config.desktop_capture = false;
        config.audio_capture = false;
    }
    let process_epoch = match ProcessEpoch::generate() {
        Ok(epoch) => Some(epoch),
        Err(error) => {
            tracing::error!(%error, "Failed to create process epoch; linked work disabled");
            None
        }
    };
    let reset = SyncFacts {
        link: Some(Default::default()),
        link_epoch: process_epoch.clone(),
        ..Default::default()
    };
    save_facts(&config.state_dir(), &reset)
        .map_err(|_| PrivateStateError::HealthInitializationFailed)?;
    state_lock.mark_ready()?;
    Ok((
        state_lock,
        config,
        transport_enabled && process_epoch.is_some(),
        process_epoch,
        marker.forces_desktop_capture_off(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{save_config, set_guided_field, set_panel_icon_offer};
    use crate::journal_mark::sample_credential;
    use clap::CommandFactory;
    use std::{
        cell::Cell,
        os::fd::AsFd,
        path::Path,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    #[test]
    fn every_page_flag_the_tray_passes_is_dispatched() {
        let launch =
            |page: &str| in_scope_page_arg(&["window".into(), "--in-scope".into(), page.into()]);
        for page in [
            WINDOW_JOURNAL_ARG,
            WINDOW_CREATE_JOURNAL_ARG,
            WINDOW_SETTINGS_ARG,
            WINDOW_SCREEN_ARG,
        ] {
            assert_eq!(launch(page), Some(page), "{page}");
        }
        assert_eq!(launch("--unknown"), None);
    }

    struct FakeRunner {
        output: io::Result<Output>,
        calls: Cell<usize>,
    }
    impl Runner for FakeRunner {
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
            self.calls.set(self.calls.get() + 1);
            match &self.output {
                Ok(output) => Ok(output.clone()),
                Err(error) => Err(io::Error::new(error.kind(), error.to_string())),
            }
        }
    }

    // root help pins the complete Python CLI subcommand surface.
    #[test]
    fn root_help_surface() {
        let command = Args::command();
        command.clone().debug_assert();
        let names: Vec<_> = command
            .get_subcommands()
            .map(|subcommand| subcommand.get_name())
            .collect();
        let mut expected = vec![
            "run",
            "setup",
            "confirm",
            "doctor",
            "update",
            "settings",
            "install-service",
            "uninstall-service",
            "status",
            "about",
            "panel-icon",
            "activity-helpers",
            "pause",
            "resume",
            "terminal",
            "sessions",
            "desktop-capture",
            "start-at-login",
        ];
        if crate::browser::ENABLED {
            expected.push("discard-browser-pages");
        }
        assert_eq!(names, expected);
    }

    // the panel-icon command's own help text is owner-visible.
    // the control commands name what they pause, not "the solstone app": the
    // process keeps running and must, in order to receive Resume.
    #[test]
    fn control_help_surface_names_intake_not_the_app() {
        let command = Args::command();
        for (name, expected) in [("pause", "pause intake"), ("resume", "resume intake")] {
            let about = command
                .find_subcommand(name)
                .unwrap()
                .get_about()
                .unwrap()
                .to_string();
            assert_eq!(about, expected);
            assert!(!about.contains("the solstone app"), "{name}");
        }
    }

    #[test]
    fn panel_icon_help_surface() {
        let command = Args::command();
        let panel_icon = command.find_subcommand("panel-icon").unwrap();
        assert_eq!(
            panel_icon.get_about().unwrap().to_string(),
            "set up the GNOME panel icon, where pause and resume live"
        );
    }
    // run help pins its interval option and exact help text.
    #[test]
    fn run_help_surface() {
        let command = Args::command();
        let run = command.find_subcommand("run").unwrap();
        let interval = run
            .get_arguments()
            .find(|argument| argument.get_id() == "interval")
            .unwrap();
        assert_eq!(
            interval.get_help().unwrap().to_string(),
            "Segment duration in seconds (default: 300)"
        );
    }
    // tests/test_cli.py::test_main_version_flag
    #[test]
    fn version() {
        assert_eq!(
            Args::command().get_version(),
            Some(env!("CARGO_PKG_VERSION"))
        );
        assert!(Args::try_parse_from(["solstone-linux", "--version"]).is_err());
    }
    // verbose raises logging verbosity.
    #[test]
    fn verbose_flag() {
        assert!(
            Args::try_parse_from(["solstone-linux", "-v"])
                .unwrap()
                .verbose
        );
        assert!(!Args::try_parse_from(["solstone-linux"]).unwrap().verbose);
    }
    // the safe wrapper assigns the exact value and leaves the process environment as found.
    #[test]
    #[allow(unsafe_code)]
    fn session_environment_wrapper_assigns_and_restores() {
        const NAME: &str = "SOLSTONE_LINUX_TEST_SAFE_ENVIRONMENT_WRAPPER";
        const VALUE: &str = "known-wrapper-value";
        // Compile-time proof: this coercion fails if the wrapper becomes an unsafe function.
        let wrapper: fn(&str, &str) = set_session_environment_variable;
        let previous = env::var_os(NAME);

        wrapper(NAME, VALUE);
        assert_eq!(env::var(NAME).as_deref(), Ok(VALUE));

        match previous {
            Some(value) => wrapper(NAME, &value.to_string_lossy()),
            // SAFETY: this test restores its uniquely named variable after the assertion,
            // and no other test or runtime path reads or writes that variable.
            None => unsafe { ::std::env::remove_var(NAME) },
        }
    }
    // bare invocation is run parity.
    #[test]
    fn bare_is_run() {
        let args = Args::try_parse_from(["solstone-linux"]).unwrap();
        assert_eq!(
            effective_command(args.command),
            Commands::Run { interval: None }
        );
    }
    // truthy interval overrides while zero does not.
    #[test]
    fn interval_semantics() {
        let mut config = Config::default();
        apply_interval(&mut config, Some(600));
        assert_eq!(config.segment_interval, 600);
        apply_interval(&mut config, Some(0));
        assert_eq!(config.segment_interval, 600);
    }
    // a genuinely unrecoverable session maps to EX_TEMPFAIL 75.
    #[test]
    fn not_ready_exit_75() {
        let runner = FakeRunner {
            output: Err(io::Error::new(io::ErrorKind::NotFound, "missing")),
            calls: Cell::new(0),
        };
        let mut environment = HashMap::new();
        assert_eq!(exit_code(session_gate(&mut environment, 1000, &runner)), 75);
    }
    // non-session failures map to exit one.
    #[test]
    fn other_failure_exit_1() {
        assert_eq!(exit_code(Err(RunFailure::Other)), 1);
    }
    // PATH lookup requires an executable regular file.
    #[test]
    fn executable_lookup_contract() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("pactl");
        fs::write(&file, b"").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(!is_executable_file(file.to_str().unwrap()));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(is_executable_file(file.to_str().unwrap()));
        assert!(Path::new(&file).is_file());
    }
    // proc hostname input is trimmed before stream validation.
    #[test]
    fn hostname_is_trimmed() {
        assert_eq!("archon\n".trim(), "archon");
        assert_eq!(stream_name(Some("archon\n"), None, None).unwrap(), "archon");
    }

    fn paths(t: &tempfile::TempDir) -> ConfigPaths {
        ConfigPaths {
            base_dir: Some(t.path().join("data")),
            config_dir: Some(t.path().join("config")),
        }
    }

    #[test]
    fn setup_help_exposes_only_mark_and_stream_name() {
        let command = Args::command();
        let setup = command.find_subcommand("setup").unwrap();
        let arguments = setup
            .get_arguments()
            .map(|argument| argument.get_id().as_str())
            .collect::<Vec<_>>();
        assert_eq!(arguments, vec!["mark", "stream_name"]);
        for removed in ["--server-url", "--token", "--non-interactive"] {
            assert!(Args::try_parse_from(["solstone-linux", "setup", removed]).is_err());
        }
    }

    #[test]
    fn confirm_help_matches_the_enabled_pairing_commands() {
        let command = Args::command();
        let confirm = command.find_subcommand("confirm").unwrap();
        let arguments = confirm
            .get_arguments()
            .map(|argument| argument.get_id().as_str())
            .collect::<Vec<_>>();
        #[cfg(not(feature = "spl2"))]
        assert_eq!(arguments, vec!["mark"]);
        #[cfg(feature = "spl2")]
        {
            assert_eq!(arguments, vec!["start_over", "mark"]);
            assert!(
                Args::try_parse_from([
                    "solstone-linux",
                    "confirm",
                    "--start-over",
                    "--mark",
                    "answer"
                ])
                .is_err()
            );
        }
    }

    #[test]
    fn setup_ignores_no_legacy_token_environment() {
        assert!(
            !include_str!("cli.rs").contains("env::var(\"SOLSTONE_TOKEN\")"),
            "setup must not read SOLSTONE_TOKEN"
        );
    }

    struct CountingInput {
        bytes: std::io::Cursor<Vec<u8>>,
        reads: Arc<AtomicUsize>,
    }

    impl Read for CountingInput {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            self.bytes.read(buffer)
        }
    }

    #[test]
    fn setup_consumes_exactly_one_bounded_stdin_link() {
        let temp = tempfile::tempdir().unwrap();
        let mut output = Vec::new();
        let mut errors = Vec::new();
        let mut input = std::io::Cursor::new(vec![b'a'; 4097]);
        assert_eq!(
            cmd_setup(
                SetupOptions {
                    mark: Some("bramble quokka".into()),
                    stream_name: Some("host-a".into()),
                },
                paths(&temp),
                &mut input,
                &mut output,
                &mut errors,
            ),
            1
        );
        assert_eq!(
            String::from_utf8(errors).unwrap(),
            format!(
                "{}\n",
                if cfg!(feature = "spl2") {
                    text!("linux.pair.invalid")
                } else {
                    crate::journal_mark::setup_bad_link_line()
                }
            )
        );
        assert!(input.position() > 0);
        assert!(input.position() <= 4097);
    }

    #[test]
    fn keyed_pairing_state_errors_hide_internal_error_names() {
        for (error, message) in [
            (
                PrivateStateError::LockContended,
                text!("linux.pair.stopapp"),
            ),
            (
                PrivateStateError::MalformedCredential,
                text!("linux.pair.storage"),
            ),
        ] {
            let mut errors = Vec::new();
            assert_eq!(pairing_state_error(&mut errors, error), 1);
            assert_eq!(String::from_utf8(errors).unwrap().trim(), message);
        }
    }

    #[test]
    fn setup_lock_loser_does_not_consume_input_or_mutate_state() {
        let temp = tempfile::tempdir().unwrap();
        let config_root = temp.path().join("config");
        let lock = crate::private_link::PrivateStateLock::acquire(&config_root).unwrap();
        let reads = Arc::new(AtomicUsize::new(0));
        let mut input = CountingInput {
            bytes: std::io::Cursor::new(b"pair-secret".to_vec()),
            reads: reads.clone(),
        };
        let before = std::fs::read_dir(&config_root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        let mut errors = Vec::new();
        assert_eq!(
            cmd_setup(
                SetupOptions {
                    mark: None,
                    stream_name: Some("host-a".into()),
                },
                ConfigPaths {
                    base_dir: None,
                    config_dir: Some(config_root.clone()),
                },
                &mut input,
                &mut Vec::new(),
                &mut errors,
            ),
            1
        );
        assert_eq!(reads.load(Ordering::SeqCst), 0);
        assert_eq!(
            String::from_utf8(errors).unwrap(),
            "setup could not start because the solstone app is running. stop the solstone app first and try again. no input was consumed; app state, config, and private state are unchanged.\n"
        );
        let after = std::fs::read_dir(&config_root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        assert_eq!(after, before);
        drop(lock);
    }

    #[test]
    fn the_marker_turns_a_first_start_terminal_only() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(&temp);
        let resolved = crate::config::resolve_config_paths(&paths);
        std::fs::create_dir_all(&resolved.base_dir).unwrap();
        std::fs::write(resolved.desktop_capture_marker_path(), b"").unwrap();
        let (_lock, config, ..) =
            prepare_run_config_waiting(paths.clone(), Duration::ZERO).unwrap();
        assert!(!config.desktop_capture);
        assert!(!resolved.desktop_capture_marker_path().exists());
        assert!(
            !load_config(paths).config.desktop_capture,
            "recorded in the file"
        );
    }

    #[test]
    fn the_marker_never_changes_an_app_already_configured() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(&temp);
        let resolved = crate::config::resolve_config_paths(&paths);
        save_config(&Config {
            stream: "desk".into(),
            ..resolved.clone()
        })
        .unwrap();
        set_guided_field(&paths, "desktop_capture", serde_json::json!(true)).unwrap();
        std::fs::create_dir_all(&resolved.base_dir).unwrap();
        std::fs::write(resolved.desktop_capture_marker_path(), b"").unwrap();
        let (_lock, config, ..) = prepare_run_config_waiting(paths, Duration::ZERO).unwrap();
        assert!(config.desktop_capture);
        assert!(!resolved.desktop_capture_marker_path().exists());
    }

    #[test]
    fn a_second_copy_does_not_wait_past_its_limit() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(&temp);
        let (_first, ..) = prepare_run_config_waiting(paths.clone(), Duration::ZERO).unwrap();
        assert!(matches!(
            prepare_run_config_waiting(paths, Duration::ZERO),
            Err(crate::private_link::PrivateStateError::CaptureRootInUse)
        ));
    }

    #[cfg(feature = "full-tests")]
    #[test]
    fn a_daemon_starting_behind_a_cli_write_waits_and_loses_neither_write() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(&temp);
        let resolved = crate::config::resolve_config_paths(&paths);
        std::fs::create_dir_all(&resolved.base_dir).unwrap();
        std::fs::write(resolved.desktop_capture_marker_path(), b"").unwrap();
        let lock = crate::private_link::CaptureRootLock::try_acquire(&resolved.base_dir)
            .unwrap()
            .unwrap();
        let cli_paths = paths.clone();
        let cli = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            crate::config::set_guided_field(&cli_paths, "terminal", serde_json::Value::Bool(true))
                .unwrap();
            drop(lock);
        });
        let (_lock, config, ..) =
            prepare_run_config_waiting(paths, Duration::from_secs(20)).unwrap();
        cli.join().unwrap();
        assert!(config.terminal);
        assert!(!config.desktop_capture);
        assert!(!resolved.desktop_capture_marker_path().exists());
    }

    #[test]
    fn prepare_run_config_resets_prior_connected_facts_before_returning() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(&temp);
        let config = load_config(paths.clone()).config;
        let prior = SyncFacts {
            pending_confirmed: Some(0),
            link: Some(crate::private_link::LinkFactState {
                listener_ready: true,
                carrier_proven: true,
                observer_registered: true,
                ..Default::default()
            }),
            link_epoch: Some(ProcessEpoch::for_test(9)),
            ..Default::default()
        };
        save_facts(&config.state_dir(), &prior).unwrap();

        let (_lock, config, _, process_epoch, _) = prepare_run_config(paths).unwrap();
        let liveness = PrivateStateLock::try_probe(&config.config_dir).unwrap();
        assert_eq!(liveness, PrivateStateLockLiveness::LiveOwner);
        let current = load_facts_with_liveness(&config.state_dir(), liveness);
        assert_eq!(current.link_epoch, process_epoch);
        let link = current.link.unwrap();
        assert!(!link.pairing_required);
        assert!(!link.private_state_invalid);
        assert!(!link.config_sanitation_failed);
        assert!(!link.listener_ready);
        assert!(!link.carrier_proven);
        assert!(!link.observer_registered);
        assert!(!link.transport_unavailable);
        assert!(!link.terminal_revocation);
        assert!(!link.token_persistence_failure);
    }

    #[test]
    fn live_unready_owner_does_not_expose_prior_connected_facts() {
        let temp = tempfile::tempdir().unwrap();
        let paths = paths(&temp);
        let config = load_config(paths).config;
        save_facts(
            &config.state_dir(),
            &SyncFacts {
                pending_confirmed: Some(0),
                link: Some(crate::private_link::LinkFactState {
                    listener_ready: true,
                    carrier_proven: true,
                    observer_registered: true,
                    ..Default::default()
                }),
                link_epoch: Some(ProcessEpoch::for_test(8)),
                ..Default::default()
            },
        )
        .unwrap();
        let _lock = PrivateStateLock::acquire(&config.config_dir).unwrap();
        let liveness = PrivateStateLock::try_probe(&config.config_dir).unwrap();
        assert_eq!(liveness, PrivateStateLockLiveness::LiveOwnerNotReady);
        let facts = load_facts_with_liveness(&config.state_dir(), liveness);
        assert!(facts.link.is_none());
        assert!(!matches!(
            derive_health(&facts, 1_000.0, 600.0).state,
            crate::sync_health::HealthState::ListenerReady
                | crate::sync_health::HealthState::Syncing
                | crate::sync_health::HealthState::Waiting
                | crate::sync_health::HealthState::Connected
        ));
    }

    #[test]
    fn run_preparation_errors_have_distinct_owner_guidance() {
        let contention = run_preparation_error_guidance(&PrivateStateError::LockContended);
        let initialization =
            run_preparation_error_guidance(&PrivateStateError::HealthInitializationFailed);
        let generic = run_preparation_error_guidance(&PrivateStateError::BridgeUnavailable);
        assert_eq!(contention, "Linked private state is already in use");
        assert_eq!(
            initialization,
            "Startup could not continue because the solstone app could not clear the sync status from the previous run. Make sure the solstone app can write its local data, then try again."
        );
        assert_eq!(
            generic,
            "Startup could not continue because the solstone app could not safely prepare its local data. Make sure the solstone app can write its local data, then try again."
        );
        assert_ne!(contention, initialization);
        assert_ne!(generic, initialization);
    }

    #[tokio::test]
    async fn setup_surfaces_never_disclose_pair_material() {
        let temp = tempfile::tempdir().unwrap();
        let config_root = temp.path().join("config");
        let state_dir = temp.path().join("state");
        std::fs::create_dir_all(&config_root).unwrap();
        std::fs::create_dir_all(&state_dir).unwrap();

        let pair_count = Arc::new(AtomicUsize::new(0));
        struct RecordingPairer {
            count: Arc<AtomicUsize>,
            cred: spl_transport::credential::Credential,
        }
        impl crate::private_link::Pairer for RecordingPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                self.count.fetch_add(1, Ordering::SeqCst);
                let cred = self.cred.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        let mark = spl_core::mark::mark_from_jid(&cred.instance_id).unwrap();
        let spec = mark.to_render_spec();
        let mark_str = format!("{} {}", spec.words[0], spec.words[1]);

        let pairer = RecordingPairer {
            count: pair_count.clone(),
            cred,
        };

        let link = crate::private_link::DIRECT_PAIR_LINK_FOR_TEST;
        let mut input = std::io::Cursor::new(link.as_bytes());
        let mut output = Vec::new();
        let mut errors = Vec::new();

        let status = dispatch_setup_with_pairer_for_test(
            &pairer,
            &config_root,
            &state_dir,
            "desktop",
            Some(&mark_str),
            &mut input,
            &mut output,
            &mut errors,
        )
        .await;

        assert_eq!(status, 0);
        assert_eq!(pair_count.load(Ordering::SeqCst), 1);
        let surfaces = format!(
            "{}{}",
            String::from_utf8(output).unwrap(),
            String::from_utf8(errors).unwrap()
        );
        assert!(!surfaces.contains(link.trim()));
    }

    #[tokio::test]
    async fn setup_sanitation_failure_reads_stdin() {
        let temp = tempfile::tempdir().unwrap();
        let config_root = temp.path().join("config");
        let state_dir = temp.path().join("state");
        std::fs::create_dir_all(&config_root).unwrap();
        std::fs::create_dir_all(&state_dir).unwrap();

        let config_file_as_dir = config_root.join("config.json");
        std::fs::create_dir_all(&config_file_as_dir).unwrap();

        let reads = Arc::new(AtomicUsize::new(0));
        let mut input = CountingInput {
            bytes: std::io::Cursor::new(
                crate::private_link::DIRECT_PAIR_LINK_FOR_TEST
                    .as_bytes()
                    .to_vec(),
            ),
            reads: reads.clone(),
        };

        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        let mark = spl_core::mark::mark_from_jid(&cred.instance_id).unwrap();
        let spec = mark.to_render_spec();
        let mark_str = format!("{} {}", spec.words[0], spec.words[1]);

        let mut output = Vec::new();
        let mut errors = Vec::new();

        let status = dispatch_setup_with_pairer_for_test(
            &DirectPairer(cred),
            &config_root,
            &state_dir,
            "desktop",
            Some(&mark_str),
            &mut input,
            &mut output,
            &mut errors,
        )
        .await;

        assert_eq!(status, 1);
        assert!(reads.load(Ordering::SeqCst) > 0);
        let errors = String::from_utf8(errors).unwrap();
        assert!(errors.contains("config update error:"));
        let out = String::from_utf8(output).unwrap();
        assert!(!out.contains("paired."));
        assert!(!config_root.join("credentials.json").exists());
    }

    #[test]
    fn setup_source_policy_uses_private_link_and_excludes_legacy_registration() {
        let source = include_str!("cli.rs");
        assert!(source.contains("setup_with_stream("));
        assert!(!source.contains(&["UploadClient", "::new("].concat()));
        assert!(!source.contains(&["/app/devices", "/register"].concat()));
        assert!(!source.contains(&[".bearer_", "auth("].concat()));
    }

    struct ScriptedPrompt {
        inputs: std::collections::VecDeque<io::Result<String>>,
        output: String,
    }
    impl ScriptedPrompt {
        fn new(values: &[&str]) -> Self {
            Self {
                inputs: values.iter().map(|value| Ok((*value).into())).collect(),
                output: String::new(),
            }
        }
    }
    impl PromptIo for ScriptedPrompt {
        fn read_line(&mut self, prompt: &str) -> io::Result<String> {
            self.output.push_str(prompt);
            self.inputs.pop_front().expect("scripted input exhausted")
        }
        fn write_line(&mut self, line: &str) -> io::Result<()> {
            self.output.push_str(line);
            self.output.push('\n');
            Ok(())
        }
    }
    fn settings_config(t: &tempfile::TempDir) {
        let mut config = load_config(paths(t)).config;
        config.stream = "strm".into();
        config.segment_interval = 120;
        save_config(&config).unwrap();
    }
    fn run_settings(t: &tempfile::TempDir, inputs: &[&str]) -> (Config, String) {
        settings_config(t);
        let mut prompt = ScriptedPrompt::new(inputs);
        assert_eq!(cmd_settings(paths(t), &mut prompt), 0);
        (load_config(paths(t)).config, prompt.output)
    }

    // An independent writer can save while the prompts are open. Enter leaves
    // that key alone, and the final save keeps the independent value.
    #[test]
    fn settings_enter_preserves_an_independent_save_during_the_prompt() {
        fn sparse(t: &tempfile::TempDir) {
            let config_dir = t.path().join("config");
            fs::create_dir_all(&config_dir).unwrap();
            fs::write(
                config_dir.join("config.json"),
                "{\n  \"config_version\": 2\n}\n",
            )
            .unwrap();
        }
        enum IndependentSave {
            DrawCursor,
            PanelIconOffer,
            ActivityOnly,
        }
        struct InterleavingPrompt {
            paths: ConfigPaths,
            trigger: &'static str,
            action: Option<IndependentSave>,
            output: String,
        }
        impl InterleavingPrompt {
            fn save_independent(kind: IndependentSave, paths: &ConfigPaths) {
                match kind {
                    IndependentSave::DrawCursor => {
                        set_guided_field(paths, "draw_cursor", serde_json::json!(false)).unwrap();
                    }
                    IndependentSave::PanelIconOffer => {
                        set_panel_icon_offer(paths, false).unwrap();
                    }
                    IndependentSave::ActivityOnly => {
                        set_guided_field(paths, "activity_only", serde_json::json!(true)).unwrap();
                    }
                }
            }
        }
        impl PromptIo for InterleavingPrompt {
            fn read_line(&mut self, prompt: &str) -> io::Result<String> {
                self.output.push_str(prompt);
                if prompt.contains(self.trigger)
                    && let Some(action) = self.action.take()
                {
                    Self::save_independent(action, &self.paths);
                }
                Ok(String::new())
            }
            fn write_line(&mut self, line: &str) -> io::Result<()> {
                self.output.push_str(line);
                self.output.push('\n');
                Ok(())
            }
        }
        fn saved(t: &tempfile::TempDir) -> serde_json::Map<String, serde_json::Value> {
            let text = fs::read_to_string(t.path().join("config/config.json")).unwrap();
            serde_json::from_str::<serde_json::Value>(&text)
                .unwrap()
                .as_object()
                .unwrap()
                .clone()
        }

        let t = tempfile::tempdir().unwrap();
        sparse(&t);
        let config_paths = paths(&t);
        let mut prompt = InterleavingPrompt {
            paths: config_paths.clone(),
            trigger: "Draw cursor",
            action: Some(IndependentSave::DrawCursor),
            output: String::new(),
        };
        assert_eq!(cmd_settings(config_paths, &mut prompt), 0);
        let map = saved(&t);
        assert_eq!(map.get("draw_cursor"), Some(&serde_json::json!(false)));
        for key in [
            "start_paused",
            "segment_interval",
            "panel_icon_offer",
            "activity_only",
        ] {
            assert!(map.get(key).is_none(), "enter wrote {key}");
        }

        let t = tempfile::tempdir().unwrap();
        sparse(&t);
        let config_paths = paths(&t);
        let mut prompt = InterleavingPrompt {
            paths: config_paths.clone(),
            trigger: "Draw cursor",
            action: Some(IndependentSave::PanelIconOffer),
            output: String::new(),
        };
        assert_eq!(cmd_settings(config_paths, &mut prompt), 0);
        let map = saved(&t);
        assert_eq!(map.get("panel_icon_offer"), Some(&serde_json::json!(false)));
        for key in [
            "draw_cursor",
            "start_paused",
            "segment_interval",
            "activity_only",
        ] {
            assert!(map.get(key).is_none(), "enter wrote {key}");
        }

        let t = tempfile::tempdir().unwrap();
        sparse(&t);
        let config_paths = paths(&t);
        let mut prompt = InterleavingPrompt {
            paths: config_paths.clone(),
            trigger: "Draw cursor",
            action: Some(IndependentSave::ActivityOnly),
            output: String::new(),
        };
        assert_eq!(cmd_settings(config_paths, &mut prompt), 0);
        let map = saved(&t);
        assert_eq!(map.get("activity_only"), Some(&serde_json::json!(true)));
        for key in [
            "draw_cursor",
            "start_paused",
            "segment_interval",
            "panel_icon_offer",
        ] {
            assert!(map.get(key).is_none(), "enter wrote {key}");
        }
    }

    // tests/test_cli.py::test_cmd_settings_enter_keeps_all
    #[test]
    fn settings_enter_keeps_all() {
        let t = tempfile::tempdir().unwrap();
        let (config, _) = run_settings(&t, &["", "", ""]);
        assert_eq!(
            (
                config.draw_cursor,
                config.start_paused,
                config.segment_interval,
            ),
            (true, false, 120)
        );
        assert_eq!(config.stream, "strm");
    }

    #[test]
    fn settings_enter_on_a_sparse_current_file_writes_nothing() {
        let t = tempfile::tempdir().unwrap();
        let config_dir = t.path().join("config");
        fs::create_dir_all(&config_dir).unwrap();
        fs::write(
            config_dir.join("config.json"),
            "{\n  \"config_version\": 2\n}\n",
        )
        .unwrap();
        let mut prompt = ScriptedPrompt::new(&["", "", ""]);
        assert_eq!(cmd_settings(paths(&t), &mut prompt), 0);
        let text = fs::read_to_string(config_dir.join("config.json")).unwrap();
        let val: serde_json::Value = serde_json::from_str(&text).unwrap();
        let map = val.as_object().unwrap();
        assert_eq!(map.get("config_version"), Some(&serde_json::Value::from(2)));
        for key in [
            "stream",
            "segment_interval",
            "sync_retry_delays",
            "sync_max_retries",
            "sync_stale_threshold",
            "draw_cursor",
            "start_paused",
            "panel_icon_offer",
            "activity_only",
        ] {
            assert!(map.get(key).is_none(), "key {key} was written");
        }
        let reloaded = load_config(paths(&t)).config;
        assert!(reloaded.draw_cursor);
        assert!(!reloaded.start_paused);
        assert_eq!(reloaded.segment_interval, 300);
    }

    #[test]
    fn settings_typed_default_saves_that_field() {
        for (inputs, expected_key, expected_val) in [
            (&["y", "", ""][..], "draw_cursor", serde_json::json!(true)),
            (&["", "n", ""][..], "start_paused", serde_json::json!(false)),
            (
                &["", "", "300"][..],
                "segment_interval",
                serde_json::json!(300),
            ),
        ] {
            let t = tempfile::tempdir().unwrap();
            let config_dir = t.path().join("config");
            fs::create_dir_all(&config_dir).unwrap();
            fs::write(
                config_dir.join("config.json"),
                "{\n  \"config_version\": 2\n}\n",
            )
            .unwrap();
            let mut prompt = ScriptedPrompt::new(inputs);
            assert_eq!(cmd_settings(paths(&t), &mut prompt), 0);
            let text = fs::read_to_string(config_dir.join("config.json")).unwrap();
            let val: serde_json::Value = serde_json::from_str(&text).unwrap();
            let map = val.as_object().unwrap();
            assert_eq!(map.get(expected_key), Some(&expected_val));
            for other in ["draw_cursor", "start_paused", "segment_interval"] {
                if other != expected_key {
                    assert!(
                        map.get(other).is_none(),
                        "unprompted key {other} was written"
                    );
                }
            }
            let reloaded = load_config(paths(&t)).config;
            match expected_key {
                "draw_cursor" => assert!(reloaded.draw_cursor),
                "start_paused" => assert!(!reloaded.start_paused),
                "segment_interval" => assert_eq!(reloaded.segment_interval, 300),
                _ => unreachable!(),
            }
        }
    }

    // tests/test_cli.py::test_cmd_settings_toggles_bool
    #[test]
    fn settings_toggles_bool() {
        let t = tempfile::tempdir().unwrap();
        assert!(!run_settings(&t, &["n", "", ""]).0.draw_cursor);
    }

    // tests/test_cli.py::test_cmd_settings_retention_semantics
    #[test]
    fn settings_omits_retention_prompt_and_strips_key() {
        let t = tempfile::tempdir().unwrap();
        let (config, output) = run_settings(&t, &["", "", ""]);
        assert!(!output.contains("retention"));
        assert!(!output.contains("Retention"));
        let disk_text = fs::read_to_string(config.config_path()).unwrap();
        assert!(!disk_text.contains("cache_retention_days"));
    }

    // prompt failure leaves the persisted settings unchanged.
    #[test]
    fn settings_prompt_failure_does_not_save() {
        let t = tempfile::tempdir().unwrap();
        settings_config(&t);
        let mut prompt = ScriptedPrompt {
            inputs: [Ok("n".into()), Err(io::Error::other("boom"))].into(),
            output: String::new(),
        };
        assert_eq!(cmd_settings(paths(&t), &mut prompt), 1);
        assert!(load_config(paths(&t)).config.draw_cursor);
    }

    struct StatusRunner(Option<&'static str>);
    impl Runner for StatusRunner {
        fn which(&self, _: &str) -> Option<String> {
            self.0.map(|_| "/usr/bin/systemctl".into())
        }
        fn run(
            &self,
            _: &str,
            _: &[&str],
            _: Duration,
            _: &HashMap<String, String>,
        ) -> io::Result<Output> {
            Ok(Output {
                success: true,
                stdout: self.0.unwrap_or_default().into(),
            })
        }
    }

    fn status_config(t: &tempfile::TempDir) -> Config {
        let mut config = load_config(paths(t)).config;
        config.stream = "test-stream".into();
        save_config(&config).unwrap();
        // These fixtures model a configured observer, which is a paired one. The link line
        // is presence-only, so the bytes never have to be a real credential.
        fs::write(config.config_dir.join("credentials.json"), "{}").unwrap();
        config
    }

    // tests/test_cli.py::test_cmd_status_prints_sync_health
    #[test]
    fn status_prints_sync_health_and_exact_layout() {
        use crate::sync_health::{ErrorType, SyncFacts, save_facts};
        let t = tempfile::tempdir().unwrap();
        let config = status_config(&t);
        // Keep the exact output independent of the host's live logind session.
        crate::config::set_owner_switch(&paths(&t), crate::config::OwnerSwitch::Screen, false)
            .unwrap();
        save_facts(
            &config.state_dir(),
            &SyncFacts {
                last_error_class: Some(ErrorType::Transient),
                last_successful_contact: Some(1.0),
                ..Default::default()
            },
        )
        .unwrap();
        let mut out = Vec::new();
        assert_eq!(
            cmd_status(paths(&t), &StatusRunner(Some("active\n")), &mut out),
            0
        );
        let browser = if crate::browser::ENABLED {
            "browser: the solstone app is not running\n"
        } else {
            ""
        };
        let journal_row = crate::journal_mark::journal_status_row(&config.config_dir);
        let desktop_off = text!("linux.terminal.control.screenoffstatus");
        let expected = format!(
            "config: {}\n{journal_row}\njournal version: unknown\nstream: test-stream\n\ncache:  {}\n        0 segments across 0 days, 0.0 MB\nsync: offline; held on this device; will retry\n{browser}terminal: off\n{desktop_off}\n\nservice: active\n",
            config.config_path().display(),
            config.captures_dir().display()
        );
        assert_eq!(String::from_utf8(out).unwrap(), expected);
    }

    #[test]
    fn status_preserves_explicit_paths_against_manager_environment() {
        struct ManagerAndServiceRunner {
            xdg_config_home: std::path::PathBuf,
            show_env_calls: AtomicUsize,
        }

        impl Runner for ManagerAndServiceRunner {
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
                if args == ["--user", "show-environment"] {
                    self.show_env_calls.fetch_add(1, Ordering::SeqCst);
                    return Ok(Output {
                        success: true,
                        stdout: format!("XDG_CONFIG_HOME={}\n", self.xdg_config_home.display()),
                    });
                }
                if args == ["--user", "is-active", "solstone-linux.service"] {
                    return Ok(Output {
                        success: true,
                        stdout: "active\n".into(),
                    });
                }
                Err(io::Error::other("unexpected systemctl invocation"))
            }
        }

        let t = tempfile::tempdir().unwrap();
        let explicit_paths = paths(&t);
        let config_dir = t.path().join("config");
        let base_dir = t.path().join("data");
        fs::create_dir_all(&config_dir).unwrap();
        fs::write(
            config_dir.join("config.json"),
            r#"{"stream":"test-stream","terminal":true,"desktop_capture":false}"#,
        )
        .unwrap();
        fs::write(config_dir.join("credentials.json"), "{}").unwrap();
        fs::create_dir_all(base_dir.join("captures/20261108/_tmux/101500.incomplete")).unwrap();

        let other_xdg = t.path().join("manager-xdg");
        fs::create_dir_all(other_xdg.join("solstone-linux")).unwrap();
        fs::write(
            other_xdg.join("solstone-linux/config.json"),
            r#"{"terminal":false}"#,
        )
        .unwrap();

        let runner = ManagerAndServiceRunner {
            xdg_config_home: other_xdg,
            show_env_calls: AtomicUsize::new(0),
        };
        let mut out = Vec::new();
        assert_eq!(cmd_status(explicit_paths, &runner, &mut out), 0);
        assert_eq!(runner.show_env_calls.load(Ordering::SeqCst), 0);

        let rendered = String::from_utf8(out).unwrap();
        let held = count_line("linux.terminal.control.segmentsheldcount", 1);
        let desktop_off = text!("linux.terminal.control.screenoffstatus");
        let service_active = message!("linux.cli.servicex", "value1" => "active");
        let expected_tail = format!("terminal: on\n{desktop_off}\n{service_active}\n");
        assert!(
            !rendered.contains(&held),
            "status should omit held segments:\n{rendered}"
        );
        assert!(
            rendered.ends_with(&expected_tail),
            "expected tail:\n{expected_tail}\nactual output:\n{rendered}"
        );
    }

    #[test]
    fn status_omits_quarantine_line() {
        let t = tempfile::tempdir().unwrap();
        let config = status_config(&t);
        let failed = config
            .captures_dir()
            .join("20260101/test-stream/120000_300.failed");
        fs::create_dir_all(&failed).unwrap();
        fs::write(failed.join("audio.flac"), b"x").unwrap();
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out = String::from_utf8(out).unwrap();
        assert!(
            !out.contains("Held:"),
            "status should omit quarantine line:\n{out}"
        );
        assert!(!out.contains("service:"));
    }

    // tests/test_cli.py::test_cmd_status_handles_corrupt_config
    #[test]
    fn status_handles_corrupt_config() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("config")).unwrap();
        fs::write(t.path().join("config/config.json"), "[]").unwrap();
        fs::write(t.path().join("config/credentials.json"), "{}").unwrap();
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        assert!(
            String::from_utf8(out)
                .unwrap()
                .contains(crate::journal_mark::mark_unavailable_line())
        );
    }

    // the link line reports the link that exists, so it cannot contradict a sync line
    // telling the owner to pair. This is the upgrade shape — config present, never paired.
    #[test]
    fn status_reports_an_absent_link_as_not_paired() {
        let t = tempfile::tempdir().unwrap();
        let mut config = load_config(paths(&t)).config;
        config.stream = "test-stream".into();
        save_config(&config).unwrap();
        assert!(!config.config_dir.join("credentials.json").exists());
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains(crate::journal_mark::journal_row_not_paired()));
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    #[test]
    fn status_reports_keyed_confirmed_held_and_vacant_slots() {
        let t = tempfile::tempdir().unwrap();
        let mut config = load_config(paths(&t)).config;
        config.stream = "test-stream".into();
        save_config(&config).unwrap();
        fs::create_dir_all(config.state_dir()).unwrap();
        let cred_path = config.config_dir.join("credentials.json");

        // Held (Approved, not Confirmed), with a stored journal version already seeded
        // so we prove Held does not report the saved version.
        let lock = crate::private_link::PrivateStateLock::acquire(&config.config_dir).unwrap();
        crate::private_link::persistent::fixture(&lock, false);
        drop(lock);
        let held_cred = match crate::private_link::read_disk_credential(&config.config_dir).unwrap()
        {
            crate::private_link::DiskCredential::KeyedHeld(cred) => cred,
            _ => panic!("expected KeyedHeld"),
        };
        let held_id_key = crate::private_link::journal_identity_key(&held_cred);
        crate::sync_health::save_paired_journal_version_guarded(
            &config.state_dir(),
            &held_id_key,
            "2.0.99",
            None,
            &crate::private_file::NoWriteFault,
            &|| true,
        )
        .unwrap();
        assert!(crate::private_link::pairing_present(&config.config_dir));
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains(crate::journal_mark::journal_row_waiting()));
        assert!(out.contains(text!("linux.shared.health.unknown")));
        assert!(!out.contains("2.0.99"));

        // Confirmed with saved journal version.
        fs::remove_file(&cred_path).unwrap();
        let lock = crate::private_link::PrivateStateLock::acquire(&config.config_dir).unwrap();
        crate::private_link::persistent::fixture(&lock, true);
        drop(lock);
        let (id_key, _) =
            crate::private_link::current_identity_and_pairing_from_config(&config.config_dir);
        crate::sync_health::save_paired_journal_version_guarded(
            &config.state_dir(),
            id_key.as_deref().unwrap(),
            "2.0.99",
            None,
            &crate::private_file::NoWriteFault,
            &|| true,
        )
        .unwrap();
        assert!(crate::private_link::pairing_present(&config.config_dir));
        let folders_paired = crate::folders::read_disk_document(
            &config.state_dir().join("folders"),
            t.path().to_path_buf(),
            crate::private_link::pairing_present(&config.config_dir),
        );
        assert!(folders_paired.paired);
        assert_eq!(
            folders_paired.facets_state,
            crate::folders::FacetsAvailability::Offline
        );
        assert!(folders_paired.folders.is_empty());
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out = String::from_utf8(out).unwrap();
        assert!(!out.contains(crate::journal_mark::journal_row_not_paired()));
        assert!(!out.contains(crate::journal_mark::mark_unavailable_line()));
        assert!(out.contains("2.0.99"));

        // Invalid keyed checksum must not surface the saved journal version.
        fs::write(&cred_path, br#"{"spl2":"Vacant","checksum":[0]}"#).unwrap();
        assert!(crate::private_link::pairing_present(&config.config_dir));
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains(crate::journal_mark::mark_unavailable_line()));
        assert!(out.contains(text!("linux.shared.health.unknown")));
        assert!(!out.contains("2.0.99"));

        // Vacant keyed slot.
        let vacant_sum = serde_json::to_string(&spl_core::ca::sha256(b"\"Vacant\"")).unwrap();
        fs::write(
            &cred_path,
            format!(r#"{{"spl2":"Vacant","checksum":{vacant_sum}}}"#),
        )
        .unwrap();
        assert!(!crate::private_link::pairing_present(&config.config_dir));
        let folders_vacant = crate::folders::read_disk_document(
            &config.state_dir().join("folders"),
            t.path().to_path_buf(),
            crate::private_link::pairing_present(&config.config_dir),
        );
        assert!(!folders_vacant.paired);
        assert_eq!(
            folders_vacant.facets_state,
            crate::folders::FacetsAvailability::Unpaired
        );
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains(crate::journal_mark::journal_row_not_paired()));
        assert!(!out.contains("2.0.99"));
    }

    #[test]
    fn status_never_surfaces_discarded_legacy_values() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("config")).unwrap();
        fs::write(
            t.path().join("config/config.json"),
            r#"{
                "server_url":{"secret":"STATUS-URL-SENTINEL"},
                "key":["STATUS-KEY-SENTINEL"],
                "chat_bridge_enabled":{"secret":"STATUS-CHAT-SENTINEL"},
                "stream":"desktop"
            }"#,
        )
        .and_then(|()| fs::write(t.path().join("config/credentials.json"), "{}"))
        .unwrap();
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains(crate::journal_mark::mark_unavailable_line()));
        for sentinel in [
            "STATUS-URL-SENTINEL",
            "STATUS-KEY-SENTINEL",
            "STATUS-CHAT-SENTINEL",
        ] {
            assert!(!out.contains(sentinel));
        }
    }

    #[test]
    fn escape_display_version_cleans_dangerous_formatting() {
        assert_eq!(escape_display_version("1.4.0"), "1.4.0");
        assert_eq!(escape_display_version("\x1b[31m1.4.0\x1b[0m"), "1.4.0");
        assert_eq!(escape_display_version("1.4.0\r\n"), "1.4.0");
        assert_eq!(escape_display_version("1.4.0\x07\x08"), "1.4.0");
    }

    #[test]
    fn status_journal_version_rendering_states() {
        use spl_transport::credential::Credential;

        let t = tempfile::tempdir().unwrap();
        let config = status_config(&t);
        let _ = fs::remove_file(config.config_dir.join("credentials.json"));

        // 1. Unpaired -> no journal version line
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains(crate::journal_mark::journal_row_not_paired()));
        assert!(!out_str.contains("journal version:"));

        // Set up credential
        let cred = Credential {
            instance_id: "inst-42".to_string(),
            ca_fp_prefix: vec![0xaa, 0xbb],
            endpoints: vec![],
            local_endpoints: None,
            client_cert_pem: String::new(),
            client_key_pem: String::new(),
            ca_chain_pem: vec![],
            home_label: "home".into(),
            home_attestation: None,
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };
        crate::private_link::persist_credential(&config.config_dir, &cred).unwrap();
        let identity_key = crate::private_link::journal_identity_key(&cred);

        // 2. Paired but no paired_journal.json -> "journal version: unknown"
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains(&crate::journal_mark::journal_status_row(&config.config_dir)));
        assert!(out_str.contains("journal version: unknown"));

        // Save version in paired_journal.json
        crate::sync_health::save_paired_journal_version(
            &config.state_dir(),
            &identity_key,
            "1.4.0",
            None,
        )
        .unwrap();

        // 3. Paired, cached (no live carrier) -> "journal version: 1.4.0 (last known)"
        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains("journal version: 1.4.0 (last known)"));

        // 4. Paired, live owner + carrier_proven but NOT yet journal_version_observed -> still "(last known)"
        let mut state_lock =
            crate::private_link::PrivateStateLock::acquire(&config.config_dir).unwrap();
        state_lock.mark_ready().unwrap();
        let facts = SyncFacts {
            link: Some(crate::private_link::LinkFactState {
                carrier_proven: true,
                journal_version_observed: false,
                ..Default::default()
            }),
            link_epoch: Some(crate::sync_health::ProcessEpoch::for_test(1)),
            ..Default::default()
        };
        crate::sync_health::save_facts(&config.state_dir(), &facts).unwrap();

        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains("journal version: 1.4.0 (last known)"));

        // 5. Paired, live owner + journal_version_observed -> "journal version: 1.4.0" (current)
        let facts_observed = SyncFacts {
            link: Some(crate::private_link::LinkFactState {
                carrier_proven: true,
                journal_version_observed: true,
                ..Default::default()
            }),
            link_epoch: Some(crate::sync_health::ProcessEpoch::for_test(1)),
            ..Default::default()
        };
        crate::sync_health::save_facts(&config.state_dir(), &facts_observed).unwrap();

        let mut out = Vec::new();
        assert_eq!(cmd_status(paths(&t), &StatusRunner(None), &mut out), 0);
        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains("journal version: 1.4.0"));
        assert!(!out_str.contains("(last known)"));
    }

    #[tokio::test]
    async fn setup_pairing_clears_stale_paired_journal_sidecar() {
        use spl_transport::credential::Credential;

        let t = tempfile::tempdir().unwrap();
        let config = status_config(&t);
        let mut cred = Credential {
            instance_id: "01234567-89ab-cdef-0123-456789abcdef".to_string(),
            ca_fp_prefix: vec![0xaa, 0xbb],
            endpoints: vec![],
            local_endpoints: None,
            client_cert_pem: String::new(),
            client_key_pem: String::new(),
            ca_chain_pem: vec![],
            home_label: "home".into(),
            home_attestation: None,
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };
        let with_ca = crate::journal_mark::sample_credential(
            "01234567-89ab-cdef-0123-456789abcdef",
            "ca-source",
        );
        cred.instance_id = with_ca.instance_id;
        cred.ca_chain_pem = with_ca.ca_chain_pem;
        cred.ca_fp_prefix = with_ca.ca_fp_prefix;
        crate::private_link::persist_credential(&config.config_dir, &cred).unwrap();
        let identity_key = crate::private_link::journal_identity_key(&cred);

        // Populate stale paired_journal.json
        crate::sync_health::save_paired_journal_version(
            &config.state_dir(),
            &identity_key,
            "1.2.0",
            None,
        )
        .unwrap();
        assert!(crate::sync_health::load_paired_journal_version(&config.state_dir()).is_some());

        struct DirectPairer(Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                Box::pin(async move { Ok(self.0.clone()) })
            }
        }

        let mark = spl_core::mark::mark_from_jid(&cred.instance_id)
            .expect("test jid must resolve to a mark");
        let spec = mark.to_render_spec();
        let expected_mark = format!("{} {}", spec.words[0], spec.words[1]);

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = dispatch_setup_with_pairer_for_test(
            &DirectPairer(cred.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some(&expected_mark),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            &mut out,
            &mut err,
        )
        .await;
        assert_eq!(status, 0);

        // After successful pairing, paired_journal.json MUST have been deleted
        assert!(crate::sync_health::load_paired_journal_version(&config.state_dir()).is_none());
    }

    #[tokio::test]
    async fn setup_pairing_with_matching_mark_confirms_successfully() {
        use spl_transport::credential::Credential;

        let t = tempfile::tempdir().unwrap();
        let config = status_config(&t);
        let _ = fs::remove_file(config.config_dir.join("credentials.json"));
        let mut cred = Credential {
            instance_id: "01234567-89ab-cdef-0123-456789abcdef".to_string(),
            ca_fp_prefix: vec![0xaa, 0xbb],
            endpoints: vec![],
            local_endpoints: None,
            client_cert_pem: String::new(),
            client_key_pem: String::new(),
            ca_chain_pem: vec![],
            home_label: "home".into(),
            home_attestation: None,
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        };
        let with_ca = crate::journal_mark::sample_credential(
            "01234567-89ab-cdef-0123-456789abcdef",
            "ca-source",
        );
        cred.instance_id = with_ca.instance_id;
        cred.ca_chain_pem = with_ca.ca_chain_pem;
        cred.ca_fp_prefix = with_ca.ca_fp_prefix;
        let mark = spl_core::mark::mark_from_jid(&cred.instance_id)
            .expect("test jid must resolve to a mark");
        let spec = mark.to_render_spec();
        let expected_mark = format!("{} {}", spec.words[0], spec.words[1]);

        struct DirectPairer(Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                Box::pin(async move { Ok(self.0.clone()) })
            }
        }

        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = dispatch_setup_with_pairer_for_test(
            &DirectPairer(cred.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some(&expected_mark),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            &mut out,
            &mut err,
        )
        .await;
        assert_eq!(status, 0);

        let out_str = String::from_utf8(out).unwrap();
        assert_eq!(
            out_str,
            format!("{}\n", crate::journal_mark::success_line()),
            "setup success output should match exact success line: {out_str}"
        );
        assert!(!out_str.contains("Paste the pair link"));
        assert!(!out_str.contains("check it matches"));
    }

    #[tokio::test]
    async fn setup_no_retires_the_new_cert() {
        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);
        let _ = fs::remove_file(config.config_dir.join("credentials.json"));

        let peer = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred = peer.credential();

        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        tty_peer.write_all(b"no\n").unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();

        let res = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &DirectPairer(cred.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;

        let status = render_setup_result(res, &mut out, &mut err);
        assert_eq!(status, 1);
        assert!(!config.config_dir.join("credentials.json").exists());

        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains(crate::journal_mark::not_paired()));
        assert!(out_str.contains(crate::journal_mark::mismatch_body()));

        let hex = spl_core::ca::sha256_hex(peer.client_der());
        let requests = peer.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].path,
            format!("/app/network/api/clients/sha256:{hex}")
        );
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn setup_cancel_retires_the_new_cert() {
        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);
        let _ = fs::remove_file(config.config_dir.join("credentials.json"));

        let peer = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let mut cred = peer.credential();
        cred.instance_id = "invalid-jid".into();
        cred.ca_chain_pem = Vec::new();

        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        tty_peer.write_all(b"cancel\n").unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();

        let res = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &DirectPairer(cred.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;

        let status = render_setup_result(res, &mut out, &mut err);
        assert_eq!(status, 1);
        assert!(!config.config_dir.join("credentials.json").exists());

        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains(crate::journal_mark::cancel_line()));

        let hex = spl_core::ca::sha256_hex(peer.client_der());
        let requests = peer.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].path,
            format!("/app/network/api/clients/sha256:{hex}")
        );
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn setup_mark_mismatch_retires_the_new_cert() {
        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);
        let _ = fs::remove_file(config.config_dir.join("credentials.json"));

        let peer = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred = peer.credential();

        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        let mut out = Vec::new();
        let mut err = Vec::new();

        let status = dispatch_setup_with_pairer_for_test(
            &DirectPairer(cred.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("wrong words"),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            &mut out,
            &mut err,
        )
        .await;

        assert_eq!(status, 1);
        assert!(!config.config_dir.join("credentials.json").exists());

        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains(crate::journal_mark::not_paired()));
        assert!(out_str.contains(crate::journal_mark::mark_mismatch_line()));

        let hex = spl_core::ca::sha256_hex(peer.client_der());
        let requests = peer.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].path,
            format!("/app/network/api/clients/sha256:{hex}")
        );
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn setup_unverifiable_mark_retires_and_saves_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);
        let _ = fs::remove_file(config.config_dir.join("credentials.json"));

        let peer = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let mut cred = peer.credential();
        cred.instance_id = "invalid-jid".into();
        cred.ca_chain_pem = Vec::new();

        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        let mut out = Vec::new();
        let mut err = Vec::new();

        let status = dispatch_setup_with_pairer_for_test(
            &DirectPairer(cred.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("bramble quokka"),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            &mut out,
            &mut err,
        )
        .await;

        assert_eq!(status, 1);
        assert!(!config.config_dir.join("credentials.json").exists());

        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains("couldn't verify."));
        assert!(out_str.contains(crate::journal_mark::setup_unverifiable_line()));

        let hex = spl_core::ca::sha256_hex(peer.client_der());
        let requests = peer.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].path,
            format!("/app/network/api/clients/sha256:{hex}")
        );
        peer.shutdown().await;
    }

    #[tokio::test]
    async fn refusing_a_new_link_keeps_a_confirmed_pairing_and_says_so() {
        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        use crate::journal_mark::{
            couldnt_verify, mark_words_wrong_line, pairing_kept_line, pairing_kept_stopped_line,
        };
        // (typed answer, given mark words, new link's mark readable, expected lines)
        type RefusalCase<'a> = (&'a [u8], Option<&'a str>, bool, &'a [&'a str]);
        let cases: [RefusalCase; 4] = [
            (b"no\n", None, true, &[pairing_kept_line()]),
            (b"cancel\n", None, false, &[pairing_kept_stopped_line()]),
            (
                b"",
                Some("wrong words"),
                true,
                &[mark_words_wrong_line(), pairing_kept_line()],
            ),
            (
                b"",
                Some("wrong words"),
                false,
                &[couldnt_verify(), pairing_kept_line()],
            ),
        ];
        for (answer, mark, readable, expected) in cases {
            let temp = tempfile::tempdir().unwrap();
            let config = status_config(&temp);
            let cred_x = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-x-pem");
            crate::private_link::persist_credential(&config.config_dir, &cred_x).unwrap();
            let id_x = crate::private_link::compute_pairing_id(&cred_x.client_cert_pem);
            crate::journal_mark::write_pairing_answer(&config.config_dir, &id_x).unwrap();
            let cred_bytes_before = fs::read(config.config_dir.join("credentials.json")).unwrap();

            let peer_y = crate::private_link_test_peer::PrivateLinkPeer::start().await;
            let mut cred_y = peer_y.credential();
            if !readable {
                cred_y.instance_id = "invalid-jid".into();
                cred_y.ca_chain_pem = Vec::new();
            }
            let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
            tty_peer.write_all(answer).unwrap();

            let res = crate::private_link::setup_with_pairer_and_stream_with_fault(
                &DirectPairer(cred_y),
                &config.config_dir,
                &config.state_dir(),
                "desktop",
                Some("desktop"),
                mark,
                Some(tty_child.as_fd()),
                std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
                None,
                None,
            )
            .await;

            let (mut out, mut err) = (Vec::new(), Vec::new());
            assert_eq!(render_setup_result(res, &mut out, &mut err), 1);
            let expected = expected.join("\n") + "\n";
            assert_eq!(String::from_utf8(out).unwrap(), expected);
            assert_eq!(
                fs::read(config.config_dir.join("credentials.json")).unwrap(),
                cred_bytes_before
            );
            assert!(crate::journal_mark::is_pairing_confirmed(
                &config.config_dir,
                &id_x
            ));
            assert_eq!(peer_y.requests()[0].method, "DELETE");
            peer_y.shutdown().await;
        }
    }

    #[tokio::test]
    async fn setup_walk_away_keeps_a_confirmed_pairing() {
        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);

        let cred_x = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-x-pem");
        crate::private_link::persist_credential(&config.config_dir, &cred_x).unwrap();
        let id_x = crate::private_link::compute_pairing_id(&cred_x.client_cert_pem);
        crate::journal_mark::write_pairing_answer(&config.config_dir, &id_x).unwrap();

        let cred_bytes_before = fs::read(config.config_dir.join("credentials.json")).unwrap();
        let config_bytes_before = fs::read(config.config_dir.join("config.json")).unwrap();

        let peer_y = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred_y = peer_y.credential();

        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        let (_tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        drop(_tty_peer);

        let mut out = Vec::new();
        let mut err = Vec::new();

        let res = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &DirectPairer(cred_y.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;

        let status = render_setup_result(res, &mut out, &mut err);
        assert_eq!(status, 1);
        assert_eq!(
            fs::read(config.config_dir.join("credentials.json")).unwrap(),
            cred_bytes_before
        );
        assert_eq!(
            fs::read(config.config_dir.join("config.json")).unwrap(),
            config_bytes_before
        );
        assert!(crate::journal_mark::is_pairing_confirmed(
            &config.config_dir,
            &id_x
        ));

        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains(crate::journal_mark::pairing_kept_stopped_line()));

        let hex = spl_core::ca::sha256_hex(peer_y.client_der());
        let requests = peer_y.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, "DELETE");
        assert_eq!(
            requests[0].path,
            format!("/app/network/api/clients/sha256:{hex}")
        );
        peer_y.shutdown().await;
    }

    #[tokio::test]
    async fn setup_walk_away_without_confirmation_saves_held() {
        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);
        let _ = fs::remove_file(config.config_dir.join("credentials.json"));

        let cred_y = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-y-pem");
        let id_y = crate::private_link::compute_pairing_id(&cred_y.client_cert_pem);

        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        let (_tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        drop(_tty_peer);

        let mut out = Vec::new();
        let mut err = Vec::new();

        let res = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &DirectPairer(cred_y.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;

        let status = render_setup_result(res, &mut out, &mut err);
        assert_eq!(status, 5);
        assert!(config.config_dir.join("credentials.json").exists());
        let answer = crate::journal_mark::read_pairing_answer(&config.config_dir)
            .unwrap()
            .unwrap();
        assert_ne!(answer.confirmed, id_y);

        let out_str = String::from_utf8(out).unwrap();
        assert!(out_str.contains(crate::journal_mark::held_both_sentences()));
        assert!(out_str.contains(crate::journal_mark::run_line()));
    }

    #[tokio::test]
    async fn setup_y_confirms_and_c_does_not_continue() {
        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);
        let _ = fs::remove_file(config.config_dir.join("credentials.json"));

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);

        struct DirectPairer(spl_transport::credential::Credential);
        impl crate::private_link::Pairer for DirectPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                let cred = self.0.clone();
                Box::pin(async move { Ok(cred) })
            }
        }

        // 'y' confirms
        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        tty_peer.write_all(b"y\n").unwrap();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let res = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &DirectPairer(cred.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;
        let status = render_setup_result(res, &mut out, &mut err);
        assert_eq!(status, 0);
        assert_eq!(
            crate::journal_mark::read_pairing_answer(&config.config_dir)
                .unwrap()
                .unwrap()
                .confirmed,
            pairing_id
        );

        // 'c' on identified branch does not continue
        let _ = fs::remove_file(config.config_dir.join("credentials.json"));
        let _ = fs::remove_file(
            config
                .config_dir
                .join(crate::journal_mark::PAIRING_ANSWER_FILENAME),
        );
        let (mut tty_peer2, tty_child2) = std::os::unix::net::UnixStream::pair().unwrap();
        tty_peer2.write_all(b"c\n").unwrap();
        drop(tty_peer2);
        let mut out2 = Vec::new();
        let mut err2 = Vec::new();
        let res2 = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &DirectPairer(cred.clone()),
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child2.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;
        let status2 = render_setup_result(res2, &mut out2, &mut err2);
        assert_eq!(status2, 5);
        let answer2 = crate::journal_mark::read_pairing_answer(&config.config_dir)
            .unwrap()
            .unwrap();
        assert_ne!(answer2.confirmed, pairing_id);
    }

    #[tokio::test]
    async fn repair_leaves_confirmed_pairing_byte_identical() {
        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);

        let cred_x = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-x-pem");
        crate::private_link::persist_credential(&config.config_dir, &cred_x).unwrap();
        let id_x = crate::private_link::compute_pairing_id(&cred_x.client_cert_pem);
        crate::journal_mark::write_pairing_answer(&config.config_dir, &id_x).unwrap();

        let cred_bytes_initial = fs::read(config.config_dir.join("credentials.json")).unwrap();
        let config_bytes_initial = fs::read(config.config_dir.join("config.json")).unwrap();

        let peer_y = crate::private_link_test_peer::PrivateLinkPeer::start().await;
        let cred_y = peer_y.credential();

        struct CustomPairer {
            cred: spl_transport::credential::Credential,
            fail: bool,
        }
        impl crate::private_link::Pairer for CustomPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                if self.fail {
                    Box::pin(
                        async move { Err(crate::private_link::PrivateStateError::PairingFailed) },
                    )
                } else {
                    let cred = self.cred.clone();
                    Box::pin(async move { Ok(cred) })
                }
            }
        }

        // 1. no
        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        tty_peer.write_all(b"no\n").unwrap();
        let _ = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &CustomPairer {
                cred: cred_y.clone(),
                fail: false,
            },
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;
        assert_eq!(
            fs::read(config.config_dir.join("credentials.json")).unwrap(),
            cred_bytes_initial
        );
        assert_eq!(
            fs::read(config.config_dir.join("config.json")).unwrap(),
            config_bytes_initial
        );

        // 2. cancel
        let (mut tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        let mut unparseable_cred = cred_y.clone();
        unparseable_cred.instance_id = "invalid-jid".into();
        unparseable_cred.ca_chain_pem = Vec::new();
        tty_peer.write_all(b"cancel\n").unwrap();
        let _ = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &CustomPairer {
                cred: unparseable_cred,
                fail: false,
            },
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;
        assert_eq!(
            fs::read(config.config_dir.join("credentials.json")).unwrap(),
            cred_bytes_initial
        );
        assert_eq!(
            fs::read(config.config_dir.join("config.json")).unwrap(),
            config_bytes_initial
        );

        // 3. mark mismatch
        let mut out = Vec::new();
        let mut err = Vec::new();
        let _ = dispatch_setup_with_pairer_for_test(
            &CustomPairer {
                cred: cred_y.clone(),
                fail: false,
            },
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("wrong words"),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            &mut out,
            &mut err,
        )
        .await;
        assert_eq!(
            fs::read(config.config_dir.join("credentials.json")).unwrap(),
            cred_bytes_initial
        );
        assert_eq!(
            fs::read(config.config_dir.join("config.json")).unwrap(),
            config_bytes_initial
        );

        // 4. walk away
        let (_tty_peer, tty_child) = std::os::unix::net::UnixStream::pair().unwrap();
        drop(_tty_peer);
        let _ = crate::private_link::setup_with_pairer_and_stream_with_fault(
            &CustomPairer {
                cred: cred_y.clone(),
                fail: false,
            },
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("desktop"),
            None,
            Some(tty_child.as_fd()),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            None,
            None,
        )
        .await;
        assert_eq!(
            fs::read(config.config_dir.join("credentials.json")).unwrap(),
            cred_bytes_initial
        );
        assert_eq!(
            fs::read(config.config_dir.join("config.json")).unwrap(),
            config_bytes_initial
        );

        // 5. pairer error
        let mut out = Vec::new();
        let mut err = Vec::new();
        let _ = dispatch_setup_with_pairer_for_test(
            &CustomPairer {
                cred: cred_y.clone(),
                fail: true,
            },
            &config.config_dir,
            &config.state_dir(),
            "desktop",
            Some("bramble quokka"),
            std::io::Cursor::new(crate::private_link::DIRECT_PAIR_LINK_FOR_TEST.as_bytes()),
            &mut out,
            &mut err,
        )
        .await;
        assert_eq!(
            fs::read(config.config_dir.join("credentials.json")).unwrap(),
            cred_bytes_initial
        );
        assert_eq!(
            fs::read(config.config_dir.join("config.json")).unwrap(),
            config_bytes_initial
        );

        peer_y.shutdown().await;
    }

    #[test]
    fn status_prints_held_line_once_when_stopped() {
        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        crate::private_link::persist_credential(&config.config_dir, &cred).unwrap();
        crate::journal_mark::write_pairing_answer(&config.config_dir, "").unwrap();

        let mut out = Vec::new();
        let status = cmd_status(paths(&temp), &StatusRunner(None), &mut out);
        assert_eq!(status, 0);
        let out_str = String::from_utf8(out).unwrap();
        assert_eq!(
            out_str
                .matches(crate::journal_mark::held_both_sentences())
                .count(),
            1
        );
        assert_eq!(out_str.matches(crate::journal_mark::run_line()).count(), 1);

        // Absent answer file: those strings are absent
        let _ = fs::remove_file(
            config
                .config_dir
                .join(crate::journal_mark::PAIRING_ANSWER_FILENAME),
        );
        let mut out2 = Vec::new();
        let status2 = cmd_status(paths(&temp), &StatusRunner(None), &mut out2);
        assert_eq!(status2, 0);
        let out_str2 = String::from_utf8(out2).unwrap();
        assert_eq!(
            out_str2
                .matches(crate::journal_mark::held_both_sentences())
                .count(),
            0
        );
        assert_eq!(out_str2.matches(crate::journal_mark::run_line()).count(), 0);
    }

    #[tokio::test]
    async fn setup_early_checks_without_reading_stdin_or_pairing() {
        use clap::Parser;

        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);
        let config_bytes_before = fs::read(config.config_dir.join("config.json")).unwrap();

        struct CountingPairer {
            calls: Arc<AtomicUsize>,
        }
        impl crate::private_link::Pairer for CountingPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                self.calls.fetch_add(1, Ordering::SeqCst);
                Box::pin(async move { Err(crate::private_link::PrivateStateError::PairingFailed) })
            }
        }

        // 1. No --mark, no tty: exit 1, reads 0, pair calls 0, config unchanged, stdout SETUP_NO_TERMINAL
        {
            let reads = Arc::new(AtomicUsize::new(0));
            let pair_calls = Arc::new(AtomicUsize::new(0));
            let mut input = CountingInput {
                bytes: std::io::Cursor::new(
                    crate::private_link::DIRECT_PAIR_LINK_FOR_TEST
                        .as_bytes()
                        .to_vec(),
                ),
                reads: reads.clone(),
            };
            let mut out = Vec::new();
            let mut err = Vec::new();
            let pairer = CountingPairer {
                calls: pair_calls.clone(),
            };
            let status = dispatch_setup_with_pairer_for_test(
                &pairer,
                &config.config_dir,
                &config.state_dir(),
                "desktop",
                None,
                &mut input,
                &mut out,
                &mut err,
            )
            .await;
            assert_eq!(status, 1);
            assert_eq!(reads.load(Ordering::SeqCst), 0);
            assert_eq!(pair_calls.load(Ordering::SeqCst), 0);
            assert_eq!(
                fs::read(config.config_dir.join("config.json")).unwrap(),
                config_bytes_before
            );
            let out_str = String::from_utf8(out).unwrap();
            assert_eq!(out_str.trim(), crate::journal_mark::setup_no_terminal());
        }

        // 2. --mark with 1 word, 3 words, and "": exit 2, reads 0, pair calls 0, stdout MARK_USAGE
        for bad_mark in ["word", "one two three", ""] {
            let reads = Arc::new(AtomicUsize::new(0));
            let pair_calls = Arc::new(AtomicUsize::new(0));
            let mut input = CountingInput {
                bytes: std::io::Cursor::new(
                    crate::private_link::DIRECT_PAIR_LINK_FOR_TEST
                        .as_bytes()
                        .to_vec(),
                ),
                reads: reads.clone(),
            };
            let mut out = Vec::new();
            let mut err = Vec::new();
            let pairer = CountingPairer {
                calls: pair_calls.clone(),
            };
            let status = dispatch_setup_with_pairer_for_test(
                &pairer,
                &config.config_dir,
                &config.state_dir(),
                "desktop",
                Some(bad_mark),
                &mut input,
                &mut out,
                &mut err,
            )
            .await;
            assert_eq!(status, 2);
            assert_eq!(reads.load(Ordering::SeqCst), 0);
            assert_eq!(pair_calls.load(Ordering::SeqCst), 0);
            assert_eq!(
                fs::read(config.config_dir.join("config.json")).unwrap(),
                config_bytes_before
            );
            let out_str = String::from_utf8(out).unwrap();
            assert_eq!(out_str.trim(), crate::journal_mark::mark_usage());
        }

        // 3. Repeated flag: clap returns ArgumentConflict with exit code 2
        let parse_result = Args::try_parse_from([
            "solstone-linux",
            "setup",
            "--mark",
            "bramble quokka",
            "--mark",
            "bramble quokka",
        ]);
        let err = parse_result.unwrap_err();
        assert_eq!(err.exit_code(), 2);
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn status_and_doctor_in_process_live_owner() {
        use crate::doctor::DoctorChecks;

        let temp = tempfile::tempdir().unwrap();
        let config = status_config(&temp);
        let paths = paths(&temp);

        let mut lock = crate::private_link::PrivateStateLock::acquire(&config.config_dir).unwrap();
        lock.mark_ready().unwrap();

        let cred = sample_credential("01234567-89ab-cdef-0123-456789abcdef", "cert-pem");
        let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);

        let make_facts =
            |link_state: crate::private_link::LinkFactState| crate::sync_health::SyncFacts {
                link_epoch: Some(crate::sync_health::ProcessEpoch::for_test(1)),
                link: Some(link_state),
                ..Default::default()
            };

        // 1. Facts journal_mark_held: false, credential present, answer names a different id
        crate::private_link::persist_credential(&config.config_dir, &cred).unwrap();
        crate::journal_mark::write_pairing_answer(&config.config_dir, "other-pairing-id").unwrap();

        let base_link = crate::private_link::LinkFactState {
            pairing_required: false,
            journal_mark_held: false,
            private_state_invalid: false,
            config_sanitation_failed: false,
            listener_ready: true,
            carrier_proven: false,
            observer_registered: false,
            transport_unavailable: false,
            terminal_revocation: false,
            token_persistence_failure: false,
            journal_version_observed: false,
            dial_generation: 0,
            optional_dial: false,
            unknown_journals: vec![],
            paired_jid: None,
            unknown_spoken_marks: vec![],
            paired_spoken_mark: None,
            unknown_marks: vec![],
        };
        crate::sync_health::save_facts(&config.state_dir(), &make_facts(base_link.clone()))
            .unwrap();

        let mut out1 = Vec::new();
        let status1 = cmd_status(paths.clone(), &StatusRunner(None), &mut out1);
        assert_eq!(status1, 0);
        let out_str1 = String::from_utf8(out1).unwrap();
        assert_eq!(
            out_str1
                .matches(crate::journal_mark::held_both_sentences())
                .count(),
            1
        );

        let mut doctor1 = crate::doctor::RealDoctor::with_paths(&StatusRunner(None), paths.clone());
        let doctor_res1 = doctor1.sync_health();
        assert!(
            doctor_res1
                .detail
                .contains(crate::journal_mark::held_both_sentences())
        );

        // 2. Facts journal_mark_held: true, answer names this credential's id
        crate::journal_mark::write_pairing_answer(&config.config_dir, &pairing_id).unwrap();
        let held_link = crate::private_link::LinkFactState {
            journal_mark_held: true,
            ..base_link.clone()
        };
        crate::sync_health::save_facts(&config.state_dir(), &make_facts(held_link)).unwrap();

        let mut out2 = Vec::new();
        let status2 = cmd_status(paths.clone(), &StatusRunner(None), &mut out2);
        assert_eq!(status2, 0);
        let out_str2 = String::from_utf8(out2).unwrap();
        assert!(!out_str2.contains(crate::journal_mark::held_both_sentences()));

        let mut doctor2 = crate::doctor::RealDoctor::with_paths(&StatusRunner(None), paths.clone());
        let doctor_res2 = doctor2.sync_health();
        assert!(
            !doctor_res2
                .detail
                .contains(crate::journal_mark::held_both_sentences())
        );

        // 3. Facts journal_mark_held: true, credential bytes are not a credential
        fs::write(config.config_dir.join("credentials.json"), b"invalid json").unwrap();
        let mut out3 = Vec::new();
        let status3 = cmd_status(paths.clone(), &StatusRunner(None), &mut out3);
        assert_eq!(status3, 0);
        let out_str3 = String::from_utf8(out3).unwrap();
        assert!(out_str3.contains(crate::journal_mark::held_both_sentences()));

        let mut doctor3 = crate::doctor::RealDoctor::with_paths(&StatusRunner(None), paths.clone());
        let doctor_res3 = doctor3.sync_health();
        assert!(
            doctor_res3
                .detail
                .contains(crate::journal_mark::held_both_sentences())
        );

        // 4. Facts private_state_invalid: true, carrier_proven: true, journal_version_observed: true, and disk held
        crate::private_link::persist_credential(&config.config_dir, &cred).unwrap();
        crate::journal_mark::write_pairing_answer(&config.config_dir, "other-pairing-id").unwrap();

        let unsafe_link = crate::private_link::LinkFactState {
            private_state_invalid: true,
            carrier_proven: true,
            journal_version_observed: true,
            journal_mark_held: false,
            ..base_link
        };
        crate::sync_health::save_facts(&config.state_dir(), &make_facts(unsafe_link)).unwrap();

        let mut out4 = Vec::new();
        let status4 = cmd_status(paths.clone(), &StatusRunner(None), &mut out4);
        assert_eq!(status4, 0);
        let out_str4 = String::from_utf8(out4).unwrap();
        assert!(out_str4.contains(
            "sync: pairing unsafe; repair this device's pairing and restart the solstone app"
        ));
        assert!(!out_str4.contains(crate::journal_mark::held_first_sentence()));

        let mut doctor4 = crate::doctor::RealDoctor::with_paths(&StatusRunner(None), paths.clone());
        let doctor_res4 = doctor4.sync_health();
        assert!(doctor_res4.detail.contains("pairing unsafe"));
        assert!(
            !doctor_res4
                .detail
                .contains(crate::journal_mark::held_first_sentence())
        );

        let re_read = crate::sync_health::load_facts_with_liveness(
            &config.state_dir(),
            crate::private_link::PrivateStateLockLiveness::LiveOwner,
        );
        let re_read_link = re_read.link.unwrap();
        assert!(re_read_link.carrier_proven);
        assert!(re_read_link.journal_version_observed);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn discard_browser_pages_uses_socket_when_running_and_disk_when_absent() {
        fn store(base_dir: &Path) {
            let now = jiff::Timestamp::now();
            let mut custody = crate::browser::custody::Custody::open(
                crate::browser::custody::Layout::new(base_dir),
                now,
            )
            .unwrap();
            let batch = serde_json::json!({
                "type": "batch", "destination_generation": "g1", "inst": "i1",
                "batch_id": "0123456789abcdef0123456789abcdef",
                "queued_at_ms": now.as_millisecond(),
                "records": [{"t":"segment_start", "ts":1, "ctx":"c1", "inst":"i1",
                             "blocks":[{"id":"b1", "text":"pending"}]}]
            });
            assert!(matches!(
                custody.accept(&batch, now).0,
                crate::browser::custody::Outcome::Accepted { .. }
            ));
        }

        let disk = tempfile::tempdir().unwrap();
        let disk_config = Config {
            base_dir: disk.path().join("data"),
            ..Config::default()
        };
        store(&disk_config.base_dir);
        let absent_endpoint = disk.path().join("absent/browser-host.sock");
        discard_browser_pages_at(
            &disk_config,
            &absent_endpoint,
            rustix::process::geteuid().as_raw(),
        )
        .unwrap();
        assert!(
            fs::read_dir(disk_config.base_dir.join("browser/open"))
                .unwrap()
                .next()
                .is_none()
        );

        let running = tempfile::tempdir().unwrap();
        let running_config = Config {
            base_dir: running.path().join("data"),
            ..Config::default()
        };
        store(&running_config.base_dir);
        let layout = crate::browser::custody::Layout::new(&running_config.base_dir);
        let custody = Arc::new(std::sync::Mutex::new(
            crate::browser::custody::Custody::open(layout, jiff::Timestamp::now()).unwrap(),
        ));
        let endpoint = running
            .path()
            .join("runtime/solstone-linux/browser-host.sock");
        fs::create_dir_all(endpoint.parent().unwrap().parent().unwrap()).unwrap();
        let (_pause, paused) = tokio::sync::watch::channel(crate::observer::StateSnapshot {
            mode: crate::observer::Mode::Idle,
            paused: false,
            segment_open: false,
            captures_today: 0,
            total_size_mb: 0,
            pause_until: None,
            segment_start_mono: None,
            process_start_mono: 0.0,
            session: Default::default(),
            activity_through_pause: false,
            away: false,
            screen_starting: false,
            screen_start_failure: None,
            screen_retry_seq: 0,
            audio_available: true,
            screen_lock_unseen: None,
        });
        let handle = crate::browser::server::start(crate::browser::server::ServerConfig {
            base_dir: running_config.base_dir.clone(),
            endpoint: endpoint.clone(),
            custody: Arc::clone(&custody),
            generation_fingerprint: Arc::new(|| None),
            dev_enabled: false,
            paused,
            on_period_finished: Arc::new(|| {}),
            on_discard: Arc::new(|| {}),
            about: Arc::new(|_| {
                crate::about::AboutBlock::unknown(crate::about::HostFacts::default()).native()
            }),
        })
        .unwrap();
        discard_browser_pages_at(
            &running_config,
            &endpoint,
            rustix::process::geteuid().as_raw(),
        )
        .unwrap();
        assert!(
            fs::read_dir(running_config.base_dir.join("browser/open"))
                .unwrap()
                .next()
                .is_none()
        );
        handle.shutdown().await;
    }

    #[test]
    fn browser_dispatch_tries_the_second_opener_only_when_the_first_refused() {
        /// What `gio open` does; None is a computer without it.
        struct Gio(Option<io::Result<bool>>, bool);
        impl Runner for Gio {
            fn which(&self, name: &str) -> Option<String> {
                let present = match name {
                    "gio" => self.0.is_some(),
                    "xdg-open" => self.1,
                    other => panic!("unexpected opener {other}"),
                };
                present.then(|| format!("/usr/bin/{name}"))
            }
            fn run(
                &self,
                _: &str,
                args: &[&str],
                timeout: Duration,
                _: &HashMap<String, String>,
            ) -> io::Result<Output> {
                assert_eq!(args, ["open", "--", "https://journal.example/owner"]);
                assert_eq!(timeout, Duration::from_secs(5));
                match self.0.as_ref().unwrap() {
                    Ok(success) => Ok(Output {
                        success: *success,
                        stdout: "private opener diagnostics".into(),
                    }),
                    Err(error) => Err(error.kind().into()),
                }
            }
        }
        let timed_out = || Some(Err(io::ErrorKind::TimedOut.into()));
        for (gio, has_xdg_open, xdg_opens, asked, exit) in [
            (Some(Ok(true)), true, true, false, 0),
            (Some(Ok(false)), true, true, true, 0),
            (Some(Ok(false)), true, false, true, 1),
            (Some(Ok(false)), false, true, false, 1),
            // The link works once, and gio may have passed it on before it hung.
            (timed_out(), true, true, false, 1),
            (None, true, true, true, 0),
            (None, false, true, false, 1),
        ] {
            let mut started = false;
            let got = open_journal_in_scope(
                &Gio(gio, has_xdg_open),
                |program, target| {
                    assert_eq!(program, "/usr/bin/xdg-open");
                    assert_eq!(target, "https://journal.example/owner");
                    started = true;
                    xdg_opens
                },
                "https://journal.example/owner",
            );
            assert_eq!((started, got), (asked, exit));
        }
    }

    #[test]
    fn test_window_launch_notice_outcomes() {
        assert_eq!(
            window_launch_notice(true, false, None, true),
            WindowLaunchNotice::Silent
        );
        assert_eq!(
            window_launch_notice(true, false, Some("/tmp/diag"), false),
            WindowLaunchNotice::Silent
        );

        assert_eq!(
            window_launch_notice(false, false, None, true),
            WindowLaunchNotice::FailedWithoutDiagnostic
        );
        assert_eq!(
            window_launch_notice(false, false, None, false),
            WindowLaunchNotice::FailedWithoutDiagnostic
        );

        assert_eq!(
            window_launch_notice(false, true, Some("/tmp/diag"), true),
            WindowLaunchNotice::Runtime {
                path: "/tmp/diag".into()
            }
        );

        assert_eq!(
            window_launch_notice(false, false, Some("/tmp/diag"), true),
            WindowLaunchNotice::Failed {
                path: "/tmp/diag".into()
            }
        );

        assert_eq!(
            window_launch_notice(false, true, Some("/tmp/diag"), false),
            WindowLaunchNotice::Retained {
                path: "/tmp/diag".into()
            }
        );

        assert_eq!(
            window_launch_notice(false, false, Some("/tmp/diag"), false),
            WindowLaunchNotice::Retained {
                path: "/tmp/diag".into()
            }
        );
    }

    #[tokio::test]
    async fn setup_pair_window_closed_writes_expired_guidance() {
        struct ClosedWindowPairer;
        impl crate::private_link::Pairer for ClosedWindowPairer {
            fn pair<'a>(
                &'a self,
                _link: &'a str,
                _device_label: &'a str,
                _additional_fields: &'a serde_json::Map<String, serde_json::Value>,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<
                                spl_transport::credential::Credential,
                                crate::private_link::PrivateStateError,
                            >,
                        > + Send
                        + 'a,
                >,
            > {
                Box::pin(async { Err(crate::private_link::PrivateStateError::PairWindowClosed) })
            }
        }

        let temp = tempfile::tempdir().unwrap();
        let config_dir = temp.path().join("config");
        let state_dir = temp.path().join("state");
        fs::create_dir_all(&config_dir).unwrap();
        fs::create_dir_all(&state_dir).unwrap();
        let input = std::io::Cursor::new(
            crate::private_link::DIRECT_PAIR_LINK_FOR_TEST
                .as_bytes()
                .to_vec(),
        );
        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = dispatch_setup_with_pairer_for_test(
            &ClosedWindowPairer,
            &config_dir,
            &state_dir,
            "desktop",
            Some("hundredth aspirin"),
            input,
            &mut out,
            &mut err,
        )
        .await;
        assert_eq!(status, 1);
        let err_text = String::from_utf8(err).unwrap();
        assert_eq!(err_text.trim(), crate::copy::pairing_expired());
    }

    #[test]
    fn drop_same_pairing_wipes_journal_origin() {
        let temp = tempfile::tempdir().unwrap();
        let cred = crate::journal_mark::sample_credential("jid-drop", "drop-cert");
        let pairing_id = crate::private_link::compute_pairing_id(&cred.client_cert_pem);
        let identity = crate::private_link::journal_identity_key(&cred);
        crate::private_link::persist_credential(temp.path(), &cred).unwrap();
        let prepared =
            crate::journal_origin::prepare_for_pairing(temp.path(), &pairing_id, &identity)
                .unwrap();
        assert!(prepared.data_dir.exists());

        drop_same_pairing(temp.path(), &pairing_id).unwrap();
        assert!(
            !temp
                .path()
                .join(crate::private_link::CREDENTIALS_FILENAME)
                .exists()
        );
        assert_eq!(
            crate::journal_origin::active_store_id_for_test(temp.path()),
            None
        );
        assert!(!prepared.data_dir.exists());
    }

    #[test]
    fn journal_open_answer_handles_only_opened() {
        let base = |outcome: Option<&str>| {
            let outcome_json = outcome
                .map(|s| format!("\"{s}\""))
                .unwrap_or_else(|| "null".to_string());
            format!(
                r#"{{"v":1,"durable":"confirmed","owner":"running","attempt":null,"health":"connected","capture":"capturing","settings":{{"draw_cursor":false,"start_paused":false,"segment_interval":300}},"restart_required":null,"open_journal":{outcome_json},"fault":null}}"#
            )
        };
        assert!(journal_open_answer_is_handled(&base(Some("opened"))));
        for other in [
            Some("not-confirmed"),
            Some("unavailable"),
            Some("failed"),
            None,
        ] {
            assert!(
                !journal_open_answer_is_handled(&base(other)),
                "unexpectedly handled: {other:?}"
            );
        }
        assert!(!journal_open_answer_is_handled("not-json"));
    }

    #[test]
    fn dispatch_window_link_fast_paths_journal_and_never_fast_paths_invalid() {
        // Journal handled by running daemon exits early without storing pending link.
        let mut journal_calls = 0;
        let mut stored = Vec::new();
        let outcome = dispatch_window_link(
            "solstone://journal",
            |_| panic!("tile handler must not run"),
            || {
                journal_calls += 1;
                true
            },
            |_| panic!("social handler must not run"),
            |link| stored.push(link.to_string()),
        );
        assert_eq!(outcome, WindowLinkDispatch::Handled);
        assert_eq!(journal_calls, 1);
        assert!(stored.is_empty());

        // Journal not handled (daemon stopped / unconfirmed / unavailable) stores and launches window.
        let mut journal_calls = 0;
        let mut stored = Vec::new();
        let outcome = dispatch_window_link(
            "solstone://journal/",
            |_| panic!("tile handler must not run"),
            || {
                journal_calls += 1;
                false
            },
            |_| panic!("social handler must not run"),
            |link| stored.push(link.to_string()),
        );
        assert_eq!(outcome, WindowLinkDispatch::LaunchWindow);
        assert_eq!(journal_calls, 1);
        assert_eq!(stored, vec!["solstone://journal/"]);

        // Malformed journal link never invokes open_journal fast-path and routes to window refusal.
        let mut stored = Vec::new();
        let outcome = dispatch_window_link(
            "solstone://journal/open",
            |_| panic!("tile handler must not run"),
            || panic!("journal fast-path must not run for invalid links"),
            |_| panic!("social handler must not run"),
            |link| stored.push(link.to_string()),
        );
        assert_eq!(outcome, WindowLinkDispatch::LaunchWindow);
        assert_eq!(stored, vec!["solstone://journal/open"]);
    }

    #[test]
    fn status_reads_syncing_while_active_transfer_until_unexpired_and_waiting_once_expired() {
        let t = tempfile::tempdir().unwrap();
        let config = status_config(&t);
        let mut state_lock =
            crate::private_link::PrivateStateLock::acquire(&config.config_dir).unwrap();
        state_lock.mark_ready().unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        let mut facts = SyncFacts {
            last_successful_contact: Some(now),
            pending_confirmed: Some(2),
            active_transfer_until: Some(now + 60.0),
            link: Some(crate::private_link::LinkFactState {
                carrier_proven: true,
                observer_registered: true,
                ..Default::default()
            }),
            link_epoch: Some(crate::sync_health::ProcessEpoch::for_test(1)),
            ..Default::default()
        };
        crate::sync_health::save_facts(&config.state_dir(), &facts).unwrap();

        let mut out_syncing = Vec::new();
        assert_eq!(
            cmd_status(paths(&t), &StatusRunner(None), &mut out_syncing),
            0
        );
        let rendered_syncing = String::from_utf8(out_syncing).unwrap();
        assert!(
            rendered_syncing.contains("syncing"),
            "expected syncing while active_transfer_until is unexpired:\n{rendered_syncing}"
        );

        facts.active_transfer_until = Some(now - 10.0);
        crate::sync_health::save_facts(&config.state_dir(), &facts).unwrap();
        let mut out_waiting = Vec::new();
        assert_eq!(
            cmd_status(paths(&t), &StatusRunner(None), &mut out_waiting),
            0
        );
        let rendered_waiting = String::from_utf8(out_waiting).unwrap();
        assert!(
            rendered_waiting.contains("waiting"),
            "expected waiting once active_transfer_until expires:\n{rendered_waiting}"
        );
    }

    #[test]
    fn live_owner_held_flags_prefer_dbus_and_fall_back_to_persisted_sync_health() {
        let t = tempfile::tempdir().unwrap();
        let config = status_config(&t);
        let now = 1_000.0;
        let persisted = SyncFacts {
            last_successful_contact: Some(now),
            pending_confirmed: Some(0),
            has_refused: true,
            link: Some(crate::private_link::LinkFactState {
                carrier_proven: true,
                observer_registered: true,
                ..Default::default()
            }),
            link_epoch: Some(crate::sync_health::ProcessEpoch::for_test(3)),
            ..Default::default()
        };
        save_facts(&config.state_dir(), &persisted).unwrap();
        let loaded =
            load_facts_with_liveness(&config.state_dir(), PrivateStateLockLiveness::LiveOwner);

        // Headless fallback (D-Bus unavailable -> None): uses persisted has_refused from sync_health.json.
        let mut headless = derive_health(&loaded, now, config.sync_stale_threshold as f64);
        apply_live_owner_held_flags(&mut headless, &loaded, None);
        assert!(headless.has_refused);
        assert_eq!(headless.cli, text!("linux.health.syncconnected"));
        assert_eq!(headless.doctor_detail, text!("linux.health.syncconnected"));

        // Live D-Bus answer overrides persisted flags in both directions.
        let mut live_cleared = derive_health(&loaded, now, config.sync_stale_threshold as f64);
        apply_live_owner_held_flags(&mut live_cleared, &loaded, Some((false, false)));
        assert!(!live_cleared.has_refused);
        assert_eq!(
            live_cleared.cli,
            text!("linux.health.syncconnecteduptodate")
        );

        let mut live_refused = derive_health(
            &SyncFacts {
                has_refused: false,
                ..loaded.clone()
            },
            now,
            config.sync_stale_threshold as f64,
        );
        apply_live_owner_held_flags(&mut live_refused, &loaded, Some((false, true)));
        assert!(live_refused.has_refused);
        assert_eq!(live_refused.cli, text!("linux.health.syncconnected"));
    }
}
