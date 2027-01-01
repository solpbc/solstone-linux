// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Native prerequisite checks. The Python doctor had 12 checks; Rust has ten.
//! Retired Python-install checks are `check_python_version`, `check_gtk4_typelib`,
//! `check_cairo`, and `check_pipx`. The external `xrandr` binary mechanism is
//! retired, while its "cannot query RandR" failure behavior is ported through
//! x11rb. The `gst-inspect-1.0` probe is retired in favor of the in-process registry.

use crate::{
    audio::pulse,
    capture_stats::{compute_quarantine_stats, format_quarantine_line},
    config::{Config, ConfigPaths, load_config},
    panel_icon::PanelIconReadiness,
    private_link::{PrivateStateLock, PrivateStateLockLiveness},
    session_env::Runner,
    shell_model::count_line,
    sync_health::{SyncHealth, derive_health, load_facts_with_liveness},
    video::{
        gstreamer::ensure_initialized,
        x11::{RandrOutputProvider, X11OutputProvider},
    },
};
use gstreamer as gst;
use solstone_i18n::{message, text};
use std::{
    collections::HashMap,
    env, io,
    panic::{AssertUnwindSafe, catch_unwind},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const PORTAL_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Ok,
    Warn,
    Fail,
    NotApplicable,
}
impl Severity {
    fn label(self) -> &'static str {
        match self {
            Self::Ok => text!("linux.doctor.label.ok"),
            Self::Warn => text!("linux.doctor.label.warn"),
            Self::Fail => text!("linux.doctor.label.fail"),
            Self::NotApplicable => text!("linux.doctor.label.na"),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub name: &'static str,
    pub severity: Severity,
    pub detail: String,
}
impl CheckResult {
    fn ok(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            severity: Severity::Ok,
            detail: detail.into(),
        }
    }
    fn warn(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            severity: Severity::Warn,
            detail: detail.into(),
        }
    }
    fn fail(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            severity: Severity::Fail,
            detail: detail.into(),
        }
    }
}

pub trait DoctorChecks {
    fn session_type(&mut self) -> CheckResult;
    fn desktop_session(&mut self) -> CheckResult;
    fn portal(&mut self) -> CheckResult;
    fn pulse(&mut self) -> CheckResult;
    fn gstreamer(&mut self) -> CheckResult;
    fn x11(&mut self) -> CheckResult;
    fn systemd(&mut self) -> CheckResult;
    fn panel_icon(&mut self) -> CheckResult;
    /// Whether glow, tiles and the journal's own window can open.
    fn windows(&mut self) -> CheckResult;
    fn sync_health(&mut self) -> CheckResult;
    fn quarantine(&mut self) -> Option<String>;
    /// Browser registration and browser installs that cannot reach the app.
    fn browser(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// Why the desktop-only checks do not apply here, if they don't: logind reports
    /// no desktop session for this user, or desktop capture is off.
    fn desktop_not_applicable(&mut self) -> Option<&'static str> {
        None
    }
    /// The owner turned desktop capture off, so the session check is moot too.
    fn desktop_capture_off(&mut self) -> bool {
        false
    }
    /// What terminal capture is doing.
    fn terminal(&mut self) -> Vec<String> {
        Vec::new()
    }
}

/// The checks that only mean something for a desktop session.
const DESKTOP_ONLY_CHECKS: [&str; 5] = [
    "session type",
    "xdg-desktop-portal",
    "pipewire (pulse)",
    "gstreamer",
    "x11 capture",
];

fn display_check_name(name: &str) -> &str {
    match name {
        "session type" => text!("linux.doctor.label.sessiontype"),
        "desktop session" => text!("linux.doctor.label.desktopsession"),
        "xdg-desktop-portal" => text!("linux.doctor.label.portal"),
        "pipewire (pulse)" => text!("linux.doctor.label.pulse"),
        "gstreamer" => text!("linux.doctor.label.gstreamer"),
        "x11 capture" => text!("linux.doctor.label.x11capture"),
        "systemd --user" => text!("linux.doctor.label.systemduser"),
        "panel icon" => text!("linux.doctor.label.panelicon"),
        "app windows" => text!("linux.doctor.label.windows"),
        "sync health" => text!("linux.doctor.label.synchealth"),
        name => name,
    }
}

const CHECK_NAMES: [&str; 10] = [
    "session type",
    "desktop session",
    "xdg-desktop-portal",
    "pipewire (pulse)",
    "gstreamer",
    "x11 capture",
    "systemd --user",
    "panel icon",
    "app windows",
    "sync health",
];

/// Terminal display width of one Unicode scalar value.
const fn char_display_width(ch: char) -> usize {
    let cp = ch as u32;
    if matches!(
        cp,
        0x0300..=0x036F
            // Vowel signs and viramas that sit on the letter before them: Devanagari,
            // Telugu, Thai, Burmese. The ones that take a column of their own stay 1.
            | 0x0900..=0x0902
            | 0x093A
            | 0x093C
            | 0x0941..=0x0948
            | 0x094D
            | 0x0951..=0x0957
            | 0x0962..=0x0963
            | 0x0C00
            | 0x0C04
            | 0x0C3C
            | 0x0C3E..=0x0C40
            | 0x0C46..=0x0C48
            | 0x0C4A..=0x0C4D
            | 0x0C55..=0x0C56
            | 0x0C62..=0x0C63
            | 0x0E31
            | 0x0E34..=0x0E3A
            | 0x0E47..=0x0E4E
            | 0x102D..=0x1030
            | 0x1032..=0x1037
            | 0x1039..=0x103A
            | 0x103D..=0x103E
            | 0x1058..=0x1059
            | 0x105E..=0x1060
            | 0x1071..=0x1074
            | 0x1082
            | 0x1085..=0x1086
            | 0x108D
            | 0x109D
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200B..=0x200F
            | 0x2066..=0x2069
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
    ) {
        return 0;
    }
    if matches!(
        cp,
        0x1100..=0x115F
            | 0x2329..=0x232A
            | 0x2E80..=0x303E
            | 0x3040..=0xA4CF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF01..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x3FFFD
    ) {
        return 2;
    }
    1
}

fn display_width(text: &str) -> usize {
    text.chars().map(char_display_width).sum()
}

fn pad_right(text: &str, target: usize) -> String {
    let pad = target.saturating_sub(display_width(text));
    let mut out = String::with_capacity(text.len() + pad);
    out.push_str(text);
    for _ in 0..pad {
        out.push(' ');
    }
    out
}

/// One line of the table. The first two columns fit the longest severity word and the
/// longest name in this language by terminal column width, so every row starts them
/// at the same place.
fn table_row(severity: &str, name: &str, detail: &str) -> String {
    let registration = text!("linux.doctor.okbrowserregistrationchromechromiumedgeandfir");
    let reg_cells = cells(registration);
    let width = [
        Severity::Ok,
        Severity::Warn,
        Severity::Fail,
        Severity::NotApplicable,
    ]
    .map(|severity| display_width(severity.label()))
    .into_iter()
    .chain(reg_cells.map(|(sev, _, _)| display_width(sev)))
    .fold(4, usize::max);
    let name_width = CHECK_NAMES
        .iter()
        .map(|check| display_width(display_check_name(check)))
        .chain(reg_cells.map(|(_, reg_name, _)| display_width(reg_name)))
        .fold(28, usize::max);
    format!(
        "{}  {}  {detail}",
        pad_right(severity, width),
        pad_right(name, name_width),
    )
}

