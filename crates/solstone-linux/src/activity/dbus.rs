// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, mpsc},
};

use futures_util::StreamExt;
use zbus::{Connection, Proxy, fdo::PropertiesProxy};

use super::{
    ActivityLogLevel, ActivityOps, BackendOutcome, BoundBackends, CacheState, DBUS_TIMEOUT,
    LockSignal, ScreenSaverSpec, SessionBusOps, SystemBusOps, probe_backends, resolve,
    wayland_idle::NativeWaylandIdle, x11::NativeX11,
};
use crate::{
    desktop_session::{DesktopKind, SessionFollower},
    observer::ActivityState,
};

trait ScreenSaverProxyOps {
    type Proxy: Clone;
    fn construct(&mut self, spec: &ScreenSaverSpec) -> BackendOutcome<Self::Proxy>;
    fn get_active(&mut self, proxy: &Self::Proxy) -> BackendOutcome<bool>;
}

struct CachedScreenSavers<O: ScreenSaverProxyOps> {
    ops: O,
    proxies: HashMap<&'static str, O::Proxy>,
}

impl<O: ScreenSaverProxyOps> CachedScreenSavers<O> {
    fn get_active(&mut self, spec: &ScreenSaverSpec) -> BackendOutcome<bool> {
        let proxy = if let Some(proxy) = self.proxies.get(spec.key) {
            proxy.clone()
        } else {
            match self.ops.construct(spec) {
                BackendOutcome::Available(proxy) => {
                    self.proxies.insert(spec.key, proxy.clone());
                    proxy
                }
                BackendOutcome::Absent => return BackendOutcome::Absent,
                BackendOutcome::Broken(error) => return BackendOutcome::Broken(error),
            }
        };
        let result = self.ops.get_active(&proxy);
        if matches!(result, BackendOutcome::Absent | BackendOutcome::Broken(_)) {
            self.proxies.remove(spec.key);
        }
        result
    }
}

struct NativeScreenSaverProxyOps {
    runtime: Arc<tokio::runtime::Runtime>,
    connection: Option<Connection>,
}

impl ScreenSaverProxyOps for NativeScreenSaverProxyOps {
    type Proxy = Proxy<'static>;

    fn construct(&mut self, spec: &ScreenSaverSpec) -> BackendOutcome<Self::Proxy> {
        let Some(connection) = &self.connection else {
            return BackendOutcome::Absent;
        };
        self.runtime.block_on(timeout(Proxy::new_owned(
            connection.clone(),
            spec.bus,
            spec.path,
            spec.bus,
        )))
    }

    fn get_active(&mut self, proxy: &Self::Proxy) -> BackendOutcome<bool> {
        self.runtime
            .block_on(timeout(proxy.call::<_, _, bool>("GetActive", &())))
    }
}

struct NativeSessionBus {
    runtime: Arc<tokio::runtime::Runtime>,
    connection: Option<Connection>,
    screensavers: CachedScreenSavers<NativeScreenSaverProxyOps>,
}

impl NativeSessionBus {
    fn property_i32(
        &self,
        destination: &'static str,
        path: &'static str,
        interface: &'static str,
        property: &'static str,
    ) -> BackendOutcome<i32> {
        let Some(connection) = &self.connection else {
            return BackendOutcome::Absent;
        };
        self.runtime.block_on(timeout(async {
            let proxy = PropertiesProxy::builder(connection)
                .destination(destination)?
                .path(path)?
                .build()
                .await?;
            let interface = zbus::names::InterfaceName::try_from(interface)?;
            let value = proxy.get(interface, property).await?;
            Ok(value.try_into()?)
        }))
    }
}

impl SessionBusOps for NativeSessionBus {
    fn get_active(&mut self, spec: &ScreenSaverSpec) -> BackendOutcome<bool> {
        self.screensavers.get_active(spec)
    }

    fn name_has_owner(&mut self, bus: &'static str) -> BackendOutcome<bool> {
        let Some(connection) = &self.connection else {
            return BackendOutcome::Absent;
        };
        self.runtime.block_on(timeout(async {
            let proxy = zbus::fdo::DBusProxy::new(connection).await?;
            proxy
                .name_has_owner(zbus::names::BusName::try_from(bus)?)
                .await
                .map_err(Into::into)
        }))
    }

