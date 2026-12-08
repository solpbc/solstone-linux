// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::{
    os::unix::net::UnixStream,
    path::Path,
    time::{Duration, Instant},
};

use rustix::event::{PollFd, PollFlags, poll};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop,
    protocol::{wl_callback, wl_registry, wl_seat},
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1, ext_idle_notifier_v1,
};

use super::{BackendOutcome, IDLE_THRESHOLD, IdleEdge, WaylandIdleOps};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdleEdges {
    idle: bool,
}

impl IdleEdges {
    pub fn idled(&mut self) {
        self.idle = true;
    }
    pub fn resumed(&mut self) {
        self.idle = false;
    }
    pub fn current(self) -> bool {
        self.idle
    }
}

#[derive(Default)]
struct WaylandState {
    edges: IdleEdges,
    notifier: Option<ext_idle_notifier_v1::ExtIdleNotifierV1>,
    notification: Option<ext_idle_notification_v1::ExtIdleNotificationV1>,
    seat: Option<wl_seat::WlSeat>,
    synced: bool,
}

struct Connected {
    connection: Connection,
    queue: EventQueue<WaylandState>,
    state: WaylandState,
}

pub struct NativeWaylandIdle {
    connected: Option<Connected>,
    follow: Follow,
}

/// How long to wait before dialling the session's compositor again: after it could not
/// be reached (at login it starts a moment after the session does), and after a
/// connection to it, should that connection break.
const RECONNECT_BACKOFF: Duration = Duration::from_secs(30);
/// The longest a connection attempt may wait on the compositor.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// Which desktop session the connection belongs to, and whether to connect now.
///
/// A connection is made to one compositor and dies with it, so it is remade when the
/// followed session changes: a logout and login, a switch to another session, or an
/// app that started before the desktop did (the user manager starts it at login,
/// before the compositor exists).
#[derive(Debug, Default)]
struct Follow {
    epoch: Option<u64>,
    /// The compositor answered and offers no idle notifier: nothing to retry until
    /// the session changes.
    settled: bool,
    next_try: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Keep,
    Drop,
    Connect,
}

enum Failure {
    /// The compositor is not there (yet), or its socket isn't known.
    Unreachable(String),
    /// The compositor answered without `ext_idle_notifier_v1`.
    Unsupported(String),
}

impl Follow {
    /// `wanted`: the followed session is live and is a Wayland session.
    fn step(&mut self, epoch: u64, wanted: bool, connected: bool, now: Instant) -> Step {
        let changed = self.epoch != Some(epoch);
        if changed {
            self.epoch = Some(epoch);
            self.settled = false;
            self.next_try = None;
        }
        if !wanted {
            return if connected { Step::Drop } else { Step::Keep };
        }
        if changed {
            // Never read another session's idle: a changed session always reconnects.
            return Step::Connect;
        }
        if connected || self.settled || self.next_try.is_some_and(|at| now < at) {
            return Step::Keep;
        }
        Step::Connect
    }

    fn attempted(&mut self, failure: Option<&Failure>, now: Instant) {
        match failure {
            // Not before the backoff either, should this connection break: a compositor
            // that takes the connection and drops it must not be dialled every poll.
            None => self.next_try = Some(now + RECONNECT_BACKOFF),
            Some(Failure::Unsupported(_)) => self.settled = true,
            Some(Failure::Unreachable(_)) => self.next_try = Some(now + RECONNECT_BACKOFF),
        }
    }
}

impl Default for NativeWaylandIdle {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeWaylandIdle {
    pub fn new() -> Self {
        Self {
            connected: connect().ok(),
            follow: Follow::default(),
        }
    }

    /// Points the connection at the followed session's compositor. `display` names
    /// its socket (`WAYLAND_DISPLAY`, and the runtime directory a bare name lives in)
    /// and is only asked for when a connection is about to be made. Returns whether
    /// the connection changed, so idle state read from the old one can be forgotten.
    pub fn retarget(
        &mut self,
        epoch: u64,
        wanted: bool,
        now: Instant,
        display: impl FnOnce() -> Option<(String, String, &'static str)>,
    ) -> bool {
        match self
            .follow
            .step(epoch, wanted, self.connected.is_some(), now)
        {
            Step::Keep => false,
            Step::Drop => {
                self.connected = None;
                true
            }
            Step::Connect => {
                let had = self.connected.take().is_some();
                let socket = display();
                let result = match &socket {
                    Some((runtime_dir, name, _)) => connect_to(runtime_dir, name),
                    None => Err(Failure::Unreachable(
                        "no Wayland display is known yet".into(),
                    )),
                };
                // Which socket, and where its name came from: the session, the user
                // manager, or this process's own start.
                let (socket, from) = socket
                    .map(|(_, name, from)| (name, from))
                    .unwrap_or_default();
                let failure = result.as_ref().err();
                self.follow.attempted(failure, now);
                match failure {
                    None => {
                        tracing::info!(%socket, from, "User idle: ext-idle-notify-v1 on this session's compositor")
                    }
                    Some(Failure::Unsupported(reason)) => {
                        tracing::info!(%socket, from, %reason, "User idle: this session's compositor has no ext-idle-notify-v1")
                    }
                    // Expected for a few seconds at every login; retried.
                    Some(Failure::Unreachable(reason)) => {
                        tracing::debug!(%socket, from, %reason, "User idle: compositor not reachable yet")
                    }
                }
                self.connected = result.ok();
                had || self.connected.is_some()
            }
        }
    }

    pub fn poll(&mut self) -> BackendOutcome<bool> {
        let Some(connected) = &mut self.connected else {
            return BackendOutcome::Absent;
        };
        if let Err(error) = dispatch_available(connected) {
            self.connected = None;
            return BackendOutcome::Broken(error);
        }
        BackendOutcome::Available(connected.state.edges.current())
    }
}

impl WaylandIdleOps for NativeWaylandIdle {
    fn bind(&mut self) -> BackendOutcome<()> {
        if self.connected.is_some() {
            BackendOutcome::Available(())
        } else {
            BackendOutcome::Absent
        }
    }