/// The severity, name and detail of a line that arrives as one message.
fn cells(line: &str) -> Option<(&str, &str, &str)> {
    let (severity, rest) = line.split_once("  ")?;
    let (name, detail) = rest.trim_start().split_once("  ")?;
    Some((severity, name, detail.trim_start()))
}

/// The browser lines arrive as whole messages padded for English. Pad their
/// columns again for the words they carry.
fn realign(line: &str) -> String {
    cells(line).map_or_else(
        || line.to_owned(),
        |(severity, name, detail)| table_row(severity, name, detail),
    )
}

pub fn run_doctor(checks: &mut dyn DoctorChecks, output: &mut dyn io::Write) -> i32 {
    let names = [
        "session type",
        "desktop session",
        "xdg-desktop-portal",
        "pipewire (pulse)",
        "gstreamer",
        "x11 capture",
        "systemd --user",
        "panel icon",
        "app windows",
        "sync health",
    ];
    let functions: [fn(&mut dyn DoctorChecks) -> CheckResult; 10] = [
        |v| v.session_type(),
        |v| v.desktop_session(),
        |v| v.portal(),
        |v| v.pulse(),
        |v| v.gstreamer(),
        |v| v.x11(),
        |v| v.systemd(),
        |v| v.panel_icon(),
        |v| v.windows(),
        |v| v.sync_health(),
    ];
    let mut failures = 0;
    let mut warnings = 0;
    let not_applicable =
        catch_unwind(AssertUnwindSafe(|| checks.desktop_not_applicable())).unwrap_or(None);
    let capture_off =
        catch_unwind(AssertUnwindSafe(|| checks.desktop_capture_off())).unwrap_or(false);
    for (name, function) in names.into_iter().zip(functions) {
        let skip = not_applicable.filter(|_| {
            DESKTOP_ONLY_CHECKS.contains(&name) || (capture_off && name == "desktop session")
        });
        let result = match skip {
            Some(reason) => CheckResult {
                name,
                severity: Severity::NotApplicable,
                detail: reason.to_owned(),
            },
            None => catch_unwind(AssertUnwindSafe(|| function(checks))).unwrap_or_else(|_| {
                CheckResult::fail(
                    name,
                    text!("linux.doctor.probepanickedinspectservicelogsandretry"),
                )
            }),
        };
        let result = if result.name == name {
            result
        } else {
            CheckResult { name, ..result }
        };
        let _ = writeln!(
            output,
            "{}",
            table_row(
                result.severity.label(),
                display_check_name(result.name),
                &result.detail
            )
        );
        match result.severity {
            Severity::Fail => failures += 1,
            Severity::Warn => warnings += 1,
            Severity::Ok | Severity::NotApplicable => {}
        }
    }
    if let Some(line) = checks.quarantine() {
        let _ = writeln!(output, "{line}");
    }
    for line in checks.browser() {
        let _ = writeln!(output, "{}", realign(&line));
    }
    for line in checks.terminal() {
        let _ = writeln!(output, "{line}");
    }
    let _ = writeln!(
        output,
        "{}",
        message!(
            "linux.doctor.summary",
            "failed" => count_line("linux.doctor.failedcount", failures),
            "warnings" => count_line("linux.doctor.warningcount", warnings),
        )
    );
    if failures == 0 { 0 } else { 1 }
}

pub use crate::windows::setup::Availability as WindowSetup;
pub use solstone_window_runtime::setup::{
    Authorization as WindowAuthorization, Outcome as WindowOutcome,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WindowStatus {
    pub ready: bool,
    pub notice: Option<String>,
    pub setup: WindowSetup,
}

impl WindowStatus {
    pub fn can_request(&self) -> bool {
        matches!(self.setup, WindowSetup::Offer | WindowSetup::Repair)
    }
}

pub struct WindowApproval(solstone_window_runtime::setup::Setup);

impl WindowApproval {
    /// Only after the visible choice and a fresh matching preflight.
    pub fn authorize(self) -> WindowAuthorization {
        self.0
            .authorize()
            .unwrap_or(WindowAuthorization::Finished(WindowOutcome::Failed))
    }
}

/// Off the UI thread. No authorization until the caller consumes the returned
/// package. A stale check discards it without any action.
pub fn prepare_window_setup() -> (WindowStatus, Option<WindowApproval>) {
    let Err(failures) = crate::windows::all() else {
        return (
            WindowStatus {
                ready: true,
                notice: None,
                setup: WindowSetup::Unavailable,
            },
            None,
        );
    };
    let (setup, package) = match crate::windows::setup::prepare(&failures) {
        Ok((choice, package)) => (choice, Some(WindowApproval(package))),
        Err(reason) => (reason, None),
    };
    (
        WindowStatus {
            ready: false,
            notice: failures.inline(setup),
            setup,
        },
        package,
    )
}

pub fn window_status() -> WindowStatus {
    prepare_window_setup().0
}

/// dpkg may finish without registering the initiating account.
pub fn windows_registered() -> bool {
    crate::windows::setup::registered()
}

/// For the installer: a known problem with the app's windows and its fix, or nothing.
pub fn run_windows(output: &mut dyn io::Write) -> i32 {
    if !no_desktop()
        && let Err(obstacle) = crate::windows::all()
        && let Some(explained) = obstacle.explain("", false)
    {
        let _ = writeln!(output, "{explained}");
    }
    0
}

fn no_desktop() -> bool {
    crate::desktop_session::doctor_resolver().is_ok_and(|mut resolver| {
        resolver.resolve(std::time::Instant::now()).presence
            == crate::desktop_session::SessionPresence::NoDesktop
    })
}

pub struct RealDoctor<'a> {
    pub runner: &'a dyn Runner,
    paths: ConfigPaths,
    config: Option<Config>,
}
impl<'a> RealDoctor<'a> {
    pub fn new(runner: &'a dyn Runner) -> Self {
        Self::with_paths(runner, ConfigPaths::default())
    }
    pub fn with_paths(runner: &'a dyn Runner, paths: ConfigPaths) -> Self {
        Self {
            runner,
            paths,
            config: None,
        }
    }
    fn config(&mut self) -> &Config {
        self.config
            .get_or_insert_with(|| load_config(self.paths.clone()).config)
    }
}

