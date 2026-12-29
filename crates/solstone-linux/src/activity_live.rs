// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Live desktop routes. Tests inject fakes. A socket or bus opens only when
//! the daemon starts the production foreground reader.

use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::activity_helpers::{
    GnomeSnapshotRequest, WindowSnapshot, check_age, current_unix_ms, parse_gnome_reply,
    parse_kwin_snapshot,
};
use crate::activity_writer::MAX_BODY_BYTES;

pub trait HelperBus: Send {
    fn exchange(&mut self, request: &str) -> Result<String, &'static str>;
}

pub trait SwayBus: Send {
    fn tree(&mut self, path: &str) -> Result<String, &'static str>;
}

pub struct NativeSwayBus;

impl SwayBus for NativeSwayBus {
    fn tree(&mut self, path: &str) -> Result<String, &'static str> {
        use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
        let deadline = Instant::now() + Duration::from_millis(500);
        // A full listen backlog must fail unavailable rather than block connect.
        let fd = rustix::net::socket_with(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
            None,
        )
        .map_err(|_| "unavailable")?;
        let address = SocketAddrUnix::new(path).map_err(|_| "unavailable")?;
        rustix::net::connect(&fd, &address).map_err(|_| "unavailable")?;
        let mut stream = UnixStream::from(fd);
        stream.set_nonblocking(false).map_err(|_| "unavailable")?;
        crate::activity_helpers::verify_socket_and_peer(
            std::path::Path::new(path),
            &stream,
            rustix::process::getuid().as_raw(),
        )
        .map_err(|_| "unavailable")?;
        arm_deadline(&stream, deadline)?;
        stream
            .write_all(&crate::activity_helpers::encode_sway_command(4, &[]))
            .map_err(|_| "unavailable")?;
        struct Bounded<'a>(&'a mut UnixStream, Instant);
        impl Read for Bounded<'_> {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                arm_deadline(self.0, self.1)
                    .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?;
                self.0.read(buf)
            }
        }
        let (kind, payload) =
            crate::activity_helpers::read_sway_frame(&mut Bounded(&mut stream, deadline))?;
        if kind != 4 || Instant::now() >= deadline {
            return Err("unavailable");
        }
        String::from_utf8(payload).map_err(|_| "invalid-json")
    }
}

pub struct GnomeEndpoint {
    listener: Option<UnixListener>,
    stream: Option<UnixStream>,
    last_attempt: Option<Instant>,
    socket_path: Option<PathBuf>,
    socket_identity: Option<(u64, u64)>,
}

struct StagingFileCleanup {
    path: PathBuf,
    armed: bool,
}

impl Drop for StagingFileCleanup {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

impl GnomeEndpoint {
    pub fn bind() -> Self {
        let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") else {
            return Self::empty();
        };
        let dir = PathBuf::from(runtime).join("solstone-linux");
        Self::bind_in_dir(&dir).unwrap_or_else(|_| Self::empty())
    }

