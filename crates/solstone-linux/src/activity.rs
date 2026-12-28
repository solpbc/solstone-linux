// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

pub mod dbus;
pub mod wayland_idle;
pub mod x11;

use std::{
    env,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use crate::desktop_session::DesktopKind;
use crate::observer::{ActivityProbe, ActivityState};

pub const DBUS_TIMEOUT: Duration = Duration::from_secs(2);
pub const POLL_INTERVAL: Duration = Duration::from_secs(5);

#[cfg(feature = "glow")]
static WATCH_NOTIFY: std::sync::OnceLock<Arc<tokio::sync::Notify>> = std::sync::OnceLock::new();
#[cfg(feature = "glow")]
static WATCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "glow")]
pub(crate) fn watch_notify() -> Arc<tokio::sync::Notify> {
    Arc::clone(WATCH_NOTIFY.get_or_init(|| Arc::new(tokio::sync::Notify::new())))
}

#[cfg(feature = "glow")]
pub(crate) fn watch_lock(enabled: bool) {
    WATCHING.store(enabled, std::sync::atomic::Ordering::Release);
    if enabled {
        // Permit-retaining wake so a transition between the WATCHING load and
        // wait_next() entering select! is never lost.
        watch_notify().notify_one();
    }
}
pub const IDLE_THRESHOLD: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackendOutcome<T> {
    Available(T),
    Absent,
    Broken(String),
}