fn desktop_session_result(target: &crate::desktop_session::CaptureTarget) -> CheckResult {
    use crate::desktop_session::{DesktopKind, SessionPresence};
    const NAME: &str = "desktop session";
    let session = target.session_id.as_deref().unwrap_or("?");
    match target.presence {
        SessionPresence::Live => match (target.kind, target.display.as_deref()) {
            (Some(DesktopKind::X11), Some(display)) => CheckResult::ok(
                NAME,
                message!("linux.doctor.followingsessionxx11onx", "session" => session, "display" => display),
            ),
            _ => CheckResult::ok(
                NAME,
                message!("linux.doctor.followingsessionxwayland", "session" => session),
            ),
        },
        SessionPresence::NotActive => CheckResult::warn(
            NAME,
            text!("linux.doctor.yourdesktopsessionisnttheoneinfrontofthes"),
        ),
        SessionPresence::NoDesktop => CheckResult::warn(
            NAME,
            text!("linux.doctor.nodesktopsessionofyoursonthiscomputernothing"),
        ),
        SessionPresence::Unreachable => CheckResult::fail(
            NAME,
            message!("linux.doctor.cantreachyourdesktopxlogoutandbackintore", "value1" => target.detail),
        ),
        SessionPresence::LoginUnavailable => CheckResult::fail(
            NAME,
            message!("linux.doctor.xcheckthatsystemdlogindisrunning", "value1" => target.detail),
        ),
    }
}

fn session_type_result(value: Option<&str>) -> CheckResult {
    let value = value.unwrap_or_default().to_lowercase();
    match value.as_str() {
        "wayland" => CheckResult::ok("session type", text!("linux.doctor.wayland")),
        "x11" => CheckResult::ok(
            "session type",
            text!("linux.doctor.x11usingximagesrccapture"),
        ),
        "" => CheckResult::warn(
            "session type",
            text!("linux.doctor.xdgsessiontypenotsetwaylandor"),
        ),
        _ => CheckResult::warn(
            "session type",
            message!("linux.doctor.unrecognizedsessiontypexwaylandorx11required", "value" => value),
        ),
    }
}

fn portal_result(result: Result<bool, String>, x11: bool) -> CheckResult {
    match result {
        Ok(true) => CheckResult::ok(
            "xdg-desktop-portal",
            text!("linux.doctor.orgfreedesktopportaldesktopregisteredonsession"),
        ),
        Ok(false) if x11 => CheckResult::warn(
            "xdg-desktop-portal",
            text!("linux.doctor.notregisterednotneededonx11usingximagesrc"),
        ),
        Ok(false) => CheckResult::fail(
            "xdg-desktop-portal",
            text!("linux.doctor.orgfreedesktopportaldesktopnotregisteredon"),
        ),
        Err(error) => CheckResult::fail(
            "xdg-desktop-portal",
            message!("linux.doctor.sessionbusunreachablexstartagraphicalsession", "error" => error),
        ),
    }
}

// Three GNOME answers where there used to be two. The old check read the installed
// extension list and called any match `ok`; the trace that produced this split found an
// installed extension sitting disabled behind exactly that `ok`, with no panel icon and
// no reachable pause control.
fn panel_icon_result(readiness: PanelIconReadiness) -> CheckResult {
    match readiness {
        PanelIconReadiness::Available => CheckResult::ok(
            "panel icon",
            text!("linux.doctor.thisdesktopcanshowthepanelicon"),
        ),
        PanelIconReadiness::NotApplicable => CheckResult::ok(
            "panel icon",
            text!("linux.doctor.notapplicablenognomeshellonthesessionbus"),
        ),
        // ⛔ Never `ok`. This is "the probe could not answer", and reporting that as
        // "not applicable" turns a broken instrument into a green line.
        PanelIconReadiness::Unknown => CheckResult::warn(
            "panel icon",
            text!("linux.doctor.couldnotreachthesessionbustocheckthepaneli"),
        ),
        PanelIconReadiness::ExtensionActiveNoHost => CheckResult::warn(
            "panel icon",
            text!("linux.doctor.thegnomeextensionisonbutnopaneliconyetlog"),
        ),
        PanelIconReadiness::ExtensionOff => CheckResult::warn(
            "panel icon",
            text!("linux.doctor.thegnomeextensionisinstalledbutoffrunsolston"),
        ),
        PanelIconReadiness::ExtensionNeedsRelogin => CheckResult::warn(
            "panel icon",
            text!("linux.doctor.thepaneliconextensionisinstalledlogoutandba"),
        ),
        PanelIconReadiness::ExtensionMissing => CheckResult::warn(
            "panel icon",
            text!("linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic"),
        ),
    }
}

fn sync_health_result(health: SyncHealth) -> CheckResult {
    let severity = match health.doctor_severity.as_str() {
        "ok" => Severity::Ok,
        "warn" => Severity::Warn,
        _ => Severity::Fail,
    };
    CheckResult {
        name: "sync health",
        severity,
        detail: health.doctor_detail,
    }
}

async fn portal_owned() -> Result<bool, String> {
    let connection = zbus::Connection::session()
        .await
        .map_err(|error| error.to_string())?;
    let proxy = zbus::fdo::DBusProxy::new(&connection)
        .await
        .map_err(|error| error.to_string())?;
    let name = zbus::names::BusName::try_from("org.freedesktop.portal.Desktop")
        .map_err(|error| error.to_string())?;
    proxy
        .name_has_owner(name)
        .await
        .map_err(|error| error.to_string())
}

async fn portal_with_timeout<F>(future: F, timeout: Duration) -> Result<Result<bool, String>, ()>
where
    F: std::future::Future<Output = Result<bool, String>>,
{
    tokio::time::timeout(timeout, future).await.map_err(|_| ())
}

fn element_check(names: &[&str]) -> Result<Vec<String>, String> {
    ensure_initialized()?;
    Ok(names
        .iter()
        .filter(|name| gst::ElementFactory::find(name).is_none())
        .map(|name| (*name).to_owned())
        .collect())
}

fn gstreamer_result(missing: Result<Vec<String>, String>) -> CheckResult {
    match missing {
        Ok(missing) if missing.is_empty() => CheckResult::ok(
            "gstreamer",
            text!("linux.doctor.pipewiresrcvp8encandwebmmuxavailable"),
        ),
        Ok(missing) => CheckResult::fail(
            "gstreamer",
            solstone_i18n::cardinal(
                "linux.doctor.gstreamerelements",
                missing.len() as i64,
                &[(
                    "elements",
                    solstone_i18n::Value::String(&missing.join(", ")),
                )],
            ),
        ),
        Err(error) => CheckResult::fail(
            "gstreamer",
            message!("linux.doctor.gstreamerinitializationfailedxinstallgstreamer", "error" => error),
        ),
    }
}

fn pulse_result(result: Result<(), String>) -> CheckResult {
    match result {
        Ok(()) => CheckResult::ok(
            "pipewire (pulse)",
            text!("linux.doctor.pulseaudiocompatibleserverreachable"),
        ),
        Err(error) => CheckResult::fail(
            "pipewire (pulse)",
            message!("linux.doctor.pulseaudiocompatibleserverunreachablexstartpip", "error" => error),
        ),
    }
}