    pub(crate) fn bind_in_dir(dir: &std::path::Path) -> io::Result<Self> {
        use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt};
        let uid = rustix::process::getuid().as_raw();
        match fs::symlink_metadata(dir) {
            Ok(meta) => {
                if !meta.file_type().is_dir() || meta.uid() != uid {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "activity endpoint directory is not owned by this user",
                    ));
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(dir)?;
            }
            Err(error) => return Err(error),
        }
        let dir_meta = fs::symlink_metadata(dir)?;
        if !dir_meta.file_type().is_dir() || dir_meta.uid() != uid {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "activity endpoint directory is untrusted",
            ));
        }
        if dir_meta.mode() & 0o777 != 0o700 {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        let path = dir.join("activity-helper.sock");
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_socket() => {}
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "activity endpoint path is occupied by a non-socket entry",
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        // Shorter than "activity-helper.sock" (20 bytes) so it always fits in sun_path.
        let staging = dir.join(format!(".ah{}", std::process::id()));
        match fs::symlink_metadata(&staging) {
            Ok(_) => {
                fs::remove_file(&staging)?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let mut cleanup = StagingFileCleanup {
            path: staging.clone(),
            armed: false,
        };
        let listener = UnixListener::bind(&staging)?;
        cleanup.armed = true;
        fs::set_permissions(&staging, fs::Permissions::from_mode(0o600))?;
        fs::rename(&staging, &path)?;
        cleanup.armed = false;
        let sock_meta = fs::symlink_metadata(&path)?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener: Some(listener),
            stream: None,
            last_attempt: None,
            socket_path: Some(path),
            socket_identity: Some((sock_meta.dev(), sock_meta.ino())),
        })
    }

    fn empty() -> Self {
        Self {
            listener: None,
            stream: None,
            last_attempt: None,
            socket_path: None,
            socket_identity: None,
        }
    }

    fn ensure_connected(&mut self) -> Result<(), &'static str> {
        if self.stream.is_some() {
            return Ok(());
        }
        let now = Instant::now();
        if self
            .last_attempt
            .is_some_and(|attempt| now.duration_since(attempt) < Duration::from_secs(5))
        {
            return Err("unavailable");
        }
        self.last_attempt = Some(now);
        let listener = self.listener.as_ref().ok_or("unavailable")?;
        let (stream, _) = listener.accept().map_err(|_| "unavailable")?;
        let path = self.socket_path.clone().ok_or("unavailable")?;
        let uid = rustix::process::getuid().as_raw();
        crate::activity_helpers::verify_socket_and_peer(&path, &stream, uid)
            .map_err(|_| "unavailable")?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_nonblocking(false);
        self.stream = Some(stream);
        Ok(())
    }
}

fn arm_deadline(stream: &UnixStream, deadline: Instant) -> Result<(), &'static str> {
    let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
        return Err("unavailable");
    };
    if remaining.is_zero() {
        return Err("unavailable");
    }
    stream
        .set_read_timeout(Some(remaining))
        .map_err(|_| "unavailable")?;
    stream
        .set_write_timeout(Some(remaining))
        .map_err(|_| "unavailable")?;
    Ok(())
}

/// One deadline covers the whole line. A peer that drips one byte inside each
/// per-read timeout still stops when `deadline` passes.
pub(crate) fn collect_helper_line(
    mut read_byte: impl FnMut() -> io::Result<Option<u8>>,
    deadline: Instant,
    now: impl Fn() -> Instant,
) -> Result<Vec<u8>, &'static str> {
    let mut line = Vec::new();
    loop {
        if now() >= deadline {
            return Err("unavailable");
        }
        match read_byte() {
            Ok(Some(b'\n')) => break,
            Ok(Some(byte)) => {
                if line.len() >= MAX_BODY_BYTES {
                    return Err("payload-too-large");
                }
                line.push(byte);
            }
            Ok(None) | Err(_) => return Err("unavailable"),
        }
    }
    Ok(line)
}

fn read_helper_line(stream: &mut UnixStream, request: &str) -> Result<String, &'static str> {
    let deadline = Instant::now() + Duration::from_secs(2);
    arm_deadline(stream, deadline)?;
    stream
        .write_all(request.as_bytes())
        .map_err(|_| "unavailable")?;
    arm_deadline(stream, deadline)?;
    stream.write_all(b"\n").map_err(|_| "unavailable")?;
    arm_deadline(stream, deadline)?;
    stream.flush().map_err(|_| "unavailable")?;
    let bytes = collect_helper_line(
        || {
            if arm_deadline(stream, deadline).is_err() {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "deadline"));
            }
            let mut byte = [0u8; 1];
            match stream.read(&mut byte) {
                Ok(0) => Ok(None),
                Ok(_) => Ok(Some(byte[0])),
                Err(error) => Err(error),
            }
        },
        deadline,
        Instant::now,
    )?;
    String::from_utf8(bytes).map_err(|_| "unavailable")
}

impl HelperBus for GnomeEndpoint {
    fn exchange(&mut self, request: &str) -> Result<String, &'static str> {
        self.ensure_connected()?;
        let outcome = {
            let stream = self.stream.as_mut().ok_or("unavailable")?;
            read_helper_line(stream, request)
        };
        if outcome.is_err() {
            self.stream = None;
        }
        outcome
    }
}