    fn mutter_power_mode(&mut self) -> BackendOutcome<i32> {
        self.property_i32(
            "org.gnome.Mutter.DisplayConfig",
            "/org/gnome/Mutter/DisplayConfig",
            "org.gnome.Mutter.DisplayConfig",
            "PowerSaveMode",
        )
    }

    fn mutter_idletime_ms(&mut self) -> BackendOutcome<u64> {
        let Some(connection) = &self.connection else {
            return BackendOutcome::Absent;
        };
        self.runtime.block_on(timeout(async {
            let proxy = Proxy::new(
                connection,
                "org.gnome.Mutter.IdleMonitor",
                "/org/gnome/Mutter/IdleMonitor/Core",
                "org.gnome.Mutter.IdleMonitor",
            )
            .await?;
            proxy.call::<_, _, u64>("GetIdletime", &()).await
        }))
    }
}

struct NativeSystemBus {
    runtime: Arc<tokio::runtime::Runtime>,
    connection: Option<Connection>,
    session_path: Option<zbus::zvariant::OwnedObjectPath>,
    signals_tx: mpsc::Sender<LockSignal>,
    signals_rx: mpsc::Receiver<LockSignal>,
    subscription: Option<tokio::task::JoinHandle<()>>,
}

impl NativeSystemBus {
    /// Points lock reads at the captured session. Returns whether the session changed,
    /// so the caller can subscribe to the new one's lock signals.
    fn retarget(&mut self, path: Option<&str>) -> bool {
        let Some(path) = path.and_then(|path| zbus::zvariant::OwnedObjectPath::try_from(path).ok())
        else {
            return false;
        };
        if self.session_path.as_ref() == Some(&path) {
            return false;
        }
        if let Some(task) = self.subscription.take() {
            task.abort();
        }
        let _ = self.signals_rx.try_iter().count();
        self.session_path = Some(path);
        true
    }

    fn resolve_path(&mut self) -> BackendOutcome<zbus::zvariant::OwnedObjectPath> {
        if let Some(path) = &self.session_path {
            return BackendOutcome::Available(path.clone());
        }
        let Some(connection) = &self.connection else {
            return BackendOutcome::Absent;
        };
        // GetSessionByPID requires this process to be a member of a login session's
        // cgroup, which a `systemd --user` service never is (it lives under
        // `user@<uid>.service`, not `session-N.scope`), so it always fails here with
        // NoSessionForPID. GetUserByPID only needs the PID's owning UID -- true of any
        // process -- then the user's own Display property names their primary
        // graphical session, which is the session we actually want to watch.
        let result: BackendOutcome<zbus::zvariant::OwnedObjectPath> =
            self.runtime.block_on(timeout(async {
                let manager = Proxy::new(
                    connection,
                    "org.freedesktop.login1",
                    "/org/freedesktop/login1",
                    "org.freedesktop.login1.Manager",
                )
                .await?;
                let user_path: zbus::zvariant::OwnedObjectPath = manager
                    .call::<_, _, zbus::zvariant::OwnedObjectPath>(
                        "GetUserByPID",
                        &(std::process::id(),),
                    )
                    .await?;
                let user = PropertiesProxy::builder(connection)
                    .destination("org.freedesktop.login1")?
                    .path(user_path)?
                    .build()
                    .await?;
                let interface =
                    zbus::names::InterfaceName::try_from("org.freedesktop.login1.User")?;
                let display: (String, zbus::zvariant::OwnedObjectPath) =
                    user.get(interface, "Display").await?.try_into()?;
                if display.1.as_str() == "/" {
                    return Err(zbus::Error::Failure(
                        "user has no active display session".into(),
                    ));
                }
                Ok(display.1)
            }));
        if let BackendOutcome::Available(path) = &result {
            self.session_path = Some(path.clone());
        }
        result
    }
}