fn systemd_result(result: Result<Option<(bool, String)>, String>) -> CheckResult {
    match result {
        Ok(Some((true, detail))) => CheckResult::ok("systemd --user", detail),
        Ok(Some((false, detail)))
            if matches!(
                detail.as_str(),
                "initializing" | "starting" | "degraded" | "maintenance" | "stopping"
            ) =>
        {
            CheckResult::warn("systemd --user", detail)
        }
        Ok(Some((false, error))) => CheckResult::fail(
            "systemd --user",
            message!("linux.doctor.systemctlusernotreachablexruninsideasystemd", "error" => error),
        ),
        Ok(None) => CheckResult::fail(
            "systemd --user",
            text!("linux.doctor.systemctlusernotreachableruninsideasystemdus"),
        ),
        Err(error) => CheckResult::fail(
            "systemd --user",
            message!("linux.doctor.systemctlusernotreachablexruninsideasystemd", "error" => error),
        ),
    }
}

fn x11_result(
    session: &str,
    display: Option<&str>,
    randr: Result<(), String>,
    missing: Result<Vec<String>, String>,
) -> CheckResult {
    if session.eq_ignore_ascii_case("wayland") {
        return CheckResult::ok(
            "x11 capture",
            text!("linux.doctor.notapplicablewaylandsession"),
        );
    }
    if display.is_none() {
        return if session.eq_ignore_ascii_case("x11") {
            CheckResult::fail(
                "x11 capture",
                text!("linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr"),
            )
        } else {
            CheckResult::ok(
                "x11 capture",
                text!("linux.doctor.notapplicablenox11display"),
            )
        };
    }
    if let Err(error) = randr {
        return CheckResult::fail(
            "x11 capture",
            message!("linux.doctor.x11randrunavailablexcheckdisplayandxserverr", "error" => error),
        );
    }
    // Named deviation: in-process registry probing cannot produce Python's gst-inspect warning.
    match missing {
        Ok(missing) if missing.is_empty() => CheckResult::ok(
            "x11 capture",
            text!("linux.doctor.x11randrandximagesrcavailable"),
        ),
        Ok(_) => CheckResult::fail(
            "x11 capture",
            text!("linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins"),
        ),
        Err(error) => CheckResult::fail(
            "x11 capture",
            message!("linux.doctor.gstreamerinitializationfailedxinstallgstreamer", "error" => error),
        ),
    }
}

fn display_value(value: Option<String>) -> Option<String> {
    value.filter(|display| !display.is_empty())
}