impl<T> BackendOutcome<T> {
    pub fn is_bound(&self) -> bool {
        matches!(self, Self::Available(_))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerObservation {
    pub power_save: bool,
    pub readable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenSaverSpec {
    pub key: &'static str,
    pub bus: &'static str,
    pub path: &'static str,
}

pub const FDO: ScreenSaverSpec = ScreenSaverSpec {
    key: "fdo",
    bus: "org.freedesktop.ScreenSaver",
    path: "/ScreenSaver",
};
pub const GNOME: ScreenSaverSpec = ScreenSaverSpec {
    key: "gnome",
    bus: "org.gnome.ScreenSaver",
    path: "/org/gnome/ScreenSaver",
};
pub const CINNAMON: ScreenSaverSpec = ScreenSaverSpec {
    key: "cinnamon",
    bus: "org.cinnamon.ScreenSaver",
    path: "/org/cinnamon/ScreenSaver",
};
pub const XFCE: ScreenSaverSpec = ScreenSaverSpec {
    key: "xfce",
    bus: "org.xfce.ScreenSaver",
    path: "/org/xfce/ScreenSaver",
};
pub const MATE: ScreenSaverSpec = ScreenSaverSpec {
    key: "mate",
    bus: "org.mate.ScreenSaver",
    path: "/org/mate/ScreenSaver",
};
const GNOME_LOCK_CHAIN: &[ScreenSaverSpec] = &[GNOME, CINNAMON, XFCE, MATE];
const DEFAULT_LOCK_CHAIN: &[ScreenSaverSpec] = &[FDO, GNOME, CINNAMON, XFCE, MATE];

/// How a D-Bus lookup that ran out of time reads in its error.
pub(crate) const TIMED_OUT: &str = "timed out after";

/// logind's `LockedHint` is only kept up to date by some desktops.
fn logind_allowed(desktop: &str) -> bool {
    desktop_has_token(desktop, "gnome") || desktop_has_token(desktop, "kde")
}

/// What the last resolve asked about the screen lock.
#[derive(Clone, Debug, Default)]
pub struct LockLookups {
    /// The desktop name that chose which services were asked.
    pub desktop: String,
    /// The lookups that failed.
    pub errors: Vec<String>,
}

#[cfg(feature = "glow")]
impl LockLookups {
    /// What was asked and what failed, as technical text for whoever is
    /// looking into it.
    pub(crate) fn report(&self) -> String {
        let mut asked: Vec<_> = lock_chain(&self.desktop)
            .iter()
            .map(|spec| spec.bus)
            .collect();
        if logind_allowed(&self.desktop) {
            asked.push("org.freedesktop.login1.Session LockedHint");
        }
        let desktop = if self.desktop.is_empty() {
            "unknown"
        } else {
            &self.desktop
        };
        let mut report = format!("desktop: {desktop}\nasked: {}", asked.join(", "));
        for error in &self.errors {
            report.push('\n');
            report.push_str(error);
        }
        report
    }
}

pub fn lock_chain(desktop: &str) -> &'static [ScreenSaverSpec] {
    if desktop_has_token(desktop, "gnome") {
        GNOME_LOCK_CHAIN
    } else {
        DEFAULT_LOCK_CHAIN
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockSignal {
    Lock,
    Unlock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleEdge {
    Idled,
    Resumed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DpmsPower {
    On,
    Standby,
    Suspend,
    Off,
}

pub trait SessionBusOps {
    fn get_active(&mut self, spec: &ScreenSaverSpec) -> BackendOutcome<bool>;
    fn name_has_owner(&mut self, bus: &'static str) -> BackendOutcome<bool>;
    fn mutter_power_mode(&mut self) -> BackendOutcome<i32>;
    fn mutter_idletime_ms(&mut self) -> BackendOutcome<u64>;
}

pub trait SystemBusOps {
    fn subscribe(&mut self) -> Result<(), String>;
    fn locked_hint(&mut self) -> BackendOutcome<bool>;
    fn drain_lock_signals(&mut self) -> Vec<LockSignal>;
}

pub trait WaylandIdleOps {
    fn bind(&mut self) -> BackendOutcome<()>;
    fn drain_edges(&mut self) -> Vec<IdleEdge>;
}

pub trait XActivityOps {
    fn dpms_state(&mut self) -> BackendOutcome<DpmsPower>;
    fn screensaver_idle_ms(&mut self) -> BackendOutcome<u64>;
    fn dpms_available(&mut self) -> bool;
    fn screensaver_available(&mut self) -> bool;
}

#[derive(Default)]
pub struct CacheState {
    pub lock_signal: SignalCache<bool>,
    pub subscription_attempted: bool,
    pub wayland_idle: bool,
    /// Set once `ext-idle-notify-v1` has delivered an edge. Binding alone is not a sample.
    pub wayland_idle_known: bool,
    pub warnings: Vec<ActivityLog>,
    /// Replaced by each resolve.
    pub lock_lookups: LockLookups,
    mutter_warned: bool,
    dpms_warned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActivityLogLevel {
    Warning,
    Debug,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityLog {
    pub level: ActivityLogLevel,
    pub message: String,
}

fn warning(message: String) -> ActivityLog {
    ActivityLog {
        level: ActivityLogLevel::Warning,
        message,
    }
}

pub fn resolve(
    desktop: &str,
    session_type: &str,
    session: &mut impl SessionBusOps,
    system: &mut impl SystemBusOps,
    wayland: &mut impl WaylandIdleOps,
    x: &mut impl XActivityOps,
    cache: &mut CacheState,
) -> (ActivityState, BoundBackends) {
    let logind_allowed = logind_allowed(desktop);
    cache.lock_lookups = LockLookups {
        desktop: desktop.to_owned(),
        errors: Vec::new(),
    };
    if logind_allowed && !cache.subscription_attempted {
        cache.subscription_attempted = true;
        if let Err(error) = system.subscribe() {
            cache
                .warnings
                .push(warning(format!("logind lock subscription failed: {error}")));
        }
    }
    if logind_allowed {
        for signal in system.drain_lock_signals() {
            cache.lock_signal.warm(matches!(signal, LockSignal::Lock));
        }
    }

    let mut bound = BoundBackends::default();
    let mut chain_answer = None;
    for spec in lock_chain(desktop) {
        match session.get_active(spec) {
            BackendOutcome::Available(value) => {
                set_lock_bound(&mut bound, spec.key);
                chain_answer = Some(value);
                break;
            }
            BackendOutcome::Absent => {}
            BackendOutcome::Broken(error) => {
                let failed = format!("{} lock backend failed: {error}", spec.bus);
                cache.lock_lookups.errors.push(failed.clone());
                cache.warnings.push(warning(failed));
            }
        }
    }
    let logind = if logind_allowed {
        if let Some(value) = cache.lock_signal.take_for_poll() {
            BackendOutcome::Available(value)
        } else {
            system.locked_hint()
        }
    } else {
        BackendOutcome::Absent
    };
    if let BackendOutcome::Broken(error) = &logind {
        cache.lock_lookups.errors.push(format!(
            "org.freedesktop.login1 lock lookup failed: {error}"
        ));
    }
    bound.logind_lock = logind.is_bound();
    if chain_answer.is_some()
        && let BackendOutcome::Available(value) = &logind
    {
        cache.warnings.push(ActivityLog {
            level: ActivityLogLevel::Debug,
            message: format!("logind LockedHint corroboration: locked={value}"),
        });
    }
    let locked = chain_answer.unwrap_or(matches!(logind, BackendOutcome::Available(true)));

    let power = match session.mutter_power_mode() {
        BackendOutcome::Available(mode) => {
            bound.mutter_power = true;
            mutter_power(mode)
        }
        BackendOutcome::Absent => resolve_x_power(session_type, x, cache, &mut bound),
        BackendOutcome::Broken(error) => {
            warn_once(
                &mut cache.warnings,
                &mut cache.mutter_warned,
                "Mutter",
                error,
            );
            resolve_x_power(session_type, x, cache, &mut bound)
        }
    };

    let (user_idle, idle_observed) = match wayland.bind() {
        BackendOutcome::Available(()) => {
            bound.wayland_idle = true;
            let mut saw_edge = false;
            for edge in wayland.drain_edges() {
                cache.wayland_idle = matches!(edge, IdleEdge::Idled);
                saw_edge = true;
            }
            if saw_edge {
                cache.wayland_idle_known = true;
            }
            (cache.wayland_idle, cache.wayland_idle_known)
        }
        BackendOutcome::Absent | BackendOutcome::Broken(_) => match session.mutter_idletime_ms() {
            BackendOutcome::Available(ms) => {
                bound.mutter_idle = true;
                (ms >= IDLE_THRESHOLD.as_millis() as u64, true)
            }
            BackendOutcome::Absent | BackendOutcome::Broken(_) => match x.screensaver_idle_ms() {
                BackendOutcome::Available(ms) => {
                    bound.x11_idle = true;
                    (ms >= IDLE_THRESHOLD.as_millis() as u64, true)
                }
                BackendOutcome::Absent | BackendOutcome::Broken(_) => (false, false),
            },
        },
    };
    let mut resolved = state(locked, power, user_idle);
    resolved.idle_observed = idle_observed;
    (resolved, bound)
}

impl CacheState {
    /// For a Wayland idle connection that was dropped or remade. The compositor sends
    /// `resumed` only after `idled`, so an idle reading carried over to a new
    /// connection would never clear while the owner works.
    pub fn forget_wayland_idle(&mut self) {
        self.wayland_idle = false;
        self.wayland_idle_known = false;
    }

    pub fn take_warnings(&mut self) -> Vec<ActivityLog> {
        std::mem::take(&mut self.warnings)
    }
}

pub fn probe_backends(
    desktop: &str,
    session_type: &str,
    session: &mut impl SessionBusOps,
    system: &mut impl SystemBusOps,
    wayland: &mut impl WaylandIdleOps,
    x: &mut impl XActivityOps,
) -> (BoundBackends, Vec<String>) {
    let mut bound = BoundBackends::default();
    let mut warnings = Vec::new();
    // Inventory is independent of answer selection: report every owned service,
    // including FDO on GNOME even though the lock chain deliberately skips it.
    for spec in DEFAULT_LOCK_CHAIN {
        match session.name_has_owner(spec.bus) {
            BackendOutcome::Available(true) => set_lock_bound(&mut bound, spec.key),
            BackendOutcome::Broken(error) => warnings.push(format!(
                "NameHasOwner probe failed for {}: {error}",
                spec.bus
            )),
            BackendOutcome::Available(false) | BackendOutcome::Absent => {}
        }
    }
    if desktop_has_token(desktop, "gnome") || desktop_has_token(desktop, "kde") {
        bound.logind_lock = system.locked_hint().is_bound();
    }
    match session.name_has_owner("org.gnome.Mutter.DisplayConfig") {
        BackendOutcome::Available(true) => bound.mutter_power = true,
        BackendOutcome::Broken(error) => warnings.push(format!(
            "NameHasOwner probe failed for org.gnome.Mutter.DisplayConfig: {error}"
        )),
        BackendOutcome::Available(false) | BackendOutcome::Absent => {}
    }
    bound.dpms_power = session_type.eq_ignore_ascii_case("x11") && x.dpms_available();
    bound.wayland_idle = wayland.bind().is_bound();
    match session.name_has_owner("org.gnome.Mutter.IdleMonitor") {
        BackendOutcome::Available(true) => bound.mutter_idle = true,
        BackendOutcome::Broken(error) => warnings.push(format!(
            "NameHasOwner probe failed for org.gnome.Mutter.IdleMonitor: {error}"
        )),
        BackendOutcome::Available(false) | BackendOutcome::Absent => {}
    }
    bound.x11_idle = x.screensaver_available();
    (bound, warnings)
}

fn resolve_x_power(
    session_type: &str,
    x: &mut impl XActivityOps,
    cache: &mut CacheState,
    bound: &mut BoundBackends,
) -> PowerObservation {
    if !session_type.eq_ignore_ascii_case("x11") {
        return PowerObservation::default();
    }
    match x.dpms_state() {
        BackendOutcome::Available(value) => {
            bound.dpms_power = true;
            PowerObservation {
                power_save: !matches!(value, DpmsPower::On),
                readable: true,
            }
        }
        BackendOutcome::Absent => PowerObservation::default(),
        BackendOutcome::Broken(error) => {
            warn_once(&mut cache.warnings, &mut cache.dpms_warned, "DPMS", error);
            PowerObservation::default()
        }
    }
}

fn warn_once(warnings: &mut Vec<ActivityLog>, warned: &mut bool, backend: &str, error: String) {
    warnings.push(ActivityLog {
        level: if *warned {
            ActivityLogLevel::Debug
        } else {
            ActivityLogLevel::Warning
        },
        message: format!("{backend} backend failed: {error}"),
    });
    *warned = true;
}

fn set_lock_bound(bound: &mut BoundBackends, key: &str) {
    match key {
        "fdo" => bound.fdo_lock = true,
        "gnome" => bound.gnome_lock = true,
        "cinnamon" => bound.cinnamon_lock = true,
        "xfce" => bound.xfce_lock = true,
        "mate" => bound.mate_lock = true,
        _ => {}
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SignalCache<T> {
    warmed: Option<T>,
}

impl<T> SignalCache<T> {
    pub fn warm(&mut self, value: T) {
        self.warmed = Some(value);
    }

    pub fn take_for_poll(&mut self) -> Option<T> {
        self.warmed.take()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoundBackends {
    pub fdo_lock: bool,
    pub gnome_lock: bool,
    pub cinnamon_lock: bool,
    pub xfce_lock: bool,
    pub mate_lock: bool,
    pub logind_lock: bool,
    pub mutter_power: bool,
    pub dpms_power: bool,
    pub wayland_idle: bool,
    pub mutter_idle: bool,
    pub x11_idle: bool,
}

impl BoundBackends {
    pub fn lock_signal(self) -> Option<&'static str> {
        for (yes, name) in [
            (self.fdo_lock, "org.freedesktop.ScreenSaver"),
            (self.gnome_lock, "org.gnome.ScreenSaver"),
            (self.cinnamon_lock, "org.cinnamon.ScreenSaver"),
            (self.xfce_lock, "org.xfce.ScreenSaver"),
            (self.mate_lock, "org.mate.ScreenSaver"),
            (self.logind_lock, "logind LockedHint"),
        ] {
            if yes {
                return Some(name);
            }
        }
        None
    }

    pub fn idle_signal(self) -> Option<&'static str> {
        if self.wayland_idle {
            Some("ext-idle-notify-v1")
        } else if self.mutter_idle {
            Some("Mutter IdleMonitor")
        } else if self.x11_idle {
            Some("XScreenSaver")
        } else {
            None
        }
    }

    fn any_lock(self) -> bool {
        self.fdo_lock
            || self.gnome_lock
            || self.cinnamon_lock
            || self.xfce_lock
            || self.mate_lock
            || self.logind_lock
    }

    fn any_power(self) -> bool {
        self.mutter_power || self.dpms_power
    }

    fn any_idle(self) -> bool {
        self.wayland_idle || self.mutter_idle || self.x11_idle
    }
}

pub fn startup_report(bound: &BoundBackends) -> (Vec<String>, bool) {
    let mut lock = Vec::new();
    let mut power = Vec::new();
    let mut idle = Vec::new();
    for (yes, name) in [
        (bound.fdo_lock, "org.freedesktop.ScreenSaver"),
        (bound.gnome_lock, "org.gnome.ScreenSaver"),
        (bound.cinnamon_lock, "org.cinnamon.ScreenSaver"),
        (bound.xfce_lock, "org.xfce.ScreenSaver"),
        (bound.mate_lock, "org.mate.ScreenSaver"),
        (bound.logind_lock, "logind LockedHint"),
    ] {
        if yes {
            lock.push(name);
        }
    }
    for (yes, name) in [
        (bound.mutter_power, "Mutter PowerSaveMode"),
        (bound.dpms_power, "X11 DPMS"),
    ] {
        if yes {
            power.push(name);
        }
    }
    for (yes, name) in [
        (bound.wayland_idle, "ext-idle-notify-v1"),
        (bound.mutter_idle, "Mutter IdleMonitor"),
        (bound.x11_idle, "XScreenSaver"),
    ] {
        if yes {
            idle.push(name);
        }
    }
    let lines = vec![
        format!("Screen lock backends: {}", display_names(&lock)),
        format!("Power save backends: {}", display_names(&power)),
        format!("User idle backends: {}", display_names(&idle)),
    ];
    // Deliberate adjustment from activity.py:249-255: an idle source prevents
    // always-capture mode even when no lock or power source is bound.
    let always_capture = !bound.any_lock() && !bound.any_power() && !bound.any_idle();
    (lines, always_capture)
}

fn display_names(names: &[&str]) -> String {
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

pub fn desktop_has_token(desktop: &str, wanted: &str) -> bool {
    desktop
        .split(':')
        .any(|token| token.trim().eq_ignore_ascii_case(wanted))
}

pub fn mutter_power(mode: i32) -> PowerObservation {
    PowerObservation {
        power_save: mode != 0,
        readable: true,
    }
}

pub fn state(lock: bool, power: PowerObservation, user_idle: bool) -> ActivityState {
    ActivityState {
        screen_locked: lock,
        power_save: power.power_save,
        user_idle,
        power_unreadable: !power.readable,
        idle_observed: false,
        ..ActivityState::default()
    }
}

#[derive(Clone, Debug, Default)]
pub struct ActivityFacts {
    pub sampled: Option<std::time::Instant>,
    pub bound: BoundBackends,
    pub kind: Option<DesktopKind>,
    pub display: Option<String>,
    /// Copied from the same probe as `ActivityState.session_epoch`. A mismatch refuses X11.
    pub session_epoch: u64,
    pub desktop_token: String,
    pub sway_socket: Option<String>,
    /// What the same probe asked about the screen lock.
    pub lock_lookups: LockLookups,
}

pub trait ActivityOps: Send + 'static {
    fn probe_once(&mut self) -> (ActivityState, BoundBackends);

    /// What the last `probe_once` asked about the screen lock.
    fn lock_lookups(&self) -> LockLookups;

    fn desktop_facts(&self) -> (Option<DesktopKind>, Option<String>) {
        (None, None)
    }

    fn route_facts(&self) -> (String, Option<String>) {
        (String::new(), None)
    }

    fn wait_next(&mut self, wait: Duration) {
        thread::park_timeout(wait);
    }
}

pub struct CompositeActivityProbe {
    latest: Arc<Mutex<(ActivityState, ActivityFacts)>>,
    observed_facts: ActivityFacts,
}

impl CompositeActivityProbe {
    pub fn spawn() -> Self {
        let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let session_type = env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let latest = Arc::new(Mutex::new((
            ActivityState::default(),
            ActivityFacts::default(),
        )));
        let worker_latest = Arc::clone(&latest);
        if let Err(error) = thread::Builder::new()
            .name("solstone-activity".into())
            .spawn(move || {
                run_worker(
                    dbus::NativeActivitySources::new(desktop, session_type),
                    worker_latest,
                )
            })
        {
            tracing::warn!(%error, "could not start activity worker; defaulting to active");
        }
        Self {
            latest,
            observed_facts: ActivityFacts::default(),
        }
    }

    /// Activity that follows the session `follower` resolves, starting from `initial`
    /// so the first tick already knows whether a session is live.
    pub fn spawn_following(
        follower: crate::desktop_session::SessionFollower,
        initial: ActivityState,
    ) -> Self {
        let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let session_type = env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let latest = Arc::new(Mutex::new((initial, ActivityFacts::default())));
        let worker_latest = Arc::clone(&latest);
        if let Err(error) = thread::Builder::new()
            .name("solstone-activity".into())
            .spawn(move || {
                run_worker(
                    dbus::NativeActivitySources::following(desktop, session_type, follower),
                    worker_latest,
                )
            })
        {
            tracing::warn!(%error, "could not start activity worker; defaulting to active");
        }
        Self {
            latest,
            observed_facts: ActivityFacts::default(),
        }
    }

    pub fn spawn_with_ops<O: ActivityOps>(ops: O) -> Self {
        let latest = Arc::new(Mutex::new((
            ActivityState::default(),
            ActivityFacts::default(),
        )));
        let worker_latest = Arc::clone(&latest);
        let _ = thread::Builder::new()
            .name("solstone-activity".into())
            .spawn(move || run_worker(ops, worker_latest));
        Self {
            latest,
            observed_facts: ActivityFacts::default(),
        }
    }

    pub fn facts(&self) -> ActivityFacts {
        // The worker may already have another measurement. These facts belong
        // to the state returned by this consumer's last probe(), including when
        // both measurements have the same session epoch.
        self.observed_facts.clone()
    }
}

fn run_worker(mut ops: impl ActivityOps, latest: Arc<Mutex<(ActivityState, ActivityFacts)>>) {
    let mut reported = false;
    loop {
        let (next, bound) = ops.probe_once();
        let (kind, display) = ops.desktop_facts();
        let (desktop_token, sway_socket) = ops.route_facts();
        let published_facts = ActivityFacts {
            sampled: Some(std::time::Instant::now()),
            bound,
            kind,
            display,
            session_epoch: next.session_epoch,
            desktop_token,
            sway_socket,
            lock_lookups: ops.lock_lookups(),
        };
        *latest.lock().expect("activity snapshot lock") = (next, published_facts);
        if !reported {
            let (lines, always_capture) = startup_report(&bound);
            for line in lines {
                tracing::info!("{line}");
            }
            if always_capture {
                tracing::warn!("No activity backends available — running in always-capture mode");
            }
            reported = true;
        }
        #[cfg(feature = "glow")]
        if WATCHING.load(std::sync::atomic::Ordering::Acquire) {
            ops.wait_next(Duration::from_millis(250));
            continue;
        }
        ops.wait_next(POLL_INTERVAL);
    }
}

impl ActivityProbe for CompositeActivityProbe {
    fn presence_sampled(&self) -> bool {
        self.observed_facts.sampled.is_some()
    }
    /// Transport absence and exhaustion are normal results. The trait error arm
    /// is reserved for a future probe-wide failure and is practically unused.
    fn probe(&mut self) -> Result<ActivityState, String> {
        let (state, facts) = self.latest.lock().expect("activity snapshot lock").clone();
        self.observed_facts = facts;
        Ok(state)
    }

    fn activity_facts(&self) -> ActivityFacts {
        self.facts()
    }

    fn current_session_epoch(&self) -> u64 {
        self.latest
            .lock()
            .expect("activity snapshot lock")
            .0
            .session_epoch
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, VecDeque};

    #[test]
    fn measurement_facts_stay_with_the_probed_state() {
        let active = ActivityState {
            session_epoch: 7,
            ..ActivityState::default()
        };
        let idle = ActivityState {
            user_idle: true,
            session_epoch: 8,
            ..active
        };
        let wayland = ActivityFacts {
            bound: BoundBackends {
                wayland_idle: true,
                ..BoundBackends::default()
            },
            session_epoch: 7,
            ..ActivityFacts::default()
        };
        let mutter = ActivityFacts {
            bound: BoundBackends {
                mutter_idle: true,
                ..BoundBackends::default()
            },
            session_epoch: 8,
            ..ActivityFacts::default()
        };
        let latest = Arc::new(Mutex::new((active, wayland)));
        let mut probe = CompositeActivityProbe {
            latest: Arc::clone(&latest),
            observed_facts: ActivityFacts::default(),
        };
        assert!(!probe.probe().unwrap().user_idle);
        *latest.lock().unwrap() = (idle, mutter);
        assert_eq!(probe.current_session_epoch(), 8);
        assert_eq!(probe.activity_facts().session_epoch, 7);
        assert_eq!(
            probe.activity_facts().bound.idle_signal(),
            Some("ext-idle-notify-v1")
        );
        assert!(probe.probe().unwrap().user_idle);
        assert_eq!(
            probe.activity_facts().bound.idle_signal(),
            Some("Mutter IdleMonitor")
        );
    }

    struct FakeSession {
        lock: HashMap<&'static str, VecDeque<BackendOutcome<bool>>>,
        calls: Vec<&'static str>,
        power: BackendOutcome<i32>,
        idle: BackendOutcome<u64>,
        owners: HashMap<&'static str, BackendOutcome<bool>>,
        owner_calls: Vec<&'static str>,
    }

    impl Default for FakeSession {
        fn default() -> Self {
            Self {
                lock: HashMap::new(),
                calls: vec![],
                power: BackendOutcome::Absent,
                idle: BackendOutcome::Absent,
                owners: HashMap::new(),
                owner_calls: vec![],
            }
        }
    }

    impl SessionBusOps for FakeSession {
        fn get_active(&mut self, spec: &ScreenSaverSpec) -> BackendOutcome<bool> {
            self.calls.push(spec.key);
            self.lock
                .get_mut(spec.key)
                .and_then(VecDeque::pop_front)
                .unwrap_or(BackendOutcome::Absent)
        }
        fn mutter_power_mode(&mut self) -> BackendOutcome<i32> {
            self.power.clone()
        }
        fn mutter_idletime_ms(&mut self) -> BackendOutcome<u64> {
            self.idle.clone()
        }
        fn name_has_owner(&mut self, bus: &'static str) -> BackendOutcome<bool> {
            self.owner_calls.push(bus);
            self.owners
                .get(bus)
                .cloned()
                .unwrap_or(BackendOutcome::Available(false))
        }
    }

    struct FakeSystem {
        subscribe: Result<(), String>,
        subscribe_calls: usize,
        hint: BackendOutcome<bool>,
        hint_calls: usize,
        signals: Vec<LockSignal>,
    }
    impl Default for FakeSystem {
        fn default() -> Self {
            Self {
                subscribe: Ok(()),
                subscribe_calls: 0,
                hint: BackendOutcome::Absent,
                hint_calls: 0,
                signals: vec![],
            }
        }
    }
    impl SystemBusOps for FakeSystem {
        fn subscribe(&mut self) -> Result<(), String> {
            self.subscribe_calls += 1;
            self.subscribe.clone()
        }
        fn locked_hint(&mut self) -> BackendOutcome<bool> {
            self.hint_calls += 1;
            self.hint.clone()
        }
        fn drain_lock_signals(&mut self) -> Vec<LockSignal> {
            std::mem::take(&mut self.signals)
        }
    }

    struct FakeWayland {
        bound: BackendOutcome<()>,
        edges: Vec<IdleEdge>,
        bind_calls: usize,
    }
    impl Default for FakeWayland {
        fn default() -> Self {
            Self {
                bound: BackendOutcome::Absent,
                edges: vec![],
                bind_calls: 0,
            }
        }
    }
    impl WaylandIdleOps for FakeWayland {
        fn bind(&mut self) -> BackendOutcome<()> {
            self.bind_calls += 1;
            self.bound.clone()
        }
        fn drain_edges(&mut self) -> Vec<IdleEdge> {
            std::mem::take(&mut self.edges)
        }
    }

    struct FakeX {
        dpms: BackendOutcome<DpmsPower>,
        idle: BackendOutcome<u64>,
        dpms_calls: usize,
        idle_calls: usize,
        dpms_available: bool,
        idle_available: bool,
    }
    impl Default for FakeX {
        fn default() -> Self {
            Self {
                dpms: BackendOutcome::Absent,
                idle: BackendOutcome::Absent,
                dpms_calls: 0,
                idle_calls: 0,
                dpms_available: false,
                idle_available: false,
            }
        }
    }
    impl XActivityOps for FakeX {
        fn dpms_state(&mut self) -> BackendOutcome<DpmsPower> {
            self.dpms_calls += 1;
            self.dpms.clone()
        }
        fn screensaver_idle_ms(&mut self) -> BackendOutcome<u64> {
            self.idle_calls += 1;
            self.idle.clone()
        }
        fn dpms_available(&mut self) -> bool {
            self.dpms_available
        }
        fn screensaver_available(&mut self) -> bool {
            self.idle_available
        }
    }

    fn queue(
        session: &mut FakeSession,
        key: &'static str,
        values: impl IntoIterator<Item = BackendOutcome<bool>>,
    ) {
        session.lock.insert(key, values.into_iter().collect());
    }

    fn owner(session: &mut FakeSession, bus: &'static str, available: bool) {
        session
            .owners
            .insert(bus, BackendOutcome::Available(available));
    }

    fn run(
        desktop: &str,
        session_type: &str,
        session: &mut FakeSession,
        system: &mut FakeSystem,
        wayland: &mut FakeWayland,
        x: &mut FakeX,
        cache: &mut CacheState,
    ) -> (ActivityState, BoundBackends) {
        resolve(desktop, session_type, session, system, wayland, x, cache)
    }

    #[test]
    fn a_failed_lock_lookup_is_kept_until_a_clean_resolve() {
        let mut session = FakeSession::default();
        session.lock.insert(
            FDO.key,
            VecDeque::from([BackendOutcome::Broken("refused".into())]),
        );
        let mut cache = CacheState::default();
        let mut resolved = |cache: &mut CacheState| {
            run(
                "LXQt",
                "x11",
                &mut session,
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                cache,
            )
            .1
        };
        assert_eq!(resolved(&mut cache).lock_signal(), None);
        assert_eq!(cache.lock_lookups.desktop, "LXQt");
        assert_eq!(
            cache.lock_lookups.errors,
            [format!("{} lock backend failed: refused", FDO.bus)]
        );
        resolved(&mut cache);
        assert!(cache.lock_lookups.errors.is_empty());
    }

    #[test]
    fn idle_read_from_an_old_compositor_does_not_carry_over_to_a_new_one() {
        let idled = |cache: &mut CacheState| {
            let mut wayland = FakeWayland {
                bound: BackendOutcome::Available(()),
                edges: vec![IdleEdge::Idled],
                bind_calls: 0,
            };
            run(
                "KDE",
                "wayland",
                &mut FakeSession::default(),
                &mut FakeSystem::default(),
                &mut wayland,
                &mut FakeX::default(),
                cache,
            )
        };
        let quiet = |cache: &mut CacheState| {
            let mut wayland = FakeWayland {
                bound: BackendOutcome::Available(()),
                edges: vec![],
                bind_calls: 0,
            };
            run(
                "KDE",
                "wayland",
                &mut FakeSession::default(),
                &mut FakeSystem::default(),
                &mut wayland,
                &mut FakeX::default(),
                cache,
            )
            .0
        };
        let mut cache = CacheState::default();
        assert!(idled(&mut cache).0.user_idle);
        // The same connection, no new edge: still idle.
        assert!(quiet(&mut cache).user_idle);
        // A new connection: nothing is known until it says so.
        cache.forget_wayland_idle();
        let state = quiet(&mut cache);
        assert!(!state.user_idle);
        assert!(!state.idle_observed);
    }

    #[test]
    fn resolve_publishes_the_idle_signal_that_just_answered() {
        let mut cache = CacheState::default();
        let mut wayland = FakeWayland {
            bound: BackendOutcome::Available(()),
            edges: vec![IdleEdge::Resumed],
            bind_calls: 0,
        };
        let (state, bound) = run(
            "GNOME",
            "wayland",
            &mut FakeSession::default(),
            &mut FakeSystem::default(),
            &mut wayland,
            &mut FakeX::default(),
            &mut cache,
        );
        assert!(bound.wayland_idle);
        assert!(state.idle_observed);
        assert!(!state.user_idle);
        assert_eq!(bound.idle_signal(), Some("ext-idle-notify-v1"));

        wayland.bound = BackendOutcome::Absent;
        wayland.edges.clear();
        let (state, bound) = run(
            "GNOME",
            "wayland",
            &mut FakeSession::default(),
            &mut FakeSystem::default(),
            &mut wayland,
            &mut FakeX::default(),
            &mut cache,
        );
        assert!(!bound.wayland_idle && !bound.mutter_idle && !bound.x11_idle);
        assert!(bound.idle_signal().is_none());
        assert!(!state.idle_observed);
        assert!(!state.user_idle);

        let mut session = FakeSession {
            idle: BackendOutcome::Available(0),
            ..FakeSession::default()
        };
        let (state, bound) = run(
            "GNOME",
            "wayland",
            &mut session,
            &mut FakeSystem::default(),
            &mut wayland,
            &mut FakeX::default(),
            &mut cache,
        );
        assert!(bound.mutter_idle);
        assert!(!bound.wayland_idle);
        assert_eq!(bound.idle_signal(), Some("Mutter IdleMonitor"));
        assert!(state.idle_observed);
        assert!(!state.user_idle);
    }

    #[test]
    fn exact_desktop_tokens_only() {
        assert!(desktop_has_token("ubuntu:GNOME", "gnome"));
        // tests/test_activity.py::TestIsScreenLocked::test_xdg_current_desktop_not_gnome_does_not_match_substring
        assert!(!desktop_has_token("NOT-GNOME", "gnome"));
        assert_eq!(lock_chain("NOT-GNOME")[0], FDO);
    }

    #[test]
    fn lock_chain_calls_are_ordered_and_first_bound_wins() {
        // tests/test_activity.py::TestIsScreenLocked::test_fdo_backend_returns_false_without_gnome_fallback
        let mut session = FakeSession::default();
        queue(&mut session, "fdo", [BackendOutcome::Available(false)]);
        queue(&mut session, "gnome", [BackendOutcome::Available(true)]);
        let mut x = FakeX::default();
        let state = run(
            "KDE",
            "wayland",
            &mut session,
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut x,
            &mut CacheState::default(),
        )
        .0;
        assert!(!state.screen_locked);
        assert_eq!(session.calls, ["fdo"]);
        // tests/test_activity.py::TestIsScreenLocked::test_xdg_current_desktop_kde_still_probes_fdo_first
        assert_eq!(session.calls.first(), Some(&"fdo"));
        // tests/test_activity.py::TestIsScreenLocked::test_fdo_failure_gnome_returns_true
        let mut session = FakeSession::default();
        queue(&mut session, "fdo", [BackendOutcome::Absent]);
        queue(&mut session, "gnome", [BackendOutcome::Available(true)]);
        let state = run(
            "KDE",
            "wayland",
            &mut session,
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
            &mut CacheState::default(),
        )
        .0;
        assert!(state.screen_locked);
        assert_eq!(session.calls, ["fdo", "gnome"]);

        // tests/test_activity.py::TestIsScreenLocked::test_fdo_backend_returns_true_without_gnome_fallback
        for (index, spec) in DEFAULT_LOCK_CHAIN.iter().enumerate() {
            let mut session = FakeSession::default();
            for prior in &DEFAULT_LOCK_CHAIN[..index] {
                queue(&mut session, prior.key, [BackendOutcome::Absent]);
            }
            queue(&mut session, spec.key, [BackendOutcome::Available(true)]);
            let state = run(
                "KDE",
                "wayland",
                &mut session,
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut CacheState::default(),
            )
            .0;
            assert!(state.screen_locked);
            assert_eq!(
                session.calls,
                DEFAULT_LOCK_CHAIN[..=index]
                    .iter()
                    .map(|value| value.key)
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn every_lock_backend_obeys_the_outcome_taxonomy() {
        // tests/test_activity.py::TestIsScreenLocked::test_both_backends_fail_returns_false
        for (index, spec) in DEFAULT_LOCK_CHAIN.iter().enumerate() {
            for (outcome, expected, warns) in [
                (BackendOutcome::Available(true), true, 0),
                (BackendOutcome::Available(false), false, 0),
                (BackendOutcome::Absent, false, 0),
                (BackendOutcome::Broken("NoReply".into()), false, 1),
            ] {
                let mut session = FakeSession::default();
                for prior in &DEFAULT_LOCK_CHAIN[..index] {
                    queue(&mut session, prior.key, [BackendOutcome::Absent]);
                }
                queue(&mut session, spec.key, [outcome]);
                let mut cache = CacheState::default();
                let state = run(
                    "XFCE",
                    "wayland",
                    &mut session,
                    &mut FakeSystem::default(),
                    &mut FakeWayland::default(),
                    &mut FakeX::default(),
                    &mut cache,
                )
                .0;
                assert_eq!(state.screen_locked, expected);
                assert_eq!(cache.warnings.len(), warns);
                if warns == 0
                    && session.lock.get(spec.key).is_some_and(VecDeque::is_empty)
                    && expected
                {
                    assert_eq!(session.calls.last(), Some(&spec.key));
                }
            }
        }
    }

    #[test]
    fn gnome_skip_and_logind_policy_are_observable_at_seams() {
        // tests/test_activity.py::TestIsScreenLocked::test_xdg_current_desktop_ubuntu_gnome_skips_fdo_and_returns_gnome_state
        let mut session = FakeSession::default();
        queue(&mut session, "gnome", [BackendOutcome::Available(false)]);
        let mut system = FakeSystem {
            hint: BackendOutcome::Available(true),
            ..FakeSystem::default()
        };
        let mut corroboration = CacheState::default();
        let state = run(
            "ubuntu:GNOME",
            "wayland",
            &mut session,
            &mut system,
            &mut FakeWayland::default(),
            &mut FakeX::default(),
            &mut corroboration,
        )
        .0;
        assert!(!state.screen_locked);
        assert_eq!(session.calls, ["gnome"]);
        assert_eq!(system.hint_calls, 1); // corroboration only while the chain is bound
        assert!(corroboration.warnings.iter().any(|entry| {
            entry.level == ActivityLogLevel::Debug
                && entry.message.contains("LockedHint corroboration")
        }));
        // No 1:1 Python ancestor: logind LockedHint is answer-bearing only after chain exhaustion.
        let mut session = FakeSession::default();
        let mut system = FakeSystem {
            hint: BackendOutcome::Available(true),
            ..FakeSystem::default()
        };
        assert!(
            run(
                "KDE",
                "wayland",
                &mut session,
                &mut system,
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut CacheState::default()
            )
            .0
            .screen_locked
        );
        let mut session = FakeSession::default();
        let mut system = FakeSystem {
            hint: BackendOutcome::Available(true),
            ..FakeSystem::default()
        };
        assert!(
            !run(
                "XFCE",
                "wayland",
                &mut session,
                &mut system,
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut CacheState::default()
            )
            .0
            .screen_locked
        );
        assert_eq!(system.hint_calls, 0);
        assert_eq!(system.subscribe_calls, 0);
    }

    #[test]
    fn signal_cache_suppresses_exactly_one_property_roundtrip() {
        // No 1:1 Python ancestor: a signal warms exactly one poll.
        let mut session = FakeSession::default();
        let mut system = FakeSystem {
            hint: BackendOutcome::Available(false),
            signals: vec![LockSignal::Lock],
            ..FakeSystem::default()
        };
        let mut cache = CacheState::default();
        assert!(
            run(
                "KDE",
                "wayland",
                &mut session,
                &mut system,
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut cache
            )
            .0
            .screen_locked
        );
        assert_eq!(system.hint_calls, 0);
        assert!(
            !run(
                "KDE",
                "wayland",
                &mut session,
                &mut system,
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut cache
            )
            .0
            .screen_locked
        );
        assert_eq!(system.hint_calls, 1);
    }

    #[test]
    fn broken_subscription_warns_once_and_polling_continues() {
        // No 1:1 Python ancestor: logind subscription failure degrades to polling.
        let mut system = FakeSystem {
            subscribe: Err("no system bus".into()),
            hint: BackendOutcome::Available(true),
            ..FakeSystem::default()
        };
        let mut cache = CacheState::default();
        for _ in 0..2 {
            let _ = run(
                "KDE",
                "wayland",
                &mut FakeSession::default(),
                &mut system,
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut cache,
            );
        }
        assert_eq!(system.subscribe_calls, 1);
        assert_eq!(system.hint_calls, 2);
        assert_eq!(
            cache
                .warnings
                .iter()
                .filter(|value| value.message.contains("subscription failed"))
                .count(),
            1
        );
    }

    #[test]
    fn absent_is_quiet_broken_warns_and_both_fall_through() {
        // tests/test_activity.py::TestIsScreenLocked::test_is_screen_locked_service_missing_does_not_log
        let mut absent = FakeSession::default();
        queue(&mut absent, "fdo", [BackendOutcome::Absent]);
        queue(&mut absent, "gnome", [BackendOutcome::Available(true)]);
        let mut cache = CacheState::default();
        assert!(
            run(
                "KDE",
                "wayland",
                &mut absent,
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut cache
            )
            .0
            .screen_locked
        );
        assert!(cache.warnings.is_empty());
        // tests/test_activity.py::TestIsScreenLocked::test_is_screen_locked_fdo_parser_error_falls_through_to_gnome
        let mut broken = FakeSession::default();
        queue(
            &mut broken,
            "fdo",
            [BackendOutcome::Broken(
                "InvalidMemberNameError: invalid member name: bad".into(),
            )],
        );
        queue(&mut broken, "gnome", [BackendOutcome::Available(true)]);
        let mut cache = CacheState::default();
        assert!(
            run(
                "KDE",
                "wayland",
                &mut broken,
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut cache
            )
            .0
            .screen_locked
        );
        assert_eq!(cache.warnings.len(), 1);
        assert!(cache.warnings[0].message.contains("InvalidMemberNameError"));

        // tests/test_activity.py::TestIsScreenLocked::test_is_screen_locked_both_backends_broken_logs_both_warnings
        let mut both = FakeSession::default();
        queue(&mut both, "fdo", [BackendOutcome::Broken("NoReply".into())]);
        queue(
            &mut both,
            "gnome",
            [BackendOutcome::Broken("NoReply".into())],
        );
        let mut cache = CacheState::default();
        assert!(
            !run(
                "KDE",
                "wayland",
                &mut both,
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut cache
            )
            .0
            .screen_locked
        );
        assert_eq!(
            cache
                .warnings
                .iter()
                .filter(|value| value.message.contains("lock backend failed"))
                .count(),
            2
        );
    }

    #[test]
    fn idle_capability_falls_through_and_agrees_on_threshold() {
        // No 1:1 Python ancestor: all idle transports produce the same raw answer.
        let mut wayland = FakeWayland {
            bound: BackendOutcome::Available(()),
            edges: vec![IdleEdge::Idled],
            bind_calls: 0,
        };
        assert!(
            run(
                "GNOME",
                "wayland",
                &mut FakeSession::default(),
                &mut FakeSystem::default(),
                &mut wayland,
                &mut FakeX::default(),
                &mut CacheState::default()
            )
            .0
            .user_idle
        );
        let mut session = FakeSession {
            idle: BackendOutcome::Available(600_000),
            ..FakeSession::default()
        };
        let mut x = FakeX {
            idle: BackendOutcome::Available(600_000),
            ..FakeX::default()
        };
        assert!(
            run(
                "GNOME",
                "wayland",
                &mut session,
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut x,
                &mut CacheState::default()
            )
            .0
            .user_idle
        );
        assert_eq!(x.idle_calls, 0);
        let mut x = FakeX {
            idle: BackendOutcome::Available(600_000),
            ..FakeX::default()
        };
        assert!(
            run(
                "COSMIC",
                "wayland",
                &mut FakeSession::default(),
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut x,
                &mut CacheState::default()
            )
            .0
            .user_idle
        );
        assert_eq!(x.idle_calls, 1);
    }

    #[test]
    fn power_resolution_preserves_raw_truth_and_readability() {
        // tests/test_activity.py::TestIsPowerSaveActive::test_gnome_backend_nonzero_mode_returns_true
        for mode in [1, 2, 3, -1] {
            let mut session = FakeSession {
                power: BackendOutcome::Available(mode),
                ..FakeSession::default()
            };
            let state = run(
                "GNOME",
                "wayland",
                &mut session,
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut CacheState::default(),
            )
            .0;
            assert!(state.power_save);
            assert!(!state.power_unreadable);
        }
        // tests/test_activity.py::TestIsPowerSaveActive::test_gnome_backend_zero_mode_returns_false
        let mut session = FakeSession {
            power: BackendOutcome::Available(0),
            ..FakeSession::default()
        };
        assert!(
            !run(
                "GNOME",
                "wayland",
                &mut session,
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut CacheState::default()
            )
            .0
            .power_save
        );
        // tests/test_activity.py::TestIsPowerSaveActive::test_mutter_unavailable_non_gnome_x11_dpms_standby_reads_power_save
        // tests/test_activity.py::TestIsPowerSaveActive::test_mutter_unavailable_x11_dpms_returns_false
        for (dpms, expected) in [
            (DpmsPower::On, false),
            (DpmsPower::Standby, true),
            (DpmsPower::Suspend, true),
            (DpmsPower::Off, true),
        ] {
            let mut x = FakeX {
                dpms: BackendOutcome::Available(dpms),
                ..FakeX::default()
            };
            let state = run(
                "KDE",
                "x11",
                &mut FakeSession::default(),
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut x,
                &mut CacheState::default(),
            )
            .0;
            assert_eq!(state.power_save, expected);
            assert!(!state.power_unreadable);
        }
        let mut non_x11 = FakeX::default();
        let state = run(
            "COSMIC",
            "wayland",
            &mut FakeSession::default(),
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut non_x11,
            &mut CacheState::default(),
        )
        .0;
        assert!(!state.power_save);
        assert!(state.power_unreadable);
        // tests/test_activity.py::TestIsPowerSaveActive::test_mutter_unavailable_non_x11_skips_dpms
        assert_eq!(non_x11.dpms_calls, 0);

        // tests/test_activity.py::TestIsPowerSaveActive::test_mutter_backend_failure_returns_false
        // tests/test_activity.py::TestIsPowerSaveActive::test_is_power_save_active_service_missing_does_not_log
        let mut cache = CacheState::default();
        let state = run(
            "GNOME",
            "wayland",
            &mut FakeSession::default(),
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
            &mut cache,
        )
        .0;
        assert!(!state.power_save);
        assert!(cache.warnings.is_empty());

        // tests/test_activity.py::TestIsDpmsActive::test_xset_missing_returns_false
        // tests/test_activity.py::TestIsDpmsActive::test_no_monitor_line_returns_false
        let mut x = FakeX {
            dpms: BackendOutcome::Absent,
            ..FakeX::default()
        };
        let state = run(
            "KDE",
            "x11",
            &mut FakeSession::default(),
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut x,
            &mut CacheState::default(),
        )
        .0;
        assert!(!state.power_save && state.power_unreadable);
        // tests/test_activity.py::TestIsDpmsActive::test_xset_nonzero_returns_false
        let mut x = FakeX {
            dpms: BackendOutcome::Broken("query failed".into()),
            ..FakeX::default()
        };
        let mut cache = CacheState::default();
        let state = run(
            "KDE",
            "x11",
            &mut FakeSession::default(),
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut x,
            &mut cache,
        )
        .0;
        assert!(!state.power_save && state.power_unreadable);
        assert_eq!(cache.warnings.len(), 1);

        // tests/test_activity.py::TestIsPowerSaveActive::test_is_power_save_active_mutter_parser_error_non_x11_returns_false
        // tests/test_activity.py::TestIsPowerSaveActive::test_is_power_save_active_mutter_backend_broken_logs_warning
        let mut broken_once = FakeSession {
            power: BackendOutcome::Broken("InvalidMemberNameError: bad".into()),
            ..FakeSession::default()
        };
        let mut broken_cache = CacheState::default();
        let broken_state = run(
            "GNOME",
            "wayland",
            &mut broken_once,
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
            &mut broken_cache,
        )
        .0;
        assert!(!broken_state.power_save && broken_state.power_unreadable);
        assert_eq!(broken_cache.warnings[0].level, ActivityLogLevel::Warning);
        assert!(
            broken_cache.warnings[0]
                .message
                .contains("InvalidMemberNameError")
        );

        let mut session = FakeSession {
            power: BackendOutcome::Broken("NoReply".into()),
            ..FakeSession::default()
        };
        let mut cache = CacheState::default();
        // tests/test_activity.py::TestIsPowerSaveActive::test_is_power_save_active_repeated_mutter_failures_log_debug_after_first
        let _ = run(
            "GNOME",
            "wayland",
            &mut session,
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
            &mut cache,
        );
        let first = cache.take_warnings();
        assert_eq!(first[0].level, ActivityLogLevel::Warning);
        assert!(cache.warnings.is_empty());
        let _ = run(
            "GNOME",
            "wayland",
            &mut session,
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
            &mut cache,
        );
        let second = cache.take_warnings();
        assert_eq!(second[0].level, ActivityLogLevel::Debug);
        assert!(cache.warnings.is_empty());
        for _ in 0..100 {
            let _ = run(
                "GNOME",
                "wayland",
                &mut session,
                &mut FakeSystem::default(),
                &mut FakeWayland::default(),
                &mut FakeX::default(),
                &mut cache,
            );
            let _ = cache.take_warnings();
        }
        assert!(cache.warnings.is_empty());
    }

    #[test]
    fn no_idle_source_is_quiet_and_unbound() {
        // No 1:1 Python ancestor: missing idle capabilities degrade without error spam.
        let mut cache = CacheState::default();
        let (_, bound) = run(
            "COSMIC",
            "wayland",
            &mut FakeSession::default(),
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
            &mut cache,
        );
        assert!(!bound.wayland_idle && !bound.mutter_idle && !bound.x11_idle);
        assert!(cache.warnings.is_empty());
    }

    #[test]
    fn composite_returns_default_before_worker_then_publishes() {
        // No 1:1 Python ancestor: synchronous probe reads the latest completed worker state.
        struct BlockingOps(std::sync::mpsc::Receiver<()>);
        impl ActivityOps for BlockingOps {
            fn lock_lookups(&self) -> LockLookups {
                LockLookups::default()
            }

            fn probe_once(&mut self) -> (ActivityState, BoundBackends) {
                let _ = self.0.recv();
                (
                    ActivityState {
                        screen_locked: true,
                        ..ActivityState::default()
                    },
                    BoundBackends {
                        fdo_lock: true,
                        ..BoundBackends::default()
                    },
                )
            }
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut probe = CompositeActivityProbe::spawn_with_ops(BlockingOps(receiver));
        assert_eq!(probe.probe().unwrap(), ActivityState::default());
        sender.send(()).unwrap();
        for _ in 0..100 {
            if probe.probe().unwrap().screen_locked {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("worker did not publish its completed poll");
    }

    #[test]
    fn exhausted_chain_is_an_ok_unlocked_probe_result() {
        // No 1:1 Python ancestor: ActivityProbe reserves Err; missing lock backends answer unlocked.
        let exhausted = run(
            "XFCE",
            "wayland",
            &mut FakeSession::default(),
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
            &mut CacheState::default(),
        )
        .0;
        assert!(!exhausted.screen_locked);
        struct StaticOps(ActivityState);
        impl ActivityOps for StaticOps {
            fn lock_lookups(&self) -> LockLookups {
                LockLookups::default()
            }

            fn probe_once(&mut self) -> (ActivityState, BoundBackends) {
                (self.0, BoundBackends::default())
            }
        }
        let mut probe = CompositeActivityProbe::spawn_with_ops(StaticOps(exhausted));
        for _ in 0..100 {
            let result = probe.probe();
            assert!(result.is_ok());
            if result.unwrap() == exhausted {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("worker did not publish exhausted result");
    }

    #[test]
    fn mutter_nonzero_including_unknown_is_power_save() {
        // tests/test_activity.py::TestIsPowerSaveActive::test_gnome_backend_nonzero_mode_returns_true
        assert!(mutter_power(2).power_save);
        // Deliberate reference parity: Python's PowerSaveMode predicate is mode != 0.
        assert!(mutter_power(-1).power_save);
        // tests/test_activity.py::TestIsPowerSaveActive::test_gnome_backend_zero_mode_returns_false
        assert!(!mutter_power(0).power_save);
    }

    #[test]
    fn startup_warning_includes_idle_availability() {
        assert!(startup_report(&BoundBackends::default()).1);
        // No 1:1 Python ancestor: idle availability prevents always-capture mode.
        let bound = BoundBackends {
            wayland_idle: true,
            ..BoundBackends::default()
        };
        let (lines, warning) = startup_report(&bound);
        assert!(!warning);
        assert!(lines[2].contains("ext-idle-notify-v1"));
        assert!(
            !lines
                .iter()
                .any(|line| line.contains("kscreen") || line.contains("gtk4"))
        );
        let all = BoundBackends {
            fdo_lock: true,
            gnome_lock: true,
            cinnamon_lock: true,
            xfce_lock: true,
            mate_lock: true,
            logind_lock: true,
            mutter_power: true,
            dpms_power: true,
            wayland_idle: true,
            mutter_idle: true,
            x11_idle: true,
        };
        let (lines, warning) = startup_report(&all);
        assert!(!warning);
        for name in [
            "org.freedesktop.ScreenSaver",
            "org.gnome.ScreenSaver",
            "org.cinnamon.ScreenSaver",
            "org.xfce.ScreenSaver",
            "org.mate.ScreenSaver",
            "logind LockedHint",
            "Mutter PowerSaveMode",
            "X11 DPMS",
            "ext-idle-notify-v1",
            "Mutter IdleMonitor",
            "XScreenSaver",
        ] {
            assert!(
                lines.iter().any(|line| line.contains(name)),
                "missing {name}"
            );
        }
        for bound in [
            BoundBackends {
                fdo_lock: true,
                ..BoundBackends::default()
            },
            BoundBackends {
                mutter_power: true,
                ..BoundBackends::default()
            },
            BoundBackends {
                wayland_idle: true,
                ..BoundBackends::default()
            },
        ] {
            assert!(!startup_report(&bound).1);
        }
    }

    #[test]
    fn startup_inventory_probes_every_backend_independently() {
        // tests/test_activity.py::TestProbeActivityServices::test_all_services_available_returns_true_results
        let mut session = FakeSession::default();
        for bus in [
            FDO.bus,
            GNOME.bus,
            CINNAMON.bus,
            XFCE.bus,
            MATE.bus,
            "org.gnome.Mutter.DisplayConfig",
            "org.gnome.Mutter.IdleMonitor",
        ] {
            owner(&mut session, bus, true);
        }
        let mut system = FakeSystem {
            hint: BackendOutcome::Available(false),
            ..FakeSystem::default()
        };
        let mut wayland = FakeWayland {
            bound: BackendOutcome::Available(()),
            ..FakeWayland::default()
        };
        let mut x = FakeX {
            dpms_available: true,
            idle_available: true,
            ..FakeX::default()
        };
        let (all, all_warnings) = probe_backends(
            "KDE",
            "x11",
            &mut session,
            &mut system,
            &mut wayland,
            &mut x,
        );
        assert!(all_warnings.is_empty());
        assert_eq!(
            session.owner_calls[..DEFAULT_LOCK_CHAIN.len()],
            [FDO.bus, GNOME.bus, CINNAMON.bus, XFCE.bus, MATE.bus,]
        );
        let (lines, warning) = startup_report(&all);
        assert!(!warning);
        assert!(
            all.fdo_lock
                && all.gnome_lock
                && all.cinnamon_lock
                && all.xfce_lock
                && all.mate_lock
                && all.logind_lock
        );
        assert!(
            all.mutter_power
                && all.dpms_power
                && all.wayland_idle
                && all.mutter_idle
                && all.x11_idle
        );
        for name in [
            "org.freedesktop.ScreenSaver",
            "org.gnome.ScreenSaver",
            "org.cinnamon.ScreenSaver",
            "org.xfce.ScreenSaver",
            "org.mate.ScreenSaver",
            "logind LockedHint",
            "Mutter PowerSaveMode",
            "X11 DPMS",
            "ext-idle-notify-v1",
            "Mutter IdleMonitor",
            "XScreenSaver",
        ] {
            assert!(
                lines.iter().any(|line| line.contains(name)),
                "missing {name}"
            );
        }

        // tests/test_activity.py::TestProbeActivityServices::test_mixed_service_availability_returns_correct_results
        let mut mixed_session = FakeSession::default();
        owner(&mut mixed_session, FDO.bus, true);
        owner(&mut mixed_session, GNOME.bus, false);
        owner(&mut mixed_session, "org.gnome.Mutter.DisplayConfig", true);
        let (mixed, mixed_warnings) = probe_backends(
            "KDE",
            "wayland",
            &mut mixed_session,
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
        );
        assert!(mixed_warnings.is_empty());
        assert!(mixed.fdo_lock && !mixed.gnome_lock && mixed.mutter_power);
        assert!(!mixed.dpms_power && !mixed.wayland_idle && !mixed.mutter_idle && !mixed.x11_idle);

        // tests/test_activity.py::TestProbeActivityServices::test_no_services_available_logs_warning
        let (none, none_warnings) = probe_backends(
            "XFCE",
            "wayland",
            &mut FakeSession::default(),
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
        );
        assert!(none_warnings.is_empty());
        assert!(startup_report(&none).1);

        // tests/test_activity.py::TestProbeActivityServices::test_probe_activity_services_parser_error_on_one_service_logs_and_continues
        let mut broken = FakeSession::default();
        broken
            .owners
            .insert(GNOME.bus, BackendOutcome::Broken("parser error".into()));
        owner(&mut broken, FDO.bus, true);
        owner(&mut broken, "org.gnome.Mutter.DisplayConfig", true);
        let (after_error, warnings) = probe_backends(
            "KDE",
            "wayland",
            &mut broken,
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
        );
        assert!(after_error.fdo_lock && !after_error.gnome_lock && after_error.mutter_power);
        assert_eq!(warnings.len(), 1);
        let (lines, _) = startup_report(&after_error);
        assert!(lines[0].starts_with("Screen lock backends:"));
        assert!(lines[1].starts_with("Power save backends:"));
        assert!(lines[2].starts_with("User idle backends:"));

        // Inventory reports ownership independently of GNOME's FDO answer-selection skip.
        let mut gnome_inventory = FakeSession::default();
        owner(&mut gnome_inventory, FDO.bus, true);
        let (gnome, _) = probe_backends(
            "ubuntu:GNOME",
            "wayland",
            &mut gnome_inventory,
            &mut FakeSystem::default(),
            &mut FakeWayland::default(),
            &mut FakeX::default(),
        );
        assert!(gnome.fdo_lock);
        assert_eq!(gnome_inventory.owner_calls.first(), Some(&FDO.bus));
    }

    // tests/test_activity.py::TestIsScreenLocked::test_is_screen_locked_caches_weakref_less_bus
    // is intentionally dropped: it is a dbus-fast Cython weak-reference artifact with no Rust analogue.
}