impl Drop for GnomeEndpoint {
    fn drop(&mut self) {
        use std::os::unix::fs::MetadataExt;
        self.stream.take();
        self.listener.take();
        if let (Some(path), Some(expected)) = (self.socket_path.take(), self.socket_identity.take())
            && fs::symlink_metadata(&path).is_ok_and(|meta| (meta.dev(), meta.ino()) == expected)
        {
            let _ = fs::remove_file(path);
        }
    }
}

#[derive(Clone, Default)]
pub struct KwinInterest {
    pub pending: bool,
    pub epoch: u64,
    pub prefs: Option<std::sync::Arc<crate::activity_prefs::ActivityPrefs>>,
    pub paused: bool,
    pub session_live: bool,
    pub seen_generation: u64,
    pub generation: u64,
    pub want_title: bool,
    pub expected_window: String,
    pub expected_class: String,
    pub expected_pid: u32,
    pub latest: Option<WindowSnapshot>,
}

impl KwinInterest {
    /// Source, pause, and session are read on every authorization. A saved
    /// enabled flag is not admission. Class and pid are not the window.
    pub fn admitted(&self) -> bool {
        let source = self
            .prefs
            .as_ref()
            .is_some_and(|prefs| prefs.snapshot().source);
        source && !self.paused && self.session_live
    }

    pub fn refresh_admission(&mut self) {
        let generation = self
            .prefs
            .as_ref()
            .map(|prefs| prefs.snapshot().generation)
            .unwrap_or(0);
        if !self.admitted() || generation != self.seen_generation {
            self.pending = false;
            self.generation = self.generation.wrapping_add(1);
            self.latest = None;
            self.want_title = false;
            self.expected_window.clear();
            self.expected_class.clear();
            self.expected_pid = 0;
        }
        self.seen_generation = generation;
    }

    /// `(want, generation, wantTitle, expectedClass, expectedPid, expectedWindow)`.
    /// `expectedWindow` is KWin `internalId`. An empty id never asks for a caption.
    pub fn authorize(&mut self) -> (bool, u64, bool, String, u32, String) {
        self.refresh_admission();
        if !self.admitted() || !self.pending {
            return (
                false,
                self.generation,
                false,
                String::new(),
                0,
                String::new(),
            );
        }
        (
            true,
            self.generation,
            self.want_title && !self.expected_window.is_empty(),
            self.expected_class.clone(),
            self.expected_pid,
            self.expected_window.clone(),
        )
    }

    pub fn submit(&mut self, generation: u64, json: &str) -> Result<(), &'static str> {
        self.refresh_admission();
        if !self.admitted() || !self.pending || generation != self.generation {
            return Err("stale-generation");
        }
        let snapshot = match parse_kwin_snapshot(json, generation, current_unix_ms()) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.latest = None;
                return Err(error);
            }
        };
        if self.want_title {
            if self.expected_window.is_empty()
                || snapshot.window_token != self.expected_window
                || snapshot.pid != Some(self.expected_pid)
                || snapshot.wm_class != self.expected_class
            {
                self.latest = None;
                return Err("focus-changed");
            }
        } else if snapshot.title.is_some() {
            self.latest = None;
            return Err("unexpected-title");
        }
        if !check_age(snapshot.captured_unix_ms, current_unix_ms()) {
            self.latest = None;
            return Err("snapshot-expired");
        }
        self.latest = Some(snapshot);
        self.pending = false;
        Ok(())
    }

    pub fn submit_wire(&mut self, generation: &str, json: &str) -> Result<(), &'static str> {
        self.submit(generation.parse().map_err(|_| "invalid-generation")?, json)
    }
}

pub struct LiveDesktop {
    helper: Box<dyn HelperBus>,
    pub kwin: Arc<Mutex<KwinInterest>>,
    kwin_task: Option<tokio::task::AbortHandle>,
}

impl Drop for LiveDesktop {
    fn drop(&mut self) {
        if let Some(handle) = self.kwin_task.take() {
            handle.abort();
        }
    }
}