impl SystemBusOps for NativeSystemBus {
    fn subscribe(&mut self) -> Result<(), String> {
        let path = match self.resolve_path() {
            BackendOutcome::Available(path) => path,
            BackendOutcome::Absent => return Err("system bus or logind session unavailable".into()),
            BackendOutcome::Broken(error) => return Err(error),
        };
        let connection = self.connection.clone().ok_or("system bus unavailable")?;
        let sender = self.signals_tx.clone();
        let (setup_tx, setup_rx) = tokio::sync::oneshot::channel();
        self.subscription = Some(self.runtime.spawn(async move {
            let proxy = match Proxy::new_owned(connection, "org.freedesktop.login1", path, "org.freedesktop.login1.Session").await {
                Ok(proxy) => proxy,
                Err(error) => { let _ = setup_tx.send(Err(error.to_string())); return; }
            };
            let (mut locks, mut unlocks) = match (proxy.receive_signal("Lock").await, proxy.receive_signal("Unlock").await) {
                (Ok(locks), Ok(unlocks)) => (locks, unlocks),
                (Err(error), _) | (_, Err(error)) => { let _ = setup_tx.send(Err(error.to_string())); return; }
            };
            let _ = setup_tx.send(Ok(()));
            loop {
                tokio::select! {
                    value = locks.next() => if value.is_some() { let _ = sender.send(LockSignal::Lock); } else { break },
                    value = unlocks.next() => if value.is_some() { let _ = sender.send(LockSignal::Unlock); } else { break },
                }
            }
        }));
        self.runtime
            .block_on(setup_rx)
            .map_err(|_| "logind subscription task stopped during setup".to_owned())?
    }

    fn locked_hint(&mut self) -> BackendOutcome<bool> {
        let path = match self.resolve_path() {
            BackendOutcome::Available(path) => path,
            BackendOutcome::Absent => return BackendOutcome::Absent,
            BackendOutcome::Broken(error) => return BackendOutcome::Broken(error),
        };
        let Some(connection) = &self.connection else {
            return BackendOutcome::Absent;
        };
        self.runtime.block_on(timeout(async {
            let proxy = PropertiesProxy::builder(connection)
                .destination("org.freedesktop.login1")?
                .path(path)?
                .build()
                .await?;
            let interface = zbus::names::InterfaceName::try_from("org.freedesktop.login1.Session")?;
            let value = proxy.get(interface, "LockedHint").await?;
            Ok(value.try_into()?)
        }))
    }

    fn drain_lock_signals(&mut self) -> Vec<LockSignal> {
        self.signals_rx.try_iter().collect()
    }
}

pub struct NativeActivitySources {
    desktop: String,
    session_type: String,
    session: NativeSessionBus,
    system: NativeSystemBus,
    wayland: NativeWaylandIdle,
    x11: NativeX11,
    cache: CacheState,
    /// Startup name probes run once. Row publication uses each `resolve` bound.
    probed_inventory: bool,
    follower: Option<SessionFollower>,
    last_kind: Option<crate::desktop_session::DesktopKind>,
    last_display: Option<String>,
    last_desktop_token: String,
    last_sway_socket: Option<String>,
}

impl NativeActivitySources {
    /// Activity read from the session capture follows, re-resolved at every poll.
    pub fn following(desktop: String, session_type: String, follower: SessionFollower) -> Self {
        Self::build(
            desktop,
            session_type,
            NativeX11::unconnected(),
            Some(follower),
        )
    }

    pub fn new(desktop: String, session_type: String) -> Self {
        Self::build(desktop, session_type, NativeX11::new(), None)
    }

    fn build(
        desktop: String,
        session_type: String,
        x11: NativeX11,
        follower: Option<SessionFollower>,
    ) -> Self {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("activity runtime"),
        );
        let session_connection = runtime.block_on(Connection::session()).ok();
        let system_connection = runtime.block_on(Connection::system()).ok();
        let (signals_tx, signals_rx) = mpsc::channel();
        Self {
            desktop: desktop.clone(),
            session_type,
            session: NativeSessionBus {
                runtime: Arc::clone(&runtime),
                connection: session_connection.clone(),
                screensavers: CachedScreenSavers {
                    ops: NativeScreenSaverProxyOps {
                        runtime: Arc::clone(&runtime),
                        connection: session_connection,
                    },
                    proxies: HashMap::new(),
                },
            },
            system: NativeSystemBus {
                runtime,
                connection: system_connection,
                session_path: None,
                signals_tx,
                signals_rx,
                subscription: None,
            },
            wayland: NativeWaylandIdle::new(),
            x11,
            cache: CacheState::default(),
            probed_inventory: false,
            follower,
            last_kind: None,
            last_display: None,
            last_desktop_token: desktop.clone(),
            last_sway_socket: None,
        }
    }
}