    fn drain_edges(&mut self) -> Vec<IdleEdge> {
        let before = self
            .connected
            .as_ref()
            .map(|value| value.state.edges.current());
        let after = match self.poll() {
            BackendOutcome::Available(value) => Some(value),
            _ => None,
        };
        match (before, after) {
            (Some(false), Some(true)) => vec![IdleEdge::Idled],
            (Some(true), Some(false)) => vec![IdleEdge::Resumed],
            _ => vec![],
        }
    }
}

fn connect() -> Result<Connected, String> {
    let connection = Connection::connect_to_env().map_err(|error| error.to_string())?;
    bind_idle(connection).map_err(|(_, error)| error)
}

/// Connects to the compositor whose socket is `name` (`WAYLAND_DISPLAY`): a bare
/// name lives in `runtime_dir`, an absolute one is used as it is.
fn connect_to(runtime_dir: &str, name: &str) -> Result<Connected, Failure> {
    let path = if name.starts_with('/') {
        Path::new(name).to_path_buf()
    } else {
        Path::new(runtime_dir).join(name)
    };
    let stream = UnixStream::connect(&path)
        .map_err(|error| Failure::Unreachable(format!("{}: {error}", path.display())))?;
    let connection =
        Connection::from_socket(stream).map_err(|error| Failure::Unreachable(error.to_string()))?;
    bind_idle(connection).map_err(|(unsupported, error)| {
        if unsupported {
            Failure::Unsupported(error)
        } else {
            Failure::Unreachable(error)
        }
    })
}

/// Binds an idle notification on `connection`. The error says whether the compositor
/// answered without offering the idle notifier at all.
fn bind_idle(connection: Connection) -> Result<Connected, (bool, String)> {
    let mut queue = connection.new_event_queue();
    let handle = queue.handle();
    connection.display().get_registry(&handle, ());
    let mut state = WaylandState::default();
    bounded_roundtrip(&connection, &mut queue, &mut state, CONNECT_TIMEOUT)
        .map_err(|error| (false, error))?;
    let notifier = state
        .notifier
        .as_ref()
        .ok_or_else(|| (true, "ext_idle_notifier_v1 is not advertised".to_owned()))?;
    let notification = notifier.get_idle_notification(
        IDLE_THRESHOLD.as_millis() as u32,
        state
            .seat
            .as_ref()
            .ok_or_else(|| (false, "Wayland compositor advertised no seat".to_owned()))?,
        &handle,
        (),
    );
    state.notification = Some(notification);
    connection
        .flush()
        .map_err(|error| (false, error.to_string()))?;
    Ok(Connected {
        connection,
        queue,
        state,
    })
}

/// `EventQueue::roundtrip` waits on the socket with no timeout, so a compositor that
/// has stopped answering would hold this worker for as long as it stays stopped.
fn bounded_roundtrip(
    connection: &Connection,
    queue: &mut EventQueue<WaylandState>,
    state: &mut WaylandState,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    state.synced = false;
    connection.display().sync(&queue.handle(), ());
    connection.flush().map_err(|error| error.to_string())?;
    loop {
        queue
            .dispatch_pending(state)
            .map_err(|error| error.to_string())?;
        if state.synced {
            return Ok(());
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(format!(
                "the compositor did not answer within {}s",
                timeout.as_secs()
            ));
        }
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let fd = guard.connection_fd();
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        let wait = rustix::time::Timespec {
            tv_sec: remaining.as_secs() as _,
            tv_nsec: remaining.subsec_nanos() as _,
        };
        if poll(&mut fds, Some(&wait)).map_err(|error| error.to_string())? > 0 {
            guard.read().map_err(|error| error.to_string())?;
        }
    }
}

fn dispatch_available(connected: &mut Connected) -> Result<(), String> {
    connected
        .queue
        .dispatch_pending(&mut connected.state)
        .map_err(|error| error.to_string())?;
    connected
        .connection
        .flush()
        .map_err(|error| error.to_string())?;
    let Some(guard) = connected.queue.prepare_read() else {
        return Ok(());
    };
    let fd = guard.connection_fd();
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let zero = rustix::time::Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if poll(&mut fds, Some(&zero)).map_err(|error| error.to_string())? > 0 {
        guard.read().map_err(|error| error.to_string())?;
        connected
            .queue
            .dispatch_pending(&mut connected.state)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

impl Dispatch<wl_registry::WlRegistry, ()> for WaylandState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "ext_idle_notifier_v1" => {
                state.notifier = Some(registry.bind(name, version.min(2), handle, ()));
            }
            "wl_seat" => state.seat = Some(registry.bind(name, version.min(1), handle, ())),
            _ => {}
        }
    }
}

impl Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, ()> for WaylandState {
    fn event(
        state: &mut Self,
        _: &ext_idle_notification_v1::ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_idle_notification_v1::Event::Idled => state.edges.idled(),
            ext_idle_notification_v1::Event::Resumed => state.edges.resumed(),
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for WaylandState {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.synced = true;
        }
    }
}

delegate_noop!(WaylandState: ignore ext_idle_notifier_v1::ExtIdleNotifierV1);
delegate_noop!(WaylandState: ignore wl_seat::WlSeat);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_session_reconnects_and_leaving_it_disconnects() {
        let now = Instant::now();
        let mut follow = Follow::default();
        assert_eq!(follow.step(1, true, false, now), Step::Connect);
        follow.attempted(None, now);
        assert_eq!(follow.step(1, true, true, now), Step::Keep);
        // A new login, even with the old connection up and inside the backoff: never
        // another session's idle.
        assert_eq!(follow.step(2, true, true, now), Step::Connect);
        // Logged out, or an X11 session: let the connection go.
        assert_eq!(follow.step(3, false, true, now), Step::Drop);
        assert_eq!(follow.step(3, false, false, now), Step::Keep);
    }

