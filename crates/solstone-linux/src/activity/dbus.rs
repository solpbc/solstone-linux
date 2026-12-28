// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, mpsc},
    task::{Context, Poll},
    time::Duration,
};

use futures_util::{Stream, StreamExt};
use zbus::{Connection, Proxy, fdo::PropertiesProxy};

use super::{
    ActivityLogLevel, ActivityOps, BackendOutcome, BoundBackends, CINNAMON, CacheState,
    DBUS_TIMEOUT, FDO, GNOME, LockLookups, LockSignal, MATE, ScreenSaverSpec, SessionBusOps,
    SystemBusOps, TIMED_OUT, XFCE, probe_backends, resolve, wayland_idle::NativeWaylandIdle,
    x11::NativeX11,
};
use crate::{
    desktop_session::{DesktopKind, SessionFollower, normalize_desktop_token},
    observer::ActivityState,
};

const WATCHED_SESSION_NAMES: [&str; 7] = [
    FDO.bus,
    GNOME.bus,
    CINNAMON.bus,
    XFCE.bus,
    MATE.bus,
    "org.gnome.Mutter.DisplayConfig",
    "org.gnome.Mutter.IdleMonitor",
];

const PRESENCE_RETRY_BACKOFF: Duration = Duration::from_secs(60);

fn screensaver_key_for_bus(bus: &str) -> Option<&'static str> {
    [FDO, GNOME, CINNAMON, XFCE, MATE]
        .into_iter()
        .find(|spec| spec.bus == bus)
        .map(|spec| spec.key)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct OwnerChange {
    name: &'static str,
    old_owner: String,
    new_owner: String,
}

type OwnerChangeStream = Pin<Box<dyn Stream<Item = Result<OwnerChange, String>> + Send>>;
type SeedOutput = Result<(HashSet<&'static str>, Vec<OwnerChangeStream>), String>;
type SeedFuture<'a> = Pin<Box<dyn Future<Output = SeedOutput> + Send + 'a>>;

trait PresenceBackend: Send + 'static {
    fn has_connection(&self) -> bool;

    fn subscribe_and_seed(&self) -> SeedFuture<'_>;
}

struct NativePresenceBackend {
    connection: Option<Connection>,
}

impl PresenceBackend for NativePresenceBackend {
    fn has_connection(&self) -> bool {
        self.connection.is_some()
    }

    fn subscribe_and_seed(&self) -> SeedFuture<'_> {
        let connection = self.connection.clone();
        Box::pin(async move {
            let Some(connection) = connection else {
                return Err("session bus unavailable".into());
            };
            tokio::time::timeout(DBUS_TIMEOUT, async move {
                let proxy = zbus::fdo::DBusProxy::new(&connection)
                    .await
                    .map_err(|e| e.to_string())?;
                // Subscribe with server-side arg0 filters BEFORE seeding so no
                // NameOwnerChanged event can slip between subscribe and ListNames
                // and ephemeral `:1.xxx` churn never enters zbus's bounded queue.
                let mut raw_streams = Vec::with_capacity(WATCHED_SESSION_NAMES.len());
                for name in WATCHED_SESSION_NAMES {
                    let stream = proxy
                        .receive_name_owner_changed_with_args(&[(0, name)])
                        .await
                        .map_err(|e| e.to_string())?;
                    raw_streams.push((name, stream));
                }
                let listed = proxy.list_names().await.map_err(|e| e.to_string())?;
                let mut owned = HashSet::new();
                for name in listed {
                    if let Some(&watched) =
                        WATCHED_SESSION_NAMES.iter().find(|&&w| w == name.as_str())
                    {
                        owned.insert(watched);
                    }
                }
                let streams: Vec<OwnerChangeStream> = raw_streams
                    .into_iter()
                    .map(|(watched, stream)| {
                        let mapped = stream.map(move |change| {
                            let args = change.args().map_err(|e| e.to_string())?;
                            let old_owner = args
                                .old_owner()
                                .as_ref()
                                .map(|s| s.as_str().to_owned())
                                .unwrap_or_default();
                            let new_owner = args
                                .new_owner()
                                .as_ref()
                                .map(|s| s.as_str().to_owned())
                                .unwrap_or_default();
                            Ok(OwnerChange {
                                name: watched,
                                old_owner,
                                new_owner,
                            })
                        });
                        Box::pin(mapped) as OwnerChangeStream
                    })
                    .collect();
                Ok((owned, streams))
            })
            .await
            .map_err(|_| {
                format!(
                    "presence subscribe timed out after {}s",
                    DBUS_TIMEOUT.as_secs()
                )
            })?
        })
    }
}