impl ActivityOps for NativeActivitySources {
    fn probe_once(&mut self) -> (ActivityState, BoundBackends) {
        let target = self.follower.as_mut().map(SessionFollower::resolve);
        if let Some(target) = &target {
            self.last_kind = target.kind;
            self.last_display = target.display.clone();
            let mut session_wayland = None;
            if let (Some(follower), Some(session_id)) = (&mut self.follower, &target.session_id) {
                let route_env = follower.route_environment(session_id);
                self.last_desktop_token = route_env.desktop.unwrap_or_default();
                self.last_sway_socket = route_env.sway_socket;
                session_wayland = route_env.wayland_display;
            } else {
                self.last_desktop_token = self.desktop.clone();
                self.last_sway_socket = None;
            }
            match target.kind {
                Some(DesktopKind::X11) => self.session_type = "x11".into(),
                Some(DesktopKind::Wayland) => self.session_type = "wayland".into(),
                None => {}
            }
            // Idle and power may use this display on Wayland. Foreground does not.
            self.x11.retarget(target.epoch, target.display.as_deref());
            let wayland_session = wayland_idle_wanted(target);
            if self.wayland.retarget(
                target.epoch,
                wayland_session,
                std::time::Instant::now(),
                || {
                    session_wayland_display(
                        session_wayland,
                        || crate::session_env::manager_environment(&crate::cli::SystemRunner),
                        std::env::var("WAYLAND_DISPLAY").ok(),
                        std::env::var("XDG_RUNTIME_DIR").ok(),
                        rustix::process::getuid().as_raw(),
                    )
                },
            ) {
                // Idle read from another compositor says nothing about this one.
                self.cache.forget_wayland_idle();
                if !wayland_session && target.local_desktops > 1 {
                    tracing::info!(
                        sessions = target.local_desktops,
                        "User idle: off while this user has more than one desktop session"
                    );
                }
            }
            if self.system.retarget(target.session_path.as_deref()) {
                self.cache.subscription_attempted = false;
                self.cache.lock_signal = Default::default();
            }
        } else {
            self.last_kind = None;
            self.last_display = None;
            self.last_desktop_token = self.desktop.clone();
            self.last_sway_socket = None;
        }
        if !self.probed_inventory {
            self.probed_inventory = true;
            let (_inventory, warnings) = probe_backends(
                &self.desktop,
                &self.session_type,
                &mut self.session,
                &mut self.system,
                &mut self.wayland,
                &mut self.x11,
            );
            for warning in warnings {
                tracing::warn!("{warning}");
            }
        }
        let (mut state, current) = resolve(
            &self.desktop,
            &self.session_type,
            &mut self.session,
            &mut self.system,
            &mut self.wayland,
            &mut self.x11,
            &mut self.cache,
        );
        for warning in self.cache.take_warnings() {
            emit_activity_log(warning);
        }
        if let Some(target) = target {
            state.session = target.presence;
            state.session_epoch = target.epoch;
            // With more than one desktop session of this user, the user bus's screen
            // saver can't say which session it speaks for; logind can.
            if target.presence.is_live()
                && target.local_desktops > 1
                && let BackendOutcome::Available(locked) = self.system.locked_hint()
            {
                state.screen_locked = locked;
            }
        }
        (state, bound_for_rows(current))
    }

    fn desktop_facts(&self) -> (Option<crate::desktop_session::DesktopKind>, Option<String>) {
        (self.last_kind, self.last_display.clone())
    }

    fn route_facts(&self) -> (String, Option<String>) {
        (
            self.last_desktop_token.clone(),
            self.last_sway_socket.clone(),
        )
    }
}

/// The followed session's Wayland socket and the runtime directory a bare name
/// lives in. In order: the session's own processes' (a compositor started from a tty
/// carries it there); the one the desktop imported into the user manager at login (a
/// compositor that is a user service, as GNOME's and Plasma's are, leaves nothing in
/// the session, and this app may have started before it); this process's own.
fn session_wayland_display(
    session: Option<String>,
    manager: impl FnOnce() -> HashMap<String, String>,
    own: Option<String>,
    own_runtime_dir: Option<String>,
    uid: u32,
) -> Option<(String, String, &'static str)> {
    let usable = |value: &String| !value.is_empty();
    let mut manager_runtime_dir = None;
    let (name, from) = match session.filter(usable) {
        Some(name) => (name, "session"),
        None => {
            let manager = manager();
            manager_runtime_dir = manager
                .get("XDG_RUNTIME_DIR")
                .filter(|value| value.starts_with('/'))
                .cloned();
            match manager
                .get("WAYLAND_DISPLAY")
                .filter(|value| usable(value))
                .cloned()
            {
                Some(name) => (name, "user manager"),
                None => (own.filter(usable)?, "startup"),
            }
        }
    };
    let runtime_dir = own_runtime_dir
        .filter(|value| value.starts_with('/'))
        .or(manager_runtime_dir)
        .unwrap_or_else(|| format!("/run/user/{uid}"));
    Some((runtime_dir, name, from))
}