    #[test]
    fn a_compositor_not_up_yet_is_tried_again_after_the_backoff() {
        let now = Instant::now();
        let mut follow = Follow::default();
        assert_eq!(follow.step(1, true, false, now), Step::Connect);
        follow.attempted(Some(&Failure::Unreachable("not yet".into())), now);
        assert_eq!(follow.step(1, true, false, now), Step::Keep);
        let later = now + RECONNECT_BACKOFF;
        assert_eq!(follow.step(1, true, false, later), Step::Connect);
        // A connection that broke within the same session is remade too, but not
        // sooner than the backoff: a compositor that drops us is not dialled every poll.
        follow.attempted(None, later);
        assert_eq!(follow.step(1, true, true, later), Step::Keep);
        assert_eq!(follow.step(1, true, false, later), Step::Keep);
        assert_eq!(
            follow.step(1, true, false, later + RECONNECT_BACKOFF),
            Step::Connect
        );
    }

    #[test]
    fn a_compositor_without_the_notifier_is_not_asked_again_until_the_session_changes() {
        let now = Instant::now();
        let mut follow = Follow::default();
        assert_eq!(follow.step(1, true, false, now), Step::Connect);
        follow.attempted(Some(&Failure::Unsupported("no notifier".into())), now);
        let much_later = now + RECONNECT_BACKOFF * 10;
        assert_eq!(follow.step(1, true, false, much_later), Step::Keep);
        assert_eq!(follow.step(2, true, false, much_later), Step::Connect);
    }

    #[test]
    fn a_missing_socket_is_unreachable() {
        let dir = tempfile::tempdir().unwrap();
        let result = connect_to(dir.path().to_str().unwrap(), "wayland-9");
        assert!(matches!(result, Err(Failure::Unreachable(_))));
    }

    #[test]
    fn a_compositor_that_does_not_answer_cannot_hold_the_worker() {
        let dir = tempfile::tempdir().unwrap();
        let listener =
            std::os::unix::net::UnixListener::bind(dir.path().join("wayland-9")).unwrap();
        // Accepts and then says nothing, as a stopped compositor's socket does.
        let held = std::thread::spawn(move || listener.accept().map(|(stream, _)| stream));
        let started = Instant::now();
        let result = connect_to(dir.path().to_str().unwrap(), "wayland-9");
        assert!(matches!(result, Err(Failure::Unreachable(_))));
        assert!(started.elapsed() < CONNECT_TIMEOUT + Duration::from_secs(2));
        drop(held.join());
    }

    #[test]
    fn edges_bridge_to_poll_answer() {
        // No 1:1 Python ancestor: ext-idle-notify edges maintain a poll-shaped answer.
        let mut state = IdleEdges::default();
        assert!(!state.current());
        state.idled();
        assert!(state.current());
        state.resumed();
        assert!(!state.current());
    }
}