impl LiveDesktop {
    /// Binds the GNOME helper socket and the KWin bus name. Only daemon startup calls this.
    pub fn start(runtime: tokio::runtime::Handle) -> Self {
        let kwin = Arc::new(Mutex::new(KwinInterest::default()));
        let kwin_task = Some(spawn_kwin_bus(Arc::clone(&kwin), &runtime));
        Self {
            helper: Box::new(GnomeEndpoint::bind()),
            kwin,
            kwin_task,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_helper(helper: Box<dyn HelperBus>) -> Self {
        Self {
            helper,
            kwin: Arc::new(Mutex::new(KwinInterest::default())),
            kwin_task: None,
        }
    }

    pub fn set_paused(&self, paused: bool) {
        let Ok(mut gate) = self.kwin.lock() else {
            return;
        };
        gate.paused = paused;
        if paused {
            gate.latest = None;
            gate.want_title = false;
            gate.expected_window.clear();
        }
    }

    pub fn bind_prefs(&self, prefs: std::sync::Arc<crate::activity_prefs::ActivityPrefs>) {
        if let Ok(mut gate) = self.kwin.lock() {
            gate.seen_generation = prefs.snapshot().generation;
            gate.prefs = Some(prefs);
        }
    }

    pub fn note_route(&self, route: &str, live: bool, epoch: u64) {
        let Ok(mut gate) = self.kwin.lock() else {
            return;
        };
        let admit = route == "kwin" && live;
        if !admit || epoch != gate.epoch {
            gate.pending = false;
            gate.generation = gate.generation.wrapping_add(1);
            gate.latest = None;
            gate.want_title = false;
            gate.expected_window.clear();
        }
        gate.session_live = admit;
        gate.epoch = epoch;
    }

    pub fn set_enabled(&self, enabled: bool) {
        if enabled {
            return;
        }
        let Ok(mut gate) = self.kwin.lock() else {
            return;
        };
        gate.want_title = false;
        gate.pending = false;
        gate.generation = gate.generation.wrapping_add(1);
        gate.expected_window.clear();
        gate.expected_class.clear();
        gate.expected_pid = 0;
        gate.latest = None;
    }

    pub fn kwin_snapshot(
        &self,
        want_title: bool,
        expected: Option<(String, String, u32)>,
    ) -> Result<WindowSnapshot, &'static str> {
        let request;
        {
            let mut gate = self.kwin.lock().map_err(|_| "unavailable")?;
            gate.refresh_admission();
            if !gate.admitted() {
                return Err("unavailable");
            }
            let (window, class, pid) = expected.unwrap_or_default();
            if want_title && window.is_empty() {
                return Err("focus-changed");
            }
            gate.generation = gate.generation.wrapping_add(1);
            request = gate.generation;
            gate.latest = None;
            gate.want_title = want_title;
            gate.expected_window = window;
            gate.expected_class = class;
            gate.expected_pid = pid;
            gate.pending = true;
        }
        let deadline = Instant::now() + Duration::from_millis(750);
        loop {
            {
                let mut gate = self.kwin.lock().map_err(|_| "unavailable")?;
                gate.refresh_admission();
                if gate.generation != request || !gate.admitted() {
                    return Err("unavailable");
                }
                if let Some(snapshot) = gate.latest.take() {
                    return Ok(snapshot);
                }
                if Instant::now() >= deadline {
                    gate.pending = false;
                    gate.generation = gate.generation.wrapping_add(1);
                    return Err("unavailable");
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn gnome_snapshot(
        &mut self,
        generation: u64,
        want_title: bool,
        expected: Option<(u64, String, u32)>,
    ) -> Result<WindowSnapshot, &'static str> {
        if want_title && expected.is_none() {
            return Err("focus-changed");
        }
        let request = GnomeSnapshotRequest {
            v: 1,
            op: "snapshot".into(),
            generation,
            want_title,
            expected_window_id: expected.as_ref().map(|(id, _, _)| *id),
            expected_wm_class: expected.as_ref().map(|(_, class, _)| class.clone()),
            expected_pid: expected.as_ref().map(|(_, _, pid)| *pid),
        };
        let line = serde_json::to_string(&request).map_err(|_| "unavailable")?;
        let reply = self.helper.exchange(&line)?;
        let mut snapshot = parse_gnome_reply(&reply, generation, current_unix_ms())?;
        if want_title {
            let (window, class, pid) = expected.ok_or("focus-changed")?;
            if u64::from(snapshot.window_id) != window
                || snapshot.wm_class != class
                || snapshot.pid != Some(pid)
            {
                return Err("focus-changed");
            }
        } else {
            snapshot.title = None;
        }
        Ok(snapshot)
    }
}

fn spawn_kwin_connection<F>(
    runtime: &tokio::runtime::Handle,
    connect: F,
) -> tokio::task::AbortHandle
where
    F: std::future::Future<Output = Option<zbus::Connection>> + Send + 'static,
{
    runtime
        .spawn(async move {
            let Some(_connection) = connect.await else {
                return;
            };
            // Hold the connection and name alive on the bounded runtime until aborted.
            std::future::pending::<()>().await;
        })
        .abort_handle()
}

fn spawn_kwin_bus(
    state: Arc<Mutex<KwinInterest>>,
    runtime: &tokio::runtime::Handle,
) -> tokio::task::AbortHandle {
    spawn_kwin_connection(runtime, async move {
        let service = KwinService { state };
        let builder = zbus::connection::Builder::session().ok()?;
        let builder = builder
            .serve_at("/org/solpbc/SolstoneLinux/Activity", service)
            .ok()?;
        let builder = builder.name("org.solpbc.SolstoneLinux").ok()?;
        builder.build().await.ok()
    })
}

struct KwinService {
    state: Arc<Mutex<KwinInterest>>,
}

#[zbus::interface(name = "org.solpbc.SolstoneLinux.Activity")]
impl KwinService {
    #[zbus(name = "AuthorizeRead")]
    fn authorize_read(&mut self) -> (bool, u64, bool, String, u32, String) {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .authorize()
    }

    #[zbus(name = "SubmitSnapshot")]
    fn submit_snapshot(&mut self, generation: String, json: String) {
        if let Ok(mut state) = self.state.lock() {
            let _ = state.submit_wire(&generation, &json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn admitted_kwin() -> (
        KwinInterest,
        std::sync::Arc<crate::activity_prefs::ActivityPrefs>,
    ) {
        let prefs = std::sync::Arc::new(crate::activity_prefs::ActivityPrefs::new(
            &crate::config::Config {
                activity_source: true,
                ..crate::config::Config::default()
            },
        ));
        let gate = KwinInterest {
            pending: true,
            epoch: 4,
            prefs: Some(std::sync::Arc::clone(&prefs)),
            paused: false,
            session_live: true,
            seen_generation: prefs.generation(),
            generation: 4,
            want_title: true,
            expected_window: "win-a".into(),
            expected_class: "Allowed".into(),
            expected_pid: 9,
            latest: None,
        };
        (gate, prefs)
    }

    #[test]
    fn inactive_kwin_never_authorizes_or_accepts_content() {
        let (mut gate, _prefs) = admitted_kwin();
        gate.session_live = false;
        assert!(!gate.authorize().0);
        assert!(!gate.want_title);
        assert!(gate.submit(4, r#"{"caption":"SECRET"}"#).is_err());
        assert!(gate.latest.is_none());
    }

    #[test]
    fn kwin_title_requires_the_previous_window() {
        let (mut gate, _prefs) = admitted_kwin();
        let (want, _, want_title, class, pid, window) = gate.authorize();
        assert!(want);
        assert!(want_title);
        assert_eq!(class, "Allowed");
        assert_eq!(pid, 9);
        assert_eq!(window, "win-a");
        let now = current_unix_ms();
        let same_app = format!(
            r#"{{"resourceClass":"Allowed","pid":9,"internalId":"win-b","caption":"SECRET","captured_unix_ms":{now},"generation":4}}"#
        );
        assert_eq!(gate.submit(4, &same_app), Err("focus-changed"));
        assert!(gate.latest.is_none());
        let matched = format!(
            r#"{{"resourceClass":"Allowed","pid":9,"internalId":"win-a","caption":"Page","captured_unix_ms":{now},"generation":4}}"#
        );
        assert!(gate.submit(4, &matched).is_ok());
        assert_eq!(
            gate.latest
                .as_ref()
                .and_then(|snapshot| snapshot.title.clone()),
            Some("Page".into())
        );
        gate.latest = None;
        gate.expected_window.clear();
        let (_, _, want_title, _, _, _) = gate.authorize();
        assert!(!want_title);
    }

    #[test]
    fn kwin_authorization_follows_pause_and_source() {
        let (mut gate, prefs) = admitted_kwin();
        assert!(gate.authorize().0);
        gate.paused = true;
        let (want, _, _, _, _, _) = gate.authorize();
        assert!(!want);
        assert!(gate.latest.is_none());
        gate.paused = false;
        gate.expected_window = "win-a".into();
        gate.want_title = true;
        gate.seen_generation = prefs.generation();
        prefs.apply_policy(crate::activity_prefs::ActivityPolicy {
            activity_source: false,
            activity_titles: false,
            activity_urls: false,
            activity_exclude_apps: Vec::new(),
            activity_exclude_titles: Vec::new(),
            activity_through_pause: false,
        });
        let (want, _, _, _, _, _) = gate.authorize();
        assert!(!want);
        assert!(gate.expected_window.is_empty());
    }

    #[test]
    fn kwin_wire_generation_is_wide_and_cannot_reuse_an_earlier_reply() {
        let (mut gate, _prefs) = admitted_kwin();
        gate.generation = i32::MAX as u64 + 10;
        gate.want_title = false;
        let generation = gate.generation;
        let snapshot = format!(
            r#"{{"resourceClass":"Allowed","pid":9,"internalId":"win-a","captured_unix_ms":{},"generation":{generation}}}"#,
            current_unix_ms()
        );
        assert!(gate.submit_wire(&generation.to_string(), &snapshot).is_ok());
        assert!(!gate.pending);
        gate.generation += 1;
        gate.pending = true;
        gate.latest = None;
        assert_eq!(
            gate.submit_wire(&generation.to_string(), &snapshot),
            Err("stale-generation")
        );
        assert!(gate.pending && gate.latest.is_none());
        assert_eq!(
            gate.submit_wire("not-a-number", &snapshot),
            Err("invalid-generation")
        );
    }

    #[test]
    fn helper_line_stops_on_an_absolute_deadline() {
        let start = Instant::now();
        let deadline = start + Duration::from_secs(2);
        let calls = std::cell::Cell::new(0u32);
        let result = collect_helper_line(
            || {
                calls.set(calls.get() + 1);
                Ok(Some(b'x'))
            },
            deadline,
            || start + Duration::from_millis(400 * u64::from(calls.get())),
        );
        assert_eq!(result, Err("unavailable"));
        assert!(calls.get() < 8, "drip ran for {}", calls.get());
        assert!(calls.get() >= 4, "drip stopped too early {}", calls.get());
    }

    struct FakeGnome {
        focus: std::sync::Arc<std::sync::atomic::AtomicU64>,
        title_reads: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl HelperBus for FakeGnome {
        fn exchange(&mut self, request: &str) -> Result<String, &'static str> {
            let req: GnomeSnapshotRequest =
                serde_json::from_str(request).map_err(|_| "unavailable")?;
            let now = current_unix_ms();
            if req.want_title {
                let same = req.expected_window_id == Some(1)
                    && req.expected_wm_class.as_deref() == Some("Allowed")
                    && req.expected_pid == Some(7)
                    && self.focus.load(std::sync::atomic::Ordering::Relaxed) == 1;
                if !same {
                    return Ok(format!(
                        r#"{{"v":1,"generation":{},"captured_unix_ms":{now},"app":"","pid":0,"window_id":0}}"#,
                        req.generation
                    ));
                }
                self.title_reads
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                return Ok(format!(
                    r#"{{"v":1,"generation":{},"captured_unix_ms":{now},"app":"Allowed","wm_class":"Allowed","pid":7,"window_id":1,"title":"Page"}}"#,
                    req.generation
                ));
            }
            Ok(format!(
                r#"{{"v":1,"generation":{},"captured_unix_ms":{now},"app":"Allowed","wm_class":"Allowed","pid":7,"window_id":1,"title":"SHOULD_NOT_KEEP"}}"#,
                req.generation
            ))
        }
    }

    #[test]
    fn gnome_title_request_names_the_earlier_window() {
        let focus = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1));
        let title_reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut live = LiveDesktop::with_helper(Box::new(FakeGnome {
            focus: std::sync::Arc::clone(&focus),
            title_reads: std::sync::Arc::clone(&title_reads),
        }));
        let identity = live.gnome_snapshot(3, false, None).unwrap();
        assert_eq!(identity.app, "Allowed");
        assert!(identity.title.is_none());
        assert_eq!(identity.window_id, 1);
        focus.store(2, std::sync::atomic::Ordering::Relaxed);
        assert!(
            live.gnome_snapshot(3, true, Some((1, "Allowed".into(), 7)))
                .is_err()
        );
        assert_eq!(title_reads.load(std::sync::atomic::Ordering::Relaxed), 0);
        focus.store(1, std::sync::atomic::Ordering::Relaxed);
        let titled = live
            .gnome_snapshot(3, true, Some((1, "Allowed".into(), 7)))
            .unwrap();
        assert_eq!(titled.title.as_deref(), Some("Page"));
        assert_eq!(title_reads.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    #[test]
    fn gnome_endpoint_staged_bind_hardens_permissions_rejects_symlinks_and_guards_drop() {
        use std::os::unix::fs::MetadataExt;

        let child_dir = std::env::var_os("SOLSTONE_TEST_GNOME_UMASK_DIR");
        if let Some(target) = child_dir {
            rustix::process::umask(rustix::fs::Mode::empty());
            let dir = PathBuf::from(target);
            let first = GnomeEndpoint::bind_in_dir(&dir).expect("staged bind under umask 000");
            let dir_mode = fs::symlink_metadata(&dir).unwrap().mode() & 0o777;
            assert_eq!(dir_mode, 0o700);
            let sock = dir.join("activity-helper.sock");
            let first_meta = fs::symlink_metadata(&sock).unwrap();
            assert_eq!(first_meta.mode() & 0o777, 0o600);
            let leftovers: Vec<_> = fs::read_dir(&dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().starts_with(".ah"))
                .collect();
            assert!(
                leftovers.is_empty(),
                "leftover staging files: {leftovers:?}"
            );

            // Replacing an existing socket preserves the successor when the older handle drops.
            let second = GnomeEndpoint::bind_in_dir(&dir).expect("replace existing socket");
            let second_meta = fs::symlink_metadata(&sock).unwrap();
            assert_eq!(second_meta.mode() & 0o777, 0o600);
            assert_ne!(
                (first_meta.dev(), first_meta.ino()),
                (second_meta.dev(), second_meta.ino())
            );
            drop(first);
            let still_meta = fs::symlink_metadata(&sock).expect("successor socket preserved");
            assert_eq!(
                (still_meta.dev(), still_meta.ino()),
                (second_meta.dev(), second_meta.ino())
            );
            drop(second);
            assert!(!sock.exists(), "owner drop removes its own socket");
            return;
        }

        let tmp = tempfile::tempdir().unwrap();
        let wide_dir = tmp.path().join("wide");
        fs::create_dir(&wide_dir).unwrap();
        fs::set_permissions(&wide_dir, fs::Permissions::from_mode(0o755)).unwrap();

        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("activity_live::tests::gnome_endpoint_staged_bind_hardens_permissions_rejects_symlinks_and_guards_drop")
            .arg("--nocapture")
            .env("SOLSTONE_TEST_GNOME_UMASK_DIR", &wide_dir)
            .status()
            .expect("spawn umask 000 child");
        assert!(status.success(), "child process failed: {status}");

        // Reject a symlink directory even when its target is a valid 0700 directory.
        let real_dir = tmp.path().join("real");
        fs::create_dir(&real_dir).unwrap();
        fs::set_permissions(&real_dir, fs::Permissions::from_mode(0o700)).unwrap();
        let link_dir = tmp.path().join("link");
        std::os::unix::fs::symlink(&real_dir, &link_dir).unwrap();
        assert!(GnomeEndpoint::bind_in_dir(&link_dir).is_err());

        // Reject a non-socket regular file occupying activity-helper.sock without overwriting it.
        let occupied_dir = tmp.path().join("occupied");
        fs::create_dir(&occupied_dir).unwrap();
        fs::set_permissions(&occupied_dir, fs::Permissions::from_mode(0o700)).unwrap();
        let sentinel = occupied_dir.join("activity-helper.sock");
        fs::write(&sentinel, b"keep-me").unwrap();
        assert!(GnomeEndpoint::bind_in_dir(&occupied_dir).is_err());
        assert_eq!(fs::read(&sentinel).unwrap(), b"keep-me");
    }

    #[cfg(feature = "full-tests")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn kwin_service_async_p2p_round_trip_and_drop_abort() {
        struct DummyHelper;
        impl HelperBus for DummyHelper {
            fn exchange(&mut self, _line: &str) -> Result<String, &'static str> {
                Err("unavailable")
            }
        }

        let (interest, _prefs) = admitted_kwin();
        let kwin = Arc::new(Mutex::new(interest));
        {
            let mut gate = kwin.lock().unwrap();
            gate.generation = 7;
            gate.pending = true;
            gate.want_title = true;
            gate.expected_window = "win-1".into();
            gate.expected_class = "org.example.App".into();
            gate.expected_pid = 4242;
        }

        let (server_sock, client_sock) = tokio::net::UnixStream::pair().unwrap();
        let guid = zbus::Guid::generate();
        let service = KwinService {
            state: Arc::clone(&kwin),
        };
        let (server, client) = tokio::join!(
            zbus::connection::Builder::unix_stream(server_sock)
                .server(guid)
                .unwrap()
                .p2p()
                .serve_at("/org/solpbc/SolstoneLinux/Activity", service)
                .unwrap()
                .build(),
            zbus::connection::Builder::unix_stream(client_sock)
                .p2p()
                .build(),
        );
        let (server, client) = (server.unwrap(), client.unwrap());

        let kwin_task =
            spawn_kwin_connection(
                &tokio::runtime::Handle::current(),
                async move { Some(server) },
            );

        let desktop = LiveDesktop {
            helper: Box::new(DummyHelper),
            kwin: Arc::clone(&kwin),
            kwin_task: Some(kwin_task),
        };

        let proxy = zbus::proxy::Builder::<zbus::Proxy<'_>>::new(&client)
            .destination("org.solpbc.SolstoneLinux")
            .unwrap()
            .path("/org/solpbc/SolstoneLinux/Activity")
            .unwrap()
            .interface("org.solpbc.SolstoneLinux.Activity")
            .unwrap()
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .unwrap();

        let auth: (bool, u64, bool, String, u32, String) =
            proxy.call("AuthorizeRead", &()).await.unwrap();
        assert_eq!(
            auth,
            (
                true,
                7,
                true,
                "org.example.App".to_owned(),
                4242,
                "win-1".to_owned()
            )
        );

        let now_ms = current_unix_ms();
        let payload = serde_json::json!({
            "resourceClass": "org.example.App",
            "pid": 4242,
            "internalId": "win-1",
            "caption": "Design Doc",
            "captured_unix_ms": now_ms,
            "generation": 7
        })
        .to_string();
        let _: () = proxy
            .call("SubmitSnapshot", &("7", payload.as_str()))
            .await
            .unwrap();

        let latest = desktop.kwin.lock().unwrap().latest.clone().unwrap();
        assert_eq!(latest.window_token, "win-1");
        assert_eq!(latest.title.as_deref(), Some("Design Doc"));

        // Dropping LiveDesktop must abort the serving task cleanly and never spawn
        // a dedicated "solstone-kwin-activity" OS thread.
        drop(desktop);
        tokio::time::sleep(Duration::from_millis(50)).await;
        let post_drop: Result<(bool, u64, bool, String, u32, String), _> =
            proxy.call("AuthorizeRead", &()).await;
        assert!(
            post_drop.is_err(),
            "server task must abort on LiveDesktop drop"
        );

        if let Ok(entries) = std::fs::read_dir("/proc/self/task") {
            for entry in entries.flatten() {
                if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) {
                    assert_ne!(
                        comm.trim(),
                        "solstone-kwin-activity",
                        "dedicated KWin OS thread must not exist"
                    );
                }
            }
        }
    }
}