/// Whether Wayland idle should follow `target`: a live Wayland session that is this
/// user's only desktop session. With two there is no telling which compositor a
/// socket name belongs to, and where idle pauses capture (KDE, wlroots) the wrong one
/// would pause it while the owner works.
fn wayland_idle_wanted(target: &crate::desktop_session::CaptureTarget) -> bool {
    target.presence.is_live()
        && target.kind == Some(DesktopKind::Wayland)
        && target.local_desktops <= 1
}

/// Rows follow the bound signals from this poll. A startup inventory that
/// later goes dark must not keep publishing that signal as active.
fn bound_for_rows(current: super::BoundBackends) -> super::BoundBackends {
    current
}

fn emit_activity_log(entry: super::ActivityLog) {
    match activity_log_level(&entry) {
        tracing::Level::DEBUG => tracing::debug!("{}", entry.message),
        _ => tracing::warn!("{}", entry.message),
    }
}

fn activity_log_level(entry: &super::ActivityLog) -> tracing::Level {
    match entry.level {
        ActivityLogLevel::Debug => tracing::Level::DEBUG,
        ActivityLogLevel::Warning => tracing::Level::WARN,
    }
}

async fn timeout<T>(future: impl Future<Output = zbus::Result<T>>) -> BackendOutcome<T> {
    match tokio::time::timeout(DBUS_TIMEOUT, future).await {
        Ok(Ok(value)) => BackendOutcome::Available(value),
        Ok(Err(error)) if service_missing(&error) => BackendOutcome::Absent,
        Ok(Err(error)) => BackendOutcome::Broken(error.to_string()),
        Err(_) => BackendOutcome::Broken(format!("timed out after {}s", DBUS_TIMEOUT.as_secs())),
    }
}