#[derive(Default)]
struct PresenceShared {
    healthy: bool,
    owned: HashSet<&'static str>,
    evicted_buses: HashSet<&'static str>,
    evict_all: bool,
    died_at: Option<tokio::time::Instant>,
}

struct NextFromAll<'a>(&'a mut [OwnerChangeStream]);

impl Future for NextFromAll<'_> {
    type Output = Option<OwnerChange>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        for stream in self.0.iter_mut() {
            match stream.as_mut().poll_next(cx) {
                Poll::Ready(Some(Ok(change))) => return Poll::Ready(Some(change)),
                // Any single watched stream terminating or erroring degrades the
                // entire tracker so no name can become silently stale.
                Poll::Ready(Some(Err(_))) | Poll::Ready(None) => return Poll::Ready(None),
                Poll::Pending => {}
            }
        }
        Poll::Pending
    }
}

async fn drive_presence_streams(
    mut streams: Vec<OwnerChangeStream>,
    shared: Arc<Mutex<PresenceShared>>,
) {
    while let Some(change) = NextFromAll(&mut streams).await {
        let mut guard = shared.lock().unwrap_or_else(|p| p.into_inner());
        if change.new_owner.is_empty() {
            guard.owned.remove(change.name);
        } else {
            guard.owned.insert(change.name);
        }
        if change.old_owner != change.new_owner {
            guard.evicted_buses.insert(change.name);
        }
    }
    drop(streams);
    let mut guard = shared.lock().unwrap_or_else(|p| p.into_inner());
    guard.healthy = false;
    guard.died_at = Some(tokio::time::Instant::now());
}

struct SessionPresenceTracker<B: PresenceBackend> {
    backend: B,
    shared: Arc<Mutex<PresenceShared>>,
    task: Option<tokio::task::JoinHandle<()>>,
    next_retry: Option<tokio::time::Instant>,
    was_degraded: bool,
}

impl<B: PresenceBackend> SessionPresenceTracker<B> {
    fn new(backend: B) -> Self {
        Self {
            backend,
            shared: Arc::new(Mutex::new(PresenceShared::default())),
            task: None,
            next_retry: None,
            was_degraded: false,
        }
    }

    async fn ensure_subscribed_async(&mut self) {
        // Yield once so already-buffered NameOwnerChanged events on the
        // current_thread runtime apply before reading presence state.
        tokio::task::yield_now().await;
        {
            let mut guard = self.shared.lock().unwrap_or_else(|p| p.into_inner());
            if guard.healthy {
                return;
            }
            if let Some(died_at) = guard.died_at.take() {
                self.was_degraded = true;
                self.next_retry = Some(died_at + PRESENCE_RETRY_BACKOFF);
            }
        }
        if !self.backend.has_connection() {
            return;
        }
        let now = tokio::time::Instant::now();
        if self.next_retry.is_some_and(|at| now < at) {
            return;
        }
        if let Some(old) = self.task.take() {
            old.abort();
        }
        match self.backend.subscribe_and_seed().await {
            Ok((owned, streams)) => {
                {
                    let mut guard = self.shared.lock().unwrap_or_else(|p| p.into_inner());
                    guard.owned = owned;
                    guard.healthy = true;
                    guard.died_at = None;
                    if self.was_degraded {
                        guard.evict_all = true;
                        self.was_degraded = false;
                    }
                }
                self.next_retry = None;
                let shared = Arc::clone(&self.shared);
                self.task = Some(tokio::spawn(drive_presence_streams(streams, shared)));
                // Drain any event buffered on the subscribed streams while seeding ran
                // so it applies strictly after the seed.
                tokio::task::yield_now().await;
            }
            Err(error) => {
                tracing::debug!(%error, "Session-bus presence tracker degraded; falling back to direct probes");
                self.was_degraded = true;
                self.next_retry = Some(tokio::time::Instant::now() + PRESENCE_RETRY_BACKOFF);
            }
        }
    }