impl DoctorChecks for RealDoctor<'_> {
    fn session_type(&mut self) -> CheckResult {
        session_type_result(env::var("XDG_SESSION_TYPE").ok().as_deref())
    }
    fn desktop_session(&mut self) -> CheckResult {
        match crate::desktop_session::doctor_resolver() {
            Ok(mut resolver) => {
                desktop_session_result(&resolver.resolve(std::time::Instant::now()))
            }
            Err(error) => CheckResult::fail(
                "desktop session",
                message!("linux.doctor.couldnotreadloginsessionsx", "error" => error),
            ),
        }
    }
    fn portal(&mut self) -> CheckResult {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(value) => value,
            Err(error) => {
                return CheckResult::fail(
                    "xdg-desktop-portal",
                    message!("linux.doctor.sessionbusprobefailedxstartagraphicalsession", "error" => error),
                );
            }
        };
        match runtime.block_on(portal_with_timeout(portal_owned(), PORTAL_TIMEOUT)) {
            Ok(result) => portal_result(
                result,
                env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("x11")),
            ),
            Err(()) => CheckResult::fail(
                "xdg-desktop-portal",
                text!("linux.doctor.timedoutafter2schecktheuserdbussessionand"),
            ),
        }
    }
    fn pulse(&mut self) -> CheckResult {
        pulse_result(pulse::probe_server())
    }
    fn gstreamer(&mut self) -> CheckResult {
        gstreamer_result(element_check(&["pipewiresrc", "vp8enc", "webmmux"]))
    }
    fn x11(&mut self) -> CheckResult {
        let session = env::var("XDG_SESSION_TYPE")
            .unwrap_or_default()
            .to_lowercase();
        let display = display_value(env::var("DISPLAY").ok());
        let applicable = session != "wayland" && display.is_some();
        let randr = if applicable {
            RandrOutputProvider
                .outputs(display.as_deref().unwrap_or(":0"))
                .map(|_| ())
        } else {
            Ok(())
        };
        let missing = if applicable && randr.is_ok() {
            element_check(&["ximagesrc"])
        } else {
            Ok(Vec::new())
        };
        x11_result(&session, display.as_deref(), randr, missing)
    }
    fn systemd(&mut self) -> CheckResult {
        let Some(program) = self.runner.which("systemctl") else {
            return systemd_result(Ok(None));
        };
        let result = self.runner.run(
            &program,
            &["--user", "is-system-running"],
            Duration::from_secs(5),
            &HashMap::new(),
        );
        systemd_result(match result {
            Ok(output) => Ok(output
                .stdout
                .trim()
                .lines()
                .next()
                .filter(|detail| !detail.is_empty())
                .map(|detail| (output.success, detail.to_owned()))),
            Err(error) => Err(error.to_string()),
        })
    }
    fn panel_icon(&mut self) -> CheckResult {
        // The same live watcher probe the running app reads, so `doctor` and the product
        // cannot disagree about whether a panel icon is reachable.
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(value) => value,
            Err(error) => {
                // The runtime never started, so no bus was ever contacted. Say that.
                return CheckResult::warn(
                    "panel icon",
                    message!("linux.doctor.couldnotstarttheprobex", "error" => error),
                );
            }
        };
        panel_icon_result(runtime.block_on(async {
            match zbus::Connection::session().await {
                Ok(connection) => crate::panel_icon::probe(&connection).await,
                Err(error) => {
                    tracing::debug!(%error, "No session bus for the panel icon probe");
                    PanelIconReadiness::Unknown
                }
            }
        }))
    }
    fn windows(&mut self) -> CheckResult {
        const NAME: &str = "app windows";
        if no_desktop() {
            return CheckResult {
                name: NAME,
                severity: Severity::NotApplicable,
                detail: text!("linux.doctor.nodesktopsessionofyoursonthis").to_owned(),
            };
        }
        match crate::windows::all() {
            Ok(()) => CheckResult::ok(NAME, text!("linux.doctor.windows.ok")),
            Err(obstacle) => {
                CheckResult::warn(NAME, obstacle.explain("      ", true).unwrap_or_default())
            }
        }
    }
    fn sync_health(&mut self) -> CheckResult {
        let config = self.config().clone();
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
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64();
        let mut health = derive_health(&facts, now, config.sync_stale_threshold as f64);
        if liveness == PrivateStateLockLiveness::LiveOwner {
            crate::cli::apply_live_owner_held_flags(
                &mut health,
                &facts,
                crate::cli::running_app_held_flags(),
            );
        }
        sync_health_result(health)
    }
    fn desktop_capture_off(&mut self) -> bool {
        !self.config().desktop_capture && !self.config().audio_capture
    }

    fn desktop_not_applicable(&mut self) -> Option<&'static str> {
        if !self.config().desktop_capture && !self.config().audio_capture {
            return Some(text!("linux.doctor.screenaudioanddesktopactivityareoff"));
        }
        no_desktop().then_some(text!("linux.doctor.nodesktopsessionofyoursonthis"))
    }

    fn terminal(&mut self) -> Vec<String> {
        let config = self.config();
        let mut lines = crate::terminal::control::status_lines(config, false);
        lines.extend(crate::terminal::control::session_bus_line(config));
        lines
    }

    fn browser(&mut self) -> Vec<String> {
        if !crate::browser::ENABLED {
            return Vec::new();
        }
        let (Some(home), Ok(executable)) = (
            std::env::var_os("HOME"),
            crate::service::current_executable(),
        ) else {
            return Vec::new();
        };
        let home = std::path::PathBuf::from(home);
        let mut installs = crate::browser::status::detect_installs(
            std::path::Path::new("/snap"),
            &[
                home.join(".local/share/flatpak/app"),
                std::path::PathBuf::from("/var/lib/flatpak/app"),
            ],
        );
        if installs.firefox_snap {
            installs.firefox_snap_decision = crate::browser::status::SnapDecision::Unknown;
        }
        if installs.firefox_snap
            && let Some(gdbus) = self.runner.which("gdbus")
        {
            use crate::browser::status::{PERMISSION_STORE, PERMISSION_TABLE, parse_snap_decision};
            let mut args: Vec<&str> = PERMISSION_STORE.to_vec();
            args.extend([
                "--method",
                "org.freedesktop.impl.portal.PermissionStore.Lookup",
                PERMISSION_TABLE,
                native_browser_frame::PROD_HOST,
            ]);
            let reply = self
                .runner
                .run(&gdbus, &args, Duration::from_secs(5), &HashMap::new())
                .ok()
                .filter(|output| output.success)
                .map(|output| output.stdout);
            installs.firefox_snap_decision = parse_snap_decision(reply.as_deref());
        }
        crate::browser::status::doctor_lines(
            &home,
            &crate::browser::registration::stable_binary(&executable),
            &installs,
        )
    }

    fn quarantine(&mut self) -> Option<String> {
        let root = self.config().captures_dir();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64();
        format_quarantine_line(&compute_quarantine_stats(&root, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    struct FakeChecks {
        values: VecDeque<CheckResult>,
        quarantine: Option<String>,
    }
    impl FakeChecks {
        fn all(severity: Severity) -> Self {
            let names = [
                "session type",
                "desktop session",
                "xdg-desktop-portal",
                "pipewire (pulse)",
                "gstreamer",
                "x11 capture",
                "systemd --user",
                "panel icon",
                "app windows",
                "sync health",
            ];
            Self {
                values: names
                    .into_iter()
                    .map(|name| CheckResult {
                        name,
                        severity,
                        detail: "detail".into(),
                    })
                    .collect(),
                quarantine: None,
            }
        }
        fn take(&mut self) -> CheckResult {
            self.values.pop_front().unwrap()
        }
    }
    impl DoctorChecks for FakeChecks {
        fn session_type(&mut self) -> CheckResult {
            self.take()
        }
        fn desktop_session(&mut self) -> CheckResult {
            self.take()
        }
        fn portal(&mut self) -> CheckResult {
            self.take()
        }
        fn pulse(&mut self) -> CheckResult {
            self.take()
        }
        fn gstreamer(&mut self) -> CheckResult {
            self.take()
        }
        fn x11(&mut self) -> CheckResult {
            self.take()
        }
        fn systemd(&mut self) -> CheckResult {
            self.take()
        }
        fn panel_icon(&mut self) -> CheckResult {
            self.take()
        }
        fn windows(&mut self) -> CheckResult {
            self.take()
        }
        fn sync_health(&mut self) -> CheckResult {
            self.take()
        }
        fn quarantine(&mut self) -> Option<String> {
            self.quarantine.clone()
        }
    }
    // tests/test_doctor.py::test_run_doctor_all_pass_returns_zero
    #[test]
    fn all_pass_and_alignment() {
        let mut checks = FakeChecks::all(Severity::Ok);
        let mut out = Vec::new();
        assert_eq!(run_doctor(&mut checks, &mut out), 0);
        let out = String::from_utf8(out).unwrap();
        assert!(out.starts_with("ok    session type                  detail\n"));
        assert!(out.contains("doctor: 10 checks, 0 failed, 0 warnings"));
    }
    #[test]
    fn a_message_row_takes_the_same_columns_as_a_check_row() {
        assert_eq!(
            realign("warn  a name          a detail  with a gap"),
            table_row("warn", "a name", "a detail  with a gap")
        );
        assert_eq!(realign("not a table row"), "not a table row");
    }
    #[test]
    fn wide_script_rows_align_columns_with_ascii_rows() {
        let ascii = table_row("OK", "gstreamer", "detail");
        let ja = table_row("警告", "デスクトップセッション", "detail");
        let ko = table_row("경고", "데스크톱 세션", "detail");
        let detail_col = |row: &str| {
            let prefix = row.strip_suffix("detail").expect("row ends with detail");
            display_width(prefix)
        };
        assert_eq!(detail_col(&ascii), detail_col(&ja));
        assert_eq!(detail_col(&ascii), detail_col(&ko));
    }
    #[test]
    fn marks_that_sit_on_a_letter_take_no_column() {
        // Counted by hand the way terminals do: one column a letter, none for a mark above
        // or below it, one for a vowel sign that stands beside it.
        for (text, columns) in [
            ("स्क्रीन", 5),
            ("डेस्कटॉप", 6),
            ("తెలుగు", 5),
            ("ที่นี่", 2),
            ("မြန်မာ", 5),
        ] {
            assert_eq!(display_width(text), columns, "{text}");
        }
    }
    // No Python ancestor: which session capture follows, and why it waits.
    #[test]
    fn desktop_session_reports_what_capture_follows() {
        use crate::desktop_session::{CaptureTarget, DesktopKind, SessionPresence};
        let live = CaptureTarget {
            presence: SessionPresence::Live,
            session_id: Some("4".into()),
            kind: Some(DesktopKind::X11),
            display: Some(":1".into()),
            ..CaptureTarget::default()
        };
        let result = desktop_session_result(&live);
        assert_eq!(result.severity, Severity::Ok);
        assert!(result.detail.contains(":1"), "{}", result.detail);
        for (presence, severity) in [
            (SessionPresence::NotActive, Severity::Warn),
            (SessionPresence::NoDesktop, Severity::Warn),
            (SessionPresence::Unreachable, Severity::Fail),
            (SessionPresence::LoginUnavailable, Severity::Fail),
        ] {
            let target = CaptureTarget {
                presence,
                ..CaptureTarget::default()
            };
            assert_eq!(desktop_session_result(&target).severity, severity);
        }
    }
    // tests/test_doctor.py::test_run_doctor_any_fail_returns_one
    #[test]
    fn any_fail_returns_one() {
        let mut checks = FakeChecks::all(Severity::Ok);
        checks.values[3].severity = Severity::Fail;
        assert_eq!(run_doctor(&mut checks, &mut Vec::new()), 1);
    }
    // tests/test_doctor.py::test_run_doctor_warn_only_returns_zero
    #[test]
    fn warn_only_returns_zero() {
        let mut checks = FakeChecks::all(Severity::Ok);
        checks.values[0].severity = Severity::Warn;
        assert_eq!(run_doctor(&mut checks, &mut Vec::new()), 0);
    }
    // tests/test_doctor.py::test_run_doctor_prints_quarantine_line
    // tests/test_doctor.py::test_run_doctor_omits_empty_quarantine_line
    #[test]
    fn quarantine_optional() {
        for value in [Some("Held: 1 segment not sent".to_owned()), None] {
            let mut checks = FakeChecks::all(Severity::Ok);
            checks.quarantine = value.clone();
            let mut out = Vec::new();
            run_doctor(&mut checks, &mut out);
            let rendered = String::from_utf8(out).unwrap();
            // Assert against the fixture itself rather than a separately-copied literal:
            // the previous form pinned its own substring and silently stopped matching the
            // line it was meant to be checking when that line's wording changed.
            match &value {
                Some(line) => assert!(rendered.contains(line.as_str())),
                None => assert!(!rendered.contains("Held:")),
            }
        }
    }
    // aggregation keeps warnings non-fatal and failures fatal for each warn-capable slot.
    // The decision-core tests below exercise the native warning branches themselves.
    #[test]
    fn warn_capable_matrix() {
        for index in [0, 1, 6, 7] {
            for severity in [Severity::Warn, Severity::Ok, Severity::Fail] {
                let mut checks = FakeChecks::all(Severity::Ok);
                checks.values[index].severity = severity;
                let mut out = Vec::new();
                let code = run_doctor(&mut checks, &mut out);
                assert_eq!(code, if severity == Severity::Fail { 1 } else { 0 });
            }
        }
    }
    // tests/test_doctor.py::test_session_type_wayland_ok
    // tests/test_doctor.py::test_session_type_x11_ok
    // tests/test_doctor.py::test_session_type_unset_warns
    // tests/test_doctor.py::test_session_type_unknown_warns
    #[test]
    fn session_warn_and_ok_matrix() {
        assert_eq!(session_type_result(Some("wayland")).severity, Severity::Ok);
        assert_eq!(session_type_result(Some("x11")).severity, Severity::Ok);
        assert_eq!(session_type_result(None).severity, Severity::Warn);
        assert_eq!(session_type_result(Some("tty")).severity, Severity::Warn);
    }
    // tests/test_doctor.py::TestCheckX11Capture::test_wayland_session_not_applicable
    // tests/test_doctor.py::TestCheckX11Capture::test_no_display_no_x11_session_not_applicable
    // tests/test_doctor.py::TestCheckX11Capture::test_x11_session_no_display_fails
    // tests/test_doctor.py::TestCheckX11Capture::test_display_set_xrandr_missing_fails
    // tests/test_doctor.py::TestCheckX11Capture::test_display_set_ximagesrc_missing_fails
    // tests/test_doctor.py::TestCheckX11Capture::test_all_present_ok
    #[test]
    fn x11_capture_decision_matrix() {
        let wayland = x11_result(
            "wayland",
            None,
            Err("ignored".into()),
            Err("ignored".into()),
        );
        assert_eq!(wayland.severity, Severity::Ok);
        assert_eq!(wayland.detail, "not applicable (wayland session)");

        let no_display = x11_result("", None, Err("ignored".into()), Err("ignored".into()));
        assert_eq!(no_display.severity, Severity::Ok);
        assert_eq!(no_display.detail, "not applicable (no X11 display)");

        let missing_display = x11_result("x11", None, Ok(()), Ok(Vec::new()));
        assert_eq!(missing_display.severity, Severity::Fail);
        assert!(missing_display.detail.starts_with("DISPLAY not set;"));

        let randr = x11_result(
            "x11",
            Some(":0"),
            Err("extension unavailable".into()),
            Ok(Vec::new()),
        );
        assert_eq!(randr.severity, Severity::Fail);
        assert!(
            randr
                .detail
                .contains("X11 RandR unavailable: extension unavailable")
        );

        let ximagesrc = x11_result("x11", Some(":0"), Ok(()), Ok(vec!["ximagesrc".into()]));
        assert_eq!(ximagesrc.severity, Severity::Fail);
        assert!(ximagesrc.detail.starts_with("ximagesrc missing;"));

        let present = x11_result("x11", Some(":0"), Ok(()), Ok(Vec::new()));
        assert_eq!(present.severity, Severity::Ok);
        assert_eq!(present.detail, "X11 RandR and ximagesrc available");
    }
    // X11's in-process GStreamer initialization failure names the failure and remedy.
    #[test]
    fn x11_capture_gstreamer_initialization_failure() {
        let result = x11_result(
            "x11",
            Some(":0"),
            Ok(()),
            Err("registry unavailable".into()),
        );
        assert_eq!(result.severity, Severity::Fail);
        assert!(result.detail.contains("registry unavailable"));
        assert!(result.detail.contains("install GStreamer 1.x"));
    }
    // native GStreamer decision copy covers success, ordered missing names, and init failure.
    #[test]
    fn gstreamer_decision_matrix() {
        let present = gstreamer_result(Ok(Vec::new()));
        assert_eq!(present.severity, Severity::Ok);
        assert_eq!(present.detail, "pipewiresrc, vp8enc, and webmmux available");

        let one = gstreamer_result(Ok(vec!["vp8enc".into()]));
        assert_eq!(one.severity, Severity::Fail);
        assert!(one.detail.contains("element vp8enc missing"));

        let many = gstreamer_result(Ok(vec!["pipewiresrc".into(), "webmmux".into()]));
        assert_eq!(many.severity, Severity::Fail);
        assert!(
            many.detail
                .contains("elements pipewiresrc, webmmux missing")
        );

        let init = gstreamer_result(Err("registry unavailable".into()));
        assert_eq!(init.severity, Severity::Fail);
        assert!(init.detail.contains("registry unavailable"));
        assert!(init.detail.contains("install GStreamer 1.x"));
    }
    // the native Pulse decision reports both reachability outcomes with a remedy.
    #[test]
    fn pulse_decision_matrix() {
        let reachable = pulse_result(Ok(()));
        assert_eq!(reachable.severity, Severity::Ok);
        assert!(reachable.detail.contains("server reachable"));

        let unreachable = pulse_result(Err("connection refused".into()));
        assert_eq!(unreachable.severity, Severity::Fail);
        assert!(unreachable.detail.contains("connection refused"));
        assert!(
            unreachable
                .detail
                .contains("start PipeWire Pulse or PulseAudio")
        );
    }
    // the native systemd decision covers success, empty output, and runner errors.
    #[test]
    fn systemd_decision_matrix() {
        let running = systemd_result(Ok(Some((true, "running".into()))));
        assert_eq!(running.severity, Severity::Ok);
        assert_eq!(running.detail, "running");

        let degraded = systemd_result(Ok(Some((false, "degraded".into()))));
        assert_eq!(degraded.severity, Severity::Warn);
        assert_eq!(degraded.detail, "degraded");

        let bus_failed = systemd_result(Ok(Some((
            false,
            "Failed to connect to user scope bus via local transport: No such file or directory"
                .into(),
        ))));
        assert_eq!(bus_failed.severity, Severity::Fail);
        assert!(bus_failed.detail.contains("Failed to connect"));
        assert!(
            bus_failed
                .detail
                .contains("run inside a systemd user session")
        );

        let empty = systemd_result(Ok(None));
        assert_eq!(empty.severity, Severity::Fail);
        assert!(empty.detail.contains("run inside a systemd user session"));

        let failed = systemd_result(Err("timed out".into()));
        assert_eq!(failed.severity, Severity::Fail);
        assert!(failed.detail.contains("timed out"));
        assert!(failed.detail.contains("run inside a systemd user session"));
    }
    // tests/test_doctor.py::TestCheckX11Capture::test_no_display_no_x11_session_not_applicable
    // Python treats an empty DISPLAY value as absent.
    #[test]
    fn empty_display_is_absent() {
        assert_eq!(display_value(Some(String::new())), None);
        assert_eq!(display_value(Some(":0".into())).as_deref(), Some(":0"));
    }
    // tests/test_doctor.py::test_check_portal_registered_returns_ok
    // tests/test_doctor.py::test_check_portal_x11_not_registered_returns_warn
    // tests/test_doctor.py::test_check_portal_not_registered_returns_fail
    // tests/test_doctor.py::test_check_portal_bus_unreachable_returns_fail
    #[test]
    fn portal_warn_ok_fail_matrix() {
        assert_eq!(portal_result(Ok(true), false).severity, Severity::Ok);
        assert_eq!(portal_result(Ok(false), true).severity, Severity::Warn);
        assert_eq!(portal_result(Ok(false), false).severity, Severity::Fail);
        let unreachable = portal_result(Err("no bus".into()), false);
        assert_eq!(unreachable.severity, Severity::Fail);
        assert!(unreachable.detail.contains("unreachable"));
        assert!(unreachable.detail.contains("no bus"));
    }
    // tests/test_doctor.py::test_check_portal_timeout_returns_fail
    #[tokio::test]
    async fn portal_timeout_is_bounded() {
        let result = portal_with_timeout(
            async {
                tokio::time::sleep(Duration::from_secs(1)).await;
                Ok(true)
            },
            Duration::from_millis(1),
        )
        .await;
        assert_eq!(result, Err(()));
    }
    // the panel-icon check reports installed, enabled and live-watcher separately,
    // and splits "installed" again where only a session restart can finish the job.
    #[test]
    fn panel_icon_reports_seven_distinct_answers() {
        let answers = [
            PanelIconReadiness::Available,
            PanelIconReadiness::NotApplicable,
            PanelIconReadiness::Unknown,
            PanelIconReadiness::ExtensionActiveNoHost,
            PanelIconReadiness::ExtensionOff,
            PanelIconReadiness::ExtensionNeedsRelogin,
            PanelIconReadiness::ExtensionMissing,
        ]
        .map(panel_icon_result);
        assert_eq!(
            answers.clone().map(|answer| answer.severity),
            [
                Severity::Ok,
                Severity::Ok,
                Severity::Warn,
                Severity::Warn,
                Severity::Warn,
                Severity::Warn,
                Severity::Warn
            ]
        );
        let details: Vec<&str> = answers
            .iter()
            .map(|answer| answer.detail.as_str())
            .collect();
        let mut unique = details.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(
            unique.len(),
            details.len(),
            "each answer must be distinguishable from the others"
        );
        assert!(answers.iter().all(|answer| answer.name == "panel icon"));
    }

    // never `ok` for an installed-but-disabled extension. This was the false green
    // the old check produced, so it gets its own assertion rather than riding in the
    // matrix above.
    // a probe that could not answer is never a green line. This is the other
    // direction of the same defect the check exists to fix.
    #[test]
    fn a_probe_that_could_not_answer_is_never_reported_ok() {
        let answer = panel_icon_result(PanelIconReadiness::Unknown);
        assert_eq!(answer.severity, Severity::Warn);
        assert_ne!(
            answer.detail,
            panel_icon_result(PanelIconReadiness::NotApplicable).detail,
            "a wedged bus must not read as a non-GNOME desktop"
        );
    }

    #[test]
    fn an_installed_but_disabled_extension_is_never_reported_ok() {
        let answer = panel_icon_result(PanelIconReadiness::ExtensionOff);
        assert_eq!(answer.severity, Severity::Warn);
        assert_ne!(answer.severity, Severity::Ok);
        assert!(answer.detail.contains("off"));
    }

    // every answer fits doctor's own report layout.
    #[test]
    fn panel_icon_answers_fit_the_report_layout() {
        for readiness in [
            PanelIconReadiness::Available,
            PanelIconReadiness::NotApplicable,
            PanelIconReadiness::Unknown,
            PanelIconReadiness::ExtensionActiveNoHost,
            PanelIconReadiness::ExtensionOff,
            PanelIconReadiness::ExtensionNeedsRelogin,
            PanelIconReadiness::ExtensionMissing,
        ] {
            let answer = panel_icon_result(readiness);
            assert!(answer.name.len() <= 28, "{readiness:?} name");
            assert!(answer.detail.len() <= 80, "{readiness:?} detail");
        }
    }
    // tests/test_doctor.py::test_check_sync_health_update_needed
    // sync health covers connected, warning, and failing doctor surfaces.
    #[test]
    fn sync_health_warn_ok_fail_matrix() {
        use crate::{
            private_link::LinkFactState,
            sync_health::{ErrorType, SyncFacts},
        };
        let connected = SyncFacts {
            pending_confirmed: Some(0),
            last_successful_contact: Some(100.0),
            last_successful_sync: Some(100.0),
            link: Some(LinkFactState {
                carrier_proven: true,
                observer_registered: true,
                ..LinkFactState::default()
            }),
            ..Default::default()
        };
        let offline = SyncFacts {
            last_error_class: Some(ErrorType::Transient),
            ..Default::default()
        };
        let update = SyncFacts {
            last_error_class: Some(ErrorType::Incompatible),
            last_error_code: Some(404),
            ..Default::default()
        };
        assert_eq!(
            sync_health_result(derive_health(&connected, 100.0, 600.0)).severity,
            Severity::Ok
        );
        assert_eq!(
            sync_health_result(derive_health(&offline, 100.0, 600.0)).severity,
            Severity::Warn
        );
        assert_eq!(
            sync_health_result(derive_health(&SyncFacts::default(), 100.0, 600.0)).severity,
            Severity::Warn
        );
        assert_eq!(
            sync_health_result(derive_health(&update, 100.0, 600.0)).severity,
            Severity::Fail
        );
    }
    // tests/test_doctor.py::test_check_exception_renders_as_fail
    #[test]
    fn panic_renders_fail() {
        struct Panic(FakeChecks);
        impl DoctorChecks for Panic {
            fn session_type(&mut self) -> CheckResult {
                panic!("boom")
            }
            fn desktop_session(&mut self) -> CheckResult {
                self.0.take()
            }
            fn portal(&mut self) -> CheckResult {
                self.0.take()
            }
            fn pulse(&mut self) -> CheckResult {
                self.0.take()
            }
            fn gstreamer(&mut self) -> CheckResult {
                self.0.take()
            }
            fn x11(&mut self) -> CheckResult {
                self.0.take()
            }
            fn systemd(&mut self) -> CheckResult {
                self.0.take()
            }
            fn panel_icon(&mut self) -> CheckResult {
                self.0.take()
            }
            fn windows(&mut self) -> CheckResult {
                self.0.take()
            }
            fn sync_health(&mut self) -> CheckResult {
                self.0.take()
            }
            fn quarantine(&mut self) -> Option<String> {
                None
            }
        }
        let mut value = Panic(FakeChecks::all(Severity::Ok));
        assert_eq!(run_doctor(&mut value, &mut Vec::new()), 1);
    }

    struct NoDesktop(FakeChecks);
    impl DoctorChecks for NoDesktop {
        fn session_type(&mut self) -> CheckResult {
            self.0.session_type()
        }
        fn desktop_session(&mut self) -> CheckResult {
            self.0.desktop_session()
        }
        fn portal(&mut self) -> CheckResult {
            self.0.portal()
        }
        fn pulse(&mut self) -> CheckResult {
            self.0.pulse()
        }
        fn gstreamer(&mut self) -> CheckResult {
            self.0.gstreamer()
        }
        fn x11(&mut self) -> CheckResult {
            self.0.x11()
        }
        fn systemd(&mut self) -> CheckResult {
            self.0.systemd()
        }
        fn panel_icon(&mut self) -> CheckResult {
            self.0.panel_icon()
        }
        fn windows(&mut self) -> CheckResult {
            self.0.windows()
        }
        fn sync_health(&mut self) -> CheckResult {
            self.0.sync_health()
        }
        fn quarantine(&mut self) -> Option<String> {
            None
        }
        fn desktop_not_applicable(&mut self) -> Option<&'static str> {
            Some("no desktop session")
        }
    }

    struct CaptureOff(FakeChecks);
    impl DoctorChecks for CaptureOff {
        fn session_type(&mut self) -> CheckResult {
            self.0.session_type()
        }
        fn desktop_session(&mut self) -> CheckResult {
            self.0.desktop_session()
        }
        fn portal(&mut self) -> CheckResult {
            self.0.portal()
        }
        fn pulse(&mut self) -> CheckResult {
            self.0.pulse()
        }
        fn gstreamer(&mut self) -> CheckResult {
            self.0.gstreamer()
        }
        fn x11(&mut self) -> CheckResult {
            self.0.x11()
        }
        fn systemd(&mut self) -> CheckResult {
            CheckResult::ok("systemd --user", "ok")
        }
        fn panel_icon(&mut self) -> CheckResult {
            CheckResult::ok("panel icon", "ok")
        }
        fn windows(&mut self) -> CheckResult {
            CheckResult::ok("app windows", "ok")
        }
        fn sync_health(&mut self) -> CheckResult {
            CheckResult::ok("sync health", "ok")
        }
        fn desktop_not_applicable(&mut self) -> Option<&'static str> {
            Some("desktop capture is off")
        }
        fn desktop_capture_off(&mut self) -> bool {
            true
        }
        fn quarantine(&mut self) -> Option<String> {
            None
        }
    }

    #[test]
    fn with_desktop_capture_off_an_unreachable_session_check_does_not_fail() {
        let mut out = Vec::new();
        assert_eq!(
            run_doctor(&mut CaptureOff(FakeChecks::all(Severity::Fail)), &mut out),
            0,
            "{}",
            String::from_utf8_lossy(&out)
        );
    }

    #[test]
    fn with_no_desktop_the_desktop_checks_are_not_applicable_and_do_not_fail() {
        let mut out = Vec::new();
        let code = run_doctor(&mut NoDesktop(FakeChecks::all(Severity::Fail)), &mut out);
        let out = String::from_utf8(out).unwrap();
        for name in DESKTOP_ONLY_CHECKS {
            let line = out.lines().find(|line| line.contains(name)).unwrap();
            assert!(line.starts_with(Severity::NotApplicable.label()), "{out}");
        }
        assert_eq!(code, 1, "the checks that still apply can fail");

        let mut out = Vec::new();
        assert_eq!(
            run_doctor(&mut NoDesktop(FakeChecks::all(Severity::Ok)), &mut out),
            0
        );
    }

    #[test]
    fn with_a_desktop_a_failing_portal_still_fails() {
        let mut out = Vec::new();
        assert_eq!(
            run_doctor(&mut FakeChecks::all(Severity::Fail), &mut out),
            1
        );
        let out = String::from_utf8(out).unwrap();
        assert!(!out.contains("n/a"), "{out}");
    }

    #[test]
    fn doctor_sync_health_respects_dbus_live_and_headless_persisted_refused_flags() {
        use crate::{
            private_link::LinkFactState,
            sync_health::{ProcessEpoch, SyncFacts, save_facts},
        };
        let t = tempfile::tempdir().unwrap();
        let now = 1_000.0;
        let persisted = SyncFacts {
            last_successful_contact: Some(now),
            pending_confirmed: Some(0),
            has_refused: true,
            link: Some(LinkFactState {
                carrier_proven: true,
                observer_registered: true,
                ..Default::default()
            }),
            link_epoch: Some(ProcessEpoch::for_test(4)),
            ..Default::default()
        };
        save_facts(t.path(), &persisted).unwrap();
        let loaded = load_facts_with_liveness(t.path(), PrivateStateLockLiveness::LiveOwner);

        let mut headless = derive_health(&loaded, now, 600.0);
        crate::cli::apply_live_owner_held_flags(&mut headless, &loaded, None);
        let headless_check = sync_health_result(headless);
        assert_eq!(headless_check.severity, Severity::Ok);
        assert_eq!(headless_check.detail, text!("linux.health.syncconnected"));

        let mut live_cleared = derive_health(&loaded, now, 600.0);
        crate::cli::apply_live_owner_held_flags(&mut live_cleared, &loaded, Some((false, false)));
        let cleared_check = sync_health_result(live_cleared);
        assert_eq!(cleared_check.severity, Severity::Ok);
        assert_ne!(cleared_check.detail, text!("linux.health.syncconnected"));
    }
}