fn service_missing(error: &zbus::Error) -> bool {
    match error {
        zbus::Error::MethodError(name, _, _) => matches!(
            name.as_str(),
            "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner"
        ),
        zbus::Error::FDO(error) => matches!(
            error.as_ref(),
            zbus::fdo::Error::ServiceUnknown(_) | zbus::fdo::Error::NameHasNoOwner(_)
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, collections::VecDeque, rc::Rc};

    struct FakeProxyOps {
        constructions: Rc<Cell<usize>>,
        calls: VecDeque<BackendOutcome<bool>>,
    }

    impl ScreenSaverProxyOps for FakeProxyOps {
        type Proxy = ();
        fn construct(&mut self, _: &ScreenSaverSpec) -> BackendOutcome<Self::Proxy> {
            self.constructions.set(self.constructions.get() + 1);
            BackendOutcome::Available(())
        }
        fn get_active(&mut self, _: &Self::Proxy) -> BackendOutcome<bool> {
            self.calls.pop_front().expect("scripted proxy call")
        }
    }

    #[test]
    fn the_session_s_own_wayland_display_wins_then_the_manager_s_then_this_process_s() {
        let manager = |name: Option<&str>| {
            let mut env = HashMap::new();
            if let Some(name) = name {
                env.insert("WAYLAND_DISPLAY".to_owned(), name.to_owned());
            }
            env
        };
        let run = Some("/run/user/1000".to_owned());
        // A compositor started from a tty: its session carries the socket.
        assert_eq!(
            session_wayland_display(
                Some("wayland-1".into()),
                || panic!("the session answered; the manager is not read"),
                Some("wayland-0".into()),
                run.clone(),
                1000
            ),
            Some(("/run/user/1000".into(), "wayland-1".into(), "session"))
        );
        // GNOME or Plasma: nothing in the session; the desktop imported it at login.
        assert_eq!(
            session_wayland_display(
                None,
                || manager(Some("wayland-1")),
                Some("wayland-0".into()),
                run.clone(),
                1000
            ),
            Some(("/run/user/1000".into(), "wayland-1".into(), "user manager"))
        );
        // Not imported (yet): what this process was started with.
        assert_eq!(
            session_wayland_display(None, || manager(None), Some("wayland-0".into()), None, 1000),
            Some(("/run/user/1000".into(), "wayland-0".into(), "startup"))
        );
        assert_eq!(
            session_wayland_display(None, || manager(Some("")), None, run, 1000),
            None
        );
    }

    #[test]
    fn wayland_idle_follows_only_a_live_wayland_session_that_is_the_user_s_only_one() {
        use crate::desktop_session::{CaptureTarget, SessionPresence};
        let target = |presence, kind, local_desktops| CaptureTarget {
            presence,
            kind,
            local_desktops,
            ..CaptureTarget::default()
        };
        let wayland = Some(DesktopKind::Wayland);
        assert!(wayland_idle_wanted(&target(
            SessionPresence::Live,
            wayland,
            1
        )));
        assert!(!wayland_idle_wanted(&target(
            SessionPresence::Live,
            wayland,
            2
        )));
        assert!(!wayland_idle_wanted(&target(
            SessionPresence::Live,
            Some(DesktopKind::X11),
            1
        )));
        assert!(!wayland_idle_wanted(&target(
            SessionPresence::NoDesktop,
            wayland,
            1
        )));
        assert!(!wayland_idle_wanted(&target(
            SessionPresence::NotActive,
            wayland,
            1
        )));
    }

    #[test]
    fn native_cache_layer_reuses_and_invalidates_proxy() {
        // tests/test_activity.py::TestIsScreenLocked::test_is_screen_locked_caches_and_invalidates_same_bus
        let constructions = Rc::new(Cell::new(0));
        let mut cache = CachedScreenSavers {
            ops: FakeProxyOps {
                constructions: Rc::clone(&constructions),
                calls: [
                    BackendOutcome::Available(false),
                    BackendOutcome::Available(false),
                    BackendOutcome::Broken("NoReply".into()),
                    BackendOutcome::Available(false),
                ]
                .into(),
            },
            proxies: HashMap::new(),
        };
        assert!(matches!(
            cache.get_active(&super::super::FDO),
            BackendOutcome::Available(false)
        ));
        assert!(matches!(
            cache.get_active(&super::super::FDO),
            BackendOutcome::Available(false)
        ));
        assert_eq!(constructions.get(), 1);
        assert!(matches!(
            cache.get_active(&super::super::FDO),
            BackendOutcome::Broken(_)
        ));
        assert!(matches!(
            cache.get_active(&super::super::FDO),
            BackendOutcome::Available(false)
        ));
        assert_eq!(constructions.get(), 2);
    }

    #[test]
    fn service_missing_uses_structured_error_names() {
        assert!(service_missing(&zbus::Error::FDO(Box::new(
            zbus::fdo::Error::ServiceUnknown("missing".into()),
        ))));
        assert!(service_missing(&zbus::Error::FDO(Box::new(
            zbus::fdo::Error::NameHasNoOwner("missing".into()),
        ))));
        assert!(!service_missing(&zbus::Error::FDO(Box::new(
            zbus::fdo::Error::NoReply("broken".into()),
        ))));
    }

    #[test]
    fn publication_follows_the_latest_bound_after_a_loss() {
        let startup = super::super::BoundBackends {
            wayland_idle: true,
            ..super::super::BoundBackends::default()
        };
        let lost = super::super::BoundBackends::default();
        let published = super::bound_for_rows(lost);
        assert!(startup.idle_signal().is_some());
        assert!(published.idle_signal().is_none());
        let recovered = super::super::BoundBackends {
            mutter_idle: true,
            ..super::super::BoundBackends::default()
        };
        assert_eq!(
            super::bound_for_rows(recovered).idle_signal(),
            Some("Mutter IdleMonitor")
        );
    }

    #[test]
    fn repeated_power_failure_uses_debug_after_warning() {
        assert_eq!(
            activity_log_level(&super::super::ActivityLog {
                level: ActivityLogLevel::Warning,
                message: "first".into()
            }),
            tracing::Level::WARN
        );
        assert_eq!(
            activity_log_level(&super::super::ActivityLog {
                level: ActivityLogLevel::Debug,
                message: "repeat".into()
            }),
            tracing::Level::DEBUG
        );
    }
}