    fn take_evictions(&self) -> (bool, Vec<&'static str>) {
        let mut guard = self.shared.lock().unwrap_or_else(|p| p.into_inner());
        let all = std::mem::take(&mut guard.evict_all);
        let buses = guard.evicted_buses.drain().collect();
        (all, buses)
    }

    fn is_owned_if_healthy(&self, bus: &'static str) -> Option<bool> {
        let guard = self.shared.lock().unwrap_or_else(|p| p.into_inner());
        guard.healthy.then(|| guard.owned.contains(bus))
    }
}

impl<B: PresenceBackend> Drop for SessionPresenceTracker<B> {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

async fn wait_next_async(notify: &tokio::sync::Notify, wait: Duration) {
    tokio::select! {
        () = notify.notified() => {}
        () = tokio::time::sleep(wait) => {}
    }
}

fn effective_desktop(
    startup: &str,
    switched_from_startup: bool,
    route_desktop: &str,
    target_desktop: &str,
) -> String {
    let route_norm = normalize_desktop_token(route_desktop);
    if !route_norm.is_empty() {
        return route_norm.to_owned();
    }
    let target_norm = normalize_desktop_token(target_desktop);
    if !target_norm.is_empty() {
        return target_norm.to_owned();
    }
    if switched_from_startup {
        String::new()
    } else {
        startup.to_owned()
    }
}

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

trait DirectSessionOps {
    fn name_has_owner(&mut self, bus: &'static str) -> BackendOutcome<bool>;
    fn mutter_power_mode(&mut self) -> BackendOutcome<i32>;
    fn mutter_idletime_ms(&mut self) -> BackendOutcome<u64>;
}

struct NativeDirectSessionOps {
    runtime: Arc<tokio::runtime::Runtime>,
    connection: Option<Connection>,
}

impl NativeDirectSessionOps {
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

impl DirectSessionOps for NativeDirectSessionOps {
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

struct PresenceSessionBus<P: PresenceBackend, S: ScreenSaverProxyOps, D: DirectSessionOps> {
    runtime: Arc<tokio::runtime::Runtime>,
    screensavers: CachedScreenSavers<S>,
    direct: D,
    presence: SessionPresenceTracker<P>,
}

type NativeSessionBus =
    PresenceSessionBus<NativePresenceBackend, NativeScreenSaverProxyOps, NativeDirectSessionOps>;

impl<P: PresenceBackend, S: ScreenSaverProxyOps, D: DirectSessionOps> PresenceSessionBus<P, S, D> {
    fn sync_presence(&mut self) {
        self.runtime
            .block_on(self.presence.ensure_subscribed_async());
        let (all, evicted) = self.presence.take_evictions();
        if all {
            self.screensavers.proxies.clear();
        } else {
            for bus in evicted {
                if let Some(key) = screensaver_key_for_bus(bus) {
                    self.screensavers.proxies.remove(key);
                }
            }
        }
    }
}

impl<P: PresenceBackend, S: ScreenSaverProxyOps, D: DirectSessionOps> SessionBusOps
    for PresenceSessionBus<P, S, D>
{
    fn get_active(&mut self, spec: &ScreenSaverSpec) -> BackendOutcome<bool> {
        self.sync_presence();
        if self.presence.is_owned_if_healthy(spec.bus) == Some(false) {
            return BackendOutcome::Absent;
        }
        self.screensavers.get_active(spec)
    }

    fn name_has_owner(&mut self, bus: &'static str) -> BackendOutcome<bool> {
        self.sync_presence();
        if WATCHED_SESSION_NAMES.contains(&bus)
            && let Some(owned) = self.presence.is_owned_if_healthy(bus)
        {
            return BackendOutcome::Available(owned);
        }
        self.direct.name_has_owner(bus)
    }

    fn mutter_power_mode(&mut self) -> BackendOutcome<i32> {
        self.sync_presence();
        if self
            .presence
            .is_owned_if_healthy("org.gnome.Mutter.DisplayConfig")
            == Some(false)
        {
            return BackendOutcome::Absent;
        }
        self.direct.mutter_power_mode()
    }

    fn mutter_idletime_ms(&mut self) -> BackendOutcome<u64> {
        self.sync_presence();
        if self
            .presence
            .is_owned_if_healthy("org.gnome.Mutter.IdleMonitor")
            == Some(false)
        {
            return BackendOutcome::Absent;
        }
        self.direct.mutter_idletime_ms()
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
    runtime: Arc<tokio::runtime::Runtime>,
    watch_notify: Arc<tokio::sync::Notify>,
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
    initial_session_id: Option<String>,
    last_kind: Option<crate::desktop_session::DesktopKind>,
    last_display: Option<String>,
    last_desktop_token: String,
    last_sway_socket: Option<String>,
}

impl NativeActivitySources {
    /// Activity read from the session capture follows, re-resolved at every poll.
    pub fn following(desktop: String, session_type: String, follower: SessionFollower) -> Self {
        #[cfg(feature = "glow")]
        let notify = super::watch_notify();
        #[cfg(not(feature = "glow"))]
        let notify = Arc::new(tokio::sync::Notify::new());
        Self::build(
            desktop,
            session_type,
            NativeX11::unconnected(),
            Some(follower),
            notify,
        )
    }

    pub fn new(desktop: String, session_type: String) -> Self {
        Self::build(
            desktop,
            session_type,
            NativeX11::new(),
            None,
            Arc::new(tokio::sync::Notify::new()),
        )
    }

    fn build(
        desktop: String,
        session_type: String,
        x11: NativeX11,
        follower: Option<SessionFollower>,
        watch_notify: Arc<tokio::sync::Notify>,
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
            runtime: Arc::clone(&runtime),
            watch_notify,
            desktop: desktop.clone(),
            session_type,
            session: NativeSessionBus {
                runtime: Arc::clone(&runtime),
                screensavers: CachedScreenSavers {
                    ops: NativeScreenSaverProxyOps {
                        runtime: Arc::clone(&runtime),
                        connection: session_connection.clone(),
                    },
                    proxies: HashMap::new(),
                },
                direct: NativeDirectSessionOps {
                    runtime: Arc::clone(&runtime),
                    connection: session_connection.clone(),
                },
                presence: SessionPresenceTracker::new(NativePresenceBackend {
                    connection: session_connection,
                }),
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
            initial_session_id: None,
            last_kind: None,
            last_display: None,
            last_desktop_token: desktop.clone(),
            last_sway_socket: None,
        }
    }
}

impl ActivityOps for NativeActivitySources {
    fn lock_lookups(&self) -> LockLookups {
        self.cache.lock_lookups.clone()
    }

    fn probe_once(&mut self) -> (ActivityState, BoundBackends) {
        let target = self.follower.as_mut().map(SessionFollower::resolve);
        let effective = if let Some(target) = &target {
            self.last_kind = target.kind;
            self.last_display = target.display.clone();
            let mut session_wayland = None;
            let mut switched_from_startup = false;
            if let (Some(follower), Some(session_id)) = (&mut self.follower, &target.session_id) {
                if target.presence.is_live() {
                    if self.initial_session_id.is_none() {
                        self.initial_session_id = Some(session_id.clone());
                    }
                    switched_from_startup =
                        self.initial_session_id.as_deref() != Some(session_id.as_str());
                }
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
            if target.presence.is_live() {
                effective_desktop(
                    &self.desktop,
                    switched_from_startup,
                    &self.last_desktop_token,
                    &target.desktop,
                )
            } else {
                self.desktop.clone()
            }
        } else {
            self.last_kind = None;
            self.last_display = None;
            self.last_desktop_token = self.desktop.clone();
            self.last_sway_socket = None;
            self.desktop.clone()
        };
        if !self.probed_inventory {
            self.probed_inventory = true;
            let (_inventory, warnings) = probe_backends(
                &effective,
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
            &effective,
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

    fn wait_next(&mut self, wait: Duration) {
        let notify = Arc::clone(&self.watch_notify);
        self.runtime.block_on(wait_next_async(&notify, wait));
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
        Err(_) => BackendOutcome::Broken(format!("{TIMED_OUT} {}s", DBUS_TIMEOUT.as_secs())),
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

    struct CountingStream {
        rx: tokio::sync::mpsc::UnboundedReceiver<Result<OwnerChange, String>>,
        drops: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl Drop for CountingStream {
        fn drop(&mut self) {
            self.drops.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }

    impl Stream for CountingStream {
        type Item = Result<OwnerChange, String>;

        fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            self.rx.poll_recv(cx)
        }
    }

    struct ScriptedPresenceBackend {
        connected: bool,
        attempts: Arc<std::sync::atomic::AtomicUsize>,
        replies: Arc<Mutex<VecDeque<SeedOutput>>>,
    }

    impl PresenceBackend for ScriptedPresenceBackend {
        fn has_connection(&self) -> bool {
            self.connected
        }

        fn subscribe_and_seed(&self) -> SeedFuture<'_> {
            self.attempts
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let reply = self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| Err("no scripted reply".into()));
            Box::pin(async move { reply })
        }
    }

    fn make_seven_streams(
        drops: &Arc<std::sync::atomic::AtomicUsize>,
    ) -> (
        Vec<tokio::sync::mpsc::UnboundedSender<Result<OwnerChange, String>>>,
        Vec<OwnerChangeStream>,
    ) {
        let mut txs = Vec::new();
        let mut streams = Vec::new();
        for _ in 0..WATCHED_SESSION_NAMES.len() {
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            txs.push(tx);
            streams.push(Box::pin(CountingStream {
                rx,
                drops: Arc::clone(drops),
            }) as OwnerChangeStream);
        }
        (txs, streams)
    }

    struct CountingDirectOps {
        rpc_calls: Rc<Cell<usize>>,
    }

    impl DirectSessionOps for CountingDirectOps {
        fn name_has_owner(&mut self, _bus: &'static str) -> BackendOutcome<bool> {
            self.rpc_calls.set(self.rpc_calls.get() + 1);
            BackendOutcome::Available(false)
        }

        fn mutter_power_mode(&mut self) -> BackendOutcome<i32> {
            self.rpc_calls.set(self.rpc_calls.get() + 1);
            BackendOutcome::Available(0)
        }

        fn mutter_idletime_ms(&mut self) -> BackendOutcome<u64> {
            self.rpc_calls.set(self.rpc_calls.get() + 1);
            BackendOutcome::Available(123)
        }
    }

    #[test]
    fn presence_session_bus_short_circuits_rpcs_evicts_proxies_and_degrades_on_none_or_err() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        // Dedicated current_thread runtime with paused Tokio time so SessionBusOps
        // calls `self.runtime.block_on(...)` directly without nesting block_on.
        let runtime = Arc::new(
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .start_paused(true)
                .build()
                .unwrap(),
        );

        let attempts = Arc::new(AtomicUsize::new(0));
        let drops1 = Arc::new(AtomicUsize::new(0));
        let (mut txs1, streams1) = make_seven_streams(&drops1);

        // Buffer a GNOME removal BEFORE seeding runs: seed includes GNOME, FIFO drain
        // applies removal AFTER seed so seed never overwrites it.
        txs1[1]
            .send(Ok(OwnerChange {
                name: GNOME.bus,
                old_owner: ":1.10".into(),
                new_owner: String::new(),
            }))
            .unwrap();
        let initial_seed: HashSet<&'static str> = [GNOME.bus].into_iter().collect();

        let drops2 = Arc::new(AtomicUsize::new(0));
        let (txs2, streams2) = make_seven_streams(&drops2);

        let drops3 = Arc::new(AtomicUsize::new(0));
        let (txs3, streams3) = make_seven_streams(&drops3);

        let replies = Arc::new(Mutex::new(VecDeque::from([
            Ok((initial_seed, streams1)),
            Err("bus temporarily unavailable".into()),
            Ok((HashSet::from([FDO.bus]), streams2)),
            Ok((HashSet::from([FDO.bus]), streams3)),
        ])));

        let constructions = Rc::new(Cell::new(0));
        let direct_rpcs = Rc::new(Cell::new(0));
        let mut bus = PresenceSessionBus {
            runtime: Arc::clone(&runtime),
            screensavers: CachedScreenSavers {
                ops: FakeProxyOps {
                    constructions: Rc::clone(&constructions),
                    calls: [
                        BackendOutcome::Available(false),
                        BackendOutcome::Available(false),
                        BackendOutcome::Available(true),
                        BackendOutcome::Available(false),
                        BackendOutcome::Available(true),
                        BackendOutcome::Available(false),
                    ]
                    .into(),
                },
                proxies: HashMap::new(),
            },
            direct: CountingDirectOps {
                rpc_calls: Rc::clone(&direct_rpcs),
            },
            presence: SessionPresenceTracker::new(ScriptedPresenceBackend {
                connected: true,
                attempts: Arc::clone(&attempts),
                replies,
            }),
        };

        // 1. All 7 watched names unowned (GNOME removal buffered during seed wins):
        //    get_active, mutter_power_mode, mutter_idletime_ms -> Absent with 0 RPCs;
        //    name_has_owner -> Available(false) with 0 RPCs.
        assert_eq!(bus.get_active(&FDO), BackendOutcome::Absent);
        assert_eq!(bus.get_active(&GNOME), BackendOutcome::Absent);
        assert_eq!(bus.mutter_power_mode(), BackendOutcome::Absent);
        assert_eq!(bus.mutter_idletime_ms(), BackendOutcome::Absent);
        assert_eq!(
            bus.name_has_owner(FDO.bus),
            BackendOutcome::Available(false)
        );
        assert_eq!(
            bus.name_has_owner(GNOME.bus),
            BackendOutcome::Available(false)
        );
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
        assert_eq!(constructions.get(), 0);
        assert_eq!(direct_rpcs.get(), 0);

        // 2. Deliver NameOwnerChanged while parked in wait_next_async -> processed with 0
        //    other RPCs; name_has_owner returns Available(true) with 0 direct RPCs, and
        //    get_active constructs + reuses the CachedScreenSavers proxy.
        let notify = Arc::new(tokio::sync::Notify::new());
        let tx_fdo = txs1[0].clone();
        runtime.block_on(async {
            let wake_task = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                tx_fdo
                    .send(Ok(OwnerChange {
                        name: FDO.bus,
                        old_owner: String::new(),
                        new_owner: ":1.20".into(),
                    }))
                    .unwrap();
            });
            wait_next_async(&notify, Duration::from_secs(2)).await;
            wake_task.await.unwrap();
        });
        assert_eq!(bus.name_has_owner(FDO.bus), BackendOutcome::Available(true));
        assert_eq!(direct_rpcs.get(), 0);
        assert_eq!(bus.get_active(&FDO), BackendOutcome::Available(false));
        assert_eq!(bus.get_active(&FDO), BackendOutcome::Available(false));
        assert_eq!(constructions.get(), 1);

        // 3. Direct owner replacement (:1.20 -> :1.21) keeps FDO owned AND evicts the
        //    CachedScreenSavers proxy so the next get_active reconstructs it.
        txs1[0]
            .send(Ok(OwnerChange {
                name: FDO.bus,
                old_owner: ":1.20".into(),
                new_owner: ":1.21".into(),
            }))
            .unwrap();
        assert_eq!(bus.get_active(&FDO), BackendOutcome::Available(true));
        assert_eq!(constructions.get(), 2);

        // 4. Releasing FDO (:1.21 -> "") stops probing with 0 further constructions/RPCs.
        txs1[0]
            .send(Ok(OwnerChange {
                name: FDO.bus,
                old_owner: ":1.21".into(),
                new_owner: String::new(),
            }))
            .unwrap();
        assert_eq!(bus.get_active(&FDO), BackendOutcome::Absent);
        assert_eq!(
            bus.name_has_owner(FDO.bus),
            BackendOutcome::Available(false)
        );
        assert_eq!(constructions.get(), 2);
        assert_eq!(direct_rpcs.get(), 0);

        // 5. Dropping just 1 of the 7 streams (None) tears down ALL 7 streams and degrades
        //    the tracker -> falls back to direct probes while respecting 60 s backoff.
        drop(txs1.remove(3));
        runtime.block_on(async {
            tokio::task::yield_now().await;
            tokio::task::yield_now().await;
        });
        assert_eq!(drops1.load(Ordering::SeqCst), WATCHED_SESSION_NAMES.len());
        // Direct probe runs while degraded (populates cached FDO proxy while unmonitored).
        assert_eq!(bus.mutter_power_mode(), BackendOutcome::Available(0));
        assert_eq!(direct_rpcs.get(), 1);
        assert_eq!(bus.get_active(&FDO), BackendOutcome::Available(false));
        assert_eq!(constructions.get(), 3);
        assert_eq!(attempts.load(Ordering::SeqCst), 1);

        // Backoff: at 59 s still no retry.
        runtime.block_on(tokio::time::advance(Duration::from_secs(59)));
        assert_eq!(bus.mutter_idletime_ms(), BackendOutcome::Available(123));
        assert_eq!(direct_rpcs.get(), 2);
        assert_eq!(attempts.load(Ordering::SeqCst), 1);

        // At 60 s, retry runs (scripted Err), staying degraded for another 60 s.
        runtime.block_on(tokio::time::advance(Duration::from_secs(1)));
        assert_eq!(bus.mutter_idletime_ms(), BackendOutcome::Available(123));
        assert_eq!(attempts.load(Ordering::SeqCst), 2);
        assert_eq!(direct_rpcs.get(), 3);

        // At another 60 s, retry recovers healthy AND evicts pre-recovery CachedScreenSavers
        // proxies (forcing construction #4 on get_active(&FDO)).
        runtime.block_on(tokio::time::advance(Duration::from_secs(60)));
        assert_eq!(bus.get_active(&FDO), BackendOutcome::Available(true));
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
        assert_eq!(constructions.get(), 4);
        assert_eq!(bus.mutter_power_mode(), BackendOutcome::Absent);
        assert_eq!(direct_rpcs.get(), 3);

        // 6. Stream error (Err) on ANY 1 of the 7 streams also tears down ALL 7 streams
        //    immediately and degrades the tracker, recovering cleanly after 60 s.
        txs2[5].send(Err("malformed signal args".into())).unwrap();
        runtime.block_on(async {
            tokio::task::yield_now().await;
            tokio::task::yield_now().await;
        });
        assert_eq!(drops2.load(Ordering::SeqCst), WATCHED_SESSION_NAMES.len());
        assert_eq!(bus.mutter_power_mode(), BackendOutcome::Available(0));
        assert_eq!(direct_rpcs.get(), 4);
        runtime.block_on(tokio::time::advance(Duration::from_secs(60)));
        assert_eq!(bus.get_active(&FDO), BackendOutcome::Available(false));
        assert_eq!(attempts.load(Ordering::SeqCst), 4);
        assert_eq!(constructions.get(), 5);
        drop(txs2);
        drop(txs3);
    }

    #[tokio::test(start_paused = true)]
    async fn disconnected_presence_tracker_never_runs_retry_loop() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let attempts = Arc::new(AtomicUsize::new(0));
        let mut tracker = SessionPresenceTracker::new(ScriptedPresenceBackend {
            connected: false,
            attempts: Arc::clone(&attempts),
            replies: Arc::new(Mutex::new(VecDeque::new())),
        });
        tracker.ensure_subscribed_async().await;
        tokio::time::advance(Duration::from_secs(120)).await;
        tracker.ensure_subscribed_async().await;
        assert_eq!(attempts.load(Ordering::SeqCst), 0);
        assert_eq!(tracker.is_owned_if_healthy(FDO.bus), None);
    }

    #[tokio::test(start_paused = true)]
    async fn wait_next_wakes_immediately_when_notify_one_fired_before_select() {
        let notify = Arc::new(tokio::sync::Notify::new());
        // Simulate watch_lock(true) landing after WATCHING.load(false) and BEFORE wait_next enters select!.
        notify.notify_one();
        let before = tokio::time::Instant::now();
        wait_next_async(&notify, super::super::POLL_INTERVAL).await;
        assert_eq!(tokio::time::Instant::now() - before, Duration::ZERO);
    }

    #[test]
    fn effective_desktop_preserves_ubuntu_gnome_normalizes_variants_and_blocks_stale_startup_leak()
    {
        // Ubuntu GNOME: Session.Desktop="ubuntu" with empty route_env must keep GNOME semantics.
        let ubuntu = effective_desktop("ubuntu:GNOME", false, "", "ubuntu");
        assert!(super::super::desktop_has_token(&ubuntu, "gnome"));
        assert_eq!(
            super::super::lock_chain(&ubuntu)[0].key,
            GNOME.key,
            "Ubuntu GNOME must stay on GNOME_LOCK_CHAIN"
        );

        // Session variants normalize cleanly even with empty startup XDG_CURRENT_DESKTOP.
        for gnome_var in ["gnome-wayland", "gnome-xorg", "pop"] {
            let eff = effective_desktop("", false, "", gnome_var);
            assert!(
                super::super::desktop_has_token(&eff, "gnome"),
                "{gnome_var}"
            );
        }
        for kde_var in ["plasma", "plasmawayland", "plasmax11"] {
            let eff = effective_desktop("", false, "", kde_var);
            assert!(super::super::desktop_has_token(&eff, "kde"), "{kde_var}");
        }

        // Live-session precedence on cross-desktop switch.
        assert_eq!(effective_desktop("KDE", true, "GNOME", "plasma"), "GNOME");
        assert_eq!(effective_desktop("ubuntu:GNOME", true, "", "sway"), "sway");

        // Switching away from startup ubuntu:GNOME to a live TTY compositor with empty
        // route_desktop and empty target_desktop must NOT leak startup ubuntu:GNOME.
        let switched_tty = effective_desktop("ubuntu:GNOME", true, "", "");
        assert_eq!(switched_tty, "");
        assert!(!super::super::desktop_has_token(&switched_tty, "gnome"));
    }
}
